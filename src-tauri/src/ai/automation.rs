//! Automation engine (A7): a trigger, optional conditions and steps. A firing becomes a task tree, so steps run through the task
//! runner and every tool call passes the normal permissions, approvals, hooks and audit.
//! Triggers: daily, weekly, every N minutes, manual, and the events in `EVENTS`. Times are this PC's local time.
//! Runs missed while the app was closed are skipped, not caught up. NOT built: webhooks, platform and analytics triggers, agent or
//! nested-automation actions, a visual builder, other time zones, cost caps beyond the global ones.
use super::{db::{new_id, now, Db}, tasks::{self, CheckSpec, TaskSpec, Who}};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const MIGRATION: &str = r#"
CREATE TABLE automation(id TEXT PRIMARY KEY, body TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 0, author TEXT NOT NULL,
  next_run INTEGER, failures INTEGER NOT NULL DEFAULT 0, note TEXT, created INTEGER NOT NULL);
CREATE TABLE automation_run(automation TEXT NOT NULL, fkey TEXT NOT NULL, task TEXT NOT NULL, created INTEGER NOT NULL, outcome TEXT, PRIMARY KEY(automation, fkey));
"#;

pub const EVENTS: [(&str, &str); 4] = [("recording.added", "a new file appears in the recordings folder (path, name)"), ("task.failed", "a task fails (title, task)"), ("work.done", "a whole task tree finishes (title, task)"), ("post.failed", "a scheduled post fails (title, platform, error)")];
const FAILURE_LIMIT: i64 = 3;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Trigger { pub kind: String, pub at: String, pub days: Vec<u8>, pub minutes: u32, pub event: String }
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Condition { pub field: String, pub op: String, pub value: Value }
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Step { /// "tool" or "todo"
    pub kind: String, pub title: String, pub tool: String, pub args: Value }
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Spec { pub name: String, pub trigger: Trigger, pub conditions: Vec<Condition>, pub steps: Vec<Step>, pub max_per_day: u32 }

#[derive(Serialize, Clone, Debug)]
pub struct Automation { pub id: String, pub spec: Spec, pub enabled: bool, pub author: String, pub next_run: Option<i64>, pub failures: i64, pub note: Option<String> }

/// Seconds to add to UTC to get local time at that moment.
pub type Offset<'a> = &'a dyn Fn(i64) -> i64;

fn clock(at: &str) -> Option<(i64, i64)> { let (h, m) = at.split_once(':')?; let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?); (h >= 0 && h < 24 && m >= 0 && m < 60).then_some((h, m)) }

/// The first firing time strictly after `after`.
pub fn next_after(t: &Trigger, after: i64, offset: Offset) -> Option<i64> {
    match t.kind.as_str() {
        "every" => Some(after + t.minutes as i64 * 60),
        "daily" | "weekly" => {
            let (h, m) = clock(&t.at)?;
            let today = (after + offset(after)).div_euclid(86400);
            (0..9).filter_map(|d| {
                let day = today + d;
                // 1 January 1970 was a Thursday; 0 is Sunday
                if t.kind == "weekly" && !t.days.contains(&(((day + 4).rem_euclid(7)) as u8)) { return None; }
                let local = day * 86400 + h * 3600 + m * 60;
                let utc = local - offset(local - offset(after));
                (utc > after).then_some(utc)
            }).next()
        }
        _ => None,
    }
}

/// `{{event.name}}` in any text is replaced by that field of the event.
fn fill(v: &Value, event: &Value) -> Value {
    match v {
        Value::String(s) => { let mut out = s.clone(); if let Some(o) = event.as_object() { for (k, x) in o { out = out.replace(&format!("{{{{event.{k}}}}}"), x.as_str().map(String::from).unwrap_or_else(|| x.to_string()).as_str()); } } json!(out) }
        Value::Array(a) => json!(a.iter().map(|x| fill(x, event)).collect::<Vec<_>>()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), fill(x, event))).collect()),
        other => other.clone(),
    }
}

