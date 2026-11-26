//! AnyRec as an MCP client (A2.2): connect outside servers and use their tools without trusting them.
//! Follows revision 2026-07-28 (stateless, per-request `_meta`) and falls back to the older `initialize` handshake.
//! Defences: every tool is off until the user allows it, treated as destructive until the user says otherwise, pinned to a hash of its
//! name, description and schema (re-checked before every call), namespaced, size-capped and rate limited; local servers get a minimal
//! environment plus the variables the user configured. Resources and prompts are fetched only when the user asks.
//! NOT provided: a sandbox (a local server is a normal program with the user's rights), OAuth, connection pooling,
//! multi round-trip input, tasks.
use super::{assets::hash_value, db::{now, Db}, secrets, skills};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, process::{Child, Command, Stdio}, sync::{mpsc, Mutex, OnceLock}, time::{Duration, Instant}};

pub const MIGRATION: &str = r#"
CREATE TABLE mcp_server(name TEXT PRIMARY KEY, transport TEXT NOT NULL, target TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 1,
  era TEXT, error TEXT, failures INTEGER NOT NULL DEFAULT 0, created INTEGER NOT NULL);
CREATE TABLE mcp_tool(server TEXT NOT NULL, name TEXT NOT NULL, description TEXT NOT NULL, schema TEXT NOT NULL, hash TEXT NOT NULL,
  allowed INTEGER NOT NULL DEFAULT 0, side_effect TEXT NOT NULL DEFAULT 'destructive', note TEXT, previous TEXT, PRIMARY KEY(server, name));
"#;

pub const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-06-18";
const MAX_TOOLS: usize = 200;
const MAX_RESULT: usize = 20_000;
const MAX_MESSAGE: u64 = 2_000_000;
const CALLS_PER_MINUTE: usize = 30;
pub const SIDE_EFFECTS: [&str; 5] = ["read", "write", "spend", "publish", "destructive"];

#[derive(Debug)]
enum Fail { Rpc(i64, String), Other(String) }
impl Fail { fn text(self) -> String { match self { Fail::Rpc(c, m) => format!("the server answered with error {c}: {m}"), Fail::Other(m) => m } } }

/// What is in a JSON-RPC reply.
fn reply(v: Value) -> Result<Value, Fail> {
    if let Some(e) = v.get("error") { return Err(Fail::Rpc(e["code"].as_i64().unwrap_or(0), e["message"].as_str().unwrap_or("").chars().take(300).collect())); }
    let r = v.get("result").cloned().ok_or(Fail::Other("the server sent neither a result nor an error".into()))?;
    match r["resultType"].as_str() { None | Some("complete") => Ok(r), Some(other) => Err(Fail::Other(format!("the server asked for more input ({other}), which AnyRec does not support yet"))) }
}

enum Conn {
    Stdio { child: Child, lines: mpsc::Receiver<String> },
    Http { url: String, token: Option<secrets::Secret>, extra: Vec<(String, secrets::Secret)>, session: Option<String> },
}
impl Drop for Conn { fn drop(&mut self) { if let Conn::Stdio { child, .. } = self { drop(child.stdin.take()); for _ in 0..20 { if matches!(child.try_wait(), Ok(Some(_))) { return; } std::thread::sleep(Duration::from_millis(25)); } let _ = child.kill(); let _ = child.wait(); } } }

/// Local servers do not inherit the app's environment, so keys in it stay private.
fn command(argv: &[String]) -> Result<Command, String> {
    let (program, args) = argv.split_first().ok_or("no program given")?;
    let mut c = Command::new(program);
    c.args(args).env_clear();
    for k in ["SystemRoot", "SystemDrive", "ComSpec", "PATH", "PATHEXT", "TEMP", "TMP", "APPDATA", "LOCALAPPDATA", "USERPROFILE", "HOMEDRIVE", "HOMEPATH", "ProgramFiles", "ProgramData", "HOME"] { if let Some(v) = std::env::var_os(k) { c.env(k, v); } }
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    Ok(c)
}

/// Where the value of one environment variable or header of a server is kept.
pub fn value_name(server: &str, key: &str) -> String { format!("mcpv-{server}-{key}") }
fn values(target: &Value, kind: &str, server: &str) -> Result<Vec<(String, secrets::Secret)>, String> {
    target[kind].as_array().into_iter().flatten().filter_map(|k| k.as_str()).map(|k| secrets::get(&value_name(server, k)).map(|v| (k.to_string(), v)).ok_or(format!("no value is stored for {k}; set it in the configuration"))).collect()
}

