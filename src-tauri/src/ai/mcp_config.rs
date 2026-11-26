//! The MCP servers as one editable JSON document, in the `mcpServers` shape Cursor and other tools use:
//! `{"mcpServers": {"name": {"command", "args", "env"} | {"url", "headers"}, "disabled"}}`.
//! Values of `env` and `headers` go to the Windows Credential Manager; the document shows them as "${secret}", which keeps the
//! stored value - but only while the program or address stays the same, so a secret never follows to another destination.
//! A changed server loses its tool approvals. NOT supported: OAuth sign-in, the older SSE transport, "${env:...}" expansion.
use super::{db::Db, mcp_host as host, secrets};
use serde_json::{json, Map, Value};

pub const KEEP: &str = "${secret}";
const BLOCKED_HEADERS: [&str; 5] = ["host", "content-length", "content-type", "accept", "connection"];

#[derive(Debug, Clone)]
pub struct Entry { pub name: String, pub transport: String, pub target: Value, pub values: Vec<(String, String)>, pub enabled: bool, pub change: &'static str }
#[derive(Debug, Default)]
pub struct Plan { pub entries: Vec<Entry>, pub missing: Vec<String>, pub renamed: Vec<(String, String)> }

pub fn export(db: &Db) -> String {
    let mut servers = Map::new();
    for s in host::list(db) {
        let hidden = |k: &str| s.target[k].as_array().into_iter().flatten().filter_map(|n| n.as_str()).map(|n| (n.to_string(), json!(KEEP))).collect::<Map<_, _>>();
        let mut v = if s.transport == "stdio" {
            let a: Vec<String> = serde_json::from_value(s.target["argv"].clone()).unwrap_or_default();
            json!({"command": a.first(), "args": a.get(1..).unwrap_or_default(), "env": hidden("env")})
        } else { json!({"url": s.target["url"], "headers": hidden("headers")}) };
        if let Some(o) = v.as_object_mut() { o.retain(|_, x| !x.as_object().is_some_and(|m| m.is_empty())); }
        if !s.enabled { v["disabled"] = json!(true); }
        servers.insert(s.name, v);
    }
    serde_json::to_string_pretty(&json!({"mcpServers": servers})).unwrap_or_default()
}

fn short_name(n: &str) -> String {
    let mut s = String::new();
    for c in n.to_lowercase().chars() { if c.is_ascii_alphanumeric() { s.push(c) } else if !s.ends_with('-') && !s.is_empty() { s.push('-') } }
    s.truncate(24);
    s.trim_end_matches('-').to_string()
}

/// Check the whole document and say what applying it would do. Nothing is written.
pub fn plan(db: &Db, text: &str) -> Result<Plan, String> {
    if text.len() > 200_000 { return Err("the configuration is too large".into()); }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let servers = v["mcpServers"].as_object().ok_or("expected {\"mcpServers\": { ... }}")?;
    if servers.len() > 40 { return Err("at most 40 servers".into()); }
    let current = host::list(db);
    let mut plan = Plan::default();
    for (raw, c) in servers {
        let name = short_name(raw);
        let bad = |why: &str| format!("{raw}: {why}");
        if name.is_empty() || name == "anyrec" { return Err(bad("choose another name")); }
        if plan.entries.iter().any(|e| e.name == name) { return Err(bad("two servers end up with the same name")); }
        if name != *raw { plan.renamed.push((raw.clone(), name.clone())); }
        let o = c.as_object().ok_or_else(|| bad("expected an object"))?;
        if let Some(k) = o.keys().find(|k| !["command", "args", "env", "url", "headers", "disabled", "type", "transport"].contains(&k.as_str())) { return Err(bad(&format!("'{k}' is not supported"))); }
        if o.get("type").or(o.get("transport")).and_then(|t| t.as_str()) == Some("sse") { return Err(bad("the older SSE transport is not supported")); }
        let map = |key: &str| -> Result<Vec<(String, String)>, String> {
            match &c[key] {
                Value::Null => Ok(vec![]),
                Value::Object(m) => m.iter().map(|(k, v)| {
                    let v = v.as_str().ok_or_else(|| bad(&format!("{key} values are text")))?;
                    if v.len() > 2000 || v.contains(['\r', '\n', '\0']) { return Err(bad(&format!("{k}: the value is too long or has line breaks"))); }
                    if v != KEEP && v.contains("${") { return Err(bad(&format!("{k}: \"${{...}}\" variables are not expanded here; enter the value itself"))); }
                    let ok = !k.is_empty() && k.len() <= 80 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || (key == "headers" && c == '-'));
                    if !ok || (key == "headers" && (BLOCKED_HEADERS.contains(&k.to_lowercase().as_str()) || k.to_lowercase().starts_with("mcp-"))) { return Err(bad(&format!("'{k}' cannot be set"))); }
                    Ok((k.clone(), v.to_string()))
                }).collect(),
                _ => Err(bad(&format!("{key} is an object"))),
            }
        };
        let (transport, target, values) = match (c["command"].as_str(), c["url"].as_str()) {
            (Some(cmd), None) => {
                if cmd.trim().is_empty() || !c["headers"].is_null() { return Err(bad("a program needs a command, and takes no headers")); }
                let mut argv = vec![cmd.to_string()];
                match &c["args"] { Value::Null => {} Value::Array(a) => for x in a { argv.push(x.as_str().ok_or_else(|| bad("args are text"))?.to_string()) }, _ => return Err(bad("args is a list")) }
                if argv.iter().any(|a| a.contains('\0') || a.contains("${")) || argv.join(" ").len() > 2000 { return Err(bad("the command is too long or uses \"${...}\" variables")); }
                let values = map("env")?;
                ("stdio", json!({"argv": argv, "env": values.iter().map(|x| &x.0).collect::<Vec<_>>()}), values)
            }
            (None, Some(url)) => {
                if !c["env"].is_null() || !c["args"].is_null() { return Err(bad("a web address takes no args or env")); }
                host::check_url(url.trim()).map_err(|e| bad(&e))?;
                let values = map("headers")?;
                ("http", json!({"url": url.trim(), "headers": values.iter().map(|x| &x.0).collect::<Vec<_>>()}), values)
            }
            _ => return Err(bad("give either \"command\" or \"url\"")),
        };
        let enabled = c["disabled"] != json!(true);
        let old = current.iter().find(|s| s.name == name);
        let same_place = old.is_some_and(|s| s.transport == transport && if transport == "stdio" { s.target["argv"] == target["argv"] } else { s.target["url"] == target["url"] });
        for (k, val) in &values {
            let stored = old.is_some_and(|s| s.target[if transport == "stdio" { "env" } else { "headers" }].as_array().is_some_and(|a| a.iter().any(|n| n == k.as_str())));
            if val == KEEP && !(same_place && stored) { return Err(bad(&format!("{k}: enter the value again (nothing is stored for it, or the program or address changed)"))); }
        }
        let names = |t: &Value| { let mut n: Vec<String> = ["env", "headers"].iter().flat_map(|k| t[*k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from))).collect(); n.sort(); n };
        let change = match old { None => "add", Some(s) if !same_place || names(&s.target) != names(&target) || values.iter().any(|v| v.1 != KEEP) => "change", Some(s) if s.enabled != enabled => "switch", Some(_) => "same" };
        plan.entries.push(Entry { name, transport: transport.into(), target, values, enabled, change });
    }
    plan.missing = current.iter().filter(|s| !plan.entries.iter().any(|e| e.name == s.name)).map(|s| s.name.clone()).collect();
    Ok(plan)
}

