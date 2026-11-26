//! A folder the user chooses, which agents can browse, search and read. They cannot change it: they queue proposals (an edit,
//! a new file, a command) that only the user's own click applies. Applied edits can be undone while the file is unchanged.
//! Reachable: files inside the folder only; version-control internals, dependency folders and key files are excluded.
//! NOT built: several folders, deleting or renaming files, binary files, a sandbox for commands (an approved command can do
//! anything the user can).
use super::{assets::hash_value, db::{new_id, now, Db}, perm::{self, SideEffect}, tools::Tool, Core};
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};

const MAX_FILE: u64 = 1_000_000;
const MAX_PENDING: usize = 30;
const SKIP_DIRS: [&str; 8] = [".git", "node_modules", "target", ".ssh", ".aws", ".gnupg", "dist", "__pycache__"];

fn private(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with(".env") && !n.ends_with(".example") || [".pem", ".key", ".pfx", ".p12", ".kdbx"].iter().any(|e| n.ends_with(e)) || n.starts_with("id_rsa") || n.starts_with("id_ed25519") || [".npmrc", ".git-credentials", ".netrc", "credentials", "credentials.json", "secrets.json"].contains(&n.as_str())
}

pub fn root(db: &Db) -> Option<PathBuf> { db.kv_get("workspace:root").filter(|s| !s.is_empty()).map(PathBuf::from).filter(|p| p.is_dir()) }

/// Choose the folder (empty to close it). Whole drives and the user's profile are too broad.
pub fn set_root(db: &Db, path: &str, home: Option<&Path>) -> Result<(), String> {
    if path.is_empty() { return db.kv_set("workspace:root", ""); }
    let p = std::fs::canonicalize(path).map_err(|e| format!("cannot open that folder: {e}"))?;
    if !p.is_dir() { return Err("choose a folder".into()); }
    if p.components().filter(|c| matches!(c, Component::Normal(_))).count() == 0 { return Err("a whole drive is too broad; choose a project folder".into()); }
    if home.and_then(|h| std::fs::canonicalize(h).ok()).is_some_and(|h| h.starts_with(&p)) { return Err("that folder holds your whole profile; choose a project folder inside it".into()); }
    let s = p.to_string_lossy().to_string();
    db.kv_set("workspace:root", s.strip_prefix(r"\\?\").filter(|x| !x.starts_with("UNC")).unwrap_or(&s))
}

fn excluded(rel: &Path) -> bool {
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    parts.iter().any(|p| SKIP_DIRS.contains(&p.as_str())) || parts.last().is_some_and(|n| private(n))
}

/// The full path for a relative one, or why it may not be touched.
pub fn resolve(db: &Db, rel: &str) -> Result<PathBuf, String> {
    let root = root(db).ok_or("no workspace folder is open; ask the user to choose one in AI Studio")?;
    let rel = rel.trim().replace('\\', "/");
    let rel = rel.trim_start_matches("./");
    let p = Path::new(rel);
    if rel.is_empty() || p.components().any(|c| !matches!(c, Component::Normal(_))) || rel.split('/').any(|s| s.contains(':') || s.ends_with('.') || s.ends_with(' ')) { return Err(format!("'{rel}' is not a path inside the workspace")); }
    if excluded(p) { return Err(format!("'{rel}' is excluded (private or generated files)")); }
    let full = root.join(p);
    // links are followed before the check, so one pointing outside (or at an excluded file) is refused
    let real_root = std::fs::canonicalize(&root).map_err(|e| e.to_string())?;
    let mut existing = full.as_path();
    while existing.symlink_metadata().is_err() { existing = existing.parent().ok_or("bad path")?; }
    let real = std::fs::canonicalize(existing).map_err(|_| format!("'{rel}' cannot be opened"))?;
    match real.strip_prefix(&real_root) { Ok(r) if !excluded(r) => Ok(full), _ => Err(format!("'{rel}' leads outside the workspace or to an excluded file")) }
}

fn read_text(p: &Path) -> Result<String, String> {
    let m = std::fs::metadata(p).map_err(|_| "there is no such file".to_string())?;
    if !m.is_file() { return Err("that is not a file".into()); }
    if m.len() > MAX_FILE { return Err("the file is larger than 1 MB".into()); }
    String::from_utf8(std::fs::read(p).map_err(|e| e.to_string())?).map_err(|_| "that is not a text file".to_string())
}

/// Relative paths of the files under `dir`, skipping excluded ones and links.
fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>, cap: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if out.len() >= cap { return; }
        let Ok(t) = e.file_type() else { continue };
        let path = e.path();
        let Ok(rel) = path.strip_prefix(root) else { continue };
        if t.is_symlink() || excluded(rel) { continue; }
        let r = rel.to_string_lossy().replace('\\', "/");
        if t.is_dir() { if depth == 0 { out.push(format!("{r}/")); } else { walk(root, &path, depth - 1, out, cap); } } else { out.push(r); }
    }
}

