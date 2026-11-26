//! Footage analysis -> a cut list in which every decision cites the measurement behind it (Milestone 5, detector part).
//! Detectors are FFmpeg's (blackdetect, freezedetect, silencedetect, scene score); there is no vision-language model here, so decisions are
//! about *technical* dead material (black, frozen + silent "dead air"), and scene changes are reported as chapter candidates, not judged for content.
use crate::util::ffmpeg_cmd;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Analysis { pub duration: f64, pub scenes: Vec<f64>, pub blacks: Vec<(f64, f64)>, pub freezes: Vec<(f64, f64)>, pub silences: Vec<(f64, f64)> }

#[derive(Debug, Clone, Serialize)]
pub struct Cut { pub start: f64, pub end: f64, pub reason: String }

#[derive(Debug, Clone, Serialize)]
pub struct CutList { pub keep: Vec<(f64, f64)>, pub removed: Vec<Cut>, pub chapters: Vec<f64>, pub kept_seconds: f64 }

pub struct Opts { pub min_black: f64, pub min_dead_air: f64, pub min_keep: f64, pub scene_threshold: f64 }
impl Default for Opts { fn default() -> Opts { Opts { min_black: 0.5, min_dead_air: 1.0, min_keep: 0.5, scene_threshold: 0.35 } } }

fn grab(line: &str, key: &str) -> Option<f64> { line.split(key).nth(1).and_then(|x| x.trim_start_matches(|c: char| c == ':' || c == ' ' || c == '=').split(|c: char| c.is_whitespace() || c == ',').next()).and_then(|v| v.parse().ok()) }

fn pair(starts: &mut Option<f64>, v: Option<f64>, end: Option<f64>, out: &mut Vec<(f64, f64)>) {
    if let Some(s) = v { *starts = Some(s); }
    if let (Some(s), Some(e)) = (*starts, end) { out.push((s, e)); *starts = None; }
}

pub fn analyze(path: &Path, o: &Opts) -> Result<Analysis, String> {
    let dur = crate::media::probe(path)?.duration;
    let vf = format!("blackdetect=d=0.3:pix_th=0.10,freezedetect=n=-55dB:d=1.0,select='gt(scene,{})',showinfo", o.scene_threshold);
    let out = ffmpeg_cmd().args(["-hide_banner", "-i"]).arg(path).args(["-vf", &vf, "-af", "silencedetect=n=-45dB:d=0.8", "-f", "null", "-"]).output().map_err(|_| crate::util::FFMPEG_MISSING.to_string())?;
    if !out.status.success() { return Err("the file could not be analysed".into()); }
    let t = String::from_utf8_lossy(&out.stderr).to_string();
    let mut a = Analysis { duration: dur, ..Default::default() };
    let (mut bs, mut fs, mut ss): (Option<f64>, Option<f64>, Option<f64>) = (None, None, None);
    for line in t.lines() {
        pair(&mut bs, grab(line, "black_start"), grab(line, "black_end"), &mut a.blacks);
        pair(&mut fs, grab(line, "freeze_start"), grab(line, "freeze_end"), &mut a.freezes);
        pair(&mut ss, grab(line, "silence_start"), grab(line, "silence_end"), &mut a.silences);
        if line.contains("Parsed_showinfo") { if let Some(p) = grab(line, "pts_time") { a.scenes.push(p); } }
    }
    // spans still open at the end of the file
    if let Some(s) = bs { a.blacks.push((s, dur)); }
    if let Some(s) = fs { a.freezes.push((s, dur)); }
    if let Some(s) = ss { a.silences.push((s, dur)); }
    Ok(a)
}

fn overlap(a: (f64, f64), b: (f64, f64)) -> Option<(f64, f64)> { let (s, e) = (a.0.max(b.0), a.1.min(b.1)); if e > s { Some((s, e)) } else { None } }

