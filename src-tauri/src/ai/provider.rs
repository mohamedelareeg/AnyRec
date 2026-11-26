//! Provider layer (ADR-0004): one interface per capability with a descriptor (licence flags, cost model).
//! First implementation: `Llm` -> Anthropic Messages API. Keys come from the Windows credential store and are only read here.
use super::{db::Db, ledger, secrets::{self, Secret}};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct ProviderError { pub msg: String, pub retryable: bool, pub status: Option<u16> }

#[derive(Serialize, Clone, Debug)]
pub struct Descriptor { pub id: String, pub kind: String, pub models: Vec<String>, pub licence_flags: Vec<String>, pub local: bool, pub priced: bool }

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Msg { pub role: String, pub content: String }

#[derive(Clone, Debug, Default)]
pub struct LlmRequest { pub system: Option<String>, pub messages: Vec<Msg>, pub max_tokens: u32, pub temperature: Option<f32>, pub model: Option<String> }

#[derive(Debug, Clone, PartialEq)]
pub struct LlmResponse { pub text: String, pub input_tokens: u64, pub output_tokens: u64, pub model: String, pub stop_reason: Option<String> }

pub trait Llm: Send + Sync {
    fn descriptor(&self) -> Descriptor;
    fn health(&self) -> Result<(), ProviderError>;
    fn complete(&self, req: &LlmRequest) -> Result<LlmResponse, ProviderError>;
}

/// USD per million tokens. Prices are **configuration**, not code: until the user sets them, cost shows as unpriced (0) and tokens are still logged.
#[derive(Clone, Copy, Debug)]
pub struct Price { pub input_per_mtok: f64, pub output_per_mtok: f64 }

pub fn price_for(db: &Db, model: &str) -> Option<Price> {
    let (p, m) = super::llm::split(db, model);
    let v: Value = serde_json::from_str(&db.kv_get(&format!("price:{p}:{m}")).or_else(|| db.kv_get(&format!("price:{p}:*")))?).ok()?;
    Some(Price { input_per_mtok: v["in"].as_f64()?, output_per_mtok: v["out"].as_f64()? })
}

pub struct ClaudeLlm {
    pub base_url: String,
    pub default_model: String,
    key: Box<dyn Fn() -> Option<Secret> + Send + Sync>,
}

impl ClaudeLlm {
    pub fn new(default_model: &str) -> ClaudeLlm {
        ClaudeLlm { base_url: "https://api.anthropic.com".into(), default_model: default_model.into(), key: Box::new(|| secrets::get("anthropic").or_else(|| std::env::var("ANTHROPIC_API_KEY").ok().map(Secret::new))) }
    }
    pub fn with_key(base_url: &str, default_model: &str, key: &str) -> ClaudeLlm {
        let k = key.to_string();
        ClaudeLlm { base_url: base_url.into(), default_model: default_model.into(), key: Box::new(move || Some(Secret::new(k.clone()))) }
    }
}

impl Llm for ClaudeLlm {
    fn descriptor(&self) -> Descriptor {
        Descriptor { id: "anthropic".into(), kind: "llm".into(), models: vec![self.default_model.clone()], licence_flags: vec!["hosted-terms-of-service".into()], local: false, priced: false }
    }
    fn health(&self) -> Result<(), ProviderError> {
        if (self.key)().is_some() { Ok(()) } else { Err(ProviderError { msg: "no Anthropic API key configured".into(), retryable: false, status: None }) }
    }
    fn complete(&self, req: &LlmRequest) -> Result<LlmResponse, ProviderError> {
        let key = (self.key)().ok_or(ProviderError { msg: "no Anthropic API key configured".into(), retryable: false, status: None })?;
        let model = req.model.clone().unwrap_or_else(|| self.default_model.clone());
        let mut body = json!({ "model": model, "max_tokens": req.max_tokens.max(1), "messages": req.messages });
        if let Some(s) = &req.system { body["system"] = json!(s); }
        let resp = ureq::post(&format!("{}/v1/messages", self.base_url))
            .set("x-api-key", key.expose())
            .set("anthropic-version", "2023-06-01")
            .timeout(std::time::Duration::from_secs(120))
            .send_json(body);
        match resp {
            Ok(r) => {
                let v: Value = r.into_json().map_err(|e| ProviderError { msg: format!("bad response: {e}"), retryable: false, status: None })?;
                let text = v["content"].as_array().map(|a| a.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("")).unwrap_or_default();
                Ok(LlmResponse { text, input_tokens: v["usage"]["input_tokens"].as_u64().unwrap_or(0), output_tokens: v["usage"]["output_tokens"].as_u64().unwrap_or(0), model: v["model"].as_str().unwrap_or(&model).to_string(), stop_reason: v["stop_reason"].as_str().map(String::from) })
            }
            Err(ureq::Error::Status(code, r)) => {
                let detail = r.into_json::<Value>().ok().and_then(|v| v["error"]["message"].as_str().map(String::from)).unwrap_or_default();
                Err(ProviderError { msg: format!("HTTP {code}: {detail}"), retryable: code == 429 || code >= 500, status: Some(code) })
            }
            Err(e) => Err(ProviderError { msg: format!("network error: {e}"), retryable: true, status: None }),
        }
    }
}

