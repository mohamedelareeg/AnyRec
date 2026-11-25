//! Studio: importing media, project files, and rendering a multi-track project with FFmpeg.
use crate::{media, util::*};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Stdio,
};
use tauri::{AppHandle, Emitter};

fn studio_dir() -> PathBuf {
    let d = data_dir().join("studio");
    let _ = fs::create_dir_all(&d);
    d
}

/// Files the webview may read through the asset protocol (the recordings folder and AnyRec's data folder).
pub fn allowed(p: &Path) -> bool {
    let canon = |x: &Path| fs::canonicalize(x).unwrap_or_else(|_| x.to_path_buf());
    let c = canon(p);
    c.starts_with(canon(&media_dir())) || c.starts_with(canon(&data_dir()))
}

// ------------------------------------------------------------------ importing
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub path: String,
    pub name: String,
    pub kind: &'static str,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub has_audio: bool,
}

fn kind_of(ext: &str) -> Option<&'static str> {
    match ext {
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "wmv" | "flv" | "gif" | "mpg" | "mpeg" => Some("video"),
        "png" | "jpg" | "jpeg" | "bmp" | "webp" | "tif" | "tiff" => Some("image"),
        "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma" => Some("audio"),
        _ => None,
    }
}

/// Link (or copy) a file into AnyRec's data folder so the Studio can preview it, and describe it.
pub fn import(paths: &[String], dest_sub: &str) -> Result<Vec<Imported>, String> {
    let dir = data_dir().join(dest_sub);
    let _ = fs::create_dir_all(&dir);
    let mut out = vec![];
    for p in paths {
        let src = PathBuf::from(p);
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let Some(kind) = kind_of(&ext) else { continue };
        let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let dest = if allowed(&src) { src.clone() } else {
            let d = dir.join(format!("{}-{}", stamp(), name));
            if fs::hard_link(&src, &d).is_err() {
                fs::copy(&src, &d).map_err(es)?;
            }
            d
        };
        let mut info = Imported { path: dest.to_string_lossy().to_string(), name, kind, duration: 0.0, width: 0, height: 0, has_audio: false };
        if let Ok(pr) = media::probe(&dest) {
            info.duration = pr.duration;
            info.width = pr.width;
            info.height = pr.height;
            info.has_audio = pr.has_audio;
        }
        if kind == "image" {
            info.duration = 5.0;
        }
        out.push(info);
    }
    Ok(out)
}

// ------------------------------------------------------------------ projects on disk
pub fn save_project(id: &str, project: &serde_json::Value) -> Result<(), String> {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    fs::write(studio_dir().join(format!("{id}.json")), serde_json::to_string(project).map_err(es)?).map_err(es)
}

pub fn load_project(id: &str) -> Result<serde_json::Value, String> {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    serde_json::from_str(&fs::read_to_string(studio_dir().join(format!("{id}.json"))).map_err(es)?).map_err(es)
}

pub fn list_projects() -> Vec<serde_json::Value> {
    let mut out: Vec<(std::time::SystemTime, serde_json::Value)> = fs::read_dir(studio_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
        .filter_map(|e| {
            let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(e.path()).ok()?).ok()?;
            Some((e.metadata().ok()?.modified().ok()?, serde_json::json!({ "id": v["id"], "name": v["name"], "modified": 0, "clips": v["clips"].as_array().map(|a| a.len()).unwrap_or(0) })))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, v)| v).collect()
}

pub fn delete_project(id: &str) {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let _ = fs::remove_file(studio_dir().join(format!("{id}.json")));
}

// ------------------------------------------------------------------ rendering
fn d100() -> f64 { 100.0 }
fn d1() -> f64 { 1.0 }
fn d03() -> f64 { 0.3 }
fn d01() -> f64 { 0.1 }

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct ClipFx {
    pub brightness: f64,
    #[serde(default = "d100")]
    pub contrast: f64,
    #[serde(default = "d100")]
    pub saturation: f64,
    pub blur: f64,
    pub hue: f64,
    pub gray: bool,
    pub sepia: f64,
    pub vignette: f64,
    pub sharpen: f64,
    pub grain: f64,
    pub rgbsplit: f64,
    pub invert: bool,
    pub chroma_on: bool,
    pub chroma_color: String,
    #[serde(default = "d03")]
    pub chroma_sim: f64,
    #[serde(default = "d01")]
    pub chroma_blend: f64,
}