/// Decide what to cut. Removed: black >= min_black; "dead air" = frozen picture AND silence together >= min_dead_air.
/// Everything else is kept (we do not judge content we cannot measure).
pub fn plan_cuts(a: &Analysis, o: &Opts) -> CutList {
    let mut rem: Vec<Cut> = vec![];
    for &(s, e) in &a.blacks { if e - s >= o.min_black { rem.push(Cut { start: s, end: e, reason: format!("black picture for {:.1}s (blackdetect, {:.1}-{:.1}s)", e - s, s, e) }); } }
    for &f in &a.freezes { for &q in &a.silences { if let Some((s, e)) = overlap(f, q) { if e - s >= o.min_dead_air { rem.push(Cut { start: s, end: e, reason: format!("dead air: picture frozen and audio silent for {:.1}s (freezedetect + silencedetect, {:.1}-{:.1}s)", e - s, s, e) }); } } } }
    rem.sort_by(|x, y| x.start.partial_cmp(&y.start).unwrap());
    // merge overlapping removals, joining their reasons
    let mut merged: Vec<Cut> = vec![];
    for c in rem {
        match merged.last_mut() { Some(l) if c.start <= l.end + 0.05 => { l.end = l.end.max(c.end); if !l.reason.contains(&c.reason) { l.reason = format!("{}; {}", l.reason, c.reason); } } _ => merged.push(c) }
    }
    let mut keep = vec![]; let mut t = 0.0;
    for c in &merged { if c.start - t >= o.min_keep { keep.push((t, c.start)); } t = c.end.max(t); }
    if a.duration - t >= o.min_keep { keep.push((t, a.duration)); }
    let kept: f64 = keep.iter().map(|(s, e)| e - s).sum();
    CutList { keep, removed: merged, chapters: a.scenes.clone(), kept_seconds: kept }
}

