//! Assembly engine: shots (images / video clips) + narration + music + captions -> one MP4 with burned-in subtitles,
//! dialogue-ducked music and loudness normalisation (two-pass EBU R128). FFmpeg does the work; nothing is held in memory.
use crate::util::ffmpeg_cmd;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Shot { pub visual: PathBuf, pub is_video: bool, pub seconds: f64, pub caption: String }

#[derive(Clone, Debug)]
pub struct Plan {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub shots: Vec<Shot>,
    /// (audio file, start second on the timeline)
    pub narration: Vec<(PathBuf, f64)>,
    pub music: Option<PathBuf>,
    pub out: PathBuf,
    pub title: String,
    /// Written next to the video as `<out>.provenance.json` and summarised in the MP4 metadata.
    pub provenance: Value,
    pub lufs: f64,
    pub ken_burns: bool,
    pub burn_subtitles: bool,
}

impl Plan {
    pub fn new(out: &Path) -> Plan {
        Plan { width: 1280, height: 720, fps: 30, shots: vec![], narration: vec![], music: None, out: out.to_path_buf(), title: "Untitled".into(), provenance: json!({}), lufs: -14.0, ken_burns: true, burn_subtitles: true }
    }
    pub fn total(&self) -> f64 { self.shots.iter().map(|s| s.seconds).sum() }
}

#[derive(Debug, Clone)]
pub struct Cue { pub start: f64, pub end: f64, pub text: String }

pub fn cues(p: &Plan) -> Vec<Cue> {
    let mut t = 0.0;
    p.shots.iter().filter_map(|s| { let c = Cue { start: t + 0.1, end: (t + s.seconds - 0.1).max(t + 0.2), text: s.caption.clone() }; t += s.seconds; if s.caption.trim().is_empty() { None } else { Some(c) } }).collect()
}

fn ts(sec: f64, comma: bool) -> String {
    let ms = (sec * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}{}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, if comma { "," } else { "." }, ms % 1000)
}
pub fn srt(c: &[Cue]) -> String { c.iter().enumerate().map(|(i, c)| format!("{}\n{} --> {}\n{}\n", i + 1, ts(c.start, true), ts(c.end, true), c.text)).collect::<Vec<_>>().join("\n") }
pub fn vtt(c: &[Cue]) -> String { format!("WEBVTT\n\n{}", c.iter().map(|c| format!("{} --> {}\n{}\n", ts(c.start, false), ts(c.end, false), c.text)).collect::<Vec<_>>().join("\n")) }

fn run(args: &[String], cwd: &Path) -> Result<String, String> {
    let o = ffmpeg_cmd().current_dir(cwd).args(args).output().map_err(|_| crate::util::FFMPEG_MISSING.to_string())?;
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    if !o.status.success() { return Err(format!("ffmpeg failed: {}", err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("unknown error"))); }
    Ok(err)
}
fn s(x: impl ToString) -> String { x.to_string() }

fn pick_json(text: &str) -> Option<Value> {
    let i = text.rfind("{\n").or_else(|| text.rfind('{'))?;
    let j = text.rfind('}')?;
    serde_json::from_str(&text[i..=j]).ok()
}