impl ClaudeLlm {
    /// Streaming Messages request. `on_event` receives each server-sent event; returning false stops reading.
    pub fn stream(&self, body: &Value, on_event: &mut dyn FnMut(Value) -> bool) -> Result<(), ProviderError> {
        let key = (self.key)().ok_or(ProviderError { msg: "no Anthropic API key configured".into(), retryable: false, status: None })?;
        let mut req = ureq::post(&format!("{}/v1/messages", self.base_url))
            .set("x-api-key", key.expose())
            .set("anthropic-version", "2023-06-01")
            .timeout(std::time::Duration::from_secs(600));
        if body.get("fallbacks").is_some() { req = req.set("anthropic-beta", "server-side-fallback-2026-07-01"); }
        let resp = match req.send_json(body.clone()) {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => {
                let detail = r.into_json::<Value>().ok().and_then(|v| v["error"]["message"].as_str().map(String::from)).unwrap_or_default();
                return Err(ProviderError { msg: format!("HTTP {code}: {detail}"), retryable: code == 429 || code >= 500, status: Some(code) });
            }
            Err(e) => return Err(ProviderError { msg: format!("network error: {e}"), retryable: true, status: None }),
        };
        for line in std::io::BufRead::lines(std::io::BufReader::new(resp.into_reader())) {
            let line = line.map_err(|e| ProviderError { msg: format!("the stream was interrupted: {e}"), retryable: true, status: None })?;
            if let Some(v) = line.strip_prefix("data:").and_then(|d| serde_json::from_str::<Value>(d.trim()).ok()) { if !on_event(v) { break; } }
        }
        Ok(())
    }
}

