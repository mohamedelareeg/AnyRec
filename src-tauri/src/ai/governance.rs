//! Self-change governance (A23): every change an agent proposes to how AnyRec behaves is listed with who made it, what the user did
//! with it, and a way to switch it off. The limits on agents are enforced by what exists: there is no tool that changes permissions,
//! budgets, hooks, the audit log or approvals, and tests keep it that way.
//! NOT built: automatic evaluation of a change, monitoring and automatic rollback.
use super::{agents, automation, db::{now, Db}, ledger, registry, rules, Core};
use serde_json::{json, Value};

/// The pieces of the app that act without being asked.
pub const AUTONOMY: [&str; 3] = ["automation.engine", "automation.task-runner", "automation.publishing-scheduler"];

/// No tool offered to agents may contain these: they are the controls on the agents themselves.
pub const FORBIDDEN_TOOLS: [&str; 12] = ["policy", "approve", "estop", "hook.", ".enable", ".disable", ".remove", ".uninstall", "audit", "budget", "secret", "autonomy"];

/// (kind, id, what it is called now, "on" | "off" | "removed")
fn current(db: &Db, kind: &str, id: &str) -> (String, &'static str) {
    let state = |on: bool| if on { "on" } else { "off" };
    match kind {
        "rule" => rules::list(db).into_iter().find(|r| r.id == id).map(|r| (r.text, state(r.enabled))),
        "agent" => agents::get(db, id).map(|a| (a.name, state(a.enabled))),
        "automation" => automation::get(db, id).map(|a| (a.spec.name, state(a.enabled))),
        "skill" => registry::source_and_signature(db, id).map(|_| (id.trim_start_matches("skill.").to_string(), state(registry::blocked(db, id).is_none()))),
        _ => None,
    }.unwrap_or_else(|| (id.to_string(), "removed"))
}

