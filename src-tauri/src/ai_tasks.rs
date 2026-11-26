//! Connects the task system to the app: automatic validators, the tool executor, film runs shown as tasks, agent tools and commands.
use crate::ai::{self, db::now, perm::{self, SideEffect}, tasks::{self, CheckSpec, Task, TaskSpec, Who}, tools::{self, CallResult, Tool}, Core};
use serde_json::{json, Value};
use std::path::Path;

const LEASE: i64 = 120;
const WORKER: &str = "system:tools";

/// Run one automatic validator. `Ok(evidence)` passes, `Err(reason)` fails.
fn validate(v: &Value, output: Option<&Value>) -> Result<String, String> {
    // "$out" refers to a field of the task's own output
    let text = |k: &str| v[k].as_str().map(|s| match s.strip_prefix("$out.") { Some(f) => output.and_then(|o| o[f].as_str()).unwrap_or("").to_string(), None => s.to_string() });
    let file = || -> Result<String, String> { let p = text("path").filter(|p| !p.is_empty()).ok_or("no file was produced")?; if !crate::studio::allowed(Path::new(&p)) { return Err(format!("not a file inside AnyRec's folders: {p}")); } if std::fs::metadata(&p).map(|m| m.len() == 0).unwrap_or(true) { return Err(format!("the file is missing or empty: {p}")); } Ok(p) };
    match v["type"].as_str().unwrap_or("") {
        "tool_ok" => output.map(|o| o.to_string().chars().take(600).collect()).ok_or("the tool returned nothing".into()),
        "file_exists" => file(),
        "media" => {
            let p = file()?;
            let m = crate::media::probe(Path::new(&p))?;
            if m.duration <= 0.0 && m.width == 0 { return Err("the file cannot be decoded".into()); }
            let want = v["seconds"].as_f64().or_else(|| v["seconds"].as_str().and_then(|s| s.strip_prefix("$out.")).and_then(|f| output.and_then(|o| o[f].as_f64())));
            if let Some(w) = want { if (m.duration - w).abs() > v["tolerance"].as_f64().unwrap_or(0.5) { return Err(format!("duration {:.2} s, expected {w:.2} s", m.duration)); } }
            Ok(format!("{p}: {:.2} s, {}x{}", m.duration, m.width, m.height))
        }
        "output_true" => { let f = v["field"].as_str().unwrap_or(""); match output.map(|o| &o[f]) { Some(Value::Bool(true)) => Ok(format!("{f}: true")), other => Err(format!("{f} is not true ({})", other.map(|x| x.to_string()).unwrap_or_default())) } }
        other => Err(format!("unknown validator '{other}'")),
    }
}

/// Run every open automatic check of a submitted task, then decide its status.
pub fn verify(core: &Core, id: &str) -> Result<String, String> {
    let t = tasks::get(&core.db, id).ok_or("unknown task")?;
    for c in t.checks.iter().filter(|c| c.kind == "auto" && c.status == "pending") {
        let v = c.validator.as_ref().unwrap_or(&Value::Null);
        // checks that only read the task's own report are meaningful when the app wrote that report
        let self_reported = !t.assignee.starts_with("system:") && ["tool_ok", "output_true"].contains(&v["type"].as_str().unwrap_or(""));
        let result = if self_reported { Err("this check needs a result produced by the app, not reported by the worker".to_string()) } else { validate(v, t.output.as_ref()) };
        let (status, evidence, note) = match result { Ok(e) => ("passed", e, String::new()), Err(why) => ("failed", String::new(), why) };
        tasks::check(&core.db, &c.id, Who::System("validator"), status, &evidence, &note)?;
    }
    tasks::settle(&core.db, id)
}

