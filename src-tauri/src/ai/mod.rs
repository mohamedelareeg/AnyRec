#![allow(dead_code)] // foundations: parts are used by later milestones

//! AnyRec AI platform foundations (Milestone 1): state, assets, durable workflows, tools, permissions, providers.
pub mod agent;
pub mod agents;
pub mod analyze;
pub mod assemble;
pub mod assets;
pub mod automation;
pub mod capabilities;
pub mod film;
pub mod governance;
pub mod hooks;
pub mod hosted;
pub mod mcp;
pub mod mcp_config;
pub mod mcp_host;
pub mod notify;
pub mod packs;
pub mod db;
pub mod ledger;
pub mod llm;
pub mod perm;
pub mod provider;
pub mod registry;
pub mod rulefiles;
pub mod router;
pub mod rules;
pub mod secrets;
pub mod skills;
pub mod social;
pub mod tasks;
pub mod tts_sapi;
pub mod tools;
pub mod workflow;
pub mod workspace;
pub mod world;

use std::{
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

/// Everything the AI layer needs, created once per process.
pub struct Core {
    pub db: Arc<db::Db>,
    pub assets: assets::AssetStore,
    pub engine: workflow::Engine,
    pub tools: tools::Registry,
    policy: Mutex<perm::Policy>,
}

impl Core {
    fn build(db: db::Db, asset_root: &Path) -> Core {
        let db = Arc::new(db);
        let policy = db.kv_get("policy").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Core { assets: assets::AssetStore::new(db.clone(), asset_root), engine: workflow::Engine::new(db.clone()), tools: tools::Registry::default(), policy: Mutex::new(policy), db }
    }
    pub fn open(dir: &Path) -> Result<Core, String> {
        Ok(Core::build(db::Db::open(&dir.join("anyrec.db"))?, &dir.join("ai-assets")))
    }
    pub fn in_memory() -> Result<Core, String> {
        Ok(Core::build(db::Db::memory()?, &std::env::temp_dir().join(db::new_id("ai-assets"))))
    }
    /// The emergency stop is stored, so it holds across restarts and applies to the MCP server process too.
    pub fn stopped(&self) -> bool { perm::is_stopped() || self.db.kv_get("estop").as_deref() == Some("1") }
    pub fn set_stopped(&self, on: bool) -> Result<(), String> { perm::emergency_stop(on); self.db.kv_set("estop", if on { "1" } else { "0" }) }
    pub fn policy(&self) -> perm::Policy { self.policy.lock().unwrap().clone() }
    pub fn set_policy(&self, p: perm::Policy) -> Result<(), String> {
        self.db.kv_set("policy", &serde_json::to_string(&p).map_err(|e| e.to_string())?)?;
        *self.policy.lock().unwrap() = p;
        Ok(())
    }
}

static CORE: OnceLock<Core> = OnceLock::new();
/// The process-wide core (database in the app data folder). Built-in tools are registered by `crate::ai_tools::register`.
pub fn core() -> &'static Core {
    CORE.get_or_init(|| {
        let c = Core::open(&crate::util::data_dir()).expect("could not open the AnyRec state database");
        crate::ai_tools::register(&c);
        if let Err(e) = crate::ai_capabilities::register_builtins(&c) { eprintln!("capability registry: {e}"); }
        crate::ai_mcp::sync_tools(&c);
        if c.db.kv_get("estop").as_deref() == Some("1") { perm::emergency_stop(true); }
        let deps = Arc::new(film::Deps { db: c.db.clone(), assets: assets::AssetStore::new(c.db.clone(), &crate::util::data_dir().join("ai-assets")), providers: Box::new(capabilities::Providers::detect), out_dir: crate::util::media_dir().join("Films") });
        film::register(&c.engine, deps);
        c
    })
}

#[cfg(test)]
mod architecture_tests {
    //! Rules that must keep holding as the code grows.
    use std::path::PathBuf;

    fn ai_files() -> Vec<(String, String)> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("ai");
        std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().extension().map(|x| x == "rs").unwrap_or(false))
            .map(|e| (e.file_name().to_string_lossy().to_string(), std::fs::read_to_string(e.path()).unwrap())).collect()
    }

    #[test]
    fn only_provider_adapters_read_secrets() {
        for (name, src) in ai_files() {
            // strip test modules: tests may use secrets directly
            let code = src.split("#[cfg(test)]").next().unwrap();
            if name == "secrets.rs" || name == "provider.rs" || name == "hosted.rs" || name == "mcp_host.rs" || name == "notify.rs" || name == "llm.rs" || name == "mcp_config.rs" { continue; }
            assert!(!code.contains("secrets::get") && !code.contains(".expose()"), "{name} must not read secret values");
        }
        let lib = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("ai_tools.rs")).unwrap();
        assert!(!lib.contains(".expose()") && !lib.contains("secrets::get"), "ai_tools.rs must not read secret values");
    }

    #[test]
    fn secret_type_is_never_serialisable() {
        let s = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("ai").join("secrets.rs")).unwrap();
        let decl = s.split("pub struct Secret").next().unwrap();
        let tail: String = decl.lines().rev().take(3).collect();
        assert!(!tail.contains("Serialize") && !tail.contains("Display"), "Secret must not derive Serialize/Display");
    }

    #[test]
    fn prompt_builders_do_not_touch_the_credential_store() {
        for (name, src) in ai_files() {
            if name == "secrets.rs" { continue; }
            let code = src.split("#[cfg(test)]").next().unwrap();
            assert!(!code.contains("CredReadW"), "{name}: credential store access belongs in secrets.rs only");
        }
    }
}
