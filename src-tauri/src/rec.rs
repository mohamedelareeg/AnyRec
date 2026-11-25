//! Recording engine: screen / region / window capture piped into FFmpeg, plus
//! microphone and system-audio capture that is muxed in when recording stops.
use crate::dxgi::FastCap;
use crate::fx::{self, FxCfg, FxRuntime};
use crate::perf::Perf;
use crate::util::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use image::RgbaImage;
use serde::Deserialize;
use std::{
    io::Write,
    path::PathBuf,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use xcap::{Monitor, Window};

#[derive(Deserialize, Clone, Debug)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Opts {
    pub mode: String,
    pub monitor: usize,
    pub region: Option<Region>,
    pub window_id: Option<u32>,
    pub mic: bool,
    pub system: bool,
    pub cursor: bool,
    pub cam: bool,
    pub quality: String,
    pub fps: u64,
    /// Maximum output height in pixels (0 = native resolution).
    pub scale_h: u32,
    /// Percent, 0 means "unset" (= 100).
    pub mic_gain: u32,
    pub sys_gain: u32,
    pub noise: bool,
    pub mic_device: Option<String>,
    /// Output device whose sound is captured ("loopback"); default output when empty.
    pub sys_device: Option<String>,
    /// Percent, 0 = 100.
    pub cursor_size: u32,
    pub cursor_color: Option<String>,
    pub ripple: bool,
    /// "cpu" (default) | "nvenc" | "qsv" | "amf" for the live encode.
    pub encoder: String,
    /// "auto" (fast GPU capture when available) | "gdi" (compatibility mode).
    pub capture: String,
    /// 0 = constant quality (CRF); otherwise a target bitrate in kbit/s.
    pub bitrate_kbps: u32,
    /// Keyframe interval in seconds (0 = encoder default).
    pub gop_sec: u32,
    /// File name template: {date} {time} {mode} {preset}. Empty = "Recording <timestamp>".
    pub name_template: String,
    pub preset_name: String,
    pub mic_delay_ms: u32,
    pub sys_delay_ms: u32,
    /// Peak limiter on the final mix.
    pub limiter: bool,
}

/// A resolved capture source.
pub enum Cap {
    Mon(Monitor),
    Reg(Monitor, Region),
    Win(Window),
}

pub fn monitors() -> Result<Vec<Monitor>, String> {
    let mut all = Monitor::all().map_err(es)?;
    all.sort_by_key(|m| !m.is_primary().unwrap_or(false)); // primary first
    Ok(all)
}

pub fn open_source(o: &Opts) -> Result<Cap, String> {
    if o.mode == "window" {
        let id = o.window_id.ok_or("Pick a window first")?;
        let win = Window::all().map_err(es)?.into_iter().find(|w| w.id().ok() == Some(id)).ok_or("That window is no longer open")?;
        return Ok(Cap::Win(win));
    }
    let mut mons = monitors()?;
    if mons.is_empty() {
        return Err("no monitor found".into());
    }
    let mon = mons.swap_remove(o.monitor.min(mons.len() - 1));
    if o.mode == "region" {
        let r = o.region.clone().ok_or("Draw a region first")?;
        let (mw, mh) = (mon.width().map_err(es)?, mon.height().map_err(es)?);
        let x = r.x.min(mw.saturating_sub(2));
        let y = r.y.min(mh.saturating_sub(2));
        let w = (r.w.min(mw - x) & !1).max(2);
        let h = (r.h.min(mh - y) & !1).max(2);
        return Ok(Cap::Reg(mon, Region { x, y, w, h }));
    }
    Ok(Cap::Mon(mon))
}

pub fn grab(cap: &Cap) -> Result<RgbaImage, String> {
    match cap {
        Cap::Mon(m) => m.capture_image().map_err(es),
        Cap::Reg(m, r) => m.capture_region(r.x, r.y, r.w, r.h).map_err(es),
        Cap::Win(w) => w.capture_image().map_err(es),
    }
}

/// Top-left of the captured area in screen coordinates (for cursor mapping).
fn origin(cap: &Cap) -> (i32, i32) {
    match cap {
        Cap::Mon(m) => (m.x().unwrap_or(0), m.y().unwrap_or(0)),
        Cap::Reg(m, r) => (m.x().unwrap_or(0) + r.x as i32, m.y().unwrap_or(0) + r.y as i32),
        Cap::Win(w) => (w.x().unwrap_or(0), w.y().unwrap_or(0)),
    }
}

// ---------------------------------------------------------------- cursor overlay
fn cursor_state() -> Option<(i32, i32, bool)> {
    use windows::Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
            WindowsAndMessaging::GetCursorPos,
        },
    };
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p).ok()?;
        Some((p.x, p.y, (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0))
    }
}

fn blend(img: &mut RgbaImage, x: i32, y: i32, rgb: [u8; 3], a: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let p = img.get_pixel_mut(x as u32, y as u32);
    for i in 0..3 {
        p[i] = (p[i] as f32 * (1.0 - a) + rgb[i] as f32 * a) as u8;
    }
}

