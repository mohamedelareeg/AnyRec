//! Model Context Protocol server over the tool registry (stdio, JSON-RPC 2.0, one message per line).
//! Serves revision 2026-07-28 (stateless: version and capabilities travel in each request's `_meta`, `server/discover`) and, for older
//! clients, the `initialize` handshake. External agents see the same tools as the app and every call goes through `tools::call`, so
//! permissions, approvals, spend caps, the emergency stop, hooks and the audit log apply. Approvals are granted only in the app.
//! Offers tools, read-only resources and prompts. NOT built: HTTP transport and OAuth, tasks, multi round-trip input, apps,
//! change subscriptions. Tools that come from outside servers are never offered back.
//! STATUS: tested at protocol level and over the real binary; no third-party client has been tried.
use super::{tools::{self, CallResult}, Core};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-06-18";
const INSTRUCTIONS: &str = "AnyRec tools. Calls that spend money, publish or delete may need the user's approval inside the AnyRec app.";

fn se(t: &Value) -> String { t["sideEffect"].as_str().unwrap_or("?").to_string() }
fn ok(id: &Value, result: Value) -> Value { json!({"jsonrpc": "2.0", "id": id, "result": result}) }
fn err(id: &Value, code: i64, msg: &str) -> Value { json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}) }
fn text(t: String, is_error: bool) -> Value { json!({"content": [{"type": "text", "text": t}], "isError": is_error}) }
fn server_info() -> Value { json!({"name": "anyrec", "version": env!("CARGO_PKG_VERSION")}) }
fn capabilities() -> Value { json!({"tools": {}, "resources": {}, "prompts": {}}) }
fn offered(name: &str) -> bool { !name.starts_with("mcp.") }

const RESOURCES: [(&str, &str, &str); 4] = [
    ("anyrec://studio/projects", "Studio projects", "Studio projects with their clip counts."),
    ("anyrec://publishing/calendar", "Publishing calendar", "Scheduled posts and their state."),
    ("anyrec://tasks", "Tasks", "Task trees with status and progress."),
    ("anyrec://rules", "Rules", "The user's rules, highest precedence first."),
];
fn resource(core: &Core, uri: &str) -> Option<Value> {
    Some(match uri {
        "anyrec://studio/projects" => json!(crate::studio::list_projects()),
        "anyrec://publishing/calendar" => json!(super::social::list(&core.db)),
        "anyrec://tasks" => json!(super::tasks::list(&core.db, None).into_iter().map(|t| json!({"id": t.id, "parent": t.parent, "title": t.title, "status": t.status, "progress": t.progress})).collect::<Vec<_>>()),
        "anyrec://rules" => json!(super::rules::list(&core.db).into_iter().filter(|r| r.enabled).collect::<Vec<_>>()),
        _ => return None,
    })
}

/// name, description, argument (name, description), text
const PROMPTS: [(&str, &str, (&str, &str), &str); 3] = [
    ("new-production-brief", "Start planning a new video.", ("idea", "What the video is about"), "Plan a short video about: {}. First check studio.capabilities and say what is missing. Then give audience, length, a shot list, and ask me before preparing the film."),
    ("repurpose-video", "Turn a long recording into short clips.", ("recording", "The recording's name"), "Help me repurpose the recording {} into short vertical clips. Use footage.analyze for dead stretches and ask me for the key moments."),
    ("weekly-report", "Report on this week's work.", ("focus", "Anything to focus on"), "Write a weekly report from task.list and social.list only. Focus: {}. Say 'no data' where there is none."),
];

