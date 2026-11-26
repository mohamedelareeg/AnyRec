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
    core.tools.register(Tool::new(
        "footage.analyze",
        "Analyse a recording: black picture, frozen picture, silence and scene changes, and propose a cut list where every cut cites its measurement. Does not modify the file.",
        SideEffect::Read,
        json!({"type": "object", "required": ["path"], "properties": {"path": {"type": "string"}}}),
        |_, a| {
            let p = std::path::PathBuf::from(a["path"].as_str().unwrap_or_default());
            if !crate::studio::allowed(&p) { return Err("path not allowed".into()); }
            let o = ai::analyze::Opts::default();
            let an = ai::analyze::analyze(&p, &o)?;
            let cuts = ai::analyze::plan_cuts(&an, &o);
            Ok(json!({"analysis": an, "cuts": cuts}))
        },
    ));
    core.tools.register(Tool::new(
        "footage.cut",
        "Write a new file with the dead material removed (black picture, frozen + silent spans). The original is never changed.",
        SideEffect::Write,
        json!({"type": "object", "required": ["path"], "properties": {"path": {"type": "string"}}}),
        |_, a| {
            let p = std::path::PathBuf::from(a["path"].as_str().unwrap_or_default());
            if !crate::studio::allowed(&p) { return Err("path not allowed".into()); }
            let o = ai::analyze::Opts::default();
            let cuts = ai::analyze::plan_cuts(&ai::analyze::analyze(&p, &o)?, &o);
            if cuts.removed.is_empty() { return Ok(json!({"changed": false, "message": "nothing to remove"})); }
            let stem = p.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "clip".into());
            let out = crate::media::unique_path_in(&crate::util::media_dir(), &format!("{stem} (cut)"), "mp4");
            ai::analyze::apply(&p, &cuts, &out)?;
            Ok(json!({"changed": true, "out": out, "removed": cuts.removed, "keptSeconds": cuts.kept_seconds}))
        },
    ));
    core.tools.register(Tool::new("film.start", "Start an AI film from an idea: writes the script and shot list, then waits for the user's approval before any paid generation. Fails with CapabilityUnavailable when no image provider is connected.", SideEffect::Spend,
        json!({"type": "object", "required": ["idea"], "properties": {"idea": {"type": "string"}, "language": {"type": "string"}, "shots": {"type": "integer", "minimum": 1, "maximum": 12}}}),
        |_, a| film_start(a["idea"].as_str().unwrap_or_default().into(), a["language"].as_str().map(String::from), a["shots"].as_u64().map(|n| n as u32), None).map(|id| json!({"runId": id})),
    ));
    core.tools.register(Tool::new("film.status", "State, steps, plan, spend and result of a film run.", SideEffect::Read, json!({"type": "object", "required": ["runId"], "properties": {"runId": {"type": "string"}}}), |_, a| Ok(film_status(a["runId"].as_str().unwrap_or_default().into()))));
    core.tools.register(Tool::new("social.list", "The publishing calendar with each post's state.", SideEffect::Read, json!({"type": "object"}), |_, _| Ok(social_list())));
    core.tools.register(Tool::new("social.schedule", "Add a post to the calendar (nothing is posted now; publishing is checked against permissions, the allow-list and daily limits when it is due).", SideEffect::Write,
        json!({"type": "object", "required": ["platform", "account", "title", "assetPath", "scheduled"], "properties": {"platform": {"type": "string", "enum": ["youtube", "tiktok", "instagram"]}, "account": {"type": "string"}, "title": {"type": "string"}, "caption": {"type": "string"}, "assetPath": {"type": "string"}, "privacy": {"type": "string", "enum": ["private", "unlisted", "public"]}, "scheduled": {"type": "integer"}}}),
        |_, a| social_schedule(a["platform"].as_str().unwrap_or_default().into(), a["account"].as_str().unwrap_or_default().into(), a["title"].as_str().unwrap_or_default().into(), a["caption"].as_str().unwrap_or_default().into(), a["assetPath"].as_str().unwrap_or_default().into(), a["privacy"].as_str().map(String::from), a["scheduled"].as_i64().unwrap_or(0)).map(|id| json!({"postId": id})),
    ));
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
    if !["anthropic", "image", "tts"].contains(&name.as_str()) { return Err("unknown provider".into()); }
    if value.trim().is_empty() { secrets::delete(&name).or(Ok(())) } else { secrets::set(&name, value.trim()) }
}
#[tauri::command]
pub fn ai_set_price(model: String, input_per_mtok: f64, output_per_mtok: f64) -> Result<(), String> {
    ai::core().db.kv_set(&format!("price:anthropic:{model}"), &json!({"in": input_per_mtok, "out": output_per_mtok}).to_string())
}

