//! Provider router: an ordered fallback chain per capability with a circuit breaker per provider (ADR-0004).
//! A provider that keeps failing is skipped for a cooldown (so one outage does not stall every shot), then probed again.
//! Only *retryable* failures (network, 429, 5xx, open breaker) fall through to the next provider; a fatal error (bad request,
//! missing key, licence) is returned as is, because the next provider would not fix it and silently switching models would change the film.
use super::{capabilities::*, provider::ProviderError};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub struct Breaker { threshold: u32, cooldown: Duration, st: Mutex<(u32, Option<Instant>)> }

impl Breaker {
    pub fn new(threshold: u32, cooldown: Duration) -> Breaker { Breaker { threshold, cooldown, st: Mutex::new((0, None)) } }
    /// May a call go to this provider now? After the cooldown one probe is allowed (half-open).
    pub fn allow(&self) -> bool {
        let mut s = self.st.lock().unwrap();
        match s.1 { Some(t) if t.elapsed() < self.cooldown => false, Some(_) => { s.1 = Some(Instant::now()); true } None => true }
    }
    pub fn success(&self) { *self.st.lock().unwrap() = (0, None); }
    pub fn failure(&self) { let mut s = self.st.lock().unwrap(); s.0 += 1; if s.0 >= self.threshold { s.1 = Some(Instant::now()); } }
    pub fn is_open(&self) -> bool { let s = self.st.lock().unwrap(); matches!(s.1, Some(t) if t.elapsed() < self.cooldown) }
}

fn all_down(cap: &str, last: Option<ProviderError>) -> ProviderError {
    ProviderError { msg: format!("all {cap} providers are unavailable{}", last.map(|e| format!(" (last error: {})", e.msg)).unwrap_or_default()), retryable: true, status: None }
}

macro_rules! chain {
    ($name:ident, $tr:ident, $cap:expr, $req:ty, $m:ident $(, $extra:item)*) => {
        pub struct $name { links: Vec<(Arc<dyn $tr>, Breaker)> }
        impl $name {
            pub fn new(providers: Vec<Arc<dyn $tr>>, threshold: u32, cooldown: Duration) -> $name { $name { links: providers.into_iter().map(|p| (p, Breaker::new(threshold, cooldown))).collect() } }
            fn route(&self, r: &$req) -> Result<Generated, ProviderError> {
                let mut last = None;
                for (p, b) in &self.links {
                    if !b.allow() { continue; }
                    match p.$m(r) {
                        Ok(g) => { b.success(); return Ok(g); }
                        Err(e) if e.retryable => { b.failure(); last = Some(e); }
                        Err(e) => return Err(e),
                    }
                }
                Err(all_down($cap, last))
            }
        }
    };
}

chain!(ImageChain, ImageGen, "image", ImageReq, generate);
chain!(VideoChain, VideoGen, "video", VideoReq, generate);
chain!(TtsChain, Tts, "text-to-speech", TtsReq, synthesize);
chain!(MusicChain, Music, "music", MusicReq, generate);

impl ImageGen for ImageChain { fn id(&self) -> String { self.links.iter().map(|l| l.0.id()).collect::<Vec<_>>().join(">") } fn generate(&self, r: &ImageReq) -> Result<Generated, ProviderError> { self.route(r) } }
impl VideoGen for VideoChain { fn id(&self) -> String { self.links.iter().map(|l| l.0.id()).collect::<Vec<_>>().join(">") } fn max_seconds(&self) -> f64 { self.links.iter().map(|l| l.0.max_seconds()).fold(0.0, f64::max) } fn generate(&self, r: &VideoReq) -> Result<Generated, ProviderError> { self.route(r) } }
impl Tts for TtsChain { fn id(&self) -> String { self.links.iter().map(|l| l.0.id()).collect::<Vec<_>>().join(">") } fn languages(&self) -> Vec<String> { let mut l: Vec<String> = self.links.iter().flat_map(|x| x.0.languages()).collect(); l.sort(); l.dedup(); l } fn synthesize(&self, r: &TtsReq) -> Result<Generated, ProviderError> { self.route(r) } }
impl Music for MusicChain { fn id(&self) -> String { self.links.iter().map(|l| l.0.id()).collect::<Vec<_>>().join(">") } fn generate(&self, r: &MusicReq) -> Result<Generated, ProviderError> { self.route(r) } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fake { name: &'static str, calls: Arc<AtomicUsize>, mode: Mutex<&'static str> } // "ok" | "retry" | "fatal"
    impl ImageGen for Fake {
        fn id(&self) -> String { self.name.into() }
        fn generate(&self, _: &ImageReq) -> Result<Generated, ProviderError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match *self.mode.lock().unwrap() {
                "ok" => Ok(Generated { bytes: vec![1], ext: "png".into(), model: self.name.into(), version: "1".into(), usd: 0.0, licence: vec![] }),
                "retry" => Err(ProviderError { msg: "503".into(), retryable: true, status: Some(503) }),
                _ => Err(ProviderError { msg: "bad request".into(), retryable: false, status: Some(400) }),
            }
        }
    }
    fn fake(name: &'static str, mode: &'static str) -> (Arc<Fake>, Arc<AtomicUsize>) { let c = Arc::new(AtomicUsize::new(0)); (Arc::new(Fake { name, calls: c.clone(), mode: Mutex::new(mode) }), c) }

    #[test]
    fn falls_through_on_retryable_errors_and_opens_the_breaker() {
        let (a, ca) = fake("a", "retry"); let (b, cb) = fake("b", "ok");
        let chain = ImageChain::new(vec![a.clone(), b], 2, Duration::from_millis(150));
        for _ in 0..4 { assert_eq!(chain.generate(&ImageReq::default()).unwrap().model, "b"); }
        assert_eq!(ca.load(Ordering::SeqCst), 2, "a is skipped after two failures (breaker open)");
        assert_eq!(cb.load(Ordering::SeqCst), 4);
        std::thread::sleep(Duration::from_millis(200));
        *a.mode.lock().unwrap() = "ok"; // recovered: the half-open probe goes to a again
        assert_eq!(chain.generate(&ImageReq::default()).unwrap().model, "a");
        assert_eq!(chain.generate(&ImageReq::default()).unwrap().model, "a");
    }

    #[test]
    fn fatal_errors_are_not_masked_by_switching_provider() {
        let (a, _) = fake("a", "fatal"); let (b, cb) = fake("b", "ok");
        let e = ImageChain::new(vec![a, b], 2, Duration::from_secs(1)).generate(&ImageReq::default()).unwrap_err();
        assert!(!e.retryable && e.msg == "bad request");
        assert_eq!(cb.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn everything_down_is_a_clear_retryable_error() {
        let (a, _) = fake("a", "retry"); let (b, _) = fake("b", "retry");
        let e = ImageChain::new(vec![a, b], 1, Duration::from_secs(5)).generate(&ImageReq::default()).unwrap_err();
        assert!(e.retryable && e.msg.contains("all image providers are unavailable"));
    }
}
