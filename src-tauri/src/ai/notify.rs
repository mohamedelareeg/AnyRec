//! Notifications (A8): events become entries in the in-app centre and, where the user asks, go out by other channels.
//! Wording comes from templates (English and Arabic), never from a model. Repeats collapse, quiet hours hold outside channels,
//! unanswered requests escalate, failed deliveries retry. The webhook carries only kind, priority and a generic sentence: no titles,
//! file names or error text leave the PC.
//! NOT built: web or mobile push, email, chat services, SMS, digests, learned timing, approving from a notification.
use super::{db::{now, Db}, ledger, perm, secrets};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const MIGRATION: &str = r#"
CREATE TABLE notification(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, kind TEXT NOT NULL, priority TEXT NOT NULL,
  subject TEXT NOT NULL, link TEXT NOT NULL, count INTEGER NOT NULL DEFAULT 1, read INTEGER NOT NULL DEFAULT 0, escalated INTEGER NOT NULL DEFAULT 0);
CREATE TABLE notification_key(k TEXT PRIMARY KEY, ts INTEGER NOT NULL);
CREATE TABLE delivery(id INTEGER PRIMARY KEY AUTOINCREMENT, notification INTEGER NOT NULL, channel TEXT NOT NULL, state TEXT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0, next_try INTEGER NOT NULL, error TEXT);
"#;

pub const OUTSIDE: [&str; 2] = ["windows", "webhook"];
const COLLAPSE_SECS: i64 = 600;
const MAX_ATTEMPTS: i64 = 4;