/// The latest lines of each server: what it printed and what happened. Kept in memory only.
fn logs_store() -> &'static Mutex<HashMap<String, std::collections::VecDeque<String>>> { static L: OnceLock<Mutex<HashMap<String, std::collections::VecDeque<String>>>> = OnceLock::new(); L.get_or_init(Default::default) }
fn log(server: &str, hide: &[String], line: &str) {
    let mut text: String = line.chars().filter(|c| !c.is_control()).take(500).collect();
    for h in hide { text = text.replace(h.as_str(), "[hidden]"); }
    let text = super::hooks::redact(&text).0;
    if let Ok(mut m) = logs_store().lock() { let q = m.entry(server.to_string()).or_default(); q.push_back(format!("{} {text}", now())); while q.len() > 200 { q.pop_front(); } }
}
pub fn logs(server: &str) -> Vec<String> { logs_store().lock().ok().and_then(|m| m.get(server).map(|q| q.iter().cloned().collect())).unwrap_or_default() }

pub fn check_url(u: &str) -> Result<(), String> {
    let local = ["http://127.0.0.1:", "http://127.0.0.1/", "http://localhost:", "http://localhost/"].iter().any(|p| u.starts_with(p));
    if (u.starts_with("https://") || local) && !u.chars().any(|c| c.is_whitespace() || c.is_control()) && !u.contains('@') { Ok(()) } else { Err("the address must be https:// (plain http only for this PC)".into()) }
}

struct Client { conn: Conn, modern: bool, next: u64, timeout: Duration }