/// Programs that applying the plan would start with new settings: the user confirms these first.
pub fn new_programs(p: &Plan) -> Vec<String> {
    p.entries.iter().filter(|e| e.transport == "stdio" && ["add", "change"].contains(&e.change)).map(|e| {
        let argv: Vec<String> = serde_json::from_value(e.target["argv"].clone()).unwrap_or_default();
        let env: String = e.values.iter().map(|(k, v)| format!("\n    {k}={}", if v == KEEP { "(stored)".to_string() } else { v.chars().take(80).collect() })).collect();
        format!("{}: {}{env}", e.name, argv.join(" "))
    }).collect()
}

pub fn apply(db: &Db, p: &Plan, remove_missing: bool) -> Result<Value, String> {
    let (mut added, mut changed, mut removed) = (0, 0, 0);
    for e in &p.entries {
        match e.change {
            "add" => { host::add(db, &e.name, &e.transport, &e.target)?; added += 1; }
            "change" => { host::replace(db, &e.name, &e.transport, &e.target)?; changed += 1; }
            _ => {}
        }
        for (k, v) in e.values.iter().filter(|v| v.1 != KEEP) { secrets::set(&host::value_name(&e.name, k), v)?; }
        if e.change != "same" { host::set_enabled(db, &e.name, e.enabled)?; }
    }
    if remove_missing { for n in &p.missing { host::remove(db, n)?; removed += 1; } }
    Ok(json!({"added": added, "changed": changed, "removed": removed, "renamed": p.renamed}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(v: Value) -> String { json!({"mcpServers": v}).to_string() }

    #[test]
    fn a_cursor_style_document_is_read_checked_and_round_trips_without_values() {
        let db = Db::memory().unwrap();
        let p = plan(&db, &doc(json!({"My_Files": {"command": "npx", "args": ["-y", "server"], "env": {"API_TOKEN": "abc"}}, "web": {"url": "https://a.test/mcp", "headers": {"Authorization": "Bearer x"}, "disabled": true}}))).unwrap();
        assert_eq!(p.renamed, vec![("My_Files".to_string(), "my-files".to_string())]);
        let programs = new_programs(&p); assert!(programs.len() == 1 && programs[0].contains("npx -y server") && programs[0].contains("API_TOKEN=abc"));
        // stored without the values
        for e in &p.entries { host::add(&db, &e.name, &e.transport, &e.target).unwrap(); if !e.enabled { host::set_enabled(&db, &e.name, false).unwrap(); } }
        let out = export(&db);
        assert!(out.contains(KEEP) && !out.contains("abc") && !out.contains("Bearer x") && out.contains("\"disabled\": true"), "{out}");
        let again = plan(&db, &out).unwrap();
        assert!(again.entries.iter().all(|e| e.change == "same") && again.missing.is_empty() && new_programs(&again).is_empty(), "{again:?}");
    }

    #[test]
    fn unsafe_or_unsupported_settings_are_refused_and_secrets_do_not_follow_a_new_destination() {
        let db = Db::memory().unwrap();
        host::add(&db, "web", "http", &json!({"url": "https://a.test/mcp", "headers": ["X-Key"]})).unwrap();
        assert!(plan(&db, &doc(json!({"web": {"url": "https://a.test/mcp", "headers": {"X-Key": KEEP}}}))).is_ok());
        for bad in [json!({"web": {"url": "https://evil.test/mcp", "headers": {"X-Key": KEEP}}}), json!({"web": {"command": "x", "env": {"X-Key": KEEP}}}), json!({"n": {"url": "https://a.test", "headers": {"Host": "x"}}}), json!({"n": {"url": "https://a.test", "headers": {"A": "b\r\nC: d"}}}),
            json!({"n": {"command": "x", "env": {"A": "${env:HOME}"}}}), json!({"n": {"url": "http://remote.test"}}), json!({"n": {"url": "https://a.test", "type": "sse"}}), json!({"n": {"command": "x", "url": "https://a.test"}}), json!({"n": {"command": "x", "cwd": "c"}}), json!({"anyrec": {"command": "x"}}), json!({"a b": {"command": "x"}, "a-b": {"command": "y"}})] {
            assert!(plan(&db, &doc(bad.clone())).is_err(), "{bad}");
        }
        assert!(plan(&db, "{").is_err() && plan(&db, "{}").is_err());
        let p = plan(&db, &doc(json!({}))).unwrap(); assert_eq!(p.missing, vec!["web"]);
        apply(&db, &p, false).unwrap(); assert_eq!(host::list(&db).len(), 1);
        apply(&db, &p, true).unwrap(); assert!(host::list(&db).is_empty());
    }

    #[test]
    fn a_changed_server_loses_its_tool_approvals() {
        let db = Db::memory().unwrap();
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("scripts").join("e2e").join("mcp_mock.mjs").to_string_lossy().to_string();
        host::add(&db, "lab", "stdio", &json!({"argv": ["node", script, "--stdio"]})).unwrap();
        host::refresh(&db, "lab").unwrap(); host::allow(&db, "lab", "echo", true, "read").unwrap();
        let p = plan(&db, &doc(json!({"lab": {"command": "node", "args": [script, "--stdio", "--legacy"]}}))).unwrap();
        assert_eq!(p.entries[0].change, "change"); apply(&db, &p, false).unwrap();
        assert!(host::list(&db)[0].tools.is_empty());
    }
}
