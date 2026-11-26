//! Capability interfaces beyond the LLM (ADR-0004). A capability with no configured provider returns an explicit
//! `CapabilityUnavailable` error - never placeholder media.
use super::provider::{ClaudeLlm, Llm, ProviderError};
use std::sync::Arc;

pub fn unavailable(cap: &str, hint: &str) -> ProviderError {
    ProviderError { msg: format!("CapabilityUnavailable: no {cap} provider is configured. {hint}"), retryable: false, status: None }
}

#[derive(Clone, Debug)]
pub struct Generated { pub bytes: Vec<u8>, pub ext: String, pub model: String, pub version: String, pub usd: f64, pub licence: Vec<String> }

#[derive(Clone, Debug, Default)]
pub struct ImageReq { pub prompt: String, pub width: u32, pub height: u32, pub seed: Option<i64>, pub style: String }
#[derive(Clone, Debug, Default)]
pub struct VideoReq { pub prompt: String, pub first_frame: Option<Vec<u8>>, pub seconds: f64, pub width: u32, pub height: u32, pub fps: u32, pub seed: Option<i64> }
#[derive(Clone, Debug, Default)]
pub struct TtsReq { pub text: String, pub language: String, pub voice: Option<String>, pub rate: i32 }
#[derive(Clone, Debug, Default)]
pub struct MusicReq { pub prompt: String, pub seconds: f64, pub seed: Option<i64> }

pub trait ImageGen: Send + Sync { fn id(&self) -> String; fn generate(&self, r: &ImageReq) -> Result<Generated, ProviderError>; }
pub trait VideoGen: Send + Sync { fn id(&self) -> String; fn max_seconds(&self) -> f64; fn generate(&self, r: &VideoReq) -> Result<Generated, ProviderError>; }
pub trait Tts: Send + Sync { fn id(&self) -> String; fn languages(&self) -> Vec<String>; fn synthesize(&self, r: &TtsReq) -> Result<Generated, ProviderError>; }
pub trait Music: Send + Sync { fn id(&self) -> String; fn generate(&self, r: &MusicReq) -> Result<Generated, ProviderError>; }

/// The set of providers available right now. Missing ones are `None` and report `CapabilityUnavailable` when used.
#[derive(Clone, Default)]
pub struct Providers {
    pub llm: Option<Arc<dyn Llm>>,
    pub image: Option<Arc<dyn ImageGen>>,
    pub video: Option<Arc<dyn VideoGen>>,
    pub tts: Option<Arc<dyn Tts>>,
    pub music: Option<Arc<dyn Music>>,
}

impl Providers {
    /// What this PC can do today: Claude when a key is stored, Windows speech synthesis always. Image/video/music need a hosted provider.
    pub fn detect() -> Providers { Providers::detect_with(&super::core().db) }
    pub fn detect_with(db: &super::db::Db) -> Providers {
        use super::{hosted::Hosted, router};
        use std::time::Duration;
        let llm = ClaudeLlm::new("claude-sonnet-5-5");
        let mut p = Providers { llm: if llm.health().is_ok() { Some(Arc::new(llm)) } else { None }, ..Default::default() };
        if let Some(h) = Hosted::from_store(db, "image") { p.image = Some(Arc::new(router::ImageChain::new(vec![Arc::new(h)], 3, Duration::from_secs(60)))); }
        // narration: a configured hosted voice first (it may speak more languages), the offline Windows voices as the fallback
        let mut tts: Vec<Arc<dyn Tts>> = vec![];
        if let Some(h) = Hosted::from_store(db, "tts") { tts.push(Arc::new(h)); }
        tts.push(Arc::new(super::tts_sapi::SapiTts));
        p.tts = Some(Arc::new(router::TtsChain::new(tts, 3, Duration::from_secs(60))));
        p
    }
    pub fn llm(&self) -> Result<&Arc<dyn Llm>, ProviderError> { self.llm.as_ref().ok_or_else(|| unavailable("language-model", "Add an Anthropic API key in Settings > AI control.")) }
    pub fn image(&self) -> Result<&Arc<dyn ImageGen>, ProviderError> { self.image.as_ref().ok_or_else(|| unavailable("image", "No image generator is connected yet (needs a hosted provider or a local worker).")) }
    pub fn video(&self) -> Result<&Arc<dyn VideoGen>, ProviderError> { self.video.as_ref().ok_or_else(|| unavailable("video", "No video generator is connected yet (needs a hosted provider or a local worker).")) }
    pub fn tts(&self) -> Result<&Arc<dyn Tts>, ProviderError> { self.tts.as_ref().ok_or_else(|| unavailable("text-to-speech", "Windows speech synthesis was not found.")) }
    pub fn music(&self) -> Result<&Arc<dyn Music>, ProviderError> { self.music.as_ref().ok_or_else(|| unavailable("music", "No music generator is connected yet.")) }
    pub fn missing(&self) -> Vec<&'static str> {
        let mut m = vec![];
        if self.llm.is_none() { m.push("language model"); }
        if self.image.is_none() { m.push("image"); }
        if self.video.is_none() { m.push("video"); }
        if self.tts.is_none() { m.push("text-to-speech"); }
        if self.music.is_none() { m.push("music"); }
        m
    }
}
