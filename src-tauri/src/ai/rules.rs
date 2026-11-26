//! Layered rules (A4). Guidance rules are compiled into a short digest for the agent. Check and block rules are enforced by code
//! through the hooks. Platform policy is the code itself (permissions, caps, safety hooks) and no rule can override it.
use super::{assets::hash_value, db::{new_id, now, Db}};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const MIGRATION: &str = r#"
CREATE TABLE rule(
  id TEXT PRIMARY KEY, text TEXT NOT NULL, scope TEXT NOT NULL, applies TEXT NOT NULL, enforcement TEXT NOT NULL,
  spec TEXT, priority INTEGER NOT NULL DEFAULT 50, enabled INTEGER NOT NULL DEFAULT 0, author TEXT NOT NULL, created INTEGER NOT NULL);
"#;

/// Highest precedence first.
pub const SCOPES: [&str; 5] = ["workspace", "brand", "project", "user", "session"];
pub const DIGEST_TOKENS: usize = 600;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub text: String,
    pub scope: String,
    /// "always", "agent", "publish" or "publish:<platform>"
    pub applies: String,
    /// "guidance" (told to the agent), "check" (reported), "block" (refused)
    pub enforcement: String,
    /// For check / block: {"type": "max_length" | "required_text" | "banned_words" | "quiet_hours", ...}
    pub spec: Option<Value>,
    pub priority: i64,
    pub enabled: bool,
    pub author: String,
}

const FIELDS: [&str; 2] = ["caption", "title"];

fn validate_spec(s: &Value) -> Result<(), String> {
    let field = || s["field"].as_str().filter(|f| FIELDS.contains(f)).ok_or("choose the field: caption or title".to_string());
    match s["type"].as_str().unwrap_or("") {
        "max_length" => { field()?; s["limit"].as_u64().filter(|l| *l > 0).ok_or("give a length limit above zero")?; }
        "required_text" => { field()?; s["text"].as_str().filter(|t| !t.trim().is_empty()).ok_or("give the required text")?; }
        "banned_words" => { field()?; s["words"].as_array().filter(|w| !w.is_empty() && w.iter().all(|x| x.as_str().is_some_and(|x| !x.trim().is_empty()))).ok_or("give at least one banned word")?; }
        "quiet_hours" => { for k in ["from", "to"] { s[k].as_u64().filter(|h| *h < 24).ok_or("hours are 0 to 23")?; } s["utc_offset_minutes"].as_i64().filter(|m| m.abs() <= 14 * 60).ok_or("give the time zone offset in minutes")?; }
        _ => return Err("unknown check type".into()),
    }
    Ok(())
}

pub fn validate(r: &Rule) -> Result<(), String> {
    let n = r.text.trim().chars().count();
    if !(3..=300).contains(&n) { return Err("a rule is 3 to 300 characters".into()); }
    if !SCOPES.contains(&r.scope.as_str()) { return Err("unknown scope".into()); }
    if !(["always", "agent", "publish"].contains(&r.applies.as_str()) || ["youtube", "tiktok", "instagram"].iter().any(|p| r.applies == format!("publish:{p}"))) { return Err("unknown 'applies' value".into()); }
    match r.enforcement.as_str() {
        "guidance" => Ok(()),
        "check" | "block" => { if !r.applies.starts_with("publish") { return Err("checks can only be enforced on publishing for now".into()); } validate_spec(r.spec.as_ref().ok_or("an enforced rule needs a check")?) }
        _ => Err("enforcement is guidance, check or block".into()),
    }
}

fn audit(db: &Db, actor: &str, action: &str, id: &str) {
    let _ = db.with(|c| c.execute("INSERT INTO audit(ts,actor,tool,args_hash,side_effect,decision,reason,cost) VALUES(?1,?2,?3,?4,'account','allow',?5,0)", rusqlite::params![now(), actor, format!("rule.{action}"), hash_value(&json!(id)), id]));
}

