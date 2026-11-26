//! Durable workflow engine (ADR-0003): a run is an ordered list of named steps; every completed step is journaled in SQLite
//! (output + hash of its input). After a crash, `run` skips journaled steps and continues. Supports retries with backoff,
//! per-step timeouts, human-approval gates (can wait for days), cancellation and the global emergency stop.
//! Delivery is at-least-once for the step that was interrupted: give side-effecting steps an idempotency key.
use super::{assets::hash_value, db::{new_id, now, Db}, perm};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex},
    time::Duration,
};

#[derive(Debug, Clone)]
pub struct StepError { pub msg: String, pub retryable: bool }
impl StepError {
    pub fn fatal(m: impl Into<String>) -> StepError { StepError { msg: m.into(), retryable: false } }
    pub fn retry(m: impl Into<String>) -> StepError { StepError { msg: m.into(), retryable: true } }
}

pub enum Outcome { Done(Value), WaitApproval(String) }
pub struct StepCtx { pub run_id: String, pub idx: usize, pub attempt: u32, pub cancel: Arc<AtomicBool> }
pub type StepFn = Arc<dyn Fn(&StepCtx, &Value) -> Result<Outcome, StepError> + Send + Sync>;

pub struct StepDef { pub name: String, pub f: StepFn, pub retries: u32, pub backoff_ms: u64, pub timeout_ms: Option<u64> }
impl StepDef {
    pub fn new(name: &str, f: impl Fn(&StepCtx, &Value) -> Result<Outcome, StepError> + Send + Sync + 'static) -> StepDef {
        StepDef { name: name.into(), f: Arc::new(f), retries: 2, backoff_ms: 200, timeout_ms: None }
    }
    pub fn retries(mut self, n: u32, backoff_ms: u64) -> StepDef { self.retries = n; self.backoff_ms = backoff_ms; self }
    pub fn timeout(mut self, ms: u64) -> StepDef { self.timeout_ms = Some(ms); self }
    /// A gate that blocks the run until the user approves `action` (the previous step's output passes through).
    pub fn approval_gate(name: &str, action: &str) -> StepDef {
        let a = action.to_string();
        StepDef::new(name, move |_, _| Ok(Outcome::WaitApproval(a.clone())))
    }
}

pub struct WorkflowDef { pub name: String, pub steps: Vec<StepDef> }

#[derive(Debug, Clone, PartialEq)]
pub enum RunState { Pending, Running, WaitingApproval(String), Done(Value), Failed(String), Cancelled, Halted }