/// Changes proposed by anyone but the user, newest first, with their present state.
pub fn changes(db: &Db, since: i64) -> Vec<Value> {
    let rows: Vec<(i64, String, String, String)> = db.with(|c| { let mut s = c.prepare("SELECT ts,actor,tool,COALESCE(reason,'') FROM audit WHERE ts>=?1 AND actor NOT IN ('user','system','hook') AND tool IN ('rule.propose','agent.propose','automation.add','capability.install','rule.add') ORDER BY id DESC LIMIT 100")?; let r = s.query_map([since], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?; r.collect() }).unwrap_or_default();
    rows.into_iter().filter_map(|(ts, actor, tool, reason)| {
        let first = reason.split([' ', ':']).next().unwrap_or("").to_string();
        let kind = match tool.as_str() { "rule.propose" | "rule.add" => "rule", "agent.propose" => "agent", "automation.add" => "automation", _ if first.starts_with("skill.") => "skill", _ => return None };
        let (title, state) = current(db, kind, &first);
        Some(json!({"ts": ts, "by": actor, "kind": kind, "id": first, "title": title, "state": state}))
    }).collect()
}

/// Switch a proposed change off again. Nothing is deleted.
pub fn undo(db: &Db, kind: &str, id: &str) -> Result<(), String> {
    match kind {
        "rule" => rules::set_enabled(db, id, false),
        "agent" => agents::set_enabled(db, id, false),
        "automation" => automation::set_enabled(db, id, false, now(), &|_| 0),
        "skill" if id.starts_with("skill.") => registry::set_enabled(db, "user", id, false),
        _ => Err("unknown kind of change".into()),
    }
}

pub fn paused(db: &Db) -> bool { AUTONOMY.iter().all(|a| registry::blocked(db, a).is_some()) }
/// One switch for everything that runs on its own. Chats and your own clicks keep working.
pub fn pause(db: &Db, on: bool) -> Result<(), String> { for a in AUTONOMY { if registry::source_and_signature(db, a).is_some() { registry::set_enabled(db, "user", a, !on)?; } } Ok(()) }

/// What ran without a click since `since`, from the audit log and the ledger.
pub fn activity(core: &Core, since: i64) -> Value {
    let db = &core.db;
    let by: Vec<Value> = db.with(|c| { let mut s = c.prepare("SELECT actor, SUM(decision IN ('allow','allow_approved')), SUM(decision='ask'), SUM(decision='deny'), SUM(decision='error') FROM audit WHERE ts>=?1 AND actor NOT IN ('user','system','hook') AND tool NOT LIKE 'capability.%' GROUP BY actor ORDER BY actor")?; let r = s.query_map([since], |r| Ok(json!({"actor": r.get::<_, String>(0)?, "ran": r.get::<_, i64>(1)?, "asked": r.get::<_, i64>(2)?, "refused": r.get::<_, i64>(3)?, "failed": r.get::<_, i64>(4)?})))?; r.collect() }).unwrap_or_default();
    let recent: Vec<Value> = db.with(|c| { let mut s = c.prepare("SELECT ts,actor,tool,decision,COALESCE(reason,'') FROM audit WHERE ts>=?1 AND actor NOT IN ('user','system') AND side_effect IS NOT NULL AND side_effect<>'read' ORDER BY id DESC LIMIT 25")?; let r = s.query_map([since], |r| Ok(json!({"ts": r.get::<_, i64>(0)?, "actor": r.get::<_, String>(1)?, "tool": r.get::<_, String>(2)?, "decision": r.get::<_, String>(3)?, "reason": r.get::<_, String>(4)?})))?; r.collect() }).unwrap_or_default();
    let usd: f64 = db.with(|c| c.query_row("SELECT COALESCE(SUM(usd),0) FROM cost WHERE ts>=?1", [since], |r| r.get(0))).unwrap_or(0.0);
    let s = ledger::spent(db, None);
    json!({"byActor": by, "actions": recent, "spentUsd": usd, "today": s.day, "paused": paused(db)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposals_are_listed_with_their_author_and_state_and_can_be_switched_off() {
        let db = Db::memory().unwrap();
        let r = rules::Rule { text: "Always say hello".into(), scope: "user".into(), applies: "agent".into(), enforcement: "guidance".into(), ..Default::default() };
        let id = rules::add(&db, "agent", r.clone()).unwrap();
        rules::add(&db, "user", rules::Rule { text: "Mine, not listed".into(), ..r }).unwrap();
        let l = changes(&db, 0);
        assert_eq!(l.len(), 1, "{l:?}"); assert_eq!((l[0]["by"].as_str(), l[0]["state"].as_str(), l[0]["title"].as_str()), (Some("agent"), Some("off"), Some("Always say hello")));
        rules::set_enabled(&db, &id, true).unwrap();
        assert_eq!(changes(&db, 0)[0]["state"], "on");
        undo(&db, "rule", &id).unwrap(); assert_eq!(changes(&db, 0)[0]["state"], "off");
        rules::remove(&db, &id).unwrap(); assert_eq!(changes(&db, 0)[0]["state"], "removed");
        assert!(undo(&db, "policy", "x").is_err());
        assert!(changes(&db, now() + 100).is_empty());
    }

    #[test]
    fn the_pause_switch_covers_every_self_running_part() {
        let db = Db::memory().unwrap();
        let m: Vec<registry::Manifest> = AUTONOMY.iter().map(|id| registry::Manifest { id: id.to_string(), kind: "automation".into(), version: "1.0.0".into(), scope: "builtin".into(), description: "a".into(), ..Default::default() }).collect();
        registry::sync_builtins(&db, &m).unwrap();
        assert!(!paused(&db)); pause(&db, true).unwrap(); assert!(paused(&db));
        assert!(AUTONOMY.iter().all(|a| registry::require(&db, a).is_err()));
        pause(&db, false).unwrap(); assert!(!paused(&db));
    }

    #[test]
    fn no_agent_tool_can_touch_the_controls_on_agents() {
        let c = Core::in_memory().unwrap();
        crate::ai_tools::register(&c);
        for t in c.tools.describe() {
            let n = t["name"].as_str().unwrap();
            assert!(!FORBIDDEN_TOOLS.iter().any(|f| n.contains(f)), "tool '{n}' looks like it controls the agents themselves");
        }
        // and there is no way for a tool call to grant its own approval
        let before = c.policy();
        let r = crate::ai::tools::call(&c, "agent", "ai.approve", &json!({"id": "x"}), None);
        assert!(matches!(r, crate::ai::tools::CallResult::Error(_)));
        assert_eq!(format!("{:?}", c.policy()), format!("{before:?}"));
    }
}