fn parse_hex(c: &Option<String>) -> [u8; 3] {
    let s = c.as_deref().unwrap_or("#ffd600").trim_start_matches('#');
    if s.len() == 6 {
        if let Ok(v) = u32::from_str_radix(s, 16) {
            return [(v >> 16) as u8, (v >> 8) as u8, v as u8];
        }
    }
    [255, 214, 0]
}

/// Soft highlight disc (stronger ring while the button is held) and a small arrow tip.
fn draw_cursor(img: &mut RgbaImage, cx: i32, cy: i32, down: bool, o: &Opts) {
    // the frame buffer is BGRA: swap red/blue so the highlight colour is right
    let sw = |c: [u8; 3]| [c[2], c[1], c[0]];
    let k = if o.cursor_size == 0 { 100 } else { o.cursor_size } as f32 / 100.0;
    let r = ((if down { 20.0 } else { 26.0 }) * k) as i32;
    let col = sw(if down && o.ripple { [255, 90, 54] } else { parse_hex(&o.cursor_color) });
    for dy in -r..=r {
        for dx in -r..=r {
            let d2 = dx * dx + dy * dy;
            if d2 <= r * r {
                let edge = (d2 as f32).sqrt() / r as f32;
                blend(img, cx + dx, cy + dy, col, if down && o.ripple { 0.5 } else { 0.22 + 0.12 * edge });
            }
        }
    }
    let n = (18.0 * k.max(0.8)) as i32;
    for row in 0..n {
        let width = (row as f32 * 0.55) as i32 + 1;
        for dx in 0..width {
            blend(img, cx + dx, cy + row, [255, 255, 255], 1.0);
        }
        blend(img, cx + width, cy + row, [0, 0, 0], 1.0);
    }
}

// ---------------------------------------------------------------- recorder
pub struct Recorder {
    pub stop: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    pub muted: Arc<AtomicBool>,
    pub active_ms: Arc<AtomicU64>,
    video: JoinHandle<Result<(), String>>,
    audio: Option<JoinHandle<Vec<PathBuf>>>,
    tmp_video: PathBuf,
    out: PathBuf,
    noise: bool,
    limiter: bool,
    pub file: String,
    /// [t_ms, x, y, down] with x,y normalised 0..1 inside the captured area — used by Studio auto-zoom.
    pub cursor_log: Arc<Mutex<Vec<[f64; 4]>>>,
    pub perf: Arc<Perf>,
}

pub fn start(o: Opts, fx: Arc<Mutex<FxCfg>>) -> Result<Recorder, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));
    let muted = Arc::new(AtomicBool::new(false));
    let active_ms = Arc::new(AtomicU64::new(0));
    let out = crate::media::unique_path(&render_name(&o), "mp4");
    let file = out.file_name().unwrap().to_string_lossy().to_string();
    let tmp_video = cache_dir().join(format!("tmp-{}.mp4", stamp()));
    let cursor_log = Arc::new(Mutex::new(Vec::<[f64; 4]>::new()));
    let perf = Arc::new(Perf::default());
    let (tx, rx) = channel();
    let clog = cursor_log.clone();
    let (s, p, a, tv, oo, fxx, pf) = (stop.clone(), paused.clone(), active_ms.clone(), tmp_video.clone(), o.clone(), fx.clone(), perf.clone());
    let video = std::thread::spawn(move || {
        let r = video_loop(oo, s, p, a, tv, fxx, clog, pf, &tx);
        if let Err(e) = &r {
            let _ = tx.send(Err(e.clone()));
        }
        r
    });
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(e),
        Err(_) => {
            stop.store(true, Ordering::Relaxed);
            return Err("Recorder did not start".into());
        }
    }
    let audio = if o.mic || o.system {
        let (s, p, m, oo) = (stop.clone(), paused.clone(), muted.clone(), o.clone());
        let dir = cache_dir();
        Some(std::thread::spawn(move || audio_loop(s, p, m, oo, dir)))
    } else {
        None
    };
    Ok(Recorder { stop, paused, muted, active_ms, video, audio, tmp_video, out, noise: o.noise, limiter: o.limiter, file, cursor_log, perf })
}

impl Recorder {
    fn stop_and_collect(self) -> Result<(PathBuf, PathBuf, Vec<PathBuf>, String, bool, bool), String> {
        self.stop.store(true, Ordering::Relaxed);
        self.video.join().map_err(|_| "recorder crashed".to_string())??;
        let wavs = self.audio.map(|h| h.join().unwrap_or_default()).unwrap_or_default();
        Ok((self.tmp_video, self.out, wavs, self.file, self.noise, self.limiter))
    }

