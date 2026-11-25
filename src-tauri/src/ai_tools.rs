//! Built-in tools (the first modules made AI-controllable) and the Tauri commands that expose the AI core to the UI.
use crate::ai::{
    self, ledger, perm,
    provider::{self, ClaudeLlm, LlmRequest, Msg},
    secrets,
    tools::{self, CallResult, Tool},
    Core,
};
use perm::SideEffect;
use serde_json::{json, Value};

const DEFAULT_MODEL: &str = "claude-sonnet-5-5";

pub fn register(core: &Core) {
    core.tools.register(Tool::new("app.info", "Version, install location and data folder of AnyRec.", SideEffect::Read, json!({"type": "object"}), |_, _| Ok(crate::app_info_value())));
    core.tools.register(Tool::new("media.list", "List recordings and screenshots in the library.", SideEffect::Read, json!({"type": "object"}), |_, _| serde_json::to_value(crate::media::list()).map_err(|e| e.to_string())));
    core.tools.register(Tool::new("studio.projects", "List Studio projects (id, name, clip count).", SideEffect::Read, json!({"type": "object"}), |_, _| Ok(json!(crate::studio::list_projects()))));
    core.tools.register(Tool::new(
        "media.delete",
        "Move recordings to the Recycle Bin by library id.",
        SideEffect::Destructive,
        json!({"type": "object", "required": ["ids"], "properties": {"ids": {"type": "array", "items": {"type": "string"}}}}),
        |_, a| {
            let ids: Vec<String> = a["ids"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            crate::media::delete(&ids).map(|_| json!({"deleted": ids.len()}))
        },
    ));
    core.tools.register(
        Tool::new(
            "llm.complete",
            "Ask the configured language model (Anthropic) to complete a prompt. Costs money; priced from configuration.",
            SideEffect::Spend,
            json!({"type": "object", "required": ["prompt"], "properties": {"prompt": {"type": "string"}, "system": {"type": "string"}, "max_tokens": {"type": "integer", "minimum": 1, "maximum": 8192}, "model": {"type": "string"}}}),
            |core, a| {
                let llm = ClaudeLlm::new(DEFAULT_MODEL);
                let req = LlmRequest { system: a["system"].as_str().map(String::from), messages: vec![Msg { role: "user".into(), content: a["prompt"].as_str().unwrap_or_default().into() }], max_tokens: a["max_tokens"].as_u64().unwrap_or(1024) as u32, model: a["model"].as_str().map(String::from), temperature: None };
                provider::complete_and_bill(&core.db, &llm, None, &req).map(|(r, usd)| json!({"text": r.text, "model": r.model, "inputTokens": r.input_tokens, "outputTokens": r.output_tokens, "usd": usd, "priced": usd > 0.0})).map_err(|e| e.msg)
            },
        )
        .estimate(|core, a| {
            let model = a["model"].as_str().unwrap_or(DEFAULT_MODEL);
            provider::price_for(&core.db, model).map(|p| ((a["prompt"].as_str().map(|s| s.len()).unwrap_or(0) as f64 / 4.0) * p.input_per_mtok + a["max_tokens"].as_f64().unwrap_or(1024.0) * p.output_per_mtok) / 1e6).unwrap_or(0.0)
        }),
    );
}

fn result_json(r: CallResult) -> Value {
    match r {
        CallResult::Ok(v) => json!({"status": "ok", "result": v}),
        CallResult::NeedsApproval { approval_id, reason } => json!({"status": "needs_approval", "approvalId": approval_id, "reason": reason}),
        CallResult::Denied(why) => json!({"status": "denied", "reason": why}),
        CallResult::Error(e) => json!({"status": "error", "error": e}),
    }
}

#[tauri::command]
pub fn ai_status() -> Value {
    let c = ai::core();
    let s = ledger::spent(&c.db, None);
    json!({ "policy": c.policy(), "stopped": perm::is_stopped(), "tools": c.tools.describe().len(), "anthropicKey": secrets::exists("anthropic"), "spent": { "day": s.day, "month": s.month }, "model": DEFAULT_MODEL, "priced": provider::price_for(&c.db, DEFAULT_MODEL).is_some() })
}
#[tauri::command]
pub fn ai_tools() -> Value { json!(ai::core().tools.describe()) }
#[tauri::command]
pub fn ai_call(name: String, args: Value, approval_id: Option<String>) -> Value {
    result_json(tools::call(ai::core(), "user", &name, &args, approval_id.as_deref()))
}
#[tauri::command]
pub fn ai_approve(id: String, ok: bool) -> Result<(), String> { ai::core().engine.approve(&id, ok) }
#[tauri::command]
pub fn ai_set_policy(policy: perm::Policy) -> Result<(), String> { ai::core().set_policy(policy) }
#[tauri::command]
pub fn ai_audit(limit: Option<i64>) -> Value {
    let c = ai::core();
    c.db.with(|d| {
        let mut s = d.prepare("SELECT ts,actor,tool,side_effect,decision,reason,cost FROM audit ORDER BY id DESC LIMIT ?1")?;
        let rows = s.query_map([limit.unwrap_or(50)], |r| Ok(json!({"ts": r.get::<_, i64>(0)?, "actor": r.get::<_, String>(1)?, "tool": r.get::<_, String>(2)?, "sideEffect": r.get::<_, Option<String>>(3)?, "decision": r.get::<_, String>(4)?, "reason": r.get::<_, Option<String>>(5)?, "cost": r.get::<_, Option<f64>>(6)?})))?;
        rows.collect::<Result<Vec<_>, _>>().map(|v| json!(v))
    })
    .unwrap_or(json!([]))
}
#[tauri::command]
pub fn ai_cost(limit: Option<i64>) -> Value { json!(ledger::recent(&ai::core().db, limit.unwrap_or(30))) }
#[tauri::command]
pub fn ai_estop(on: bool) { perm::emergency_stop(on); }
#[tauri::command]
pub fn ai_set_key(name: String, value: String) -> Result<(), String> {
    if !["anthropic"].contains(&name.as_str()) { return Err("unknown provider".into()); }
    if value.trim().is_empty() { secrets::delete(&name).or(Ok(())) } else { secrets::set(&name, value.trim()) }
}
#[tauri::command]
pub fn ai_set_price(model: String, input_per_mtok: f64, output_per_mtok: f64) -> Result<(), String> {
    ai::core().db.kv_set(&format!("price:anthropic:{model}"), &json!({"in": input_per_mtok, "out": output_per_mtok}).to_string())
}