pub fn matches(conditions: &[Condition], event: &Value) -> bool {
    conditions.iter().all(|c| {
        let v = &event[&c.field];
        match c.op.as_str() {
            "eq" => v == &c.value, "ne" => v != &c.value,
            "contains" => v.as_str().zip(c.value.as_str()).is_some_and(|(a, b)| a.to_lowercase().contains(&b.to_lowercase())),
            "gt" => v.as_f64().zip(c.value.as_f64()).is_some_and(|(a, b)| a > b),
            "lt" => v.as_f64().zip(c.value.as_f64()).is_some_and(|(a, b)| a < b),
            _ => false,
        }
    })
}

/// `tool_ok` says whether a tool exists and its input fits.
pub fn validate(s: &Spec, tool_ok: &dyn Fn(&str, &Value) -> Result<(), String>) -> Result<(), String> {
    if !(3..=80).contains(&s.name.trim().chars().count()) { return Err("name the automation (3 to 80 characters)".into()); }
    match s.trigger.kind.as_str() {
        "manual" => {}
        "every" => if !(5..=10_080).contains(&s.trigger.minutes) { return Err("repeat every 5 minutes to 7 days".into()) },
        "daily" | "weekly" => { clock(&s.trigger.at).ok_or("give the time as HH:MM")?; if s.trigger.kind == "weekly" && (s.trigger.days.is_empty() || s.trigger.days.iter().any(|d| *d > 6)) { return Err("choose the days (0 is Sunday)".into()); } }
        "event" => if !EVENTS.iter().any(|e| e.0 == s.trigger.event) { return Err("unknown event".into()) },
        _ => return Err("unknown trigger".into()),
    }
    if s.conditions.len() > 10 || s.conditions.iter().any(|c| !["eq", "ne", "contains", "gt", "lt"].contains(&c.op.as_str()) || c.field.is_empty()) { return Err("a condition needs a field and eq, ne, contains, gt or lt".into()); }
    if !s.conditions.is_empty() && s.trigger.kind != "event" { return Err("conditions apply to event triggers".into()); }
    if s.steps.is_empty() || s.steps.len() > 20 { return Err("give 1 to 20 steps".into()); }
    for (i, st) in s.steps.iter().enumerate() {
        if st.title.trim().is_empty() { return Err(format!("step {}: give it a title", i + 1)); }
        match st.kind.as_str() {
            "todo" => {}
            "tool" => { if st.tool.starts_with("task.") || st.tool.starts_with("automation.") || st.tool.starts_with("agent.") { return Err(format!("step {}: that tool cannot be automated", i + 1)); } let args = if st.args.is_null() { json!({}) } else { st.args.clone() }; tool_ok(&st.tool, &args).map_err(|e| format!("step {}: {e}", i + 1))?; }
            _ => return Err("a step is a tool or a todo".into()),
        }
    }
    if !(1..=200).contains(&s.max_per_day) { return Err("runs per day are 1 to 200".into()); }
    Ok(())
}

fn audit(db: &Db, actor: &str, action: &str, id: &str, why: &str) { let _ = db.with(|c| c.execute("INSERT INTO audit(ts,actor,tool,args_hash,side_effect,decision,reason,cost) VALUES(?1,?2,?3,NULL,'account','allow',?4,0)", rusqlite::params![now(), actor, format!("automation.{action}"), format!("{id} {why}")])); }

pub fn list(db: &Db) -> Vec<Automation> { db.with(|c| { let mut s = c.prepare("SELECT id,body,enabled,author,next_run,failures,note FROM automation ORDER BY created, rowid")?; let r = s.query_map([], |r| Ok(Automation { id: r.get(0)?, spec: serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default(), enabled: r.get(2)?, author: r.get(3)?, next_run: r.get(4)?, failures: r.get(5)?, note: r.get(6)? }))?; r.collect() }).unwrap_or_default() }
pub fn get(db: &Db, id: &str) -> Option<Automation> { list(db).into_iter().find(|a| a.id == id) }

