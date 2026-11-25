//! Local text-to-speech with the voices installed in Windows (System.Speech / SAPI). Free, offline, no key.
//! Quality is that of the installed voices (basic); Arabic is only available if an Arabic voice is installed.
use super::{capabilities::{unavailable, Generated, TtsReq, Tts}, provider::ProviderError};
use std::process::Command;

pub struct SapiTts;

fn ps(script: &str) -> Result<String, String> {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    let o = c.output().map_err(|e| e.to_string())?;
    if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().to_string()); }
    Ok(String::from_utf8_lossy(&o.stdout).to_string())
}

/// (name, culture) of every installed voice.
pub fn installed_voices() -> Vec<(String, String)> {
    ps("Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).GetInstalledVoices() | ForEach-Object { $_.VoiceInfo.Name + '|' + $_.VoiceInfo.Culture.Name }")
        .map(|s| s.lines().filter_map(|l| l.trim().split_once('|').map(|(a, b)| (a.to_string(), b.to_string()))).collect())
        .unwrap_or_default()
}

impl Tts for SapiTts {
    fn id(&self) -> String { "windows-sapi".into() }
    fn languages(&self) -> Vec<String> {
        let mut l: Vec<String> = installed_voices().into_iter().map(|(_, c)| c.split('-').next().unwrap_or("").to_lowercase()).collect();
        l.sort(); l.dedup(); l
    }
    fn synthesize(&self, r: &TtsReq) -> Result<Generated, ProviderError> {
        let voices = installed_voices();
        let lang = r.language.to_lowercase();
        let voice = match &r.voice {
            Some(v) => voices.iter().find(|(n, _)| n == v).map(|(n, _)| n.clone()),
            None => voices.iter().find(|(_, c)| c.to_lowercase().starts_with(&lang)).map(|(n, _)| n.clone()),
        }
        .ok_or_else(|| unavailable(&format!("text-to-speech voice for '{}'", r.language), &format!("Installed Windows voices: {}. Install a language pack with a voice, or connect a hosted TTS provider.", voices.iter().map(|(n, c)| format!("{n} ({c})")).collect::<Vec<_>>().join(", "))))?;
        let dir = std::env::temp_dir();
        let id = super::db::new_id("tts");
        let (txt, wav) = (dir.join(format!("{id}.txt")), dir.join(format!("{id}.wav")));
        std::fs::write(&txt, &r.text).map_err(|e| ProviderError { msg: e.to_string(), retryable: false, status: None })?;
        let script = format!(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SelectVoice('{}'); $s.Rate = {}; $s.SetOutputToWaveFile('{}'); $s.Speak([IO.File]::ReadAllText('{}', [Text.Encoding]::UTF8)); $s.Dispose()",
            voice.replace('\'', "''"), r.rate.clamp(-10, 10), wav.display(), txt.display()
        );
        let res = ps(&script);
        let bytes = std::fs::read(&wav);
        let _ = (std::fs::remove_file(&txt), std::fs::remove_file(&wav));
        res.map_err(|e| ProviderError { msg: format!("speech synthesis failed: {e}"), retryable: false, status: None })?;
        let bytes = bytes.map_err(|e| ProviderError { msg: e.to_string(), retryable: false, status: None })?;
        Ok(Generated { bytes, ext: "wav".into(), model: format!("windows-sapi:{voice}"), version: "1".into(), usd: 0.0, licence: vec!["os-bundled-voice".into()] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesises_audible_english_speech_locally() {
        let voices = installed_voices();
        if voices.is_empty() { eprintln!("SKIPPED: no Windows voices installed"); return; }
        let g = SapiTts.synthesize(&TtsReq { text: "Humanity has found a city beneath the red dust of Mars.".into(), language: "en".into(), voice: None, rate: 0 }).unwrap();
        assert!(g.bytes.len() > 20_000 && &g.bytes[..4] == b"RIFF", "a real WAV file");
        let p = std::env::temp_dir().join(super::super::db::new_id("sapi-test") + ".wav");
        std::fs::write(&p, &g.bytes).unwrap();
        let probe = crate::media::probe(&p).unwrap();
        assert!(probe.duration > 2.0 && probe.duration < 15.0, "duration {}", probe.duration);
        // not silence: mean volume above -50 dB
        let out = crate::util::ffmpeg_cmd().args(["-hide_banner", "-i"]).arg(&p).args(["-af", "volumedetect", "-f", "null", "-"]).output().unwrap();
        let txt = String::from_utf8_lossy(&out.stderr).to_string();
        let mean: f64 = txt.split("mean_volume:").nth(1).and_then(|s| s.split("dB").next()).and_then(|s| s.trim().parse().ok()).unwrap_or(-99.0);
        assert!(mean > -50.0, "speech must not be silent (mean {mean} dB)");
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn missing_language_is_an_explicit_capability_error_not_fake_audio() {
        let e = SapiTts.synthesize(&TtsReq { text: "x".into(), language: "zz".into(), voice: None, rate: 0 }).unwrap_err();
        assert!(e.msg.starts_with("CapabilityUnavailable") && !e.retryable);
    }
}