    /// Stop, mux audio in, and return the library id of the finished file.
    pub fn finish(self) -> Result<String, String> {
        let (tmp_video, out, wavs, file, noise, limiter) = self.stop_and_collect()?;
        if wavs.is_empty() {
            // The live file is fragmented (so a crash cannot lose it); remux into a normal fast-start MP4.
            let st = ffmpeg_cmd().args(["-y", "-loglevel", "error", "-i"]).arg(&tmp_video).args(["-c", "copy", "-movflags", "+faststart"]).arg(&out).status().map_err(|_| FFMPEG_MISSING.to_string())?;
            if !st.success() {
                std::fs::copy(&tmp_video, &out).map_err(es)?;
            }
        } else {
            let mut cmd = ffmpeg_cmd();
            cmd.args(["-y", "-loglevel", "error", "-i"]).arg(&tmp_video);
            for w in &wavs {
                cmd.arg("-i").arg(w);
            }
            let (mut parts, mut labels) = (vec![], vec![]);
            for (i, w) in wavs.iter().enumerate() {
                let idx = i + 1;
                let is_mic = w.file_name().map(|n| n.to_string_lossy().starts_with("mic-")).unwrap_or(false);
                if is_mic && noise {
                    parts.push(format!("[{idx}:a]highpass=f=80,afftdn=nr=18:nf=-30[a{i}]"));
                    labels.push(format!("[a{i}]"));
                } else {
                    labels.push(format!("[{idx}:a]"));
                }
            }
            let map_arg = if labels.len() == 2 {
                parts.push(format!("{}{}amix=inputs=2:duration=longest:normalize=0[aout]", labels[0], labels[1]));
                "[aout]".to_string()
            } else if parts.is_empty() {
                "1:a".to_string() // single, unfiltered track: map the input stream directly
            } else {
                labels[0].clone() // single track that went through a filter
            };
            let mut map_arg = map_arg;
            if limiter {
                let src = if map_arg.starts_with('[') { map_arg.clone() } else { format!("[{map_arg}]") };
                parts.push(format!("{src}alimiter=limit=0.95[afin]"));
                map_arg = "[afin]".to_string();
            }
            if !parts.is_empty() {
                cmd.args(["-filter_complex", &parts.join(";")]);
            }
            let st = cmd
                .args(["-map", "0:v", "-map", &map_arg, "-c:v", "copy", "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart"])
                .arg(&out)
                .status()
                .map_err(|_| FFMPEG_MISSING.to_string())?;
            if !st.success() {
                return Err("Could not add audio to the recording".into());
            }
        }
        let _ = std::fs::remove_file(&tmp_video);
        for w in wavs {
            let _ = std::fs::remove_file(w);
        }
        Ok(file)
    }

    /// Stop and throw the take away.
    pub fn discard(self) {
        if let Ok((tmp, out, wavs, _, _, _)) = self.stop_and_collect() {
            for p in [tmp, out].into_iter().chain(wavs) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

fn fit(img: RgbaImage, w: u32, h: u32) -> RgbaImage {
    if img.width() == w && img.height() == h {
        return img;
    }
    let mut out = RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 255]));
    image::imageops::overlay(&mut out, &img, 0, 0);
    out
}

/// Treat a BGRA frame as an RGBA image without copying (the effects are channel-order agnostic).
fn frame_as_img(buf: Vec<u8>, w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_raw(w, h, buf).unwrap_or_else(|| RgbaImage::new(w, h))
}
/// RGBA image from the GDI fallback → BGRA bytes for FFmpeg.
fn rgba_to_bgra(img: RgbaImage) -> Vec<u8> {
    let mut v = img.into_raw();
    for p in v.chunks_exact_mut(4) { p.swap(0, 2); }
    v
}

/// The encoder to use: "auto" picks the best hardware encoder found on this PC (much lighter on the CPU), else x264.
pub fn resolve_encoder(o: &Opts) -> String {
    if o.encoder == "auto" || o.encoder.is_empty() {
        let found = crate::media::detect_encoders();
        for e in ["nvenc", "qsv", "amf"] { if found.iter().any(|f| f == e) { return e.to_string(); } }
        return "cpu".into();
    }
    o.encoder.clone()
}