/// Run one claimed tool task. The call goes through the normal permission engine.
fn execute(core: &Core, t: &Task) -> Result<(), String> {
    let name = t.input["tool"].as_str().ok_or("this task names no tool")?;
    if name.starts_with("task.") { return Err("a task cannot call task tools".into()); }
    let mut args = t.input.get("args").cloned().unwrap_or(json!({}));
    // if the app dies after the tool succeeded, the retry gets the first result instead of acting twice
    if args.is_object() && args.get("idempotency_key").is_none() { args["idempotency_key"] = json!(format!("{}:{}", t.id, t.epoch)); }
    match tools::call(core, "task", name, &args, t.approval.as_deref()) {
        CallResult::Ok(v) => { tasks::submit(&core.db, &t.id, WORKER, &v)?; verify(core, &t.id).map(|_| ()) }
        CallResult::NeedsApproval { approval_id, reason } => tasks::wait_approval(&core.db, &t.id, WORKER, &approval_id, &reason),
        CallResult::Denied(why) => { tasks::fail(&core.db, &t.id, WORKER, &format!("Denied: {why}")) }
        CallResult::Error(e) => tasks::fail(&core.db, &t.id, WORKER, &e),
    }
}

/// Resume tool tasks whose approval was decided.
fn decisions(core: &Core) {
    for t in tasks::list(&core.db, None).into_iter().filter(|t| t.status == "waiting_approval" && t.assignee == WORKER) {
        let Some(a) = &t.approval else { continue };
        let st: Option<String> = core.db.with(|c| c.query_row("SELECT status FROM approval WHERE id=?1", [a], |r| r.get(0))).ok();
        match st.as_deref() { Some("approved") => { let _ = tasks::resume_approved(&core.db, &t.id); } Some("rejected") => { let _ = tasks::reject(&core.db, &t.id, "not approved"); } _ => {} }
    }
}

/// One scheduling pass: settle decisions, then run every ready tool task, one at a time.
pub fn tick(core: &Core) {
    if core.stopped() || ai::registry::blocked(&core.db, "automation.task-runner").is_some() { return; }
    let _ = tasks::reap(&core.db, now());
    decisions(core);
    sync_films(core);
    crate::ai_automation::tick(core);
    for _ in 0..50 {
        let Some(t) = tasks::claim(&core.db, WORKER, &[WORKER], LEASE, now()) else { break };
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            // keep the lease alive while a long tool runs
            let beat = s.spawn(|| while !done.load(std::sync::atomic::Ordering::SeqCst) { std::thread::park_timeout(std::time::Duration::from_secs(20)); if !done.load(std::sync::atomic::Ordering::SeqCst) { let _ = tasks::heartbeat(&core.db, &t.id, WORKER, LEASE, now()); } });
            if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| execute(core, &t))).unwrap_or_else(|_| Err("the tool stopped unexpectedly".into())) { let _ = tasks::fail(&core.db, &t.id, WORKER, &e); }
            done.store(true, std::sync::atomic::Ordering::SeqCst);
            beat.thread().unpark();
        });
        if core.stopped() { break; }
    }
}

// ---- films shown as tasks ----
const FILM_STEPS: [(&str, &str, f64); 7] = [("plan", "Write the script", 1.0), ("review", "Approve the script", 0.5), ("visuals", "Prepare the pictures", 3.0), ("narration", "Record the narration", 2.0), ("music", "Add music", 0.5), ("assemble", "Assemble the film", 3.0), ("qa", "Check the film", 1.0)];

fn auto(text: &str, validator: Value) -> CheckSpec { CheckSpec { text: text.into(), kind: "auto".into(), validator: Some(validator), required: true } }

pub fn track_film(core: &Core, run: &str, title: &str) -> Result<String, String> {
    let children = FILM_STEPS.iter().enumerate().map(|(i, (key, label, weight))| {
        let mut checks = vec![auto("The step finished", json!({"type": "output_true", "field": "finished"}))];
        if *key == "assemble" { checks.push(auto("The video file plays and has the planned length", json!({"type": "media", "path": "$out.out", "seconds": "$out.seconds", "tolerance": 0.5}))); }
        if *key == "qa" { checks.push(auto("The quality check passed", json!({"type": "output_true", "field": "passed"}))); }
        TaskSpec { key: key.to_string(), title: label.to_string(), kind: format!("film.{key}"), assignee: "system:film".into(), needs: if i == 0 { vec![] } else { vec![FILM_STEPS[i - 1].0.into()] }, checks, weight: Some(*weight), max_attempts: Some(1), ..Default::default() }
    }).collect();
    tasks::create(&core.db, Who::System("film"), "plan", &TaskSpec { title: format!("Film: {title}"), kind: "film".into(), children, ..Default::default() }, Some(&format!("film:{run}")))
}

