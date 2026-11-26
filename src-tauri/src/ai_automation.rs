//! Automations inside the app: local time, the recordings folder, dry runs, agent drafts and the Settings commands.
use crate::ai::{self, automation::{self, Spec}, db::now, perm::{self, Decision, SideEffect}, tools::{self, Tool}, Core};
use serde_json::{json, Value};

/// This PC's offset from UTC at a given moment, daylight saving included.
#[cfg(windows)]
pub fn local_offset(utc: i64) -> i64 {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime}};
    let ticks = (utc + 11_644_473_600).max(0) as u64 * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut u, mut l, mut back) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
    unsafe {
        if FileTimeToSystemTime(&ft, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_err() || SystemTimeToFileTime(&l, &mut back).is_err() { return 0; }
    }
    (((back.dwHighDateTime as u64) << 32 | back.dwLowDateTime as u64) / 10_000_000) as i64 - 11_644_473_600 - utc
}
#[cfg(not(windows))]
pub fn local_offset(_: i64) -> i64 { 0 }

fn recordings() -> Vec<(String, i64)> {
    std::fs::read_dir(crate::util::media_dir()).into_iter().flatten().flatten().filter_map(|e| {
        let m = e.metadata().ok()?;
        if !m.is_file() { return None; }
        Some((e.path().to_string_lossy().to_string(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64))
    }).collect()
}

/// Called by the task runner before it executes ready work.
pub fn tick(core: &Core) {
    if core.stopped() || ai::registry::blocked(&core.db, "automation.engine").is_some() { return; }
    automation::tick(&core.db, &recordings(), now(), &local_offset);
}

fn tool_ok(core: &Core) -> impl Fn(&str, &Value) -> Result<(), String> + '_ { move |name, args| { let t = core.tools.get(name).ok_or(format!("there is no tool '{name}'"))?; tools::validate(&t.input_schema, args, "args") } }

/// What would happen, without doing it: next times and, per step, whether the current permissions would run, ask or refuse it.
pub fn dry_run(core: &Core, id: &str) -> Result<Value, String> {
    let a = automation::get(&core.db, id).ok_or("unknown automation")?;
    let policy = core.policy();
    let steps: Vec<Value> = a.spec.steps.iter().map(|s| {
        if s.kind != "tool" { return json!({"title": s.title, "outcome": "waits for you"}); }
        let Some(t) = core.tools.get(&s.tool) else { return json!({"title": s.title, "tool": s.tool, "outcome": "would fail: the tool is not available"}) };
        let off = ai::registry::blocked(&core.db, &format!("tool.{}", s.tool)).is_some();
        let outcome = if off { "would be refused: the tool is switched off".to_string() } else { match perm::decide(&policy, t.side_effect, 0.0, Default::default(), None, core.stopped()) { Decision::Allow => "runs by itself".into(), Decision::Ask(_) => "asks for your approval".into(), Decision::Deny(why) => format!("would be refused: {why}") } };
        json!({"title": s.title, "tool": s.tool, "kind": format!("{:?}", t.side_effect).to_lowercase(), "outcome": outcome, "args": s.args})
    }).collect();
    let mut next = vec![]; let mut at = now();
    for _ in 0..3 { match automation::next_after(&a.spec.trigger, at, &local_offset) { Some(n) => { next.push(n); at = n; } None => break } }
    let when = match a.spec.trigger.kind.as_str() { "event" => automation::EVENTS.iter().find(|e| e.0 == a.spec.trigger.event).map(|e| format!("when {}", e.1)).unwrap_or_default(), "manual" => "only when you press Run now".into(), _ => String::new() };
    let cost = a.spec.steps.iter().filter(|s| s.kind == "tool").any(|s| core.tools.get(&s.tool).is_some_and(|t| t.side_effect == SideEffect::Spend));
    Ok(json!({"next": next, "when": when, "steps": steps, "spends": cost, "maxPerDay": a.spec.max_per_day}))
}

pub fn register_tools(core: &Core) {
    core.tools.register(Tool::new("automation.list", "Automations with their triggers, steps and state, and the available events.", SideEffect::Read, json!({"type": "object"}),
        |core, _| Ok(json!({"automations": automation::list(&core.db), "events": automation::EVENTS.iter().map(|e| json!({"event": e.0, "fires": e.1})).collect::<Vec<_>>()}))));
    core.tools.register(Tool::new("automation.propose", "Draft an automation from what the user described: name, trigger {kind: daily|weekly|every|event|manual, at, days, minutes, event}, conditions, steps [{kind: tool|todo, title, tool, args}]. Use {{event.field}} in steps. It stays off until the user reviews its dry run and enables it.", SideEffect::Write,
        json!({"type": "object", "required": ["name", "trigger", "steps"], "properties": {"name": {"type": "string"}, "trigger": {"type": "object"}, "conditions": {"type": "array", "items": {"type": "object"}}, "steps": {"type": "array", "items": {"type": "object"}}, "max_per_day": {"type": "integer"}}}),
        |core, a| {
            let mut a = a.clone(); if let Some(o) = a.as_object_mut() { o.remove("idempotency_key"); }
            let spec: Spec = serde_json::from_value(a).map_err(|e| format!("invalid automation: {e}"))?;
            let id = automation::add(&core.db, "agent", spec, &tool_ok(core))?;
            Ok(json!({"id": id, "enabled": false, "dryRun": dry_run(core, &id)?}))
        }));
}

#[tauri::command]
pub fn auto_list() -> Value { let c = ai::core(); json!({"automations": automation::list(&c.db).iter().map(|a| { let mut v = json!(a); v["runs"] = json!(automation::runs(&c.db, &a.id)); v }).collect::<Vec<_>>(), "templates": automation::templates(), "events": automation::EVENTS.iter().map(|e| e.0).collect::<Vec<_>>(), "tools": c.tools.describe().iter().filter_map(|t| t["name"].as_str().map(String::from)).filter(|n| !n.starts_with("task.") && !n.starts_with("automation.") && !n.starts_with("agent.")).collect::<Vec<_>>()}) }
#[tauri::command]
pub fn auto_add(spec: Spec) -> Result<String, String> { let c = ai::core(); automation::add(&c.db, "user", spec, &tool_ok(c)) }
#[tauri::command]
pub fn auto_enable(id: String, on: bool) -> Result<(), String> { automation::set_enabled(&ai::core().db, &id, on, now(), &local_offset) }
#[tauri::command]
pub fn auto_remove(id: String) -> Result<(), String> { automation::remove(&ai::core().db, &id) }
#[tauri::command]
pub fn auto_dry_run(id: String) -> Result<Value, String> { dry_run(ai::core(), &id) }
#[tauri::command]
pub fn auto_run_now(id: String) -> Result<String, String> {
    let c = ai::core();
    if c.stopped() { return Err("the emergency stop is active".into()); }
    ai::registry::require(&c.db, "automation.engine")?;
    let a = automation::get(&c.db, &id).ok_or("unknown automation")?;
    if a.spec.trigger.kind == "event" { return Err("this one needs its event; use the dry run to preview it".into()); }
    automation::settle(&c.db);
    automation::fire(&c.db, &id, &ai::db::new_id("manual"), &json!({"time": now()}), now())?.ok_or_else(|| automation::get(&c.db, &id).and_then(|a| a.note).unwrap_or("not run".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::perm::Mode;

    #[test]
    fn local_time_is_within_a_day_of_utc() { let o = local_offset(1_800_000_000); assert!(o.abs() <= 14 * 3600 && o % 900 == 0, "{o}"); }

    #[test]
    fn agent_drafts_stay_off_and_the_dry_run_tells_what_permissions_would_do() {
        let c = Core::in_memory().unwrap();
        crate::ai_tools::register(&c);
        let mut p = c.policy(); p.mode = Mode::Autonomous; c.set_policy(p).unwrap();
        let bad = tools::call(&c, "agent", "automation.propose", &json!({"name": "Bad one", "trigger": {"kind": "manual"}, "steps": [{"kind": "tool", "title": "t", "tool": "nope.tool"}]}), None);
        assert!(matches!(bad, tools::CallResult::Error(ref e) if e.contains("no tool")), "{bad:?}");
        let r = tools::call(&c, "agent", "automation.propose", &json!({"name": "Nightly clean", "trigger": {"kind": "daily", "at": "23:00"}, "steps": [{"kind": "tool", "title": "list", "tool": "media.list"}, {"kind": "tool", "title": "delete", "tool": "media.delete", "args": {"ids": []}}, {"kind": "todo", "title": "look"}]}), None);
        let v = match r { tools::CallResult::Ok(v) => v, x => panic!("{x:?}") };
        assert_eq!(v["enabled"], false);
        let s = v["dryRun"]["steps"].as_array().unwrap();
        assert_eq!(s[0]["outcome"], "runs by itself");
        assert_eq!(s[1]["outcome"], "asks for your approval", "deleting asks even in autonomous mode");
        assert_eq!(s[2]["outcome"], "waits for you");
        assert_eq!(v["dryRun"]["next"].as_array().unwrap().len(), 3);
        assert!(crate::ai::tasks::list(&c.db, None).is_empty(), "a dry run does nothing");
        assert!(c.tools.describe().iter().all(|t| !["automation.enable", "automation.run"].contains(&t["name"].as_str().unwrap())));
    }
}