fn video_loop(o: Opts, stop: Arc<AtomicBool>, paused: Arc<AtomicBool>, active_ms: Arc<AtomicU64>, path: PathBuf, fx: Arc<Mutex<FxCfg>>, clog: Arc<Mutex<Vec<[f64; 4]>>>, perf: Arc<Perf>, ready: &Sender<Result<(), String>>) -> Result<(), String> {
    let fps = match o.fps {
        24 => 24,
        60 => 60,
        _ => 30,
    };
    let crf = match o.quality.as_str() {
        "small" => "28",
        "high" => "18",
        "max" => "14",
        _ => "23",
    };
    let cap = open_source(&o)?;

    // ---- capture backend: DXGI desktop duplication for screen / region (fast), xcap for single windows (and as fallback)
    let mut dup: Option<(FastCap, (u32, u32, u32, u32))> = None;
    let mut backend_name = "GDI (xcap)".to_string();
    match &cap {
        Cap::Mon(m) | Cap::Reg(m, _) if o.capture != "gdi" => {
            let (mx, my, mw, mh) = (m.x().unwrap_or(0), m.y().unwrap_or(0), m.width().unwrap_or(0), m.height().unwrap_or(0));
            let rect = match &cap { Cap::Reg(_, r) => (r.x.min(mw.saturating_sub(2)), r.y.min(mh.saturating_sub(2)), r.w.min(mw), r.h.min(mh)), _ => (0, 0, mw, mh) };
            match FastCap::new(mx, my, mw, mh) {
                Ok((mut d, name)) => {
                    // the first frame arrives immediately for a changing desktop; wait a little for a static one
                    let got = d.grab(600).unwrap_or(false);
                    let (dw, dh) = d.size();
                    if got && rect.0 + rect.2 <= dw && rect.1 + rect.3 <= dh {
                        backend_name = name.to_string();
                        dup = Some((d, rect));
                    } else {
                        eprintln!("[capture] {name} gave no first frame; using GDI");
                    }
                }
                Err(e) => eprintln!("[capture] fast capture unavailable ({e}); using GDI"),
            }
        }
        Cap::Win(win) if o.capture != "gdi" => {
            if let Ok(id) = win.id() {
                match FastCap::window(id as isize) {
                    Ok((mut d, name)) => {
                        let got = d.grab(800).unwrap_or(false);
                        let (dw, dh) = d.size();
                        if got && dw >= 2 && dh >= 2 {
                            backend_name = name.to_string();
                            dup = Some((d, (0, 0, dw, dh)));
                        } else {
                            eprintln!("[capture] window capture gave no first frame; using GDI");
                        }
                    }
                    Err(e) => eprintln!("[capture] window capture unavailable ({e}); using GDI"),
                }
            }
        }
        _ => {}
    }
    let (w, h, first_img) = if let Some((_, r)) = &dup {
        (r.2 & !1, r.3 & !1, None)
    } else {
        let first = grab(&cap)?;
        (first.width() & !1, first.height() & !1, Some(first))
    };
    if w < 2 || h < 2 {
        return Err("Nothing to capture (is the window minimized?)".into());
    }
    let enc = resolve_encoder(&o);
    *perf.backend.lock().unwrap() = backend_name;
    *perf.encoder.lock().unwrap() = enc.clone();
    *perf.info.lock().unwrap() = serde_json::json!({ "fps": fps, "w": w, "h": h });

    let mut cmd = ffmpeg_cmd();
    cmd.args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", &format!("{w}x{h}"), "-framerate", &fps.to_string(), "-i", "-"]);
    if o.scale_h >= 240 && h > o.scale_h {
        cmd.args(["-vf", &format!("scale=-2:{}:flags=fast_bilinear", o.scale_h & !1)]);
    }
    let mut o2 = o.clone();
    o2.encoder = enc;
    let mut ff = cmd
        .args(enc_args(&o2, crf, fps))
        .arg(&path)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| FFMPEG_MISSING.to_string())?;
    let mut stdin = ff.stdin.take().ok_or("ffmpeg stdin unavailable")?;
    #[cfg(windows)]
    let ff_handle = { use std::os::windows::io::AsRawHandle; Some(ff.as_raw_handle() as isize) };
    #[cfg(not(windows))]
    let ff_handle: Option<isize> = None;
    let _sampler = crate::perf::spawn_sampler(perf.clone(), stop.clone(), ff_handle);

    // ---- writer thread: pushes whole frames into FFmpeg so a slow encoder never blocks capture bookkeeping
    let (ftx, frx) = std::sync::mpsc::sync_channel::<Arc<Vec<u8>>>(8);
    let pw = perf.clone();
    let warm = Arc::new(AtomicBool::new(false));
    let warm_w = warm.clone();
    let writer = std::thread::spawn(move || {
        let mut n = 0u32;
        while let Ok(f) = frx.recv() {
            let t = Instant::now();
            if stdin.write_all(&f).is_err() { break; }
            n += 1;
            // the 2nd write only returns once the encoder has opened and is consuming frames
            if n == 12 { warm_w.store(true, Ordering::Relaxed); } else if n > 12 { pw.write_us.fetch_add(t.elapsed().as_micros() as u64, Ordering::Relaxed); }
        }
    });

    let mut paused_total = Duration::ZERO;
    let mut pause_began: Option<Instant> = None;
    let mut written: u64 = 0;
    let mut rt = FxRuntime::default();
    let mut buf: Vec<u8> = Vec::new();
    let mut cur: Option<Arc<Vec<u8>>> = None;
    if let Some(img) = first_img { buf = rgba_to_bgra(fit(img, w, h)); cur = Some(Arc::new(buf.clone())); perf.grabbed.fetch_add(1, Ordering::Relaxed); }
    else if let Some((d, r)) = &dup { d.crop_into(r.0, r.1, w, h, &mut buf); cur = Some(Arc::new(buf.clone())); perf.grabbed.fetch_add(1, Ordering::Relaxed); }
    // warm-up: push the first frame and wait until the encoder has consumed it (hardware encoders need ~1 s to start),
    // then start the clock and let audio begin, so nothing stutters or drifts at the start of the recording.
    if let Some(f) = &cur {
        for _ in 0..12 { let _ = ftx.send(f.clone()); }
        let t = Instant::now();
        while !warm.load(Ordering::Relaxed) && t.elapsed() < Duration::from_secs(10) && !stop.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(5)); }
        perf.written.fetch_add(12, Ordering::Relaxed);
        written = 12;
    }
    let _ = ready.send(Ok(()));
    let start = Instant::now();
    let frame_ms = 1000.0 / fps as f64;
    while !stop.load(Ordering::Relaxed) {
        if paused.load(Ordering::Relaxed) {
            pause_began.get_or_insert_with(Instant::now);
            std::thread::sleep(Duration::from_millis(25));
            continue;
        }
        if let Some(p) = pause_began.take() {
            paused_total += p.elapsed();
        }
        let (ox, oy) = origin(&cap);
        let cursor_raw = cursor_state();
        let cfg = fx.lock().map(|g| g.clone()).unwrap_or_default();
        let needs_processing = o.cursor || !rt.idle(&cfg);
        let active = start.elapsed().saturating_sub(paused_total);
        let next_due_ms = ((written + 1) as f64 * frame_ms - active.as_secs_f64() * 1000.0).max(0.0);

        // ---- capture
        let tg = Instant::now();
        let mut fresh = false;
        let mut lost = false;
        if let Some((d, r)) = dup.as_mut() {
            let wait = if needs_processing { 1 } else { next_due_ms.ceil().clamp(1.0, 10.0) as u32 };
            match d.grab(wait) {
                Ok(true) => fresh = true,
                Ok(false) => {}
                Err(_) => lost = true,
            }
            if !lost && (fresh || (needs_processing && next_due_ms <= 1.0)) { d.crop_into(r.0, r.1, w, h, &mut buf); fresh = true; }
        } else {
            match grab(&cap) {
                Ok(i) => { buf = rgba_to_bgra(fit(i, w, h)); fresh = true; }
                Err(_) => { std::thread::sleep(Duration::from_millis(30)); continue; }
            }
        }
        if lost {
            // display mode change / secure desktop: fall back to GDI capture for the rest of the recording
            dup = None;
            continue;
        }
        if fresh {
            perf.grab_us.fetch_add(tg.elapsed().as_micros() as u64, Ordering::Relaxed);
            let mut frame = std::mem::take(&mut buf);
            if needs_processing {
                let mut img = frame_as_img(frame, w, h);
                let mut cs = cursor_raw.map(|(cx, cy, down)| (cx - ox, cy - oy, down));
                if !rt.idle(&cfg) {
                    let (i2, c2) = fx::apply(img, &cfg, &mut rt, cs);
                    img = i2;
                    cs = c2;
                }
                if o.cursor { if let Some((cx, cy, down)) = cs { draw_cursor(&mut img, cx, cy, down, &o); } }
                frame = img.into_raw();
            }
            cur = Some(Arc::new(frame));
            perf.grabbed.fetch_add(1, Ordering::Relaxed);
            buf = Vec::new();
        }

        active_ms.store(active.as_millis() as u64, Ordering::Relaxed);
        if let Some((cx, cy, down)) = cursor_raw {
            if written % 3 == 0 {
                if let Ok(mut l) = clog.lock() {
                    l.push([active.as_millis() as f64, (cx as f64 - ox as f64) / w as f64, (cy as f64 - oy as f64) / h as f64, if down { 1.0 } else { 0.0 }]);
                }
            }
        }
        // ---- deliver frames on the clock; if capture fell behind, the latest frame is repeated so timing stays exact
        let due = (active.as_secs_f64() * fps as f64) as u64;
        if let Some(f) = &cur {
            if due > written {
                for k in 0..(due - written) {
                    if k > 0 { perf.repeats.fetch_add(1, Ordering::Relaxed); }
                    match ftx.try_send(f.clone()) {
                        Ok(()) => {}
                        Err(std::sync::mpsc::TrySendError::Full(f2)) => {
                            let t = Instant::now();
                            perf.stalls.fetch_add(1, Ordering::Relaxed);
                            if ftx.send(f2).is_err() { break; }
                            perf.stall_us.fetch_add(t.elapsed().as_micros() as u64, Ordering::Relaxed);
                        }
                        Err(_) => break,
                    }
                    perf.written.fetch_add(1, Ordering::Relaxed);
                }
                written = due;
            } else if dup.is_none() {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
    drop(ftx);
    let _ = writer.join();
    ff.wait().map_err(es)?;
    Ok(())
}

// ---------------------------------------------------------------- audio
struct Track {
    buf: Arc<Mutex<Vec<i16>>>,
    rate: u32,
    ch: u16,
    name: &'static str,
    _stream: cpal::Stream,
}

fn scale_sample(s: f32, gain: f32) -> i16 {
    (s * gain).clamp(-1.0, 1.0).mul_add(32767.0, 0.0) as i16
}

fn build_track(dev: &cpal::Device, loopback: bool, name: &'static str, paused: &Arc<AtomicBool>, muted: Option<Arc<AtomicBool>>, gain: f32) -> Result<Track, String> {
    let cfg = if loopback { dev.default_output_config() } else { dev.default_input_config() }.map_err(es)?;
    let (rate, ch, fmt) = (cfg.sample_rate().0, cfg.channels(), cfg.sample_format());
    let sc: cpal::StreamConfig = cfg.into();
    let buf = Arc::new(Mutex::new(Vec::<i16>::new()));
    let (b, p) = (buf.clone(), paused.clone());
    let m = muted.clone();
    let silent = move || m.as_ref().map(|m| m.load(Ordering::Relaxed)).unwrap_or(false);
    let err = |e| eprintln!("audio stream error: {e}");
    let stream = match fmt {
        cpal::SampleFormat::F32 => dev.build_input_stream(&sc, move |d: &[f32], _| {
            if !p.load(Ordering::Relaxed) {
                let mute = silent();
                b.lock().unwrap().extend(d.iter().map(|s| if mute { 0 } else { scale_sample(*s, gain) }));
            }
        }, err, None),
        cpal::SampleFormat::I16 => dev.build_input_stream(&sc, move |d: &[i16], _| {
            if !p.load(Ordering::Relaxed) {
                let mute = silent();
                b.lock().unwrap().extend(d.iter().map(|s| if mute { 0 } else { scale_sample(*s as f32 / 32768.0, gain) }));
            }
        }, err, None),
        cpal::SampleFormat::U16 => dev.build_input_stream(&sc, move |d: &[u16], _| {
            if !p.load(Ordering::Relaxed) {
                let mute = silent();
                b.lock().unwrap().extend(d.iter().map(|s| if mute { 0 } else { scale_sample((*s as f32 - 32768.0) / 32768.0, gain) }));
            }
        }, err, None),
        _ => return Err("unsupported audio format".into()),
    }
    .map_err(es)?;
    stream.play().map_err(es)?;
    Ok(Track { buf, rate, ch, name, _stream: stream })
}

pub fn output_device_names() -> Vec<String> {
    cpal::default_host().output_devices().map(|it| it.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

pub fn input_device_names() -> Vec<String> {
    cpal::default_host().input_devices().map(|it| it.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

fn audio_loop(stop: Arc<AtomicBool>, paused: Arc<AtomicBool>, muted: Arc<AtomicBool>, o: Opts, dir: PathBuf) -> Vec<PathBuf> {
    let host = cpal::default_host();
    let mut tracks: Vec<Track> = vec![];
    let pct = |v: u32| if v == 0 { 1.0 } else { v as f32 / 100.0 };
    if o.mic {
        let dev = o.mic_device.as_ref().and_then(|n| host.input_devices().ok()?.find(|d| d.name().ok().as_deref() == Some(n.as_str()))).or_else(|| host.default_input_device());
        match dev.ok_or("no microphone".to_string()).and_then(|d| build_track(&d, false, "mic", &paused, Some(muted.clone()), pct(o.mic_gain))) {
            Ok(t) => { if o.mic_delay_ms > 0 { let n = (t.rate as usize * t.ch as usize * o.mic_delay_ms as usize) / 1000; t.buf.lock().unwrap().resize(n, 0); } tracks.push(t) }
            Err(e) => eprintln!("mic unavailable: {e}"),
        }
    }
    if o.system {
        let dev = o.sys_device.as_ref().and_then(|n| host.output_devices().ok()?.find(|d| d.name().ok().as_deref() == Some(n.as_str()))).or_else(|| host.default_output_device());
        match dev.ok_or("no output device".to_string()).and_then(|d| build_track(&d, true, "sys", &paused, None, pct(o.sys_gain))) {
            Ok(t) => { if o.sys_delay_ms > 0 { let n = (t.rate as usize * t.ch as usize * o.sys_delay_ms as usize) / 1000; t.buf.lock().unwrap().resize(n, 0); } tracks.push(t) }
            Err(e) => eprintln!("system audio unavailable: {e}"),
        }
    }
    let start = Instant::now();
    let mut paused_total = Duration::ZERO;
    let mut pause_began: Option<Instant> = None;
    // Keep every track as long as the elapsed (unpaused) time, so a silent loopback
    // device or a late first callback cannot shift the audio against the video.
    let pad_to = |active: Duration, slack: f64, tracks: &[Track]| {
        for t in tracks {
            let expected = (active.as_secs_f64() * t.rate as f64) as usize * t.ch as usize;
            let slack = (slack * t.rate as f64) as usize * t.ch as usize;
            let mut b = t.buf.lock().unwrap();
            if b.len() + slack < expected {
                b.resize(expected, 0);
            }
        }
    };
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(10));
        if paused.load(Ordering::Relaxed) {
            pause_began.get_or_insert_with(Instant::now);
            continue;
        }
        if let Some(p) = pause_began.take() {
            paused_total += p.elapsed();
        }
        pad_to(start.elapsed().saturating_sub(paused_total), 0.05, &tracks);
    }
    let active = start.elapsed().saturating_sub(paused_total + pause_began.map(|p| p.elapsed()).unwrap_or_default());
    pad_to(active, 0.0, &tracks);
    let mut out = vec![];
    for t in tracks {
        let path = dir.join(format!("{}-{}.wav", t.name, stamp()));
        let spec = hound::WavSpec { channels: t.ch, sample_rate: t.rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let samples = std::mem::take(&mut *t.buf.lock().unwrap());
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        eprintln!("[audio] {} track: {} Hz, {} ch, {:.1}s, peak {}/32767", t.name, t.rate, t.ch, samples.len() as f64 / (t.rate as f64 * t.ch as f64), peak);
        drop(t); // stops the stream
        if let Ok(mut wr) = hound::WavWriter::create(&path, spec) {
            for s in &samples {
                let _ = wr.write_sample(*s);
            }
            if wr.finalize().is_ok() {
                out.push(path);
            }
        }
    }
    out
}

/// Video encoder arguments for the live recording (CPU or hardware, CRF or bitrate, keyframe interval).
fn enc_args(o: &Opts, crf: &str, fps: u64) -> Vec<String> {
    let mut v: Vec<String> = match o.encoder.as_str() {
        "nvenc" => vec!["-c:v", "h264_nvenc", "-preset", "p1", "-tune", "ll", "-cq", crf, "-b:v", "0"],
        "qsv" => vec!["-c:v", "h264_qsv", "-preset", "veryfast", "-global_quality", crf],
        "amf" => vec!["-c:v", "h264_amf", "-quality", "speed", "-rc", "cqp", "-qp_i", crf, "-qp_p", crf],
        _ => vec!["-c:v", "libx264", "-preset", "ultrafast", "-crf", crf],
    }
    .into_iter()
    .map(String::from)
    .collect();
    if o.bitrate_kbps > 0 {
        let mut out = vec![];
        let mut i = 0;
        while i < v.len() {
            if ["-crf", "-cq", "-global_quality", "-qp_i", "-qp_p", "-b:v", "-rc"].contains(&v[i].as_str()) {
                i += 2;
                continue;
            }
            out.push(v[i].clone());
            i += 1;
        }
        let k = o.bitrate_kbps;
        out.extend(["-b:v".to_string(), format!("{k}k"), "-maxrate".into(), format!("{}k", k * 3 / 2), "-bufsize".into(), format!("{}k", k * 2)]);
        v = out;
    }
    if o.gop_sec > 0 {
        v.extend(["-g".to_string(), (fps * o.gop_sec as u64).to_string()]);
    }
    let pix = if o.encoder == "qsv" { "nv12" } else { "yuv420p" };
    v.extend(["-pix_fmt".to_string(), pix.to_string(), "-movflags".into(), "+frag_keyframe+empty_moov+default_base_moof".into()]);
    v
}

/// Expand {date} {time} {mode} {preset} using the local clock.
fn render_name(o: &Opts) -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    let date = format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay);
    let time = format!("{:02}-{:02}-{:02}", t.wHour, t.wMinute, t.wSecond);
    let tpl = if o.name_template.trim().is_empty() { "Recording {date} {time}".to_string() } else { o.name_template.clone() };
    let name = tpl.replace("{date}", &date).replace("{time}", &time).replace("{mode}", &o.mode).replace("{preset}", &o.preset_name);
    crate::media::clean_name(&name)
}

#[cfg(test)]
mod bench {
    use super::*;
    /// Measures how fast one frame can be captured with xcap (run: cargo test --lib bench_capture -- --ignored --nocapture).
    #[test]
    #[ignore]
    fn bench_capture() {
        let mut mons = monitors().unwrap();
        let m = mons.swap_remove(0);
        let mut times = vec![];
        for _ in 0..40 { let t = Instant::now(); let img = m.capture_image().unwrap(); let _ = img.width(); times.push(t.elapsed().as_secs_f64() * 1000.0); }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("xcap capture_image: min {:.1} ms, median {:.1} ms, p90 {:.1} ms  -> max {:.0} fps", times[0], times[20], times[36], 1000.0 / times[20]);
    }

    #[test]
    #[ignore]
    fn bench_dxgi() {
        let mons = monitors().unwrap();
        let m = &mons[0];
        let (mx, my, mw, mh) = (m.x().unwrap(), m.y().unwrap(), m.width().unwrap(), m.height().unwrap());
        println!("monitor {mx},{my} {mw}x{mh}");
        let mut d = match crate::dxgi::Dup::new(mx, my, mw, mh) { Ok(d) => d, Err(e) => { println!("DXGI init failed: {e}"); return; } };
        let first = d.grab(500);
        println!("first grab: {first:?}");
        let mut times = vec![];
        for _ in 0..60 { let t = Instant::now(); let r = d.grab(30); times.push((t.elapsed().as_secs_f64() * 1000.0, r.clone().unwrap_or(false))); }
        let fresh = times.iter().filter(|t| t.1).count();
        let avg: f64 = times.iter().filter(|t| t.1).map(|t| t.0).sum::<f64>() / fresh.max(1) as f64;
        println!("DXGI: {fresh}/60 fresh frames, avg {avg:.1} ms per fresh frame");
    }

    #[test]
    #[ignore]
    fn bench_wgc() {
        let mons = monitors().unwrap();
        let m = &mons[0];
        let (mx, my, mw, mh) = (m.x().unwrap(), m.y().unwrap(), m.width().unwrap(), m.height().unwrap());
        let (mut d, name) = crate::dxgi::FastCap::new(mx, my, mw, mh).unwrap();
        println!("backend {name}");
        let t0 = Instant::now();
        let (mut fresh, mut distinct, mut last_sum) = (0, 0, 0u64);
        let mut buf = Vec::new();
        while t0.elapsed().as_secs() < 5 {
            if d.grab(20).unwrap_or(false) {
                fresh += 1;
                d.crop_into(0, 0, 1920, 1080, &mut buf);
                let sum: u64 = buf.iter().step_by(1009).map(|b| *b as u64).sum();
                if sum != last_sum { distinct += 1; last_sum = sum; }
            }
        }
        println!("WGC 5 s: {fresh} fresh frames, {distinct} distinct images -> {:.0} fps fresh, {:.0} fps distinct", fresh as f64 / 5.0, distinct as f64 / 5.0);
    }

    #[test]
    #[ignore]
    fn bench_compare() {
        let mons = monitors().unwrap();
        let m = &mons[0];
        let sum_of = |b: &[u8]| -> u64 { let mut h = 1469598103934665603u64; for c in b.chunks_exact(8) { h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(1099511628211); } h };
        for round in 0..2 {
            let t0 = Instant::now();
            let (mut n, mut distinct, mut last) = (0, 0, 0u64);
            while t0.elapsed().as_secs() < 3 { let img = m.capture_image().unwrap(); n += 1; let s = sum_of(img.as_raw()); if s != last { distinct += 1; last = s; } }
            println!("round {round} GDI : {n} grabs, {distinct} distinct -> {:.0} grabs/s, {:.0} distinct/s", n as f64 / 3.0, distinct as f64 / 3.0);
            let (mut d, _) = crate::dxgi::FastCap::new(m.x().unwrap(), m.y().unwrap(), m.width().unwrap(), m.height().unwrap()).unwrap();
            let t0 = Instant::now();
            let (mut n, mut distinct, mut last) = (0, 0, 0u64);
            while t0.elapsed().as_secs() < 3 { if d.grab(20).unwrap_or(false) { n += 1; let mut buf = Vec::new(); d.crop_into(0, 0, 1920, 1080, &mut buf); let s = sum_of(&buf); if s != last { distinct += 1; last = s; } } }
            println!("round {round} WGC : {n} frames, {distinct} distinct -> {:.0} frames/s, {:.0} distinct/s", n as f64 / 3.0, distinct as f64 / 3.0);
        }
    }

    #[test]
    #[ignore]
    fn bench_fx() {
        let (w, h) = (1920u32, 1080u32);
        let buf: Vec<u8> = (0..(w * h * 4) as usize).map(|i| (i * 7 % 251) as u8).collect();
        let t = |label: &str, f: &mut dyn FnMut()| { let t0 = Instant::now(); for _ in 0..5 { f(); } println!("{label}: {:.1} ms", t0.elapsed().as_secs_f64() * 200.0); };
        let img = frame_as_img(buf.clone(), w, h);
                let mut rt = FxRuntime::default();
        let cfg_zoom = FxCfg { zoom: "always".into(), ..Default::default() };
        t("fx zoom always (crop+resize)", &mut || { let _ = fx::apply(img.clone(), &cfg_zoom, &mut rt, Some((960, 540, false))); });
        let mut rt2 = FxRuntime::default();
        let cfg_dim = FxCfg { focus: "dim".into(), ..Default::default() };
        t("fx focus dim", &mut || { let _ = fx::apply(img.clone(), &cfg_dim, &mut rt2, Some((960, 540, false))); });
        let mut rt3 = FxRuntime::default();
        let cfg_blur = FxCfg { focus: "blur".into(), ..Default::default() };
        t("fx focus blur", &mut || { let _ = fx::apply(img.clone(), &cfg_blur, &mut rt3, Some((960, 540, false))); });
        let o = Opts { cursor: true, ..Default::default() };
        let mut im2 = img.clone();
        t("draw_cursor", &mut || { draw_cursor(&mut im2, 900, 500, false, &o); });
    }
}