/// Everything starts switched off, whoever wrote it: the user looks at a dry run first.
pub fn add(db: &Db, actor: &str, mut spec: Spec, tool_ok: &dyn Fn(&str, &Value) -> Result<(), String>) -> Result<String, String> {
    if spec.max_per_day == 0 { spec.max_per_day = 10; }
    validate(&spec, tool_ok)?;
    if list(db).len() >= 100 { return Err("too many automations".into()); }
    let id = new_id("auto");
    db.with(|c| c.execute("INSERT INTO automation(id,body,author,created) VALUES(?1,?2,?3,?4)", rusqlite::params![id, serde_json::to_string(&spec).unwrap_or_default(), actor, now()]))?;
    audit(db, actor, "add", &id, &spec.name);
    Ok(id)
}
pub fn set_enabled(db: &Db, id: &str, on: bool, at: i64, offset: Offset) -> Result<(), String> {
    let a = get(db, id).ok_or("unknown automation")?;
    let next = if on { next_after(&a.spec.trigger, at, offset) } else { None };
    db.with(|c| c.execute("UPDATE automation SET enabled=?2, next_run=?3, failures=0, note=NULL WHERE id=?1", rusqlite::params![id, on, next]))?;
    audit(db, "user", if on { "enable" } else { "disable" }, id, "");
    Ok(())
}
pub fn remove(db: &Db, id: &str) -> Result<(), String> { let n = db.with(|c| { c.execute("DELETE FROM automation_run WHERE automation=?1", [id])?; c.execute("DELETE FROM automation WHERE id=?1", [id]) })?; if n == 0 { return Err("unknown automation".into()); } audit(db, "user", "remove", id, ""); Ok(()) }
pub fn runs(db: &Db, id: &str) -> Vec<Value> { db.with(|c| { let mut s = c.prepare("SELECT task,created,outcome FROM automation_run WHERE automation=?1 ORDER BY created DESC, rowid DESC LIMIT 20")?; let r = s.query_map([id], |r| Ok(json!({"task": r.get::<_, String>(0)?, "created": r.get::<_, i64>(1)?, "outcome": r.get::<_, Option<String>>(2)?})))?; r.collect() }).unwrap_or_default() }

fn tree(a: &Automation, event: &Value) -> TaskSpec {
    let children = a.spec.steps.iter().enumerate().map(|(i, s)| {
        let title = fill(&json!(s.title), event).as_str().unwrap_or("step").to_string();
        let needs = if i == 0 { vec![] } else { vec![format!("s{}", i - 1)] };
        if s.kind == "tool" {
            let args = fill(&if s.args.is_null() { json!({}) } else { s.args.clone() }, event);
            TaskSpec { key: format!("s{i}"), title, kind: "tool".into(), needs, input: json!({"tool": s.tool, "args": args}), checks: vec![CheckSpec { text: "The tool succeeded".into(), kind: "auto".into(), validator: Some(json!({"type": "tool_ok"})), required: true }], ..Default::default() }
        } else { TaskSpec { key: format!("s{i}"), title, assignee: "user".into(), needs, checks: vec![CheckSpec { text: "I finished this".into(), kind: "human".into(), validator: None, required: true }], ..Default::default() } }
    }).collect();
    TaskSpec { title: format!("Automation: {}", a.spec.name), kind: "automation".into(), children, ..Default::default() }
}

/// Fire once. `Ok(None)` means it was deliberately not run, with the reason recorded.
pub fn fire(db: &Db, id: &str, fkey: &str, event: &Value, at: i64) -> Result<Option<String>, String> {
    let a = get(db, id).ok_or("unknown automation")?;
    if db.with(|c| c.query_row("SELECT COUNT(*) FROM automation_run WHERE automation=?1 AND fkey=?2", [id, fkey], |r| r.get::<_, i64>(0)))? > 0 { return Ok(None); }
    let skip = |why: &str| { let _ = db.with(|c| c.execute("UPDATE automation SET note=?2 WHERE id=?1", rusqlite::params![id, why])); Ok(None) };
    // one run at a time: a slow or waiting run is not piled upon
    if db.with(|c| c.query_row("SELECT COUNT(*) FROM automation_run WHERE automation=?1 AND outcome IS NULL", [id], |r| r.get::<_, i64>(0)))? > 0 { return skip("skipped: the previous run has not finished"); }
    if db.with(|c| c.query_row("SELECT COUNT(*) FROM automation_run WHERE automation=?1 AND created>?2", rusqlite::params![id, at - 86400], |r| r.get::<_, i64>(0)))? >= a.spec.max_per_day as i64 { return skip("skipped: the daily run limit is reached"); }
    let task = tasks::create(db, Who::System("automation"), "automation", &tree(&a, event), None)?;
    db.with(|c| { c.execute("INSERT INTO automation_run(automation,fkey,task,created) VALUES(?1,?2,?3,?4)", rusqlite::params![id, fkey, task, at])?; c.execute("UPDATE automation SET note=NULL WHERE id=?1", [id]) })?;
    Ok(Some(task))
}

