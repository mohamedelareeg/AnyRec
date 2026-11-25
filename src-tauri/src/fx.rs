//! Live effects baked into the recorded frames: spotlight / focus blur around the cursor and smart zoom.
use image::{imageops, RgbaImage};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- live montage: timed one-shot effects triggered while recording
static LIVE: Mutex<Vec<(String, Instant, f32)>> = Mutex::new(Vec::new());

/// Default length (seconds) of each live effect.
pub fn default_dur(kind: &str) -> f32 {
    match kind {
        "punch" => 0.7, "shake" => 0.6, "flash" => 0.3, "dip" => 0.8, "glitch" => 0.55, "blur" => 1.0, "pixel" => 0.6, "vignette" => 1.6,
        "bw" => 2.0, "invert" => 0.25, "freeze" => 1.2, "tint_red" => 0.6, "tint_gold" => 0.9, "tint_blue" => 0.9, "tint_green" => 0.9, "tint_pink" => 0.9,
        _ => 0.6,
    }
}
pub fn trigger(kind: &str, dur: Option<f32>) {
    let d = dur.unwrap_or_else(|| default_dur(kind)).clamp(0.05, 10.0);
    LIVE.lock().unwrap().push((kind.to_string(), Instant::now(), d));
}
/// Active effects as (kind, progress 0..1, elapsed seconds).
fn active() -> Vec<(String, f32, f32)> {
    let mut l = LIVE.lock().unwrap();
    l.retain(|(_, t, d)| t.elapsed().as_secs_f32() < *d);
    l.iter().map(|(k, t, d)| (k.clone(), (t.elapsed().as_secs_f32() / d).clamp(0.0, 1.0), t.elapsed().as_secs_f32())).collect()
}
pub fn live_active() -> bool { !active().is_empty() }


#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct FxCfg {
    /// "off" | "dim" | "blur" — keep a circle around the cursor sharp and dim or blur everything else.
    pub focus: String,
    /// "off" | "click" (zoom in when you click) | "always" (stay zoomed on the cursor).
    pub zoom: String,
    pub zoom_level: f32,
    /// Radius of the sharp circle in pixels at 1080p.
    pub radius: u32,
    /// How strongly the outside is darkened (0–100).
    pub dim: u32,
}

impl Default for FxCfg {
    fn default() -> Self {
        Self { focus: "off".into(), zoom: "off".into(), zoom_level: 1.8, radius: 230, dim: 62 }
    }
}


/// Fast multi-threaded bilinear resize of the rectangle (sx, sy, sw, sh) of `src` to dw × dh (fixed-point maths).
/// ~10× faster than imageops::resize(Triangle) on a 1080p frame, which is what keeps live zoom / blur real-time.
pub fn fast_resize(src: &RgbaImage, sx: u32, sy: u32, sw: u32, sh: u32, dw: u32, dh: u32) -> RgbaImage {
    let (sw, sh) = (sw.max(1), sh.max(1));
    let (dw, dh) = (dw.max(1), dh.max(1));
    let stride = src.width() as usize * 4;
    let raw = src.as_raw();
    let axis = |dn: u32, sn: u32, off: u32| -> Vec<(u32, u32, u32)> {
        (0..dn).map(|d| {
            let f = ((d as f32 + 0.5) * sn as f32 / dn as f32 - 0.5).max(0.0);
            let i0 = (f.floor() as u32).min(sn - 1);
            let i1 = (i0 + 1).min(sn - 1);
            (off + i0, off + i1, ((f - f.floor()) * 256.0) as u32)
        }).collect()
    };
    let xs = axis(dw, sw, sx);
    let ys = axis(dh, sh, sy);
    let row_bytes = dw as usize * 4;
    let mut out = vec![0u8; row_bytes * dh as usize];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 6);
    let rows_per = (dh as usize + threads - 1) / threads;
    std::thread::scope(|sc| {
        for (ci, chunk) in out.chunks_mut(rows_per * row_bytes).enumerate() {
            let (xs, ys) = (&xs, &ys);
            sc.spawn(move || {
                for (ri, row) in chunk.chunks_mut(row_bytes).enumerate() {
                    let (y0, y1, wy) = ys[ci * rows_per + ri];
                    let (r0, r1) = (&raw[y0 as usize * stride..], &raw[y1 as usize * stride..]);
                    for (x, px) in row.chunks_exact_mut(4).enumerate() {
                        let (x0, x1, wx) = xs[x];
                        let (a, b, c, d) = (x0 as usize * 4, x1 as usize * 4, x0 as usize * 4, x1 as usize * 4);
                        for k in 0..4 {
                            let top = (r0[a + k] as u32 * (256 - wx) + r0[b + k] as u32 * wx) >> 8;
                            let bot = (r1[c + k] as u32 * (256 - wx) + r1[d + k] as u32 * wx) >> 8;
                            px[k] = ((top * (256 - wy) + bot * wy) >> 8) as u8;
                        }
                    }
                }
            });
        }
    });
    RgbaImage::from_raw(dw, dh, out).unwrap_or_else(|| RgbaImage::new(dw, dh))
}

