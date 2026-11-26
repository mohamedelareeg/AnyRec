//! World model (A14): what is running, what needs the user and what is at risk, read from the app's own records by code.
//! Nothing here asks a model and nothing is estimated; what AnyRec does not know (platform accounts, analytics) is said to be unknown.
use super::{agents, automation, ledger, notify, packs, perm, registry, social, tasks, Core};
use serde_json::{json, Value};

const DIGEST_CHARS: usize = 1200; // about 300 tokens

fn short(s: &str, n: usize) -> String { let t: String = s.replace(['\n', '\r'], " ").chars().take(n).collect(); if t.len() < s.len() { format!("{t}…") } else { t } }

/// `projects` are the Studio projects (id, name, clips); `env` is what this PC has.
pub fn snapshot(core: &Core, projects: &[Value], env: &registry::Env, at: i64) -> Value {
    let db = &core.db;
    let all = tasks::list(db, None);
    let leaf = |status: &str| all.iter().filter(|t| t.leaf && t.status == status).map(|t| json!({"id": t.id, "title": t.title, "why": t.error})).collect::<Vec<_>>();
    let approvals: Vec<Value> = db.with(|c| { let mut s = c.prepare("SELECT id,action,created FROM approval WHERE status='pending' AND created>?1 ORDER BY created DESC LIMIT 20")?; let r = s.query_map([at - 7 * 86400], |r| Ok(json!({"id": r.get::<_, String>(0)?, "action": r.get::<_, String>(1)?, "since": r.get::<_, i64>(2)?})))?; r.collect() }).unwrap_or_default();
    let films: Vec<Value> = db.with(|c| { let mut s = c.prepare("SELECT id,state,error,updated FROM run WHERE state IN ('running','pending','waiting_approval') OR (state='failed' AND updated>?1) ORDER BY updated DESC LIMIT 10")?; let r = s.query_map([at - 86400], |r| Ok(json!({"id": r.get::<_, String>(0)?, "state": r.get::<_, String>(1)?, "error": r.get::<_, Option<String>>(2)?})))?; r.collect() }).unwrap_or_default();
    let caps = registry::list(db, env);
    let unavailable: Vec<Value> = caps.iter().filter(|e| e.status == "enabled" && !e.available && ["agent", "automation", "provider"].contains(&e.manifest.kind.as_str())).map(|e| json!({"id": e.manifest.id, "needs": e.missing.iter().map(|m| m["need"].clone()).collect::<Vec<_>>(), "fix": e.missing.first().map(|m| m["fix"].clone())})).collect();
    let review = caps.iter().filter(|e| e.status == "quarantined").count();
    let autos = automation::list(db);
    let troubled: Vec<Value> = autos.iter().filter(|a| a.note.is_some()).map(|a| json!({"name": a.spec.name, "note": a.note})).collect();
    let policy = core.policy();
    let spent = ledger::spent(db, None);
    let posts = social::list(db);
    let upcoming: Vec<Value> = posts.iter().filter(|p| p.state == "scheduled" && p.scheduled >= at).take(3).map(|p| json!({"title": p.title, "platform": p.platform, "at": p.scheduled})).collect();
    let finished: Vec<String> = all.iter().filter(|t| t.parent.is_none() && t.status == "done").rev().take(5).map(|t| t.title.clone()).collect();
    let near = |used: f64, cap: f64| cap > 0.0 && used >= cap * 0.8;
    let mut risks = vec![];
    if core.stopped() { risks.push("the emergency stop is on".to_string()); }
    if near(spent.day, policy.caps.per_day_usd) { risks.push(format!("today's spend ${:.2} is near the ${:.2} cap", spent.day, policy.caps.per_day_usd)); }
    if near(spent.month, policy.caps.per_month_usd) { risks.push(format!("this month's spend ${:.2} is near the ${:.2} cap", spent.month, policy.caps.per_month_usd)); }
    for a in &troubled { risks.push(format!("automation \"{}\": {}", short(a["name"].as_str().unwrap_or(""), 40), a["note"].as_str().unwrap_or(""))); }
    for p in posts.iter().filter(|p| p.state == "failed").take(3) { risks.push(format!("post \"{}\" failed", short(&p.title, 40))); }
    json!({
        "at": at,
        "mode": policy.mode, "stopped": core.stopped(),
        "needsYou": {"approvals": approvals, "tasksWaiting": leaf("waiting_approval"), "yourSteps": all.iter().filter(|t| t.leaf && t.status == "ready" && t.assignee == "user").map(|t| json!({"id": t.id, "title": t.title})).collect::<Vec<_>>(), "toReview": review},
        "work": {"running": leaf("in_progress"), "queued": leaf("ready").len(), "blocked": leaf("blocked").len(), "failed": leaf("failed"), "films": films, "finishedRecently": finished},
        "risks": risks,
        "capabilities": {"unavailable": unavailable, "agentsOn": agents::list(db).iter().filter(|a| a.enabled).count(), "automationsOn": autos.iter().filter(|a| a.enabled).count(), "packs": packs::list(db).len()},
        "spend": {"today": spent.day, "month": spent.month, "caps": policy.caps},
        "publishing": {"connectedAccounts": "none (no publisher is supported yet)", "upcoming": upcoming},
        "analytics": "not available: no platform data is fetched",
        "projects": projects.iter().take(10).collect::<Vec<_>>(),
        "unread": notify::unread(db),
        "autonomy": match policy.mode { perm::Mode::Assistant => "read only", perm::Mode::Approval => "asks before every action", perm::Mode::Supervised => "runs pre-approved kinds, asks for the rest", perm::Mode::Autonomous => "runs within limits" },
    })
}