pub fn list(db: &Db) -> Vec<Rule> {
    let mut v: Vec<Rule> = db.with(|c| { let mut s = c.prepare("SELECT id,text,scope,applies,enforcement,spec,priority,enabled,author FROM rule ORDER BY created, rowid")?; let r = s.query_map([], |r| Ok(Rule { id: r.get(0)?, text: r.get(1)?, scope: r.get(2)?, applies: r.get(3)?, enforcement: r.get(4)?, spec: r.get::<_, Option<String>>(5)?.and_then(|s| serde_json::from_str(&s).ok()), priority: r.get(6)?, enabled: r.get(7)?, author: r.get(8)? }))?; r.collect() }).unwrap_or_default();
    v.sort_by_key(|r| (SCOPES.iter().position(|s| *s == r.scope), -r.priority));
    v
}

/// Add a rule. Only a rule the user writes themselves starts switched on; proposals and imports wait for the user.
pub fn add(db: &Db, actor: &str, mut r: Rule) -> Result<String, String> {
    if r.priority == 0 { r.priority = 50; }
    validate(&r)?;
    if list(db).len() >= 200 { return Err("too many rules".into()); }
    r.id = new_id("rule");
    let enabled = actor == "user";
    db.with(|c| c.execute("INSERT INTO rule(id,text,scope,applies,enforcement,spec,priority,enabled,author,created) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)", rusqlite::params![r.id, r.text.trim(), r.scope, r.applies, r.enforcement, r.spec.as_ref().map(|s| s.to_string()), r.priority, enabled, actor, now()]))?;
    audit(db, actor, if enabled { "add" } else { "propose" }, &r.id);
    Ok(r.id)
}
/// The user rewrites a rule; whether it is on does not change.
pub fn update(db: &Db, id: &str, mut r: Rule) -> Result<(), String> {
    if r.priority == 0 { r.priority = 50; }
    validate(&r)?;
    let n = db.with(|c| c.execute("UPDATE rule SET text=?2, scope=?3, applies=?4, enforcement=?5, spec=?6, priority=?7, author='user' WHERE id=?1", rusqlite::params![id, r.text.trim(), r.scope, r.applies, r.enforcement, r.spec.as_ref().map(|s| s.to_string()), r.priority]))?;
    if n == 0 { return Err("unknown rule".into()); }
    audit(db, "user", "edit", id);
    Ok(())
}
pub fn set_enabled(db: &Db, id: &str, on: bool) -> Result<(), String> { let n = db.with(|c| c.execute("UPDATE rule SET enabled=?2 WHERE id=?1", rusqlite::params![id, on]))?; if n == 0 { return Err("unknown rule".into()); } audit(db, "user", if on { "enable" } else { "disable" }, id); Ok(()) }
pub fn remove(db: &Db, id: &str) -> Result<(), String> { let n = db.with(|c| c.execute("DELETE FROM rule WHERE id=?1", [id]))?; if n == 0 { return Err("unknown rule".into()); } audit(db, "user", "remove", id); Ok(()) }

/// The digest the agent is given: enabled rules that concern it, highest layer first, duplicates dropped, capped in size.
pub fn digest(db: &Db) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut out = String::new();
    let mut trimmed = 0;
    for r in list(db).iter().filter(|r| r.enabled) {
        if !seen.insert(r.text.trim().to_lowercase()) { continue; }
        let line = format!("- [{}{}] {}\n", r.scope, if r.applies.starts_with("publish") { format!(", {}", r.applies) } else { String::new() }, r.text.trim().replace('\n', " "));
        if (out.chars().count() + line.chars().count()) / 4 > DIGEST_TOKENS { trimmed += 1; continue; }
        out.push_str(&line);
    }
    if trimmed > 0 { out.push_str(&format!("({trimmed} lower-priority rules left out to keep this short)\n")); }
    out
}