/// Render the kept spans into one file (re-encoded, so cuts are frame-accurate).
pub fn apply(path: &Path, cuts: &CutList, out: &Path) -> Result<(), String> {
    if cuts.keep.is_empty() { return Err("nothing would remain after the cuts".into()); }
    let has_audio = crate::media::probe(path)?.has_audio;
    let mut g = String::new();
    for (i, (s, e)) in cuts.keep.iter().enumerate() {
        g.push_str(&format!("[0:v]trim={s:.3}:{e:.3},setpts=PTS-STARTPTS[v{i}];"));
        if has_audio { g.push_str(&format!("[0:a]atrim={s:.3}:{e:.3},asetpts=PTS-STARTPTS[a{i}];")); }
    }
    for i in 0..cuts.keep.len() { g.push_str(&format!("[v{i}]{}", if has_audio { format!("[a{i}]") } else { String::new() })); }
    g.push_str(&format!("concat=n={}:v=1:a={}[v]{}", cuts.keep.len(), has_audio as u8, if has_audio { "[a]" } else { "" }));
    let mut c = ffmpeg_cmd();
    c.args(["-y", "-hide_banner", "-v", "error", "-i"]).arg(path).args(["-filter_complex", &g, "-map", "[v]"]);
    if has_audio { c.args(["-map", "[a]"]); }
    c.args(["-c:v", "libx264", "-crf", "20", "-preset", "veryfast", "-pix_fmt", "yuv420p"]);
    if has_audio { c.args(["-c:a", "aac", "-b:a", "160k"]); }
    let r = c.arg(out).output().map_err(|_| crate::util::FFMPEG_MISSING.to_string())?;
    if r.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&r.stderr).trim().to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Footage with known structure (seconds): 0-4 moving picture + tone | 4-6.5 black + silence | 6.5-10.5 moving + tone | 10.5-14 frozen red + silence | 14-17 moving + tone
    fn synth(path: &Path) {
        let segs: [(&str, bool); 5] = [("testsrc2=s=320x240:r=25:d=4", true), ("color=c=black:s=320x240:r=25:d=2.5", false), ("testsrc=s=320x240:r=25:d=4", true), ("color=c=red:s=320x240:r=25:d=3.5", false), ("rgbtestsrc=s=320x240:r=25:d=3", true)];
        let mut c = ffmpeg_cmd();
        c.args(["-y", "-hide_banner", "-v", "error"]);
        let mut g = String::new();
        for (i, (src, tone)) in segs.iter().enumerate() {
            let d = [4.0, 2.5, 4.0, 3.5, 3.0][i];
            let vsrc = src.to_string();
            c.args(["-f", "lavfi", "-i"]).arg(&vsrc);
            c.args(["-f", "lavfi", "-i"]).arg(if *tone { format!("sine=f=440:d={d}") } else { format!("anullsrc=r=44100:cl=mono:d={d}") });
            g.push_str(&format!("[{}:v]setpts=PTS-STARTPTS,format=yuv420p[v{i}];[{}:a]aformat=sample_rates=44100:channel_layouts=mono,volume={}[a{i}];", i * 2, i * 2 + 1, if *tone { 0.5 } else { 1.0 }));
        }
        for i in 0..5 { g.push_str(&format!("[v{i}][a{i}]")); }
        g.push_str("concat=n=5:v=1:a=1[v][a]");
        let r = c.args(["-filter_complex", &g, "-map", "[v]", "-map", "[a]", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac"]).arg(path).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }

    #[test]
    fn finds_black_and_dead_air_cites_measurements_and_renders_the_remainder() {
        let dir = std::env::temp_dir().join(crate::ai::db::new_id("analyze"));
        std::fs::create_dir_all(&dir).unwrap();
        let (src, out) = (dir.join("footage.mp4"), dir.join("cut.mp4"));
        synth(&src);
        let o = Opts::default();
        let a = analyze(&src, &o).unwrap();
        assert!((a.duration - 17.0).abs() < 0.5, "duration {}", a.duration);
        assert!(a.blacks.iter().any(|&(s, e)| (s - 4.0).abs() < 0.3 && (e - 6.5).abs() < 0.3), "black {:?}", a.blacks);
        assert!(!a.scenes.is_empty(), "scene changes detected: {:?}", a.scenes);
        let c = plan_cuts(&a, &o);
        // two removals: the black block and the frozen+silent block, each with a reason that quotes numbers
        assert_eq!(c.removed.len(), 2, "{:?}", c.removed);
        assert!((c.removed[0].start - 4.0).abs() < 0.4 && (c.removed[0].end - 6.5).abs() < 0.4, "{:?}", c.removed[0]);
        assert!(c.removed[0].reason.contains("black") && c.removed[0].reason.contains("blackdetect"));
        assert!((c.removed[1].start - 10.5).abs() < 0.5 && (c.removed[1].end - 14.0).abs() < 0.5, "{:?}", c.removed[1]);
        assert!(c.removed[1].reason.contains("dead air") && c.removed[1].reason.contains("silencedetect"));
        assert!((c.kept_seconds - 10.5 - 0.0).abs() < 1.2 && c.keep.len() == 3, "{:?}", c.keep);
        apply(&src, &c, &out).unwrap();
        let p = crate::media::probe(&out).unwrap();
        assert!((p.duration - c.kept_seconds).abs() < 0.5, "rendered {} vs planned {}", p.duration, c.kept_seconds);
        // the cut file has none of the defects any more
        let a2 = analyze(&out, &o).unwrap();
        assert!(plan_cuts(&a2, &o).removed.is_empty(), "nothing left to remove: {:?}", plan_cuts(&a2, &o).removed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clean_footage_is_left_alone() {
        let a = Analysis { duration: 10.0, scenes: vec![3.0], ..Default::default() };
        let c = plan_cuts(&a, &Opts::default());
        assert!(c.removed.is_empty() && c.keep == vec![(0.0, 10.0)] && c.chapters == vec![3.0]);
    }

    #[test]
    fn silence_alone_or_freeze_alone_is_not_cut() {
        let a = Analysis { duration: 20.0, freezes: vec![(2.0, 8.0)], silences: vec![(12.0, 18.0)], ..Default::default() };
        assert!(plan_cuts(&a, &Opts::default()).removed.is_empty(), "no overlap -> not dead air");
    }
}