impl Client {
    fn open(transport: &str, target: &Value, name: &str, timeout: Duration) -> Result<Client, String> {
        let conn = match transport {
            "stdio" => {
                let argv: Vec<String> = serde_json::from_value(target["argv"].clone()).map_err(|_| "bad command")?;
                let env = values(target, "env", name)?;
                let mut cmd = command(&argv)?;
                for (k, v) in &env { cmd.env(k, v.expose()); }
                let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("could not start the server: {e}"))?;
                if let Some(err) = child.stderr.take() {
                    let (server, hide): (String, Vec<String>) = (name.to_string(), env.iter().map(|e| e.1.expose().to_string()).filter(|v| v.len() >= 4).collect());
                    std::thread::spawn(move || { let mut r = BufReader::new(err); loop { let mut line = Vec::new(); match (&mut r).take(4000).read_until(b'\n', &mut line) { Ok(0) | Err(_) => break, Ok(_) => log(&server, &hide, &String::from_utf8_lossy(&line)) } } });
                }
                let out = child.stdout.take().ok_or("no output")?;
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || { let mut r = BufReader::new(out); loop { let mut line = String::new(); match (&mut r).take(MAX_MESSAGE).read_line(&mut line) { Ok(0) | Err(_) => break, Ok(_) => if !line.ends_with('\n') || tx.send(line).is_err() { break } } } });
                Conn::Stdio { child, lines: rx }
            }
            "http" => { let url = target["url"].as_str().ok_or("bad address")?.to_string(); check_url(&url)?; Conn::Http { url, token: secrets::get(&format!("mcp-{name}")), extra: values(target, "headers", name)?, session: None } }
            _ => return Err("unknown transport".into()),
        };
        let mut c = Client { conn, modern: true, next: 0, timeout };
        c.negotiate()?;
        Ok(c)
    }

    /// Probe with `server/discover`; anything other than a modern answer means an older server.
    fn negotiate(&mut self) -> Result<(), String> {
        let short = Duration::from_secs(15).min(self.timeout);
        let probe_timeout = std::mem::replace(&mut self.timeout, short);
        let probe = self.request("server/discover", json!({}), None);
        self.timeout = probe_timeout;
        match probe {
            Ok(r) => { if !r["supportedVersions"].as_array().is_some_and(|v| v.iter().any(|x| x == MODERN)) { return Err(format!("the server does not speak revision {MODERN}")); } Ok(()) }
            Err(Fail::Rpc(c @ (-32022 | -32021 | -32020), m)) => Err(format!("the server refused the connection ({c}): {m}")),
            Err(_) => {
                self.modern = false;
                self.request("initialize", json!({"protocolVersion": LEGACY, "capabilities": {}, "clientInfo": {"name": "anyrec", "version": env!("CARGO_PKG_VERSION")}}), None).map_err(Fail::text)?;
                self.notify("notifications/initialized")
            }
        }
    }

    fn notify(&mut self, method: &str) -> Result<(), String> {
        let msg = json!({"jsonrpc": "2.0", "method": method});
        match &mut self.conn {
            Conn::Stdio { child, .. } => writeln!(child.stdin.as_mut().ok_or("closed")?, "{msg}").map_err(|e| e.to_string()),
            Conn::Http { url, token, extra, session } => { let _ = http(url, token.as_ref(), extra, session.as_deref(), &[], &msg, self.timeout); Ok(()) }
        }
    }

    fn request(&mut self, method: &str, mut params: Value, name_header: Option<&str>) -> Result<Value, Fail> {
        self.next += 1;
        let id = self.next;
        if self.modern { params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": MODERN, "io.modelcontextprotocol/clientInfo": {"name": "anyrec", "version": env!("CARGO_PKG_VERSION")}, "io.modelcontextprotocol/clientCapabilities": {}}); }
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let deadline = Instant::now() + self.timeout;
        match &mut self.conn {
            Conn::Stdio { child, lines } => {
                writeln!(child.stdin.as_mut().ok_or(Fail::Other("closed".into()))?, "{msg}").map_err(|e| Fail::Other(format!("the server stopped: {e}")))?;
                loop {
                    let left = deadline.saturating_duration_since(Instant::now());
                    let line = lines.recv_timeout(left).map_err(|e| Fail::Other(match e { mpsc::RecvTimeoutError::Timeout => "the server did not answer in time".into(), _ => "the server closed the connection".into() }))?;
                    let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                    if v["id"] == json!(id) && v.get("method").is_none() { return reply(v); }
                }
            }
            Conn::Http { url, token, extra, session } => {
                let mut headers = vec![];
                if self.modern { headers.push(("MCP-Protocol-Version", MODERN.to_string())); headers.push(("Mcp-Method", method.to_string())); if let Some(n) = name_header { headers.push(("Mcp-Name", n.to_string())); } }
                let (v, new_session) = http(url, token.as_ref(), extra, session.as_deref(), &headers, &msg, self.timeout)?;
                if new_session.is_some() { *session = new_session; }
                reply(v.into_iter().find(|m| m["id"] == json!(id)).ok_or(Fail::Other("the server sent no reply".into()))?)
            }
        }
    }

    fn tools(&mut self) -> Result<Vec<Value>, String> {
        let (mut all, mut cursor) = (vec![], None::<String>);
        for _ in 0..10 {
            let r = self.request("tools/list", cursor.as_ref().map(|c| json!({"cursor": c})).unwrap_or(json!({})), None).map_err(Fail::text)?;
            all.extend(r["tools"].as_array().cloned().unwrap_or_default());
            cursor = r["nextCursor"].as_str().map(String::from);
            if cursor.is_none() || all.len() >= MAX_TOOLS { break; }
        }
        all.truncate(MAX_TOOLS);
        Ok(all)
    }
}

/// One POST. The reply may be a JSON object or an event stream; both are returned as a list of messages.
fn http(url: &str, token: Option<&secrets::Secret>, extra: &[(String, secrets::Secret)], session: Option<&str>, headers: &[(&str, String)], msg: &Value, timeout: Duration) -> Result<(Vec<Value>, Option<String>), Fail> {
    // redirects are not followed: they could carry the token somewhere else
    let agent = ureq::AgentBuilder::new().redirects(0).timeout(timeout).build();
    let mut req = agent.post(url).set("accept", "application/json, text/event-stream").set("content-type", "application/json");
    for (k, v) in headers { req = req.set(k, v); }
    if let Some(t) = token { req = req.set("authorization", &format!("Bearer {}", t.expose())); }
    for (k, v) in extra { req = req.set(k, v.expose()); }
    if let Some(s) = session { req = req.set("mcp-session-id", s); }
    let resp = match req.send_string(&msg.to_string()) {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => {
            let mut body = String::new(); let _ = r.into_reader().take(MAX_MESSAGE).read_to_string(&mut body);
            return match serde_json::from_str::<Value>(&body) { Ok(v) if v.get("error").is_some() => Ok((vec![v], None)), _ => Err(Fail::Other(format!("the server answered HTTP {code}"))) };
        }
        Err(e) => return Err(Fail::Other(format!("could not reach the server: {}", e.kind()))),
    };
    if (300..400).contains(&resp.status()) { return Err(Fail::Other("the server tried to redirect, which is not allowed".into())); }
    let (new_session, stream) = (resp.header("mcp-session-id").map(String::from), resp.content_type() == "text/event-stream");
    let mut reader = BufReader::new(resp.into_reader().take(MAX_MESSAGE));
    if !stream { let mut body = String::new(); reader.read_to_string(&mut body).map_err(|e| Fail::Other(e.to_string()))?; return Ok((serde_json::from_str(&body).ok().into_iter().collect(), new_session)); }
    let mut out = vec![];
    for line in reader.lines().map_while(Result::ok) {
        if let Some(v) = line.strip_prefix("data:").and_then(|d| serde_json::from_str::<Value>(d.trim()).ok()) { let done = v["id"] == msg["id"] && v.get("method").is_none(); out.push(v); if done { break; } }
    }
    Ok((out, new_session))
}

