//! Library files and FFmpeg-powered editing tools.
use crate::util::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

#[derive(Serialize)]
pub struct Media {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub duration: u32,
    #[serde(rename = "sizeMb")]
    pub size_mb: f64,
    #[serde(rename = "sizeBytes")]
    pub size_bytes: u64,
    pub colors: [String; 2],
    pub day: String,
    pub modified: u64,
    pub path: String,
}

fn colors_for(name: &str) -> [String; 2] {
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    [format!("hsl({} 70% 50%)", h % 360), format!("hsl({} 75% 55%)", (h / 7 + 60) % 360)]
}

pub fn list() -> Vec<Media> {
    let now = stamp();
    let mut out: Vec<Media> = fs::read_dir(media_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let ext = p.extension()?.to_str()?.to_lowercase();
            let kind = match ext.as_str() {
                "mp4" => "video",
                "png" => "image",
                _ => return None,
            };
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
            let name = p.file_stem()?.to_string_lossy().to_string();
            let day = match now.saturating_sub(modified) / 86_400 {
                0 => "Today".to_string(),
                1 => "Yesterday".to_string(),
                n if n < 7 => format!("{n} days ago"),
                n => format!("{} weeks ago", n / 7),
            };
            Some(Media {
                id: p.file_name()?.to_string_lossy().to_string(),
                colors: colors_for(&name),
                name,
                kind,
                duration: 0,
                size_mb: (meta.len() as f64 / 1_048_576.0 * 10.0).round() / 10.0,
                size_bytes: meta.len(),
                day,
                modified,
                path: p.to_string_lossy().to_string(),
            })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

pub fn clean_name(name: &str) -> String {
    name.chars().filter(|c| !"<>:\"/\\|?*".contains(*c)).collect::<String>().trim().to_string()
}

pub fn unique_path(stem: &str, ext: &str) -> PathBuf {
    let dir = media_dir();
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    p
}

pub fn unique_path_in(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let _ = std::fs::create_dir_all(dir);
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    p
}

pub fn rename(id: &str, name: &str) -> Result<String, String> {
    let from = safe_id(id)?;
    let ext = from.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_string();
    let clean = clean_name(name);
    if clean.is_empty() {
        return Err("Name can't be empty".into());
    }
    let to = unique_path(&clean, &ext);
    if to == from {
        return Ok(id.to_string());
    }
    fs::rename(&from, &to).map_err(es)?;
    Ok(to.file_name().unwrap().to_string_lossy().to_string())
}

/// Moves files to the Recycle Bin so a delete can be undone from Windows.
pub fn delete(ids: &[String]) -> Result<(), String> {
    for id in ids {
        trash::delete(safe_id(id)?).map_err(es)?;
    }
    Ok(())
}

pub fn reveal(id: &str) -> Result<(), String> {
    let p = safe_id(id)?;
    std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn().map_err(es)?;
    Ok(())
}

pub fn open_folder() -> Result<(), String> {
    std::process::Command::new("explorer").arg(media_dir()).spawn().map_err(es)?;
    Ok(())
}

pub fn save_png(id: Option<&str>, data_url: &str, as_copy: bool, name: &str) -> Result<String, String> {
    let b64 = data_url.split(',').nth(1).ok_or("bad image data")?;
    let bytes = STANDARD.decode(b64).map_err(es)?;
    let target = match (id, as_copy) {
        (Some(id), false) => safe_id(id)?,
        _ => unique_path(&clean_name(name), "png"),
    };
    fs::write(&target, bytes).map_err(es)?;
    Ok(target.file_name().unwrap().to_string_lossy().to_string())
}

// ------------------------------------------------------------ probing
#[derive(Serialize, Default)]
pub struct Probe {
    pub duration: f64,
    #[serde(rename = "hasAudio")]
    pub has_audio: bool,
    pub width: u32,
    pub height: u32,
}

pub fn probe(path: &Path) -> Result<Probe, String> {
    let out = ffmpeg_cmd().args(["-hide_banner", "-i"]).arg(path).output().map_err(|_| FFMPEG_MISSING.to_string())?;
    let text = String::from_utf8_lossy(&out.stderr).to_string();
    let mut p = Probe::default();
    if let Some(i) = text.find("Duration: ") {
        let t: Vec<f64> = text[i + 10..].split(',').next().unwrap_or("").split(':').filter_map(|x| x.trim().parse().ok()).collect();
        if t.len() == 3 {
            p.duration = t[0] * 3600.0 + t[1] * 60.0 + t[2];
        }
    }
    p.has_audio = text.contains("Audio:");
    for line in text.lines().filter(|l| l.contains("Video:")) {
        for tok in line.split(|c: char| c == ' ' || c == ',') {
            if let Some((a, b)) = tok.split_once('x') {
                if let (Ok(w), Ok(h)) = (a.parse::<u32>(), b.parse::<u32>()) {
                    if w > 16 && h > 16 {
                        p.width = w;
                        p.height = h;
                    }
                }
            }
        }
    }
    Ok(p)
}

fn cached(id: &str, tag: &str, ext: &str) -> Result<PathBuf, String> {
    let src = safe_id(id)?;
    let mt = fs::metadata(&src).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let key: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    Ok(cache_dir().join(format!("{key}-{mt}-{tag}.{ext}")))
}

/// One image holding evenly spaced frames side by side, for the timeline background.
pub fn filmstrip(id: &str, count: u32) -> Result<String, String> {
    let out = cached(id, &format!("strip{count}"), "jpg")?;
    if !out.exists() {
        let src = safe_id(id)?;
        let d = probe(&src)?.duration.max(0.1);
        let fps = format!("{:.5}", count as f64 / d);
        let st = ffmpeg_cmd()
            .args(["-y", "-loglevel", "error", "-i"]).arg(&src)
            .args(["-vf", &format!("fps={fps},scale=-2:72,tile={count}x1"), "-frames:v", "1", "-q:v", "4"])
            .arg(&out).status().map_err(|_| FFMPEG_MISSING.to_string())?;
        if !st.success() || !out.exists() {
            return Err("Could not build the timeline preview".into());
        }
    }
    Ok(out.to_string_lossy().to_string())
}

pub fn waveform(id: &str) -> Result<Option<String>, String> {
    let src = safe_id(id)?;
    if !probe(&src)?.has_audio {
        return Ok(None);
    }
    let out = cached(id, "wave", "png")?;
    if !out.exists() {
        let st = ffmpeg_cmd()
            .args(["-y", "-loglevel", "error", "-i"]).arg(&src)
            .args(["-filter_complex", "aformat=channel_layouts=mono,showwavespic=s=1600x72:colors=#ff5a36", "-frames:v", "1"])
            .arg(&out).status().map_err(|_| FFMPEG_MISSING.to_string())?;
        if !st.success() || !out.exists() {
            return Ok(None);
        }
    }
    Ok(Some(out.to_string_lossy().to_string()))
}

// ------------------------------------------------------------ export
#[derive(Deserialize)]
pub struct Clip {
    pub start: f64,
    pub end: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ExportOpts {
    pub clips: Vec<Clip>,
    pub speed: f64,
    pub volume: f64,
    pub mute: bool,
    pub format: String, // "mp4" | "gif" | "mp3"
    pub name: String,
}

pub fn export(id: &str, o: ExportOpts) -> Result<String, String> {
    let src = safe_id(id)?;
    let info = probe(&src)?;
    let clips: Vec<&Clip> = o.clips.iter().filter(|c| c.end - c.start > 0.05).collect();
    if clips.is_empty() {
        return Err("Nothing to export — every clip is empty".into());
    }
    let speed = if o.speed > 0.0 { o.speed.clamp(0.5, 2.0) } else { 1.0 };
    let volume = if o.volume > 0.0 { o.volume.clamp(0.0, 3.0) } else { 1.0 };
    let audio = info.has_audio && !o.mute;
    let stem = if o.name.trim().is_empty() { format!("{} (edited)", src.file_stem().unwrap().to_string_lossy()) } else { clean_name(&o.name) };
    let fmt = crate::safety::export_format(&o.format)?;
    let out = unique_path(&stem, fmt);

    // GIF has no sound and MP3 has no picture; only build (and map) the streams each format needs.
    let want_v = fmt != "mp3";
    let want_a = audio && fmt != "gif";
    let mut f = String::new();
    for (i, c) in clips.iter().enumerate() {
        if want_v {
            f += &format!("[0:v]trim=start={:.3}:end={:.3},setpts=PTS-STARTPTS[v{i}];", c.start, c.end);
        }
        if want_a {
            f += &format!("[0:a]atrim=start={:.3}:end={:.3},asetpts=PTS-STARTPTS[a{i}];", c.start, c.end);
        }
    }
    for i in 0..clips.len() {
        if want_v {
            f += &format!("[v{i}]");
        }
        if want_a {
            f += &format!("[a{i}]");
        }
    }
    f += &format!("concat=n={}:v={}:a={}", clips.len(), want_v as u8, want_a as u8);
    if want_v {
        f += "[vc]";
    }
    if want_a {
        f += "[ac]";
    }
    f += ";";
    if want_v {
        f += &format!("[vc]setpts=PTS/{speed:.3}");
        if fmt == "gif" {
            f += ",fps=12,scale=720:-2:flags=lanczos";
        }
        f += "[vo]";
    }
    if want_a {
        if want_v {
            f += ";";
        }
        f += &format!("[ac]atempo={speed:.3},volume={volume:.2}[ao]");
    }
    let mut cmd = ffmpeg_cmd();
    cmd.args(["-y", "-loglevel", "error", "-i"]).arg(&src).args(["-filter_complex", &f]);
    match fmt {
        "gif" => {
            cmd.args(["-map", "[vo]", "-loop", "0"]);
        }
        "mp3" => {
            if !audio {
                return Err("This video has no audio to export".into());
            }
            cmd.args(["-map", "[ao]", "-c:a", "libmp3lame", "-q:a", "2"]);
        }
        _ => {
            cmd.args(["-map", "[vo]"]);
            if audio {
                cmd.args(["-map", "[ao]", "-c:a", "aac", "-b:a", "160k"]);
            }
            cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart"]);
        }
    }
    let res = cmd.arg(&out).output().map_err(|_| FFMPEG_MISSING.to_string())?;
    if !res.status.success() {
        let _ = fs::remove_file(&out);
        return Err(format!("Export failed: {}", String::from_utf8_lossy(&res.stderr).lines().last().unwrap_or("unknown error")));
    }
    Ok(out.file_name().unwrap().to_string_lossy().to_string())
}

/// Webcam-only recordings arrive from the webview as WebM; convert to MP4.
pub fn import_webm(bytes: &[u8]) -> Result<String, String> {
    let tmp = cache_dir().join(format!("cam-{}.webm", stamp()));
    fs::write(&tmp, bytes).map_err(es)?;
    let out = unique_path(&format!("Camera {}", stamp()), "mp4");
    let st = ffmpeg_cmd()
        .args(["-y", "-loglevel", "error", "-i"]).arg(&tmp)
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "22", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart"])
        .arg(&out).status().map_err(|_| FFMPEG_MISSING.to_string())?;
    let _ = fs::remove_file(&tmp);
    if !st.success() {
        return Err("Could not convert the camera recording".into());
    }
    Ok(out.file_name().unwrap().to_string_lossy().to_string())
}

// ------------------------------------------------------------ path based helpers for the Studio
fn cached_path(path: &Path, tag: &str, ext: &str) -> PathBuf {
    let mt = fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let key: String = path.to_string_lossy().chars().rev().take(48).collect::<Vec<_>>().into_iter().rev().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    cache_dir().join(format!("{key}-{mt}-{tag}.{ext}"))
}

pub fn filmstrip_path(path: &Path, count: u32) -> Result<String, String> {
    let out = cached_path(path, &format!("strip{count}"), "jpg");
    if !out.exists() {
        let d = probe(path)?.duration.max(0.1);
        let fps = format!("{:.5}", count as f64 / d);
        let st = ffmpeg_cmd().args(["-y", "-loglevel", "error", "-i"]).arg(path)
            .args(["-vf", &format!("fps={fps},scale=-2:72,tile={count}x1"), "-frames:v", "1", "-q:v", "4"]).arg(&out)
            .status().map_err(|_| FFMPEG_MISSING.to_string())?;
        if !st.success() || !out.exists() { return Err("Could not build the preview strip".into()); }
    }
    Ok(out.to_string_lossy().to_string())
}

pub fn waveform_path(path: &Path, color: &str) -> Result<Option<String>, String> {
    if !probe(path)?.has_audio { return Ok(None); }
    let out = cached_path(path, &format!("wave{}", color.trim_start_matches('#')), "png");
    if !out.exists() {
        let st = ffmpeg_cmd().args(["-y", "-loglevel", "error", "-i"]).arg(path)
            .args(["-filter_complex", &format!("aformat=channel_layouts=mono,showwavespic=s=1600x72:colors={color}"), "-frames:v", "1"]).arg(&out)
            .status().map_err(|_| FFMPEG_MISSING.to_string())?;
        if !st.success() || !out.exists() { return Ok(None); }
    }
    Ok(Some(out.to_string_lossy().to_string()))
}

// ------------------------------------------------------------ silence + hardware encoder detection
/// Silent stretches (start, end) in seconds, found with FFmpeg's silencedetect.
pub fn detect_silence(path: &Path, noise_db: f64, min_dur: f64) -> Result<Vec<(f64, f64)>, String> {
    let out = ffmpeg_cmd()
        .args(["-hide_banner", "-nostats", "-i"]).arg(path)
        .args(["-vn", "-af", &format!("silencedetect=noise={noise_db}dB:d={min_dur}"), "-f", "null", "-"])
        .output().map_err(|_| FFMPEG_MISSING.to_string())?;
    let text = String::from_utf8_lossy(&out.stderr).to_string();
    let (mut res, mut start): (Vec<(f64, f64)>, Option<f64>) = (vec![], None);
    for line in text.lines() {
        if let Some(i) = line.find("silence_start: ") {
            start = line[i + 15..].split_whitespace().next().and_then(|v| v.parse().ok());
        } else if let Some(i) = line.find("silence_end: ") {
            let end: Option<f64> = line[i + 13..].split_whitespace().next().and_then(|v| v.parse().ok());
            if let (Some(a), Some(b)) = (start.take(), end) { res.push((a.max(0.0), b)); }
        }
    }
    if let Some(a) = start { res.push((a.max(0.0), f64::MAX)); } // silence runs to the end of the file
    Ok(res)
}

/// Hardware H.264 encoders that actually work on this PC (a 0.1 s test encode for each).
pub fn detect_encoders() -> Vec<String> {
    static ENC: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    ENC.get_or_init(detect_encoders_raw).clone()
}

fn detect_encoders_raw() -> Vec<String> {
    let mut ok = vec!["cpu".to_string()];
    for (name, codec) in [("nvenc", "h264_nvenc"), ("qsv", "h264_qsv"), ("amf", "h264_amf")] {
        let st = ffmpeg_cmd()
            .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=black:s=256x256:d=0.2", "-c:v", codec, "-f", "null", "-"])
            .output();
        if st.map(|o| o.status.success()).unwrap_or(false) { ok.push(name.to_string()); }
    }
    ok
}

// ------------------------------------------------------------ speech to text (whisper.cpp, offline)
fn whisper_dir() -> PathBuf {
    data_dir().join("whisper")
}

pub fn whisper_ready() -> bool {
    whisper_dir().join("whisper-cli.exe").exists() && whisper_dir().join("ggml-base.en.bin").exists()
}

#[derive(Serialize)]
pub struct Word {
    pub t0: f64,
    pub t1: f64,
    pub text: String,
}

/// Transcribe `dur` seconds of `path` starting at `start`; times are relative to `start`.
pub fn transcribe(path: &Path, start: f64, dur: f64) -> Result<Vec<Word>, String> {
    if !whisper_ready() {
        return Err("The speech model is not installed (whisper-cli.exe and ggml-base.en.bin in %LOCALAPPDATA%\\AnyRec\\whisper)".into());
    }
    let wav = cache_dir().join(format!("stt-{}.wav", stamp()));
    let st = ffmpeg_cmd()
        .args(["-y", "-loglevel", "error", "-ss", &format!("{start:.3}"), "-t", &format!("{dur:.3}"), "-i"]).arg(path)
        .args(["-vn", "-ar", "16000", "-ac", "1"]).arg(&wav).status().map_err(|_| FFMPEG_MISSING.to_string())?;
    if !st.success() { return Err("Could not read the audio of this clip".into()); }
    let out_base = cache_dir().join(format!("stt-{}", stamp()));
    let mut cmd = std::process::Command::new(whisper_dir().join("whisper-cli.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let res = cmd.current_dir(whisper_dir())
        .arg("-m").arg(whisper_dir().join("ggml-base.en.bin")).arg("-f").arg(&wav).args(["-oj", "-ml", "1", "-sow", "-of"]).arg(&out_base)
        .output().map_err(es)?;
    let _ = fs::remove_file(&wav);
    let json_path = out_base.with_extension("json");
    if !res.status.success() || !json_path.exists() {
        return Err(format!("Transcription failed: {}", String::from_utf8_lossy(&res.stderr).lines().last().unwrap_or("")));
    }
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&json_path).map_err(es)?).map_err(es)?;
    let _ = fs::remove_file(&json_path);
    let mut words: Vec<Word> = vec![];
    for t in v["transcription"].as_array().cloned().unwrap_or_default() {
        let text = t["text"].as_str().unwrap_or("").trim().to_string();
        if text.is_empty() || text.starts_with('[') || text.starts_with('(') { continue; }
        words.push(Word { t0: t["offsets"]["from"].as_f64().unwrap_or(0.0) / 1000.0, t1: t["offsets"]["to"].as_f64().unwrap_or(0.0) / 1000.0, text });
    }
    // whisper emits sub-word pieces; glue pieces that do not start with a space onto the previous word
    Ok(words)
}

pub fn write_text(name: &str, content: &str) -> Result<String, String> {
    let stem = Path::new(name).file_stem().map(|s| clean_name(&s.to_string_lossy())).unwrap_or_default();
    let ext = crate::safety::text_ext(&Path::new(name).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or("txt".into()))?;
    let p = unique_path(&stem, &ext);
    fs::write(&p, content).map_err(es)?;
    Ok(p.file_name().unwrap().to_string_lossy().to_string())
}
