//! Model Context Protocol server over the tool registry (stdio, JSON-RPC 2.0, one message per line).
//! External agents see exactly the tools the app's own UI/agents see, and every call goes through `tools::call` - so permissions, approvals,
//! spend caps, the emergency stop and the audit log apply identically. Approvals can only be granted in the AnyRec app, never over MCP.
//! STATUS: protocol handling is unit-tested; not yet exercised against a real MCP client.
use super::{tools::{self, CallResult}, Core};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const PROTOCOL: &str = "2025-06-18";

fn se(t: &Value) -> String { t["sideEffect"].as_str().unwrap_or("?").to_string() }
fn ok(id: &Value, result: Value) -> Value { json!({"jsonrpc": "2.0", "id": id, "result": result}) }
fn err(id: &Value, code: i64, msg: &str) -> Value { json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}) }
fn text(t: String, is_error: bool) -> Value { json!({"content": [{"type": "text", "text": t}], "isError": is_error}) }

/// Handle one request. Notifications (no `id`) produce no reply.
pub fn handle(core: &Core, req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req["method"].as_str().unwrap_or("");
    if matches!(method, "tools/list" | "tools/call") {
        if let Err(why) = super::registry::require(&core.db, "mcp.anyrec") { return Some(err(&id, -32000, &why)); }
    }
    Some(match method {
        "initialize" => ok(&id, json!({"protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL), "capabilities": {"tools": {"listChanged": false}}, "serverInfo": {"name": "anyrec", "version": env!("CARGO_PKG_VERSION")}, "instructions": "AnyRec tools. Calls that spend money, publish or delete may need the user's approval inside the AnyRec app."})),
        "ping" => ok(&id, json!({})),
        "tools/list" => {
            let list: Vec<Value> = core.tools.describe().into_iter().filter(|t| super::registry::blocked(&core.db, &format!("tool.{}", t["name"].as_str().unwrap_or(""))).is_none()).map(|t| json!({"name": t["name"], "description": format!("[{}] {}", se(&t), t["description"].as_str().unwrap_or("")), "inputSchema": t["inputSchema"], "annotations": {"readOnlyHint": se(&t).eq_ignore_ascii_case("read"), "destructiveHint": se(&t).eq_ignore_ascii_case("destructive")}})).collect();
            ok(&id, json!({"tools": list}))
        }
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("");
            let args = req["params"].get("arguments").cloned().unwrap_or(json!({}));
            let approval = req["params"]["_meta"]["approvalId"].as_str();
            ok(&id, match tools::call(core, "mcp", name, &args, approval) {
                CallResult::Ok(v) => text(serde_json::to_string(&v).unwrap_or_default(), false),
                CallResult::NeedsApproval { approval_id, reason } => text(format!("Approval required: {reason}. Ask the user to approve request {approval_id} in the AnyRec app (Settings > AI control), then call again with params._meta.approvalId."), true),
                CallResult::Denied(why) => text(format!("Denied: {why}"), true),
                CallResult::Error(e) => text(format!("Error: {e}"), true),
            })
        }
        "resources/list" => ok(&id, json!({"resources": []})),
        "prompts/list" => ok(&id, json!({"prompts": []})),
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

    #[test]
    fn initialize_list_and_call_follow_the_protocol() {
        let c = core();
        let i = rpc(&c, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}}));
        assert_eq!(i["result"]["serverInfo"]["name"], "anyrec"); assert_eq!(i["result"]["protocolVersion"], "2025-06-18");
        let l = rpc(&c, "tools/list", json!({}));
        let tools = l["result"]["tools"].as_array().unwrap();
        let echo = tools.iter().find(|t| t["name"] == "echo").unwrap();
        assert_eq!(echo["annotations"]["readOnlyHint"], true); assert!(echo["description"].as_str().unwrap().to_lowercase().starts_with("[read]"));
        let r = rpc(&c, "tools/call", json!({"name": "echo", "arguments": {"t": "hi"}}));
        assert_eq!(r["result"]["isError"], false); assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("hi"));
        assert!(rpc(&c, "tools/call", json!({"name": "echo", "arguments": {}}))["result"]["isError"].as_bool().unwrap(), "schema violation is an error result");
        assert_eq!(rpc(&c, "ping", json!({}))["result"], json!({}));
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
    fn a_disabled_mcp_server_serves_no_tools() {
        let c = core();
        let m = crate::ai::registry::Manifest { id: "mcp.anyrec".into(), kind: "mcp_server".into(), version: "1.0.0".into(), scope: "builtin".into(), description: "x".into(), ..Default::default() };
        crate::ai::registry::sync_builtins(&c.db, &[m]).unwrap();
        crate::ai::registry::set_enabled(&c.db, "user", "mcp.anyrec", false).unwrap();
        for method in ["tools/list", "tools/call"] { assert_eq!(rpc(&c, method, json!({"name": "echo", "arguments": {"t": "x"}}))["error"]["code"], -32000); }
    }

    #[test]
    fn notifications_get_no_reply_and_unknown_methods_error() {
        let c = core();
        assert!(handle(&c, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
        assert_eq!(rpc(&c, "nope", json!({}))["error"]["code"], -32601);
    }
}
