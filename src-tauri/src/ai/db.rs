//! Embedded SQLite state for the AI platform (ADR-0002): assets + lineage, workflow journal, approvals, audit, costs, key/value.
use rusqlite::Connection;
use std::{path::Path, sync::Mutex};

pub struct Db {
    conn: Mutex<Connection>,
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Unique-enough id for runs / approvals (time + counter + pid; not a security token).
pub fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{prefix}_{:x}{:x}{:x}", nanos, std::process::id(), N.fetch_add(1, Ordering::Relaxed))
}

const MIGRATIONS: &[&str] = &[
    // v1
    r#"
    CREATE TABLE asset(
      key TEXT PRIMARY KEY, kind TEXT NOT NULL, path TEXT, meta TEXT NOT NULL DEFAULT '{}',
      model TEXT, model_version TEXT, params TEXT, seed INTEGER,
      stale INTEGER NOT NULL DEFAULT 0, licence TEXT NOT NULL DEFAULT '[]', created INTEGER NOT NULL);
    CREATE TABLE asset_edge(parent TEXT NOT NULL, child TEXT NOT NULL, PRIMARY KEY(parent, child));
    CREATE INDEX asset_edge_child ON asset_edge(child);
    CREATE TABLE run(
      id TEXT PRIMARY KEY, workflow TEXT NOT NULL, input TEXT NOT NULL, state TEXT NOT NULL,
      error TEXT, created INTEGER NOT NULL, updated INTEGER NOT NULL);
    CREATE TABLE step(
      run_id TEXT NOT NULL, idx INTEGER NOT NULL, name TEXT NOT NULL, input_hash TEXT, output TEXT,
      state TEXT NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, cost REAL NOT NULL DEFAULT 0,
      started INTEGER, ended INTEGER, error TEXT, PRIMARY KEY(run_id, idx));
    CREATE TABLE approval(
      id TEXT PRIMARY KEY, run_id TEXT, step_idx INTEGER, tool TEXT, action TEXT NOT NULL, args TEXT,
      status TEXT NOT NULL, created INTEGER NOT NULL, decided INTEGER);
    CREATE TABLE audit(
      id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, actor TEXT NOT NULL, tool TEXT NOT NULL,
      args_hash TEXT, side_effect TEXT, decision TEXT NOT NULL, reason TEXT, cost REAL);
    CREATE TRIGGER audit_no_update BEFORE UPDATE ON audit BEGIN SELECT RAISE(ABORT, 'audit log is append-only'); END;
    CREATE TRIGGER audit_no_delete BEFORE DELETE ON audit BEGIN SELECT RAISE(ABORT, 'audit log is append-only'); END;
    CREATE TABLE cost(
      id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, run_id TEXT, provider TEXT NOT NULL,
      model TEXT, kind TEXT NOT NULL, units TEXT, usd REAL NOT NULL);
    CREATE TABLE kv(k TEXT PRIMARY KEY, v TEXT NOT NULL);
    "#,
    // v2: social posting
    super::social::MIGRATION,
    // v3: capability registry
    super::registry::MIGRATION,
    // v4: task system
    super::tasks::MIGRATION,
    // v5: rules
    super::rules::MIGRATION,
    // v6: outside MCP servers
    super::mcp_host::MIGRATION,
    // v7: agent profiles
    super::agents::MIGRATION,
    // v8: automations
    super::automation::MIGRATION,
    // v9: notifications
    super::notify::MIGRATION,
    // v10: plugin packs
    super::packs::MIGRATION,
];

impl Db {
    pub fn open(path: &Path) -> Result<Db, String> {
        if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
        let db = Db { conn: Mutex::new(conn) };
        db.migrate()?;
        Ok(db)
    }
    pub fn memory() -> Result<Db, String> {
        let db = Db { conn: Mutex::new(Connection::open_in_memory().map_err(|e| e.to_string())?) };
        db.migrate()?;
        Ok(db)
    }
    fn migrate(&self) -> Result<(), String> {
        let c = self.conn.lock().unwrap();
        let v: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(|e| e.to_string())?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(v as usize) {
            c.execute_batch(sql).map_err(|e| format!("migration {}: {e}", i + 1))?;
            c.pragma_update(None, "user_version", (i + 1) as i64).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    /// Run `f` with the connection (all access goes through here so the lock is never held across calls).
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> {
        let c = self.conn.lock().unwrap();
        f(&c).map_err(|e| e.to_string())
    }
    pub fn kv_get(&self, k: &str) -> Option<String> {
        self.with(|c| c.query_row("SELECT v FROM kv WHERE k=?1", [k], |r| r.get(0))).ok()
    }
    pub fn kv_set(&self, k: &str, v: &str) -> Result<(), String> {
        self.with(|c| c.execute("INSERT INTO kv(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [k, v]).map(|_| ()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_and_is_idempotent() {
        let db = Db::memory().unwrap();
        db.migrate().unwrap(); // second run must be a no-op
        let v: i64 = db.with(|c| c.pragma_query_value(None, "user_version", |r| r.get(0))).unwrap();
        assert_eq!(v, MIGRATIONS.len() as i64);
        db.kv_set("a", "1").unwrap();
        db.kv_set("a", "2").unwrap();
        assert_eq!(db.kv_get("a").as_deref(), Some("2"));
    }

    #[test]
    fn audit_log_is_append_only() {
        let db = Db::memory().unwrap();
        db.with(|c| c.execute("INSERT INTO audit(ts,actor,tool,decision) VALUES(1,'t','x','allow')", [])).unwrap();
        assert!(db.with(|c| c.execute("UPDATE audit SET decision='deny'", [])).is_err(), "UPDATE must be rejected");
        assert!(db.with(|c| c.execute("DELETE FROM audit", [])).is_err(), "DELETE must be rejected");
    }

    #[test]
    fn ids_are_unique() {
        let a: std::collections::HashSet<String> = (0..1000).map(|_| new_id("run")).collect();
        assert_eq!(a.len(), 1000);
    }
}