/// Record finished runs; after several failures in a row the automation pauses itself.
pub fn settle(db: &Db) {
    let open: Vec<(String, String, String)> = db.with(|c| { let mut s = c.prepare("SELECT automation,fkey,task FROM automation_run WHERE outcome IS NULL")?; let r = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?; r.collect() }).unwrap_or_default();
    for (id, key, task) in open {
        let status = tasks::get(db, &task).map(|t| t.status);
        let Some(outcome) = (match status.as_deref() { Some("done") => Some("done"), Some("failed") => Some("failed"), Some("cancelled") | None => Some("cancelled"), _ => None }) else { continue };
        let _ = db.with(|c| c.execute("UPDATE automation_run SET outcome=?3 WHERE automation=?1 AND fkey=?2", [&id, &key, outcome]));
        if outcome == "done" { let _ = db.with(|c| c.execute("UPDATE automation SET failures=0 WHERE id=?1", [&id])); }
        if outcome == "failed" {
            let _ = db.with(|c| c.execute("UPDATE automation SET failures=failures+1 WHERE id=?1", [&id]));
            if get(db, &id).is_some_and(|a| a.enabled && a.failures >= FAILURE_LIMIT) { let _ = db.with(|c| c.execute("UPDATE automation SET enabled=0, next_run=NULL, note='paused after 3 failed runs' WHERE id=?1", [&id])); audit(db, "system", "auto-pause", &id, "3 failures"); }
        }
    }
}

