//! The built-in capability manifests, the PC snapshot used for availability, and the commands behind Settings > Capabilities.
use crate::ai::{self, capabilities::Providers, registry::{self, Env, Manifest, Requires}, secrets, tools::Tool, Core, perm::SideEffect};
use serde_json::{json, Value};

/// Search words per tool (English and Arabic) and what each needs to work.
const TOOL_META: &[(&str, &[&str], &[&str])] = &[
    ("app.info", &["version", "install", "data folder", "الإصدار"], &[]),
    ("media.list", &["library", "recordings", "screenshots", "files", "المكتبة", "التسجيلات"], &[]),
    ("media.delete", &["delete", "remove", "recycle", "حذف"], &[]),
    ("footage.analyze", &["analyse", "analyze", "silence", "black", "frozen", "scenes", "تحليل", "الصمت"], &["ffmpeg"]),
    ("footage.cut", &["cut", "trim", "clean up", "silence", "dead air", "قص", "اقتطاع"], &["ffmpeg"]),
    ("film.start", &["film", "video from idea", "script", "فيلم", "فكرة"], &["anthropic", "image", "ffmpeg"]),
    ("film.script", &["film", "storyboard", "my files", "narration", "montage", "فيلم", "مونتاج"], &["ffmpeg"]),
    ("film.status", &["film progress", "render status", "حالة الفيلم"], &[]),
    ("film.wait", &["wait for film", "render finished", "انتظار"], &[]),
    ("llm.complete", &["write", "text", "ask model", "كتابة"], &["anthropic"]),
    ("social.list", &["calendar", "scheduled posts", "التقويم", "المنشورات"], &[]),
    ("social.schedule", &["publish", "schedule", "post", "youtube", "tiktok", "instagram", "نشر", "جدولة"], &[]),
    ("studio.projects", &["studio", "projects", "timeline", "editor", "المشاريع"], &[]),
    ("studio.capabilities", &["what can you do", "connected", "available", "المتاح"], &[]),
    ("task.list", &["tasks", "progress", "to do", "المهام", "التقدم"], &[]),
    ("task.get", &["task details", "checklist", "evidence", "تفاصيل المهمة"], &[]),
    ("task.create", &["plan work", "new task", "break down", "مهمة جديدة", "خطة"], &[]),
    ("task.claim", &["next task", "take task", "المهمة التالية"], &[]),
    ("task.submit", &["finish task", "report work", "إنهاء المهمة"], &[]),
    ("automation.list", &["automations", "schedules", "الأتمتة"], &[]),
    ("automation.propose", &["every day", "every week", "when", "automate", "recurring", "أتمتة", "كل أسبوع"], &[]),
    ("agent.list", &["agents", "helpers", "profiles", "المساعدين"], &[]),
    ("agent.propose", &["new agent", "create agent", "make me an agent", "مساعد جديد"], &[]),
    ("skill.load", &["instructions", "how to", "playbook", "مهارة"], &[]),
    ("skill.read", &["reference file", "skill files"], &[]),
    ("skill.propose", &["save as skill", "remember how", "recipe", "احفظ كمهارة"], &[]),
    ("rule.list", &["rules", "policy", "guidelines", "القواعد"], &[]),
    ("rule.propose", &["from now on", "always", "never", "new rule", "قاعدة", "دائما"], &[]),
    ("capability.search", &["find capability", "which tool", "بحث"], &[]),
    ("capability.get", &["capability details", "definition", "تفاصيل"], &[]),
];

fn builtin(id: String, kind: &str, description: String, triggers: &[&str], providers: &[&str], tools: &[&str], side: &str) -> Manifest {
    Manifest { id, kind: kind.into(), version: env!("CARGO_PKG_VERSION").into(), scope: "builtin".into(), owner: "system".into(), description, triggers: triggers.iter().map(|s| s.to_string()).collect(),
        requires: Requires { providers: providers.iter().map(|s| s.to_string()).collect(), tools: tools.iter().map(|s| s.to_string()).collect(), env: vec![] }, side_effects: vec![side.into()], trust: "first_party".into(), ..Default::default() }
}