pub struct Engine {
    db: Arc<Db>,
    defs: Mutex<HashMap<String, Arc<WorkflowDef>>>,
    cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Engine {
    pub fn new(db: Arc<Db>) -> Engine { Engine { db, defs: Mutex::new(HashMap::new()), cancels: Mutex::new(HashMap::new()) } }

    pub fn register(&self, def: WorkflowDef) { self.defs.lock().unwrap().insert(def.name.clone(), Arc::new(def)); }

    pub fn start(&self, workflow: &str, input: &Value) -> Result<String, String> {
        if !self.defs.lock().unwrap().contains_key(workflow) { return Err(format!("unknown workflow '{workflow}'")); }
        let id = new_id("run");
        self.db.with(|c| c.execute("INSERT INTO run(id,workflow,input,state,created,updated) VALUES(?1,?2,?3,'pending',?4,?4)", rusqlite::params![id, workflow, input.to_string(), now()]))?;
        Ok(id)
    }

    fn set_state(&self, run: &str, state: &str, err: Option<&str>) {
        let _ = self.db.with(|c| c.execute("UPDATE run SET state=?2, error=?3, updated=?4 WHERE id=?1", rusqlite::params![run, state, err, now()]));
    }

    pub fn cancel(&self, run: &str) {
        if let Some(f) = self.cancels.lock().unwrap().get(run) { f.store(true, Ordering::SeqCst); }
        self.set_state(run, "cancelled", None);
    }

    /// Runs not in a terminal state - used at start-up to resume what a crash interrupted.
    pub fn unfinished(&self) -> Vec<String> {
        self.db.with(|c| { let mut s = c.prepare("SELECT id FROM run WHERE state IN ('pending','running')")?; let r = s.query_map([], |r| r.get(0))?; r.collect() }).unwrap_or_default()
    }

    /// Mark a run as being driven by this process; refreshed while it works.
    pub fn heartbeat(&self, run: &str, at: i64) { let _ = self.db.kv_set(&format!("lease:{run}"), &at.to_string()); }
    /// Unfinished runs that nobody has been driving for `stale_secs` (the app or process that ran them is gone).
    pub fn orphaned(&self, at: i64, stale_secs: i64) -> Vec<String> {
        self.unfinished().into_iter().filter(|r| self.db.kv_get(&format!("lease:{r}")).and_then(|v| v.parse::<i64>().ok()).map_or(true, |t| at - t >= stale_secs)).collect()
    }

    pub fn approve(&self, approval_id: &str, ok: bool) -> Result<(), String> {
        let n = self.db.with(|c| c.execute("UPDATE approval SET status=?2, decided=?3 WHERE id=?1 AND status='pending'", rusqlite::params![approval_id, if ok { "approved" } else { "rejected" }, now()]))?;
        if n == 0 { Err("no pending approval with that id".into()) } else { Ok(()) }
    }

    /// Execute (or resume) a run until it finishes, fails, waits for approval or is stopped.
    pub fn run(&self, run_id: &str) -> Result<RunState, String> {
        let (wf, input_s, state): (String, String, String) = self.db.with(|c| c.query_row("SELECT workflow,input,state FROM run WHERE id=?1", [run_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))))?;
        if state == "cancelled" { return Ok(RunState::Cancelled); }
        let def = self.defs.lock().unwrap().get(&wf).cloned().ok_or_else(|| format!("workflow '{wf}' is not registered in this process"))?;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancels.lock().unwrap().insert(run_id.to_string(), cancel.clone());
        self.set_state(run_id, "running", None);
        let mut value: Value = serde_json::from_str(&input_s).unwrap_or(Value::Null);

        for (idx, step) in def.steps.iter().enumerate() {
            if cancel.load(Ordering::SeqCst) { self.set_state(run_id, "cancelled", None); return Ok(RunState::Cancelled); }
            if perm::is_stopped() { self.set_state(run_id, "halted", Some("emergency stop")); return Ok(RunState::Halted); }
            let in_hash = hash_value(&value);
            // journaled and for the same input? reuse (this is what makes resume work)
            let done: Option<(String, Option<String>)> = self.db.with(|c| c.query_row("SELECT input_hash, output FROM step WHERE run_id=?1 AND idx=?2 AND state='done'", rusqlite::params![run_id, idx as i64], |r| Ok((r.get(0)?, r.get(1)?)))).ok();
            if let Some((h, out)) = done {
                if h == in_hash { value = serde_json::from_str(&out.unwrap_or_default()).unwrap_or(Value::Null); continue; }
            }
            // approval already granted for this step?
            let appr: Option<(String, String)> = self.db.with(|c| c.query_row("SELECT id,status FROM approval WHERE run_id=?1 AND step_idx=?2 ORDER BY created DESC LIMIT 1", rusqlite::params![run_id, idx as i64], |r| Ok((r.get(0)?, r.get(1)?)))).ok();
            let mut attempt = 0u32;
            let result: Result<Value, StepError> = loop {
                attempt += 1;
                self.db.with(|c| c.execute("INSERT INTO step(run_id,idx,name,input_hash,state,attempts,started) VALUES(?1,?2,?3,?4,'running',?5,?6) ON CONFLICT(run_id,idx) DO UPDATE SET input_hash=excluded.input_hash, state='running', attempts=?5, started=?6, error=NULL", rusqlite::params![run_id, idx as i64, step.name, in_hash, attempt as i64, now()]))?;
                // an approval gate that was approved passes straight through
                if let Some((_, st)) = &appr {
                    if st == "approved" { break Ok(value.clone()); }
                    if st == "rejected" { break Err(StepError::fatal("rejected by the user")); }
                }
                let ctx = StepCtx { run_id: run_id.to_string(), idx, attempt, cancel: cancel.clone() };
                let out = self.exec(step, ctx, &value);
                match out {
                    Ok(Outcome::Done(v)) => break Ok(v),
                    Ok(Outcome::WaitApproval(action)) => {
                        let have_pending = matches!(&appr, Some((_, s)) if s == "pending");
                        let id = match (&appr, have_pending) {
                            (Some((id, _)), true) => id.clone(),
                            _ => {
                                let id = new_id("apr");
                                self.db.with(|c| c.execute("INSERT INTO approval(id,run_id,step_idx,action,status,created) VALUES(?1,?2,?3,?4,'pending',?5)", rusqlite::params![id, run_id, idx as i64, action, now()]))?;
                                id
                            }
                        };
                        self.db.with(|c| c.execute("UPDATE step SET state='waiting' WHERE run_id=?1 AND idx=?2", rusqlite::params![run_id, idx as i64]))?;
                        self.set_state(run_id, "waiting_approval", Some(&id));
                        return Ok(RunState::WaitingApproval(id));
                    }
                    Err(e) if e.retryable && attempt <= step.retries => {
                        std::thread::sleep(Duration::from_millis(step.backoff_ms.saturating_mul(1 << (attempt - 1).min(6))));
                        continue;
                    }
                    Err(e) => break Err(e),
                }
            };
            match result {
                Ok(v) => {
                    self.db.with(|c| c.execute("UPDATE step SET state='done', output=?3, ended=?4 WHERE run_id=?1 AND idx=?2", rusqlite::params![run_id, idx as i64, v.to_string(), now()]))?;
                    value = v;
                }
                Err(e) => {
                    self.db.with(|c| c.execute("UPDATE step SET state='failed', error=?3, ended=?4 WHERE run_id=?1 AND idx=?2", rusqlite::params![run_id, idx as i64, e.msg, now()]))?;
                    self.set_state(run_id, "failed", Some(&format!("step '{}': {}", step.name, e.msg)));
                    return Ok(RunState::Failed(format!("step '{}': {}", step.name, e.msg)));
                }
            }
        }
        // a cancel that arrived while the last step was running still wins
        if cancel.load(Ordering::SeqCst) { self.set_state(run_id, "cancelled", None); return Ok(RunState::Cancelled); }
        self.db.with(|c| c.execute("UPDATE run SET state='done', error=NULL, updated=?2 WHERE id=?1", rusqlite::params![run_id, now()]))?;
        self.db.with(|c| c.execute("INSERT OR REPLACE INTO kv(k,v) VALUES(?1,?2)", rusqlite::params![format!("result:{run_id}"), value.to_string()]))?;
        Ok(RunState::Done(value))
    }