/// Handle one request. Notifications (no `id`) produce no reply.
pub fn handle(core: &Core, req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req["method"].as_str().unwrap_or("");
    let params = &req["params"];
    let meta = &params["_meta"];
    let version = meta["io.modelcontextprotocol/protocolVersion"].as_str();
    let modern = version.is_some() || method == "server/discover";
    if modern {
        match version {
            Some(MODERN) => {}
            Some(v) => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32022, "message": "Unsupported protocol version", "data": {"supported": [MODERN, LEGACY], "requested": v}}})),
            None => return Some(err(&id, -32602, "missing _meta protocol version")),
        }
        if !meta["io.modelcontextprotocol/clientCapabilities"].is_object() { return Some(err(&id, -32602, "missing _meta client capabilities")); }
    }
    if matches!(method.split('/').next(), Some("tools" | "resources" | "prompts")) {
        if let Err(why) = super::registry::require(&core.db, "mcp.anyrec") { return Some(err(&id, -32000, &why)); }
    }
    // a modern result names its type and the server; list and read results also say how long they may be cached
    let done = |mut r: Value, cacheable: bool| {
        if modern { r["resultType"] = json!("complete"); r["_meta"] = json!({"io.modelcontextprotocol/serverInfo": server_info()}); if cacheable { r["ttlMs"] = json!(5000); r["cacheScope"] = json!("private"); } }
        ok(&id, r)
    };
    Some(match method {
        "initialize" if !modern => ok(&id, json!({"protocolVersion": LEGACY, "capabilities": capabilities(), "serverInfo": server_info(), "instructions": INSTRUCTIONS})),
        "server/discover" => done(json!({"supportedVersions": [MODERN], "capabilities": capabilities(), "instructions": INSTRUCTIONS}), true),
        "ping" if !modern => ok(&id, json!({})),
        "tools/list" => {
            let list: Vec<Value> = core.tools.describe().into_iter().filter(|t| { let n = t["name"].as_str().unwrap_or(""); offered(n) && super::registry::blocked(&core.db, &format!("tool.{n}")).is_none() })
                .map(|t| json!({"name": t["name"], "description": format!("[{}] {}", se(&t), t["description"].as_str().unwrap_or("")), "inputSchema": t["inputSchema"], "annotations": {"readOnlyHint": se(&t).eq_ignore_ascii_case("read"), "destructiveHint": se(&t).eq_ignore_ascii_case("destructive")}})).collect();
            done(json!({"tools": list}), true)
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            if !offered(name) || core.tools.get(name).is_none() { return Some(err(&id, -32602, "unknown tool")); }
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let approval = meta["approvalId"].as_str();
            done(match tools::call(core, "mcp", name, &args, approval) {
                CallResult::Ok(v) => text(serde_json::to_string(&v).unwrap_or_default(), false),
                CallResult::NeedsApproval { approval_id, reason } => text(format!("Approval required: {reason}. Ask the user to approve request {approval_id} in the AnyRec app (Settings > AI control), then call again with params._meta.approvalId."), true),
                CallResult::Denied(why) => text(format!("Denied: {why}"), true),
                CallResult::Error(e) => text(format!("Error: {e}"), true),
            }, false)
        }
        "resources/list" => done(json!({"resources": RESOURCES.iter().map(|(u, n, d)| json!({"uri": u, "name": n, "description": d, "mimeType": "application/json"})).collect::<Vec<_>>()}), true),
        "resources/templates/list" => done(json!({"resourceTemplates": []}), true),
        "resources/read" => {
            let uri = params["uri"].as_str().unwrap_or("");
            let Some(mut v) = resource(core, uri) else { return Some(err(&id, -32602, "unknown resource")) };
            if let Err(why) = super::hooks::run(&core.db, "tool.post_use", &mut v) { return Some(err(&id, -32603, &why)); }
            let _ = core.db.with(|c| c.execute("INSERT INTO audit(ts,actor,tool,args_hash,side_effect,decision,reason,cost) VALUES(?1,'mcp','resource.read',NULL,'read','allow',?2,0)", rusqlite::params![super::db::now(), uri]));
            done(json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": v.to_string()}]}), true)
        }
        "prompts/list" => done(json!({"prompts": PROMPTS.iter().map(|(n, d, a, _)| json!({"name": n, "description": d, "arguments": [{"name": a.0, "description": a.1, "required": true}]})).collect::<Vec<_>>()}), true),
        "prompts/get" => {
            let Some(p) = PROMPTS.iter().find(|p| params["name"] == p.0) else { return Some(err(&id, -32602, "unknown prompt")) };
            let Some(arg) = params["arguments"][(p.2).0].as_str().filter(|a| !a.trim().is_empty() && a.len() <= 500) else { return Some(err(&id, -32602, "a required argument is missing")) };
            done(json!({"description": p.1, "messages": [{"role": "user", "content": {"type": "text", "text": p.3.replacen("{}", arg, 1)}}]}), false)
        }
        _ => err(&id, -32601, &format!("method not found: {method}")),
    })
}