/// Complete and record the cost. Returns (response, usd) where usd is 0 when no price is configured for the model.
pub fn complete_and_bill(db: &Db, llm: &dyn Llm, run_id: Option<&str>, req: &LlmRequest) -> Result<(LlmResponse, f64), ProviderError> {
    let d = llm.descriptor();
    let asked = req.model.clone().or_else(|| d.models.first().cloned()).unwrap_or_default();
    super::hooks::run(db, "llm.pre_call", &mut json!({"model": asked, "local": d.local})).map_err(|msg| ProviderError { msg, retryable: false, status: None })?;
    let r = llm.complete(req)?;
    // if another model answered and it has no price, bill it at the price of the model that was asked for
    let usd = if d.local { None } else { price_for(db, &super::llm::join(&d.id, &r.model)).or_else(|| price_for(db, &asked)) }.map(|p| (r.input_tokens as f64 * p.input_per_mtok + r.output_tokens as f64 * p.output_per_mtok) / 1_000_000.0).unwrap_or(0.0);
    let _ = ledger::record(db, run_id, &llm.descriptor().id, &r.model, "llm", &json!({"input_tokens": r.input_tokens, "output_tokens": r.output_tokens, "priced": usd > 0.0}), usd);
    Ok((r, usd))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Tiny HTTP server that answers each connection with a canned reply and returns the raw request for inspection.
    fn mock(replies: Vec<(u16, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = vec![];
            for (code, body) in replies {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = vec![0u8; 16384];
                let mut got = 0;
                loop { let n = s.read(&mut buf[got..]).unwrap(); got += n; let t = String::from_utf8_lossy(&buf[..got]).to_string(); if let Some(i) = t.find("\r\n\r\n") { let cl = t[..i].to_lowercase().split("content-length:").nth(1).and_then(|x| x.split("\r\n").next()).and_then(|x| x.trim().parse::<usize>().ok()).unwrap_or(0); if got >= i + 4 + cl { break; } } if n == 0 { break; } }
                seen.push(String::from_utf8_lossy(&buf[..got]).to_string());
                let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
            seen
        });
        (url, h)
    }
    fn req(p: &str) -> LlmRequest { LlmRequest { system: Some("be brief".into()), messages: vec![Msg { role: "user".into(), content: p.into() }], max_tokens: 64, ..Default::default() } }

    const OK: &str = r#"{"id":"msg_1","type":"message","role":"assistant","model":"claude-test","content":[{"type":"text","text":"Hello "},{"type":"text","text":"Mars"}],"stop_reason":"end_turn","usage":{"input_tokens":12,"output_tokens":7}}"#;

    #[test]
    fn contract_parses_text_usage_and_sends_auth_headers() {
        let (url, h) = mock(vec![(200, OK.into())]);
        let llm = ClaudeLlm::with_key(&url, "claude-test", "sk-fake");
        let r = llm.complete(&req("say hi")).unwrap();
        assert_eq!(r, LlmResponse { text: "Hello Mars".into(), input_tokens: 12, output_tokens: 7, model: "claude-test".into(), stop_reason: Some("end_turn".into()) });
        let raw = h.join().unwrap().remove(0).to_lowercase();
        assert!(raw.starts_with("post /v1/messages"), "{raw}");
        assert!(raw.contains("x-api-key: sk-fake") && raw.contains("anthropic-version: 2023-06-01"));
        assert!(raw.contains("\"system\":\"be brief\"") && raw.contains("say hi"));
    }

    #[test]
    fn errors_are_classified_retryable_or_fatal() {
        let (url, h) = mock(vec![(429, r#"{"error":{"message":"slow down"}}"#.into()), (400, r#"{"error":{"message":"bad"}}"#.into()), (529, "{}".into())]);
        let llm = ClaudeLlm::with_key(&url, "m", "k");
        let e1 = llm.complete(&req("x")).unwrap_err();
        let e2 = llm.complete(&req("x")).unwrap_err();
        let e3 = llm.complete(&req("x")).unwrap_err();
        assert!(e1.retryable && e1.status == Some(429) && e1.msg.contains("slow down"));
        assert!(!e2.retryable && e2.status == Some(400));
        assert!(e3.retryable && e3.status == Some(529));
        let _ = h.join();
    }

    #[test]
    fn missing_key_is_a_clear_non_retryable_error() {
        let llm = ClaudeLlm { base_url: "http://127.0.0.1:1".into(), default_model: "m".into(), key: Box::new(|| None) };
        let e = llm.complete(&req("x")).unwrap_err();
        assert!(!e.retryable && e.msg.contains("API key"));
        assert!(llm.health().is_err());
    }

    #[test]
    fn billing_uses_configured_prices_and_logs_tokens_even_when_unpriced() {
        let db = Db::memory().unwrap();
        let (url, h) = mock(vec![(200, OK.into()), (200, OK.into())]);
        let llm = ClaudeLlm::with_key(&url, "claude-test", "k");
        // unpriced: refused before any request is made
        assert!(complete_and_bill(&db, &llm, Some("run1"), &req("a")).unwrap_err().msg.contains("no price"));
        db.kv_set("price:anthropic:claude-test", r#"{"in": 3.0, "out": 15.0}"#).unwrap();
        complete_and_bill(&db, &llm, Some("run0"), &req("a")).unwrap();
        // priced via configuration
        db.kv_set("price:anthropic:claude-test", r#"{"in": 3.0, "out": 15.0}"#).unwrap();
        let (_, usd) = complete_and_bill(&db, &llm, Some("run1"), &req("b")).unwrap();
        assert!((usd - (12.0 * 3.0 + 7.0 * 15.0) / 1e6).abs() < 1e-12);
        let s = ledger::spent(&db, Some("run1"));
        assert!((s.job - usd).abs() < 1e-12);
        assert_eq!(ledger::recent(&db, 10).len(), 2, "the refused call spent and logged nothing");
        let _ = h.join();
    }

    /// Real API call. Skipped unless ANTHROPIC_API_KEY is set: `ANTHROPIC_API_KEY=... cargo test live_anthropic -- --ignored`.
    #[test]
    #[ignore]
    fn live_anthropic_round_trip() {
        let Ok(k) = std::env::var("ANTHROPIC_API_KEY") else { panic!("ANTHROPIC_API_KEY not set - live test not run"); };
        let llm = ClaudeLlm::with_key("https://api.anthropic.com", &std::env::var("ANTHROPIC_MODEL").unwrap_or("claude-sonnet-5-5".into()), &k);
        let r = llm.complete(&req("Reply with the single word: pong")).unwrap();
        assert!(r.text.to_lowercase().contains("pong"), "{r:?}");
    }
}