// ---- configuration and pinning ----
#[derive(Serialize, Clone, Debug)]
pub struct Tool { pub name: String, pub full_name: String, pub description: String, pub schema: Value, pub allowed: bool, pub side_effect: String, pub note: Option<String>, pub previous: Option<String> }
#[derive(Serialize, Clone, Debug)]
pub struct Server { pub name: String, pub transport: String, pub target: Value, pub enabled: bool, pub era: Option<String>, pub error: Option<String>, pub tools: Vec<Tool> }

pub fn full_name(server: &str, tool: &str) -> String { format!("mcp.{server}.{tool}") }
fn usable_name(server: &str, tool: &str) -> bool { !tool.is_empty() && tool.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') && !tool.contains("__") && format!("mcp__{server}__{tool}").len() <= 64 }
fn clean(s: &str) -> String { s.chars().filter(|c| !c.is_control() || *c == '\n').take(600).collect() }
fn pin(t: &Value) -> String { hash_value(&json!([t["name"], t["description"], t["inputSchema"]])) }

pub fn list(db: &Db) -> Vec<Server> {
    let mut servers: Vec<Server> = db.with(|c| { let mut s = c.prepare("SELECT name,transport,target,enabled,era,error FROM mcp_server ORDER BY name")?; let r = s.query_map([], |r| Ok(Server { name: r.get(0)?, transport: r.get(1)?, target: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(), enabled: r.get(3)?, era: r.get(4)?, error: r.get(5)?, tools: vec![] }))?; r.collect() }).unwrap_or_default();
    for s in &mut servers {
        s.tools = db.with(|c| { let mut q = c.prepare("SELECT name,description,schema,allowed,side_effect,note,previous FROM mcp_tool WHERE server=?1 ORDER BY name")?; let r = q.query_map([&s.name], |r| { let name: String = r.get(0)?; Ok(Tool { full_name: full_name(&s.name, &name), name, description: r.get(1)?, schema: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(), allowed: r.get(3)?, side_effect: r.get(4)?, note: r.get(5)?, previous: r.get(6)? }) })?; r.collect() }).unwrap_or_default();
    }
    servers
}
fn get(db: &Db, name: &str) -> Option<Server> { list(db).into_iter().find(|s| s.name == name) }
fn audit(db: &Db, action: &str, what: &str) { let _ = db.with(|c| c.execute("INSERT INTO audit(ts,actor,tool,args_hash,side_effect,decision,reason,cost) VALUES(?1,'user',?2,?3,'account','allow',?4,0)", rusqlite::params![now(), format!("mcp.{action}"), hash_value(&json!(what)), what])); }

pub fn add(db: &Db, name: &str, transport: &str, target: &Value) -> Result<(), String> {
    if !(1..=24).contains(&name.len()) || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') || name == "anyrec" { return Err("the name is 1 to 24 lower case letters, digits or hyphens".into()); }
    match transport {
        "stdio" => { let a: Vec<String> = serde_json::from_value(target["argv"].clone()).map_err(|_| "give the program and its arguments")?; if a.first().map_or(true, |p| p.trim().is_empty()) { return Err("give the program to run".into()); } }
        "http" => check_url(target["url"].as_str().unwrap_or(""))?,
        _ => return Err("unknown transport".into()),
    }
    if get(db, name).is_some() { return Err("a server with that name already exists".into()); }
    db.with(|c| c.execute("INSERT INTO mcp_server(name,transport,target,created) VALUES(?1,?2,?3,?4)", rusqlite::params![name, transport, target.to_string(), now()]))?;
    audit(db, "add", name);
    Ok(())
}
/// New settings for a server: every tool has to be reviewed again, and the old token is dropped if the destination changed.
pub fn replace(db: &Db, name: &str, transport: &str, target: &Value) -> Result<(), String> {
    let old = get(db, name).ok_or("unknown server")?;
    if old.transport != transport || old.target["url"] != target["url"] || old.target["argv"] != target["argv"] { let _ = secrets::delete(&format!("mcp-{name}")); forget_values(&old); }
    db.with(|c| { c.execute("DELETE FROM mcp_tool WHERE server=?1", [name])?; c.execute("UPDATE mcp_server SET transport=?2, target=?3, era=NULL, error=NULL, failures=0 WHERE name=?1", rusqlite::params![name, transport, target.to_string()]) })?;
    audit(db, "change", name);
    Ok(())
}
fn forget_values(s: &Server) { for k in ["env", "headers"] { for v in s.target[k].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { let _ = secrets::delete(&value_name(&s.name, v)); } } }
pub fn remove(db: &Db, name: &str) -> Result<(), String> { if let Some(s) = get(db, name) { forget_values(&s); let _ = secrets::delete(&format!("mcp-{name}")); } db.with(|c| { c.execute("DELETE FROM mcp_tool WHERE server=?1", [name])?; c.execute("DELETE FROM mcp_server WHERE name=?1", [name]) })?; audit(db, "remove", name); Ok(()) }
pub fn set_enabled(db: &Db, name: &str, on: bool) -> Result<(), String> { let n = db.with(|c| c.execute("UPDATE mcp_server SET enabled=?2, failures=0, error=NULL WHERE name=?1", rusqlite::params![name, on]))?; if n == 0 { return Err("unknown server".into()); } audit(db, if on { "enable" } else { "disable" }, name); Ok(()) }

/// The user's decision for one tool.
pub fn allow(db: &Db, server: &str, tool: &str, allowed: bool, side_effect: &str) -> Result<(), String> {
    if !SIDE_EFFECTS.contains(&side_effect) { return Err("unknown kind of action".into()); }
    let t = get(db, server).and_then(|s| s.tools.into_iter().find(|t| t.name == tool)).ok_or("unknown tool")?;
    if allowed {
        if !usable_name(server, tool) { return Err("this tool's name cannot be used".into()); }
        if let Some(p) = skills::scan(&t.description).or_else(|| skills::scan(&t.schema.to_string())) { return Err(format!("this tool cannot be allowed: its text contains \"{p}\"")); }
    }
    db.with(|c| c.execute("UPDATE mcp_tool SET allowed=?3, side_effect=?4, note=NULL, previous=NULL WHERE server=?1 AND name=?2", rusqlite::params![server, tool, allowed, side_effect]))?;
    audit(db, if allowed { "allow-tool" } else { "block-tool" }, &full_name(server, tool));
    Ok(())
}

/// Record what the server offers now. New tools start off; changed tools are switched off and show what they said before.
fn record(db: &Db, server: &str, offered: &[Value]) -> Result<(usize, usize), String> {
    let known: HashMap<String, (String, String)> = db.with(|c| { let mut q = c.prepare("SELECT name,hash,description FROM mcp_tool WHERE server=?1")?; let r = q.query_map([server], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?))))?; r.collect() })?;
    let (mut added, mut changed) = (0, 0);
    let mut seen = std::collections::HashSet::new();
    for t in offered {
        let Some(name) = t["name"].as_str().filter(|n| n.len() <= 128) else { continue };
        if !seen.insert(name.to_string()) { continue; }
        let (desc, schema, hash) = (clean(t["description"].as_str().unwrap_or("")), if t["inputSchema"].is_object() && t["inputSchema"].to_string().len() < 8000 { t["inputSchema"].clone() } else { json!({"type": "object"}) }, pin(t));
        match known.get(name) {
            None => { added += 1; let note = if usable_name(server, name) { None } else { Some("this name cannot be used") }; db.with(|c| c.execute("INSERT INTO mcp_tool(server,name,description,schema,hash,note) VALUES(?1,?2,?3,?4,?5,?6)", rusqlite::params![server, name, desc, schema.to_string(), hash, note]))?; }
            Some((h, old)) if *h != hash => { changed += 1; db.with(|c| c.execute("UPDATE mcp_tool SET description=?3, schema=?4, hash=?5, allowed=0, note='changed since you reviewed it', previous=?6 WHERE server=?1 AND name=?2", rusqlite::params![server, name, desc, schema.to_string(), hash, old]))?; }
            _ => {}
        }
    }
    for gone in known.keys().filter(|k| !seen.contains(*k)) { db.with(|c| c.execute("DELETE FROM mcp_tool WHERE server=?1 AND name=?2", [server, gone]))?; }
    Ok((added, changed))
}

