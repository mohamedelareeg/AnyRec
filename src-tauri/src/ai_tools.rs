//! Built-in tools (the first modules made AI-controllable) and the Tauri commands that expose the AI core to the UI.
use crate::ai::{
    self, ledger, perm,
    provider::{self, LlmRequest, Msg},
    secrets,
    tools::{self, CallResult, Tool},
    Core,
};
use perm::SideEffect;
use serde_json::{json, Value};


pub fn register(core: &Core) {
    crate::ai_capabilities::register_tools(core);
    crate::ai_tasks::register_tools(core);
    crate::ai_rules::register_tools(core);
    crate::ai_capabilities::register_skill_tools(core);
    crate::ai_capabilities::register_agent_tools(core);
    crate::ai_automation::register_tools(core);
    crate::ai_capabilities::register_world_tools(core);
    ai::workspace::register_tools(core);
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
        |_, a| film_start(a["idea"].as_str().unwrap_or_default().into(), a["language"].as_str().map(String::from), a["shots"].as_u64().map(|n| n as u32), None, None, None, None).map(|id| json!({"runId": id})),
    ));
    core.tools.register(Tool::new("studio.capabilities", "What this PC can do right now: script writing, image / video generation, voices, music, and what is missing.", SideEffect::Read, json!({"type": "object"}), |_, _| Ok(film_capabilities())));
    core.tools.register(Tool::new("film.script", "Prepare a film from a script you write together with the user. Each shot needs a picture (an attached file id) or a visual_prompt (needs an image provider); narration is read by a Windows voice unless a voice recording is attached. The film then waits for the user's approval in the storyboard panel.", SideEffect::Write,
        json!({"type": "object", "required": ["title", "shots"], "properties": {"title": {"type": "string"}, "language": {"type": "string"}, "music": {"type": "string"}, "shots": {"type": "array", "items": {"type": "object", "properties": {"narration": {"type": "string"}, "visual_prompt": {"type": "string"}, "seconds": {"type": "number"}, "picture": {"type": "string"}, "voice": {"type": "string"}}}}}}),
        |core, a| {
            let shots = a["shots"].as_array().cloned().unwrap_or_default();
            // only files the user attached to a chat, or files already inside AnyRec's folders
            for p in shots.iter().flat_map(|x| [&x["picture"], &x["voice"]]).chain([&a["music"]]).filter_map(|v| v.as_str()).filter(|p| !p.is_empty()) {
                if core.db.kv_get(&format!("attached:{p}")).is_none() && !crate::studio::allowed(std::path::Path::new(p)) { return Err(format!("path not allowed: {p}")); }
            }
            let media: Vec<Value> = shots.iter().map(|x| json!({"visual": x["picture"].as_str().unwrap_or(""), "audio": x["voice"].as_str().unwrap_or("")})).collect();
            // outside the agent (MCP), only files already inside AnyRec's folders may be used
            let script = json!({"title": a["title"], "shots": shots});
            film_start(String::new(), a["language"].as_str().map(String::from), None, None, Some(script), Some(json!(media)), a["music"].as_str().map(String::from)).map(|id| json!({"runId": id, "next": "waiting for the user's approval in the storyboard panel"}))
        },
    ));
    core.tools.register(Tool::new("film.wait", "Wait up to 120 seconds for a film run to finish or to need the user, then return its status.", SideEffect::Read, json!({"type": "object", "required": ["runId"], "properties": {"runId": {"type": "string"}}}), |_, a| {
        let id = a["runId"].as_str().unwrap_or_default().to_string();
        for _ in 0..240 { let s = film_status(id.clone()); if s["state"] != "running" && s["state"] != "pending" { return Ok(s); } if perm::is_stopped() { break; } std::thread::sleep(std::time::Duration::from_millis(500)); }
        Ok(film_status(id))
    }));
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
            "Ask a connected language model to complete a prompt. Costs money unless it runs on this PC.",
            SideEffect::Spend,
            json!({"type": "object", "required": ["prompt"], "properties": {"prompt": {"type": "string"}, "system": {"type": "string"}, "max_tokens": {"type": "integer", "minimum": 1, "maximum": 8192}, "model": {"type": "string"}}}),
            |core, a| {
                let model = a["model"].as_str().map(String::from).unwrap_or_else(|| ai::llm::default_ref(&core.db));
                let llm = ai::llm::Simple::new(&core.db, &model)?;
                let req = LlmRequest { system: a["system"].as_str().map(String::from), messages: vec![Msg { role: "user".into(), content: a["prompt"].as_str().unwrap_or_default().into() }], max_tokens: a["max_tokens"].as_u64().unwrap_or(1024) as u32, model: None, temperature: None };
                provider::complete_and_bill(&core.db, &llm, None, &req).map(|(r, usd)| json!({"text": r.text, "model": r.model, "inputTokens": r.input_tokens, "outputTokens": r.output_tokens, "usd": usd, "priced": usd > 0.0})).map_err(|e| e.msg)
            },
        )
        .estimate(|core, a| {
            let model = a["model"].as_str().map(String::from).unwrap_or_else(|| ai::llm::default_ref(&core.db));
            provider::price_for(&core.db, &model).map(|p| ((a["prompt"].as_str().map(|s| s.len()).unwrap_or(0) as f64 / 4.0) * p.input_per_mtok + a["max_tokens"].as_f64().unwrap_or(1024.0) * p.output_per_mtok) / 1e6).unwrap_or(0.0)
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
    json!({ "policy": c.policy(), "stopped": perm::is_stopped(), "tools": c.tools.describe().len(), "anthropicKey": secrets::exists("anthropic"), "spent": { "day": s.day, "month": s.month }, "model": ai::llm::default_ref(&c.db), "priced": provider::price_for(&c.db, &ai::llm::default_ref(&c.db)).is_some() })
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
pub fn ai_estop(on: bool) -> Result<(), String> { ai::core().set_stopped(on) }
#[tauri::command]
pub fn ai_set_key(name: String, value: String) -> Result<(), String> {
    if !["anthropic", "image", "tts"].contains(&name.as_str()) { return Err("unknown provider".into()); }
    if value.trim().is_empty() { secrets::delete(&name).or(Ok(())) } else { secrets::set(&name, value.trim()) }
}
#[tauri::command]
pub fn ai_set_price(model: String, input_per_mtok: f64, output_per_mtok: f64) -> Result<(), String> {
    if !(input_per_mtok >= 0.0 && output_per_mtok >= 0.0 && input_per_mtok < 10_000.0 && output_per_mtok < 10_000.0) { return Err("enter prices in dollars per million tokens".into()); }
    let db = &ai::core().db;
    let (p, m) = ai::llm::split(db, &model);
    db.kv_set(&format!("price:{p}:{m}"), &json!({"in": input_per_mtok, "out": output_per_mtok}).to_string())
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
    let c = ai::core();
    c.engine.heartbeat(&run, ai::db::now()); // claimed before the thread starts, so it is not picked up twice
    std::thread::spawn(move || {
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (d, r) = (done.clone(), run.clone());
        let beat = std::thread::spawn(move || while !d.load(std::sync::atomic::Ordering::SeqCst) { c.engine.heartbeat(&r, ai::db::now()); std::thread::park_timeout(std::time::Duration::from_secs(5)); });
        let _ = c.engine.run(&run);
        done.store(true, std::sync::atomic::Ordering::SeqCst);
        beat.thread().unpark();
    });
}

/// Pick up films whose process disappeared part-way (app closed or crashed). Finished steps are not repeated.
fn resume_orphans() {
    let c = ai::core();
    if c.stopped() || ai::registry::blocked(&c.db, "automation.film-pipeline").is_some() { return; }
    for run in c.engine.orphaned(ai::db::now(), 30) { film_drive(run); }
}

/// Start a film: runs the plan step and stops at the approval gate. Refuses when a required capability is missing - nothing is faked.
/// With the user's own `script` no language model is needed; shots with their own picture/video need no image provider.
#[tauri::command]
pub fn film_start(idea: String, language: Option<String>, shots: Option<u32>, bible: Option<Value>, script: Option<Value>, media: Option<Value>, music: Option<String>) -> Result<String, String> {
    let c = ai::core();
    if c.policy().mode == perm::Mode::Assistant { return Err("Assistant mode is read-only: switch to Approval mode to create films.".into()); }
    if perm::is_stopped() { return Err("emergency stop is active".into()); }
    ai::registry::require(&c.db, "automation.film-pipeline")?;
    if script.is_none() && idea.trim().is_empty() { return Err("write an idea first".into()); }
    let count = script.as_ref().and_then(|s| s["shots"].as_array().map(|a| a.len() as u32)).unwrap_or_else(|| shots.unwrap_or(3).clamp(1, 12));
    let mut input = ai::film::input_with_bible(idea.trim(), &language.unwrap_or_else(|| "en".into()), count, bible.unwrap_or(json!({})));
    if let Some(m) = media { input["media"] = m; }
    if let Some(m) = music.filter(|m| !m.is_empty()) { input["music_file"] = json!(m); }
    let p = ai::capabilities::Providers::detect();
    let mut need: Vec<&str> = vec![];
    if let Some(s) = script {
        ai::film::user_plan(&s, &input)?; // refuse a bad script before anything is created
        for i in 0..count as usize {
            for f in ["visual", "audio"] { if let Some(path) = input["media"][i][f].as_str().filter(|x| !x.is_empty()) { if !std::path::Path::new(path).is_file() { return Err(format!("file not found: {path}")); } } }
        }
        if p.image.is_none() && (0..count as usize).any(|i| input["media"][i]["visual"].as_str().map_or(true, str::is_empty)) { need.push("image"); }
        if input["idea"] == json!("") { input["idea"] = json!(s["title"].as_str().unwrap_or("My film")); }
        input["script"] = s;
    } else {
        if p.llm.is_none() { need.push("language model"); }
        if p.image.is_none() { need.push("image"); }
    }
    if !need.is_empty() { return Err(format!("CapabilityUnavailable: missing {}. A film cannot be produced without them; nothing was started.", need.join(" and "))); }
    let id = c.engine.start(ai::film::WORKFLOW, &input)?;
    let title = input["script"]["title"].as_str().filter(|t| !t.is_empty()).or(input["idea"].as_str()).unwrap_or("film").chars().take(60).collect::<String>();
    if let Err(e) = crate::ai_tasks::track_film(c, &id, &title) { eprintln!("film tasks: {e}"); }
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
        resume_orphans();
        if ai::registry::blocked(&c.db, "automation.publishing-scheduler").is_some() { continue; }
        let _ = ai::social::tick(&c.db, &c.policy(), ai::db::now(), &std::collections::HashMap::new());
    });
}