/// Copy what the film workflow actually did onto its tasks. Finished films are left alone.
pub fn sync_films(core: &Core) {
    for root in tasks::list(&core.db, None).into_iter().filter(|t| t.parent.is_none() && t.reference.as_deref().is_some_and(|r| r.starts_with("film:")) && !["done", "cancelled"].contains(&t.status.as_str())) {
        let run = root.reference.as_deref().unwrap_or("")[5..].to_string();
        let state: Option<String> = core.db.with(|c| c.query_row("SELECT state FROM run WHERE id=?1", [&run], |r| r.get(0))).ok();
        let Some(state) = state else { continue };
        if state == "cancelled" { let _ = tasks::control(&core.db, &root.id, "cancel"); continue; }
        let result = core.engine.result(&run);
        let steps = core.engine.steps(&run);
        for (idx, (key, _, _)) in FILM_STEPS.iter().enumerate() {
            let Some(t) = tasks::list(&core.db, Some(&root.id)).into_iter().find(|t| t.kind == format!("film.{key}")) else { continue };
            if t.status == "done" || t.status == "failed" { continue; }
            let step = steps.iter().find(|s| s["idx"] == json!(idx)).and_then(|s| s["state"].as_str()).unwrap_or("");
            let holder = "system:film";
            if t.status == "ready" && !step.is_empty() { let _ = tasks::claim_one(&core.db, &t.id, holder, now()); }
            match step {
                // quality results only exist once the whole run is over (a repair may follow the first check)
                "done" if (*key != "qa" && *key != "assemble") || result.is_some() => {
                    let out: Value = core.db.with(|c| c.query_row("SELECT output FROM step WHERE run_id=?1 AND idx=?2", rusqlite::params![run, idx as i64], |r| r.get::<_, String>(0))).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
                    let last = result.as_ref().unwrap_or(&out);
                    let output = json!({"finished": true, "out": last["out"], "seconds": last["seconds"], "passed": last["qa"]["passed"]});
                    if tasks::submit(&core.db, &t.id, holder, &output).is_ok() { let _ = verify(core, &t.id); }
                }
                "waiting" => { let _ = tasks::wait_approval(&core.db, &t.id, holder, "", "approve the script in the film panel or AI Studio"); }
                "running" if t.status == "waiting_approval" => { let _ = tasks::resume_approved(&core.db, &t.id); }
                "failed" => { let _ = tasks::fail(&core.db, &t.id, holder, "the film step failed"); }
                _ => {}
            }
            // an approved gate is journaled as done while the task still waits
            if step == "done" && t.status == "waiting_approval" { let _ = tasks::resume_approved(&core.db, &t.id); }
        }
    }
}

pub fn start_runner() {
    std::thread::spawn(|| loop { std::thread::sleep(std::time::Duration::from_secs(2)); tick(ai::core()); });
    std::thread::spawn(|| loop { std::thread::sleep(std::time::Duration::from_secs(5)); crate::ai_notify::tick(ai::core()); });
}

/// A film's tasks mirror its workflow, so the only control that means something is cancelling the film itself.
pub fn control(core: &Core, id: &str, action: &str) -> Result<usize, String> {
    let t = tasks::get(&core.db, id).ok_or("unknown task")?;
    let root = tasks::get(&core.db, &t.root).ok_or("unknown task")?;
    if let Some(run) = root.reference.as_deref().and_then(|r| r.strip_prefix("film:")) {
        if action != "cancel" { return Err("a film cannot be paused or retried from here; cancel it, or start a new one".into()); }
        core.engine.cancel(run);
        return tasks::control(&core.db, &root.id, "cancel");
    }
    tasks::control(&core.db, id, action)
}

// ---- agent / MCP tools (never act as a person) ----
fn brief(t: &Task) -> Value { json!({"id": t.id, "parent": t.parent, "title": t.title, "status": t.status, "progress": t.progress, "assignee": t.assignee, "error": t.error}) }