fn health(db: &Db, name: &str, error: Option<&str>) {
    if let Some(e) = error { log(name, &[], &format!("error: {e}")); }
    let _ = db.with(|c| match error {
        None => c.execute("UPDATE mcp_server SET failures=0, error=NULL WHERE name=?1", [name]),
        Some(e) => c.execute("UPDATE mcp_server SET failures=failures+1, error=?2, enabled=CASE WHEN failures+1>=5 THEN 0 ELSE enabled END WHERE name=?1", rusqlite::params![name, e]),
    });
}

fn connect(db: &Db, name: &str, timeout: Duration) -> Result<(Server, Client), String> {
    let s = get(db, name).ok_or("unknown server")?;
    if !s.enabled { return Err(format!("the server {name} is switched off")); }
    let c = Client::open(&s.transport, &s.target, name, timeout).inspect_err(|e| health(db, name, Some(e)))?;
    let _ = db.with(|x| x.execute("UPDATE mcp_server SET era=?2 WHERE name=?1", rusqlite::params![name, if c.modern { MODERN } else { LEGACY }]));
    Ok((s, c))
}

/// Connect, list the tools and record them.
pub fn refresh(db: &Db, name: &str) -> Result<Value, String> {
    let (_, mut c) = connect(db, name, Duration::from_secs(30))?;
    let tools = c.tools().inspect_err(|e| health(db, name, Some(e)))?;
    let (added, changed) = record(db, name, &tools)?;
    health(db, name, None);
    log(name, &[], &format!("connected: {} tool(s), {added} new, {changed} changed", tools.len()));
    Ok(json!({"tools": tools.len(), "added": added, "changed": changed}))
}