// ---- The agent chat ----
/// Every model the user can pick, with whether it can be used now.
#[tauri::command]
pub fn agent_info() -> Value {
    let db = &ai::core().db;
    let mut models = vec![];
    for p in ai::llm::providers(db) {
        let usable = p.local() || p.has_key();
        for m in ai::llm::models(db, &p.id) {
            // other providers appear once connected; Anthropic always shows so there is something to set up
            if !usable && p.id != "anthropic" { continue; }
            let r = ai::llm::join(&p.id, &m);
            models.push(json!({"ref": r, "model": m, "provider": p.id, "providerName": p.name, "ready": usable, "priced": p.local() || provider::price_for(db, &r).is_some_and(|x| x.input_per_mtok > 0.0 && x.output_per_mtok > 0.0), "local": p.local(), "tools": p.tools}));
        }
    }
    json!({"models": models, "default": ai::llm::default_ref(db), "connected": models.iter().any(|m| m["ready"] == true)})
}
#[tauri::command]
pub fn agent_sessions() -> Value { json!(ai::agent::sessions(ai::core())) }
#[tauri::command]
pub fn agent_get(id: String) -> Value { json!({"session": ai::agent::load(ai::core(), &id), "running": ai::agent::is_running(&id)}) }
#[tauri::command]
pub fn agent_delete(id: String) { ai::agent::stop(&id); ai::agent::delete(ai::core(), &id) }
#[tauri::command]
pub fn agent_stop(id: String) { ai::agent::stop(&id) }
/// Start working on a message in the background; progress arrives as `agent-event`. Returns the chat id.
#[tauri::command]
pub fn agent_send(app: tauri::AppHandle, id: Option<String>, text: String, files: Vec<String>, model: String, effort: String, agent: Option<String>) -> Result<String, String> {
    use tauri::Emitter;
    let db = &ai::core().db;
    let (provider_id, name) = ai::llm::split(db, &model);
    if !ai::llm::models(db, &provider_id).contains(&name) { return Err("unknown model".into()); }
    ai::registry::require(&ai::core().db, "agent.producer")?;
    if !["low", "medium", "high"].contains(&effort.as_str()) { return Err("unknown effort".into()); }
    if text.trim().is_empty() && files.is_empty() { return Err("write a message first".into()); }
    for f in &files { if !std::path::Path::new(f).is_file() { return Err(format!("file not found: {f}")); } }
    let mut session = id.and_then(|i| ai::agent::load(ai::core(), &i)).filter(|s| s.is_object()).unwrap_or_else(ai::agent::new_session);
    // the agent is chosen when a chat starts and stays for its whole history
    if session["messages"].as_array().map_or(true, |m| m.is_empty()) {
        if let Some(name) = agent.filter(|a| !a.is_empty()) { let p = ai::agents::usable(&ai::core().db, &name)?; session["agent"] = json!(p.name); session["profile"] = ai::agents::snapshot(&p); }
    } else if let Some(name) = session["agent"].as_str() { ai::agents::usable(&ai::core().db, name)?; }
    // a chat stays with one provider: its history is in that provider's terms
    // chats saved before providers existed used Anthropic
    let started = session["messages"].as_array().is_some_and(|m| !m.is_empty());
    if session["provider"].as_str().or(started.then_some("anthropic")).is_some_and(|p| p != provider_id) { return Err("this chat belongs to another provider; start a new chat to switch".into()); }
    session["provider"] = json!(provider_id);
    let llm = ai::llm::client(db, &model)?;
    let model = session["profile"]["model"].as_str().filter(|_| provider_id == "anthropic").map(String::from).unwrap_or(name);
    let chat = session["id"].as_str().unwrap_or_default().to_string();
    let cancel = ai::agent::begin(&chat).ok_or("this chat is still working")?;
    let out = chat.clone();
    std::thread::spawn(move || {
        let emit = |mut e: Value| { e["chat"] = json!(chat); let _ = app.emit("agent-event", e); };
        let run = ai::agent::Run { core: ai::core(), llm: llm.as_ref(), model, effort, cancel, emit: &emit, approval_timeout: std::time::Duration::from_secs(900) };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run.send(&mut session, &text, &files))).unwrap_or_else(|_| Err("the agent stopped unexpectedly".into()));
        ai::agent::end(&chat);
        emit(json!({"type": "done", "error": result.err()}));
    });
    Ok(out)
}