pub fn register_tools(core: &Core) {
    core.tools.register(Tool::new("task.list", "Tasks with status and computed progress. Give a root id for one tree, otherwise the top-level tasks.", SideEffect::Read, json!({"type": "object", "properties": {"root": {"type": "string"}}}),
        |core, a| { let root = a["root"].as_str(); Ok(json!(tasks::list(&core.db, root).iter().filter(|t| root.is_some() || t.parent.is_none()).map(brief).collect::<Vec<_>>())) }));
    core.tools.register(Tool::new("task.get", "One task with its checklist, evidence and history.", SideEffect::Read, json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}}),
        |core, a| { let id = a["id"].as_str().unwrap_or(""); Ok(json!({"task": tasks::get(&core.db, id).ok_or("unknown task")?, "history": tasks::history(&core.db, id)})) }));
    core.tools.register(Tool::new("task.create", "Plan work as a task tree. Each leaf needs checks (kind agent or human; auto with a validator). A leaf of kind 'tool' with input {tool, args} is run by the app when its needs are met, under the normal permissions.", SideEffect::Write,
        json!({"type": "object", "required": ["title"], "properties": {"title": {"type": "string"}, "kind": {"type": "string"}, "input": {"type": "object"}, "checks": {"type": "array", "items": {"type": "object"}}, "children": {"type": "array", "items": {"type": "object"}}}}),
        |core, a| {
            let mut a = a.clone(); if let Some(o) = a.as_object_mut() { o.remove("idempotency_key"); }
            let spec: TaskSpec = serde_json::from_value(a).map_err(|e| format!("invalid task tree: {e}"))?;
            // only the app's own executors may be named as system workers
            fn allowed(t: &TaskSpec) -> bool { (t.assignee.is_empty() || !t.assignee.starts_with("system:") || (t.assignee == WORKER && t.kind == "tool")) && t.children.iter().all(allowed) }
            if !allowed(&spec) { return Err("only tool tasks may be assigned to the system".into()); }
            tasks::create(&core.db, Who::Agent("producer"), "user_request", &spec, None).map(|id| json!({"id": id}))
        }));
    core.tools.register(Tool::new("task.claim", "Take your next ready task (assignee 'agent:producer'). You hold it for ten minutes.", SideEffect::Write, json!({"type": "object"}),
        |core, _| Ok(json!(tasks::claim(&core.db, "agent:producer", &["agent:producer"], 600, now())))));
    core.tools.register(Tool::new("task.submit", "Report work on a task you hold: pass or fail your own checks with evidence. The task is done only if every required check is satisfied; human checks stay with the user.", SideEffect::Write,
        json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}, "output": {"type": "object"}, "checks": {"type": "array", "items": {"type": "object", "required": ["id", "status"], "properties": {"id": {"type": "string"}, "status": {"type": "string", "enum": ["passed", "failed"]}, "evidence": {"type": "string"}}}}}}),
        |core, a| {
            let id = a["id"].as_str().unwrap_or("");
            tasks::submit(&core.db, id, "agent:producer", a.get("output").unwrap_or(&json!({})))?;
            let own = tasks::get(&core.db, id).ok_or("unknown task")?;
            let mut problems = vec![];
            for c in a["checks"].as_array().into_iter().flatten() {
                let cid = c["id"].as_str().unwrap_or("");
                if !own.checks.iter().any(|k| k.id == cid) { problems.push(format!("{cid} is not a check of this task")); continue; }
                if let Err(e) = tasks::check(&core.db, cid, Who::Agent("producer"), c["status"].as_str().unwrap_or(""), c["evidence"].as_str().unwrap_or(""), "") { problems.push(e); }
            }
            Ok(json!({"status": verify(core, id)?, "problems": problems}))
        }));
}