pub fn list(db: &Db, dir: &str, depth: usize) -> Result<Value, String> {
    let root = root(db).ok_or("no workspace folder is open; ask the user to choose one in AI Studio")?;
    let start = if dir.trim().is_empty() || dir == "." { root.clone() } else { resolve(db, dir)? };
    let mut out = vec![];
    walk(&root, &start, depth.min(8), &mut out, 501);
    let more = out.len() > 500; out.truncate(500);
    Ok(json!({"files": out, "truncated": more}))
}

pub fn search(db: &Db, query: &str, name_filter: &str) -> Result<Value, String> {
    let root = root(db).ok_or("no workspace folder is open; ask the user to choose one in AI Studio")?;
    let q = query.to_lowercase();
    if q.trim().is_empty() { return Err("give something to search for".into()); }
    let mut files = vec![];
    walk(&root, &root, 12, &mut files, 5000);
    let (filter, mut hits) = (name_filter.to_lowercase(), vec![]);
    for f in files.iter().filter(|f| !f.ends_with('/') && f.to_lowercase().contains(&filter)) {
        if f.to_lowercase().contains(&q) { hits.push(json!({"path": f, "line": 0, "text": "(file name)"})); }
        if let Ok(t) = resolve(db, f).and_then(|p| read_text(&p)) {
            for (i, l) in t.lines().enumerate().filter(|(_, l)| l.to_lowercase().contains(&q)).take(10) { hits.push(json!({"path": f, "line": i + 1, "text": l.trim().chars().take(200).collect::<String>()})); }
        }
        if hits.len() >= 60 { break; }
    }
    hits.truncate(60);
    Ok(json!({"matches": hits, "filesSearched": files.len()}))
}

pub fn read(db: &Db, path: &str, from: usize, lines: usize) -> Result<Value, String> {
    let t = read_text(&resolve(db, path)?)?;
    let total = t.lines().count();
    let from = from.max(1);
    let (mut text, mut shown) = (String::new(), 0);
    for (i, l) in t.lines().enumerate().skip(from - 1).take(lines.clamp(1, 600)) {
        if text.len() + l.len() > 10_000 && shown > 0 { break; }
        text.push_str(&format!("{}\t{}\n", i + 1, l.chars().take(2000).collect::<String>())); shown += 1;
    }
    let mut out = json!({"path": path, "from": from, "shown": shown, "totalLines": total, "text": text});
    let rules = super::rulefiles::for_file(db, path);
    if !rules.is_empty() { out["projectRules"] = json!(rules); }
    Ok(out)
}