/// First sentence, kept short: this is what sits in the model's index.
fn short(d: &str) -> String { d.split(". ").next().unwrap_or(d).split_whitespace().take(25).collect::<Vec<_>>().join(" ").trim_end_matches('.').to_string() + "." }

pub fn builtins(core: &Core) -> Vec<Manifest> {
    let mut out: Vec<Manifest> = core.tools.describe().iter().filter(|t| !t["name"].as_str().unwrap_or("").starts_with("mcp.")).map(|t| {
        let name = t["name"].as_str().unwrap_or("");
        let (triggers, providers) = TOOL_META.iter().find(|m| m.0 == name).map(|m| (m.1, m.2)).unwrap_or((&[], &[]));
        builtin(format!("tool.{name}"), "tool", short(t["description"].as_str().unwrap_or(name)), triggers, providers, &[], &t["sideEffect"].as_str().unwrap_or("read").to_lowercase())
    }).collect();
    out.push(builtin("agent.producer".into(), "agent", "The AI Studio chat agent that plans videos and uses tools.".into(), &["chat", "agent", "producer", "المساعد"], &["anthropic"], &["film.script"], "spend"));
    out.push(builtin("automation.film-pipeline".into(), "automation", "Durable pipeline from script to approved, assembled and checked film.".into(), &["film", "pipeline", "render", "فيلم"], &["ffmpeg"], &["film.script"], "write"));
    out.push(builtin("automation.publishing-scheduler".into(), "automation", "Checks the publishing calendar every thirty seconds and processes due posts.".into(), &["schedule", "publish", "calendar", "النشر"], &["publisher"], &["social.schedule"], "publish"));
    out.push(builtin("automation.notifications".into(), "automation", "Tells you about approvals, failures and finished work.".into(), &["notifications", "alerts", "تنبيهات", "إشعارات"], &[], &[], "write"));
    out.push(builtin("automation.engine".into(), "automation", "Starts your automations on schedules and events.".into(), &["automation", "schedule", "trigger", "أتمتة"], &[], &[], "write"));
    out.push(builtin("automation.task-runner".into(), "automation", "Runs ready tool tasks in dependency order under the normal permissions.".into(), &["tasks", "run", "queue", "المهام"], &[], &["task.create"], "write"));
    for h in ai::hooks::HOOKS.iter() {
        let mut m = builtin(format!("hook.{}", h.id), "hook", h.description.into(), &["hook", h.event], &[], &[], "read");
        if h.safety { m.permissions = json!({"locked": true}); }
        out.push(m);
    }
    out.extend(ai::skills::builtin_manifests());
    out.extend(ai::agents::builtins().into_iter().map(|p| builtin(format!("agent.{}", p.name), "agent", p.description.clone(), &[p.name.as_str()], &["anthropic"], &[], "spend")));
    out.push(builtin("mcp.anyrec".into(), "mcp_server", "Offers AnyRec tools to outside agents over standard input and output.".into(), &["mcp", "external agent", "integration"], &[], &[], "read"));
    for (id, what, need, words) in [("anthropic", "Claude language model for scripts and the agent.", "anthropic", "llm claude model"), ("image", "Hosted image generation service you connect.", "image", "pictures images generate"), ("windows-voice", "Offline narration using the voices installed in Windows.", "tts", "voice narration speech tts"), ("ffmpeg", "Video and audio processing engine.", "ffmpeg", "render encode ffmpeg")] {
        out.push(builtin(format!("provider.{id}"), "provider", what.into(), &words.split(' ').collect::<Vec<_>>(), &[need], &[], "read"));
    }
    out
}

