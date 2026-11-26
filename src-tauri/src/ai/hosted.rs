//! Generic adapters for hosted services that speak the widely used "OpenAI-compatible" REST shapes:
//!   images:  POST {base}/v1/images/generations   {model, prompt, size, n, response_format:"b64_json"} -> {data:[{b64_json}]}
//!   speech:  POST {base}/v1/audio/speech         {model, input, voice, response_format:"wav"}          -> audio bytes
//! The same adapter also reaches local servers that expose these endpoints. Base URL, model and price are CONFIGURATION (kv "hosted:<kind>");
//! the API key lives in the Windows Credential Manager under the name `<kind>`. STATUS: contract-tested against a local mock server only;
//! never run against a real service (no key) - labelled IMPLEMENTED-UNVERIFIED.
use super::{
    capabilities::{Generated, ImageGen, ImageReq, Tts, TtsReq},
    db::Db,
    provider::ProviderError,
    secrets::{self, Secret},
};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct HostedConfig {
    pub base_url: String,
    pub model: String,
    /// voice name for speech endpoints
    #[serde(default)]
    pub voice: String,
    /// languages the service speaks, e.g. ["en","ar"] (declared by the user; we do not guess)
    #[serde(default)]
    pub languages: Vec<String>,
    /// price per image / per 1000 characters, entered by the user. 0 = unpriced (the ledger then shows $0 and says so).
    #[serde(default)]
    pub usd_per_unit: f64,
    /// licence label recorded in each asset's lineage (user-declared, e.g. "commercial-ok per vendor terms")
    #[serde(default)]
    pub licence: String,
}

pub fn config(db: &Db, kind: &str) -> Option<HostedConfig> { db.kv_get(&format!("hosted:{kind}")).and_then(|s| serde_json::from_str(&s).ok()).filter(|c: &HostedConfig| !c.base_url.is_empty() && !c.model.is_empty()) }
pub fn set_config(db: &Db, kind: &str, c: &HostedConfig) -> Result<(), String> {
    if !["image", "tts"].contains(&kind) { return Err("unknown hosted provider kind".into()); }
    if !(c.base_url.starts_with("https://") || c.base_url.starts_with("http://127.0.0.1") || c.base_url.starts_with("http://localhost")) { return Err("the base URL must be https:// (plain http only for localhost)".into()); }
    db.kv_set(&format!("hosted:{kind}"), &serde_json::to_string(c).map_err(|e| e.to_string())?)
}