    fn exec(&self, step: &StepDef, ctx: StepCtx, input: &Value) -> Result<Outcome, StepError> {
        match step.timeout_ms {
            None => (step.f)(&ctx, input),
            Some(ms) => {
                let (tx, rx) = mpsc::channel();
                let (f, inp) = (step.f.clone(), input.clone());
                std::thread::spawn(move || { let _ = tx.send(f(&ctx, &inp)); });
                match rx.recv_timeout(Duration::from_millis(ms)) {
                    Ok(r) => r,
                    Err(_) => Err(StepError::retry(format!("timed out after {ms} ms"))),
                }
            }
        }
    }

    pub fn result(&self, run_id: &str) -> Option<Value> { self.db.kv_get(&format!("result:{run_id}")).and_then(|s| serde_json::from_str(&s).ok()) }

    pub fn steps(&self, run_id: &str) -> Vec<Value> {
        self.db.with(|c| {
            let mut s = c.prepare("SELECT idx,name,state,attempts,cost FROM step WHERE run_id=?1 ORDER BY idx")?;
            let rows = s.query_map([run_id], |r| Ok(json!({ "idx": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "state": r.get::<_, String>(2)?, "attempts": r.get::<_, i64>(3)?, "cost": r.get::<_, f64>(4)? })))?;
            rows.collect()
        }).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn counter_wf(a: Arc<AtomicUsize>, b: Arc<AtomicUsize>) -> WorkflowDef {
        WorkflowDef { name: "wf".into(), steps: vec![
            StepDef::new("a", { let a = a.clone(); move |_, i| { a.fetch_add(1, Ordering::SeqCst); Ok(Outcome::Done(json!({"a": i["n"].as_i64().unwrap() + 1}))) } }),
            StepDef::new("b", { let b = b.clone(); move |_, i| { b.fetch_add(1, Ordering::SeqCst); Ok(Outcome::Done(json!({"b": i["a"].as_i64().unwrap() * 10}))) } }),
        ] }
    }

    #[test]
    fn only_runs_without_a_fresh_lease_are_orphaned() {
        let e = Engine::new(Arc::new(Db::memory().unwrap()));
        e.register(counter_wf(Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))));
        let id = e.start("wf", &json!({"n": 1})).unwrap();
        e.heartbeat(&id, 1000);
        assert!(e.orphaned(1010, 30).is_empty());
        assert_eq!(e.orphaned(1031, 30), vec![id.clone()]);
        e.run(&id).unwrap();
        assert!(e.orphaned(5000, 30).is_empty(), "finished runs are never resumed");
    }

    #[test]
    fn cancel_during_the_last_step_is_not_overwritten_by_done() {
        let e = Arc::new(Engine::new(Arc::new(Db::memory().unwrap())));
        let weak = Arc::downgrade(&e);
        e.register(WorkflowDef { name: "c".into(), steps: vec![StepDef::new("only", move |c: &StepCtx, i: &Value| { weak.upgrade().unwrap().cancel(&c.run_id); Ok(Outcome::Done(i.clone())) })] });
        let id = e.start("c", &json!({})).unwrap();
        assert_eq!(e.run(&id).unwrap(), RunState::Cancelled);
    }

    #[test]
    fn runs_steps_in_order_and_journals_them() {
        let db = Arc::new(Db::memory().unwrap());
        let e = Engine::new(db);
        e.register(counter_wf(Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))));
        let id = e.start("wf", &json!({"n": 4})).unwrap();
        assert_eq!(e.run(&id).unwrap(), RunState::Done(json!({"b": 50})));
        assert_eq!(e.steps(&id).len(), 2);
        assert_eq!(e.result(&id), Some(json!({"b": 50})));
    }

    #[test]
    fn rerunning_a_finished_run_executes_nothing_again() {
        let (a, b) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let e = Engine::new(Arc::new(Db::memory().unwrap()));
        e.register(counter_wf(a.clone(), b.clone()));
        let id = e.start("wf", &json!({"n": 1})).unwrap();
        e.run(&id).unwrap();
        e.run(&id).unwrap();
        assert_eq!((a.load(Ordering::SeqCst), b.load(Ordering::SeqCst)), (1, 1));
    }

    #[test]
    fn retries_with_backoff_then_succeeds_and_gives_up_on_fatal() {
        let tries = Arc::new(AtomicUsize::new(0));
        let e = Engine::new(Arc::new(Db::memory().unwrap()));
        let t = tries.clone();
        e.register(WorkflowDef { name: "flaky".into(), steps: vec![StepDef::new("s", move |ctx, _| { t.fetch_add(1, Ordering::SeqCst); if ctx.attempt < 3 { Err(StepError::retry("rate limited")) } else { Ok(Outcome::Done(json!("ok"))) } }).retries(3, 1)] });
        let id = e.start("flaky", &json!(null)).unwrap();
        assert_eq!(e.run(&id).unwrap(), RunState::Done(json!("ok")));
        assert_eq!(tries.load(Ordering::SeqCst), 3);
        e.register(WorkflowDef { name: "fatal".into(), steps: vec![StepDef::new("s", |_, _| Err(StepError::fatal("bad input"))).retries(5, 1)] });
        let id2 = e.start("fatal", &json!(null)).unwrap();
        assert!(matches!(e.run(&id2).unwrap(), RunState::Failed(m) if m.contains("bad input")));
        assert_eq!(e.steps(&id2)[0]["attempts"], 1, "fatal errors are not retried");
    }

    #[test]
    fn step_timeout_counts_as_a_retryable_failure() {
        let e = Engine::new(Arc::new(Db::memory().unwrap()));
        e.register(WorkflowDef { name: "slow".into(), steps: vec![StepDef::new("s", |_, _| { std::thread::sleep(Duration::from_millis(300)); Ok(Outcome::Done(json!(1))) }).timeout(30).retries(1, 1)] });
        let id = e.start("slow", &json!(null)).unwrap();
        assert!(matches!(e.run(&id).unwrap(), RunState::Failed(m) if m.contains("timed out")));
    }

    #[test]
    fn approval_gate_waits_then_resumes_after_approval_and_stops_on_rejection() {
        let after = Arc::new(AtomicUsize::new(0));
        let e = Engine::new(Arc::new(Db::memory().unwrap()));
        let a2 = after.clone();
        e.register(WorkflowDef { name: "gated".into(), steps: vec![
            StepDef::new("make", |_, _| Ok(Outcome::Done(json!({"video": "draft.mp4"})))),
            StepDef::approval_gate("review", "publish the draft"),
            StepDef::new("publish", move |_, i| { a2.fetch_add(1, Ordering::SeqCst); Ok(Outcome::Done(i.clone())) }),
        ] });
        let id = e.start("gated", &json!(null)).unwrap();
        let apr = match e.run(&id).unwrap() { RunState::WaitingApproval(a) => a, s => panic!("expected waiting, got {s:?}") };
        assert_eq!(after.load(Ordering::SeqCst), 0, "nothing after the gate runs before approval");
        // still waiting (and not creating duplicate approvals) when resumed without a decision
        assert_eq!(e.run(&id).unwrap(), RunState::WaitingApproval(apr.clone()));
        e.approve(&apr, true).unwrap();
        assert_eq!(e.run(&id).unwrap(), RunState::Done(json!({"video": "draft.mp4"})));
        assert_eq!(after.load(Ordering::SeqCst), 1);
        // rejection ends the run as failed
        let id2 = e.start("gated", &json!(null)).unwrap();
        let apr2 = match e.run(&id2).unwrap() { RunState::WaitingApproval(a) => a, s => panic!("{s:?}") };
        e.approve(&apr2, false).unwrap();
        assert!(matches!(e.run(&id2).unwrap(), RunState::Failed(m) if m.contains("rejected")));
        assert_eq!(after.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn cancelled_runs_do_not_run() {
        let e = Engine::new(Arc::new(Db::memory().unwrap()));
        e.register(counter_wf(Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))));
        let id = e.start("wf", &json!({"n": 1})).unwrap();
        e.cancel(&id);
        assert_eq!(e.run(&id).unwrap(), RunState::Cancelled);
    }

    // ---- crash / resume --------------------------------------------------------------------------------------------
    fn crash_workflow(dir: &std::path::Path, crash: bool) -> WorkflowDef {
        let bump = |dir: std::path::PathBuf, name: &'static str| { let p = dir.join(name); let n: usize = std::fs::read_to_string(&p).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0); std::fs::write(p, (n + 1).to_string()).unwrap(); };
        let (d1, d2, d3) = (dir.to_path_buf(), dir.to_path_buf(), dir.to_path_buf());
        WorkflowDef { name: "film".into(), steps: vec![
            StepDef::new("script", move |_, _| { bump(d1.clone(), "script.count"); Ok(Outcome::Done(json!({"script": "ok"}))) }),
            StepDef::new("render", move |_, i| { bump(d2.clone(), "render.count"); if crash { std::process::abort(); } Ok(Outcome::Done(json!({"rendered": i["script"]}))) }),
            StepDef::new("master", move |_, i| { bump(d3.clone(), "master.count"); Ok(Outcome::Done(json!({"final": i["rendered"]}))) }),
        ] }
    }

    /// Helper executed in a child process by `survives_a_hard_crash_and_resumes` (never runs on its own).
    #[test]
    #[ignore]
    fn crash_child() {
        let (Ok(db), Ok(dir)) = (std::env::var("CRASH_DB"), std::env::var("CRASH_DIR")) else { return };
        let e = Engine::new(Arc::new(Db::open(std::path::Path::new(&db)).unwrap()));
        e.register(crash_workflow(std::path::Path::new(&dir), true));
        let id = e.start("film", &json!(null)).unwrap();
        std::fs::write(std::path::Path::new(&dir).join("run.id"), &id).unwrap();
        let _ = e.run(&id); // aborts inside step 2
    }

    #[test]
    fn survives_a_hard_crash_and_resumes() {
        let dir = std::env::temp_dir().join(new_id("crash"));
        std::fs::create_dir_all(&dir).unwrap();
        let dbp = dir.join("state.db");
        let st = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "ai::workflow::tests::crash_child", "--nocapture"])
            .env("CRASH_DB", &dbp).env("CRASH_DIR", &dir).output().unwrap();
        assert!(!st.status.success(), "the child process must die abnormally");
        let run_id = std::fs::read_to_string(dir.join("run.id")).expect("child recorded the run id");

        // a new process (this one) opens the same database and resumes
        let e = Engine::new(Arc::new(Db::open(&dbp).unwrap()));
        e.register(crash_workflow(&dir, false));
        assert_eq!(e.unfinished(), vec![run_id.clone()], "the interrupted run is discoverable at start-up");
        assert_eq!(e.run(&run_id).unwrap(), RunState::Done(json!({"final": "ok"})));
        let n = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap().trim().parse::<usize>().unwrap();
        assert_eq!(n("script.count"), 1, "the journaled step must NOT run again");
        assert_eq!(n("render.count"), 2, "the interrupted step runs again (at-least-once)");
        assert_eq!(n("master.count"), 1);
        assert!(e.unfinished().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn emergency_stop_halts_a_run() {
        let e = Engine::new(Arc::new(Db::memory().unwrap()));
        e.register(counter_wf(Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))));
        let id = e.start("wf", &json!({"n": 1})).unwrap();
        perm::emergency_stop(true);
        let r = e.run(&id).unwrap();
        perm::emergency_stop(false);
        assert_eq!(r, RunState::Halted);
    }
}