#[derive(Deserialize, Default, Clone)]
pub struct Key {
    pub t: f64, // seconds from the start of the clip
    pub v: f64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Keys {
    pub x: Vec<Key>,
    pub y: Vec<Key>,
    pub scale: Vec<Key>,
    pub rotation: Vec<Key>,
    pub opacity: Vec<Key>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioFx {
    pub voice: bool,    // high-pass + de-noise + compressor + presence EQ
    pub gate: bool,     // noise gate
    pub compress: bool, // compressor
    pub bass: f64,      // dB
    pub treble: f64,    // dB
    pub duck: bool,     // this clip is music that dips under all other audio
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct MaskCfg {
    pub shape: String, // "" | rect | ellipse | squircle
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub feather: f64,
    pub invert: bool,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct PClip {
    pub mask: MaskCfg,
    pub keys: Keys,
    pub afx: AudioFx,
    pub kind: String, // video | image | audio | text | shape
    pub path: String,
    pub start: f64,
    pub dur: f64,
    pub src_in: f64,
    #[serde(default = "d1")]
    pub speed: f64,
    #[serde(default = "d1")]
    pub volume: f64,
    pub muted: bool,
    #[serde(default = "d1")]
    pub opacity: f64,
    pub x: f64,
    pub y: f64,
    #[serde(default = "d1")]
    pub scale: f64,
    pub rotation: f64,
    pub flip_h: bool,
    pub fade_in: f64,
    pub fade_out: f64,
    pub fx: ClipFx,
    pub crop: Vec<f64>,
    pub has_audio: bool,
    pub anim_in: String,
    pub blend: String,
    // text
    pub text: String,
    pub font: String,
    pub size: f64,
    pub color: String,
    pub bg: String,
    pub bold: bool,
    pub shadow: bool,
    // shape
    pub w: f64,
    pub h: f64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Project {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bg: String,
    pub clips: Vec<PClip>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RenderOpts {
    pub name: String,
    pub format: String, // mp4 | gif | mp3
    pub crf: u32,
    pub scale_h: u32,
    pub fps: u32,
    pub audio_kbps: u32,
    /// Normalise loudness to -14 LUFS (YouTube / streaming standard).
    pub normalize: bool,
    /// "cpu" (default) | "nvenc" | "qsv" | "amf"
    pub encoder: String,
}

fn font_file(name: &str, bold: bool) -> String {
    let f = match (name.to_lowercase().as_str(), bold) {
        ("arial", false) => "arial.ttf", ("arial", true) => "arialbd.ttf",
        ("impact", _) => "impact.ttf", ("comic sans ms", _) => "comic.ttf", ("consolas", false) => "consola.ttf", ("consolas", true) => "consolab.ttf",
        ("georgia", false) => "georgia.ttf", ("georgia", true) => "georgiab.ttf", ("times new roman", false) => "times.ttf", ("times new roman", true) => "timesbd.ttf",
        ("verdana", false) => "verdana.ttf", ("verdana", true) => "verdanab.ttf", ("trebuchet ms", false) => "trebuc.ttf", ("trebuchet ms", true) => "trebucbd.ttf",
        (_, false) => "segoeui.ttf", (_, true) => "segoeuib.ttf",
    };
    format!("C\\:/Windows/Fonts/{f}")
}

fn hex(c: &str, default: &str) -> String {
    let t = c.trim_start_matches('#');
    if t.len() == 6 && t.chars().all(|x| x.is_ascii_hexdigit()) { format!("0x{t}") } else { default.to_string() }
}

/// Piecewise-linear animation as an FFmpeg expression over the timeline time `t`.
/// `keys` are relative to the clip start `s`; `base` is used when there are no keys.
fn kf_expr(keys: &[Key], s: f64, base: f64, var: &str) -> String {
    if keys.is_empty() { return format!("{base:.5}"); }
    let mut k: Vec<&Key> = keys.iter().collect();
    k.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
    let mut e = format!("{:.5}", k[k.len() - 1].v);
    for i in (0..k.len() - 1).rev() {
        let (a, b) = (k[i], k[i + 1]);
        let (ta, tb) = (s + a.t, s + b.t);
        let span = (tb - ta).max(0.0001);
        e = format!("if(lt({var}\\,{tb:.4})\\,{:.5}+({:.5}-({:.5}))*({var}-{ta:.4})/{span:.4}\\,{e})", a.v, b.v, a.v);
    }
    format!("if(lt({var}\\,{:.4})\\,{:.5}\\,{e})", s + k[0].t, k[0].v)
}

fn atempo(speed: f64) -> String {
    let mut s = speed.clamp(0.25, 4.0);
    let mut parts = vec![];
    while s > 2.0 { parts.push("atempo=2.0".to_string()); s /= 2.0; }
    while s < 0.5 { parts.push("atempo=0.5".to_string()); s /= 0.5; }
    parts.push(format!("atempo={s:.4}"));
    parts.join(",")
}

pub fn render(app: &AppHandle, p: Project, o: RenderOpts) -> Result<String, String> {
    let (cw, ch) = (p.width.max(64) & !1, p.height.max(64) & !1);
    let fps = if p.fps == 0 { 30 } else { p.fps };
    let clips: Vec<&PClip> = p.clips.iter().filter(|c| c.dur > 0.04).collect();
    if clips.is_empty() {
        return Err("The timeline is empty — add a clip first".into());
    }
    let total = clips.iter().map(|c| c.start + c.dur).fold(0.0, f64::max).max(0.1);
    let fmt = if o.format.is_empty() { "mp4" } else { o.format.as_str() };
    let stem = if o.name.trim().is_empty() { "Studio export".to_string() } else { media::clean_name(&o.name) };
    let out = media::unique_path(&stem, fmt);

    // --- inputs (each file once) ---
    let mut inputs: Vec<String> = vec![];
    let mut idx_of = |path: &str| -> usize {
        if let Some(i) = inputs.iter().position(|x| x == path) { return i; }
        inputs.push(path.to_string());
        inputs.len() - 1
    };
    let mut graph: Vec<String> = vec![];
    graph.push(format!("color=c={}:s={cw}x{ch}:r={fps}:d={total:.3}[b0]", hex(&p.bg, "0x000000")));
    let mut cur = "b0".to_string();
    let mut alabels: Vec<String> = vec![];
    let mut dlabels: Vec<String> = vec![];
    let mut n = 0;
    let mut text_files: Vec<PathBuf> = vec![];

    for c in &clips {
        let (s, e) = (c.start, c.start + c.dur);
        let speed = if c.speed > 0.0 { c.speed.clamp(0.1, 8.0) } else { 1.0 };
        if c.kind == "video" || c.kind == "image" {
            let i = idx_of(&c.path);
            let mut f: Vec<String> = vec![];
            if c.kind == "video" {
                f.push(format!("trim=start={:.3}:end={:.3}", c.src_in, c.src_in + c.dur * speed));
                f.push(format!("setpts=(PTS-STARTPTS)/{speed:.4}"));
            } else {
                f.push(format!("trim=duration={:.3}", c.dur));
                f.push("setpts=PTS-STARTPTS".into());
            }
            f.push(format!("fps={fps}"));
            if c.crop.len() == 4 && c.crop.iter().any(|v| *v > 0.001) {
                f.push(format!("crop=iw*{:.4}:ih*{:.4}:iw*{:.4}:ih*{:.4}", (1.0 - c.crop[0] - c.crop[2]).max(0.05), (1.0 - c.crop[1] - c.crop[3]).max(0.05), c.crop[0], c.crop[1]));
            }
            let m = &c.mask;
            if matches!(m.shape.as_str(), "rect" | "ellipse" | "squircle") {
                let (cx, cy, rw, rh) = (m.x.clamp(0.0, 1.0), m.y.clamp(0.0, 1.0), m.w.clamp(0.02, 2.0), m.h.clamp(0.02, 2.0));
                let (dx, dy) = (format!("(X-W*{cx:.4})/(W*{rw:.4}/2)"), format!("(Y-H*{cy:.4})/(H*{rh:.4}/2)"));
                let d = match m.shape.as_str() {
                    "ellipse" => format!("hypot({dx}\\,{dy})"),
                    "squircle" => format!("pow(pow(abs({dx})\\,4)+pow(abs({dy})\\,4)\\,0.25)"),
                    _ => format!("max(abs({dx})\\,abs({dy}))"),
                };
                let fth = m.feather.clamp(0.0, 1.0).max(0.004);
                let inside = format!("clip((1-{d})/{fth:.4}\\,0\\,1)");
                let mk = if m.invert { format!("(1-{inside})") } else { inside };
                f.push("format=rgba".into());
                f.push(format!("geq=r='r(X\\,Y)':g='g(X\\,Y)':b='b(X\\,Y)':a='alpha(X\\,Y)*{mk}'"));
            }
            let rot_first = !c.keys.rotation.is_empty() && !c.keys.scale.is_empty();
            if rot_first {
                // A rotated frame that is also being scaled would change size twice; rotate into a fixed square first,
                // then animate the scale (the square is ~1.2x the source, so shrink the scale range to compensate).
                let e = kf_expr(&c.keys.rotation, 0.0, c.rotation, "t");
                f.push("format=rgba".into());
                f.push(format!("rotate=a='({e})*PI/180':ow='hypot(iw\\,ih)':oh='hypot(iw\\,ih)':c=none"));
            }
            let sc = c.scale.clamp(0.05, 8.0) * if rot_first { 0.8 } else { 1.0 };
            if c.keys.scale.is_empty() {
                f.push(format!("scale=w='trunc(min({cw}/iw\\,{ch}/ih)*{sc:.4}*iw/2)*2':h='trunc(min({cw}/iw\\,{ch}/ih)*{sc:.4}*ih/2)*2'"));
            } else {
                let e = kf_expr(&c.keys.scale.iter().map(|k| Key { t: k.t, v: k.v * if rot_first { 0.8 } else { 1.0 } }).collect::<Vec<_>>(), 0.0, sc, "t");
                f.push(format!("scale=w='trunc(min({cw}/iw\\,{ch}/ih)*({e})*iw/2)*2':h='trunc(min({cw}/iw\\,{ch}/ih)*({e})*ih/2)*2':eval=frame"));
            }
            f.push("format=rgba".into());
            let fx = &c.fx;
            if fx.chroma_on {
                f.push(format!("colorkey=color={}:similarity={:.3}:blend={:.3}", hex(&fx.chroma_color, "0x00ff00"), fx.chroma_sim.clamp(0.01, 1.0), fx.chroma_blend.clamp(0.0, 1.0)));
            }
            if fx.brightness.abs() > 0.5 || (fx.contrast - 100.0).abs() > 0.5 || (fx.saturation - 100.0).abs() > 0.5 {
                f.push(format!("eq=brightness={:.3}:contrast={:.3}:saturation={:.3}", fx.brightness / 100.0, fx.contrast / 100.0, fx.saturation / 100.0));
            }
            if fx.hue.abs() > 0.5 { f.push(format!("hue=h={:.1}", fx.hue)); }
            if fx.gray { f.push("hue=s=0".into()); }
            if fx.sepia > 0.5 {
                let k = (fx.sepia / 100.0).clamp(0.0, 1.0);
                f.push(format!("colorchannelmixer={:.3}:{:.3}:{:.3}:0:{:.3}:{:.3}:{:.3}:0:{:.3}:{:.3}:{:.3}", 1.0 - k + 0.393 * k, 0.769 * k, 0.189 * k, 0.349 * k, 1.0 - k + 0.686 * k, 0.168 * k, 0.272 * k, 0.534 * k, 1.0 - k + 0.131 * k));
            }
            if fx.blur > 0.3 { f.push(format!("gblur=sigma={:.2}", fx.blur)); }
            if fx.vignette > 0.5 { f.push("vignette=angle=PI/4".into()); }
            if fx.sharpen > 0.5 { f.push(format!("unsharp=5:5:{:.2}:5:5:0", (fx.sharpen / 100.0 * 2.5).clamp(0.0, 3.0))); }
            if fx.grain > 0.5 { f.push(format!("noise=alls={:.0}:allf=t+u", fx.grain.clamp(0.0, 60.0))); }
            if fx.rgbsplit > 0.5 { f.push(format!("rgbashift=rh={n:.0}:bh=-{n:.0}:rv={m:.0}:bv=-{m:.0}", n = fx.rgbsplit, m = (fx.rgbsplit / 3.0).round())); }
            if fx.invert { f.push("negate".into()); }
            if c.flip_h { f.push("hflip".into()); }
            if rot_first {
                // already rotated before scaling
            } else if !c.keys.rotation.is_empty() {
                let e = kf_expr(&c.keys.rotation, 0.0, c.rotation, "t");
                f.push(format!("rotate=a='({e})*PI/180':ow='hypot(iw\\,ih)':oh='hypot(iw\\,ih)':c=none"));
            } else if c.rotation.abs() > 0.1 { f.push(format!("rotate={r}*PI/180:ow='rotw({r}*PI/180)':oh='roth({r}*PI/180)':c=none", r = c.rotation)); }
            if !c.keys.opacity.is_empty() {
                let e = kf_expr(&c.keys.opacity, 0.0, c.opacity, "T");
                f.push(format!("geq=r='r(X\\,Y)':g='g(X\\,Y)':b='b(X\\,Y)':a='alpha(X\\,Y)*clip({e}\\,0\\,1)'"));
            } else if c.opacity < 0.999 { f.push(format!("colorchannelmixer=aa={:.3}", c.opacity.clamp(0.0, 1.0))); }
            if c.fade_in > 0.01 { f.push(format!("fade=t=in:st=0:d={:.3}:alpha=1", c.fade_in)); }
            if c.fade_out > 0.01 { f.push(format!("fade=t=out:st={:.3}:d={:.3}:alpha=1", (c.dur - c.fade_out).max(0.0), c.fade_out)); }
            f.push(format!("setpts=PTS+{s:.3}/TB"));
            graph.push(format!("[{i}:v]{}[v{n}]", f.join(",")));
            let (xo, yo) = (c.x * cw as f64, c.y * ch as f64);
            let (xf, yf) = if c.keys.x.is_empty() && c.keys.y.is_empty() {
                (format!("(W-w)/2+({xo:.1})"), format!("(H-h)/2+({yo:.1})"))
            } else {
                (format!("(W-w)/2+({cw})*({})", kf_expr(&c.keys.x, s, c.x, "t")), format!("(H-h)/2+({ch})*({})", kf_expr(&c.keys.y, s, c.y, "t")))
            };
            let prog = format!("min(1\\,max(0\\,(t-{s:.3})/0.45))");
            let (xe, ye) = match c.anim_in.as_str() {
                "slide-left" => (format!("{xf}+(1-{prog})*(-(W+w)/2)"), yf.clone()),
                "slide-right" => (format!("{xf}+(1-{prog})*((W+w)/2)"), yf.clone()),
                "slide-up" => (xf.clone(), format!("{yf}+(1-{prog})*((H+h)/2)")),
                "slide-down" => (xf.clone(), format!("{yf}+(1-{prog})*(-(H+h)/2)")),
                _ => (xf, yf),
            };
            let mode = match c.blend.as_str() { "screen" | "multiply" | "overlay" | "lighten" | "darken" | "addition" | "difference" | "softlight" | "hardlight" | "dodge" | "burn" => c.blend.as_str(), _ => "" };
            if mode.is_empty() {
                graph.push(format!("[{cur}][v{n}]overlay=x='{xe}':y='{ye}':enable='between(t,{s:.3},{e:.3})':eof_action=pass[b{}]", n + 1));
            } else {
                // blend modes need a full-size layer: place the clip on a neutral colour for the mode, then blend that over the picture
                let neutral = match mode { "multiply" | "darken" | "burn" => "white", "overlay" | "softlight" | "hardlight" => "0x808080", _ => "black" };
                let fm = match mode { "dodge" => "dodge", "burn" => "burn", m => m };
                graph.push(format!("color=c={neutral}:s={cw}x{ch}:r={fps}:d={total:.3},format=rgba[nb{n}]"));
                graph.push(format!("[nb{n}][v{n}]overlay=x='{xe}':y='{ye}':eof_action=pass:format=rgb,format=gbrp[ly{n}]"));
                graph.push(format!("[{cur}]format=gbrp[cb{n}]"));
                graph.push(format!("[cb{n}][ly{n}]blend=all_mode={fm}:enable='between(t,{s:.3},{e:.3})',format=rgba[b{}]", n + 1));
            }
            cur = format!("b{}", n + 1);
            n += 1;
        } else if c.kind == "text" {
            let tf = cache_dir().join(format!("txt-{}-{n}.txt", stamp()));
            fs::write(&tf, c.text.replace('\r', "")).map_err(es)?;
            let tfp = tf.to_string_lossy().replace('\\', "/").replace(':', "\\:");
            text_files.push(tf);
            let size = if c.size > 0.0 { c.size } else { 64.0 };
            let alpha = {
                let fi = if c.fade_in > 0.01 { format!("min(1\\,(t-{s:.3})/{:.3})", c.fade_in) } else { "1".into() };
                let fo = if c.fade_out > 0.01 { format!("min(1\\,({e:.3}-t)/{:.3})", c.fade_out) } else { "1".into() };
                format!("({fi})*({fo})*{:.3}", c.opacity.clamp(0.0, 1.0))
            };
            let mut dt = format!(
                "drawtext=fontfile='{}':textfile='{tfp}':fontsize={size:.0}:fontcolor={}:x='(w-text_w)/2+({:.1})':y='(h-text_h)/2+({:.1})':alpha='{alpha}':enable='between(t,{s:.3},{e:.3})'",
                font_file(&c.font, c.bold), hex(&c.color, "0xffffff"), c.x * cw as f64, c.y * ch as f64
            );
            if !c.bg.is_empty() { dt += &format!(":box=1:boxcolor={}@0.82:boxborderw={:.0}", hex(&c.bg, "0x000000"), size * 0.35); }
            if c.shadow { dt += ":shadowcolor=0x000000@0.6:shadowx=3:shadowy=3"; }
            graph.push(format!("[{cur}]{dt}[b{}]", n + 1));
            cur = format!("b{}", n + 1);
            n += 1;
        } else if c.kind == "shape" {
            let (sw, sh) = ((c.w * cw as f64).max(2.0), (c.h * ch as f64).max(2.0));
            let (x, y) = ((cw as f64 - sw) / 2.0 + c.x * cw as f64, (ch as f64 - sh) / 2.0 + c.y * ch as f64);
            graph.push(format!("[{cur}]drawbox=x={x:.0}:y={y:.0}:w={sw:.0}:h={sh:.0}:color={}@{:.3}:t=fill:enable='between(t,{s:.3},{e:.3})'[b{}]", hex(&c.color, "0xffffff"), c.opacity.clamp(0.0, 1.0), n + 1));
            cur = format!("b{}", n + 1);
            n += 1;
        }
        // audio from video / audio clips
        if (c.kind == "video" || c.kind == "audio") && c.has_audio && !c.muted {
            let i = idx_of(&c.path);
            let mut a = vec![
                format!("atrim=start={:.3}:end={:.3}", c.src_in, c.src_in + c.dur * speed),
                "asetpts=PTS-STARTPTS".to_string(),
            ];
            if (speed - 1.0).abs() > 0.001 { a.push(atempo(speed)); }
            a.push(format!("volume={:.3}", c.volume.clamp(0.0, 4.0)));
            let fx = &c.afx;
            if fx.voice { a.push("highpass=f=90,afftdn=nr=14:nf=-32,acompressor=threshold=-18dB:ratio=3:attack=15:release=180:makeup=4,equalizer=f=3200:t=q:w=1.2:g=2.5".into()); }
            if fx.gate { a.push("agate=threshold=0.02:ratio=3:attack=10:release=120".into()); }
            if fx.compress { a.push("acompressor=threshold=-20dB:ratio=3:attack=10:release=150:makeup=3".into()); }
            if fx.bass.abs() > 0.1 { a.push(format!("bass=g={:.1}", fx.bass)); }
            if fx.treble.abs() > 0.1 { a.push(format!("treble=g={:.1}", fx.treble)); }
            if c.fade_in > 0.01 { a.push(format!("afade=t=in:st=0:d={:.3}", c.fade_in)); }
            if c.fade_out > 0.01 { a.push(format!("afade=t=out:st={:.3}:d={:.3}", (c.dur - c.fade_out).max(0.0), c.fade_out)); }
            a.push("aresample=48000".into());
            a.push("aformat=channel_layouts=stereo".into());
            let ms = (s * 1000.0).round() as i64;
            a.push(format!("adelay={ms}|{ms}"));
            let lab = format!("a{}", alabels.len() + dlabels.len());
            graph.push(format!("[{i}:a]{}[{lab}]", a.join(",")));
            if c.afx.duck { dlabels.push(format!("[{lab}]")); } else { alabels.push(format!("[{lab}]")); }
        }
    }

    // --- final video / audio ---
    let scale_to = if o.scale_h >= 240 && (o.scale_h & !1) != ch { format!(",scale=-2:{}", o.scale_h & !1) } else { String::new() };
    let out_fps = if o.fps > 0 { o.fps } else { fps };
    match fmt {
        "gif" => graph.push(format!("[{cur}]fps=12,scale=720:-2:flags=lanczos,split[ga][gb];[ga]palettegen=stats_mode=diff[gp];[gb][gp]paletteuse=dither=bayer:bayer_scale=5[vout]")),
        _ => graph.push(format!("[{cur}]fps={out_fps}{scale_to},format=yuv420p[vout]")),
    }
    let has_audio = !alabels.is_empty() || !dlabels.is_empty();
    if has_audio {
        let target = if o.normalize { "araw" } else { "aout" };
        let mix = |graph: &mut Vec<String>, labels: &[String], name: &str| {
            if labels.len() == 1 { graph.push(format!("{}anull[{name}]", labels[0])); }
            else { graph.push(format!("{}amix=inputs={}:duration=longest:normalize=0[{name}]", labels.join(""), labels.len())); }
        };
        if !alabels.is_empty() && !dlabels.is_empty() {
            // music that ducks under everything else: sidechain-compress it with the normal mix as the key
            mix(&mut graph, &alabels, "anorm");
            mix(&mut graph, &dlabels, "amusic");
            graph.push("[anorm]asplit=2[an1][an2]".to_string());
            graph.push("[amusic][an1]sidechaincompress=threshold=0.03:ratio=9:attack=25:release=450[amd]".to_string());
            graph.push(format!("[amd][an2]amix=inputs=2:duration=longest:normalize=0,atrim=duration={total:.3}[{target}]"));
        } else {
            let all: Vec<String> = alabels.iter().chain(dlabels.iter()).cloned().collect();
            mix(&mut graph, &all, "amixed");
            graph.push(format!("[amixed]atrim=duration={total:.3}[{target}]"));
        }
        if o.normalize { graph.push("[araw]loudnorm=I=-14:TP=-1.5:LRA=11,aresample=48000[aout]".to_string()); }
    } else if fmt == "mp4" {
        graph.push(format!("anullsrc=r=48000:cl=stereo:d={total:.3}[aout]"));
    }

    let mut cmd = ffmpeg_cmd();
    cmd.args(["-y", "-loglevel", "error", "-progress", "pipe:1", "-nostats"]);
    for path in &inputs {
        let is_img = matches!(Path::new(path).extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref(), Some("png" | "jpg" | "jpeg" | "bmp" | "webp" | "tif" | "tiff"));
        if is_img { cmd.args(["-loop", "1", "-framerate", &fps.to_string()]); }
        cmd.arg("-i").arg(path);
    }
    cmd.args(["-filter_complex", &graph.join(";")]);
    match fmt {
        "gif" => { cmd.args(["-map", "[vout]", "-loop", "0"]); }
        "mp3" => {
            if !has_audio { return Err("There is no audio in this project to export".into()); }
            cmd.args(["-map", "[aout]", "-c:a", "libmp3lame", "-q:a", "2"]);
        }
        _ => {
            let crf = if o.crf == 0 { 20 } else { o.crf };
            let q = crf.to_string();
            let video: Vec<&str> = match o.encoder.as_str() {
                "nvenc" => vec!["-c:v", "h264_nvenc", "-preset", "p5", "-cq", &q, "-b:v", "0"],
                "qsv" => vec!["-c:v", "h264_qsv", "-global_quality", &q],
                "amf" => vec!["-c:v", "h264_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", &q, "-qp_p", &q],
                _ => vec!["-c:v", "libx264", "-preset", "medium", "-crf", &q],
            };
            cmd.args(["-map", "[vout]", "-map", "[aout]"]).args(&video).args(["-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", &format!("{}k", if o.audio_kbps == 0 { 192 } else { o.audio_kbps }), "-movflags", "+faststart"]);
        }
    }
    cmd.args(["-t", &format!("{total:.3}")]).arg(&out).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|_| FFMPEG_MISSING.to_string())?;
    let stdout = child.stdout.take().ok_or("no ffmpeg output")?;
    let app2 = app.clone();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(v) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = v.trim().parse::<f64>() {
                    let _ = app2.emit("render-progress", (us / 1_000_000.0 / total).clamp(0.0, 1.0));
                }
            }
        }
    });
    let res = child.wait_with_output().map_err(es)?;
    let _ = reader.join();
    for t in text_files { let _ = fs::remove_file(t); }
    if !res.status.success() {
        let _ = fs::remove_file(&out);
        let err = String::from_utf8_lossy(&res.stderr);
        return Err(format!("Render failed: {}", err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("unknown error")));
    }
    let _ = app.emit("render-progress", 1.0);
    Ok(out.file_name().unwrap().to_string_lossy().to_string())
}