/// Mix narration (+ ducked music) and normalise loudness. Returns the path of the normalised WAV.
fn build_audio(p: &Plan, work: &Path) -> Result<Option<PathBuf>, String> {
    if p.narration.is_empty() && p.music.is_none() { return Ok(None); }
    let total = p.total();
    // 1) narration track with each clip at its start time
    let nar = work.join("narration.wav");
    if !p.narration.is_empty() {
        let mut a: Vec<String> = vec!["-y".into(), "-hide_banner".into()];
        for (f, _) in &p.narration { a.extend([s("-i"), f.to_string_lossy().to_string()]); }
        let mut g: Vec<String> = vec![];
        for (i, (_, start)) in p.narration.iter().enumerate() { g.push(format!("[{i}:a]aformat=sample_rates=48000:channel_layouts=stereo,adelay={}:all=1[n{i}]", (start * 1000.0) as u64)); }
        let labels: String = (0..p.narration.len()).map(|i| format!("[n{i}]")).collect();
        g.push(format!("{labels}amix=inputs={}:normalize=0:duration=longest,apad=whole_dur={total:.3},atrim=0:{total:.3}[out]", p.narration.len()));
        a.extend([s("-filter_complex"), g.join(";"), s("-map"), s("[out]"), s("-ar"), s("48000"), s("-ac"), s("2"), nar.to_string_lossy().to_string()]);
        run(&a, work)?;
    }
    // 2) music under the narration (sidechain ducking)
    let mix = work.join("mix.wav");
    let mut a: Vec<String> = vec!["-y".into(), "-hide_banner".into()];
    let fc = match (&p.music, p.narration.is_empty()) {
        (Some(m), false) => {
            a.extend([s("-i"), nar.to_string_lossy().to_string(), s("-stream_loop"), s("-1"), s("-i"), m.to_string_lossy().to_string()]);
            format!("[1:a]aformat=sample_rates=48000:channel_layouts=stereo,atrim=0:{total:.3},volume=0.55,afade=t=in:d=1.5,afade=t=out:st={:.3}:d=2[m];[0:a]asplit=2[n1][n2];[m][n2]sidechaincompress=threshold=0.02:ratio=10:attack=15:release=400[d];[n1][d]amix=inputs=2:normalize=0:duration=first[out]", (total - 2.0).max(0.0))
        }
        (Some(m), true) => {
            a.extend([s("-stream_loop"), s("-1"), s("-i"), m.to_string_lossy().to_string()]);
            format!("[0:a]aformat=sample_rates=48000:channel_layouts=stereo,atrim=0:{total:.3},volume=0.8,afade=t=in:d=1.5,afade=t=out:st={:.3}:d=2[out]", (total - 2.0).max(0.0))
        }
        (None, _) => { a.extend([s("-i"), nar.to_string_lossy().to_string()]); "[0:a]anull[out]".into() }
    };
    a.extend([s("-filter_complex"), fc, s("-map"), s("[out]"), s("-t"), format!("{total:.3}"), s("-ar"), s("48000"), s("-ac"), s("2"), mix.to_string_lossy().to_string()]);
    run(&a, work)?;
    // 3) two-pass loudness normalisation
    let norm = work.join("norm.wav");
    // gentle compression + limiter first: speech has a high crest factor and would otherwise hit the true-peak ceiling before reaching the target loudness
    const PRE: &str = "acompressor=threshold=-20dB:ratio=3:attack=5:release=120:makeup=3,alimiter=limit=0.85:level=disabled";
    let target = format!("I={}:TP=-1.5:LRA=20", p.lufs);
    let m = run(&[s("-hide_banner"), s("-i"), mix.to_string_lossy().to_string(), s("-af"), format!("{PRE},loudnorm={target}:print_format=json"), s("-f"), s("null"), s("-")], work)?;
    let af = match pick_json(&m) {
        Some(j) => format!("{PRE},loudnorm={target}:measured_I={}:measured_TP={}:measured_LRA={}:measured_thresh={}:offset={}:linear=true", j["input_i"].as_str().unwrap_or("-24"), j["input_tp"].as_str().unwrap_or("-2"), j["input_lra"].as_str().unwrap_or("7"), j["input_thresh"].as_str().unwrap_or("-34"), j["target_offset"].as_str().unwrap_or("0")),
        None => format!("{PRE},loudnorm={target}"),
    };
    run(&[s("-y"), s("-hide_banner"), s("-i"), mix.to_string_lossy().to_string(), s("-af"), af, s("-ar"), s("48000"), norm.to_string_lossy().to_string()], work)?;
    Ok(Some(norm))
}