/// kind, priority, link, English, Arabic ("{}" is the subject)
pub const KINDS: [(&str, &str, &str, &str, &str); 7] = [
    ("approval.needed", "action_required", "#/tasks", "Waiting for your approval: {}", "بانتظار موافقتك: {}"),
    ("task.failed", "critical", "#/tasks", "Task failed: {}", "فشلت المهمة: {}"),
    ("work.done", "info", "#/tasks", "Finished: {}", "اكتمل: {}"),
    ("post.failed", "critical", "#/settings:social", "Post failed: {}", "فشل المنشور: {}"),
    ("post.approval", "action_required", "#/settings:social", "A post needs your approval: {}", "منشور يحتاج موافقتك: {}"),
    ("automation.paused", "critical", "#/settings:autos", "Automation paused after repeated failures: {}", "أُوقفت الأتمتة بعد تكرار الفشل: {}"),
    ("budget.reached", "critical", "#/settings:aicore", "Spend cap reached: {}", "بلغت حد الإنفاق: {}"),
];
fn meta(kind: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str, &'static str)> { KINDS.iter().find(|k| k.0 == kind) }
pub fn text(kind: &str, subject: &str, count: i64, arabic: bool) -> String {
    let Some(k) = meta(kind) else { return subject.to_string() };
    let t = if arabic { k.4 } else { k.3 }.replacen("{}", subject, 1);
    if count > 1 { format!("{t} (+{})", count - 1) } else { t }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Prefs {
    /// kind -> channels ("app", "windows", "webhook"); a missing kind means the app only
    pub channels: BTreeMap<String, Vec<String>>,
    pub quiet_on: bool, pub quiet_from: u32, pub quiet_to: u32, pub critical_breaks_quiet: bool,
    /// minutes an unread request for action waits before it is also sent outside (0 = never)
    pub escalate_minutes: u32,
    pub webhook_url: String,
    pub arabic: bool,
}
impl Default for Prefs { fn default() -> Prefs { Prefs { channels: BTreeMap::new(), quiet_on: false, quiet_from: 22, quiet_to: 8, critical_breaks_quiet: false, escalate_minutes: 0, webhook_url: String::new(), arabic: false } } }

pub fn prefs(db: &Db) -> Prefs { db.kv_get("notify:prefs").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
pub fn set_prefs(db: &Db, p: &Prefs) -> Result<(), String> {
    if p.quiet_from > 23 || p.quiet_to > 23 { return Err("hours are 0 to 23".into()); }
    if p.escalate_minutes > 1440 { return Err("escalate within a day".into()); }
    if !p.webhook_url.is_empty() { super::mcp_host::check_url(&p.webhook_url)?; }
    for (k, v) in &p.channels { if meta(k).is_none() || v.iter().any(|c| c != "app" && !OUTSIDE.contains(&c.as_str())) { return Err("unknown notification or channel".into()); } }
    db.kv_set("notify:prefs", &serde_json::to_string(p).map_err(|e| e.to_string())?)
}
fn wants(p: &Prefs, kind: &str, channel: &str) -> bool { match p.channels.get(kind) { Some(v) => v.iter().any(|c| c == channel), None => channel == "app" } }

fn in_quiet(p: &Prefs, local_hour: u32) -> bool { p.quiet_on && if p.quiet_from <= p.quiet_to { local_hour >= p.quiet_from && local_hour < p.quiet_to } else { local_hour >= p.quiet_from || local_hour < p.quiet_to } }

fn queue(db: &Db, id: i64, channel: &str, at: i64) { let _ = db.with(|c| c.execute("INSERT INTO delivery(notification,channel,state,next_try) SELECT ?1,?2,'waiting',?3 WHERE NOT EXISTS(SELECT 1 FROM delivery WHERE notification=?1 AND channel=?2 AND state='waiting')", rusqlite::params![id, channel, at])); }

/// Record an event once (`key`). A repeat of the same kind soon after, still unread, is folded into it.
pub fn emit(db: &Db, kind: &str, subject: &str, key: &str, at: i64) -> Option<i64> {
    let k = meta(kind)?;
    if db.with(|c| c.execute("INSERT OR IGNORE INTO notification_key(k,ts) VALUES(?1,?2)", rusqlite::params![format!("{kind}:{key}"), at])).ok()? == 0 { return None; }
    let p = prefs(db);
    if !wants(&p, kind, "app") && !OUTSIDE.iter().any(|c| wants(&p, kind, c)) { return None; }
    let subject: String = super::hooks::redact(subject).0.chars().take(160).collect();
    let open: Option<i64> = db.with(|c| c.query_row("SELECT id FROM notification WHERE kind=?1 AND read=0 AND ts>?2 ORDER BY id DESC LIMIT 1", rusqlite::params![kind, at - COLLAPSE_SECS], |r| r.get(0))).ok();
    if let Some(id) = open { let _ = db.with(|c| c.execute("UPDATE notification SET count=count+1, subject=?2, ts=?3 WHERE id=?1", rusqlite::params![id, subject, at])); return Some(id); }
    db.with(|c| c.execute("INSERT INTO notification(ts,kind,priority,subject,link) VALUES(?1,?2,?3,?4,?5)", rusqlite::params![at, kind, k.1, subject, k.2])).ok()?;
    let id: i64 = db.with(|c| Ok(c.last_insert_rowid())).ok()?;
    // outside channels wait a moment so that a burst arrives as one message
    for ch in OUTSIDE.iter().filter(|c| wants(&p, kind, c)) { queue(db, id, ch, at + 20); }
    Some(id)
}

pub fn list(db: &Db) -> Vec<Value> {
    let arabic = prefs(db).arabic;
    db.with(|c| { let mut s = c.prepare("SELECT id,ts,kind,priority,subject,link,count,read FROM notification ORDER BY ts DESC, id DESC LIMIT 50")?; let r = s.query_map([], |r| { let (kind, subject, count): (String, String, i64) = (r.get(2)?, r.get(4)?, r.get(6)?); Ok(json!({"id": r.get::<_, i64>(0)?, "ts": r.get::<_, i64>(1)?, "text": text(&kind, &subject, count, arabic), "kind": kind, "priority": r.get::<_, String>(3)?, "link": r.get::<_, String>(5)?, "read": r.get::<_, bool>(7)?})) })?; r.collect() }).unwrap_or_default()
}
pub fn unread(db: &Db) -> i64 { db.with(|c| c.query_row("SELECT COUNT(*) FROM notification WHERE read=0", [], |r| r.get(0))).unwrap_or(0) }
pub fn mark_read(db: &Db, id: Option<i64>) -> Result<(), String> { db.with(|c| c.execute("UPDATE notification SET read=1 WHERE ?1 IS NULL OR id=?1", [id]).map(|_| ()))?; db.with(|c| c.execute("UPDATE delivery SET state='dropped', error='read in the app first' WHERE state='waiting' AND notification IN (SELECT id FROM notification WHERE read=1)", []).map(|_| ())) }

/// Send what is due. `send(channel, kind, priority, message)` does the actual delivery.
pub fn deliver(db: &Db, at: i64, local_hour: u32, send: &dyn Fn(&str, &str, &str, &str) -> Result<(), String>) {
    let p = prefs(db);
    if p.escalate_minutes > 0 {
        let waiting: Vec<(i64, String)> = db.with(|c| { let mut s = c.prepare("SELECT id,kind FROM notification WHERE priority='action_required' AND read=0 AND escalated=0 AND ts<=?1")?; let r = s.query_map([at - p.escalate_minutes as i64 * 60], |r| Ok((r.get(0)?, r.get(1)?)))?; r.collect() }).unwrap_or_default();
        for (id, _) in waiting {
            // escalation goes to every outside channel the user has set up
            if !p.webhook_url.is_empty() { queue(db, id, "webhook", at); }
            if p.channels.values().any(|v| v.iter().any(|c| c == "windows")) { queue(db, id, "windows", at); }
            let _ = db.with(|c| c.execute("UPDATE notification SET escalated=1 WHERE id=?1", [id]));
        }
    }
    let due: Vec<(i64, String, i64, String, String, String, i64)> = db.with(|c| { let mut s = c.prepare("SELECT d.id,d.channel,d.attempts,n.kind,n.priority,n.subject,n.count FROM delivery d JOIN notification n ON n.id=d.notification WHERE d.state='waiting' AND d.next_try<=?1 ORDER BY d.id LIMIT 20")?; let r = s.query_map([at], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?; r.collect() }).unwrap_or_default();
    for (id, channel, attempts, kind, priority, subject, count) in due {
        if in_quiet(&p, local_hour) && !(p.critical_breaks_quiet && priority == "critical") { continue; }
        // a message leaving this PC says what happened, not what it was about
        let message = if channel == "webhook" { text(&kind, "", count, p.arabic).replace(": ", " ").replace(":  ", " ").trim().to_string() } else { text(&kind, &subject, count, p.arabic) };
        let result = send(&channel, &kind, &priority, &message);
        let _ = db.with(|c| match &result {
            Ok(()) => c.execute("UPDATE delivery SET state='sent', attempts=attempts+1, error=NULL WHERE id=?1", [id]),
            Err(e) => c.execute("UPDATE delivery SET state=?2, attempts=attempts+1, next_try=?3, error=?4 WHERE id=?1", rusqlite::params![id, if attempts + 1 >= MAX_ATTEMPTS { "failed" } else { "waiting" }, at + 60 * (1 << attempts), e]),
        });
    }
}
pub fn deliveries(db: &Db) -> Vec<Value> { db.with(|c| { let mut s = c.prepare("SELECT channel,state,attempts,error FROM delivery ORDER BY id DESC LIMIT 15")?; let r = s.query_map([], |r| Ok(json!({"channel": r.get::<_, String>(0)?, "state": r.get::<_, String>(1)?, "attempts": r.get::<_, i64>(2)?, "error": r.get::<_, Option<String>>(3)?})))?; r.collect() }).unwrap_or_default() }

fn hmac(key: &[u8], msg: &[u8]) -> String {
    let mut k = [0u8; 64];
    if key.len() > 64 { k[..32].copy_from_slice(&Sha256::digest(key)); } else { k[..key.len()].copy_from_slice(key); }
    let pad = |b: u8| k.iter().map(|x| x ^ b).collect::<Vec<u8>>();
    let inner = Sha256::digest([pad(0x36), msg.to_vec()].concat());
    hex::encode(Sha256::digest([pad(0x5c), inner.to_vec()].concat()))
}

/// POST the event, signed over "timestamp.body" so the receiver can check origin and age.
pub fn webhook(url: &str, secret: Option<&str>, kind: &str, priority: &str, message: &str, at: i64) -> Result<(), String> {
    super::mcp_host::check_url(url)?;
    let body = json!({"app": "AnyRec", "kind": kind, "priority": priority, "message": message, "time": at}).to_string();
    let mut req = ureq::AgentBuilder::new().redirects(0).timeout(std::time::Duration::from_secs(15)).build().post(url).set("content-type", "application/json").set("x-anyrec-timestamp", &at.to_string());
    if let Some(s) = secret { req = req.set("x-anyrec-signature", &format!("sha256={}", hmac(s.as_bytes(), format!("{at}.{body}").as_bytes()))); }
    match req.send_string(&body) { Ok(r) if r.status() < 300 => Ok(()), Ok(r) => Err(format!("the receiver answered {}", r.status())), Err(ureq::Error::Status(c, _)) => Err(format!("the receiver answered {c}")), Err(e) => Err(format!("could not reach the receiver: {}", e.kind())) }
}
pub fn webhook_secret() -> Option<String> { secrets::get("notify-webhook").map(|s| s.expose().to_string()) }

/// Turn what changed since the last look into notifications. The first look only remembers where things stand.
pub fn collect(db: &Db, policy: &perm::Policy, at: i64) {
    let cursor = |key: &str, newest: i64| -> Option<i64> { let last = db.kv_get(key).and_then(|s| s.parse().ok()); let _ = db.kv_set(key, &newest.to_string()); last };
    let max = |sql: &str| -> i64 { db.with(|c| c.query_row(sql, [], |r| r.get(0))).unwrap_or(0) };
    let rows = |sql: &str, a: i64, b: i64| -> Vec<(i64, String, String)> { db.with(|c| { let mut s = c.prepare(sql)?; let r = s.query_map([a, b], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?; r.collect() }).unwrap_or_default() };

    let newest = max("SELECT COALESCE(MAX(id),0) FROM task_event");
    if let Some(from) = cursor("notify:tasks", newest) {
        // leaves report failures and requests; a finished tree reports once, at its root
        for (id, title, what) in rows("SELECT e.id,t.title,e.what FROM task_event e JOIN task t ON t.id=e.task WHERE e.id>?1 AND e.id<=?2 AND ((e.what LIKE 'status waiting_approval%' AND NOT EXISTS(SELECT 1 FROM task k WHERE k.parent=t.id)) OR (e.what LIKE 'status failed%' AND NOT EXISTS(SELECT 1 FROM task k WHERE k.parent=t.id)) OR (e.what LIKE 'status done%' AND t.parent IS NULL))", from, newest) {
            let kind = if what.starts_with("status failed") { "task.failed" } else if what.starts_with("status done") { "work.done" } else { "approval.needed" };
            emit(db, kind, &title, &format!("e{id}"), at);
        }
    }
    let newest = max("SELECT COALESCE(MAX(rowid),0) FROM approval");
    if let Some(from) = cursor("notify:approvals", newest) {
        for (id, action, _) in rows("SELECT rowid,action,status FROM approval WHERE rowid>?1 AND rowid<=?2 AND status='pending'", from, newest) { emit(db, "approval.needed", action.split(':').next().unwrap_or(&action), &format!("a{id}"), at); }
    }
    let newest = max("SELECT COALESCE(MAX(id),0) FROM audit");
    if let Some(from) = cursor("notify:audit", newest) {
        for (id, reason, _) in rows("SELECT id,COALESCE(reason,''),tool FROM audit WHERE id>?1 AND id<=?2 AND tool='automation.auto-pause'", from, newest) {
            let auto = reason.split(' ').next().unwrap_or("");
            let name = super::automation::get(db, auto).map(|a| a.spec.name).unwrap_or_else(|| auto.to_string());
            emit(db, "automation.paused", &name, &format!("p{id}"), at);
        }
    }
    let first = db.kv_get("notify:posts").is_none();
    for p in super::social::list(db).into_iter().filter(|p| p.state == "failed" || p.state == "awaiting_approval") {
        let kind = if p.state == "failed" { "post.failed" } else { "post.approval" };
        if first { let _ = db.with(|c| c.execute("INSERT OR IGNORE INTO notification_key(k,ts) VALUES(?1,?2)", rusqlite::params![format!("{kind}:{}", p.id), at])); } else { emit(db, kind, &p.title, &p.id, at); }
    }
    let _ = db.kv_set("notify:posts", "1");
    let s = ledger::spent(db, None);
    if s.day > 0.0 && s.day >= policy.caps.per_day_usd { emit(db, "budget.reached", &format!("${:.2} today", s.day), &format!("d{}", at.div_euclid(86400)), at); }
    if s.month > 0.0 && s.month >= policy.caps.per_month_usd { emit(db, "budget.reached", &format!("${:.2} this month", s.month), &format!("m{}", at.div_euclid(2_592_000)), at); }
}

/// One entry to try the channels with.
pub fn test_entry(db: &Db) -> Option<i64> { let at = now(); let id = emit(db, "work.done", "test notification", &format!("test{at}{}", super::db::new_id("n")), at)?; let p = prefs(db); if !p.webhook_url.is_empty() { queue(db, id, "webhook", at); } if p.channels.values().any(|v| v.iter().any(|c| c == "windows")) { queue(db, id, "windows", at); } Some(id) }

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    fn with(db: &Db, f: impl FnOnce(&mut Prefs)) { let mut p = prefs(db); f(&mut p); set_prefs(db, &p).unwrap(); }
    fn sent(db: &Db, at: i64, hour: u32) -> Vec<(String, String)> { let v = Mutex::new(vec![]); deliver(db, at, hour, &|c, _, _, m| { v.lock().unwrap().push((c.to_string(), m.to_string())); Ok(()) }); v.into_inner().unwrap() }

    #[test]
    fn repeats_collapse_keys_dedupe_and_reading_cancels_pending_sends() {
        let db = Db::memory().unwrap();
        with(&db, |p| { p.channels.insert("task.failed".into(), vec!["app".into(), "windows".into()]); });
        let a = emit(&db, "task.failed", "render", "1", 1000).unwrap();
        assert!(emit(&db, "task.failed", "render", "1", 1001).is_none(), "same event once");
        assert_eq!(emit(&db, "task.failed", "voice", "2", 1100), Some(a));
        assert_eq!(list(&db).len(), 1); assert!(list(&db)[0]["text"].as_str().unwrap().contains("voice (+1)"));
        assert!(sent(&db, 1005, 12).is_empty(), "held briefly");
        assert_eq!(sent(&db, 1030, 12), vec![("windows".to_string(), "Task failed: voice (+1)".to_string())]);
        assert!(sent(&db, 2000, 12).is_empty());
        let b = emit(&db, "task.failed", "music", "3", 5000).unwrap();
        assert_ne!(a, b, "later events are separate");
        mark_read(&db, None).unwrap(); assert_eq!(unread(&db), 0);
        assert!(sent(&db, 6000, 12).is_empty());
    }

    #[test]
    fn quiet_hours_hold_outside_channels_unless_critical_may_pass() {
        let db = Db::memory().unwrap();
        with(&db, |p| { p.quiet_on = true; for k in ["task.failed", "work.done"] { p.channels.insert(k.into(), vec!["app".into(), "windows".into()]); } });
        emit(&db, "task.failed", "x", "1", 0); emit(&db, "work.done", "y", "1", 0);
        assert!(sent(&db, 100, 23).is_empty() && sent(&db, 100, 3).is_empty());
        with(&db, |p| p.critical_breaks_quiet = true);
        assert_eq!(sent(&db, 100, 23).len(), 1);
        assert_eq!(sent(&db, 100, 9).len(), 1, "the rest arrives when quiet ends");
        assert_eq!(unread(&db), 2, "the app always shows them");
    }

    #[test]
    fn unanswered_requests_escalate_and_failures_retry_then_give_up() {
        let db = Db::memory().unwrap();
        with(&db, |p| { p.escalate_minutes = 10; p.webhook_url = "https://hooks.example.test/x".into(); });
        emit(&db, "approval.needed", "delete files", "1", 0);
        assert!(sent(&db, 599, 12).is_empty());
        assert_eq!(sent(&db, 601, 12).len(), 1);
        assert!(sent(&db, 5000, 12).is_empty(), "escalates once");
        emit(&db, "approval.needed", "again", "2", 10_000);
        let mut at = 10_700;
        for _ in 0..6 { deliver(&db, at, 12, &|_, _, _, _| Err("down".into())); at += 10_000; }
        let d = &deliveries(&db)[0]; assert_eq!((d["state"].as_str(), d["attempts"].as_i64()), (Some("failed"), Some(4)));
        let p = Prefs { webhook_url: "http://example.com".into(), ..Default::default() };
        assert!(set_prefs(&db, &p).is_err());
    }

    #[test]
    fn the_webhook_is_signed_and_carries_no_subject_or_secrets() {
        use std::io::{Read, Write};
        assert_eq!(hmac(b"Jefe", b"what do ya want for nothing?"), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843", "RFC 4231 case 2");
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/h", l.local_addr().unwrap().port());
        let h = std::thread::spawn(move || { let (mut s, _) = l.accept().unwrap(); let mut b = vec![0u8; 4096]; let mut n = 0; loop { let r = s.read(&mut b[n..]).unwrap(); n += r; if r == 0 || String::from_utf8_lossy(&b[..n]).ends_with('}') { break; } } write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap(); String::from_utf8_lossy(&b[..n]).to_string() });
        let db = Db::memory().unwrap();
        with(&db, |p| { p.webhook_url = url.clone(); p.channels.insert("post.failed".into(), vec!["webhook".into()]); });
        emit(&db, "post.failed", "Secret launch video", "1", 0);
        deliver(&db, 100, 12, &|_, k, pr, m| webhook(&url, Some("shh"), k, pr, m, 100));
        let req = h.join().unwrap();
        assert!(!req.contains("Secret launch") && req.contains("Post failed") && !req.contains("shh"));
        let body = &req[req.find("\r\n\r\n").unwrap() + 4..];
        assert!(req.contains(&format!("sha256={}", hmac(b"shh", format!("100.{body}").as_bytes()))), "{req}");
    }

    #[test]
    fn collect_reports_only_what_is_new() {
        let db = Db::memory().unwrap();
        let policy = perm::Policy::default();
        let add = || db.with(|c| c.execute("INSERT INTO approval(id,tool,action,args,status,created) VALUES(?1,'media.delete','media.delete: Destructive action needs your approval','h','pending',0)", [super::super::db::new_id("apr")])).unwrap();
        add(); collect(&db, &policy, 10);
        assert!(list(&db).is_empty(), "history does not notify");
        add(); collect(&db, &policy, 20); collect(&db, &policy, 30);
        let l = list(&db); assert_eq!(l.len(), 1); assert_eq!(l[0]["text"], "Waiting for your approval: media.delete");
        assert!(text("work.done", "فيلم", 1, true).starts_with("اكتمل"));
    }
}