#[derive(Default)]
pub struct FxRuntime {
    z: f32,
    cx: f32,
    cy: f32,
    click_until: Option<Instant>,
    was_down: bool,
    started: bool,
    frozen: Option<RgbaImage>,
}

/// `cursor` is (x, y, left-button-down) relative to the frame.
pub fn apply(mut img: RgbaImage, cfg: &FxCfg, rt: &mut FxRuntime, cursor: Option<(i32, i32, bool)>) -> (RgbaImage, Option<(i32, i32, bool)>) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if !rt.started {
        rt.z = 1.0;
        rt.cx = w as f32 / 2.0;
        rt.cy = h as f32 / 2.0;
        rt.started = true;
    }
    let mut cur = cursor.map(|(x, y, d)| (x as f32, y as f32, d));

    // ---- smart zoom -------------------------------------------------------------------------------
    if cfg.zoom != "off" {
        if let Some((x, y, down)) = cur {
            if down && !rt.was_down {
                rt.click_until = Some(Instant::now() + Duration::from_millis(1900));
            }
            rt.was_down = down;
            rt.cx += (x - rt.cx) * 0.16;
            rt.cy += (y - rt.cy) * 0.16;
        }
        let level = cfg.zoom_level.clamp(1.1, 4.0);
        let target = match cfg.zoom.as_str() {
            "always" => level,
            _ => if rt.click_until.map(|t| Instant::now() < t).unwrap_or(false) { level } else { 1.0 },
        };
        rt.z += (target - rt.z) * 0.12;
        if (target - rt.z).abs() < 0.004 {
            rt.z = target;
        }
    } else {
        rt.z += (1.0 - rt.z) * 0.2;
    }
    // live montage: zoom punch and screen shake reuse the crop-and-scale path
    let live = active();
    let mut z_total = rt.z.max(1.0);
    let (mut ccx, mut ccy) = (rt.cx, rt.cy);
    for (k, p, el) in &live {
        match k.as_str() {
            "punch" => {
                let zp = 1.0 + 0.42 * (p * std::f32::consts::PI).sin();
                z_total = z_total.max(zp);
                if cfg.zoom == "off" { if let Some((x, y, _)) = cur { ccx = x; ccy = y; } }
            }
            "shake" => {
                let a = (1.0 - p) * 0.022 * w as f32;
                z_total = z_total.max(1.07);
                ccx = w as f32 / 2.0 + a * (el * 71.0).sin();
                ccy = h as f32 / 2.0 + a * 0.8 * (el * 53.0).cos();
            }
            _ => {}
        }
    }
    if z_total > 1.015 {
        let (cw, ch) = ((w as f32 / z_total) as u32, (h as f32 / z_total) as u32);
        let x0 = (ccx - cw as f32 / 2.0).clamp(0.0, (w as u32 - cw) as f32) as u32;
        let y0 = (ccy - ch as f32 / 2.0).clamp(0.0, (h as u32 - ch) as f32) as u32;
        img = fast_resize(&img, x0, y0, cw.max(2), ch.max(2), w as u32, h as u32);
        cur = cur.map(|(x, y, d)| ((x - x0 as f32) * z_total, (y - y0 as f32) * z_total, d));
    }

    // ---- focus (dim / blur outside a circle around the cursor) -------------------------------------
    if cfg.focus != "off" {
        if let Some((mx, my, _)) = cur {
            let scale = h as f32 / 1080.0;
            let r = (cfg.radius as f32 * scale * z_total).max(30.0);
            let (r_in, r_out) = (r * 0.9, r * 1.12);
            let dim = cfg.dim.min(100) as f32 / 100.0;
            let blurred = (cfg.focus == "blur").then(|| {
                let (sw, sh) = ((w / 10).max(2) as u32, (h / 10).max(2) as u32);
                let small = fast_resize(&img, 0, 0, w as u32, h as u32, sw, sh);
                fast_resize(&small, 0, 0, sw, sh, w as u32, h as u32)
            });
            let stride = w as usize * 4;
            let buf: &mut [u8] = &mut img;
            let bl = blurred.as_ref().map(|b| b.as_raw().as_slice());
            let mut shade = |row: usize, x0: i32, x1: i32, t: f32| {
                // t = how far "outside" this span is (0 = sharp, 1 = fully affected)
                let (a, b) = (x0.max(0) as usize, x1.min(w).max(0) as usize);
                for x in a..b {
                    let i = row * stride + x * 4;
                    if let Some(bl) = bl {
                        for c in 0..3 {
                            let v = buf[i + c] as f32 * (1.0 - t) + bl[i + c] as f32 * t;
                            buf[i + c] = (v * (1.0 - 0.18 * t)) as u8;
                        }
                    } else {
                        let k = 1.0 - dim * t;
                        for c in 0..3 {
                            buf[i + c] = (buf[i + c] as f32 * k) as u8;
                        }
                    }
                }
            };
            for y in 0..h {
                let dy = y as f32 - my;
                if dy.abs() >= r_out {
                    shade(y as usize, 0, w, 1.0);
                } else {
                    let half_out = (r_out * r_out - dy * dy).sqrt();
                    shade(y as usize, 0, (mx - half_out) as i32, 1.0);
                    shade(y as usize, (mx + half_out) as i32 + 1, w, 1.0);
                    // feathered ring
                    let (xa, xb) = ((mx - half_out) as i32, (mx + half_out) as i32 + 1);
                    for x in xa.max(0)..xb.min(w) {
                        let d = ((x as f32 - mx).powi(2) + dy * dy).sqrt();
                        if d > r_in {
                            let t = ((d - r_in) / (r_out - r_in)).clamp(0.0, 1.0);
                            shade(y as usize, x, x + 1, t);
                        }
                    }
                }
            }
        }
    }
    post_live(&mut img, rt, &live);
    (img, cur.map(|(x, y, d)| (x as i32, y as i32, d)))
}