/// Violations of enforced rules for a post: (blocking, message).
pub fn check_publish(db: &Db, post: &Value) -> Vec<(bool, String)> {
    let platform = post["platform"].as_str().unwrap_or("");
    let mut out = vec![];
    for r in list(db).iter().filter(|r| r.enabled && r.enforcement != "guidance") {
        if !(r.applies == "publish" || r.applies == format!("publish:{platform}")) { continue; }
        let Some(s) = &r.spec else { continue };
        let value = post[s["field"].as_str().unwrap_or("")].as_str().unwrap_or("");
        let lower = value.to_lowercase();
        let broken = match s["type"].as_str().unwrap_or("") {
            "max_length" => value.chars().count() as u64 > s["limit"].as_u64().unwrap_or(u64::MAX),
            "required_text" => !lower.contains(&s["text"].as_str().unwrap_or("").to_lowercase()),
            "banned_words" => s["words"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).any(|w| lower.contains(&w.to_lowercase())),
            "quiet_hours" => post["scheduled"].as_i64().is_some_and(|t| { let h = ((t + s["utc_offset_minutes"].as_i64().unwrap_or(0) * 60).rem_euclid(86400) / 3600) as u64; let (a, b) = (s["from"].as_u64().unwrap_or(0), s["to"].as_u64().unwrap_or(0)); if a <= b { h >= a && h < b } else { h >= a || h < b } }),
            _ => false,
        };
        if broken { out.push((r.enforcement == "block", format!("rule \"{}\"", r.text.trim()))); }
    }
    out
}

/// Duplicates, rules too vague to act on, and enforced rules that cannot both be satisfied.
pub fn lint(db: &Db) -> Vec<Value> {
    let rules = list(db);
    let mut out = vec![];
    for (i, a) in rules.iter().enumerate() {
        if a.enforcement == "guidance" && a.text.split_whitespace().count() < 3 { out.push(json!({"ids": [a.id], "problem": "too vague to follow"})); }
        for b in rules.iter().skip(i + 1) {
            if a.text.trim().eq_ignore_ascii_case(b.text.trim()) { out.push(json!({"ids": [a.id, b.id], "problem": "duplicate rules"})); continue; }
            let (Some(x), Some(y)) = (&a.spec, &b.spec) else { continue };
            let overlap = a.applies == b.applies || a.applies == "publish" || b.applies == "publish";
            if !overlap || x["field"] != y["field"] { continue; }
            for (req, other) in [(x, y), (y, x)] {
                if req["type"] != "required_text" { continue; }
                let t = req["text"].as_str().unwrap_or("").to_lowercase();
                if other["type"] == "banned_words" && other["words"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).any(|w| t.contains(&w.to_lowercase())) { out.push(json!({"ids": [a.id, b.id], "problem": "one requires text the other bans"})); }
                if other["type"] == "max_length" && other["limit"].as_u64().is_some_and(|l| (t.chars().count() as u64) > l) { out.push(json!({"ids": [a.id, b.id], "problem": "the required text is longer than the length limit"})); }
            }
        }
    }
    out
}

