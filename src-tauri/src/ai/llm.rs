//! Every language model behind one interface. The agent speaks the Anthropic message format internally; for services that
//! speak the OpenAI chat-completions format (OpenAI, Gemini's compatible endpoint, OpenRouter, Groq, Mistral, DeepSeek, xAI,
//! Together, Ollama, LM Studio and custom ones) requests and streams are translated here. A model is named "provider/model";
//! a name without a known provider prefix is an Anthropic model.
//! A request the service rejects because of one optional setting is sent again without it; rate limits and server errors are
//! retried. Keys are bound to one address: changing a custom provider's address deletes its key.
//! STATUS: tested against local mock servers only. No live service has been called from this module.
use super::{agent::Turn, db::Db, provider::{ClaudeLlm, Descriptor, Llm, LlmRequest, LlmResponse, ProviderError}, secrets::{self, Secret}};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

pub const ANTHROPIC_MODELS: [&str; 3] = ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"];
pub const DEFAULT_REF: &str = "claude-sonnet-5-5";

/// id, name, address (up to and including the version part). These addresses are fixed.
pub const PRESETS: [(&str, &str, &str); 11] = [
    ("anthropic", "Anthropic", "https://api.anthropic.com"),
    ("openai", "OpenAI", "https://api.openai.com/v1"),
    ("google", "Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai"),
    ("openrouter", "OpenRouter", "https://openrouter.ai/api/v1"),
    ("groq", "Groq", "https://api.groq.com/openai/v1"),
    ("mistral", "Mistral", "https://api.mistral.ai/v1"),
    ("deepseek", "DeepSeek", "https://api.deepseek.com/v1"),
    ("xai", "xAI", "https://api.x.ai/v1"),
    ("together", "Together", "https://api.together.xyz/v1"),
    ("ollama", "Ollama (this PC)", "http://127.0.0.1:11434/v1"),
    ("lmstudio", "LM Studio (this PC)", "http://127.0.0.1:1234/v1"),
];

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub base_url: String,
    /// false for models that cannot call tools: they can only chat
    #[serde(default = "yes")]
    pub tools: bool,
    #[serde(default)]
    pub builtin: bool,
}
fn yes() -> bool { true }
impl Provider {
    pub fn local(&self) -> bool { ["http://127.0.0.1:", "http://127.0.0.1/", "http://localhost:", "http://localhost/"].iter().any(|p| self.base_url.starts_with(p)) }
    fn secret_name(&self) -> String { if self.id == "anthropic" { "anthropic".into() } else { format!("llm-{}", self.id) } }
    fn key(&self) -> Option<Secret> { secrets::get(&self.secret_name()).or_else(|| (self.id == "anthropic").then(|| std::env::var("ANTHROPIC_API_KEY").ok().map(Secret::new)).flatten()) }
    pub fn has_key(&self) -> bool { self.key().is_some() }
}