fn mix(px: &mut image::Rgba<u8>, col: [f32; 3], a: f32) {
    for c in 0..3 { px[c] = (px[c] as f32 * (1.0 - a) + col[c] * a).clamp(0.0, 255.0) as u8; }
}

/// Colour / distortion effects applied after zoom and focus.
fn post_live(img: &mut RgbaImage, rt: &mut FxRuntime, live: &[(String, f32, f32)]) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    // freeze frame: hold the picture that was on screen when the effect started
    if live.iter().any(|(k, _, _)| k == "freeze") {
        match &rt.frozen { Some(f) if f.width() == img.width() && f.height() == img.height() => { *img = f.clone(); } _ => { rt.frozen = Some(img.clone()); } }
    } else { rt.frozen = None; }
    for (k, p, el) in live {
        let ease = (p * std::f32::consts::PI).sin();
        match k.as_str() {
            "flash" => { let a = (1.0 - p).powi(2) * 0.9; for px in img.pixels_mut() { mix(px, [255.0, 255.0, 255.0], a); } }
            "dip" => { let a = ease * 0.88; for px in img.pixels_mut() { mix(px, [0.0, 0.0, 0.0], a); } }
            "tint_red" | "tint_gold" | "tint_blue" | "tint_green" | "tint_pink" => {
                let col = match k.as_str() { "tint_red" => [255.0, 30.0, 30.0], "tint_gold" => [255.0, 190.0, 40.0], "tint_blue" => [40.0, 120.0, 255.0], "tint_green" => [40.0, 230.0, 120.0], _ => [255.0, 70.0, 190.0] };
                let a = (1.0 - p) * 0.42; for px in img.pixels_mut() { mix(px, col, a); }
            }
            "invert" => { for px in img.pixels_mut() { for c in 0..3 { px[c] = 255 - px[c]; } } }
            "bw" => {
                let a = (p * 8.0).min((1.0 - p) * 8.0).min(1.0);
                for px in img.pixels_mut() { let g = 0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32; mix(px, [g, g, g], a); }
            }
            "vignette" => {
                let a = ease.min(1.0) * 0.8; let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0); let maxd = (cx * cx + cy * cy).sqrt();
                for y in 0..h { let dy = y as f32 - cy; for x in 0..w { let d = (((x as f32 - cx).powi(2) + dy * dy).sqrt() / maxd).powf(1.8); let px = img.get_pixel_mut(x as u32, y as u32); mix(px, [0.0, 0.0, 0.0], (d * 1.4 * a).min(0.95)); } }
            }
            "glitch" => {
                let d = ((1.0 - p) * 18.0 * (el * 40.0).sin().abs().max(0.3)) as usize;
                let src = img.clone();
                for y in 0..h {
                    let band = ((y as f32 * 0.07 + el * 30.0).sin() > 0.93) as usize * ((1.0 - p) * 60.0) as usize;
                    for x in 0..w {
                        let xr = (x + d + band).min(w - 1); let xb = x.saturating_sub(d + band);
                        let o = img.get_pixel_mut(x as u32, y as u32);
                        o[0] = src.get_pixel(xr as u32, y as u32)[0]; o[2] = src.get_pixel(xb as u32, y as u32)[2];
                    }
                }
            }
            "blur" => {
                let f = 1.0 + ease * 16.0; let (sw, sh) = (((w as f32 / f) as u32).max(2), ((h as f32 / f) as u32).max(2));
                let small = fast_resize(img, 0, 0, w as u32, h as u32, sw, sh);
                *img = fast_resize(&small, 0, 0, sw, sh, w as u32, h as u32);
            }
            "pixel" => {
                let f = 1.0 + ease * 40.0; let (sw, sh) = (((w as f32 / f) as u32).max(2), ((h as f32 / f) as u32).max(2));
                let small = imageops::resize(img, sw, sh, imageops::FilterType::Nearest);
                *img = imageops::resize(&small, w as u32, h as u32, imageops::FilterType::Nearest);
            }
            _ => {}
        }
    }
}