// ---- events ----
/// New events since the last call. The first call only remembers where things stand, so old history never fires.
/// Work created by automations is ignored, so one cannot trigger itself or another in a loop.
pub fn poll_events(db: &Db, files: &[(String, i64)], at: i64) -> Vec<(String, String, Value)> {
    let mut out = vec![];
    let last: Option<i64> = db.kv_get("auto:task_event").and_then(|s| s.parse().ok());
    let newest: i64 = db.with(|c| c.query_row("SELECT COALESCE(MAX(id),0) FROM task_event", [], |r| r.get(0))).unwrap_or(0);
    if let Some(from) = last {
        let rows: Vec<(i64, String, String, String, Option<String>)> = db.with(|c| { let mut s = c.prepare("SELECT e.id,t.id,t.title,e.what,t.parent FROM task_event e JOIN task t ON t.id=e.task JOIN task r ON r.id=t.root WHERE e.id>?1 AND e.id<=?2 AND r.origin<>'automation' AND (e.what LIKE 'status failed%' OR e.what LIKE 'status done%') ORDER BY e.id")?; let r = s.query_map([from, newest], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?; r.collect() }).unwrap_or_default();
        for (eid, task, title, what, parent) in rows {
            let data = json!({"task": task, "title": title});
            if what.starts_with("status failed") && parent.is_some() { out.push(("task.failed".to_string(), format!("e{eid}"), data)); }
            else if what.starts_with("status done") && parent.is_none() { out.push(("work.done".to_string(), format!("e{eid}"), data)); }
            else if what.starts_with("status failed") && !db.with(|c| c.query_row("SELECT COUNT(*) FROM task WHERE parent=?1", [&data["task"].as_str().unwrap_or("")], |r| r.get::<_, i64>(0))).is_ok_and(|n| n > 0) { out.push(("task.failed".to_string(), format!("e{eid}"), data)); }
        }
    }
    let _ = db.kv_set("auto:task_event", &newest.to_string());

    let posts: Vec<(String, String, String, Option<String>)> = db.with(|c| { let mut s = c.prepare("SELECT id,title,platform,error FROM post WHERE state='failed'")?; let r = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?; r.collect() }).unwrap_or_default();
    let seen_posts: Option<Vec<String>> = db.kv_get("auto:posts").and_then(|s| serde_json::from_str(&s).ok());
    if let Some(seen) = &seen_posts { for p in posts.iter().filter(|p| !seen.contains(&p.0)) { out.push(("post.failed".into(), p.0.clone(), json!({"title": p.1, "platform": p.2, "error": p.3}))); } }
    let _ = db.kv_set("auto:posts", &json!(posts.iter().map(|p| &p.0).collect::<Vec<_>>()).to_string());

    // a file counts once it has been left alone for ten seconds (it is no longer being written)
    let settled: BTreeMap<&String, i64> = files.iter().filter(|f| at - f.1 >= 10).map(|f| (&f.0, f.1)).collect();
    let seen: Option<Vec<String>> = db.kv_get("auto:files").and_then(|s| serde_json::from_str(&s).ok());
    if let Some(seen) = &seen {
        for path in settled.keys().filter(|p| !seen.contains(p)) { let name = path.rsplit(['/', '\\']).next().unwrap_or(path); out.push(("recording.added".into(), (*path).clone(), json!({"path": path, "name": name}))); }
    }
    // remember everything that exists, but not files still being written (they must still count later)
    let mut remember: Vec<&String> = settled.keys().copied().collect();
    if seen.is_none() { remember = files.iter().map(|f| &f.0).collect(); }
    let _ = db.kv_set("auto:files", &json!(remember).to_string());
    out
}

/// One pass: finished runs, due schedules, then events.
pub fn tick(db: &Db, files: &[(String, i64)], at: i64, offset: Offset) {
    settle(db);
    for a in list(db).into_iter().filter(|a| a.enabled) {
        if let Some(due) = a.next_run.filter(|n| *n <= at) {
            // missed runs are not replayed: fire once for the latest due time only if it is recent
            if at - due <= 600 { let _ = fire(db, &a.id, &format!("t{due}"), &json!({"time": due}), at); }
            else { let _ = db.with(|c| c.execute("UPDATE automation SET note='a run was missed while AnyRec was closed' WHERE id=?1", [&a.id])); }
            let _ = db.with(|c| c.execute("UPDATE automation SET next_run=?2 WHERE id=?1", rusqlite::params![a.id, next_after(&a.spec.trigger, at, offset)]));
        }
    }
    for (name, key, data) in poll_events(db, files, at) {
        for a in list(db).into_iter().filter(|a| a.enabled && a.spec.trigger.kind == "event" && a.spec.trigger.event == name) {
            if matches(&a.spec.conditions, &data) { let _ = fire(db, &a.id, &key, &data, at); }
        }
    }
}

/// Ready-made automations that work with what AnyRec has today.
pub fn templates() -> Vec<Spec> {
    let todo = |t: &str| Step { kind: "todo".into(), title: t.into(), ..Default::default() };
    let tool = |t: &str, name: &str, args: Value| Step { kind: "tool".into(), title: t.into(), tool: name.into(), args };
    let spec = |name: &str, trigger: Trigger, steps: Vec<Step>| Spec { name: name.into(), trigger, conditions: vec![], steps, max_per_day: 10 };
    let on = |e: &str| Trigger { kind: "event".into(), event: e.into(), ..Default::default() };
    vec![
        Spec { conditions: vec![Condition { field: "name".into(), op: "contains".into(), value: json!(".mp4") }], ..spec("Check new recordings for dead air", on("recording.added"), vec![tool("Analyse {{event.name}}", "footage.analyze", json!({"path": "{{event.path}}"})), todo("Review the proposed cuts for {{event.name}}")]) },
        spec("Follow up when a task fails", on("task.failed"), vec![todo("Look into: {{event.title}}")]),
        spec("Weekly publishing review", Trigger { kind: "weekly".into(), days: vec![0], at: "18:00".into(), ..Default::default() }, vec![tool("Read the calendar", "social.list", json!({})), todo("Plan next week's posts")]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    const UTC: fn(i64) -> i64 = |_| 0;
    fn any(_: &str, _: &Value) -> Result<(), String> { Ok(()) }
    fn daily(at: &str) -> Spec { Spec { name: "Daily".into(), trigger: Trigger { kind: "daily".into(), at: at.into(), ..Default::default() }, steps: vec![Step { kind: "todo".into(), title: "do".into(), ..Default::default() }], max_per_day: 10, ..Default::default() } }
    fn on(event: &str, conditions: Vec<Condition>) -> Spec { Spec { name: "On event".into(), trigger: Trigger { kind: "event".into(), event: event.into(), ..Default::default() }, conditions, steps: vec![Step { kind: "tool".into(), title: "Look at {{event.name}}".into(), tool: "x.y".into(), args: json!({"path": "{{event.path}}"}) }], max_per_day: 10 } }
    fn enabled(db: &Db, s: Spec, at: i64) -> String { let id = add(db, "user", s, &any).unwrap(); set_enabled(db, &id, true, at, &UTC).unwrap(); id }
    fn finish(db: &Db, how: &str) { for t in tasks::list(db, None).into_iter().filter(|t| t.parent.is_some() && t.status == "ready") { tasks::claim_one(db, &t.id, "w", now()).unwrap(); if how == "failed" { for _ in 0..3 { let _ = tasks::fail(db, &t.id, "w", "boom"); let _ = tasks::claim_one(db, &t.id, "w", now()); } } else { tasks::submit(db, &t.id, "w", &json!({})).unwrap(); for c in &t.checks { let who = if c.kind == "human" { Who::Person } else { Who::System("v") }; tasks::check(db, &c.id, who, "passed", "ok", "").unwrap(); } tasks::settle(db, &t.id).unwrap(); } } }

    #[test]
    fn schedules_follow_local_time_days_and_clock_changes() {
        let thu_noon = 12 * 3600; // 1 January 1970
        assert_eq!(next_after(&daily("18:00").trigger, thu_noon, &UTC), Some(18 * 3600));
        assert_eq!(next_after(&daily("09:30").trigger, thu_noon, &UTC), Some(86400 + 9 * 3600 + 1800));
        let cairo = |_: i64| 7200;
        assert_eq!(next_after(&daily("18:00").trigger, thu_noon, &cairo), Some(16 * 3600));
        let sunday = Trigger { kind: "weekly".into(), days: vec![0], at: "10:00".into(), ..Default::default() };
        assert_eq!(next_after(&sunday, thu_noon, &UTC), Some(3 * 86400 + 10 * 3600));
        // clocks go forward one hour at the start of day 2: the same wall time is an hour earlier in UTC
        let dst = |t: i64| if t >= 2 * 86400 { 3600 } else { 0 };
        assert_eq!(next_after(&daily("18:00").trigger, 2 * 86400 + 100, &dst), Some(2 * 86400 + 17 * 3600));
        assert_eq!(next_after(&Trigger { kind: "every".into(), minutes: 15, ..Default::default() }, 1000, &UTC), Some(1900));
    }

    #[test]
    fn invalid_automations_are_refused_and_new_ones_start_off() {
        let db = Db::memory().unwrap();
        let bad = |f: &dyn Fn(&mut Spec)| { let mut s = daily("10:00"); f(&mut s); add(&db, "user", s, &any).is_err() };
        assert!(bad(&|s| s.trigger.at = "25:00".into()) && bad(&|s| s.steps.clear()) && bad(&|s| s.trigger.kind = "webhook".into()) && bad(&|s| { s.trigger.kind = "every".into(); s.trigger.minutes = 1 }) && bad(&|s| s.steps[0] = Step { kind: "tool".into(), title: "t".into(), tool: "automation.propose".into(), args: Value::Null }));
        assert!(add(&db, "user", daily("10:00"), &|_, _| Err("unknown tool".into())).is_ok(), "to-do steps need no tool");
        assert!(!list(&db)[0].enabled);
    }

    #[test]
    fn a_due_schedule_fires_once_never_overlaps_and_missed_runs_are_skipped() {
        let db = Db::memory().unwrap();
        let id = enabled(&db, daily("10:00"), 0);
        let due = 10 * 3600;
        tick(&db, &[], due - 60, &UTC); assert!(runs(&db, &id).is_empty());
        tick(&db, &[], due + 5, &UTC); tick(&db, &[], due + 6, &UTC);
        assert_eq!(runs(&db, &id).len(), 1);
        assert_eq!(get(&db, &id).unwrap().next_run, Some(86400 + due));
        tick(&db, &[], 86400 + due + 1, &UTC);
        assert_eq!(runs(&db, &id).len(), 1, "the first run is still open");
        assert!(get(&db, &id).unwrap().note.unwrap().contains("not finished"));
        finish(&db, "done"); tick(&db, &[], 5 * 86400, &UTC);
        assert_eq!(runs(&db, &id)[0]["outcome"], "done");
        assert_eq!(runs(&db, &id).len(), 1);
        assert!(get(&db, &id).unwrap().note.unwrap().contains("missed"));
    }

    #[test]
    fn events_fire_on_new_things_only_with_conditions_and_filled_arguments() {
        let db = Db::memory().unwrap();
        let id = enabled(&db, on("recording.added", vec![Condition { field: "name".into(), op: "contains".into(), value: json!(".MP4") }]), 0);
        tick(&db, &[("C:/v/old.mp4".into(), 0)], 100, &UTC);
        assert!(runs(&db, &id).is_empty(), "what already existed never fires");
        let files = [("C:/v/old.mp4".to_string(), 0), ("C:/v/new.mp4".to_string(), 195), ("C:/v/pic.png".to_string(), 100)];
        tick(&db, &files, 200, &UTC); assert!(runs(&db, &id).is_empty(), "still being written");
        tick(&db, &files, 210, &UTC); tick(&db, &files, 220, &UTC);
        assert_eq!(runs(&db, &id).len(), 1);
        let leaf = tasks::list(&db, None).into_iter().find(|t| t.kind == "tool").unwrap();
        assert_eq!((leaf.title.as_str(), leaf.input["args"]["path"].as_str()), ("Look at new.mp4", Some("C:/v/new.mp4")));
    }

    #[test]
    fn failures_pause_it_and_its_own_work_cannot_trigger_it() {
        let db = Db::memory().unwrap();
        let mut s = on("task.failed", vec![]); s.steps = vec![Step { kind: "todo".into(), title: "follow {{event.title}}".into(), ..Default::default() }];
        let watcher = enabled(&db, s, 0);
        let failing = enabled(&db, daily("10:00"), 0);
        tick(&db, &[], 1, &UTC);
        for n in 0..3 { fire(&db, &failing, &format!("m{n}"), &json!({}), 10 + n).unwrap(); finish(&db, "failed"); tick(&db, &[], 20 + n, &UTC); }
        let f = get(&db, &failing).unwrap();
        assert!(!f.enabled && f.note.unwrap().contains("paused"));
        assert!(runs(&db, &watcher).is_empty(), "failures inside automations do not feed other automations");
        let other = TaskSpec { title: "mine".into(), assignee: "agent:a".into(), checks: vec![CheckSpec { text: "c".into(), kind: "agent".into(), validator: None, required: true }], max_attempts: Some(1), ..Default::default() };
        let t = tasks::create(&db, Who::Person, "user_request", &other, None).unwrap();
        tasks::claim_one(&db, &t, "w", now()).unwrap(); tasks::fail(&db, &t, "w", "no").unwrap();
        tick(&db, &[], 100, &UTC);
        assert_eq!(runs(&db, &watcher).len(), 1);
    }

    #[test]
    fn templates_are_valid() { for t in templates() { validate(&t, &any).unwrap_or_else(|e| panic!("{}: {e}", t.name)); } }
}
