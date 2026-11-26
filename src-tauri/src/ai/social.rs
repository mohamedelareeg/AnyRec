//! Social publishing core (Milestone 8, offline part): content calendar, durable scheduler, per-platform daily limits, publish permissions,
//! AI-disclosure flag on every post and metrics that are only ever *recorded from a platform*, never estimated.
//! No platform adapter exists yet (YouTube / TikTok / Meta need registered apps and review) - a missing adapter fails the post with
//! `CapabilityUnavailable`; posts are private by default.
use super::{
    db::{new_id, now, Db},
    perm::{self, Decision, Policy, SideEffect},
    provider::ProviderError,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Arc};

pub const MIGRATION: &str = r#"
CREATE TABLE post(
  id TEXT PRIMARY KEY, platform TEXT NOT NULL, account TEXT NOT NULL, title TEXT NOT NULL, caption TEXT NOT NULL DEFAULT '',
  asset_path TEXT NOT NULL, privacy TEXT NOT NULL DEFAULT 'private', ai_generated INTEGER NOT NULL DEFAULT 1,
  scheduled INTEGER NOT NULL, state TEXT NOT NULL, approved INTEGER NOT NULL DEFAULT 0, attempts INTEGER NOT NULL DEFAULT 0,
  next_try INTEGER, result TEXT, error TEXT, campaign TEXT, created INTEGER NOT NULL, updated INTEGER NOT NULL);
CREATE INDEX post_due ON post(state, scheduled);
CREATE TABLE post_metric(post_id TEXT NOT NULL, name TEXT NOT NULL, value REAL NOT NULL, ts INTEGER NOT NULL);
"#;

#[derive(Debug, Clone, Serialize)]
pub struct Post { pub id: String, pub platform: String, pub account: String, pub title: String, pub caption: String, pub asset_path: String, pub privacy: String, pub ai_generated: bool, pub scheduled: i64, pub state: String, pub approved: bool, pub attempts: i64, pub error: Option<String>, pub result: Option<Value> }

pub struct NewPost { pub platform: String, pub account: String, pub title: String, pub caption: String, pub asset_path: String, pub privacy: Option<String>, pub scheduled: i64, pub campaign: Option<String> }

pub struct Published { pub url: String, pub external_id: String }
pub trait Publisher: Send + Sync {
    fn platform(&self) -> &str;
    /// Must send the AI-generated disclosure to the platform where it offers one (`post.ai_generated`).
    fn publish(&self, p: &Post) -> Result<Published, ProviderError>;
}

