//! Task system (A24-A27): a tree of tasks with dependencies, checklists with evidence, leases and derived progress.
//! Rules that are enforced here rather than asked of a model:
//!  - a task is `done` only when every required checklist item passed (with evidence) or was waived by a person with a reason;
//!  - automatic items are only set by code, human items only by a person;
//!  - work is held by a lease, and an expired lease returns the task to the queue;
//!  - progress is computed, never reported.
//! Not built: ETA from history, resource classes and fairness, calendar / board / timeline views.
use super::db::{new_id, now, Db};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub const MIGRATION: &str = r#"
CREATE TABLE task(
  id TEXT PRIMARY KEY, root TEXT NOT NULL, parent TEXT, title TEXT NOT NULL, kind TEXT NOT NULL, origin TEXT NOT NULL,
  assignee TEXT NOT NULL, status TEXT NOT NULL, priority INTEGER NOT NULL DEFAULT 2, acceptance TEXT NOT NULL DEFAULT '[]',
  input TEXT NOT NULL DEFAULT '{}', output TEXT, checkpoint TEXT, weight REAL NOT NULL DEFAULT 1,
  attempts INTEGER NOT NULL DEFAULT 0, max_attempts INTEGER NOT NULL DEFAULT 3, epoch INTEGER NOT NULL DEFAULT 0,
  holder TEXT, lease_until INTEGER, approval TEXT, error TEXT, ref TEXT, created INTEGER NOT NULL, updated INTEGER NOT NULL);
CREATE INDEX task_root ON task(root);
CREATE INDEX task_status ON task(status);
CREATE UNIQUE INDEX task_ref ON task(ref) WHERE ref IS NOT NULL;
CREATE TABLE task_dep(task TEXT NOT NULL, needs TEXT NOT NULL, PRIMARY KEY(task, needs));
CREATE TABLE task_check(
  id TEXT PRIMARY KEY, task TEXT NOT NULL, text TEXT NOT NULL, kind TEXT NOT NULL, validator TEXT, required INTEGER NOT NULL DEFAULT 1,
  status TEXT NOT NULL DEFAULT 'pending', evidence TEXT, by TEXT, at INTEGER, note TEXT);
CREATE INDEX task_check_task ON task_check(task);
CREATE TABLE task_event(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, task TEXT NOT NULL, actor TEXT NOT NULL, what TEXT NOT NULL);
CREATE TRIGGER task_event_no_update BEFORE UPDATE ON task_event BEGIN SELECT RAISE(ABORT, 'task history is append-only'); END;
CREATE TRIGGER task_event_no_delete BEFORE DELETE ON task_event BEGIN SELECT RAISE(ABORT, 'task history is append-only'); END;
"#;

#[derive(Deserialize, Clone, Debug)]
pub struct CheckSpec { pub text: String, #[serde(default = "agent")] pub kind: String, #[serde(default)] pub validator: Option<Value>, #[serde(default = "yes")] pub required: bool }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct TaskSpec {
    /// Name used by `needs` inside the same tree.
    pub key: String, pub title: String, pub kind: String, pub assignee: String, pub priority: Option<i64>,
    pub acceptance: Vec<String>, pub input: Value, pub needs: Vec<String>, pub checks: Vec<CheckSpec>, pub children: Vec<TaskSpec>,
    pub weight: Option<f64>, pub max_attempts: Option<i64>,
}
fn agent() -> String { "agent".into() }
fn yes() -> bool { true }

#[derive(Serialize, Clone, Debug)]
pub struct Check { pub id: String, pub text: String, pub kind: String, pub validator: Option<Value>, pub required: bool, pub status: String, pub evidence: Option<String>, pub by: Option<String>, pub note: Option<String> }
#[derive(Serialize, Clone, Debug)]
pub struct Task {
    pub id: String, pub root: String, pub parent: Option<String>, pub title: String, pub kind: String, pub origin: String, pub assignee: String,
    pub status: String, pub priority: i64, pub acceptance: Value, pub input: Value, pub output: Option<Value>, pub checkpoint: Option<Value>,
    pub weight: f64, pub attempts: i64, pub max_attempts: i64, pub holder: Option<String>, pub lease_until: Option<i64>, pub approval: Option<String>,
    pub error: Option<String>, pub reference: Option<String>, /// Goes up each time the work must really be done again.
    pub epoch: i64, pub needs: Vec<String>, pub checks: Vec<Check>, pub progress: u8, pub leaf: bool,
}

/// Who is acting. Models and automations are never `Person`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Who<'a> { Person, Agent(&'a str), System(&'a str) }
impl Who<'_> { pub fn name(&self) -> String { match self { Who::Person => "user".into(), Who::Agent(n) => format!("agent:{n}"), Who::System(n) => format!("system:{n}") } } }