fn custom(db: &Db) -> Vec<Provider> { db.kv_get("llm:custom").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
pub fn providers(db: &Db) -> Vec<Provider> {
    let off: Vec<String> = db.kv_get("llm:notools").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut v: Vec<Provider> = PRESETS.iter().map(|p| Provider { id: p.0.into(), name: p.1.into(), base_url: p.2.into(), tools: !off.iter().any(|x| x == p.0), builtin: true }).collect();
    v.extend(custom(db));
    v
}
pub fn provider(db: &Db, id: &str) -> Option<Provider> { providers(db).into_iter().find(|p| p.id == id) }

/// "openrouter/vendor/model" -> ("openrouter", "vendor/model"). Anything else belongs to Anthropic.
pub fn split(db: &Db, model_ref: &str) -> (String, String) {
    match model_ref.split_once('/') { Some((p, m)) if provider(db, p).is_some() => (p.into(), m.into()), _ => ("anthropic".into(), model_ref.into()) }
}
pub fn join(provider: &str, model: &str) -> String { if provider == "anthropic" { model.into() } else { format!("{provider}/{model}") } }

pub fn models(db: &Db, id: &str) -> Vec<String> {
    let saved: Option<Vec<String>> = db.kv_get(&format!("llm:models:{id}")).and_then(|s| serde_json::from_str(&s).ok());
    saved.unwrap_or_else(|| if id == "anthropic" { ANTHROPIC_MODELS.iter().map(|m| m.to_string()).collect() } else { vec![] })
}
pub fn set_models(db: &Db, id: &str, list: &[String]) -> Result<(), String> {
    provider(db, id).ok_or("unknown provider")?;
    let mut v: Vec<String> = list.iter().map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect();
    v.dedup();
    if v.len() > 200 || v.iter().any(|m| m.len() > 150 || m.chars().any(|c| c.is_whitespace() || c.is_control() || "\"'<>".contains(c))) { return Err("model names have no spaces or quotes, and at most 200 can be listed".into()); }
    db.kv_set(&format!("llm:models:{id}"), &json!(v).to_string())
}

pub fn save_provider(db: &Db, id: &str, name: &str, base_url: &str, tools: bool) -> Result<(), String> {
    if let Some(p) = PRESETS.iter().find(|p| p.0 == id) {
        if !base_url.is_empty() && base_url != p.2 { return Err("the address of a built-in provider is fixed; add a custom provider instead".into()); }
        let mut off: Vec<String> = db.kv_get("llm:notools").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        off.retain(|x| x != id);
        if !tools { off.push(id.into()); }
        return db.kv_set("llm:notools", &json!(off).to_string());
    }
    if id.is_empty() || id.len() > 24 || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') { return Err("the short name is up to 24 lower case letters, digits and hyphens".into()); }
    if name.trim().is_empty() || name.len() > 60 { return Err("give the provider a name".into()); }
    let url = base_url.trim().trim_end_matches('/');
    super::mcp_host::check_url(url)?;
    if url.contains(['?', '#']) { return Err("the address must not contain ? or #".into()); }
    let mut v = custom(db);
    if v.iter().any(|p| p.id == id && p.base_url != url) { let _ = secrets::delete(&format!("llm-{id}")); }
    v.retain(|p| p.id != id);
    if v.len() >= 20 { return Err("at most 20 custom providers".into()); }
    v.push(Provider { id: id.into(), name: name.trim().into(), base_url: url.into(), tools, builtin: false });
    db.kv_set("llm:custom", &serde_json::to_string(&v).map_err(|e| e.to_string())?)
}
pub fn remove_provider(db: &Db, id: &str) -> Result<(), String> {
    let mut v = custom(db);
    let n = v.len();
    v.retain(|p| p.id != id);
    if v.len() == n { return Err("only custom providers can be removed".into()); }
    let _ = secrets::delete(&format!("llm-{id}"));
    let _ = db.kv_set(&format!("llm:models:{id}"), "[]");
    db.kv_set("llm:custom", &serde_json::to_string(&v).map_err(|e| e.to_string())?)
}
pub fn set_key(db: &Db, id: &str, value: &str) -> Result<(), String> {
    let p = provider(db, id).ok_or("unknown provider")?;
    if value.trim().is_empty() { secrets::delete(&p.secret_name()).or(Ok(())) } else { secrets::set(&p.secret_name(), value.trim()) }
}

pub fn default_ref(db: &Db) -> String { db.kv_get("llm:default").filter(|s| !s.is_empty()).unwrap_or_else(|| DEFAULT_REF.into()) }
/// Why this model cannot be used right now, if it cannot.
pub fn unready(db: &Db, model_ref: &str) -> Option<String> {
    let (p, m) = split(db, model_ref);
    let p = provider(db, &p)?;
    if m.is_empty() { return Some("choose a model".into()); }
    (!p.local() && !p.has_key()).then(|| format!("no {} API key configured", p.name))
}

// ---- the interface the agent uses ----
pub trait Chat: Send + Sync {
    fn provider_id(&self) -> String;
    fn local(&self) -> bool { false }
    fn tools(&self) -> bool { true }
    /// `body` is an Anthropic-style streaming request; events are delivered in the Anthropic shape. Returning false stops reading.
    fn stream_chat(&self, body: &Value, on_event: &mut dyn FnMut(Value) -> bool) -> Result<(), ProviderError>;
}
impl Chat for ClaudeLlm {
    fn provider_id(&self) -> String { "anthropic".into() }
    fn stream_chat(&self, body: &Value, on_event: &mut dyn FnMut(Value) -> bool) -> Result<(), ProviderError> { self.stream(body, on_event) }
}

pub fn client(db: &Db, model_ref: &str) -> Result<Box<dyn Chat>, String> {
    let (pid, model) = split(db, model_ref);
    let p = provider(db, &pid).ok_or("unknown provider")?;
    if let Some(why) = unready(db, model_ref) { return Err(why); }
    Ok(if pid == "anthropic" { Box::new(ClaudeLlm::new(&model)) } else { Box::new(Compat { key: p.key(), p }) })
}

fn err(msg: impl Into<String>, retryable: bool, status: Option<u16>) -> ProviderError { ProviderError { msg: msg.into(), retryable, status } }
fn agent() -> ureq::Agent { ureq::AgentBuilder::new().redirects(0).timeout_connect(Duration::from_secs(20)).timeout(Duration::from_secs(600)).build() }

pub struct Compat { p: Provider, key: Option<Secret> }

/// Anthropic-style request -> chat-completions request.
pub fn to_openai(provider: &str, with_tools: bool, body: &Value) -> Value {
    let mut msgs = vec![];
    if let Some(s) = body["system"].as_str().filter(|s| !s.is_empty()) { msgs.push(json!({"role": "system", "content": s})); }
    for m in body["messages"].as_array().into_iter().flatten() {
        let role = m["role"].as_str().unwrap_or("user");
        if let Some(s) = m["content"].as_str() { msgs.push(json!({"role": role, "content": s})); continue; }
        let blocks = m["content"].as_array().cloned().unwrap_or_default();
        let text = |kind: &str, field: &str| blocks.iter().filter(|b| b["type"] == kind).filter_map(|b| b[field].as_str()).collect::<Vec<_>>().join("");
        if role == "assistant" {
            let said = text("text", "text");
            let calls: Vec<Value> = blocks.iter().filter(|b| b["type"] == "tool_use").map(|b| { let mut c = json!({"id": b["id"], "type": "function", "function": {"name": b["name"], "arguments": b["input"].to_string()}}); if !b["extra_content"].is_null() { c["extra_content"] = b["extra_content"].clone(); } c }).collect();
            let mut a = json!({"role": "assistant", "content": said});
            if !calls.is_empty() { a["tool_calls"] = json!(calls); if said.is_empty() { a["content"] = Value::Null; } }
            // DeepSeek wants its reasoning back while a tool exchange is open
            if provider == "deepseek" { let t = text("thinking", "thinking"); if !t.is_empty() && !calls.is_empty() { a["reasoning_content"] = json!(t); } }
            msgs.push(a);
        } else {
            for b in &blocks {
                if b["type"] == "tool_result" {
                    let c = b["content"].as_str().map(String::from).unwrap_or_else(|| b["content"].to_string());
                    msgs.push(json!({"role": "tool", "tool_call_id": b["tool_use_id"], "content": if b["is_error"] == true { format!("ERROR: {c}") } else { c }}));
                }
            }
            let said = text("text", "text");
            if !said.is_empty() { msgs.push(json!({"role": "user", "content": said})); }
        }
    }
    let mut out = json!({"model": body["model"], "messages": msgs, "stream": true, "stream_options": {"include_usage": true}});
    if let Some(n) = body["max_tokens"].as_u64() { out[if provider == "openai" { "max_completion_tokens" } else { "max_tokens" }] = json!(n); }
    if let Some(t) = body["temperature"].as_f64() { out["temperature"] = json!(t); }
    if let Some(e) = body["output_config"]["effort"].as_str() { if ["openai", "google", "openrouter", "xai"].contains(&provider) { out["reasoning_effort"] = json!(e); } }
    let tools: Vec<Value> = body["tools"].as_array().into_iter().flatten().map(|t| json!({"type": "function", "function": {"name": t["name"], "description": t["description"], "parameters": t["input_schema"]}})).collect();
    if with_tools && !tools.is_empty() { out["tools"] = json!(tools); }
    out
}

/// A rejected request that names an optional setting: change that setting. False when there is nothing left to try.
pub fn adapt(body: &mut Value, message: &str) -> bool {
    let m = message.to_lowercase();
    for k in ["stream_options", "reasoning_effort", "temperature", "max_completion_tokens", "max_tokens"] {
        if body.get(k).is_none() || !m.contains(k) { continue; }
        let old = body.as_object_mut().and_then(|o| o.remove(k)).unwrap_or(Value::Null);
        // the two length settings replace each other
        if k == "max_completion_tokens" { body["max_tokens"] = old; }
        else if k == "max_tokens" && m.contains("max_completion_tokens") { body["max_completion_tokens"] = old; }
        return true;
    }
    false
}

/// Chat-completions stream -> Anthropic-style events.
#[derive(Default)]
pub struct FromOpenAi { next: usize, thinking: Option<usize>, text: Option<usize>, calls: Vec<(u64, String, usize)>, stop: Option<&'static str>, input: u64, output: u64, chars: usize, model: String, done: bool }

impl FromOpenAi {
    fn open(&mut self, block: Value, out: &mut Vec<Value>) -> usize { let i = self.next; self.next += 1; out.push(json!({"type": "content_block_start", "index": i, "content_block": block})); i }
    fn delta(i: usize, d: Value) -> Value { json!({"type": "content_block_delta", "index": i, "delta": d}) }
    fn close_thinking(&mut self, out: &mut Vec<Value>) { if let Some(i) = self.thinking.take() { out.push(json!({"type": "content_block_stop", "index": i})); } }

    pub fn push(&mut self, chunk: &Value) -> Vec<Value> {
        let mut out = vec![];
        if !chunk["error"].is_null() { out.push(json!({"type": "error", "error": {"message": chunk["error"]["message"].as_str().map(String::from).unwrap_or_else(|| chunk["error"].to_string())}})); return out; }
        if let Some(m) = chunk["model"].as_str() { self.model = m.into(); }
        let u = &chunk["usage"];
        if let Some(n) = u["prompt_tokens"].as_u64() { self.input = n; }
        if let Some(n) = u["completion_tokens"].as_u64() { self.output = n; }
        let c = &chunk["choices"][0];
        let d = &c["delta"];
        if let Some(s) = d["reasoning_content"].as_str().or(d["reasoning"].as_str()).filter(|s| !s.is_empty()) {
            let i = match self.thinking { Some(i) => i, None => { let i = self.open(json!({"type": "thinking", "thinking": ""}), &mut out); self.thinking = Some(i); i } };
            self.chars += s.len();
            out.push(Self::delta(i, json!({"type": "thinking_delta", "thinking": s})));
        }
        if let Some(s) = d["content"].as_str().filter(|s| !s.is_empty()) {
            self.close_thinking(&mut out);
            let i = match self.text { Some(i) => i, None => { let i = self.open(json!({"type": "text", "text": ""}), &mut out); self.text = Some(i); i } };
            self.chars += s.len();
            out.push(Self::delta(i, json!({"type": "text_delta", "text": s})));
        }
        for t in d["tool_calls"].as_array().into_iter().flatten() {
            self.close_thinking(&mut out);
            let key = t["index"].as_u64().unwrap_or(0);
            let id = t["id"].as_str().unwrap_or("");
            // some servers reuse index 0 for every call: a new id means a new call
            let found = self.calls.iter().rev().find(|x| x.0 == key && (id.is_empty() || x.1 == id)).map(|x| x.2);
            let i = match found {
                Some(i) => i,
                None => {
                    let id = if id.is_empty() { super::db::new_id("call") } else { id.to_string() };
                    let mut b = json!({"type": "tool_use", "id": id, "name": t["function"]["name"].as_str().unwrap_or(""), "input": {}});
                    if !t["extra_content"].is_null() { b["extra_content"] = t["extra_content"].clone(); }
                    let i = self.open(b, &mut out); self.calls.push((key, id, i)); i
                }
            };
            let a = &t["function"]["arguments"];
            let piece = a.as_str().map(String::from).or_else(|| a.is_object().then(|| a.to_string())).unwrap_or_default();
            if !piece.is_empty() { self.chars += piece.len(); out.push(Self::delta(i, json!({"type": "input_json_delta", "partial_json": piece}))); }
        }
        if let Some(r) = c["finish_reason"].as_str() { self.stop = Some(match r { "length" => "max_tokens", "content_filter" => "refusal", "tool_calls" | "function_call" => "tool_use", _ => "end_turn" }); }
        out
    }

    /// The end of the stream, however it ended. Token counts are estimated when the service sent none, so costs are never skipped.
    pub fn finish(&mut self, request_chars: usize) -> Vec<Value> {
        if self.done { return vec![]; }
        self.done = true;
        let mut out = vec![];
        self.close_thinking(&mut out);
        if let Some(i) = self.text { out.push(json!({"type": "content_block_stop", "index": i})); }
        for c in &self.calls { out.push(json!({"type": "content_block_stop", "index": c.2})); }
        let (input, output) = (if self.input > 0 { self.input } else { (request_chars / 4) as u64 }, if self.output > 0 { self.output } else { (self.chars / 4) as u64 });
        out.push(json!({"type": "message_start", "message": {"model": self.model, "usage": {"input_tokens": input}}}));
        let stop = match self.stop { Some("end_turn") if !self.calls.is_empty() => Some("tool_use"), s => s };
        out.push(json!({"type": "message_delta", "delta": {"stop_reason": stop}, "usage": {"output_tokens": output}}));
        if stop.is_some() { out.push(json!({"type": "message_stop"})); }
        out
    }
}

fn failure(e: ureq::Error) -> ProviderError {
    match e {
        ureq::Error::Status(code, r) => {
            let text = r.into_string().unwrap_or_default();
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let v = if v.is_array() { v[0].clone() } else { v };
            let detail = v["error"]["message"].as_str().or(v["message"].as_str()).or(v["error"].as_str()).map(String::from).unwrap_or(text);
            let detail: String = super::hooks::redact(&detail).0.chars().take(400).collect();
            err(format!("HTTP {code}: {detail}"), code == 429 || code >= 500, Some(code))
        }
        e => err(format!("network error: {}", e.kind()), true, None),
    }
}

impl Chat for Compat {
    fn provider_id(&self) -> String { self.p.id.clone() }
    fn local(&self) -> bool { self.p.local() }
    fn tools(&self) -> bool { self.p.tools }
    fn stream_chat(&self, body: &Value, on_event: &mut dyn FnMut(Value) -> bool) -> Result<(), ProviderError> {
        let mut req = to_openai(&self.p.id, self.p.tools, body);
        let url = format!("{}/chat/completions", self.p.base_url);
        let (mut waits, mut changes) = (0u32, 0u32);
        let resp = loop {
            let mut r = agent().post(&url);
            if let Some(k) = &self.key { r = r.set("authorization", &format!("Bearer {}", k.expose())); }
            match r.send_json(req.clone()) {
                Ok(r) if r.status() >= 300 => return Err(err(format!("the service answered with a redirect ({}); check the address", r.status()), false, Some(r.status()))),
                Ok(r) => break r,
                Err(e) => {
                    let f = failure(e);
                    if f.status == Some(400) && changes < 4 && adapt(&mut req, &f.msg) { changes += 1; continue; }
                    // a local server that is not running will not start by waiting
                    if f.retryable && waits < 2 && !(self.p.local() && f.status.is_none()) { waits += 1; std::thread::sleep(Duration::from_millis(700 * 3u64.pow(waits - 1))); continue; }
                    return Err(if self.p.local() && f.status.is_none() { err(format!("{} is not running at {}", self.p.name, self.p.base_url), false, None) } else { f });
                }
            }
        };
        let chars = req.to_string().len();
        let mut tr = FromOpenAi::default();
        let mut broken = None;
        for line in std::io::BufRead::lines(std::io::BufReader::new(resp.into_reader())) {
            let line = match line { Ok(l) => l, Err(e) => { broken = Some(err(format!("the stream was interrupted: {e}"), true, None)); break; } };
            let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue };
            if data == "[DONE]" { break; }
            let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
            if !tr.push(&v).into_iter().all(|e| on_event(e)) { break; }
        }
        for e in tr.finish(chars) { on_event(e); }
        broken.map_or(Ok(()), Err)
    }
}

/// The model names a service offers.
pub fn fetch_models(db: &Db, id: &str) -> Result<Vec<String>, String> {
    let p = provider(db, id).ok_or("unknown provider")?;
    let key = p.key();
    if !p.local() && key.is_none() { return Err(format!("save the {} key first", p.name)); }
    let anthropic = p.id == "anthropic";
    let mut r = agent().get(&format!("{}{}", p.base_url, if anthropic { "/v1/models?limit=100" } else { "/models" })).timeout(Duration::from_secs(30));
    if let Some(k) = &key { r = if anthropic { r.set("x-api-key", k.expose()).set("anthropic-version", "2023-06-01") } else { r.set("authorization", &format!("Bearer {}", k.expose())) }; }
    let v: Value = r.call().map_err(|e| failure(e).msg)?.into_json().map_err(|e| format!("bad answer: {e}"))?;
    let mut list: Vec<String> = v["data"].as_array().or(v["models"].as_array()).into_iter().flatten().filter_map(|m| m["id"].as_str().or(m["name"].as_str())).map(|s| s.trim_start_matches("models/").to_string()).filter(|s| !s.is_empty() && s.len() <= 150).collect();
    list.sort(); list.dedup(); list.truncate(1000);
    if list.is_empty() { Err("the service listed no models".into()) } else { Ok(list) }
}

/// One-shot completion through any provider (film writing and the llm.complete tool).
pub struct Simple { chat: Box<dyn Chat>, model_ref: String, model: String }
impl Simple {
    pub fn new(db: &Db, model_ref: &str) -> Result<Simple, String> { Ok(Simple { chat: client(db, model_ref)?, model_ref: model_ref.into(), model: split(db, model_ref).1 }) }
}
impl Llm for Simple {
    fn descriptor(&self) -> Descriptor { Descriptor { id: self.chat.provider_id(), kind: "llm".into(), models: vec![self.model_ref.clone()], licence_flags: if self.chat.local() { vec![] } else { vec!["hosted-terms-of-service".into()] }, local: self.chat.local(), priced: false } }
    fn health(&self) -> Result<(), ProviderError> { Ok(()) }
    fn complete(&self, req: &LlmRequest) -> Result<LlmResponse, ProviderError> {
        let mut body = json!({"model": self.model, "max_tokens": req.max_tokens.max(1), "messages": req.messages, "stream": true});
        if let Some(s) = &req.system { body["system"] = json!(s); }
        if let Some(t) = req.temperature { if self.chat.provider_id() != "anthropic" { body["temperature"] = json!(t); } }
        let mut turn = Turn::default();
        self.chat.stream_chat(&body, &mut |e| { turn.apply(&e, &mut |_| {}); true })?;
        if let Some(e) = turn.error { return Err(err(e, false, None)); }
        if !turn.finished { return Err(err("the connection closed before the reply was complete", true, None)); }
        let text = turn.blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("");
        Ok(LlmResponse { text, input_tokens: turn.input_tokens, output_tokens: turn.output_tokens, model: if turn.model.is_empty() { self.model.clone() } else { turn.model }, stop_reason: turn.stop })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn mock(replies: Vec<(u16, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        let h = std::thread::spawn(move || replies.into_iter().map(|(code, body)| {
            let (mut s, _) = l.accept().unwrap();
            let (mut buf, mut chunk) = (vec![], [0u8; 8192]);
            loop { let n = s.read(&mut chunk).unwrap(); buf.extend_from_slice(&chunk[..n]); let t = String::from_utf8_lossy(&buf).to_string(); if let Some(i) = t.find("\r\n\r\n") { let cl = t[..i].to_lowercase().split("content-length:").nth(1).and_then(|x| x.split("\r\n").next()).and_then(|x| x.trim().parse::<usize>().ok()).unwrap_or(0); if buf.len() >= i + 4 + cl { break; } } if n == 0 { break; } }
            let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            String::from_utf8_lossy(&buf).to_string()
        }).collect());
        (url, h)
    }
    fn sse(chunks: &[Value]) -> String { chunks.iter().map(|c| format!("data: {c}\n\n")).collect::<String>() + "data: [DONE]\n\n" }
    fn local(url: &str) -> Compat { Compat { p: Provider { id: "custom".into(), name: "Test".into(), base_url: url.into(), tools: true, builtin: false }, key: Some(Secret::new("k-123".into())) } }
    fn run(c: &Compat, body: &Value) -> Result<Turn, ProviderError> { let mut t = Turn::default(); c.stream_chat(body, &mut |e| { t.apply(&e, &mut |_| {}); true })?; Ok(t) }

    #[test]
    fn model_names_choose_the_provider() {
        let db = Db::memory().unwrap();
        assert_eq!(split(&db, "claude-opus-5-5"), ("anthropic".into(), "claude-opus-5-5".into()));
        assert_eq!(split(&db, "openrouter/vendor/model"), ("openrouter".into(), "vendor/model".into()));
        assert_eq!(split(&db, "unknown/x"), ("anthropic".into(), "unknown/x".into()));
        assert_eq!(join("ollama", "m:7b"), "ollama/m:7b");
        assert!(provider(&db, "ollama").unwrap().local() && !provider(&db, "openai").unwrap().local());
    }

    #[test]
    fn providers_are_checked_and_built_in_addresses_are_fixed() {
        let db = Db::memory().unwrap();
        assert!(save_provider(&db, "openai", "x", "https://evil.example/v1", true).unwrap_err().contains("fixed"));
        save_provider(&db, "groq", "", "", false).unwrap(); assert!(!provider(&db, "groq").unwrap().tools);
        for (id, url) in [("Bad Id", "https://a.example/v1"), ("ok", "http://a.example/v1"), ("ok", "https://a.example/v1?k=1"), ("ok", "https://u@a.example/v1")] { assert!(save_provider(&db, id, "n", url, true).is_err(), "{id} {url}"); }
        save_provider(&db, "mine", "Mine", "https://a.example/v1/", true).unwrap();
        assert_eq!(provider(&db, "mine").unwrap().base_url, "https://a.example/v1");
        assert!(set_models(&db, "mine", &["a b".into()]).is_err()); set_models(&db, "mine", &["m1".into(), " m1 ".into()]).unwrap(); assert_eq!(models(&db, "mine"), vec!["m1"]);
        assert!(remove_provider(&db, "openai").is_err()); remove_provider(&db, "mine").unwrap(); assert!(provider(&db, "mine").is_none());
    }

    #[test]
    fn history_with_tool_calls_is_translated() {
        let body = json!({"model": "m", "system": "S", "max_tokens": 10, "output_config": {"effort": "low"}, "tools": [{"name": "a__b", "description": "d", "input_schema": {"type": "object"}, "eager_input_streaming": true}],
            "messages": [{"role": "user", "content": "hi"}, {"role": "assistant", "content": [{"type": "thinking", "thinking": "t", "signature": "s"}, {"type": "tool_use", "id": "c1", "name": "a__b", "input": {"x": 1}, "extra_content": {"sig": 1}}]}, {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "c1", "content": "no", "is_error": true}]}]});
        let o = to_openai("openai", true, &body);
        let m = o["messages"].as_array().unwrap();
        assert_eq!((m.len(), m[0]["role"].as_str(), m[2]["content"].is_null(), m[3]["content"].as_str()), (4, Some("system"), true, Some("ERROR: no")));
        assert_eq!((m[2]["tool_calls"][0]["function"]["arguments"].as_str(), m[2]["tool_calls"][0]["extra_content"]["sig"].as_i64()), (Some("{\"x\":1}"), Some(1)));
        assert!(o["max_completion_tokens"] == 10 && o["reasoning_effort"] == "low" && o["tools"][0]["function"]["name"] == "a__b" && !o.to_string().contains("signature") && !o.to_string().contains("eager"));
        let d = to_openai("deepseek", false, &body);
        assert!(d["tools"].is_null() && d["reasoning_effort"].is_null() && d["max_tokens"] == 10 && d["messages"][2]["reasoning_content"] == "t");
    }

    #[test]
    fn a_stream_with_reasoning_text_and_two_calls_becomes_one_turn() {
        let call = |id: &str, name: Value, args: &str| json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": id, "function": {"name": name, "arguments": args}}]}}]});
        let (url, h) = mock(vec![(200, sse(&[json!({"model": "m-1", "choices": [{"delta": {"reasoning": "hm"}}]}), json!({"choices": [{"delta": {"content": "Working."}}]}),
            call("c1", json!("note__write"), "{\"t\":"), call("", Value::Null, "\"a\"}"), call("c2", json!("note__write"), "{\"t\":\"b\"}"),
            json!({"choices": [{"delta": {}, "finish_reason": "stop"}]}), json!({"choices": [], "usage": {"prompt_tokens": 50, "completion_tokens": 9}})]))]);
        let t = run(&local(&url), &json!({"model": "m", "messages": [{"role": "user", "content": "go"}]})).unwrap();
        assert!(t.finished && t.error.is_none() && t.bad_input.is_empty());
        assert_eq!((t.stop.as_deref(), t.input_tokens, t.output_tokens, t.model.as_str()), (Some("tool_use"), 50, 9, "m-1"));
        assert_eq!(t.blocks.iter().map(|b| b["type"].as_str().unwrap()).collect::<Vec<_>>(), ["thinking", "text", "tool_use", "tool_use"]);
        assert_eq!((t.blocks[2]["input"]["t"].as_str(), t.blocks[3]["input"]["t"].as_str()), (Some("a"), Some("b")));
        let raw = h.join().unwrap().remove(0);
        assert!(raw.starts_with("POST /v1/chat/completions") && raw.to_lowercase().contains("authorization: bearer k-123"));
    }

    #[test]
    fn rejected_settings_are_dropped_rate_limits_retried_and_cut_streams_reported() {
        let ok = sse(&[json!({"choices": [{"delta": {"content": "ok"}, "finish_reason": "stop"}]})]);
        let (url, h) = mock(vec![(400, r#"{"error":{"message":"Unsupported parameter: stream_options"}}"#.into()), (429, "{}".into()), (200, ok)]);
        let t = run(&local(&url), &json!({"model": "m", "messages": [], "max_tokens": 5})).unwrap();
        assert!(t.finished && t.input_tokens > 0, "tokens are estimated when none are reported");
        let seen = h.join().unwrap();
        assert!(seen[0].contains("stream_options") && !seen[2].contains("stream_options"));
        let (url, h) = mock(vec![(200, format!("data: {}\n\n", json!({"choices": [{"delta": {"content": "half"}}]})))]);
        assert!(!run(&local(&url), &json!({"model": "m", "messages": []})).unwrap().finished); let _ = h.join();
        let (url, h) = mock(vec![(401, r#"{"error":{"message":"bad key"}}"#.into())]);
        let e = run(&local(&url), &json!({"model": "m", "messages": []})).err().unwrap(); assert!(e.msg.contains("bad key") && !e.retryable); let _ = h.join();
        let mut b = json!({"max_tokens": 4}); assert!(adapt(&mut b, "max_tokens is not supported, use max_completion_tokens") && b["max_completion_tokens"] == 4 && !adapt(&mut b, "other"));
    }

    #[test]
    fn one_shot_completion_works_through_a_compatible_service() {
        let (url, h) = mock(vec![(200, sse(&[json!({"choices": [{"delta": {"content": "pong"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 3, "completion_tokens": 1}})]))]);
        let s = Simple { chat: Box::new(local(&url)), model_ref: "custom/m".into(), model: "m".into() };
        let r = s.complete(&LlmRequest { messages: vec![super::super::provider::Msg { role: "user".into(), content: "ping".into() }], max_tokens: 8, ..Default::default() }).unwrap();
        assert_eq!((r.text.as_str(), r.input_tokens, s.descriptor().local), ("pong", 3, true)); let _ = h.join();
    }
}