pub fn register_builtins(core: &Core) -> Result<(), String> {
    registry::sync_builtins(&core.db, &builtins(core))?;
    ai::skills::sync_folder(&core.db, &skills_dir());
    Ok(())
}
pub fn skills_dir() -> std::path::PathBuf { let d = crate::util::data_dir().join("skills"); let _ = std::fs::create_dir_all(&d); d }

/// Agent tools: listing is read-only; proposing writes a profile that stays off until the user enables it.
pub fn register_agent_tools(core: &Core) {
    core.tools.register(Tool::new("agent.list", "Agent profiles with their tools and limits.", SideEffect::Read, json!({"type": "object"}), |core, _| Ok(json!(ai::agents::list(&core.db)))));
    core.tools.register(Tool::new("agent.propose", "Draft a new agent from what the user described: name, description, instructions, model, effort, tools, max_steps, max_usd. It stays off until the user enables it in Settings > Agents.", SideEffect::Write,
        json!({"type": "object", "required": ["name", "description", "instructions", "tools"], "properties": {"name": {"type": "string"}, "description": {"type": "string"}, "instructions": {"type": "string"}, "model": {"type": "string"}, "effort": {"type": "string"}, "tools": {"type": "array", "items": {"type": "string"}}, "max_steps": {"type": "integer"}, "max_usd": {"type": "number"}}}),
        |core, a| {
            let mut a = a.clone(); if let Some(o) = a.as_object_mut() { o.remove("idempotency_key"); o.remove("enabled"); o.remove("builtin"); }
            let mut p: ai::agents::Profile = serde_json::from_value(a).map_err(|e| format!("invalid agent: {e}"))?;
            if p.model.is_empty() { p.model = "claude-sonnet-5-5".into(); }
            if p.effort.is_empty() { p.effort = "medium".into(); }
            if p.max_steps == 0 { p.max_steps = 8; }
            if p.max_usd <= 0.0 { p.max_usd = 0.5; }
            let name = p.name.clone();
            ai::agents::add(&core.db, "agent", p, &tool_names(core)).map(|_| json!({"name": name, "enabled": false}))
        }));
}
fn tool_names(core: &Core) -> Vec<String> { core.tools.describe().iter().filter_map(|t| t["name"].as_str().map(String::from)).collect() }

#[tauri::command]
pub fn agent_profiles() -> Value { let c = ai::core(); json!({"agents": ai::agents::list(&c.db), "tools": tool_names(c), "models": ai::agent::MODELS}) }
#[tauri::command]
pub fn agent_profile_add(profile: ai::agents::Profile) -> Result<(), String> { let c = ai::core(); ai::agents::add(&c.db, "user", profile, &tool_names(c)) }
#[tauri::command]
pub fn agent_profile_enable(name: String, on: bool) -> Result<(), String> { ai::agents::set_enabled(&ai::core().db, &name, on) }
#[tauri::command]
pub fn agent_profile_remove(name: String) -> Result<(), String> { ai::agents::remove(&ai::core().db, &name) }