pub struct Report { pub out: PathBuf, pub seconds: f64, pub srt: PathBuf, pub vtt: PathBuf, pub provenance: PathBuf }

pub fn assemble(p: &Plan) -> Result<Report, String> {
    if p.shots.is_empty() { return Err("no shots to assemble".into()); }
    let work = std::env::temp_dir().join(super::db::new_id("assemble"));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let r = (|| {
        let (w, h, fps) = (p.width & !1, p.height & !1, p.fps.max(1));
        let c = cues(p);
        std::fs::write(work.join("subs.srt"), srt(&c)).map_err(|e| e.to_string())?;
        let audio = build_audio(p, &work)?;

        let mut a: Vec<String> = vec!["-y".into(), "-hide_banner".into()];
        let mut g: Vec<String> = vec![];
        for (i, sh) in p.shots.iter().enumerate() {
            let frames = (sh.seconds * fps as f64).round() as u64;
            if sh.is_video {
                a.extend([s("-i"), sh.visual.to_string_lossy().to_string()]);
                g.push(format!("[{i}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},tpad=stop_mode=clone:stop_duration={:.3},trim=duration={:.3},setpts=PTS-STARTPTS,format=yuv420p[v{i}]", sh.seconds, sh.seconds));
            } else if p.ken_burns {
                a.extend([s("-i"), sh.visual.to_string_lossy().to_string()]);
                g.push(format!("[{i}:v]scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},zoompan=z='min(zoom+0.0009,1.15)':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d={frames}:s={w}x{h}:fps={fps},setsar=1,format=yuv420p[v{i}]", w * 2, h * 2, w * 2, h * 2));
            } else {
                a.extend([s("-loop"), s("1"), s("-framerate"), s(fps), s("-t"), format!("{:.3}", sh.seconds), s("-i"), sh.visual.to_string_lossy().to_string()]);
                g.push(format!("[{i}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},format=yuv420p[v{i}]"));
            }
        }
        let n = p.shots.len();
        let labels: String = (0..n).map(|i| format!("[v{i}]")).collect();
        let sub = if p.burn_subtitles && !c.is_empty() { ",subtitles=subs.srt:force_style='FontName=Arial,FontSize=22,PrimaryColour=&H00FFFFFF,OutlineColour=&H80000000,BorderStyle=1,Outline=2,Shadow=0,MarginV=36'" } else { "" };
        g.push(format!("{labels}concat=n={n}:v=1:a=0{sub}[v]"));
        a.extend([s("-filter_complex"), g.join(";")]);
        let mut maps: Vec<String> = vec![s("-map"), s("[v]")];
        if let Some(au) = &audio { a.extend([s("-i"), au.to_string_lossy().to_string()]); maps.extend([s("-map"), format!("{n}:a")]); }
        a.extend(maps);
        let provenance_summary = p.provenance.to_string();
        a.extend([s("-c:v"), s("libx264"), s("-preset"), s("medium"), s("-crf"), s("20"), s("-pix_fmt"), s("yuv420p")]);
        if audio.is_some() { a.extend([s("-c:a"), s("aac"), s("-b:a"), s("192k")]); }
        a.extend([s("-movflags"), s("+faststart"), s("-t"), format!("{:.3}", p.total()), s("-metadata"), format!("title={}", p.title), s("-metadata"), s(if p.provenance["ai_generated"] == json!(false) { "comment=Made with AnyRec." } else { "comment=Contains AI-generated or AI-assisted media. See the .provenance.json file next to this video." }), s("-metadata"), format!("description={}", provenance_summary.chars().take(900).collect::<String>())]);
        let tmp_out = work.join("out.mp4");
        a.push(tmp_out.to_string_lossy().to_string());
        run(&a, &work)?;
        if let Some(d) = p.out.parent() { let _ = std::fs::create_dir_all(d); }
        std::fs::copy(&tmp_out, &p.out).map_err(|e| e.to_string())?;
        let (srt_p, vtt_p, prov_p) = (p.out.with_extension("srt"), p.out.with_extension("vtt"), PathBuf::from(format!("{}.provenance.json", p.out.display())));
        std::fs::write(&srt_p, srt(&c)).map_err(|e| e.to_string())?;
        std::fs::write(&vtt_p, vtt(&c)).map_err(|e| e.to_string())?;
        std::fs::write(&prov_p, serde_json::to_string_pretty(&p.provenance).unwrap_or_default()).map_err(|e| e.to_string())?;
        Ok(Report { out: p.out.clone(), seconds: p.total(), srt: srt_p, vtt: vtt_p, provenance: prov_p })
    })();
    let _ = std::fs::remove_dir_all(&work);
    r
}