// ---- the user's own editor ----
/// Every file the workspace shows, as relative paths.
pub fn files(db: &Db) -> Vec<String> { let Some(r) = root(db) else { return vec![] }; let mut out = vec![]; walk(&r, &r, 12, &mut out, 3000); out.retain(|f| !f.ends_with('/')); out }
/// A whole file and the mark of its content.
pub fn open_file(db: &Db, path: &str) -> Result<Value, String> { let t = read_text(&resolve(db, path)?)?; Ok(json!({"text": t, "hash": hash_value(&json!(t))})) }
/// Save what the user typed, unless the file changed since they opened it. Returns the new mark.
pub fn save_file(db: &Db, path: &str, text: &str, seen: &str) -> Result<String, String> {
    let p = resolve(db, path)?;
    if text.len() as u64 > MAX_FILE { return Err("the file would be larger than 1 MB".into()); }
    if hash_value(&json!(read_text(&p)?)) != seen { return Err("the file changed on disk since you opened it; reload it first".into()); }
    std::fs::write(&p, text).map_err(|e| format!("could not save: {e}"))?;
    audit(db, "save", path);
    Ok(hash_value(&json!(text)))
}
/// Files the user named in a message as @path or @"path with spaces": their contents, to send along.
pub fn mentioned(db: &Db, message: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for (i, _) in message.match_indices('@') {
        if message[..i].chars().next_back().is_some_and(|c| !c.is_whitespace() && c != '(') { continue; }
        let rest = &message[i + 1..];
        let path = match rest.strip_prefix('"') { Some(q) => q.split('"').next().unwrap_or(""), None => rest.split(char::is_whitespace).next().unwrap_or("").trim_end_matches(['.', ',', ':', ';', '!', '?', ')', '،', '؟']) };
        if path.is_empty() || out.len() >= 5 || out.iter().any(|x| x.0 == path) { continue; }
        let Ok(t) = resolve(db, path).and_then(|p| read_text(&p)) else { continue };
        let mut text: String = t.chars().take(8000).collect();
        if text.len() < t.len() { text.push_str("\n[shortened: read the rest with files__read]"); }
        out.push((path.to_string(), super::hooks::redact(&text).0));
    }
    out
}