const TERMINAL: [&str; 3] = ["done", "cancelled", "skipped"];

fn event(c: &Connection, task: &str, actor: &str, what: &str) -> rusqlite::Result<()> { c.execute("INSERT INTO task_event(ts,task,actor,what) VALUES(?1,?2,?3,?4)", params![now(), task, actor, what]).map(|_| ()) }
fn set_status(c: &Connection, id: &str, status: &str, actor: &str, why: &str) -> rusqlite::Result<()> {
    let n = c.execute("UPDATE task SET status=?2, updated=?3 WHERE id=?1 AND status<>?2", params![id, status, now()])?;
    if n > 0 { event(c, id, actor, &if why.is_empty() { format!("status {status}") } else { format!("status {status}: {why}") })?; }
    Ok(())
}

fn flatten<'a>(t: &'a TaskSpec, parent: Option<usize>, out: &mut Vec<(&'a TaskSpec, Option<usize>)>) { let me = out.len(); out.push((t, parent)); for c in &t.children { flatten(c, Some(me), out); } }

/// Check a tree before anything is written: titles, check kinds, a definition of done on every leaf, known references and no cycles.
fn validate(all: &[(&TaskSpec, Option<usize>)]) -> Result<Vec<Vec<usize>>, String> {
    if all.len() > 300 { return Err("a task tree can hold at most 300 tasks".into()); }
    let mut keys = HashMap::new();
    for (i, (t, _)) in all.iter().enumerate() {
        if t.title.trim().is_empty() { return Err("every task needs a title".into()); }
        if !t.key.is_empty() && keys.insert(t.key.as_str(), i).is_some() { return Err(format!("the key '{}' is used twice", t.key)); }
        if t.children.is_empty() && !t.checks.iter().any(|c| c.required) { return Err(format!("'{}' needs at least one required checklist item (its definition of done)", t.title)); }
        for c in &t.checks { if !["auto", "agent", "human"].contains(&c.kind.as_str()) { return Err(format!("unknown check kind '{}'", c.kind)); } if c.kind == "auto" && c.validator.is_none() { return Err(format!("the automatic check '{}' has no validator", c.text)); } }
    }
    let mut needs = vec![vec![]; all.len()];
    for (i, (t, _)) in all.iter().enumerate() { for n in &t.needs { needs[i].push(*keys.get(n.as_str()).ok_or(format!("'{}' needs unknown task '{n}'", t.title))?); } }
    // a parent finishes when its children do, so "child needs its parent" is a cycle as well
    let mut edges = needs.clone();
    for (i, (_, p)) in all.iter().enumerate() { if let Some(p) = p { edges[*p].push(i); } }
    fn visit(i: usize, e: &[Vec<usize>], state: &mut [u8]) -> bool { if state[i] == 1 { return false; } if state[i] == 2 { return true; } state[i] = 1; for &n in &e[i] { if !visit(n, e, state) { return false; } } state[i] = 2; true }
    let mut state = vec![0u8; all.len()];
    for i in 0..all.len() { if !visit(i, &edges, &mut state) { return Err("the dependencies form a cycle".into()); } }
    Ok(needs)
}

/// Create a whole tree at once. With a `reference`, creating the same tree again returns the first one.
pub fn create(db: &Db, who: Who, origin: &str, spec: &TaskSpec, reference: Option<&str>) -> Result<String, String> {
    if let Some(r) = reference { if let Some(id) = by_reference(db, r) { return Ok(id); } }
    let mut all = vec![]; flatten(spec, None, &mut all);
    let needs = validate(&all)?;
    if matches!(who, Who::Agent(_)) && all.iter().any(|(t, _)| t.assignee.starts_with("system:") && t.kind != "tool") { return Err("only the app may create system tasks".into()); }
    let ids: Vec<String> = all.iter().map(|_| new_id("task")).collect();
    db.with(|c| {
        let tx = c.unchecked_transaction()?;
        for (i, (t, p)) in all.iter().enumerate() {
            let assignee = if t.assignee.is_empty() { if t.kind == "tool" { "system:tools".into() } else { "unassigned".into() } } else { t.assignee.clone() };
            let input = if t.input.is_null() { json!({}) } else { t.input.clone() };
            tx.execute("INSERT INTO task(id,root,parent,title,kind,origin,assignee,status,priority,acceptance,input,weight,max_attempts,ref,created,updated) VALUES(?1,?2,?3,?4,?5,?6,?7,'blocked',?8,?9,?10,?11,?12,?13,?14,?14)",
                params![ids[i], ids[0], p.map(|p| ids[p].clone()), t.title.trim(), if t.kind.is_empty() { "general" } else { t.kind.as_str() }, origin, assignee, t.priority.unwrap_or(2).clamp(0, 3), json!(t.acceptance).to_string(), input.to_string(), t.weight.unwrap_or(1.0).max(0.01), t.max_attempts.unwrap_or(3).clamp(1, 10), if i == 0 { reference } else { None }, now()])?;
            for k in &t.checks { tx.execute("INSERT INTO task_check(id,task,text,kind,validator,required) VALUES(?1,?2,?3,?4,?5,?6)", params![new_id("chk"), ids[i], k.text, k.kind, k.validator.as_ref().map(|v| v.to_string()), k.required])?; }
            event(&tx, &ids[i], &who.name(), "created")?;
        }
        for (i, n) in needs.iter().enumerate() { for &d in n { tx.execute("INSERT OR IGNORE INTO task_dep(task,needs) VALUES(?1,?2)", params![ids[i], ids[d]])?; } }
        tx.commit()
    })?;
    refresh(db)?;
    Ok(ids[0].clone())
}

pub fn by_reference(db: &Db, r: &str) -> Option<String> { db.with(|c| c.query_row("SELECT id FROM task WHERE ref=?1", [r], |x| x.get(0))).ok() }

/// Recompute what follows from the facts: blocked/ready leaves (a parent's dependencies apply to its children) and parent statuses.
pub fn refresh(db: &Db) -> Result<(), String> {
    db.with(|c| {
        for _ in 0..12 {
            let before = c.total_changes();
            let mut s = c.prepare("SELECT id,parent,status FROM task")?;
            let rows: Vec<(String, Option<String>, String)> = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
            let status: HashMap<&str, &str> = rows.iter().map(|r| (r.0.as_str(), r.2.as_str())).collect();
            let parent: HashMap<&str, &str> = rows.iter().filter_map(|r| r.1.as_deref().map(|p| (r.0.as_str(), p))).collect();
            let mut kids: HashMap<&str, Vec<&str>> = HashMap::new();
            for r in &rows { if let Some(p) = &r.1 { kids.entry(p.as_str()).or_default().push(r.2.as_str()); } }
            let mut d = c.prepare("SELECT task,needs FROM task_dep")?;
            let mut deps: HashMap<String, Vec<String>> = HashMap::new();
            for x in d.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? { let (t, n) = x?; deps.entry(t).or_default().push(n); }
            for (id, _, st) in &rows {
                if let Some(k) = kids.get(id.as_str()) {
                    if *st == "cancelled" || *st == "paused" { continue; }
                    let all = |f: &dyn Fn(&str) -> bool| k.iter().all(|s| f(s));
                    let any = |x: &str| k.iter().any(|s| *s == x);
                    let new = if all(&|s| s == "done" || s == "skipped") { "done" } else if all(&|s| TERMINAL.contains(&s)) { "cancelled" } else if any("failed") { "failed" } else if any("waiting_approval") { "waiting_approval" } else if any("waiting_input") { "waiting_input" } else if any("in_progress") || any("verifying") || any("done") { "in_progress" } else if any("ready") { "ready" } else { "blocked" };
                    set_status(c, id, new, "system:tasks", "")?;
                } else if st == "blocked" || st == "ready" {
                    let mut at = Some(id.as_str()); let mut open = true;
                    while let Some(t) = at {
                        open &= deps.get(t).map_or(true, |n| n.iter().all(|n| matches!(status.get(n.as_str()), Some(&"done") | Some(&"skipped"))));
                        at = parent.get(t).copied();
                        open &= at.map_or(true, |p| !matches!(status.get(p), Some(&"paused") | Some(&"cancelled")));
                    }
                    set_status(c, id, if open { "ready" } else { "blocked" }, "system:tasks", "")?;
                }
            }
            if c.total_changes() == before { break; }
        }
        Ok(())
    })
}

/// All tasks of one tree (or every tree), with checks and computed progress.
pub fn list(db: &Db, root: Option<&str>) -> Vec<Task> {
    let mut tasks: Vec<Task> = db.with(|c| {
        let mut s = c.prepare("SELECT id,root,parent,title,kind,origin,assignee,status,priority,acceptance,input,output,checkpoint,weight,attempts,max_attempts,holder,lease_until,approval,error,ref,epoch FROM task WHERE ?1 IS NULL OR root=?1 ORDER BY created, rowid")?;
        let r = s.query_map([root], |r| { let j = |s: Option<String>| s.and_then(|s| serde_json::from_str::<Value>(&s).ok()); Ok(Task { id: r.get(0)?, root: r.get(1)?, parent: r.get(2)?, title: r.get(3)?, kind: r.get(4)?, origin: r.get(5)?, assignee: r.get(6)?, status: r.get(7)?, priority: r.get(8)?, acceptance: j(r.get(9)?).unwrap_or(json!([])), input: j(r.get(10)?).unwrap_or(json!({})), output: j(r.get(11)?), checkpoint: j(r.get(12)?), weight: r.get(13)?, attempts: r.get(14)?, max_attempts: r.get(15)?, holder: r.get(16)?, lease_until: r.get(17)?, approval: r.get(18)?, error: r.get(19)?, reference: r.get(20)?, epoch: r.get(21)?, needs: vec![], checks: vec![], progress: 0, leaf: true }) })?;
        r.collect()
    }).unwrap_or_default();
    let ids: HashMap<String, usize> = tasks.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
    let _ = db.with(|c| {
        let mut s = c.prepare("SELECT id,task,text,kind,validator,required,status,evidence,by,note FROM task_check ORDER BY rowid")?;
        for x in s.query_map([], |r| Ok((r.get::<_, String>(1)?, Check { id: r.get(0)?, text: r.get(2)?, kind: r.get(3)?, validator: r.get::<_, Option<String>>(4)?.and_then(|v| serde_json::from_str(&v).ok()), required: r.get(5)?, status: r.get(6)?, evidence: r.get(7)?, by: r.get(8)?, note: r.get(9)? })))? { let (t, k) = x?; if let Some(&i) = ids.get(&t) { tasks[i].checks.push(k); } }
        let mut d = c.prepare("SELECT task,needs FROM task_dep")?;
        for x in d.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? { let (t, n) = x?; if let Some(&i) = ids.get(&t) { tasks[i].needs.push(n); } }
        Ok(())
    });
    let mut kids: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..tasks.len() { if let Some(&p) = tasks[i].parent.as_ref().and_then(|p| ids.get(p)) { kids.entry(p).or_default().push(i); } }
    // children are created after their parents, so a reverse pass sees every child first
    for i in (0..tasks.len()).rev() {
        if let Some(k) = kids.get(&i) {
            let (mut w, mut v) = (0.0, 0.0);
            for &c in k { let cw = tasks[c].weight; w += cw; v += cw * tasks[c].progress as f64; }
            tasks[i].leaf = false; tasks[i].weight = w; tasks[i].progress = (v / w).floor() as u8;
        } else {
            let t = &tasks[i];
            let required: Vec<&Check> = t.checks.iter().filter(|c| c.required).collect();
            let met = required.iter().filter(|c| c.status == "passed" || c.status == "waived").count();
            tasks[i].progress = if t.status == "done" || t.status == "skipped" { 100 } else if required.is_empty() { 0 } else { (met * 99 / required.len()) as u8 };
        }
    }
    tasks
}
pub fn get(db: &Db, id: &str) -> Option<Task> { let root: String = db.with(|c| c.query_row("SELECT root FROM task WHERE id=?1", [id], |r| r.get(0))).ok()?; list(db, Some(&root)).into_iter().find(|t| t.id == id) }
pub fn history(db: &Db, id: &str) -> Vec<Value> { db.with(|c| { let mut s = c.prepare("SELECT ts,actor,what FROM task_event WHERE task=?1 ORDER BY id")?; let r = s.query_map([id], |r| Ok(json!({"ts": r.get::<_, i64>(0)?, "actor": r.get::<_, String>(1)?, "what": r.get::<_, String>(2)?})))?; r.collect() }).unwrap_or_default() }

/// Return tasks whose holder stopped reporting to the queue (or fail them when they are out of attempts).
pub fn reap(db: &Db, at: i64) -> Result<usize, String> {
    let n = db.with(|c| {
        let mut s = c.prepare("SELECT id,attempts,max_attempts FROM task WHERE status='in_progress' AND lease_until IS NOT NULL AND lease_until<?1")?;
        let rows: Vec<(String, i64, i64)> = s.query_map([at], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        for (id, a, max) in &rows {
            c.execute("UPDATE task SET holder=NULL, lease_until=NULL, error=?2 WHERE id=?1", params![id, "the worker stopped reporting"])?;
            set_status(c, id, if a >= max { "failed" } else { "ready" }, "system:tasks", "lease expired")?;
        }
        Ok(rows.len())
    })?;
    refresh(db)?;
    Ok(n)
}

/// Take the most urgent ready task for this assignee. Atomic: two workers never get the same task.
pub fn claim(db: &Db, holder: &str, assignees: &[&str], lease_secs: i64, at: i64) -> Option<Task> {
    reap(db, at).ok()?;
    let marks = assignees.iter().map(|a| format!("'{}'", a.replace('\'', "''"))).collect::<Vec<_>>().join(",");
    let id: Option<String> = db.with(|c| c.query_row(&format!("UPDATE task SET status='in_progress', holder=?1, lease_until=?2, attempts=attempts+1, error=NULL, updated=?3 WHERE id=(SELECT id FROM task t WHERE status='ready' AND assignee IN ({marks}) AND NOT EXISTS(SELECT 1 FROM task k WHERE k.parent=t.id) ORDER BY priority, created, rowid LIMIT 1) AND status='ready' RETURNING id"), params![holder, at + lease_secs, at], |r| r.get(0)).optional()).ok()?;
    let id = id?;
    let _ = db.with(|c| event(c, &id, holder, "claimed"));
    let _ = refresh(db);
    get(db, &id)
}

/// Take one particular ready task (a person ticking off their own to-do).
pub fn claim_one(db: &Db, id: &str, holder: &str, at: i64) -> Result<(), String> {
    let n = db.with(|c| c.execute("UPDATE task SET status='in_progress', holder=?2, lease_until=?3, attempts=attempts+1 WHERE id=?1 AND status='ready'", params![id, holder, at + 600]))?;
    if n == 1 { Ok(()) } else { Err("this task is not ready".into()) }
}

fn held(c: &Connection, id: &str, holder: &str) -> rusqlite::Result<bool> { c.query_row("SELECT COUNT(*) FROM task WHERE id=?1 AND holder=?2 AND status='in_progress'", [id, holder], |r| r.get::<_, i64>(0)).map(|n| n == 1) }
fn require_held(db: &Db, id: &str, holder: &str) -> Result<(), String> { if db.with(|c| held(c, id, holder))? { Ok(()) } else { Err("you no longer hold this task".into()) } }

pub fn heartbeat(db: &Db, id: &str, holder: &str, lease_secs: i64, at: i64) -> Result<(), String> { require_held(db, id, holder)?; db.with(|c| c.execute("UPDATE task SET lease_until=?2 WHERE id=?1", params![id, at + lease_secs]).map(|_| ())) }
pub fn checkpoint(db: &Db, id: &str, holder: &str, data: &Value) -> Result<(), String> { require_held(db, id, holder)?; db.with(|c| c.execute("UPDATE task SET checkpoint=?2, updated=?3 WHERE id=?1", params![id, data.to_string(), now()]).map(|_| ())) }

/// Record the result of one checklist item.
pub fn check(db: &Db, check_id: &str, who: Who, status: &str, evidence: &str, note: &str) -> Result<String, String> {
    let (task, kind, required): (String, String, bool) = db.with(|c| c.query_row("SELECT task,kind,required FROM task_check WHERE id=?1", [check_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))))?;
    if !["passed", "failed", "waived", "pending"].contains(&status) { return Err("unknown check status".into()); }
    match (kind.as_str(), who) {
        ("auto", Who::System(_)) => {}
        ("auto", Who::Person) if status == "waived" => {}
        ("auto", _) => return Err("automatic checks are set by the app only".into()),
        ("human", Who::Person) => {}
        ("human", _) => return Err("only a person can complete this check".into()),
        _ => {}
    }
    if status == "waived" { if who != Who::Person { return Err("only a person can waive a check".into()); } if required && note.trim().is_empty() { return Err("say why this required check is waived".into()); } }
    if status == "passed" && evidence.trim().is_empty() { return Err("a passed check needs evidence".into()); }
    let state: String = db.with(|c| c.query_row("SELECT status FROM task WHERE id=?1", [&task], |r| r.get(0)))?;
    if TERMINAL.contains(&state.as_str()) { return Err(format!("this task is already {state}")); }
    db.with(|c| { c.execute("UPDATE task_check SET status=?2, evidence=?3, by=?4, at=?5, note=?6 WHERE id=?1", params![check_id, status, evidence, who.name(), now(), note])?; event(c, &task, &who.name(), &format!("check {status}: {check_id}")) })?;
    Ok(task)
}

/// Decide what a submitted task becomes. Automatic checks must have been run by the caller first.
pub fn settle(db: &Db, id: &str) -> Result<String, String> {
    let t = get(db, id).ok_or("unknown task")?;
    if !["in_progress", "verifying", "waiting_approval", "waiting_input", "failed"].contains(&t.status.as_str()) { return Ok(t.status); }
    let required: Vec<&Check> = t.checks.iter().filter(|c| c.required).collect();
    let (next, why) = if required.iter().all(|c| c.status == "passed" || c.status == "waived") { ("done", String::new()) }
        else if let Some(f) = required.iter().find(|c| c.status == "failed") { (if t.attempts < t.max_attempts { "ready" } else { "failed" }, format!("check failed: {}", f.text)) }
        else if required.iter().any(|c| c.kind == "human" && c.status == "pending") && required.iter().all(|c| c.kind == "human" || c.status != "pending") { ("waiting_approval", "waiting for a person".into()) }
        else { ("verifying", "checks are still open".into()) };
    db.with(|c| {
        c.execute("UPDATE task SET holder=NULL, lease_until=NULL, error=?2 WHERE id=?1", params![id, if next == "done" || next == "verifying" { None } else { Some(why.clone()) }])?;
        // a retry starts with a clean checklist for anything that failed
        if next == "ready" { c.execute("UPDATE task SET epoch=epoch+1 WHERE id=?1", [id])?; c.execute("UPDATE task_check SET status='pending', evidence=NULL, by=NULL WHERE task=?1 AND status='failed'", [id])?; }
        set_status(c, id, next, "system:tasks", &why)
    })?;
    refresh(db)?;
    Ok(next.into())
}

/// The worker says it is finished. This never means `done` by itself.
pub fn submit(db: &Db, id: &str, holder: &str, output: &Value) -> Result<(), String> {
    require_held(db, id, holder)?;
    db.with(|c| { c.execute("UPDATE task SET output=?2 WHERE id=?1", params![id, output.to_string()])?; set_status(c, id, "verifying", holder, "") })
}

pub fn fail(db: &Db, id: &str, holder: &str, why: &str) -> Result<(), String> {
    require_held(db, id, holder)?;
    db.with(|c| {
        let (a, max): (i64, i64) = c.query_row("SELECT attempts,max_attempts FROM task WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        c.execute("UPDATE task SET holder=NULL, lease_until=NULL, error=?2 WHERE id=?1", params![id, why])?;
        set_status(c, id, if a < max { "ready" } else { "failed" }, holder, why)
    })?;
    refresh(db)
}

/// Park a held task until a person decides.
pub fn wait_approval(db: &Db, id: &str, holder: &str, approval: &str, why: &str) -> Result<(), String> {
    require_held(db, id, holder)?;
    db.with(|c| { c.execute("UPDATE task SET holder=NULL, lease_until=NULL, approval=?2, error=?3, attempts=attempts-1 WHERE id=?1", params![id, approval, why])?; set_status(c, id, "waiting_approval", holder, why) })?;
    refresh(db)
}
pub fn resume_approved(db: &Db, id: &str) -> Result<(), String> { db.with(|c| set_status(c, id, "ready", "system:tasks", "approved"))?; refresh(db) }
pub fn reject(db: &Db, id: &str, why: &str) -> Result<(), String> { db.with(|c| { c.execute("UPDATE task SET error=?2, approval=NULL WHERE id=?1", params![id, why])?; set_status(c, id, "failed", "user", why) })?; refresh(db) }

/// The ids of a task and everything under it.
fn branch(db: &Db, id: &str) -> Result<Vec<String>, String> {
    let t = get(db, id).ok_or("unknown task")?;
    let all = list(db, Some(&t.root));
    let mut inside: HashSet<String> = [id.to_string()].into();
    for x in &all { if x.parent.as_ref().is_some_and(|p| inside.contains(p)) { inside.insert(x.id.clone()); } }
    Ok(all.into_iter().filter(|x| inside.contains(&x.id)).map(|x| x.id).collect())
}

/// Pause, resume, cancel or retry a whole branch. Only a person (through the app) calls this.
pub fn control(db: &Db, id: &str, action: &str) -> Result<usize, String> {
    let ids = branch(db, id)?;
    let n = db.with(|c| {
        let mut n = 0;
        for t in &ids {
            let st: String = c.query_row("SELECT status FROM task WHERE id=?1", [t], |r| r.get(0))?;
            let next = match action {
                "pause" if !TERMINAL.contains(&st.as_str()) => "paused",
                "resume" if st == "paused" => "blocked",
                "cancel" if !TERMINAL.contains(&st.as_str()) => "cancelled",
                "retry" if st == "failed" || st == "cancelled" => "blocked",
                _ => continue,
            };
            c.execute("UPDATE task SET holder=NULL, lease_until=NULL WHERE id=?1", [t])?;
            if action == "retry" { c.execute("UPDATE task SET attempts=0, error=NULL, approval=NULL, epoch=epoch+1 WHERE id=?1", [t])?; c.execute("UPDATE task_check SET status='pending', evidence=NULL, by=NULL, note=NULL WHERE task=?1", [t])?; }
            set_status(c, t, next, "user", action)?; n += 1;
        }
        Ok(n)
    })?;
    if !["pause", "resume", "cancel", "retry"].contains(&action) { return Err("unknown action".into()); }
    refresh(db)?;
    Ok(n)
}

/// An input changed: this task and everything that depends on it must be done again; unrelated finished work stays.
pub fn mark_stale(db: &Db, id: &str, why: &str) -> Result<Vec<String>, String> {
    let t = get(db, id).ok_or("unknown task")?;
    let all = list(db, Some(&t.root));
    let mut stale: HashSet<String> = branch(db, id)?.into_iter().collect();
    loop {
        let before = stale.len();
        for x in &all { if x.needs.iter().any(|n| stale.contains(n)) || x.parent.as_ref().is_some_and(|p| stale.contains(p) && all.iter().any(|y| y.id == *p && y.needs.iter().any(|n| stale.contains(n)))) { for i in branch(db, &x.id)? { stale.insert(i); } } }
        // finishing a task's parent also satisfies whoever depends on the parent
        for x in &all { if stale.contains(&x.id) { if let Some(p) = &x.parent { if all.iter().any(|y| y.needs.contains(p)) { for y in all.iter().filter(|y| y.needs.contains(p)) { stale.insert(y.id.clone()); } } } } }
        if stale.len() == before { break; }
    }
    let leaves: Vec<String> = all.iter().filter(|x| x.leaf && stale.contains(&x.id)).map(|x| x.id.clone()).collect();
    db.with(|c| {
        for l in &leaves { c.execute("UPDATE task SET epoch=epoch+1, attempts=0, output=NULL, holder=NULL, lease_until=NULL, approval=NULL WHERE id=?1", [l])?; c.execute("UPDATE task_check SET status='pending', evidence=NULL, by=NULL, note=NULL WHERE task=?1", [l])?; set_status(c, l, "blocked", "system:tasks", why)?; }
        Ok(())
    })?;
    refresh(db)?;
    Ok(leaves)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn leaf(key: &str, needs: &[&str]) -> TaskSpec { TaskSpec { key: key.into(), title: key.into(), assignee: "agent:a".into(), needs: needs.iter().map(|s| s.to_string()).collect(), checks: vec![CheckSpec { text: "done".into(), kind: "agent".into(), validator: None, required: true }], ..Default::default() } }
    fn tree(children: Vec<TaskSpec>) -> TaskSpec { TaskSpec { title: "root".into(), children, ..Default::default() } }
    fn st(db: &Db, root: &str) -> HashMap<String, String> { list(db, Some(root)).into_iter().map(|t| (t.title, t.status)).collect() }
    fn finish(db: &Db, who: &str) -> String {
        let t = claim(db, who, &["agent:a"], 60, now()).expect("something to claim");
        submit(db, &t.id, who, &json!({})).unwrap();
        check(db, &t.checks[0].id, Who::Agent(who), "passed", "seen it", "").unwrap();
        settle(db, &t.id).unwrap(); t.title
    }

    #[test]
    fn dependencies_gate_work_and_parents_and_progress_are_derived() {
        let db = Db::memory().unwrap();
        let root = create(&db, Who::Person, "user_request", &tree(vec![leaf("script", &[]), leaf("voice", &["script"]), leaf("music", &["script"]), leaf("mix", &["voice", "music"])]), None).unwrap();
        let s = st(&db, &root);
        assert_eq!((s["script"].as_str(), s["voice"].as_str(), s["mix"].as_str(), s["root"].as_str()), ("ready", "blocked", "blocked", "ready"));
        assert_eq!(finish(&db, "w"), "script");
        let s = st(&db, &root);
        assert_eq!((s["voice"].as_str(), s["music"].as_str(), s["root"].as_str()), ("ready", "ready", "in_progress"));
        assert_eq!(get(&db, &root).unwrap().progress, 25);
        finish(&db, "w"); finish(&db, "w"); finish(&db, "w");
        let r = get(&db, &root).unwrap(); assert_eq!((r.status.as_str(), r.progress), ("done", 100));
        assert!(history(&db, &root).len() >= 2);
        assert!(db.with(|c| c.execute("DELETE FROM task_event", [])).is_err());
    }

    #[test]
    fn bad_trees_are_refused_and_references_are_idempotent() {
        let db = Db::memory().unwrap();
        let no = |t: TaskSpec| create(&db, Who::Person, "x", &t, None).unwrap_err();
        assert!(no(tree(vec![leaf("a", &["b"]), leaf("b", &["a"])])).contains("cycle"));
        assert!(no(tree(vec![leaf("a", &["ghost"])])).contains("unknown"));
        let mut no_dod = leaf("a", &[]); no_dod.checks.clear(); assert!(no(tree(vec![no_dod])).contains("definition of done"));
        let mut p = tree(vec![leaf("a", &["p"])]); p.key = "p".into(); assert!(no(p).contains("cycle"));
        assert!(list(&db, None).is_empty(), "nothing is written for a refused tree");
        let a = create(&db, Who::Person, "x", &tree(vec![leaf("a", &[])]), Some("film:1")).unwrap();
        assert_eq!(create(&db, Who::Person, "x", &tree(vec![leaf("a", &[])]), Some("film:1")).unwrap(), a);
    }

    #[test]
    fn done_needs_evidence_and_agents_cannot_pass_human_or_auto_checks_or_waive() {
        let db = Db::memory().unwrap();
        let mut t = leaf("publish", &[]);
        t.checks = vec![CheckSpec { text: "file".into(), kind: "auto".into(), validator: Some(json!({"type": "file_exists"})), required: true }, CheckSpec { text: "approved".into(), kind: "human".into(), validator: None, required: true }];
        let id = create(&db, Who::Person, "x", &t, None).unwrap();
        let t = claim(&db, "w", &["agent:a"], 60, now()).unwrap();
        submit(&db, &id, "w", &json!({"claim": "all good"})).unwrap();
        assert_eq!(settle(&db, &id).unwrap(), "verifying", "saying it is finished is not enough");
        let (auto, human) = (&t.checks[0].id, &t.checks[1].id);
        for c in [auto, human] { assert!(check(&db, c, Who::Agent("w"), "passed", "trust me", "").is_err()); assert!(check(&db, c, Who::Agent("w"), "waived", "", "skip").is_err()); }
        assert!(check(&db, auto, Who::System("v"), "passed", "", "").is_err(), "no evidence");
        check(&db, auto, Who::System("v"), "passed", "C:/out.mp4", "").unwrap();
        assert_eq!(settle(&db, &id).unwrap(), "waiting_approval");
        assert!(check(&db, human, Who::Person, "waived", "", " ").is_err(), "a waiver needs a reason");
        check(&db, human, Who::Person, "passed", "reviewed", "").unwrap();
        assert_eq!(settle(&db, &id).unwrap(), "done");
        assert!(check(&db, human, Who::Person, "failed", "", "").is_err(), "finished tasks are closed");
    }

    #[test]
    fn leases_are_exclusive_expire_and_attempts_run_out() {
        let db = Db::memory().unwrap();
        let mut t = leaf("job", &[]); t.max_attempts = Some(2);
        let id = create(&db, Who::Person, "x", &t, None).unwrap();
        claim(&db, "w1", &["agent:a"], 30, 1000).unwrap();
        assert!(claim(&db, "w2", &["agent:a"], 30, 1010).is_none(), "held");
        heartbeat(&db, &id, "w1", 30, 1020).unwrap();
        assert!(claim(&db, "w2", &["agent:a"], 30, 1040).is_none(), "heartbeat extended it");
        checkpoint(&db, &id, "w1", &json!({"step": 2})).unwrap();
        let again = claim(&db, "w2", &["agent:a"], 30, 1100).expect("expired lease is returned");
        assert_eq!(again.checkpoint, Some(json!({"step": 2})), "the next worker resumes from the checkpoint");
        assert!(heartbeat(&db, &id, "w1", 30, 1101).is_err() && submit(&db, &id, "w1", &json!({})).is_err(), "the old worker lost it");
        fail(&db, &id, "w2", "boom").unwrap();
        assert_eq!(get(&db, &id).unwrap().status, "failed");
        control(&db, &id, "retry").unwrap();
        assert_eq!(get(&db, &id).unwrap().status, "ready");
    }

    #[test]
    fn failed_checks_retry_pause_blocks_claims_and_stale_reruns_only_dependents() {
        let db = Db::memory().unwrap();
        let root = create(&db, Who::Person, "x", &tree(vec![leaf("script", &[]), leaf("poster", &[]), leaf("voice", &["script"])]), None).unwrap();
        let t = claim(&db, "w", &["agent:a"], 60, now()).unwrap();
        submit(&db, &t.id, "w", &json!({})).unwrap();
        check(&db, &t.checks[0].id, Who::Agent("w"), "failed", "", "wrong").unwrap();
        assert_eq!(settle(&db, &t.id).unwrap(), "ready");
        control(&db, &root, "pause").unwrap();
        assert!(claim(&db, "w", &["agent:a"], 60, now()).is_none());
        control(&db, &root, "resume").unwrap();
        finish(&db, "w"); finish(&db, "w"); finish(&db, "w");
        let script = list(&db, Some(&root)).into_iter().find(|t| t.title == "script").unwrap();
        assert_eq!(mark_stale(&db, &script.id, "script edited").unwrap().len(), 2);
        let s = st(&db, &root);
        assert_eq!((s["script"].as_str(), s["voice"].as_str(), s["poster"].as_str()), ("ready", "blocked", "done"));
        control(&db, &root, "cancel").unwrap();
        assert_eq!(st(&db, &root)["poster"], "done", "finished work is not undone by cancelling");
    }
}