#[derive(Debug, Clone)]
pub struct Qa { pub seconds: f64, pub has_video: bool, pub has_audio: bool, pub lufs: Option<f64>, pub true_peak: Option<f64>, pub black_segments: usize, pub freeze_segments: usize, pub silence_segments: usize, pub issues: Vec<String>, pub defects: Vec<(String, f64, f64)> }

/// (kind, start, end) of every black / frozen video segment found in FFmpeg's detector output.
fn defect_spans(t: &str, total: f64) -> Vec<(String, f64, f64)> {
    let grab = |line: &str, key: &str| line.split(key).nth(1).and_then(|x| x.trim_start_matches(|c: char| c == ':' || c == ' ').split_whitespace().next()).and_then(|v| v.parse::<f64>().ok());
    let mut out = vec![];
    let (mut bs, mut fs): (Option<f64>, Option<f64>) = (None, None);
    for line in t.lines() {
        if let Some(v) = grab(line, "black_start") { bs = Some(v); }
        if let (Some(b), Some(e)) = (bs, grab(line, "black_end")) { out.push(("black".to_string(), b, e)); bs = None; }
        if let Some(v) = grab(line, "freeze_start") { fs = Some(v); }
        if let (Some(b), Some(e)) = (fs, grab(line, "freeze_end")) { out.push(("freeze".to_string(), b, e)); fs = None; }
    }
    if let Some(b) = bs { out.push(("black".into(), b, total)); }
    if let Some(b) = fs { out.push(("freeze".into(), b, total)); }
    out
}