// ---- Films (Milestone 2/3 thin slice) ----
#[tauri::command]
pub fn film_capabilities() -> Value {
    let p = ai::capabilities::Providers::detect();
    let mut voices: Vec<Value> = ai::tts_sapi::installed_voices().into_iter().map(|(n, c)| json!({"name": n, "culture": c})).collect();
    voices.sort_by_key(|v| v["name"].to_string());
    json!({"llm": p.llm.is_some(), "image": p.image.is_some(), "video": p.video.is_some(), "tts": p.tts.is_some(), "music": p.music.is_some(), "missing": p.missing(), "voices": voices,
           "canRunFully": p.llm.is_some() && p.image.is_some() && p.tts.is_some()})
}

fn film_drive(run: String) {
    std::thread::spawn(move || { let _ = ai::core().engine.run(&run); });
}

/// Start a film: runs the plan step and stops at the approval gate. Refuses when a required capability is missing - nothing is faked.
#[tauri::command]
pub fn film_start(idea: String, language: Option<String>, shots: Option<u32>, bible: Option<Value>) -> Result<String, String> {
    let c = ai::core();
    if c.policy().mode == perm::Mode::Assistant { return Err("Assistant mode is read-only: switch to Approval mode to create films.".into()); }
    if perm::is_stopped() { return Err("emergency stop is active".into()); }
    if idea.trim().is_empty() { return Err("write an idea first".into()); }
    let p = ai::capabilities::Providers::detect();
    let need: Vec<&str> = [("language model", p.llm.is_none()), ("image", p.image.is_none())].iter().filter(|(_, m)| *m).map(|(n, _)| *n).collect();
    if !need.is_empty() { return Err(format!("CapabilityUnavailable: missing {}. A film cannot be produced without them; nothing was started.", need.join(" and "))); }
    let input = ai::film::input_with_bible(idea.trim(), &language.unwrap_or_else(|| "en".into()), shots.unwrap_or(3).clamp(1, 12), bible.unwrap_or(json!({})));
    let id = c.engine.start(ai::film::WORKFLOW, &input)?;
    film_drive(id.clone());
    Ok(id)
}

#[tauri::command]
pub fn film_status(run_id: String) -> Value {
    let c = ai::core();
    let row = c.db.with(|d| d.query_row("SELECT state,error,input FROM run WHERE id=?1", [&run_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?)))).ok();
    let Some((state, error, input)) = row else { return json!({"error": "unknown run"}) };
    let approval = c.db.with(|d| d.query_row("SELECT id,action FROM approval WHERE run_id=?1 AND status='pending' ORDER BY created DESC LIMIT 1", [&run_id], |r| Ok(json!({"id": r.get::<_, String>(0)?, "action": r.get::<_, String>(1)?})))).ok();
    // the plan awaiting review is the output of step 0
    let plan = c.db.with(|d| d.query_row("SELECT output FROM step WHERE run_id=?1 AND idx=0", [&run_id], |r| r.get::<_, Option<String>>(0))).ok().flatten().and_then(|s| serde_json::from_str::<Value>(&s).ok()).map(|v| v["plan"].clone());
    json!({"state": state, "error": error, "input": serde_json::from_str::<Value>(&input).unwrap_or(Value::Null), "steps": c.engine.steps(&run_id), "approval": approval, "plan": plan, "result": c.engine.result(&run_id),
           "spentUsd": ledger::spent(&c.db, Some(&run_id)).job})
}