// ---- Model providers ----
#[tauri::command]
pub fn llm_providers() -> Value {
    let db = &ai::core().db;
    json!({"default": ai::llm::default_ref(db), "providers": ai::llm::providers(db).iter().map(|p| json!({"id": p.id, "name": p.name, "baseUrl": p.base_url, "builtin": p.builtin, "local": p.local(), "tools": p.tools, "hasKey": p.has_key(),
        "models": ai::llm::models(db, &p.id).iter().map(|m| { let price = provider::price_for(db, &ai::llm::join(&p.id, m)); json!({"name": m, "in": price.map(|x| x.input_per_mtok), "out": price.map(|x| x.output_per_mtok)}) }).collect::<Vec<_>>()})).collect::<Vec<_>>()})
}
#[tauri::command]
pub fn llm_save_provider(id: String, name: String, base_url: String, tools: bool) -> Result<(), String> { ai::llm::save_provider(&ai::core().db, &id, &name, &base_url, tools) }
#[tauri::command]
pub fn llm_remove_provider(id: String) -> Result<(), String> { ai::llm::remove_provider(&ai::core().db, &id) }
#[tauri::command]
pub fn llm_set_key(id: String, value: String) -> Result<(), String> { ai::llm::set_key(&ai::core().db, &id, &value) }
#[tauri::command]
pub async fn llm_fetch_models(id: String) -> Result<Vec<String>, String> { tauri::async_runtime::spawn_blocking(move || ai::llm::fetch_models(&ai::core().db, &id)).await.map_err(|e| e.to_string())? }
#[tauri::command]
pub fn llm_set_models(id: String, models: Vec<String>) -> Result<(), String> { ai::llm::set_models(&ai::core().db, &id, &models) }
#[tauri::command]
pub fn llm_set_default(model: String) -> Result<(), String> {
    let db = &ai::core().db;
    let (p, m) = ai::llm::split(db, &model);
    if !ai::llm::models(db, &p).contains(&m) { return Err("unknown model".into()); }
    db.kv_set("llm:default", &model)
}

