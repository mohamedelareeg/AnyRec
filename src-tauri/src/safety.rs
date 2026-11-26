//! Checks on values that arrive from the web view before they reach the file system or a process.
use std::path::{Component, Path};

/// A web link that may be handed to Windows: http(s) only, no spaces, quotes or control characters.
pub fn web_url(u: &str) -> Result<&str, String> {
    let ok = (u.starts_with("https://") || u.starts_with("http://")) && u.len() < 2048 && !u.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"');
    if ok { Ok(u) } else { Err("only web links can be opened".into()) }
}

/// `p` is really inside `dir`: no `..`, and links are resolved.
pub fn inside(p: &Path, dir: &Path) -> bool {
    if p.components().any(|c| matches!(c, Component::ParentDir)) { return false; }
    let canon = |x: &Path| std::fs::canonicalize(x).ok();
    let Some(d) = canon(dir) else { return false };
    // a file that does not exist yet is judged by its parent folder
    canon(p).or_else(|| p.parent().and_then(canon)).is_some_and(|c| c.starts_with(&d))
}

/// Extensions the app itself writes as text; nothing that Windows would run.
pub fn text_ext(ext: &str) -> Result<String, String> {
    let e = ext.to_ascii_lowercase();
    if ["txt", "json", "srt", "vtt", "md", "csv"].contains(&e.as_str()) { Ok(e) } else { Err(format!("AnyRec does not write .{e} files")) }
}

pub fn export_format(f: &str) -> Result<&str, String> {
    match f { "" => Ok("mp4"), "mp4" | "gif" | "mp3" => Ok(f), _ => Err("unknown export format".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_cannot_smuggle_commands() {
        assert!(web_url("https://example.com/a?x=1&y=2").is_ok(), "ampersands are legitimate and never reach a shell");
        for bad in ["file:///c:/windows", "calc.exe", "https://a b", "https://a\"&calc", "https://a\r\ncalc"] { assert!(web_url(bad).is_err(), "{bad}"); }
        let src = include_str!("lib.rs");
        assert!(!src.contains(r#"Command::new("cmd")"#), "no command shell may be used to open links");
    }

    #[test]
    fn parent_segments_and_outside_paths_are_refused() {
        let base = std::env::temp_dir().join(format!("anyrec-safe-{}", std::process::id()));
        let inner = base.join("cache");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(base.join("secret.txt"), "x").unwrap();
        std::fs::write(inner.join("ok.mp4"), "x").unwrap();
        assert!(inside(&inner.join("ok.mp4"), &inner));
        assert!(inside(&inner.join("new.mp4"), &inner));
        assert!(!inside(&inner.join("..").join("secret.txt"), &inner));
        assert!(!inside(&base.join("secret.txt"), &inner));
        assert!(!inside(&inner.join("..").join("missing.txt"), &inner));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn only_harmless_extensions_and_known_formats() {
        assert_eq!(text_ext("SRT").unwrap(), "srt");
        for bad in ["exe", "bat", "cmd", "js", "ps1", "lnk", ""] { assert!(text_ext(bad).is_err(), "{bad}"); }
        assert!(export_format("mp4/../../x").is_err());
        assert_eq!(export_format("").unwrap(), "mp4");
    }
}