/// Serve on stdin/stdout until stdin closes. Malformed lines get a JSON-RPC parse error.
pub fn serve_stdio(core: &Core) {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() { continue; }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(v) => handle(core, &v),
            Err(_) => Some(err(&Value::Null, -32700, "parse error")),
        };
        if let Some(r) = reply { let _ = writeln!(out, "{r}"); let _ = out.flush(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{perm::{Mode, SideEffect}, tools::Tool};

    fn core() -> Core {
        let c = Core::in_memory().unwrap();
        c.tools.register(Tool::new("echo", "Echo the text back.", SideEffect::Read, json!({"type": "object", "required": ["t"], "properties": {"t": {"type": "string"}}}), |_, a| Ok(json!({"echo": a["t"]}))));
        c.tools.register(Tool::new("spend.thing", "Costs money.", SideEffect::Spend, json!({"type": "object"}), |_, _| Ok(json!("done"))));
        c
    }
    fn rpc(c: &Core, m: &str, p: Value) -> Value { handle(c, &json!({"jsonrpc": "2.0", "id": 1, "method": m, "params": p})).unwrap() }
    fn modern(c: &Core, m: &str, mut p: Value) -> Value { p["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": MODERN, "io.modelcontextprotocol/clientCapabilities": {}}); rpc(c, m, p) }

    #[test]
    fn older_clients_can_initialize_list_and_call() {
        let c = core();
        let i = rpc(&c, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}}));
        assert_eq!(i["result"]["serverInfo"]["name"], "anyrec"); assert_eq!(i["result"]["protocolVersion"], "2025-06-18");
        let l = rpc(&c, "tools/list", json!({}));
        let tools = l["result"]["tools"].as_array().unwrap();
        let echo = tools.iter().find(|t| t["name"] == "echo").unwrap();
        assert_eq!(echo["annotations"]["readOnlyHint"], true); assert!(echo["description"].as_str().unwrap().to_lowercase().starts_with("[read]"));
        assert!(l["result"].get("resultType").is_none());
        let r = rpc(&c, "tools/call", json!({"name": "echo", "arguments": {"t": "hi"}}));
        assert_eq!(r["result"]["isError"], false); assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("hi"));
        assert!(rpc(&c, "tools/call", json!({"name": "echo", "arguments": {}}))["result"]["isError"].as_bool().unwrap(), "schema violation is an error result");
        assert_eq!(rpc(&c, "ping", json!({}))["result"], json!({}));
    }

    #[test]
    fn the_current_revision_is_stateless_and_marks_its_results() {
        let c = core();
        let d = modern(&c, "server/discover", json!({}));
        assert_eq!(d["result"]["supportedVersions"], json!([MODERN])); assert_eq!(d["result"]["resultType"], "complete");
        let l = modern(&c, "tools/list", json!({}));
        assert!(l["result"]["ttlMs"].is_number() && l["result"]["cacheScope"] == "private" && l["result"]["resultType"] == "complete");
        assert_eq!(modern(&c, "tools/call", json!({"name": "echo", "arguments": {"t": "x"}}))["result"]["resultType"], "complete");
        let old = rpc(&c, "tools/list", json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "1900-01-01"}}));
        assert_eq!(old["error"]["code"], -32022); assert_eq!(old["error"]["data"]["requested"], "1900-01-01");
        assert_eq!(rpc(&c, "tools/list", json!({"_meta": {"io.modelcontextprotocol/protocolVersion": MODERN}}))["error"]["code"], -32602, "capabilities are required");
        for gone in ["initialize", "ping"] { assert_eq!(modern(&c, gone, json!({}))["error"]["code"], -32601, "{gone}"); }
        assert_eq!(modern(&c, "tools/call", json!({"name": "nope"}))["error"]["code"], -32602);
    }

    #[test]
    fn resources_and_prompts_are_listed_read_and_validated() {
        let c = core();
        let l = modern(&c, "resources/list", json!({}));
        assert_eq!(l["result"]["resources"].as_array().unwrap().len(), 4);
        let r = modern(&c, "resources/read", json!({"uri": "anyrec://tasks"}));
        assert_eq!(r["result"]["contents"][0]["text"], "[]");
        for bad in ["anyrec://secrets", "file:///c:/windows/win.ini"] { assert_eq!(modern(&c, "resources/read", json!({"uri": bad}))["error"]["code"], -32602); }
        assert_eq!(modern(&c, "prompts/list", json!({}))["result"]["prompts"].as_array().unwrap().len(), 3);
        let p = modern(&c, "prompts/get", json!({"name": "repurpose-video", "arguments": {"recording": "Demo"}}));
        assert!(p["result"]["messages"][0]["content"]["text"].as_str().unwrap().contains("recording Demo"));
        assert_eq!(modern(&c, "prompts/get", json!({"name": "repurpose-video"}))["error"]["code"], -32602);
    }

    #[test]
    fn permissions_apply_over_mcp_and_approvals_cannot_be_self_granted() {
        let c = core();
        let denied = rpc(&c, "tools/call", json!({"name": "spend.thing"}));
        assert!(denied["result"]["isError"].as_bool().unwrap() && denied["result"]["content"][0]["text"].as_str().unwrap().contains("read-only"), "Assistant mode denies spend: {denied}");
        let mut p = c.policy(); p.mode = Mode::Approval; c.set_policy(p).unwrap();
        let ask = rpc(&c, "tools/call", json!({"name": "spend.thing"}));
        let t = ask["result"]["content"][0]["text"].as_str().unwrap().to_string();
        assert!(ask["result"]["isError"].as_bool().unwrap() && t.contains("Approval required"));
        let aid = t.split("request ").nth(1).unwrap().split(' ').next().unwrap().to_string();
        // supplying the id without the user having approved it in the app must not run the tool
        let again = rpc(&c, "tools/call", json!({"name": "spend.thing", "_meta": {"approvalId": aid}}));
        assert!(again["result"]["isError"].as_bool().unwrap(), "{again}");
        c.engine.approve(&aid, true).unwrap(); // what the user's click in the app does
        assert_eq!(rpc(&c, "tools/call", json!({"name": "spend.thing", "_meta": {"approvalId": aid}}))["result"]["isError"], false);
    }

    #[test]
    fn a_disabled_mcp_server_serves_nothing() {
        let c = core();
        let m = crate::ai::registry::Manifest { id: "mcp.anyrec".into(), kind: "mcp_server".into(), version: "1.0.0".into(), scope: "builtin".into(), description: "x".into(), ..Default::default() };
        crate::ai::registry::sync_builtins(&c.db, &[m]).unwrap();
        crate::ai::registry::set_enabled(&c.db, "user", "mcp.anyrec", false).unwrap();
        for method in ["tools/list", "tools/call", "resources/read", "prompts/get"] { assert_eq!(rpc(&c, method, json!({"name": "echo", "arguments": {"t": "x"}}))["error"]["code"], -32000); }
    }

    #[test]
    fn notifications_get_no_reply_and_unknown_methods_error() {
        let c = core();
        assert!(handle(&c, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
        assert_eq!(rpc(&c, "nope", json!({}))["error"]["code"], -32601);
    }
}