/// Skill tools: loading is read-only; proposing writes a quarantined skill the user must enable.
pub fn register_skill_tools(core: &Core) {
    core.tools.register(Tool::new("skill.load", "Load the instructions of an enabled skill by name before doing work it covers.", SideEffect::Read, json!({"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}}}),
        |core, a| ai::skills::load(&core.db, &skills_dir(), a["name"].as_str().unwrap_or(""))));
    core.tools.register(Tool::new("skill.read", "Read one reference file of a loaded skill.", SideEffect::Read, json!({"type": "object", "required": ["name", "path"], "properties": {"name": {"type": "string"}, "path": {"type": "string"}}}),
        |core, a| ai::skills::read_file(&core.db, &skills_dir(), a["name"].as_str().unwrap_or(""), a["path"].as_str().unwrap_or("")).map(|t| json!({"text": t}))));
    core.tools.register(Tool::new("skill.propose", "After a workflow succeeded and the user agreed, save it as a skill. It stays off until the user enables it.", SideEffect::Write,
        json!({"type": "object", "required": ["name", "description", "instructions"], "properties": {"name": {"type": "string"}, "description": {"type": "string"}, "instructions": {"type": "string"}}}),
        |core, a| ai::skills::propose(&core.db, &skills_dir(), a["name"].as_str().unwrap_or(""), a["description"].as_str().unwrap_or(""), a["instructions"].as_str().unwrap_or("")).map(|id| json!({"id": id, "enabled": false}))));
}

#[tauri::command]
pub fn skill_list() -> Value {
    let c = ai::core();
    ai::skills::sync_folder(&c.db, &skills_dir());
    let all = registry::list(&c.db, &snapshot());
    json!({"skills": all.iter().filter(|e| e.manifest.kind == "skill").collect::<Vec<_>>(), "indexTokens": ai::skills::index(&c.db).chars().count() / 4, "folder": skills_dir()})
}
#[tauri::command]
pub fn skill_view(name: String) -> Result<String, String> { ai::skills::view(&skills_dir(), &name) }
/// `path` is the SKILL.md the user picked; its folder is imported.
#[tauri::command]
pub fn skill_import(path: String) -> Result<Value, String> {
    let p = std::path::Path::new(&path);
    if p.file_name().map(|n| n != "SKILL.md").unwrap_or(true) { return Err("choose the SKILL.md file inside the skill's folder".into()); }
    let from = p.parent().ok_or("no folder")?;
    if from.starts_with(skills_dir()) { return Err("that skill is already installed".into()); }
    ai::skills::import(&ai::core().db, &skills_dir(), from)
}
#[tauri::command]
pub fn skill_export(name: String) -> Result<String, String> { ai::skills::export(&skills_dir(), &name, &crate::util::media_dir().join("Skills")).map(|p| p.to_string_lossy().to_string()) }
#[tauri::command]
pub fn skill_remove(name: String) -> Result<(), String> {
    let c = ai::core();
    ai::skills::remove(&c.db, &skills_dir(), &name)?;
    registry::sync_builtins(&c.db, &builtins(c))
}

/// What this PC has. Voice detection starts a PowerShell process, so it is done once per run.
pub fn snapshot() -> Env {
    static VOICES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static FFMPEG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let p = Providers::detect();
    let mut e = Env::default();
    let mut add = |name: &str, on: bool| if on { e.providers.insert(name.to_string()); };
    add("anthropic", secrets::exists("anthropic") || std::env::var("ANTHROPIC_API_KEY").is_ok());
    add("image", p.image.is_some());
    add("video", p.video.is_some());
    add("music", p.music.is_some());
    add("tts", p.tts.is_some() && (secrets::exists("tts") || *VOICES.get_or_init(|| !ai::tts_sapi::installed_voices().is_empty())));
    add("ffmpeg", *FFMPEG.get_or_init(|| crate::util::ffmpeg_cmd().arg("-version").output().map(|o| o.status.success()).unwrap_or(false)));
    e
}

fn brief(e: &registry::Entry) -> Value { json!({"id": e.manifest.id, "description": e.manifest.description, "available": e.available, "status": e.status, "missing": e.missing}) }

/// Read-only discovery for agents. Switching capabilities on or off is only possible from the app's own screens.
pub fn register_tools(core: &Core) {
    core.tools.register(Tool::new("capability.search", "Find capabilities that fit a request. Returns ids, one-line descriptions and what is missing.", SideEffect::Read,
        json!({"type": "object", "required": ["query"], "properties": {"query": {"type": "string"}, "limit": {"type": "integer", "minimum": 1, "maximum": 20}}}),
        |core, a| Ok(json!(registry::search(&registry::list(&core.db, &snapshot()), a["query"].as_str().unwrap_or(""), a["limit"].as_u64().unwrap_or(6) as usize).iter().map(|x| brief(&x.1)).collect::<Vec<_>>()))));
    core.tools.register(Tool::new("capability.get", "The full definition of one capability, including a tool's input schema.", SideEffect::Read,
        json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}}),
        |core, a| {
            let id = a["id"].as_str().unwrap_or("");
            let e = registry::list(&core.db, &snapshot()).into_iter().find(|e| e.manifest.id == id).ok_or("unknown capability")?;
            let schema = id.strip_prefix("tool.").and_then(|n| core.tools.get(n)).map(|t| t.input_schema.clone());
            Ok(json!({"manifest": e.manifest, "status": e.status, "available": e.available, "missing": e.missing, "inputSchema": schema}))
        }));
}