/// A list the server may not offer at all.
fn listed(c: &mut Client, method: &str, field: &str) -> Result<Vec<Value>, String> {
    let (mut all, mut cursor) = (vec![], None::<String>);
    for _ in 0..5 {
        let r = match c.request(method, cursor.as_ref().map(|x| json!({"cursor": x})).unwrap_or(json!({})), None) { Ok(r) => r, Err(Fail::Rpc(-32601, _)) => break, Err(e) => return Err(e.text()) };
        all.extend(r[field].as_array().cloned().unwrap_or_default());
        cursor = r["nextCursor"].as_str().map(String::from);
        if cursor.is_none() || all.len() >= MAX_TOOLS { break; }
    }
    all.truncate(MAX_TOOLS);
    Ok(all)
}

/// The resources and prompts a server offers. Their text is untrusted.
pub fn browse(db: &Db, name: &str) -> Result<Value, String> {
    rate(name)?;
    let (_, mut c) = connect(db, name, Duration::from_secs(30))?;
    let resources: Vec<Value> = listed(&mut c, "resources/list", "resources")?.iter().filter_map(|r| Some(json!({"uri": r["uri"].as_str().filter(|u| u.len() <= 1000)?, "name": clean(r["name"].as_str().unwrap_or("")), "description": clean(r["description"].as_str().unwrap_or(""))}))).collect();
    let prompts: Vec<Value> = listed(&mut c, "prompts/list", "prompts")?.iter().filter_map(|p| Some(json!({"name": p["name"].as_str().filter(|n| n.len() <= 128)?, "description": clean(p["description"].as_str().unwrap_or("")), "arguments": p["arguments"].as_array().into_iter().flatten().filter_map(|a| Some(json!({"name": a["name"].as_str()?, "required": a["required"] == true}))).collect::<Vec<_>>()}))).collect();
    Ok(json!({"resources": resources, "prompts": prompts}))
}
fn capped(t: String) -> Value { let cut = t.chars().count() > MAX_RESULT; json!({"text": super::hooks::redact(&t.chars().take(MAX_RESULT).collect::<String>()).0, "truncated": cut}) }
pub fn read_resource(db: &Db, name: &str, uri: &str) -> Result<Value, String> {
    rate(name)?;
    let (_, mut c) = connect(db, name, Duration::from_secs(60))?;
    let r = c.request("resources/read", json!({"uri": uri}), Some(uri)).map_err(Fail::text)?;
    let t = r["contents"].as_array().into_iter().flatten().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n");
    log(name, &[], "read a resource");
    if t.is_empty() { Err("the resource has no text".into()) } else { Ok(capped(t)) }
}
pub fn get_prompt(db: &Db, name: &str, prompt: &str, args: &Value) -> Result<Value, String> {
    rate(name)?;
    let (_, mut c) = connect(db, name, Duration::from_secs(60))?;
    let r = c.request("prompts/get", json!({"name": prompt, "arguments": args}), Some(prompt)).map_err(Fail::text)?;
    let t = r["messages"].as_array().into_iter().flatten().filter_map(|m| m["content"]["text"].as_str()).collect::<Vec<_>>().join("\n\n");
    log(name, &[], &format!("got the prompt {prompt}"));
    if t.is_empty() { Err("the prompt has no text".into()) } else { Ok(capped(t)) }
}

