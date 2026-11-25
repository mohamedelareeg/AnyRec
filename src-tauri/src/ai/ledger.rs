//! Cost ledger: every paid provider call is recorded (USD, units) and summed for spend caps and reports.
use super::{db::{now, Db}, perm::Spent};
use serde_json::Value;

pub fn record(db: &Db, run_id: Option<&str>, provider: &str, model: &str, kind: &str, units: &Value, usd: f64) -> Result<(), String> {
    db.with(|c| c.execute("INSERT INTO cost(ts,run_id,provider,model,kind,units,usd) VALUES(?1,?2,?3,?4,?5,?6,?7)", rusqlite::params![now(), run_id, provider, model, kind, units.to_string(), usd]).map(|_| ()))
}

/// Spend for a job (run), the local calendar day and the local calendar month.
pub fn spent(db: &Db, run_id: Option<&str>) -> Spent {
    let sum = |sql: &str, p: &[&dyn rusqlite::ToSql]| db.with(|c| c.query_row(sql, p, |r| r.get::<_, f64>(0))).unwrap_or(0.0);
    Spent {
        job: run_id.map(|r| sum("SELECT COALESCE(SUM(usd),0) FROM cost WHERE run_id=?1", &[&r])).unwrap_or(0.0),
        day: sum("SELECT COALESCE(SUM(usd),0) FROM cost WHERE strftime('%Y-%m-%d',ts,'unixepoch','localtime')=strftime('%Y-%m-%d','now','localtime')", &[]),
        month: sum("SELECT COALESCE(SUM(usd),0) FROM cost WHERE strftime('%Y-%m',ts,'unixepoch','localtime')=strftime('%Y-%m','now','localtime')", &[]),
    }
}

pub fn recent(db: &Db, limit: i64) -> Vec<Value> {
    db.with(|c| {
        let mut s = c.prepare("SELECT ts,run_id,provider,model,kind,units,usd FROM cost ORDER BY id DESC LIMIT ?1")?;
        let rows = s.query_map([limit], |r| {
            Ok(serde_json::json!({ "ts": r.get::<_, i64>(0)?, "run": r.get::<_, Option<String>>(1)?, "provider": r.get::<_, String>(2)?, "model": r.get::<_, Option<String>>(3)?, "kind": r.get::<_, String>(4)?, "units": r.get::<_, Option<String>>(5)?, "usd": r.get::<_, f64>(6)? }))
        })?;
        rows.collect()
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sums_per_job_day_and_month() {
        let db = Db::memory().unwrap();
        record(&db, Some("run1"), "p", "m", "llm", &json!({"in": 10}), 0.25).unwrap();
        record(&db, Some("run1"), "p", "m", "llm", &json!({}), 0.50).unwrap();
        record(&db, Some("run2"), "p", "m", "llm", &json!({}), 1.00).unwrap();
        let s = spent(&db, Some("run1"));
        assert!((s.job - 0.75).abs() < 1e-9);
        assert!((s.day - 1.75).abs() < 1e-9 && (s.month - 1.75).abs() < 1e-9);
        // an entry from long ago counts for neither day nor month
        db.with(|c| c.execute("INSERT INTO cost(ts,provider,kind,usd) VALUES(1000000,'p','llm',99.0)", [])).unwrap();
        assert!((spent(&db, None).day - 1.75).abs() < 1e-9);
        assert_eq!(recent(&db, 2).len(), 2);
    }
}
