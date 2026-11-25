//! Content-addressed asset store with lineage (ADR-0005).
//! key = sha256(canonical(inputs) | model id | model version | canonical(params) | seed). Same key => reuse the stored artifact.
//! Edges (parent -> child) record what was derived from what; changing/marking a parent stale marks every descendant stale.
use super::db::{now, Db};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// JSON with object keys sorted recursively, so logically equal inputs hash equally.
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys.iter().map(|k| format!("{}:{}", serde_json::to_string(k).unwrap(), canonical(&m[*k]))).collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

pub fn asset_key(inputs: &Value, model: &str, version: &str, params: &Value, seed: Option<i64>) -> String {
    let mut h = Sha256::new();
    for part in [canonical(inputs), model.to_string(), version.to_string(), canonical(params), seed.map(|s| s.to_string()).unwrap_or_default()] {
        h.update(part.as_bytes());
        h.update([0x1f]);
    }
    hex::encode(h.finalize())
}

pub fn hash_value(v: &Value) -> String { hex::encode(Sha256::digest(canonical(v).as_bytes())) }

#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub key: String,
    pub kind: String,
    pub path: Option<String>,
    pub meta: Value,
    pub stale: bool,
}

pub struct Spec<'a> {
    pub kind: &'a str,
    pub ext: &'a str,
    pub model: &'a str,
    pub version: &'a str,
    pub params: &'a Value,
    pub seed: Option<i64>,
    pub meta: Value,
    pub parents: &'a [String],
    pub licence: Vec<String>,
}

pub struct AssetStore {
    db: Arc<Db>,
    root: PathBuf,
}

impl AssetStore {
    pub fn new(db: Arc<Db>, root: &Path) -> AssetStore {
        let _ = std::fs::create_dir_all(root);
        AssetStore { db, root: root.to_path_buf() }
    }

    fn path_for(&self, key: &str, ext: &str) -> PathBuf {
        self.root.join(&key[..2]).join(format!("{key}.{}", ext.trim_start_matches('.')))
    }

    /// A reusable artifact: exists, is not stale, and its file is still on disk.
    pub fn lookup(&self, key: &str) -> Option<Asset> {
        let a = self.get(key)?;
        if a.stale { return None; }
        if let Some(p) = &a.path { if !Path::new(p).exists() { return None; } }
        Some(a)
    }

    pub fn get(&self, key: &str) -> Option<Asset> {
        self.db
            .with(|c| {
                c.query_row("SELECT key, kind, path, meta, stale FROM asset WHERE key=?1", [key], |r| {
                    Ok(Asset { key: r.get(0)?, kind: r.get(1)?, path: r.get(2)?, meta: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or(json!({})), stale: r.get::<_, i64>(4)? != 0 })
                })
            })
            .ok()
    }

    /// Store bytes under `key` (overwrites a stale entry), record lineage, clear the stale flag.
    pub fn put(&self, key: &str, spec: &Spec, bytes: &[u8]) -> Result<Asset, String> {
        let path = self.path_for(key, spec.ext);
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("part");
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?; // atomic: a crash never leaves a half-written artifact under the final name
        let ps = path.to_string_lossy().to_string();
        self.db.with(|c| {
            c.execute(
                "INSERT INTO asset(key,kind,path,meta,model,model_version,params,seed,stale,licence,created) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,0,?9,?10)
                 ON CONFLICT(key) DO UPDATE SET path=excluded.path, meta=excluded.meta, stale=0, created=excluded.created",
                rusqlite::params![key, spec.kind, ps, spec.meta.to_string(), spec.model, spec.version, canonical(spec.params), spec.seed, serde_json::to_string(&spec.licence).unwrap(), now()],
            )?;
            c.execute("DELETE FROM asset_edge WHERE child=?1", [key])?;
            for p in spec.parents { c.execute("INSERT OR IGNORE INTO asset_edge(parent,child) VALUES(?1,?2)", [p.as_str(), key])?; }
            Ok(())
        })?;
        Ok(Asset { key: key.to_string(), kind: spec.kind.to_string(), path: Some(ps), meta: spec.meta.clone(), stale: false })
    }

