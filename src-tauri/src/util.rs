use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn es<E: ToString>(e: E) -> String {
    e.to_string()
}

/// Debug builds only: tests and documentation screenshots point AnyRec at throwaway folders.
pub fn dev_dir(var: &str) -> Option<PathBuf> {
    if cfg!(debug_assertions) { std::env::var_os(var).map(PathBuf::from) } else { None }
}

pub fn media_dir() -> PathBuf {
    let dir = dev_dir("ANYREC_MEDIA_DIR").unwrap_or_else(|| dirs::video_dir().unwrap_or_else(|| PathBuf::from(".")).join("AnyRec"));
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn data_dir() -> PathBuf {
    let dir = dev_dir("ANYREC_DATA_DIR").unwrap_or_else(|| dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("AnyRec"));
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn cache_dir() -> PathBuf {
    let dir = data_dir().join("cache");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn stamp() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Resolve a library id (a bare file name) to a path inside the recordings folder.
pub fn safe_id(id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("invalid id".into());
    }
    Ok(media_dir().join(id))
}

/// Prefer a copy installed for AnyRec, otherwise rely on PATH.
pub fn ffmpeg_path() -> PathBuf {
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) {
        let bundled = dir.join("ffmpeg.exe");
        if bundled.exists() {
            return bundled;
        }
    }
    let p = data_dir().join("bin").join("ffmpeg.exe");
    if p.exists() {
        p
    } else {
        PathBuf::from("ffmpeg")
    }
}

pub fn ffmpeg_cmd() -> Command {
    let mut cmd = Command::new(ffmpeg_path());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

pub const FFMPEG_MISSING: &str = "FFmpeg not found. Install FFmpeg and add it to PATH.";