/// The few lines a model is given so it does not guess about the state of the app.
pub fn digest(w: &Value) -> String {
    let count = |v: &Value| v.as_array().map(|a| a.len()).unwrap_or(0);
    let names = |v: &Value, n: usize| v.as_array().into_iter().flatten().take(n).filter_map(|x| x["title"].as_str().or(x["action"].as_str())).map(|s| short(s, 50)).collect::<Vec<_>>().join("; ");
    let mut lines = vec![format!("Mode: {}{}.", w["autonomy"].as_str().unwrap_or(""), if w["stopped"] == true { " (EMERGENCY STOP ON)" } else { "" })];
    let (a, t, s) = (&w["needsYou"]["approvals"], &w["needsYou"]["tasksWaiting"], &w["needsYou"]["yourSteps"]);
    if count(a) + count(t) + count(s) > 0 { lines.push(format!("Waiting for the user: {} approval(s), {} task(s) to approve, {} step(s) of their own. {}", count(a), count(t), count(s), names(if count(a) > 0 { a } else { s }, 2))); }
    let work = &w["work"];
    if count(&work["running"]) > 0 || work["queued"].as_u64().unwrap_or(0) > 0 { lines.push(format!("Work: {} running, {} queued. {}", count(&work["running"]), work["queued"], names(&work["running"], 2))); }
    if count(&work["failed"]) > 0 { lines.push(format!("Failed tasks: {}. {}", count(&work["failed"]), names(&work["failed"], 3))); }
    if count(&work["films"]) > 0 { lines.push(format!("Films in progress or failed today: {}.", count(&work["films"]))); }
    for r in w["risks"].as_array().into_iter().flatten().take(4) { lines.push(format!("Risk: {}.", r.as_str().unwrap_or(""))); }
    let missing: Vec<&str> = w["capabilities"]["unavailable"].as_array().into_iter().flatten().filter_map(|x| x["id"].as_str()).filter(|i| i.starts_with("provider.")).collect();
    if !missing.is_empty() { lines.push(format!("Not connected: {}.", missing.join(", "))); }
    lines.push(format!("Spent today ${:.2}, this month ${:.2}.", w["spend"]["today"].as_f64().unwrap_or(0.0), w["spend"]["month"].as_f64().unwrap_or(0.0)));
    super::hooks::redact(&lines.join("\n")).0.chars().take(DIGEST_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::tasks::{CheckSpec, TaskSpec, Who};

    fn todo(title: &str) -> TaskSpec { TaskSpec { title: title.into(), assignee: "user".into(), checks: vec![CheckSpec { text: "c".into(), kind: "human".into(), validator: None, required: true }], ..Default::default() } }

    #[test]
    fn the_snapshot_reports_real_records_and_the_digest_stays_small() {
        let c = Core::in_memory().unwrap();
        let w = snapshot(&c, &[], &Default::default(), 1_000_000);
        assert!(digest(&w).contains("read only") && !digest(&w).contains("Waiting"));
        for i in 0..60 { tasks::create(&c.db, Who::Person, "x", &todo(&format!("A rather long to-do title number {i} that goes on and on")), None).unwrap(); }
        c.set_stopped(true).unwrap();
        let w = snapshot(&c, &[json!({"name": "p"})], &Default::default(), 1_000_000);
        assert_eq!(w["needsYou"]["yourSteps"].as_array().unwrap().len(), 60);
        assert_eq!(w["projects"].as_array().unwrap().len(), 1);
        let d = digest(&w);
        assert!(d.contains("EMERGENCY STOP") && d.contains("60 step(s)") && d.chars().count() <= DIGEST_CHARS, "{d}");
        c.set_stopped(false).unwrap();
    }

    #[test]
    fn secrets_in_titles_do_not_reach_the_digest() {
        let c = Core::in_memory().unwrap();
        let key = format!("sk-ant-{}", "Ab1".repeat(12));
        tasks::create(&c.db, Who::Person, "x", &todo(&format!("rotate {key}")), None).unwrap();
        let d = digest(&snapshot(&c, &[], &Default::default(), 10));
        assert!(!d.contains(&key) && d.contains("rotate"), "{d}");
    }
}