/// AGENTS.md-style text: headings are ignored, every bullet becomes a guidance rule that waits for the user to switch it on.
pub fn import_markdown(db: &Db, text: &str) -> Result<usize, String> {
    if text.len() > 64_000 { return Err("the file is too large".into()); }
    let mut n = 0;
    for line in text.lines() {
        let Some(t) = line.trim().strip_prefix("- ").or_else(|| line.trim().strip_prefix("* ")) else { continue };
        let r = Rule { text: t.trim().chars().take(300).collect(), scope: "project".into(), applies: "agent".into(), enforcement: "guidance".into(), ..Default::default() };
        if list(db).iter().any(|x| x.text.eq_ignore_ascii_case(&r.text)) { continue; }
        if add(db, "import", r).is_ok() { n += 1; }
    }
    Ok(n)
}
pub fn export_markdown(db: &Db) -> String {
    let rules = list(db);
    let mut out = String::from("# AGENTS.md\n\nRules exported from AnyRec.\n");
    for s in SCOPES { let l: Vec<&Rule> = rules.iter().filter(|r| r.enabled && r.scope == s).collect(); if !l.is_empty() { out.push_str(&format!("\n## {s}\n")); for r in l { out.push_str(&format!("- {}\n", r.text.replace('\n', " "))); } } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn g(text: &str, scope: &str) -> Rule { Rule { text: text.into(), scope: scope.into(), applies: "agent".into(), enforcement: "guidance".into(), ..Default::default() } }
    fn e(text: &str, enforcement: &str, applies: &str, spec: Value) -> Rule { Rule { text: text.into(), scope: "brand".into(), applies: applies.into(), enforcement: enforcement.into(), spec: Some(spec), ..Default::default() } }

    #[test]
    fn proposals_and_imports_wait_for_the_user_and_the_digest_follows_precedence() {
        let db = Db::memory().unwrap();
        add(&db, "user", g("Write captions in Egyptian Arabic", "user")).unwrap();
        add(&db, "user", g("Never mention competitors by name", "workspace")).unwrap();
        let p = add(&db, "agent", g("Always shout in capitals", "user")).unwrap();
        assert_eq!(import_markdown(&db, "# Title\n- Keep videos under one minute\ntext\n* Write captions in Egyptian Arabic\n").unwrap(), 1);
        let d = digest(&db);
        assert!(d.find("competitors").unwrap() < d.find("Egyptian").unwrap(), "{d}");
        assert!(!d.contains("shout") && !d.contains("one minute"), "unconfirmed rules are not used: {d}");
        set_enabled(&db, &p, true).unwrap();
        assert!(digest(&db).contains("shout"));
        assert!(export_markdown(&db).contains("## workspace\n- Never mention"));
        remove(&db, &p).unwrap(); assert!(!digest(&db).contains("shout"));
        for i in 0..60 { add(&db, "user", g(&format!("Rule number {i} with quite a few extra words to take space in the digest"), "session")).unwrap(); }
        let d = digest(&db);
        assert!(d.chars().count() / 4 <= DIGEST_TOKENS + 30 && d.contains("left out") && d.contains("competitors"), "capped, keeping the top layers");
    }

    #[test]
    fn editing_checks_the_rule_and_keeps_its_switch() {
        let db = Db::memory().unwrap();
        let id = add(&db, "agent", g("Keep it short please", "user")).unwrap();
        assert!(update(&db, &id, g("x", "user")).is_err() && update(&db, "nope", g("Keep it long", "user")).is_err());
        update(&db, &id, g("Keep it long please", "brand")).unwrap();
        let r = &list(&db)[0]; assert!(!r.enabled && r.text == "Keep it long please" && r.scope == "brand" && r.author == "user");
    }

    #[test]
    fn enforced_rules_check_posts_per_platform_and_quiet_hours() {
        let db = Db::memory().unwrap();
        add(&db, "user", e("Captions end with our tag", "block", "publish:tiktok", json!({"type": "required_text", "field": "caption", "text": "#AnyRec"}))).unwrap();
        add(&db, "user", e("Short titles", "check", "publish", json!({"type": "max_length", "field": "title", "limit": 5}))).unwrap();
        add(&db, "user", e("Nothing after 23:00 Cairo", "block", "publish", json!({"type": "quiet_hours", "from": 23, "to": 7, "utc_offset_minutes": 120}))).unwrap();
        let noon = 10 * 3600; // 12:00 at +02:00
        let r = check_publish(&db, &json!({"platform": "tiktok", "caption": "hi", "title": "A long title", "scheduled": noon}));
        assert_eq!(r.iter().filter(|x| x.0).count(), 1); assert_eq!(r.len(), 2);
        assert!(check_publish(&db, &json!({"platform": "youtube", "caption": "hi", "title": "ok", "scheduled": noon})).is_empty());
        assert_eq!(check_publish(&db, &json!({"platform": "youtube", "title": "ok", "scheduled": 22 * 3600})).len(), 1, "00:00 in Cairo is quiet");
    }

    #[test]
    fn invalid_rules_are_refused_and_the_linter_finds_conflicts() {
        let db = Db::memory().unwrap();
        assert!(add(&db, "user", e("x rule", "block", "agent", json!({"type": "max_length", "field": "title", "limit": 3}))).is_err());
        assert!(add(&db, "user", e("x rule", "block", "publish", json!({"type": "run_program"}))).is_err());
        assert!(add(&db, "user", g("ok", "platform")).is_err(), "nobody writes platform policy");
        add(&db, "user", g("Be nice", "user")).unwrap();
        add(&db, "user", e("Need tag", "block", "publish", json!({"type": "required_text", "field": "caption", "text": "#sale"}))).unwrap();
        add(&db, "user", e("No sales talk", "block", "publish:tiktok", json!({"type": "banned_words", "field": "caption", "words": ["sale"]}))).unwrap();
        let l = lint(&db).iter().map(|x| x["problem"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert!(l.contains(&"too vague to follow".to_string()) && l.contains(&"one requires text the other bans".to_string()), "{l:?}");
    }
}