impl FxRuntime {
    /// True when nothing is zoomed and the effects are off, so the frame can be used untouched.
    pub fn idle(&self, cfg: &FxCfg) -> bool {
        cfg.focus == "off" && cfg.zoom == "off" && self.z <= 1.015 && !live_active() && self.frozen.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> RgbaImage {
        RgbaImage::from_fn(320, 180, |x, y| image::Rgba([(x * 255 / 320) as u8, (y * 255 / 180) as u8, ((x + y) % 255) as u8, 255]))
    }
    fn diff(a: &RgbaImage, b: &RgbaImage) -> u64 { a.pixels().zip(b.pixels()).map(|(p, q)| (0..3).map(|c| (p[c] as i32 - q[c] as i32).unsigned_abs() as u64).sum::<u64>()).sum() }

    // The effect queue is global, so everything runs in one sequential test.
    #[test]
    fn live_effects_change_frames_and_expire() {
        let cfg = FxCfg::default();
        let base = sample();
        for kind in ["punch", "shake", "flash", "dip", "glitch", "blur", "pixel", "vignette", "bw", "invert", "tint_red", "tint_gold"] {
            LIVE.lock().unwrap().clear();
            let mut rt = FxRuntime::default();
            assert!(rt.idle(&cfg), "idle before {kind}");
            trigger(kind, Some(5.0));
            assert!(!rt.idle(&cfg), "not idle during {kind}");
            std::thread::sleep(Duration::from_millis(120)); // let the effect progress past 0
            let (out, _) = apply(base.clone(), &cfg, &mut rt, Some((160, 90, false)));
            assert_eq!((out.width(), out.height()), (320, 180), "{kind} keeps the frame size");
            assert!(diff(&base, &out) > 2000, "{kind} must visibly change the frame (diff {})", diff(&base, &out));
        }
        // freeze holds the first frame even when the source changes
        LIVE.lock().unwrap().clear();
        let mut rt = FxRuntime::default();
        trigger("freeze", Some(5.0));
        let (first, _) = apply(base.clone(), &cfg, &mut rt, None);
        let mut other = base.clone(); for p in other.pixels_mut() { p[0] = 255 - p[0]; }
        let (second, _) = apply(other.clone(), &cfg, &mut rt, None);
        assert_eq!(diff(&first, &second), 0, "freeze keeps the frame");
        // effects expire and the pipeline returns to idle
        LIVE.lock().unwrap().clear();
        trigger("flash", Some(0.05));
        std::thread::sleep(Duration::from_millis(120));
        let mut rt2 = FxRuntime::default();
        assert!(rt2.idle(&cfg), "flash expired");
        let (untouched, _) = apply(base.clone(), &cfg, &mut rt2, None);
        assert_eq!(diff(&base, &untouched), 0, "no active effect = identical frame");
    }
}