    /// Cache-or-create: `make` runs only when no fresh artifact exists for `key`. Returns (asset, was_cache_hit).
    pub fn get_or_create(&self, key: &str, spec: &Spec, make: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<(Asset, bool), String> {
        if let Some(a) = self.lookup(key) { return Ok((a, true)); }
        let bytes = make()?;
        Ok((self.put(key, spec, &bytes)?, false))
    }

    pub fn children(&self, key: &str) -> Vec<String> {
        self.db.with(|c| { let mut s = c.prepare("SELECT child FROM asset_edge WHERE parent=?1")?; let rows = s.query_map([key], |r| r.get(0))?; rows.collect() }).unwrap_or_default()
    }

    /// Mark `key` and everything derived from it stale. Returns the keys that were marked (including `key`).
    pub fn mark_stale(&self, key: &str) -> Result<Vec<String>, String> {
        self.db.with(|c| {
            let mut s = c.prepare(
                "WITH RECURSIVE d(k) AS (SELECT ?1 UNION SELECT e.child FROM asset_edge e JOIN d ON e.parent=d.k) SELECT k FROM d",
            )?;
            let keys: Vec<String> = s.query_map([key], |r| r.get(0))?.collect::<Result<_, _>>()?;
            for k in &keys { c.execute("UPDATE asset SET stale=1 WHERE key=?1", [k])?; }
            Ok(keys)
        })
    }

    pub fn stale_keys(&self) -> Vec<String> {
        self.db.with(|c| { let mut s = c.prepare("SELECT key FROM asset WHERE stale=1")?; let rows = s.query_map([], |r| r.get(0))?; rows.collect() }).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn store() -> (AssetStore, PathBuf) {
        let dir = std::env::temp_dir().join(super::super::db::new_id("assets"));
        (AssetStore::new(Arc::new(Db::memory().unwrap()), &dir), dir)
    }
    fn spec<'a>(kind: &'a str, params: &'a Value, parents: &'a [String]) -> Spec<'a> {
        Spec { kind, ext: "txt", model: "m", version: "1", params, seed: Some(1), meta: json!({}), parents, licence: vec![] }
    }

    #[test]
    fn key_ignores_object_order_but_not_values_or_seed() {
        let a = asset_key(&json!({"a": 1, "b": [1, 2]}), "m", "1", &json!({"x": 1, "y": 2}), Some(5));
        let b = asset_key(&json!({"b": [1, 2], "a": 1}), "m", "1", &json!({"y": 2, "x": 1}), Some(5));
        assert_eq!(a, b);
        assert_ne!(a, asset_key(&json!({"a": 1, "b": [1, 2]}), "m", "1", &json!({"x": 1, "y": 2}), Some(6)), "seed matters");
        assert_ne!(a, asset_key(&json!({"a": 2, "b": [1, 2]}), "m", "1", &json!({"x": 1, "y": 2}), Some(5)), "inputs matter");
        assert_ne!(a, asset_key(&json!({"a": 1, "b": [1, 2]}), "m", "2", &json!({"x": 1, "y": 2}), Some(5)), "model version matters");
    }

    #[test]
    fn identical_request_is_served_from_cache() {
        let (s, dir) = store();
        let params = json!({});
        let key = asset_key(&json!({"prompt": "mars"}), "img", "1", &params, Some(7));
        let calls = AtomicUsize::new(0);
        let make = || { calls.fetch_add(1, Ordering::SeqCst); Ok(b"pixels".to_vec()) };
        let (a1, hit1) = s.get_or_create(&key, &spec("image", &params, &[]), make).unwrap();
        let (a2, hit2) = s.get_or_create(&key, &spec("image", &params, &[]), || { calls.fetch_add(1, Ordering::SeqCst); Ok(vec![]) }).unwrap();
        assert!(!hit1 && hit2);
        assert_eq!(calls.load(Ordering::SeqCst), 1, "generator must run once");
        assert_eq!(a1.path, a2.path);
        assert_eq!(std::fs::read(a1.path.unwrap()).unwrap(), b"pixels");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn changing_an_upstream_asset_stales_only_its_descendants() {
        let (s, dir) = store();
        let p = json!({});
        // script -> shot1 -> clip1 ; script -> shot2 ; music (independent)
        for (k, parents) in [("script", vec![]), ("shot1", vec!["script"]), ("clip1", vec!["shot1"]), ("shot2", vec!["script"]), ("music", vec![])] {
            let key = format!("{k}{}", "0".repeat(10)); // keys need >=2 chars
            let ps: Vec<String> = parents.iter().map(|x| format!("{x}{}", "0".repeat(10))).collect();
            s.put(&key, &spec("t", &p, &ps), k.as_bytes()).unwrap();
        }
        let stale = s.mark_stale(&format!("shot1{}", "0".repeat(10))).unwrap();
        let mut names: Vec<String> = stale.iter().map(|k| k.trim_end_matches('0').to_string()).collect();
        names.sort();
        assert_eq!(names, vec!["clip1", "shot1"], "only shot1 and its clip go stale");
        assert!(s.lookup(&format!("shot2{}", "0".repeat(10))).is_some(), "sibling stays reusable");
        assert!(s.lookup(&format!("shot1{}", "0".repeat(10))).is_none(), "stale asset is not a cache hit");
        // re-creating the stale asset clears the flag
        let p2 = json!({});
        s.put(&format!("shot1{}", "0".repeat(10)), &spec("t", &p2, &[format!("script{}", "0".repeat(10))]), b"new").unwrap();
        assert!(s.lookup(&format!("shot1{}", "0".repeat(10))).is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_file_is_not_a_cache_hit() {
        let (s, dir) = store();
        let p = json!({});
        let a = s.put("abcdef0123", &spec("t", &p, &[]), b"x").unwrap();
        std::fs::remove_file(a.path.unwrap()).unwrap();
        assert!(s.lookup("abcdef0123").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