// ---- Workspace folder ----
#[tauri::command]
pub fn workspace_view() -> Value { let db = &ai::core().db; json!({"root": ai::workspace::root(db).map(|p| p.to_string_lossy().to_string()), "changes": ai::workspace::changes(db)}) }
#[tauri::command]
pub fn workspace_files() -> Vec<String> { ai::workspace::files(&ai::core().db) }
#[tauri::command]
pub fn workspace_read_file(path: String) -> Result<Value, String> { ai::workspace::open_file(&ai::core().db, &path) }
#[tauri::command]
pub fn workspace_save_file(path: String, text: String, seen: String) -> Result<String, String> { ai::workspace::save_file(&ai::core().db, &path, &text, &seen) }
#[tauri::command]
pub fn agent_rewind(id: String) -> Result<Value, String> { ai::agent::rewind_saved(ai::core(), &id) }
#[tauri::command]
pub fn workspace_open(path: String) -> Result<(), String> { ai::workspace::set_root(&ai::core().db, &path, dirs::home_dir().as_deref()) }
#[tauri::command]
pub async fn workspace_decide(id: String, action: String) -> Result<Value, String> { tauri::async_runtime::spawn_blocking(move || ai::workspace::decide(&ai::core().db, &id, &action)).await.map_err(|e| e.to_string())? }