// ---- commands used by the Tasks screen (the person) ----
#[tauri::command]
pub fn task_list() -> Value { sync_films(ai::core()); json!(tasks::list(&ai::core().db, None)) }
#[tauri::command]
pub fn task_history(id: String) -> Vec<Value> { tasks::history(&ai::core().db, &id) }
#[tauri::command]
pub fn task_create(title: String, steps: Vec<String>) -> Result<String, String> {
    // a to-do list for the user: each step is theirs to tick off
    let human = |t: &str| TaskSpec { title: t.into(), assignee: "user".into(), checks: vec![CheckSpec { text: "I finished this".into(), kind: "human".into(), validator: None, required: true }], ..Default::default() };
    let steps: Vec<TaskSpec> = steps.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).map(human).collect();
    let spec = if steps.is_empty() { human(&title) } else { TaskSpec { title, children: steps, ..Default::default() } };
    tasks::create(&ai::core().db, Who::Person, "user_request", &spec, None)
}
#[tauri::command]
pub fn task_check(id: String, ok: bool, waive: bool, note: String) -> Result<String, String> {
    let c = ai::core();
    let status = if waive { "waived" } else if ok { "passed" } else { "failed" };
    let task = tasks::check(&c.db, &id, Who::Person, status, if ok && !waive { "confirmed by the user" } else { "" }, &note)?;
    // a ready task the user ticks off goes straight to verification
    let t = tasks::get(&c.db, &task).ok_or("unknown task")?;
    if t.status == "ready" && t.assignee == "user" { tasks::claim_one(&c.db, &task, "user", now())?; tasks::submit(&c.db, &task, "user", &json!({}))?; }
    verify(c, &task)
}
#[tauri::command]
pub fn task_control(id: String, action: String) -> Result<usize, String> { control(ai::core(), &id, &action) }
#[tauri::command]
pub fn task_decide(id: String, ok: bool) -> Result<(), String> {
    let c = ai::core();
    let t = tasks::get(&c.db, &id).ok_or("unknown task")?;
    let a = t.approval.filter(|a| !a.is_empty()).ok_or("this task has nothing to approve here")?;
    c.engine.approve(&a, ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::perm::Mode;

    fn core(mode: Mode) -> Core {
        let c = Core::in_memory().unwrap();
        let mut p = c.policy(); p.mode = mode; c.set_policy(p).unwrap();
        c.tools.register(Tool::new("note.write", "Write a note.", SideEffect::Write, json!({"type": "object", "required": ["t"], "properties": {"t": {"type": "string"}}}), |_, a| Ok(json!({"saved": a["t"]}))));
        register_tools(&c);
        c
    }
    fn tool_tree() -> Value { json!({"title": "two notes", "children": [
        {"key": "a", "title": "first", "kind": "tool", "input": {"tool": "note.write", "args": {"t": "1"}}, "checks": [{"text": "ran", "kind": "auto", "validator": {"type": "tool_ok"}}]},
        {"key": "b", "title": "second", "kind": "tool", "needs": ["a"], "input": {"tool": "note.write", "args": {"t": "2"}}, "checks": [{"text": "ran", "kind": "auto", "validator": {"type": "tool_ok"}}]}]}) }

    #[test]
    fn the_runner_executes_a_dependency_chain_with_evidence() {
        let c = core(Mode::Autonomous);
        let r = match tools::call(&c, "agent", "task.create", &tool_tree(), None) { CallResult::Ok(v) => v["id"].as_str().unwrap().to_string(), x => panic!("{x:?}") };
        tick(&c);
        let all = tasks::list(&c.db, Some(&r));
        assert!(all.iter().all(|t| t.status == "done"), "{all:?}");
        assert!(all[2].checks[0].evidence.as_deref().unwrap().contains("\"2\""));
    }

    #[test]
    fn tool_tasks_wait_for_the_users_approval_and_the_stop_halts_the_runner() {
        let c = core(Mode::Approval);
        let spec: TaskSpec = serde_json::from_value(tool_tree()).unwrap();
        let r = tasks::create(&c.db, Who::Person, "x", &spec, None).unwrap();
        tick(&c);
        let t = tasks::list(&c.db, Some(&r)).remove(1);
        assert_eq!(t.status, "waiting_approval");
        c.engine.approve(t.approval.as_deref().unwrap(), true).unwrap();
        c.set_stopped(true).unwrap(); tick(&c);
        assert_eq!(tasks::get(&c.db, &t.id).unwrap().status, "waiting_approval");
        c.set_stopped(false).unwrap(); tick(&c);
        assert_eq!(tasks::get(&c.db, &t.id).unwrap().status, "done");
        let second = tasks::list(&c.db, Some(&r)).remove(2);
        c.engine.approve(second.approval.as_deref().unwrap(), false).unwrap(); tick(&c);
        assert_eq!(tasks::get(&c.db, &r).unwrap().status, "failed");
    }

    #[test]
    fn the_agent_cannot_claim_system_work_or_forge_checks() {
        let c = core(Mode::Autonomous);
        let bad = json!({"title": "x", "assignee": "system:film", "checks": [{"text": "c"}]});
        assert!(matches!(tools::call(&c, "agent", "task.create", &bad, None), CallResult::Error(_)));
        let mine = json!({"title": "review", "assignee": "agent:producer", "checks": [{"text": "mine"}, {"text": "yours", "kind": "human"}]});
        tools::call(&c, "agent", "task.create", &mine, None);
        let t = match tools::call(&c, "agent", "task.claim", &json!({}), None) { CallResult::Ok(v) => v, x => panic!("{x:?}") };
        let checks: Vec<Value> = t["checks"].as_array().unwrap().iter().map(|k| json!({"id": k["id"], "status": "passed", "evidence": "done"})).collect();
        let r = match tools::call(&c, "agent", "task.submit", &json!({"id": t["id"], "checks": checks}), None) { CallResult::Ok(v) => v, x => panic!("{x:?}") };
        assert_eq!(r["status"], "waiting_approval");
        assert!(r["problems"][0].as_str().unwrap().contains("only a person"));
        assert!(validate(&json!({"type": "file_exists", "path": "C:/Windows/win.ini"}), None).is_err(), "validators stay inside AnyRec's folders");
    }

    #[test]
    fn a_worker_cannot_prove_its_own_automatic_check_and_a_retry_really_runs_again() {
        let c = core(Mode::Autonomous);
        let forged = json!({"title": "x", "assignee": "agent:producer", "checks": [{"text": "passed", "kind": "auto", "validator": {"type": "output_true", "field": "passed"}}]});
        let id = match tools::call(&c, "agent", "task.create", &forged, None) { CallResult::Ok(v) => v["id"].as_str().unwrap().to_string(), x => panic!("{x:?}") };
        tools::call(&c, "agent", "task.claim", &json!({}), None);
        tools::call(&c, "agent", "task.submit", &json!({"id": id, "output": {"passed": true}}), None);
        assert_ne!(tasks::get(&c.db, &id).unwrap().status, "done");
        let runs = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)); let r2 = runs.clone();
        c.tools.register(Tool::new("count.up", "Counts.", SideEffect::Write, json!({"type": "object"}), move |_, _| Ok(json!(r2.fetch_add(1, std::sync::atomic::Ordering::SeqCst)))));
        let spec: TaskSpec = serde_json::from_value(json!({"title": "n", "kind": "tool", "input": {"tool": "count.up"}, "checks": [{"text": "ran", "kind": "auto", "validator": {"type": "tool_ok"}}]})).unwrap();
        let t = tasks::create(&c.db, Who::Person, "x", &spec, None).unwrap();
        tick(&c); tasks::mark_stale(&c.db, &t, "input changed").unwrap(); tick(&c);
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(tasks::get(&c.db, &t).unwrap().status, "done");
    }

    #[test]
    fn a_film_run_is_mirrored_as_tasks() {
        let c = core(Mode::Autonomous);
        c.engine.register(crate::ai::workflow::WorkflowDef { name: "f".into(), steps: vec![crate::ai::workflow::StepDef::new("plan", |_, i| Ok(crate::ai::workflow::Outcome::Done(i.clone()))), crate::ai::workflow::StepDef::approval_gate("review", "approve")] });
        let run = c.engine.start("f", &json!({})).unwrap();
        c.engine.run(&run).unwrap();
        let root = track_film(&c, &run, "Test").unwrap();
        assert_eq!(track_film(&c, &run, "Test").unwrap(), root);
        sync_films(&c); sync_films(&c);
        let all = tasks::list(&c.db, Some(&root));
        let st = |k: &str| all.iter().find(|t| t.kind == format!("film.{k}")).unwrap().status.clone();
        assert_eq!((st("plan"), st("review"), st("visuals")), ("done".into(), "waiting_approval".into(), "blocked".into()), "{all:?}");
        assert!(control(&c, &root, "pause").is_err());
        let second = c.engine.start("f", &json!({"n": 2})).unwrap(); c.engine.run(&second).unwrap();
        let other = track_film(&c, &second, "Other").unwrap(); sync_films(&c);
        assert_eq!(tasks::list(&c.db, Some(&other)).iter().find(|t| t.kind == "film.plan").unwrap().status, "done", "each film updates its own tasks");
        control(&c, &root, "cancel").unwrap(); sync_films(&c);
        assert_eq!(tasks::get(&c.db, &root).unwrap().status, "cancelled");
    }
}