#[tauri::command]
pub fn film_runs() -> Value {
    ai::core().db.with(|d| {
        let mut s = d.prepare("SELECT id,state,input,created FROM run WHERE workflow=?1 ORDER BY created DESC LIMIT 30")?;
        let rows = s.query_map([ai::film::WORKFLOW], |r| { let i: String = r.get(2)?; Ok(json!({"id": r.get::<_, String>(0)?, "state": r.get::<_, String>(1)?, "idea": serde_json::from_str::<Value>(&i).ok().map(|v| v["idea"].clone()), "created": r.get::<_, i64>(3)?})) })?;
        rows.collect::<Result<Vec<_>, _>>().map(|v| json!(v))
    }).unwrap_or(json!([]))
}

#[tauri::command]
pub fn film_decide(run_id: String, approval_id: String, ok: bool) -> Result<(), String> {
    ai::core().engine.approve(&approval_id, ok)?;
    film_drive(run_id);
    Ok(())
}

#[tauri::command]
pub fn film_cancel(run_id: String) { ai::core().engine.cancel(&run_id); }

/// Settings for a hosted image / speech service (OpenAI-compatible shape). The key is stored separately via `ai_set_key`.
#[tauri::command]
pub fn ai_set_hosted(kind: String, config: ai::hosted::HostedConfig) -> Result<(), String> { ai::hosted::set_config(&ai::core().db, &kind, &config) }
#[tauri::command]
pub fn ai_get_hosted() -> Value {
    let db = &ai::core().db;
    json!({ "image": ai::hosted::config(db, "image"), "tts": ai::hosted::config(db, "tts"), "imageKey": secrets::exists("image"), "ttsKey": secrets::exists("tts") })
}

// ---- Publishing (calendar + scheduler; no platform adapter is connected yet) ----
#[tauri::command]
pub fn social_list() -> Value {
    let db = &ai::core().db;
    let limits: Vec<Value> = ["youtube", "tiktok", "instagram"].iter().map(|p| json!({"platform": p, "perDay": ai::social::daily_limit(db, p)})).collect();
    json!({"posts": ai::social::list(db), "limits": limits, "connected": Vec::<String>::new()})
}
#[tauri::command]
pub fn social_schedule(platform: String, account: String, title: String, caption: String, asset_path: String, privacy: Option<String>, scheduled: i64) -> Result<String, String> {
    if !["youtube", "tiktok", "instagram"].contains(&platform.as_str()) { return Err("unknown platform".into()); }
    ai::social::schedule(&ai::core().db, &ai::social::NewPost { platform, account, title, caption, asset_path, privacy, scheduled, campaign: None })
}
#[tauri::command]
pub fn social_cancel(id: String) -> Result<(), String> { ai::social::cancel(&ai::core().db, &id) }
#[tauri::command]
pub fn social_approve(id: String, ok: bool) -> Result<(), String> { ai::social::approve(&ai::core().db, &id, ok) }
#[tauri::command]
pub fn social_set_limit(platform: String, per_day: i64) -> Result<(), String> { ai::social::set_daily_limit(&ai::core().db, &platform, per_day) }
#[tauri::command]
pub fn social_plan_slots(count: usize, start: i64, days: u32, hours: Vec<u32>) -> Vec<i64> { ai::social::plan_slots(count, start, days, &hours) }
#[tauri::command]
pub fn social_metrics(id: String) -> Value { ai::social::metrics(&ai::core().db, &id) }

/// Background scheduler: every 30 s, process posts that are due. With no platform adapter connected they fail with CapabilityUnavailable (visible in the panel).
pub fn start_scheduler() {
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(30));
        let c = ai::core();
        let _ = ai::social::tick(&c.db, &c.policy(), ai::db::now(), &std::collections::HashMap::new());
    });
}
