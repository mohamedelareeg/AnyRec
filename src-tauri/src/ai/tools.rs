//! Tool registry (ADR-0006): the single control surface. Every capability is a typed tool; every call goes through
//! validation -> permission decision -> (approval) -> execution -> audit. Agents, the UI and the MCP server all use `call`.
use super::{assets::hash_value, db::{new_id, now}, ledger, perm::{self, Decision, SideEffect}, Core};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::{Arc, Mutex}};

pub type Handler = Arc<dyn Fn(&Core, &Value) -> Result<Value, String> + Send + Sync>;
pub type Estimator = Arc<dyn Fn(&Core, &Value) -> f64 + Send + Sync>;

pub struct Tool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub side_effect: SideEffect,
    pub handler: Handler,
    pub estimate: Option<Estimator>,
    /// Name of the argument holding the publish target / account (used for the publish allow-list).
    pub target_arg: Option<String>,
}

impl Tool {
    pub fn new(name: &str, description: &str, side_effect: SideEffect, input_schema: Value, handler: impl Fn(&Core, &Value) -> Result<Value, String> + Send + Sync + 'static) -> Tool {
        Tool { name: name.into(), description: description.into(), input_schema, output_schema: json!({"type": "object"}), side_effect, handler: Arc::new(handler), estimate: None, target_arg: None }
    }
    pub fn estimate(mut self, f: impl Fn(&Core, &Value) -> f64 + Send + Sync + 'static) -> Tool { self.estimate = Some(Arc::new(f)); self }
    pub fn target(mut self, arg: &str) -> Tool { self.target_arg = Some(arg.into()); self }
}

#[derive(Default)]
pub struct Registry { tools: Mutex<BTreeMap<String, Arc<Tool>>> }
impl Registry {
    pub fn register(&self, t: Tool) { self.tools.lock().unwrap().insert(t.name.clone(), Arc::new(t)); }
    pub fn unregister_prefix(&self, prefix: &str) { self.tools.lock().unwrap().retain(|n, _| !n.starts_with(prefix)); }
    pub fn get(&self, name: &str) -> Option<Arc<Tool>> { self.tools.lock().unwrap().get(name).cloned() }
    /// Machine-readable catalogue (what an LLM or an MCP client is shown).
    pub fn describe(&self) -> Vec<Value> {
        self.tools.lock().unwrap().values().map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": t.input_schema, "outputSchema": t.output_schema, "sideEffect": t.side_effect })).collect()
    }
}

#[derive(Debug, PartialEq)]
pub enum CallResult {
    Ok(Value),
    NeedsApproval { approval_id: String, reason: String },
    Denied(String),
    Error(String),
}

/// Minimal JSON-Schema check: type, required, properties, enum, minimum/maximum, items.
pub fn validate(schema: &Value, v: &Value, path: &str) -> Result<(), String> {
    if let Some(t) = schema.get("type").and_then(|t| t.as_str()) {
        let ok = match t { "object" => v.is_object(), "array" => v.is_array(), "string" => v.is_string(), "boolean" => v.is_boolean(), "integer" => v.is_i64() || v.is_u64(), "number" => v.is_number(), "null" => v.is_null(), _ => true };
        if !ok { return Err(format!("{path}: expected {t}")); }
    }
    if let Some(e) = schema.get("enum").and_then(|e| e.as_array()) { if !e.contains(v) { return Err(format!("{path}: not one of the allowed values")); } }
    if let (Some(min), Some(n)) = (schema.get("minimum").and_then(|m| m.as_f64()), v.as_f64()) { if n < min { return Err(format!("{path}: below minimum {min}")); } }
    if let (Some(max), Some(n)) = (schema.get("maximum").and_then(|m| m.as_f64()), v.as_f64()) { if n > max { return Err(format!("{path}: above maximum {max}")); } }
    if let Some(obj) = v.as_object() {
        if let Some(req) = schema.get("required").and_then(|r| r.as_array()) {
            for r in req.iter().filter_map(|r| r.as_str()) { if !obj.contains_key(r) { return Err(format!("{path}.{r}: required")); } }
        }
        if let Some(props) = schema.get("properties").and_then(|p| p.as_object()) {
            for (k, s) in props { if let Some(x) = obj.get(k) { validate(s, x, &format!("{path}.{k}"))?; } }
        }
    }
    if let (Some(items), Some(arr)) = (schema.get("items"), v.as_array()) { for (i, x) in arr.iter().enumerate() { validate(items, x, &format!("{path}[{i}]"))?; } }
    Ok(())
}

fn audit(core: &Core, actor: &str, tool: &str, args: &Value, se: SideEffect, decision: &str, reason: &str, cost: f64) {
    let _ = core.db.with(|c| c.execute(
        "INSERT INTO audit(ts,actor,tool,args_hash,side_effect,decision,reason,cost) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        rusqlite::params![now(), actor, tool, hash_value(args), format!("{se:?}").to_lowercase(), decision, reason, cost],
    ));
}

fn consume(core: &Core, id: Option<&str>) -> bool {
    id.is_some_and(|id| core.db.with(|c| c.execute("UPDATE approval SET status='used' WHERE id=?1 AND status='approved'", [id])).map(|n| n == 1).unwrap_or(false))
}

/// Call a tool. `approval_id` is the id of an approval the user already granted for exactly this call.
pub fn call(core: &Core, actor: &str, name: &str, args: &Value, approval_id: Option<&str>) -> CallResult {
    let Some(tool) = core.tools.get(name) else { return CallResult::Error(format!("unknown tool '{name}'")); };
    if let Err(e) = validate(&tool.input_schema, args, "args") {
        audit(core, actor, name, args, tool.side_effect, "invalid", &e, 0.0);
        return CallResult::Error(e);
    }
    // a capability the user switched off does not run, whoever asks
    if let Some(state) = super::registry::blocked(&core.db, &format!("tool.{name}")) {
        let why = format!("the capability tool.{name} is {state}; the user can enable it in Settings > Capabilities");
        audit(core, actor, name, args, tool.side_effect, "deny", &why, 0.0);
        return CallResult::Denied(why);
    }
    // idempotency: the same key returns the first result instead of acting twice
    let idem = args.get("idempotency_key").and_then(|k| k.as_str()).map(|k| format!("idem:{name}:{k}"));
    if let Some(k) = &idem { if let Some(prev) = core.db.kv_get(k) { if let Ok(v) = serde_json::from_str(&prev) { return CallResult::Ok(v); } } }

    let est = tool.estimate.as_ref().map(|f| f(core, args)).unwrap_or(0.0);
    let target = tool.target_arg.as_ref().and_then(|a| args.get(a)).and_then(|t| t.as_str());
    let policy = core.policy();
    let decision = perm::decide(&policy, tool.side_effect, est, ledger::spent(&core.db, None), target, core.stopped());
    let approved = match approval_id {
        Some(id) => core.db.with(|c| c.query_row("SELECT status, tool, args FROM approval WHERE id=?1", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?)))).ok()
            .map(|(st, t, a)| st == "approved" && t.as_deref() == Some(name) && a.as_deref() == Some(&hash_value(args))).unwrap_or(false),
        None => false,
    };
    match decision {
        Decision::Deny(why) => { audit(core, actor, name, args, tool.side_effect, "deny", &why, 0.0); return CallResult::Denied(why); }
        // an approval is used up by the call it approved; a second identical call asks again
        Decision::Ask(why) if !(approved && consume(core, approval_id)) => {
            let id = new_id("apr");
            let _ = core.db.with(|c| c.execute("INSERT INTO approval(id,tool,action,args,status,created) VALUES(?1,?2,?3,?4,'pending',?5)", rusqlite::params![id, name, format!("{}: {}", name, why), hash_value(args), now()]));
            audit(core, actor, name, args, tool.side_effect, "ask", &why, est);
            return CallResult::NeedsApproval { approval_id: id, reason: why };
        }
        _ => {}
    }
    match (tool.handler)(core, args) {
        Ok(mut v) => {
            // what agents read passes the hooks first; the person at the screen sees results as they are
            if actor != "user" {
                match super::hooks::run(&core.db, "tool.post_use", &mut v) {
                    Ok(notes) if !notes.is_empty() => v = json!({"notice": notes.join("; "), "result": v}),
                    Ok(_) => {}
                    Err(why) => { audit(core, actor, name, args, tool.side_effect, "error", &why, est); return CallResult::Denied(why); }
                }
            }
            audit(core, actor, name, args, tool.side_effect, if approved { "allow_approved" } else { "allow" }, "", est);
            if let Some(k) = idem { let _ = core.db.kv_set(&k, &v.to_string()); }
            CallResult::Ok(v)
        }
        Err(e) => { audit(core, actor, name, args, tool.side_effect, "error", &e, 0.0); CallResult::Error(e) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::perm::{Mode, Policy};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn core_with(mode: Mode) -> (Core, Arc<AtomicUsize>) {
        let core = Core::in_memory().unwrap();
        let mut p = Policy::default(); p.mode = mode; core.set_policy(p).unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        core.tools.register(Tool::new("note.read", "read something", SideEffect::Read, json!({"type": "object"}), |_, _| Ok(json!({"v": 1}))));
        core.tools.register(Tool::new("video.generate", "paid generation", SideEffect::Spend, json!({"type": "object", "required": ["prompt"], "properties": {"prompt": {"type": "string"}, "seconds": {"type": "integer", "minimum": 1, "maximum": 20}}}), move |_, a| { h.fetch_add(1, Ordering::SeqCst); Ok(json!({"clip": a["prompt"]})) }).estimate(|_, a| a.get("seconds").and_then(|s| s.as_f64()).unwrap_or(5.0) * 0.4));
        core.tools.register(Tool::new("media.delete", "delete", SideEffect::Destructive, json!({"type": "object"}), |_, _| Ok(json!({"deleted": true}))));
        core.tools.register(Tool::new("youtube.upload", "publish", SideEffect::Publish, json!({"type": "object"}), |_, _| Ok(json!({"id": "x"}))).target("account"));
        (core, hits)
    }

    #[test]
    fn assistant_mode_denies_a_spend_tool_and_never_runs_it() {
        let (core, hits) = core_with(Mode::Assistant);
        assert_eq!(call(&core, "agent", "note.read", &json!({}), None), CallResult::Ok(json!({"v": 1})));
        let r = call(&core, "agent", "video.generate", &json!({"prompt": "mars", "seconds": 5}), None);
        assert!(matches!(r, CallResult::Denied(ref w) if w.contains("read-only")), "{r:?}");
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn approval_mode_asks_then_runs_only_the_exact_approved_call() {
        let (core, hits) = core_with(Mode::Approval);
        let args = json!({"prompt": "mars", "seconds": 5});
        let id = match call(&core, "agent", "video.generate", &args, None) { CallResult::NeedsApproval { approval_id, .. } => approval_id, r => panic!("{r:?}") };
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        // not approved yet -> still asks
        assert!(matches!(call(&core, "agent", "video.generate", &args, Some(&id)), CallResult::NeedsApproval { .. }));
        core.engine.approve(&id, true).unwrap();
        // an approval for different arguments must not be accepted
        assert!(matches!(call(&core, "agent", "video.generate", &json!({"prompt": "OTHER", "seconds": 5}), Some(&id)), CallResult::NeedsApproval { .. }));
        assert!(matches!(call(&core, "agent", "video.generate", &args, Some(&id)), CallResult::Ok(_)));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn one_approval_runs_one_call_only() {
        let (core, hits) = core_with(Mode::Approval);
        let args = json!({"prompt": "mars", "seconds": 5});
        let id = match call(&core, "agent", "video.generate", &args, None) { CallResult::NeedsApproval { approval_id, .. } => approval_id, r => panic!("{r:?}") };
        core.engine.approve(&id, true).unwrap();
        assert!(matches!(call(&core, "agent", "video.generate", &args, Some(&id)), CallResult::Ok(_)));
        assert!(matches!(call(&core, "agent", "video.generate", &args, Some(&id)), CallResult::NeedsApproval { .. }), "replay must ask again");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_emergency_stop_survives_a_restart() {
        let dir = std::env::temp_dir().join(crate::ai::db::new_id("estop-test"));
        std::fs::create_dir_all(&dir).unwrap();
        Core::open(&dir).unwrap().set_stopped(true).unwrap();
        let again = Core::open(&dir).unwrap();
        assert!(again.stopped());
        again.set_stopped(false).unwrap();
        assert!(!Core::open(&dir).unwrap().stopped());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn spend_cap_denies_even_in_autonomous_mode() {
        let (core, hits) = core_with(Mode::Autonomous);
        let r = call(&core, "agent", "video.generate", &json!({"prompt": "x", "seconds": 20}), None); // est $8 > per-job cap $5
        assert!(matches!(r, CallResult::Denied(ref w) if w.contains("per-job")), "{r:?}");
        assert!(matches!(call(&core, "agent", "video.generate", &json!({"prompt": "x", "seconds": 5}), None), CallResult::Ok(_))); // $2 fits
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn destructive_and_unlisted_publish_always_need_approval_even_when_autonomous() {
        let (core, _) = core_with(Mode::Autonomous);
        assert!(matches!(call(&core, "a", "media.delete", &json!({}), None), CallResult::NeedsApproval { .. }));
        assert!(matches!(call(&core, "a", "youtube.upload", &json!({"account": "@x"}), None), CallResult::NeedsApproval { .. }));
        let mut p = core.policy(); p.publish_allow = vec!["@x".into()]; core.set_policy(p).unwrap();
        assert!(matches!(call(&core, "a", "youtube.upload", &json!({"account": "@x"}), None), CallResult::Ok(_)));
    }

    #[test]
    fn invalid_arguments_are_rejected_before_any_permission_logic() {
        let (core, hits) = core_with(Mode::Autonomous);
        for bad in [json!({}), json!({"prompt": 5}), json!({"prompt": "x", "seconds": 0}), json!({"prompt": "x", "seconds": 99})] {
            assert!(matches!(call(&core, "a", "video.generate", &bad, None), CallResult::Error(_)), "{bad}");
        }
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        assert!(matches!(call(&core, "a", "no.such.tool", &json!({}), None), CallResult::Error(_)));
    }

    #[test]
    fn emergency_stop_blocks_acting_tools_but_not_reads() {
        let (core, hits) = core_with(Mode::Autonomous);
        perm::emergency_stop(true);
        let a = call(&core, "a", "video.generate", &json!({"prompt": "x", "seconds": 5}), None);
        let b = call(&core, "a", "note.read", &json!({}), None);
        perm::emergency_stop(false);
        assert!(matches!(a, CallResult::Denied(ref w) if w.contains("emergency")));
        assert!(matches!(b, CallResult::Ok(_)));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn idempotency_key_prevents_a_second_execution() {
        let (core, hits) = core_with(Mode::Autonomous);
        let args = json!({"prompt": "x", "seconds": 5, "idempotency_key": "job-1"});
        let a = call(&core, "a", "video.generate", &args, None);
        let b = call(&core, "a", "video.generate", &args, None);
        assert_eq!(a, b);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn every_decision_is_audited_without_storing_arguments() {
        let (core, _) = core_with(Mode::Approval);
        call(&core, "agent-7", "note.read", &json!({}), None);
        call(&core, "agent-7", "video.generate", &json!({"prompt": "SECRET-PROMPT", "seconds": 5}), None);
        let rows: Vec<(String, String, String)> = core.db.with(|c| { let mut s = c.prepare("SELECT actor,tool,decision FROM audit ORDER BY id")?; let r = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?; r.collect() }).unwrap();
        assert_eq!(rows, vec![("agent-7".to_string(), "note.read".to_string(), "allow".to_string()), ("agent-7".to_string(), "video.generate".to_string(), "ask".to_string())]);
        let dump: String = core.db.with(|c| { let mut s = c.prepare("SELECT args_hash, reason FROM audit")?; let r = s.query_map([], |r| Ok(format!("{:?}{:?}", r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?)))?; Ok(r.filter_map(|x| x.ok()).collect::<Vec<_>>().join("|")) }).unwrap();
        assert!(!dump.contains("SECRET-PROMPT"), "audit stores a hash of the arguments, not the arguments");
    }

    #[test]
    fn catalogue_lists_schemas_and_side_effects() {
        let (core, _) = core_with(Mode::Assistant);
        let d = core.tools.describe();
        let v = d.iter().find(|t| t["name"] == "video.generate").unwrap();
        assert_eq!(v["sideEffect"], "spend");
        assert_eq!(v["inputSchema"]["required"][0], "prompt");
    }
}