/// Automated checks with numeric thresholds (decode, black frames, freezes, loudness, clipping, long silences).
pub fn qa(path: &Path, expected_seconds: f64, target_lufs: f64) -> Result<Qa, String> {
    let pr = crate::media::probe(path)?;
    let o = ffmpeg_cmd().args(["-hide_banner", "-i"]).arg(path).args(["-vf", "blackdetect=d=0.4:pix_th=0.10,freezedetect=n=-55dB:d=2.5", "-af", "ebur128=peak=true,silencedetect=n=-50dB:d=3", "-f", "null", "-"]).output().map_err(|_| crate::util::FFMPEG_MISSING.to_string())?;
    let t = String::from_utf8_lossy(&o.stderr).to_string();
    if !o.status.success() { return Err("the file could not be decoded".into()); }
    let count = |k: &str| t.matches(k).count();
    let summary = t.rfind("Summary:").map(|i| &t[i..]).unwrap_or("");
    let num = |key: &str| summary.split(key).nth(1).and_then(|s| s.split_whitespace().next()).and_then(|v| v.parse::<f64>().ok());
    let (lufs, tp) = (num("I:"), num("Peak:"));
    let mut q = Qa { seconds: pr.duration, has_video: pr.width > 0, has_audio: pr.has_audio, lufs, true_peak: tp, black_segments: count("black_start"), freeze_segments: count("freeze_start"), silence_segments: count("silence_start"), issues: vec![], defects: vec![] };
    q.defects = defect_spans(&t, pr.duration);
    if !q.has_video { q.issues.push("no video stream".into()); }
    if (q.seconds - expected_seconds).abs() > 0.5 { q.issues.push(format!("duration {:.2}s differs from the plan ({expected_seconds:.2}s)", q.seconds)); }
    if q.has_audio {
        match lufs { Some(l) if (l - target_lufs).abs() > 1.5 => q.issues.push(format!("loudness {l:.1} LUFS is outside {target_lufs} +/- 1.5")), None => q.issues.push("could not measure loudness".into()), _ => {} }
        if let Some(p) = tp { if p > -0.9 { q.issues.push(format!("true peak {p:.1} dBTP risks clipping")); } }
        if q.silence_segments > 0 { q.issues.push(format!("{} long silence(s) in the audio", q.silence_segments)); }
    }
    if q.black_segments > 0 { q.issues.push(format!("{} black segment(s)", q.black_segments)); }
    if q.freeze_segments > 0 { q.issues.push(format!("{} frozen segment(s)", q.freeze_segments)); }
    Ok(q)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{capabilities::{Tts, TtsReq}, tts_sapi::{installed_voices, SapiTts}};

    fn tmp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(super::super::db::new_id("asm-test")); std::fs::create_dir_all(&d).unwrap(); d.join(name) }
    /// PLACEHOLDER TEST INPUTS made by FFmpeg - used only to test assembly, never produced by the product.
    fn test_image(i: u32) -> PathBuf { let p = tmp("img.png"); let c = ["0x3b6fe0", "0xd9822b", "0x1f9d6b"][i as usize % 3]; assert!(ffmpeg_cmd().args(["-y", "-f", "lavfi", "-i", &format!("color=c={c}:s=1280x720,drawbox=x=300:y=200:w=680:h=320:color=white@0.8:t=fill,noise=alls=40:allf=t"), "-frames:v", "1"]).arg(&p).status().unwrap().success()); p }
    fn test_clip(secs: f64) -> PathBuf { let p = tmp("clip.mp4"); assert!(ffmpeg_cmd().args(["-y", "-f", "lavfi", "-i", &format!("testsrc2=s=1280x720:r=30:d={secs}"), "-pix_fmt", "yuv420p"]).arg(&p).status().unwrap().success()); p }
    fn test_music(secs: f64) -> PathBuf { let p = tmp("music.wav"); assert!(ffmpeg_cmd().args(["-y", "-f", "lavfi", "-i", &format!("sine=f=220:d={secs},aformat=channel_layouts=stereo"), "-af", "tremolo=f=0.5:d=0.4"]).arg(&p).status().unwrap().success()); p }
    fn speech(text: &str) -> Option<PathBuf> {
        if installed_voices().is_empty() { return None; }
        let g = SapiTts.synthesize(&TtsReq { text: text.into(), language: "en".into(), voice: None, rate: 0 }).ok()?;
        let p = tmp("nar.wav"); std::fs::write(&p, g.bytes).unwrap(); Some(p)
    }

    #[test]
    fn captions_are_valid_srt_and_vtt() {
        let mut p = Plan::new(Path::new("x.mp4"));
        p.shots = vec![Shot { visual: "a".into(), is_video: false, seconds: 4.0, caption: "First line".into() }, Shot { visual: "b".into(), is_video: false, seconds: 3.5, caption: "Second line".into() }];
        let c = cues(&p);
        assert_eq!(c.len(), 2);
        assert!(srt(&c).starts_with("1\n00:00:00,100 --> 00:00:03,900\nFirst line\n\n2\n00:00:04,100 --> 00:00:07,400\nSecond line"));
        assert!(vtt(&c).starts_with("WEBVTT\n\n00:00:00.100 --> 00:00:03.900"));
    }

    #[test]
    fn assembles_a_three_shot_film_with_subtitles_ducked_music_and_target_loudness_from_placeholder_inputs() {
        let Some(nar) = speech("Humanity has found a city beneath the red dust of Mars. Nobody knows who built it.") else { eprintln!("SKIPPED: no Windows voice"); return; };
        let out = tmp("film.mp4");
        let mut p = Plan::new(&out);
        p.title = "Assembly test".into();
        p.shots = vec![
            Shot { visual: test_image(0), is_video: false, seconds: 5.0, caption: "Mars, 2087".into() },
            Shot { visual: test_clip(2.0), is_video: true, seconds: 4.0, caption: "The descent".into() }, // clip shorter than the shot: last frame is held
            Shot { visual: test_image(2), is_video: false, seconds: 4.0, caption: "The city".into() },
        ];
        p.narration = vec![(nar, 0.4)];
        p.music = Some(test_music(6.0)); // shorter than the film: must loop
        p.provenance = json!({"placeholder_inputs": true, "models": []});
        let rep = assemble(&p).unwrap();
        // QA with numeric thresholds
        let q = qa(&rep.out, 13.0, -14.0).unwrap();
        assert!(q.has_video && q.has_audio);
        assert!((q.seconds - 13.0).abs() < 0.3, "duration {}", q.seconds);
        let l = q.lufs.expect("loudness measured");
        assert!((l + 14.0).abs() <= 1.5, "integrated loudness {l} LUFS must be -14 +/- 1.5");
        assert!(q.true_peak.unwrap_or(-9.0) <= -0.9, "true peak {:?}", q.true_peak);
        assert_eq!(q.black_segments, 0, "{:?}", q.issues);
        // subtitles really burned in: compare the frame with and without them
        let mut p2 = p.clone(); p2.burn_subtitles = false; p2.out = tmp("nosub.mp4");
        let rep2 = assemble(&p2).unwrap();
        let hash = |f: &Path| { let o = ffmpeg_cmd().args(["-ss", "2"]).arg("-i").arg(f).args(["-frames:v", "1", "-vf", "crop=1280:140:0:580", "-f", "md5", "-"]).output().unwrap(); String::from_utf8_lossy(&o.stdout).to_string() };
        assert_ne!(hash(&rep.out), hash(&rep2.out), "the caption region must differ when subtitles are burned in");
        // sidecars
        assert!(std::fs::read_to_string(&rep.srt).unwrap().contains("The descent"));
        assert!(std::fs::read_to_string(&rep.vtt).unwrap().starts_with("WEBVTT"));
        assert!(std::fs::read_to_string(&rep.provenance).unwrap().contains("placeholder_inputs"));
        let meta = ffmpeg_cmd().args(["-hide_banner", "-i"]).arg(&rep.out).output().unwrap();
        assert!(String::from_utf8_lossy(&meta.stderr).contains("AI-generated"), "AI-content flag must be in the MP4 metadata");
    }

    #[test]
    fn qa_flags_black_frames_freezes_and_wrong_loudness() {
        let bad = tmp("bad.mp4");
        // 3 s black + 3 s frozen colour with a very quiet tone
        assert!(ffmpeg_cmd().args(["-y", "-f", "lavfi", "-i", "color=c=black:s=640x360:r=30:d=3", "-f", "lavfi", "-i", "color=c=0x888888:s=640x360:r=30:d=4", "-f", "lavfi", "-i", "sine=f=440:d=7", "-filter_complex", "[0:v][1:v]concat=n=2:v=1:a=0[v];[2:a]volume=0.02[a]", "-map", "[v]", "-map", "[a]", "-pix_fmt", "yuv420p", "-shortest"]).arg(&bad).status().unwrap().success());
        let q = qa(&bad, 7.0, -14.0).unwrap();
        assert!(q.black_segments >= 1 && q.freeze_segments >= 1, "{q:?}");
        assert!(q.issues.iter().any(|i| i.contains("loudness")), "{:?}", q.issues);
        assert!(q.issues.iter().any(|i| i.contains("black")) && q.issues.iter().any(|i| i.contains("frozen")));
    }
}