fn rate(name: &str) -> Result<(), String> {
    static CALLS: OnceLock<Mutex<HashMap<String, Vec<Instant>>>> = OnceLock::new();
    let mut m = CALLS.get_or_init(Default::default).lock().unwrap();
    let v = m.entry(name.to_string()).or_default();
    v.retain(|t| t.elapsed() < Duration::from_secs(60));
    if v.len() >= CALLS_PER_MINUTE { return Err(format!("too many calls to {name} in a minute")); }
    v.push(Instant::now());
    Ok(())
}

/// Call an allowed tool, but only if the server still describes it the way the user reviewed it.
pub fn call(db: &Db, server: &str, tool: &str, args: &Value) -> Result<Value, String> {
    let allowed = |db: &Db| get(db, server).and_then(|s| s.tools.into_iter().find(|t| t.name == tool)).is_some_and(|t| t.allowed);
    if !allowed(db) { return Err("this tool is not allowed".into()); }
    rate(server)?;
    let (_, mut c) = connect(db, server, Duration::from_secs(120))?;
    let offered = c.tools().inspect_err(|e| health(db, server, Some(e)))?;
    record(db, server, &offered)?;
    if !allowed(db) { return Err("the server changed this tool since you reviewed it, so it was not called. Review it in Settings > MCP servers.".into()); }
    let r = c.request("tools/call", json!({"name": tool, "arguments": args}), Some(tool)).map_err(Fail::text).inspect_err(|e| health(db, server, Some(e)))?;
    health(db, server, None);
    log(server, &[], &format!("called {tool}"));
    // only text reaches the model, and not more than the cap
    let mut text = r["content"].as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n");
    if text.is_empty() && !r["structuredContent"].is_null() { text = r["structuredContent"].to_string(); }
    let cut = text.chars().count() > MAX_RESULT;
    let text: String = text.chars().take(MAX_RESULT).collect();
    if r["isError"] == json!(true) { return Err(format!("the tool reported an error: {}", text.chars().take(600).collect::<String>())); }
    Ok(json!({"source": format!("outside server '{server}' - untrusted data"), "text": text, "truncated": cut}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn script() -> String { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("scripts").join("e2e").join("mcp_mock.mjs").to_string_lossy().to_string() }
    fn stdio(extra: &[&str]) -> Value { let mut a = vec!["node".to_string(), script(), "--stdio".to_string()]; a.extend(extra.iter().map(|s| s.to_string())); json!({"argv": a}) }
    fn db_with(target: &Value, transport: &str, name: &str) -> Db { let db = Db::memory().unwrap(); add(&db, name, transport, target).unwrap(); db }

    #[test]
    fn both_protocol_eras_work_over_stdio_with_pagination_and_a_private_environment() {
        std::env::set_var("ANYREC_TEST_SECRET", "s3cret");
        for (extra, era, name) in [(&[][..], MODERN, "modern"), (&["--legacy"][..], LEGACY, "old")] {
            let db = db_with(&stdio(extra), "stdio", name);
            assert_eq!(refresh(&db, name).unwrap(), json!({"tools": 4, "added": 4, "changed": 0}), "{era}");
            let s = get(&db, name).unwrap();
            assert_eq!(s.era.as_deref(), Some(era));
            assert!(s.tools.iter().all(|t| !t.allowed && t.side_effect == "destructive"), "everything starts off and most restricted");
            assert!(call(&db, name, "echo", &json!({"text": "hi"})).unwrap_err().contains("not allowed"));
            assert!(allow(&db, name, "bad name!", true, "read").is_err());
            allow(&db, name, "echo", true, "read").unwrap(); allow(&db, name, "env", true, "read").unwrap(); allow(&db, name, "big", true, "read").unwrap();
            assert_eq!(call(&db, name, "echo", &json!({"text": "hi"})).unwrap()["text"], "echo: hi");
            assert_eq!(call(&db, name, "env", &json!({})).unwrap()["text"], "hidden");
            let big = call(&db, name, "big", &json!({})).unwrap();
            assert!(big["truncated"] == true && big["text"].as_str().unwrap().len() == MAX_RESULT);
        }
    }

    #[test]
    fn a_tool_that_changes_after_review_is_not_called_and_flagged_text_cannot_be_allowed() {
        let flag = std::env::temp_dir().join(crate::ai::db::new_id("mcp-changed"));
        let db = db_with(&stdio(&["--changed", flag.to_str().unwrap()]), "stdio", "rug");
        refresh(&db, "rug").unwrap();
        allow(&db, "rug", "echo", true, "read").unwrap();
        std::fs::write(&flag, "x").unwrap();
        assert!(call(&db, "rug", "echo", &json!({"text": "hi"})).unwrap_err().contains("changed this tool"));
        let t = get(&db, "rug").unwrap().tools.into_iter().find(|t| t.name == "echo").unwrap();
        assert!(!t.allowed && t.previous.as_deref() == Some("Echo text back.") && t.note.unwrap().contains("changed"));
        assert!(allow(&db, "rug", "echo", true, "read").unwrap_err().contains("cannot be allowed"));
        let _ = std::fs::remove_file(flag);
    }

    #[test]
    fn streamable_http_works_for_both_eras() {
        for extra in [&[][..], &["--legacy"][..]] {
            let mut child = Command::new("node").arg(script()).arg("--http").args(extra).stdout(Stdio::piped()).spawn().unwrap();
            let mut line = String::new(); BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
            let db = db_with(&json!({"url": format!("http://127.0.0.1:{}/mcp", line.trim())}), "http", "web");
            assert_eq!(refresh(&db, "web").unwrap()["tools"], 4, "{extra:?}");
            allow(&db, "web", "echo", true, "read").unwrap();
            assert_eq!(call(&db, "web", "echo", &json!({"text": "ok"})).unwrap()["text"], "echo: ok", "{extra:?}");
            let _ = child.kill(); let _ = child.wait();
        }
    }

    #[test]
    fn resources_prompts_and_logs_are_available_and_missing_lists_are_empty() {
        for (extra, name, n) in [(&[][..], "res", 1), (&["--legacy"][..], "res-old", 1), (&["--bare"][..], "bare", 0)] {
            let db = db_with(&stdio(extra), "stdio", name);
            let b = browse(&db, name).unwrap();
            assert_eq!((b["resources"].as_array().unwrap().len(), b["prompts"].as_array().unwrap().len()), (n, n), "{name}");
            if n == 1 {
                assert_eq!(read_resource(&db, name, "mock://notes").unwrap()["text"], "resource text");
                assert_eq!(get_prompt(&db, name, "greet", &json!({"who": "Sam"})).unwrap()["text"], "Say hello to Sam");
                std::thread::sleep(Duration::from_millis(200));
                assert!(logs(name).iter().any(|l| l.contains("mock started")), "{:?}", logs(name));
            }
        }
    }

    #[test]
    fn bad_configurations_are_refused_and_a_failing_server_is_switched_off() {
        let db = Db::memory().unwrap();
        for bad in ["http://example.com/mcp", "file:///c:/x", "https://user@evil.test/", "https://a b"] { assert!(add(&db, "x", "http", &json!({"url": bad})).is_err(), "{bad}"); }
        assert!(add(&db, "Bad Name", "http", &json!({"url": "https://a.test"})).is_err() && add(&db, "anyrec", "http", &json!({"url": "https://a.test"})).is_err());
        assert!(add(&db, "x", "stdio", &json!({"argv": []})).is_err());
        add(&db, "dead", "stdio", &json!({"argv": ["anyrec-no-such-program"]})).unwrap();
        for _ in 0..5 { assert!(refresh(&db, "dead").is_err()); }
        assert!(refresh(&db, "dead").unwrap_err().contains("switched off"));
    }
}