#[tauri::command]
pub async fn cap_list(query: Option<String>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let all = registry::list(&ai::core().db, &snapshot());
        let tokens = registry::index(&all).chars().count() / 4;
        let shown = match query.as_deref().map(str::trim).filter(|q| !q.is_empty()) { Some(q) => registry::search(&all, q, 50).into_iter().map(|x| x.1).collect(), None => all };
        json!({"items": shown, "indexTokens": tokens})
    }).await.map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cap_enable(id: String, on: bool) -> Result<(), String> { registry::set_enabled(&ai::core().db, "user", &id, on) }
#[tauri::command]
pub fn cap_import(path: String) -> Result<Value, String> {
    if !path.to_lowercase().ends_with(".json") { return Err("choose a .json manifest".into()); }
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 64_000 { return Err("the manifest is too large".into()); }
    registry::install(&ai::core().db, "user", &std::fs::read_to_string(&path).map_err(|e| e.to_string())?)
}
#[tauri::command]
pub fn cap_remove(id: String) -> Result<(), String> { registry::uninstall(&ai::core().db, "user", &id) }
#[tauri::command]
pub fn cap_export(id: String) -> Result<String, String> {
    let e = registry::list(&ai::core().db, &Default::default()).into_iter().find(|e| e.manifest.id == id).ok_or("unknown capability")?;
    crate::media::write_text(&format!("{id} manifest.json"), &serde_json::to_string_pretty(&e.manifest).map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_tool_has_a_valid_manifest_and_search_words() {
        let c = Core::in_memory().unwrap();
        crate::ai_tools::register(&c);
        let all = builtins(&c);
        for m in &all { registry::validate(m).unwrap_or_else(|e| panic!("{}: {e}", m.id)); }
        for t in c.tools.describe() { let n = t["name"].as_str().unwrap(); assert!(TOOL_META.iter().any(|m| m.0 == n), "add search words for {n}"); }
        registry::sync_builtins(&c.db, &all).unwrap();
        let index = registry::index(&registry::list(&c.db, &Env::default()));
        assert!(index.chars().count() / 4 < 2100, "the index must stay small: {} tokens", index.chars().count() / 4);
    }

    #[test]
    fn a_disabled_tool_does_not_run_and_the_agent_cannot_enable_it() {
        let c = Core::in_memory().unwrap();
        crate::ai_tools::register(&c);
        registry::sync_builtins(&c.db, &builtins(&c)).unwrap();
        registry::set_enabled(&c.db, "user", "tool.app.info", false).unwrap();
        let r = ai::tools::call(&c, "agent", "app.info", &json!({}), None);
        assert!(matches!(r, ai::tools::CallResult::Denied(ref w) if w.contains("disabled")), "{r:?}");
        assert!(c.tools.describe().iter().all(|t| !["capability.enable", "capability.install", "capability.remove"].contains(&t["name"].as_str().unwrap())));
        registry::set_enabled(&c.db, "user", "tool.app.info", true).unwrap();
        assert!(matches!(ai::tools::call(&c, "agent", "app.info", &json!({}), None), ai::tools::CallResult::Ok(_)));
    }
}