// ---- proposals ----
fn load(db: &Db) -> Vec<Value> { db.kv_get("workspace:changes").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn store(db: &Db, mut v: Vec<Value>) -> Result<(), String> {
    // keep every pending one and the latest finished ones
    let mut done = 0; v.reverse(); v.retain(|c| c["state"] == "pending" || { done += 1; done <= 30 }); v.reverse();
    db.kv_set("workspace:changes", &json!(v).to_string())
}
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub fn changes(db: &Db) -> Vec<Value> { let r = root(db).map(|p| p.to_string_lossy().to_string()); load(db).into_iter().filter(|c| c["root"].as_str() == r.as_deref()).collect() }

fn queue(db: &Db, mut c: Value) -> Result<Value, String> {
    let _g = LOCK.lock().unwrap();
    let mut all = load(db);
    if all.iter().filter(|x| x["state"] == "pending").count() >= MAX_PENDING { return Err("too many changes are waiting; ask the user to review them first".into()); }
    let id = new_id("chg");
    c["id"] = json!(id); c["state"] = json!("pending"); c["ts"] = json!(now()); c["root"] = json!(root(db).map(|p| p.to_string_lossy().to_string()));
    all.push(c); store(db, all)?;
    Ok(json!({"id": id, "state": "pending", "note": "Nothing has changed yet. The user reviews it in AI Studio and applies or rejects it."}))
}

/// The one place in `text` where `old` occurs, replaced. Line endings follow the file.
fn replaced(text: &str, old: &str, new: &str) -> Result<String, String> {
    let fix = |s: &str| { let s = s.replace("\r\n", "\n"); if text.contains("\r\n") { s.replace('\n', "\r\n") } else { s } };
    let (old, new) = (fix(old), fix(new));
    match text.matches(&old).count() { 1 => Ok(text.replacen(&old, &new, 1)), 0 => Err("old_text was not found in the file; read it again and copy it exactly, without line numbers".into()), n => Err(format!("old_text occurs {n} times; include more surrounding lines")) }
}

pub fn propose_edit(db: &Db, path: &str, old: &str, new: &str, why: &str) -> Result<Value, String> {
    if old.is_empty() || old == new { return Err("give the exact text to replace and something different to put there".into()); }
    let t = read_text(&resolve(db, path)?)?;
    replaced(&t, old, new)?;
    if old.len() + new.len() > 100_000 { return Err("propose smaller edits".into()); }
    queue(db, json!({"kind": "edit", "path": path, "old": old, "new": new, "why": why}))
}
pub fn propose_file(db: &Db, path: &str, content: &str, why: &str) -> Result<Value, String> {
    let p = resolve(db, path)?;
    if content.len() > 200_000 { return Err("the new file is too large".into()); }
    let base = if p.exists() { Some(hash_value(&json!(read_text(&p)?))) } else { None };
    queue(db, json!({"kind": "file", "path": path, "new": content, "replaces": base.is_some(), "base": base, "why": why}))
}
pub fn propose_command(db: &Db, command: &str, why: &str) -> Result<Value, String> {
    root(db).ok_or("no workspace folder is open")?;
    if command.trim().is_empty() || command.len() > 2000 { return Err("give one command of at most 2000 characters".into()); }
    // what the user reads must be what runs
    if command.chars().any(|c| (c.is_control() && c != '\n' && c != '\t') || ('\u{200b}'..='\u{200f}').contains(&c) || ('\u{202a}'..='\u{202e}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c)) { return Err("the command contains hidden characters".into()); }
    queue(db, json!({"kind": "command", "command": command.trim(), "why": why}))
}

fn run_command(dir: &Path, command: &str, limit: std::time::Duration) -> Result<(bool, String), String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut c = Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-Command", command]).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    let mut child = c.spawn().map_err(|e| format!("could not start: {e}"))?;
    let drain = |mut r: Box<dyn Read + Send>| { let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>(); std::thread::spawn(move || { let mut b = [0u8; 4096]; while let Ok(n) = r.read(&mut b) { if n == 0 || tx.send(b[..n].to_vec()).is_err() { break; } } }); rx };
    let (out, err) = (drain(Box::new(child.stdout.take().ok_or("no output")?)), drain(Box::new(child.stderr.take().ok_or("no output")?)));
    let (start, mut text) = (std::time::Instant::now(), Vec::new());
    let mut keep = |text: &mut Vec<u8>| for rx in [&out, &err] { while let Ok(b) = rx.try_recv() { text.extend(b); if text.len() > 40_000 { text.drain(..text.len() - 40_000); } } };
    let status = loop {
        keep(&mut text);
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? { break Some(s); }
        if start.elapsed() > limit || perm::is_stopped() {
            let mut k = Command::new("taskkill"); k.args(["/T", "/F", "/PID", &child.id().to_string()]);
            #[cfg(windows)]
            { use std::os::windows::process::CommandExt; k.creation_flags(0x0800_0000); }
            let _ = k.output(); let _ = child.kill(); let _ = child.wait(); break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    };
    std::thread::sleep(std::time::Duration::from_millis(120));
    keep(&mut text);
    let mut s = String::from_utf8_lossy(&text).to_string();
    if status.is_none() { s.push_str("\n[stopped: time limit or emergency stop]"); }
    Ok((status.is_some_and(|x| x.success()), super::hooks::redact(&s).0))
}

fn audit(db: &Db, action: &str, what: &str) { let _ = db.with(|c| c.execute("INSERT INTO audit(ts,actor,tool,args_hash,side_effect,decision,reason,cost) VALUES(?1,'user',?2,NULL,'write','allow',?3,0)", rusqlite::params![now(), format!("workspace.{action}"), what])); }

/// The user's decision: "apply", "reject" or "undo". Only the app's own screen calls this.
pub fn decide(db: &Db, id: &str, action: &str) -> Result<Value, String> {
    let mut c = changes(db).into_iter().find(|c| c["id"] == id).ok_or("that change is not in this workspace")?;
    let state = c["state"].as_str().unwrap_or("").to_string();
    let s = |c: &Value, k: &str| c[k].as_str().unwrap_or("").to_string();
    match (action, state.as_str()) {
        ("reject", "pending") => c["state"] = json!("rejected"),
        ("apply", "pending") if c["kind"] == "command" => {
            if perm::is_stopped() { return Err("the emergency stop is on".into()); }
            update(db, id, |x| x["state"] = json!("running"))?;
            audit(db, "run", &s(&c, "command"));
            let result = run_command(&root(db).ok_or("no workspace folder")?, &s(&c, "command"), std::time::Duration::from_secs(120));
            let (ok, out) = result.unwrap_or_else(|e| (false, e));
            c["state"] = json!(if ok { "applied" } else { "failed" }); c["output"] = json!(out);
        }
        ("apply", "pending") => {
            let p = resolve(db, &s(&c, "path"))?;
            let before = if p.exists() { Some(read_text(&p)?) } else { None };
            let after = if c["kind"] == "edit" { replaced(before.as_deref().ok_or("the file no longer exists")?, &s(&c, "old"), &s(&c, "new"))? }
                else {
                    if before.as_ref().map(|t| hash_value(&json!(t))) != c["base"].as_str().map(String::from) { return Err("the file changed after this was proposed; reject it and ask again".into()); }
                    s(&c, "new")
                };
            if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
            std::fs::write(&p, &after).map_err(|e| format!("could not write: {e}"))?;
            c["before"] = json!(before); c["after_hash"] = json!(hash_value(&json!(after))); c["state"] = json!("applied");
            audit(db, "apply", &s(&c, "path"));
        }
        ("undo", "applied") if c["kind"] != "command" => {
            let p = resolve(db, &s(&c, "path"))?;
            if c["after_hash"].as_str() != Some(hash_value(&json!(read_text(&p)?)).as_str()) { return Err("the file changed since; undo it by hand".into()); }
            match c["before"].as_str() { Some(t) => std::fs::write(&p, t).map_err(|e| e.to_string())?, None => std::fs::remove_file(&p).map_err(|e| e.to_string())? }
            c["state"] = json!("undone");
            audit(db, "undo", &s(&c, "path"));
        }
        _ => return Err(format!("a {state} change cannot be {action}d")),
    }
    let done = c.clone();
    update(db, id, move |x| *x = done)?;
    Ok(c)
}
fn update(db: &Db, id: &str, f: impl FnOnce(&mut Value)) -> Result<(), String> { let _g = LOCK.lock().unwrap(); let mut all = load(db); if let Some(x) = all.iter_mut().find(|x| x["id"] == id) { f(x); } store(db, all) }

pub fn register_tools(core: &Core) {
    let obj = |req: &[&str], props: Value| json!({"type": "object", "required": req, "properties": props});
    let st = json!({"type": "string"});
    let int = json!({"type": "integer", "minimum": 0});
    let s = |a: &Value, k: &str| a[k].as_str().unwrap_or("").to_string();
    core.tools.register(Tool::new("files.list", "List files in the workspace folder the user opened. 'dir' is relative; 'depth' limits how deep to go (default 2).", SideEffect::Read, obj(&[], json!({"dir": st, "depth": int})), move |c, a| list(&c.db, &s(a, "dir"), a["depth"].as_u64().unwrap_or(2) as usize)));
    core.tools.register(Tool::new("files.search", "Search file names and contents in the workspace (plain text, not case sensitive). 'path_contains' narrows by path.", SideEffect::Read, obj(&["query"], json!({"query": st, "path_contains": st})), move |c, a| search(&c.db, &s(a, "query"), &s(a, "path_contains"))));
    core.tools.register(Tool::new("files.read", "Read a workspace text file with line numbers. Use 'from' and 'lines' for long files.", SideEffect::Read, obj(&["path"], json!({"path": st, "from": int, "lines": int})), move |c, a| read(&c.db, &s(a, "path"), a["from"].as_u64().unwrap_or(1) as usize, a["lines"].as_u64().unwrap_or(250) as usize)));
    core.tools.register(Tool::new("files.propose_edit", "Propose replacing one exact, unique piece of a file. Read the file first. The user must apply it.", SideEffect::Read, obj(&["path", "old_text", "new_text", "why"], json!({"path": st, "old_text": st, "new_text": st, "why": st})), move |c, a| propose_edit(&c.db, &s(a, "path"), &s(a, "old_text"), &s(a, "new_text"), &s(a, "why"))));
    core.tools.register(Tool::new("files.propose_file", "Propose a new file, or a complete rewrite of one. The user must apply it.", SideEffect::Read, obj(&["path", "content", "why"], json!({"path": st, "content": st, "why": st})), move |c, a| propose_file(&c.db, &s(a, "path"), &s(a, "content"), &s(a, "why"))));
    core.tools.register(Tool::new("files.propose_command", "Propose a PowerShell command to run in the workspace folder (tests, build). It runs only when the user clicks Run; read the result with files.changes.", SideEffect::Read, obj(&["command", "why"], json!({"command": st, "why": st})), move |c, a| propose_command(&c.db, &s(a, "command"), &s(a, "why"))));
    core.tools.register(Tool::new("files.changes", "The proposed changes and commands with their state, and command output.", SideEffect::Read, obj(&[], json!({})), |c, _| Ok(json!(changes(&c.db).iter().rev().take(12).map(|x| { let out: Vec<char> = x["output"].as_str().unwrap_or("").chars().collect(); json!({"id": x["id"], "kind": x["kind"], "path": x["path"], "command": x["command"], "state": x["state"], "output": out[out.len().saturating_sub(3000)..].iter().collect::<String>()}) }).collect::<Vec<_>>()))));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (Db, PathBuf) {
        let base = std::env::temp_dir().join(new_id("ws-test")); let d = base.join("proj");
        std::fs::create_dir_all(d.join("src")).unwrap(); std::fs::create_dir_all(d.join(".git")).unwrap();
        std::fs::write(d.join("src/a.txt"), "one\r\ntwo\r\nthree\r\n").unwrap(); std::fs::write(d.join(".env"), "TOKEN=x two").unwrap(); std::fs::write(d.join(".git/config"), "two").unwrap();
        std::fs::write(base.join("outside.txt"), "two").unwrap();
        let db = Db::memory().unwrap(); set_root(&db, d.to_str().unwrap(), None).unwrap(); (db, d)
    }

    #[test]
    fn only_ordinary_files_inside_the_folder_are_reachable() {
        let (db, d) = setup();
        for bad in ["../outside.txt", "..\\outside.txt", "C:\\Windows\\win.ini", "/etc/passwd", ".env", ".ENV", ".env.", ".git/config", "src/../.env", "src/a.txt:stream", "server.key", ""] { assert!(read(&db, bad, 1, 10).is_err(), "{bad}"); }
        assert!(propose_file(&db, "../x.txt", "x", "w").is_err() && propose_file(&db, ".git/hooks/pre-commit", "x", "w").is_err());
        let l = list(&db, "", 3).unwrap().to_string(); assert!(l.contains("src/a.txt") && !l.contains(".env") && !l.contains("config"), "{l}");
        let s = search(&db, "two", "").unwrap(); assert_eq!(s["matches"].as_array().unwrap().len(), 1, "{s}");
        assert!(read(&db, "src/a.txt", 2, 1).unwrap()["text"].as_str().unwrap().starts_with("2\ttwo"));
        assert!(set_root(&db, d.to_str().unwrap(), Some(&d.join("src"))).unwrap_err().contains("profile"));
        assert!(set_root(&db, "C:\\", None).is_err());
    }

    #[test]
    fn nothing_changes_until_the_user_applies_and_undo_restores() {
        let (db, d) = setup(); let f = d.join("src/a.txt");
        assert!(propose_edit(&db, "src/a.txt", "missing", "x", "w").is_err());
        let id = propose_edit(&db, "src/a.txt", "two\nthree", "2\n3", "numbers").unwrap()["id"].as_str().unwrap().to_string();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one\r\ntwo\r\nthree\r\n");
        decide(&db, &id, "apply").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one\r\n2\r\n3\r\n");
        assert!(decide(&db, &id, "apply").is_err());
        decide(&db, &id, "undo").unwrap(); assert_eq!(std::fs::read_to_string(&f).unwrap(), "one\r\ntwo\r\nthree\r\n");
        let id = propose_file(&db, "new/b.txt", "hi", "w").unwrap()["id"].as_str().unwrap().to_string();
        assert!(!d.join("new").exists()); decide(&db, &id, "apply").unwrap(); decide(&db, &id, "undo").unwrap(); assert!(!d.join("new/b.txt").exists());
        // a rewrite is refused if the file moved on
        let id = propose_file(&db, "src/a.txt", "all new", "w").unwrap()["id"].as_str().unwrap().to_string();
        std::fs::write(&f, "edited by the user").unwrap();
        assert!(decide(&db, &id, "apply").unwrap_err().contains("changed")); decide(&db, &id, "reject").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "edited by the user");
    }

    #[test]
    fn a_command_runs_only_on_the_users_decision_and_is_time_limited() {
        let (db, d) = setup();
        assert!(propose_command(&db, "echo a\u{202e}b", "w").is_err());
        let id = propose_command(&db, "Set-Content ran.txt yes; Write-Output done", "w").unwrap()["id"].as_str().unwrap().to_string();
        assert!(!d.join("ran.txt").exists());
        let r = decide(&db, &id, "apply").unwrap();
        assert!(r["state"] == "applied" && r["output"].as_str().unwrap().contains("done") && d.join("ran.txt").exists(), "{r}");
        assert!(decide(&db, &id, "undo").is_err());
        let (ok, out) = run_command(&d, "Start-Sleep 30", std::time::Duration::from_millis(500)).unwrap();
        assert!(!ok && out.contains("time limit"));
    }

    #[test]
    fn the_user_can_edit_with_conflict_detection_and_mention_files() {
        let (db, d) = setup();
        assert_eq!(files(&db), vec!["src/a.txt"]);
        let o = open_file(&db, "src/a.txt").unwrap();
        let h = save_file(&db, "src/a.txt", "mine", o["hash"].as_str().unwrap()).unwrap();
        assert!(save_file(&db, "src/a.txt", "stale", o["hash"].as_str().unwrap()).unwrap_err().contains("changed"));
        assert!(save_file(&db, ".env", "x", &h).is_err() && open_file(&db, "../outside.txt").is_err());
        std::fs::write(d.join("b c.md"), "spaced").unwrap();
        let m = mentioned(&db, "look at @src/a.txt, and @\"b c.md\" but not me@src/a.txt, @.env or @../outside.txt");
        assert_eq!(m, vec![("src/a.txt".to_string(), "mine".to_string()), ("b c.md".to_string(), "spaced".to_string())]);
    }

    #[test]
    fn agents_get_no_way_to_apply() {
        let c = Core::in_memory().unwrap(); register_tools(&c);
        for t in c.tools.describe() { let n = t["name"].as_str().unwrap(); assert!(n.starts_with("files.") && !n.contains("apply") && !n.contains("decide") && !n.contains("open"), "{n}"); }
    }
}