pub fn schedule(db: &Db, n: &NewPost) -> Result<String, String> {
    if n.title.trim().is_empty() { return Err("a post needs a title".into()); }
    if n.account.trim().is_empty() { return Err("choose the account to post to".into()); }
    if !std::path::Path::new(&n.asset_path).is_file() { return Err(format!("the video file does not exist: {}", n.asset_path)); }
    let privacy = n.privacy.clone().unwrap_or_else(|| "private".into());
    if !["private", "unlisted", "public"].contains(&privacy.as_str()) { return Err("privacy must be private, unlisted or public".into()); }
    let warnings = super::hooks::run(db, "publish.pre", &mut json!({"platform": n.platform, "title": n.title.trim(), "caption": n.caption, "scheduled": n.scheduled}))?;
    let id = new_id("post"); let t = now();
    db.with(|c| c.execute("INSERT INTO post(id,platform,account,title,caption,asset_path,privacy,scheduled,state,campaign,created,updated) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'scheduled',?9,?10,?10)",
        rusqlite::params![id, n.platform, n.account, n.title.trim(), n.caption, n.asset_path, privacy, n.scheduled, n.campaign, t]))?;
    // "warn only" rules are shown on the calendar entry
    if !warnings.is_empty() { set(db, &id, "scheduled", Some(&format!("Warning: {}", warnings.join("; "))), None); }
    Ok(id)
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Post> {
    Ok(Post { id: r.get(0)?, platform: r.get(1)?, account: r.get(2)?, title: r.get(3)?, caption: r.get(4)?, asset_path: r.get(5)?, privacy: r.get(6)?, ai_generated: r.get::<_, i64>(7)? != 0, scheduled: r.get(8)?, state: r.get(9)?, approved: r.get::<_, i64>(10)? != 0, attempts: r.get(11)?, error: r.get(12)?, result: r.get::<_, Option<String>>(13)?.and_then(|s| serde_json::from_str(&s).ok()) })
}
const COLS: &str = "id,platform,account,title,caption,asset_path,privacy,ai_generated,scheduled,state,approved,attempts,error,result";

pub fn list(db: &Db) -> Vec<Post> { db.with(|c| { let mut s = c.prepare(&format!("SELECT {COLS} FROM post ORDER BY scheduled"))?; let r = s.query_map([], row)?; r.collect() }).unwrap_or_default() }
pub fn get(db: &Db, id: &str) -> Option<Post> { db.with(|c| c.query_row(&format!("SELECT {COLS} FROM post WHERE id=?1"), [id], row)).ok() }
fn set(db: &Db, id: &str, state: &str, err: Option<&str>, result: Option<&Value>) { let _ = db.with(|c| c.execute("UPDATE post SET state=?2, error=?3, result=COALESCE(?4,result), updated=?5 WHERE id=?1", rusqlite::params![id, state, err, result.map(|v| v.to_string()), now()])); }

pub fn cancel(db: &Db, id: &str) -> Result<(), String> {
    let n = db.with(|c| c.execute("UPDATE post SET state='cancelled', updated=?2 WHERE id=?1 AND state IN ('scheduled','awaiting_approval')", rusqlite::params![id, now()]))?;
    if n == 0 { Err("only scheduled posts can be cancelled".into()) } else { Ok(()) }
}
/// The user's decision for a post that was waiting for approval.
pub fn approve(db: &Db, id: &str, ok: bool) -> Result<(), String> {
    let n = db.with(|c| c.execute("UPDATE post SET approved=?2, state=?3, updated=?4 WHERE id=?1 AND state='awaiting_approval'", rusqlite::params![id, ok as i64, if ok { "scheduled" } else { "cancelled" }, now()]))?;
    if n == 0 { Err("that post is not waiting for approval".into()) } else { Ok(()) }
}

// ---- per-platform daily limit (our own conservative policy; the platform's real quota is separate and unverified) ----
pub fn daily_limit(db: &Db, platform: &str) -> i64 { db.kv_get(&format!("quota:{platform}")).and_then(|s| s.parse().ok()).unwrap_or(3) }
pub fn set_daily_limit(db: &Db, platform: &str, n: i64) -> Result<(), String> { db.kv_set(&format!("quota:{platform}"), &n.max(0).to_string()) }
fn published_today(db: &Db, platform: &str, now_ts: i64) -> i64 {
    let day = |t: i64| t.div_euclid(86400);
    db.with(|c| { let mut s = c.prepare("SELECT updated FROM post WHERE platform=?1 AND state='published'")?; let r: Vec<i64> = s.query_map([platform], |r| r.get(0))?.collect::<Result<_, _>>()?; Ok(r) }).unwrap_or_default().into_iter().filter(|t| day(*t) == day(now_ts)).count() as i64
}

#[derive(Debug, PartialEq, Clone)]
pub enum Event { Published(String), AwaitingApproval(String), Denied(String, String), Postponed(String, String), Retry(String), Failed(String, String) }

/// Process everything that is due at `now_ts`. Safe to call repeatedly (a crash between ticks loses nothing: state is in the database).
pub fn tick(db: &Db, policy: &Policy, now_ts: i64, pubs: &HashMap<String, Arc<dyn Publisher>>) -> Vec<Event> {
    let due: Vec<Post> = db.with(|c| { let mut s = c.prepare(&format!("SELECT {COLS} FROM post WHERE state='scheduled' AND scheduled<=?1 AND COALESCE(next_try,0)<=?1 ORDER BY scheduled"))?; let r = s.query_map([now_ts], row)?; r.collect() }).unwrap_or_default();
    let mut ev = vec![];
    for p in due {
        let target = format!("{}:{}", p.platform, p.account);
        match perm::decide(policy, SideEffect::Publish, 0.0, Default::default(), Some(&target), perm::is_stopped()) {
            Decision::Deny(why) => { set(db, &p.id, "scheduled", Some(&why), None); ev.push(Event::Denied(p.id.clone(), why)); continue; }
            Decision::Ask(_) if !p.approved => { set(db, &p.id, "awaiting_approval", Some("waiting for your approval"), None); ev.push(Event::AwaitingApproval(p.id.clone())); continue; }
            _ => {}
        }
        if published_today(db, &p.platform, now_ts) >= daily_limit(db, &p.platform) { let why = format!("daily limit of {} posts for {} reached", daily_limit(db, &p.platform), p.platform); let _ = db.with(|c| c.execute("UPDATE post SET next_try=?2, error=?3 WHERE id=?1", rusqlite::params![p.id, (now_ts.div_euclid(86400) + 1) * 86400, why])); ev.push(Event::Postponed(p.id.clone(), why)); continue; }
        // rules may have changed since the post was scheduled
        if let Err(why) = super::hooks::run(db, "publish.pre", &mut json!({"platform": p.platform, "title": p.title, "caption": p.caption, "scheduled": p.scheduled})) { set(db, &p.id, "failed", Some(&why), None); ev.push(Event::Failed(p.id.clone(), why)); continue; }
        let Some(publisher) = pubs.get(&p.platform) else { let why = format!("CapabilityUnavailable: no {} publisher is connected (needs a registered app and account authorisation).", p.platform); set(db, &p.id, "failed", Some(&why), None); ev.push(Event::Failed(p.id.clone(), why)); continue; };
        match publisher.publish(&p) {
            Ok(r) => { set(db, &p.id, "published", None, Some(&json!({"url": r.url, "id": r.external_id}))); ev.push(Event::Published(p.id.clone())); }
            Err(e) if e.retryable && p.attempts < 4 => { let _ = db.with(|c| c.execute("UPDATE post SET attempts=attempts+1, next_try=?2, error=?3 WHERE id=?1", rusqlite::params![p.id, now_ts + 60 * (1 << p.attempts), e.msg])); ev.push(Event::Retry(p.id.clone())); }
            Err(e) => { set(db, &p.id, "failed", Some(&e.msg), None); ev.push(Event::Failed(p.id.clone(), e.msg)); }
        }
    }
    ev
}

/// Spread `count` posts evenly over `days` days starting at `start_ts` (a local midnight, as unix seconds), rotating through `hours` (0-23).
pub fn plan_slots(count: usize, start_ts: i64, days: u32, hours: &[u32]) -> Vec<i64> {
    if count == 0 || days == 0 || hours.is_empty() { return vec![]; }
    (0..count).map(|k| { let day = (k as u64 * days as u64 / count as u64) as i64; start_ts + day * 86400 + hours[k % hours.len()] as i64 * 3600 }).collect()
}

// ---- metrics: only values fetched from a platform are stored; nothing is ever estimated ----
pub fn record_metric(db: &Db, post_id: &str, name: &str, value: f64) -> Result<(), String> { db.with(|c| c.execute("INSERT INTO post_metric(post_id,name,value,ts) VALUES(?1,?2,?3,?4)", rusqlite::params![post_id, name, value, now()])).map(|_| ()) }
pub fn metrics(db: &Db, post_id: &str) -> Value {
    let rows: Vec<(String, f64, i64)> = db.with(|c| { let mut s = c.prepare("SELECT name,value,ts FROM post_metric WHERE post_id=?1 ORDER BY ts")?; let r = s.query_map([post_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?; r.collect() }).unwrap_or_default();
    if rows.is_empty() { return json!({"available": false, "message": "No metrics have been fetched from the platform yet."}); }
    let mut latest = serde_json::Map::new(); for (n, v, t) in rows { latest.insert(n, json!({"value": v, "fetched": t})); }
    json!({"available": true, "latest": latest})
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_warn_only_rule_is_shown_on_the_post_and_a_blocking_rule_stops_it() {
        let db = super::Db::memory().unwrap();
        let file = std::env::current_exe().unwrap().to_string_lossy().to_string();
        let rule = |enforcement: &str| crate::ai::rules::Rule { text: format!("{enforcement} short titles"), scope: "user".into(), applies: "publish".into(), enforcement: enforcement.into(), spec: Some(serde_json::json!({"type": "max_length", "field": "title", "limit": 3})), ..Default::default() };
        let post = super::NewPost { platform: "youtube".into(), account: "@a".into(), title: "a long title".into(), caption: String::new(), asset_path: file, privacy: None, scheduled: 4_000_000_000, campaign: None };
        crate::ai::rules::add(&db, "user", rule("check")).unwrap();
        let id = super::schedule(&db, &post).unwrap();
        assert!(super::get(&db, &id).unwrap().error.unwrap().starts_with("Warning: does not meet"));
        crate::ai::rules::add(&db, "user", rule("block")).unwrap();
        assert!(super::schedule(&db, &post).unwrap_err().contains("blocked by rule"));
        assert_eq!(super::list(&db).len(), 1);
    }

    use super::*;
    use perm::Mode;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fake { platform: &'static str, calls: Arc<AtomicUsize>, fail: std::sync::Mutex<Vec<ProviderError>> }
    impl Publisher for Fake {
        fn platform(&self) -> &str { self.platform }
        fn publish(&self, p: &Post) -> Result<Published, ProviderError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Some(e) = self.fail.lock().unwrap().pop() { return Err(e); }
            assert!(p.ai_generated, "disclosure flag is passed to the platform adapter");
            Ok(Published { url: format!("https://example.test/{}", p.id), external_id: p.id.clone() })
        }
    }
    fn setup() -> (Db, String) { let db = Db::memory().unwrap(); let f = std::env::temp_dir().join(new_id("vid") + ".mp4"); std::fs::write(&f, b"x").unwrap(); (db, f.to_string_lossy().to_string()) }
    fn np(path: &str, at: i64) -> NewPost { NewPost { platform: "yt".into(), account: "@chan".into(), title: "Promo".into(), caption: "c".into(), asset_path: path.into(), privacy: None, scheduled: at, campaign: None } }
    fn policy(mode: Mode, allow: &[&str]) -> Policy { let mut p = Policy::default(); p.mode = mode; p.publish_allow = allow.iter().map(|s| s.to_string()).collect(); p }
    fn pubs(f: Arc<Fake>) -> HashMap<String, Arc<dyn Publisher>> { let mut m: HashMap<String, Arc<dyn Publisher>> = HashMap::new(); m.insert("yt".into(), f); m }
    fn fake() -> (Arc<Fake>, Arc<AtomicUsize>) { let c = Arc::new(AtomicUsize::new(0)); (Arc::new(Fake { platform: "yt", calls: c.clone(), fail: Default::default() }), c) }

    #[test]
    fn validation_defaults_to_private_and_rejects_bad_input() {
        let (db, f) = setup();
        let id = schedule(&db, &np(&f, 100)).unwrap();
        let p = get(&db, &id).unwrap();
        assert_eq!((p.privacy.as_str(), p.state.as_str(), p.ai_generated), ("private", "scheduled", true));
        assert!(schedule(&db, &np("C:/nope.mp4", 1)).is_err());
        assert!(schedule(&db, &NewPost { title: " ".into(), ..np(&f, 1) }).is_err());
        assert!(schedule(&db, &NewPost { privacy: Some("everyone".into()), ..np(&f, 1) }).is_err());
    }

    #[test]
    fn nothing_publishes_early_in_assistant_mode_or_during_emergency_stop() {
        let (db, f) = setup(); let (fk, calls) = fake();
        schedule(&db, &np(&f, 1000)).unwrap();
        assert!(matches!(tick(&db, &policy(Mode::Assistant, &[]), 2000, &pubs(fk.clone()))[0], Event::Denied(..)));
        assert!(tick(&db, &policy(Mode::Autonomous, &["yt:@chan"]), 500, &pubs(fk.clone())).is_empty(), "not due yet");
        perm::emergency_stop(true);
        assert!(matches!(tick(&db, &policy(Mode::Autonomous, &["yt:@chan"]), 2000, &pubs(fk.clone()))[0], Event::Denied(..)));
        perm::emergency_stop(false);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn approval_mode_waits_for_the_user_then_publishes_once() {
        let (db, f) = setup(); let (fk, calls) = fake();
        let id = schedule(&db, &np(&f, 1000)).unwrap();
        let pol = policy(Mode::Approval, &[]);
        assert_eq!(tick(&db, &pol, 2000, &pubs(fk.clone())), vec![Event::AwaitingApproval(id.clone())]);
        assert!(tick(&db, &pol, 2001, &pubs(fk.clone())).is_empty(), "still waiting, not re-processed");
        approve(&db, &id, true).unwrap();
        assert_eq!(tick(&db, &pol, 2002, &pubs(fk.clone())), vec![Event::Published(id.clone())]);
        assert!(tick(&db, &pol, 2003, &pubs(fk)).is_empty(), "a published post is never posted twice");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(get(&db, &id).unwrap().result.unwrap()["url"].as_str().unwrap().starts_with("https://example.test/"));
    }

    #[test]
    fn autonomous_publishes_only_to_allow_listed_accounts() {
        let (db, f) = setup(); let (fk, _) = fake();
        let a = schedule(&db, &np(&f, 10)).unwrap();
        let b = schedule(&db, &NewPost { account: "@other".into(), ..np(&f, 10) }).unwrap();
        let ev = tick(&db, &policy(Mode::Autonomous, &["yt:@chan"]), 100, &pubs(fk));
        assert!(ev.contains(&Event::Published(a)) && ev.contains(&Event::AwaitingApproval(b)));
    }

    #[test]
    fn daily_limit_postpones_to_the_next_day() {
        let (db, f) = setup(); let (fk, calls) = fake();
        set_daily_limit(&db, "yt", 2).unwrap();
        let now_ts = now();
        for _ in 0..4 { schedule(&db, &np(&f, now_ts - 10)).unwrap(); }
        let ev = tick(&db, &policy(Mode::Autonomous, &["yt:@chan"]), now_ts, &pubs(fk));
        assert_eq!(ev.iter().filter(|e| matches!(e, Event::Published(_))).count(), 2);
        assert_eq!(ev.iter().filter(|e| matches!(e, Event::Postponed(..))).count(), 2);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn retryable_errors_back_off_and_fatal_ones_fail_and_missing_adapter_is_explicit() {
        let (db, f) = setup(); let (fk, _) = fake();
        let pol = policy(Mode::Autonomous, &["yt:@chan"]);
        let id = schedule(&db, &np(&f, 10)).unwrap();
        fk.fail.lock().unwrap().push(ProviderError { msg: "503".into(), retryable: true, status: Some(503) });
        assert_eq!(tick(&db, &pol, 100, &pubs(fk.clone())), vec![Event::Retry(id.clone())]);
        assert!(tick(&db, &pol, 120, &pubs(fk.clone())).is_empty(), "backing off for 60 s");
        assert_eq!(tick(&db, &pol, 161, &pubs(fk.clone())), vec![Event::Published(id)]);
        let id2 = schedule(&db, &np(&f, 10)).unwrap();
        fk.fail.lock().unwrap().push(ProviderError { msg: "400 bad".into(), retryable: false, status: Some(400) });
        assert!(matches!(&tick(&db, &pol, 200, &pubs(fk))[0], Event::Failed(i, _) if *i == id2));
        let id3 = schedule(&db, &np(&f, 10)).unwrap();
        let ev = tick(&db, &pol, 300, &HashMap::new());
        assert!(matches!(&ev[0], Event::Failed(i, m) if *i == id3 && m.starts_with("CapabilityUnavailable")));
    }

    #[test]
    fn ten_promos_spread_over_two_weeks_and_metrics_are_never_invented() {
        let slots = plan_slots(10, 0, 14, &[9, 18]);
        assert_eq!(slots.len(), 10);
        assert!(slots.windows(2).all(|w| w[0] < w[1]), "strictly increasing");
        assert!(*slots.last().unwrap() < 14 * 86400 && slots[0] == 9 * 3600);
        let days: std::collections::HashSet<i64> = slots.iter().map(|s| s / 86400).collect();
        assert!(days.len() >= 9, "spread across many days, not bunched: {days:?}");
        let (db, f) = setup();
        let id = schedule(&db, &np(&f, 1)).unwrap();
        assert_eq!(metrics(&db, &id)["available"], json!(false));
        record_metric(&db, &id, "views", 12.0).unwrap();
        assert_eq!(metrics(&db, &id)["latest"]["views"]["value"], json!(12.0));
    }
}
