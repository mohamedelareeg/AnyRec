//! Rule tools for agents (propose only) and the commands behind Settings > Rules & hooks and the plugin switches.
use crate::ai::{self, assets::hash_value, hooks, rulefiles, rules::{self, Rule}, tools::Tool, Core, perm::SideEffect};
use serde_json::{json, Value};

pub fn register_tools(core: &Core) {
    core.tools.register(Tool::new("rule.list", "The user's rules, in order of precedence.", SideEffect::Read, json!({"type": "object"}), |core, _| Ok(json!(rules::list(&core.db)))));
    core.tools.register(Tool::new("rule.load", "Read a project rule the user switched on, by name.", SideEffect::Read, json!({"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}}}), |core, a| rulefiles::get(&core.db, a["name"].as_str().unwrap_or("")).map(|r| json!({"name": r.name, "text": r.body}))));
    core.tools.register(Tool::new("rule.propose", "Suggest a lasting rule the user stated. It stays switched off until the user turns it on in Settings > Rules & hooks.", SideEffect::Write,
        json!({"type": "object", "required": ["text"], "properties": {"text": {"type": "string"}, "scope": {"type": "string"}, "applies": {"type": "string"}, "enforcement": {"type": "string", "enum": ["guidance", "check", "block"]}, "spec": {"type": "object"}}}),
        |core, a| {
            let s = |k: &str, d: &str| a[k].as_str().unwrap_or(d).to_string();
            let r = Rule { text: s("text", ""), scope: s("scope", "user"), applies: s("applies", "agent"), enforcement: s("enforcement", "guidance"), spec: a.get("spec").cloned(), ..Default::default() };
            rules::add(&core.db, "agent", r).map(|id| json!({"id": id, "enabled": false, "next": "tell the user to review it in Settings > Rules & hooks"}))
        }));
}

#[tauri::command]
pub fn rules_list() -> Value {
    let db = &ai::core().db;
    json!({"rules": rules::list(db), "problems": rules::lint(db), "digestTokens": rules::digest(db).chars().count() / 4,
        "hooks": hooks::HOOKS.iter().map(|h| json!({"id": format!("hook.{}", h.id), "event": h.event, "safety": h.safety, "description": h.description, "enabled": h.safety || ai::registry::blocked(db, &format!("hook.{}", h.id)).is_none()})).collect::<Vec<_>>()})
}
#[tauri::command]
pub fn rule_add(rule: Rule) -> Result<String, String> { rules::add(&ai::core().db, "user", rule) }
#[tauri::command]
pub fn rule_update(id: String, rule: Rule) -> Result<(), String> { rules::update(&ai::core().db, &id, rule) }
#[tauri::command]
pub fn rulefiles_list() -> Value { let db = &ai::core().db; json!({"root": ai::workspace::root(db).map(|p| p.to_string_lossy().to_string()), "files": rulefiles::list(db)}) }
#[tauri::command]
pub fn rulefile_read(path: String) -> Result<String, String> { rulefiles::read(&ai::core().db, &path) }
#[tauri::command]
pub fn rulefile_save(path: String, text: String) -> Result<(), String> { rulefiles::save(&ai::core().db, &path, &text) }
#[tauri::command]
pub fn rulefile_enable(path: String, on: bool, text: String) -> Result<(), String> { rulefiles::enable(&ai::core().db, &path, on, &text) }
#[tauri::command]
pub fn rulefile_delete(path: String) -> Result<(), String> { trash::delete(rulefiles::file_of(&ai::core().db, &path)?).map_err(|e| format!("could not move it to the Recycle Bin: {e}")) }
#[tauri::command]
pub fn rule_enable(id: String, on: bool) -> Result<(), String> { rules::set_enabled(&ai::core().db, &id, on) }
#[tauri::command]
pub fn rule_remove(id: String) -> Result<(), String> { rules::remove(&ai::core().db, &id) }
#[tauri::command]
pub fn rules_import(path: String) -> Result<usize, String> {
    if !path.to_lowercase().ends_with(".md") { return Err("choose a .md file".into()); }
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 64_000 { return Err("the file is too large".into()); }
    rules::import_markdown(&ai::core().db, &std::fs::read_to_string(&path).map_err(|e| e.to_string())?)
}
#[tauri::command]
pub fn rules_export() -> Result<String, String> { crate::media::write_text("AGENTS.md", &rules::export_markdown(&ai::core().db)) }

// ---- plugins: nothing runs until the user switches it on, and a changed file switches itself off ----
fn key(name: &str) -> String { format!("plugin:{name}") }
/// (name, content, enabled for exactly this content, was enabled for other content)
pub fn plugin_state(core: &Core, files: &[(String, String)]) -> Vec<Value> {
    files.iter().map(|(name, code)| {
        let saved = core.db.kv_get(&key(name)).filter(|s| !s.is_empty());
        let enabled = saved.as_deref() == Some(hash_value(&json!(code)).as_str());
        json!({"name": name, "enabled": enabled, "changed": saved.is_some() && !enabled, "code": if enabled { Value::String(code.clone()) } else { Value::Null }})
    }).collect()
}
pub fn plugin_switch(core: &Core, name: &str, code: &str, on: bool) -> Result<(), String> {
    core.db.kv_set(&key(name), &if on { hash_value(&json!(code)) } else { String::new() })?;
    let _ = core.db.with(|c| c.execute("INSERT INTO audit(ts,actor,tool,args_hash,side_effect,decision,reason,cost) VALUES(?1,'user',?2,?3,'account','allow',?4,0)", rusqlite::params![ai::db::now(), if on { "plugin.enable" } else { "plugin.disable" }, hash_value(&json!(code)), name]));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{perm::Mode, tools::{call, CallResult}};

    #[test]
    fn plugins_are_off_until_enabled_and_turn_off_when_changed() {
        let c = Core::in_memory().unwrap();
        let v1 = vec![("a.js".to_string(), "one".to_string())];
        let s = plugin_state(&c, &v1);
        assert!(s[0]["enabled"] == false && s[0]["code"].is_null(), "code is not even handed to the window");
        plugin_switch(&c, "a.js", "one", true).unwrap();
        assert_eq!(plugin_state(&c, &v1)[0]["code"], "one");
        let changed = plugin_state(&c, &[("a.js".into(), "two".into())]);
        assert!(changed[0]["enabled"] == false && changed[0]["changed"] == true && changed[0]["code"].is_null());
        plugin_switch(&c, "a.js", "one", false).unwrap();
        assert!(plugin_state(&c, &v1)[0]["enabled"] == false);
    }

    #[test]
    fn an_agent_can_only_propose_rules() {
        let c = Core::in_memory().unwrap();
        let mut p = c.policy(); p.mode = Mode::Autonomous; c.set_policy(p).unwrap();
        register_tools(&c);
        let r = call(&c, "agent", "rule.propose", &json!({"text": "Always end captions with our tag"}), None);
        assert!(matches!(r, CallResult::Ok(ref v) if v["enabled"] == false), "{r:?}");
        assert!(!rules::list(&c.db)[0].enabled);
        assert!(c.tools.describe().iter().all(|t| !["rule.enable", "rule.remove"].contains(&t["name"].as_str().unwrap())));
    }
}