pub struct Hosted { kind: &'static str, cfg: HostedConfig, key: Box<dyn Fn() -> Option<Secret> + Send + Sync> }

impl Hosted {
    pub fn from_store(db: &Db, kind: &'static str) -> Option<Hosted> {
        let cfg = config(db, kind)?;
        if !secrets::exists(kind) { return None; }
        Some(Hosted { kind, cfg, key: Box::new(move || secrets::get(kind)) })
    }
    pub fn with_key(kind: &'static str, cfg: HostedConfig, key: &str) -> Hosted { let k = key.to_string(); Hosted { kind, cfg, key: Box::new(move || Some(Secret::new(k.clone()))) } }

    fn post(&self, path: &str, body: &Value) -> Result<ureq::Response, ProviderError> {
        // a remote service without a price would slip past every spend cap; a server on this PC costs nothing
        let local = self.cfg.base_url.starts_with("http://127.0.0.1") || self.cfg.base_url.starts_with("http://localhost");
        if !local && self.cfg.usd_per_unit <= 0.0 { return Err(ProviderError { msg: format!("no price is set for the {} service, so spend caps could not protect you. Enter it in Settings > AI films.", self.kind), retryable: false, status: None }); }
        let key = (self.key)().ok_or(ProviderError { msg: format!("no {} API key configured", self.kind), retryable: false, status: None })?;
        match ureq::post(&format!("{}{path}", self.cfg.base_url.trim_end_matches('/'))).set("authorization", &format!("Bearer {}", key.expose())).timeout(std::time::Duration::from_secs(300)).send_json(body.clone()) {
            Ok(r) => Ok(r),
            Err(ureq::Error::Status(code, r)) => {
                let detail = r.into_string().unwrap_or_default();
                let detail: String = detail.chars().take(300).collect();
                Err(ProviderError { msg: format!("HTTP {code}: {detail}"), retryable: code == 429 || code >= 500, status: Some(code) })
            }
            Err(e) => Err(ProviderError { msg: format!("network error: {e}"), retryable: true, status: None }),
        }
    }
    fn licence(&self) -> Vec<String> { if self.cfg.licence.is_empty() { vec!["unspecified (check the provider's terms)".into()] } else { vec![self.cfg.licence.clone()] } }
}

impl ImageGen for Hosted {
    fn id(&self) -> String { format!("hosted-image:{}", self.cfg.model) }
    fn generate(&self, r: &ImageReq) -> Result<Generated, ProviderError> {
        let resp = self.post("/v1/images/generations", &json!({"model": self.cfg.model, "prompt": r.prompt, "size": format!("{}x{}", r.width, r.height), "n": 1, "response_format": "b64_json"}))?;
        let v: Value = resp.into_json().map_err(|e| ProviderError { msg: format!("bad response: {e}"), retryable: false, status: None })?;
        let b64 = v["data"][0]["b64_json"].as_str().ok_or(ProviderError { msg: "the image service returned no b64_json image".into(), retryable: false, status: None })?;
        let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| ProviderError { msg: format!("bad image data: {e}"), retryable: false, status: None })?;
        let ext = if bytes.starts_with(&[0xFF, 0xD8]) { "jpg" } else { "png" };
        Ok(Generated { bytes, ext: ext.into(), model: self.cfg.model.clone(), version: "1".into(), usd: self.cfg.usd_per_unit, licence: self.licence() })
    }
}

impl Tts for Hosted {
    fn id(&self) -> String { format!("hosted-tts:{}", self.cfg.model) }
    fn languages(&self) -> Vec<String> { self.cfg.languages.clone() }
    fn synthesize(&self, r: &TtsReq) -> Result<Generated, ProviderError> {
        if !self.cfg.languages.is_empty() && !self.cfg.languages.iter().any(|l| l.eq_ignore_ascii_case(&r.language)) {
            return Err(super::capabilities::unavailable(&format!("text-to-speech for '{}'", r.language), &format!("This service is configured for: {}.", self.cfg.languages.join(", "))));
        }
        let resp = self.post("/v1/audio/speech", &json!({"model": self.cfg.model, "input": r.text, "voice": r.voice.clone().unwrap_or_else(|| self.cfg.voice.clone()), "response_format": "wav"}))?;
        let mut bytes = vec![];
        std::io::Read::read_to_end(&mut resp.into_reader(), &mut bytes).map_err(|e| ProviderError { msg: e.to_string(), retryable: true, status: None })?;
        if bytes.len() < 44 || &bytes[..4] != b"RIFF" { return Err(ProviderError { msg: "the speech service did not return a WAV file".into(), retryable: false, status: None }); }
        Ok(Generated { bytes, ext: "wav".into(), model: self.cfg.model.clone(), version: "1".into(), usd: self.cfg.usd_per_unit * (r.text.chars().count() as f64 / 1000.0), licence: self.licence() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// One-shot mock HTTP server: replies with (status, content-type, body) and returns the raw request.
    fn mock(code: u16, ctype: &'static str, body: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = vec![0u8; 65536]; let mut got = 0;
            loop { let n = s.read(&mut buf[got..]).unwrap(); got += n; let t = String::from_utf8_lossy(&buf[..got]).to_string(); if let Some(i) = t.find("\r\n\r\n") { let cl = t[..i].to_lowercase().split("content-length:").nth(1).and_then(|x| x.split("\r\n").next()).and_then(|x| x.trim().parse::<usize>().ok()).unwrap_or(0); if got >= i + 4 + cl { break; } } if n == 0 { break; } }
            let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = s.write_all(&body);
            String::from_utf8_lossy(&buf[..got]).to_string()
        });
        (url, h)
    }
    fn cfg(url: &str) -> HostedConfig { HostedConfig { base_url: url.into(), model: "img-1".into(), voice: "alloy".into(), languages: vec!["en".into()], usd_per_unit: 0.04, licence: "per-vendor-terms".into() } }

    #[test]
    fn image_contract_sends_prompt_size_and_bearer_and_decodes_b64() {
        let png = [0x89u8, b'P', b'N', b'G', 1, 2, 3];
        let body = json!({"data": [{"b64_json": base64::engine::general_purpose::STANDARD.encode(png)}]}).to_string().into_bytes();
        let (url, h) = mock(200, "application/json", body);
        let g = Hosted::with_key("image", cfg(&url), "sk-test-123").generate(&ImageReq { prompt: "a red city".into(), width: 1280, height: 720, ..Default::default() }).unwrap();
        let req = h.join().unwrap();
        assert!(req.starts_with("POST /v1/images/generations") && req.to_lowercase().contains("authorization: bearer sk-test-123"));
        assert!(req.contains("\"size\":\"1280x720\"") && req.contains("a red city") && req.contains("b64_json"));
        assert_eq!(g.bytes, png); assert_eq!(g.ext, "png"); assert_eq!(g.usd, 0.04);
    }

    #[test]
    fn errors_are_classified_and_the_key_is_never_in_them() {
        let (url, _h) = mock(429, "application/json", b"{\"error\":\"slow down\"}".to_vec());
        let e = Hosted::with_key("image", cfg(&url), "sk-secret-xyz").generate(&ImageReq::default()).unwrap_err();
        assert!(e.retryable && e.status == Some(429) && !e.msg.contains("sk-secret-xyz"));
        let (url, _h) = mock(401, "application/json", b"{\"error\":\"bad key\"}".to_vec());
        assert!(!Hosted::with_key("image", cfg(&url), "k").generate(&ImageReq::default()).unwrap_err().retryable);
        let (url, _h) = mock(200, "application/json", b"{\"data\":[]}".to_vec());
        assert!(Hosted::with_key("image", cfg(&url), "k").generate(&ImageReq::default()).unwrap_err().msg.contains("no b64_json"));
    }

    #[test]
    fn speech_contract_returns_wav_and_prices_per_thousand_characters() {
        let mut wav = b"RIFF".to_vec(); wav.extend(vec![0u8; 60]);
        let (url, h) = mock(200, "audio/wav", wav.clone());
        let g = Hosted::with_key("tts", cfg(&url), "k").synthesize(&TtsReq { text: "x".repeat(500), language: "en".into(), voice: None, rate: 0 }).unwrap();
        let req = h.join().unwrap();
        assert!(req.starts_with("POST /v1/audio/speech") && req.contains("\"voice\":\"alloy\"") && req.contains("\"response_format\":\"wav\""));
        assert_eq!(g.bytes, wav); assert!((g.usd - 0.02).abs() < 1e-9);
        let (url, _h) = mock(200, "audio/mpeg", vec![0u8; 100]);
        assert!(Hosted::with_key("tts", cfg(&url), "k").synthesize(&TtsReq { text: "hi".into(), language: "en".into(), voice: None, rate: 0 }).unwrap_err().msg.contains("WAV"));
    }

    #[test]
    fn unsupported_language_is_an_explicit_capability_error_without_a_network_call() {
        let e = Hosted::with_key("tts", cfg("http://127.0.0.1:1"), "k").synthesize(&TtsReq { text: "مرحبا".into(), language: "ar".into(), voice: None, rate: 0 }).unwrap_err();
        assert!(e.msg.starts_with("CapabilityUnavailable") && !e.retryable);
    }

    #[test]
    fn an_unpriced_remote_service_is_never_called() {
        let mut c = cfg("https://api.example.test"); c.usd_per_unit = 0.0;
        let e = Hosted::with_key("image", c, "k").generate(&ImageReq::default()).unwrap_err();
        assert!(e.msg.contains("no price") && !e.retryable);
    }

    #[test]
    fn config_rejects_insecure_urls_and_round_trips() {
        let db = Db::memory().unwrap();
        assert!(set_config(&db, "image", &cfg("http://example.com")).is_err());
        assert!(set_config(&db, "video", &cfg("https://x.test")).is_err());
        set_config(&db, "image", &cfg("https://api.example.test")).unwrap();
        assert_eq!(config(&db, "image").unwrap().model, "img-1");
        assert!(config(&db, "tts").is_none());
    }
}
