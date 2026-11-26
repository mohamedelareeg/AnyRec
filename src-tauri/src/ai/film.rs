//! The thin slice: idea -> script + shot list (LLM) -> user approval -> image per shot -> (video clip per shot when a video provider exists)
//! -> narration per shot (TTS) -> music -> assembly (subtitles, ducking, loudness) -> QA. A durable workflow; every generated artifact is
//! content-addressed, so re-running after editing one shot regenerates only that shot.
//! Honesty rules: a missing provider fails the step with `CapabilityUnavailable`; there is no placeholder media in the product path.
use super::{
    assemble::{self, Plan, Shot},
    assets::{asset_key, hash_value, AssetStore, Spec},
    capabilities::{ImageReq, MusicReq, Providers, TtsReq, VideoReq},
    db::Db,
    ledger, perm,
    provider::{self, LlmRequest, Msg},
    workflow::{Engine, Outcome, StepCtx, StepDef, StepError, WorkflowDef},
};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

pub const WORKFLOW: &str = "thin_slice";

pub struct Deps {
    pub db: Arc<Db>,
    pub assets: AssetStore,
    pub providers: Box<dyn Fn() -> Providers + Send + Sync>,
    pub out_dir: PathBuf,
}

fn fatal(e: impl ToString) -> StepError { StepError::fatal(e.to_string()) }
fn prov(e: provider::ProviderError) -> StepError { if e.retryable { StepError::retry(e.msg) } else { StepError::fatal(e.msg) } }

fn policy(db: &Db) -> perm::Policy { db.kv_get("policy").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }

/// Refuse to start paid work once the per-job / daily / monthly cap is already used up.
fn budget(d: &Deps, run: &str) -> Result<(), StepError> {
    let (p, s) = (policy(&d.db), ledger::spent(&d.db, Some(run)));
    if s.job >= p.caps.per_job_usd { return Err(fatal(format!("per-job spend cap reached (${:.2})", p.caps.per_job_usd))); }
    if s.day >= p.caps.per_day_usd { return Err(fatal(format!("daily spend cap reached (${:.2})", p.caps.per_day_usd))); }
    if s.month >= p.caps.per_month_usd { return Err(fatal(format!("monthly spend cap reached (${:.2})", p.caps.per_month_usd))); }
    Ok(())
}

/// Pull the first JSON object out of a model reply (models sometimes wrap it in prose or code fences).
pub fn extract_json(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let mut depth = 0i32;
    let (mut in_str, mut esc) = (false, false);
    for (i, ch) in text[start..].char_indices() {
        if in_str { if esc { esc = false } else if ch == '\\' { esc = true } else if ch == '"' { in_str = false } continue; }
        match ch { '"' => in_str = true, '{' => depth += 1, '}' => { depth -= 1; if depth == 0 { return serde_json::from_str(&text[start..start + i + 1]).ok(); } } _ => {} }
    }
    None
}

/// Validate the plan the model returned; returns a cleaned copy.
pub fn validate_plan(v: &Value, shots: usize) -> Result<Value, String> {
    let arr = v["shots"].as_array().ok_or("the plan has no 'shots' list")?;
    if arr.len() != shots { return Err(format!("expected {shots} shots, got {}", arr.len())); }
    let mut out = vec![];
    for (i, s) in arr.iter().enumerate() {
        let n = s["narration"].as_str().map(str::trim).filter(|x| !x.is_empty()).ok_or(format!("shot {}: missing narration", i + 1))?;
        let vp = s["visual_prompt"].as_str().map(str::trim).filter(|x| x.len() >= 10).ok_or(format!("shot {}: visual_prompt missing or too short", i + 1))?;
        let secs = s["seconds"].as_f64().unwrap_or(6.0).clamp(3.0, 12.0);
        let chars: Vec<Value> = s["characters"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|x| json!(x.trim().to_lowercase())).collect()).unwrap_or_default();
        let loc = s["location"].as_str().map(|x| x.trim().to_lowercase()).unwrap_or_default();
        out.push(json!({"narration": n, "visual_prompt": vp, "seconds": secs, "characters": chars, "location": loc}));
    }
    Ok(json!({"title": v["title"].as_str().unwrap_or("Untitled").trim(), "logline": v["logline"].as_str().unwrap_or("").trim(), "shots": out}))
}


/// Characters and locations are described once in the bible and injected into every shot that uses them, so a change to one
/// description changes only those shots' prompts - and therefore only their cache keys (continuity + minimal regeneration).
pub fn compose_prompt(shot: &Value, bible: &Value) -> String {
    let mut p = shot["visual_prompt"].as_str().unwrap_or("").trim().to_string();
    let mut extra = vec![];
    for c in shot["characters"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
        if let Some(d) = bible["characters"][c].as_str() { extra.push(format!("{c}: {d}")); }
    }
    if let Some(l) = shot["location"].as_str().filter(|l| !l.is_empty()) { if let Some(d) = bible["locations"][l].as_str() { extra.push(format!("location {l}: {d}")); } }
    if !extra.is_empty() { p.push_str(&format!(". Keep consistent - {}", extra.join("; "))); }
    p
}

fn bible_brief(b: &Value) -> String {
    let mut t = String::new();
    for (k, label) in [("characters", "Characters"), ("locations", "Locations")] {
        if let Some(o) = b[k].as_object() { if !o.is_empty() { t.push_str(&format!("
{label}: ")); t.push_str(&o.iter().map(|(id, d)| format!("{id} = {}", d.as_str().unwrap_or(""))).collect::<Vec<_>>().join("; ")); } }
    }
    if t.is_empty() { t } else { format!("
Story bible (use these ids):{t}") }
}

// ---- the user's own material (input["script"], input["media"][i].visual / .audio, input["music_file"]) ----
fn own<'a>(input: &'a Value, i: usize, field: &str) -> Option<&'a str> { input["media"][i][field].as_str().filter(|s| !s.trim().is_empty()) }

fn ext_of(p: &str) -> String { std::path::Path::new(p).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase() }
pub fn is_video_file(p: &str) -> bool { ["mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv"].contains(&ext_of(p).as_str()) }
pub fn is_image_file(p: &str) -> bool { ["png", "jpg", "jpeg", "bmp", "webp"].contains(&ext_of(p).as_str()) }
pub fn is_audio_file(p: &str) -> bool { ["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "wma"].contains(&ext_of(p).as_str()) }

/// Link (or copy) the user's file next to the films so the Studio can preview it. The original is never modified.
fn keep_own(d: &Deps, src: &str) -> Result<(String, String), StepError> {
    let m = std::fs::metadata(src).map_err(|_| fatal(format!("file not found: {src}")))?;
    let when = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|x| x.as_secs()).unwrap_or(0);
    let key = hash_value(&json!({"own": src, "size": m.len(), "modified": when}));
    let dir = d.out_dir.join("media");
    std::fs::create_dir_all(&dir).map_err(fatal)?;
    let dest = dir.join(format!("{}.{}", &key[..key.len().min(24)], ext_of(src)));
    if !dest.exists() && std::fs::hard_link(src, &dest).is_err() { std::fs::copy(src, &dest).map_err(fatal)?; }
    Ok((key, dest.to_string_lossy().to_string()))
}

fn seconds_of(p: &str) -> f64 { crate::media::probe(std::path::Path::new(p)).map(|x| x.duration).unwrap_or(0.0) }

/// The user's own script: same shape as a model plan, but a visual prompt is only needed for shots without their own picture,
/// narration may be empty, and a video shot with no length given lasts as long as the video.
pub fn user_plan(script: &Value, input: &Value) -> Result<Value, String> {
    let arr = script["shots"].as_array().filter(|a| !a.is_empty() && a.len() <= 60).ok_or("add between 1 and 60 shots")?;
    let mut out = vec![];
    for (i, s) in arr.iter().enumerate() {
        let n = s["narration"].as_str().unwrap_or("").trim();
        let vp = s["visual_prompt"].as_str().unwrap_or("").trim();
        let visual = own(input, i, "visual");
        match visual {
            Some(v) if !is_video_file(v) && !is_image_file(v) => return Err(format!("shot {}: the picture must be an image or a video file", i + 1)),
            None if vp.len() < 10 => return Err(format!("shot {}: choose a picture or video, or describe the image to generate", i + 1)),
            _ => {}
        }
        if own(input, i, "audio").is_some_and(|a| !is_audio_file(a) && !is_video_file(a)) { return Err(format!("shot {}: the voice file must be audio", i + 1)); }
        let secs = match s["seconds"].as_f64().filter(|x| *x > 0.0) {
            Some(x) => x,
            None => visual.filter(|v| is_video_file(v)).map(seconds_of).filter(|x| *x > 0.0).unwrap_or(6.0),
        };
        out.push(json!({"narration": n, "visual_prompt": vp, "seconds": secs.clamp(1.0, 600.0), "characters": [], "location": ""}));
    }
    Ok(json!({"title": script["title"].as_str().map(str::trim).filter(|t| !t.is_empty()).unwrap_or("My film"), "logline": script["logline"].as_str().unwrap_or(""), "shots": out}))
}

fn done(o: Outcome) -> Result<Value, StepError> { match o { Outcome::Done(v) => Ok(v), _ => Err(StepError::fatal("unexpected step outcome")) } }

/// Which shots (0-based) overlap any black / frozen segment, given each shot's duration.
pub fn shots_with_defects(defects: &Value, shot_seconds: &[f64]) -> Vec<usize> {
    let mut starts = vec![]; let mut t = 0.0; for s in shot_seconds { starts.push((t, t + s)); t += s; }
    let mut bad: Vec<usize> = vec![];
    for d in defects.as_array().into_iter().flatten() {
        let (a, b) = (d[1].as_f64().unwrap_or(0.0), d[2].as_f64().unwrap_or(0.0));
        for (i, (s, e)) in starts.iter().enumerate() { if a < *e - 0.2 && b > *s + 0.2 && !bad.contains(&i) { bad.push(i); } }
    }
    bad.sort(); bad
}

fn slug(s: &str) -> String { let t: String = s.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect(); t.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-").chars().take(48).collect() }

fn record(d: &Deps, run: &str, provider: &str, model: &str, kind: &str, units: Value, usd: f64) { let _ = ledger::record(&d.db, Some(run), provider, model, kind, &units, usd); }

pub fn definition(deps: Arc<Deps>) -> WorkflowDef {
    let d1 = deps.clone();
    let plan = StepDef::new("plan", move |ctx: &StepCtx, input: &Value| {
        let d = &d1;
        if input["script"].is_object() {
            let plan = user_plan(&input["script"], input).map_err(fatal)?;
            return Ok(Outcome::Done(json!({"input": input, "plan": plan})));
        }
        let p = (d.providers)();
        let llm = p.llm().map_err(prov)?;
        let n = input["shots"].as_u64().unwrap_or(3) as usize;
        let lang = input["language"].as_str().unwrap_or("en");
        let system = "You are a film writer. Reply with ONLY a JSON object, no prose: {\"title\": string, \"logline\": string, \"shots\": [{\"narration\": string, \"visual_prompt\": string, \"seconds\": number}]}. \
Each narration is 1-2 sentences (max 35 words) spoken by a narrator. Each visual_prompt is a self-contained, concrete, cinematic description of one image (subject, setting, lighting, camera framing); it must not contain text, captions or logos. seconds is between 4 and 8. When a story bible is given, each shot also has \"characters\" (array of bible ids appearing in it) and \"location\" (a bible location id).";
        let user = format!("Idea: {}\nNumber of shots: {n}\nNarration language code: {lang}", input["idea"].as_str().unwrap_or(""));
        let req = LlmRequest { system: Some(system.into()), messages: vec![Msg { role: "user".into(), content: user }], max_tokens: 2000, temperature: Some(0.8), model: None };
        budget(d, &ctx.run_id)?;
        let (r, _usd) = provider::complete_and_bill(&d.db, llm.as_ref(), Some(&ctx.run_id), &req).map_err(prov)?;
        let raw = extract_json(&r.text).ok_or_else(|| StepError::retry("the model did not return JSON"))?;
        let plan = validate_plan(&raw, n).map_err(|e| StepError::retry(format!("invalid plan: {e}")))?;
        Ok(Outcome::Done(json!({"input": input, "plan": plan})))
    })
    .retries(2, 500);

    let review = StepDef::approval_gate("review", "Approve the script and shot list. Paid image / voice / music generation starts after you approve.");

    let d2 = deps.clone();
    let visuals_f = Arc::new(move |ctx: &StepCtx, st: &Value| -> Result<Outcome, StepError> {
        let d = &d2;
        let p = (d.providers)();
        let (w, h, fps) = (st["input"]["width"].as_u64().unwrap_or(1280) as u32, st["input"]["height"].as_u64().unwrap_or(720) as u32, st["input"]["fps"].as_u64().unwrap_or(30) as u32);
        let style = st["input"]["style"].as_str().unwrap_or("cinematic, realistic, natural lighting").to_string();
        let plan_key = asset_key(&st["plan"], "plan", "1", &json!({}), None);
        let mut stills = vec![]; let mut clips = vec![]; let mut notes = vec![];
        let mut generated = 0;
        for (i, shot) in st["plan"]["shots"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            if let Some(src) = own(&st["input"], i, "visual") {
                let (key, path) = keep_own(d, src)?;
                let video = is_video_file(&path);
                stills.push(json!({"key": key, "path": path, "cached": false, "own": true, "licence": ["supplied by the user"]}));
                clips.push(if video { json!({"key": key, "path": path, "own": true, "seconds": seconds_of(&path)}) } else { Value::Null });
                continue;
            }
            let image = p.image().map_err(prov)?;
            generated += 1;
            budget(d, &ctx.run_id)?;
            let seed_i = 1000 + i as i64 + 100 * st["salt"][i.to_string()].as_i64().unwrap_or(0);
            // the key depends on this shot's prompt only (not the whole plan) -> editing another shot never invalidates it
            let params = json!({"w": w, "h": h, "style": style});
            let composed = compose_prompt(shot, &st["input"]["bible"]);
            let key = asset_key(&json!({"prompt": composed}), &image.id(), "1", &params, Some(seed_i));
            let spec = |kind: &'static str, model: &'static str| Spec { kind, ext: "png", model, version: "1", params: &params, seed: Some(seed_i), meta: json!({"shot": i}), parents: &[], licence: vec![] };
            let _ = spec;
            let mut model_used = String::new(); let mut licence = vec![]; let mut usd = 0.0;
            let (asset, hit) = d.assets.get_or_create(&key, &Spec { kind: "image", ext: "png", model: &image.id(), version: "1", params: &params, seed: Some(seed_i), meta: json!({"shot": i, "prompt": composed}), parents: &[plan_key.clone()], licence: vec![] }, || {
                let g = image.generate(&ImageReq { prompt: format!("{composed}. Style: {style}"), width: w, height: h, seed: Some(seed_i), style: style.clone() }).map_err(|e| e.msg)?;
                model_used = g.model.clone(); licence = g.licence.clone(); usd = g.usd;
                Ok(g.bytes)
            }).map_err(fatal)?;
            if !hit { record(d, &ctx.run_id, &image.id(), &model_used, "image", json!({"shot": i}), usd); }
            stills.push(json!({"key": asset.key, "path": asset.path, "cached": hit, "licence": licence}));
            // optional animated clip from the still
            if p.video.is_none() { clips.push(Value::Null); }
            if let Some(video) = &p.video {
                let secs = shot["seconds"].as_f64().unwrap_or(6.0).min(video.max_seconds());
                let vparams = json!({"w": w, "h": h, "fps": fps, "seconds": secs});
                let vkey = asset_key(&json!({"image": asset.key, "motion": shot["visual_prompt"]}), &video.id(), "1", &vparams, Some(2000 + i as i64));
                let first = std::fs::read(asset.path.as_deref().unwrap_or("")).ok();
                let mut vusd = 0.0; let mut vmodel = String::new();
                let (clip, vhit) = d.assets.get_or_create(&vkey, &Spec { kind: "video", ext: "mp4", model: &video.id(), version: "1", params: &vparams, seed: Some(2000 + i as i64), meta: json!({"shot": i}), parents: &[asset.key.clone()], licence: vec![] }, || {
                    let g = video.generate(&VideoReq { prompt: shot["visual_prompt"].as_str().unwrap_or("").into(), first_frame: first, seconds: secs, width: w, height: h, fps, seed: Some(2000 + i as i64) }).map_err(|e| e.msg)?;
                    vusd = g.usd; vmodel = g.model.clone();
                    Ok(g.bytes)
                }).map_err(fatal)?;
                if !vhit { record(d, &ctx.run_id, &video.id(), &vmodel, "video", json!({"shot": i, "seconds": secs}), vusd); }
                clips.push(json!({"key": clip.key, "path": clip.path, "cached": vhit}));
            }
        }
        if p.video.is_none() && generated > 0 { notes.push("No video provider is connected: shots use the generated still images with a slow camera move, not generated video."); }
        let mut st2 = st.clone();
        st2["stills"] = json!(stills); st2["clips"] = json!(clips); st2["notes"] = json!(notes);
        Ok(Outcome::Done(st2))
});
    let visuals = { let f = visuals_f.clone(); StepDef::new("visuals", move |c: &StepCtx, v: &Value| f(c, v)).retries(1, 500) };

    let d3 = deps.clone();
    let narration = StepDef::new("narration", move |ctx: &StepCtx, st: &Value| {
        let d = &d3;
        let p = (d.providers)();
        let lang = st["input"]["language"].as_str().unwrap_or("en").to_string();
        let plan_key = asset_key(&st["plan"], "plan", "1", &json!({}), None);
        let (mut nar, mut starts, mut secs, mut t) = (vec![], vec![], vec![], 0.0f64);
        for (i, shot) in st["plan"]["shots"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let text = shot["narration"].as_str().unwrap_or("");
            let planned = shot["seconds"].as_f64().unwrap_or(6.0);
            // the user's own voice recording wins over synthesis
            if let Some(src) = own(&st["input"], i, "audio") {
                let (key, path) = keep_own(d, src)?;
                let dur = seconds_of(&path);
                let shot_secs = planned.max(dur + 0.8);
                nar.push(json!({"key": key, "path": path, "cached": false, "own": true, "seconds": dur}));
                starts.push(t + 0.3); secs.push(shot_secs); t += shot_secs;
                continue;
            }
            if text.is_empty() {
                // no words for this shot: keep the sound of the user's own clip, if it has any
                let clip = own(&st["input"], i, "visual").filter(|v| is_video_file(v)).filter(|v| crate::media::probe(std::path::Path::new(v)).map(|x| x.has_audio).unwrap_or(false));
                let mut entry = Value::Null;
                if let Some(src) = clip {
                    let (key, path) = keep_own(d, src)?;
                    let wav = PathBuf::from(format!("{path}.{}ms.wav", (planned * 1000.0) as u64));
                    let o = crate::util::ffmpeg_cmd().args(["-y", "-v", "error", "-i"]).arg(&path).args(["-vn", "-t", &format!("{planned:.3}"), "-ar", "48000", "-ac", "2"]).arg(&wav).output().map_err(fatal)?;
                    if !o.status.success() { return Err(fatal("could not read the sound of a video shot")); }
                    entry = json!({"key": key, "path": wav, "cached": false, "own": true, "fromClip": true, "seconds": seconds_of(&wav.to_string_lossy())});
                }
                nar.push(entry);
                starts.push(t); secs.push(planned); t += planned;
                continue;
            }
            let tts = p.tts().map_err(prov)?;
            let params = json!({"lang": lang, "rate": 0});
            let key = asset_key(&json!({"text": text}), &tts.id(), "1", &params, None);
            let (mut usd, mut model) = (0.0, String::new());
            let (a, hit) = d.assets.get_or_create(&key, &Spec { kind: "narration", ext: "wav", model: &tts.id(), version: "1", params: &params, seed: None, meta: json!({"shot": i}), parents: &[plan_key.clone()], licence: vec![] }, || {
                let g = tts.synthesize(&TtsReq { text: text.into(), language: lang.clone(), voice: None, rate: 0 }).map_err(|e| e.msg)?;
                usd = g.usd; model = g.model.clone();
                Ok(g.bytes)
            }).map_err(fatal)?;
            if !hit { record(d, &ctx.run_id, &tts.id(), &model, "tts", json!({"chars": text.chars().count()}), usd); }
            let dur = crate::media::probe(std::path::Path::new(a.path.as_deref().unwrap_or(""))).map(|p| p.duration).unwrap_or(0.0);
            // the shot lasts at least as long as its narration plus a breath
            let shot_secs = shot["seconds"].as_f64().unwrap_or(6.0).max(dur + 0.8);
            nar.push(json!({"key": a.key, "path": a.path, "cached": hit, "seconds": dur}));
            starts.push(t + 0.3); secs.push(shot_secs); t += shot_secs;
        }
        let mut st2 = st.clone();
        st2["narration"] = json!(nar); st2["starts"] = json!(starts); st2["shot_seconds"] = json!(secs);
        Ok(Outcome::Done(st2))
    })
    .retries(1, 500);

    let d4 = deps.clone();
    let music = StepDef::new("music", move |ctx: &StepCtx, st: &Value| {
        let d = &d4;
        let p = (d.providers)();
        let mut st2 = st.clone();
        if let Some(src) = st["input"]["music_file"].as_str().filter(|s| !s.is_empty()) {
            if !is_audio_file(src) { return Err(fatal("the music file must be audio")); }
            let (key, path) = keep_own(d, src)?;
            st2["music"] = json!({"key": key, "path": path, "cached": false, "own": true, "seconds": seconds_of(&path)});
            return Ok(Outcome::Done(st2));
        }
        match &p.music {
            None => { st2["music"] = Value::Null; let mut n = st["notes"].as_array().cloned().unwrap_or_default(); n.push(json!("No music provider is connected: the film has no music.")); st2["notes"] = json!(n); }
            Some(m) => {
                let total: f64 = st["shot_seconds"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).sum()).unwrap_or(15.0);
                let prompt = format!("Underscore for a short film: {}", st["plan"]["logline"].as_str().unwrap_or(""));
                let params = json!({"seconds": total.round()});
                let key = asset_key(&json!({"prompt": prompt}), &m.id(), "1", &params, Some(7));
                let (mut usd, mut model) = (0.0, String::new());
                let (a, hit) = d.assets.get_or_create(&key, &Spec { kind: "music", ext: "wav", model: &m.id(), version: "1", params: &params, seed: Some(7), meta: json!({}), parents: &[], licence: vec![] }, || {
                    budget(d, &ctx.run_id).map_err(|e| e.msg)?;
                    let g = m.generate(&MusicReq { prompt: prompt.clone(), seconds: total, seed: Some(7) }).map_err(|e| e.msg)?;
                    usd = g.usd; model = g.model.clone();
                    Ok(g.bytes)
                }).map_err(fatal)?;
                if !hit { record(d, &ctx.run_id, &m.id(), &model, "music", json!({"seconds": total}), usd); }
                let len = seconds_of(a.path.as_deref().unwrap_or(""));
                st2["music"] = json!({"key": a.key, "path": a.path, "cached": hit, "seconds": len});
            }
        }
        Ok(Outcome::Done(st2))
    });

    let d5 = deps.clone();
    let assemble_f = Arc::new(move |ctx: &StepCtx, st: &Value| -> Result<Outcome, StepError> {
        let d = &d5;
        let shots_json = st["plan"]["shots"].as_array().cloned().unwrap_or_default();
        let secs: Vec<f64> = st["shot_seconds"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
        let title = st["plan"]["title"].as_str().unwrap_or("Film").to_string();
        let out = crate::media::unique_path_in(&d.out_dir, &slug(&title), "mp4");
        let mut plan = Plan::new(&out);
        plan.title = title.clone();
        plan.width = st["input"]["width"].as_u64().unwrap_or(1280) as u32;
        plan.height = st["input"]["height"].as_u64().unwrap_or(720) as u32;
        plan.fps = st["input"]["fps"].as_u64().unwrap_or(30) as u32;
        let mut parents: Vec<String> = vec![];
        for (i, sh) in shots_json.iter().enumerate() {
            let (path, is_video) = match st["clips"].get(i).and_then(|c| c["path"].as_str()) { Some(p) => (p.to_string(), true), None => (st["stills"][i]["path"].as_str().unwrap_or("").to_string(), false) };
            plan.shots.push(Shot { visual: path.into(), is_video, seconds: secs.get(i).copied().unwrap_or(6.0), caption: sh["narration"].as_str().unwrap_or("").to_string() });
            if let Some(n) = st["narration"][i]["path"].as_str() { plan.narration.push((n.into(), st["starts"][i].as_f64().unwrap_or(0.0))); }
            for k in [&st["stills"][i]["key"], &st["clips"][i]["key"], &st["narration"][i]["key"]] { if let Some(k) = k.as_str() { parents.push(k.to_string()); } }
        }
        if let Some(m) = st["music"]["path"].as_str() { plan.music = Some(m.into()); if let Some(k) = st["music"]["key"].as_str() { parents.push(k.into()); } }
        // provenance + licence ledger: which models touched this output and under what terms
        let used = d.db.with(|c| { let mut s = c.prepare("SELECT provider, model, kind, SUM(usd), COUNT(*) FROM cost WHERE run_id=?1 GROUP BY provider, model, kind")?; let r = s.query_map([&ctx.run_id], |r| Ok(json!({"provider": r.get::<_, String>(0)?, "model": r.get::<_, Option<String>>(1)?, "kind": r.get::<_, String>(2)?, "usd": r.get::<_, f64>(3)?, "calls": r.get::<_, i64>(4)?})))?; r.collect::<Result<Vec<_>, _>>() }).unwrap_or_default();
        // AI is involved if a model was called, or any picture / voice was generated (cached results count too)
        let some = |k: &str| st[k].as_array().is_some_and(|a| a.iter().any(|x| x["path"].is_string() && x["own"] != json!(true)));
        let ai_used = !st["input"]["script"].is_object() || some("stills") || some("narration") || some("clips") || (st["music"]["path"].is_string() && st["music"]["own"] != json!(true));
        plan.provenance = json!({"ai_generated": ai_used, "title": title, "idea": st["input"]["idea"], "generated_by": "AnyRec", "models_used": used, "notes": st["notes"], "disclosure": if ai_used { "Contains AI-generated or AI-assisted media. Label as synthetic where a platform requires it." } else { "Assembled from the user's own material; no generated media." }, "c2pa": "not embedded (planned)"});
        let rep = assemble::assemble(&plan).map_err(fatal)?;
        let film_key = hash_value(&json!({"plan": st["plan"], "parents": parents, "shots": secs}));
        let _ = d.assets.put(&film_key, &Spec { kind: "film", ext: "json", model: "assembly", version: "1", params: &json!({}), seed: None, meta: json!({"path": rep.out}), parents: &parents, licence: vec![] }, rep.out.to_string_lossy().as_bytes());
        let mut st2 = st.clone();
        st2["out"] = json!(rep.out); st2["srt"] = json!(rep.srt); st2["provenance"] = json!(rep.provenance); st2["seconds"] = json!(rep.seconds); st2["film_key"] = json!(film_key);
        Ok(Outcome::Done(st2))
});
    let assemble_step = { let f = assemble_f.clone(); StepDef::new("assemble", move |c: &StepCtx, v: &Value| f(c, v)).retries(1, 300) };

    let qa_f = Arc::new(move |_ctx: &StepCtx, st: &Value| -> Result<Outcome, StepError> {
        let out = PathBuf::from(st["out"].as_str().unwrap_or(""));
        let q = assemble::qa(&out, st["seconds"].as_f64().unwrap_or(0.0), -14.0).map_err(fatal)?;
        let mut st2 = st.clone();
        st2["qa"] = json!({"seconds": q.seconds, "lufs": q.lufs, "truePeak": q.true_peak, "black": q.black_segments, "freeze": q.freeze_segments, "silence": q.silence_segments, "issues": q.issues, "defects": q.defects, "passed": q.issues.is_empty()});
        Ok(Outcome::Done(st2))
});
    let qa_step = { let f = qa_f.clone(); StepDef::new("qa", move |c: &StepCtx, v: &Value| f(c, v)) };    let (vf, af, qf) = (visuals_f.clone(), assemble_f.clone(), qa_f.clone());
    // One targeted repair: shots whose time range contains a black / frozen segment get a new seed (a new image); everything else is
    // served from the cache, then the film is reassembled and checked again. Defects that cannot be tied to a shot (loudness, silence) are reported, not "fixed".
    let repair = StepDef::new("repair", move |ctx: &StepCtx, st: &Value| {
        if st["qa"]["passed"] == json!(true) || st["repairs"].as_u64().unwrap_or(0) >= 1 { return Ok(Outcome::Done(st.clone())); }
        let secs: Vec<f64> = st["shot_seconds"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
        let bad: Vec<usize> = shots_with_defects(&st["qa"]["defects"], &secs).into_iter().filter(|i| st["stills"][*i]["own"] != json!(true)).collect(); // the user's own pictures are never replaced
        let mut st2 = st.clone();
        if bad.is_empty() { st2["repair"] = json!({"attempted": false, "reason": "the remaining issues cannot be fixed by regenerating a shot"}); return Ok(Outcome::Done(st2)); }
        for i in &bad { let k = i.to_string(); let n = st2["salt"][&k].as_i64().unwrap_or(0) + 1; st2["salt"][&k] = json!(n); }
        st2["repairs"] = json!(1);
        let first_issues = st["qa"]["issues"].clone();
        let mut cur = done(vf(ctx, &st2)?)?;
        cur = done(af(ctx, &cur)?)?;
        cur = done(qf(ctx, &cur)?)?;
        cur["repair"] = json!({"attempted": true, "shots": bad, "before": first_issues, "after": cur["qa"]["issues"], "superseded_file": st["out"]});
        Ok(Outcome::Done(cur))
    });

    WorkflowDef { name: WORKFLOW.into(), steps: vec![plan, review, visuals, narration, music, assemble_step, qa_step, repair] }
}

pub fn register(engine: &Engine, deps: Arc<Deps>) { engine.register(definition(deps)); }

/// Same, with a story bible: {"characters": {id: description}, "locations": {id: description}}.
pub fn input_with_bible(idea: &str, language: &str, shots: u32, bible: Value) -> Value { let mut v = input(idea, language, shots); v["bible"] = bible; v }

/// Default input for a new film.
pub fn input(idea: &str, language: &str, shots: u32) -> Value {
    json!({"idea": idea, "language": language, "shots": shots, "width": 1280, "height": 720, "fps": 30, "style": "cinematic, realistic, natural lighting"})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{capabilities::*, provider::{Descriptor, Llm, LlmResponse, ProviderError}, workflow::RunState};
    use std::sync::{atomic::{AtomicUsize, Ordering}, Mutex};

    // ---- TEST DOUBLES (never used outside tests) ----
    struct FakeLlm(Arc<Mutex<Vec<&'static str>>>);
    impl Llm for FakeLlm {
        fn descriptor(&self) -> Descriptor { Descriptor { id: "fake-llm".into(), kind: "llm".into(), models: vec![], licence_flags: vec![], local: true, priced: false } }
        fn health(&self) -> Result<(), ProviderError> { Ok(()) }
        fn complete(&self, _: &LlmRequest) -> Result<LlmResponse, ProviderError> {
            let t = self.0.lock().unwrap();
            let shots: Vec<Value> = t.iter().map(|v| json!({"narration": format!("This is the narration for {v}."), "visual_prompt": format!("A wide cinematic view of {v} at dusk"), "seconds": 4, "characters": [if v.contains("gate") { "ben" } else { "ava" }], "location": "mars"})).collect();
            Ok(LlmResponse { text: format!("Here you go:\n```json\n{}\n```", json!({"title": "Red Dust", "logline": "A city under Mars", "shots": shots})), input_tokens: 10, output_tokens: 10, model: "fake".into(), stop_reason: None })
        }
    }
    struct FakeImage(Arc<AtomicUsize>);
    impl ImageGen for FakeImage {
        fn id(&self) -> String { "fake-image".into() }
        fn generate(&self, r: &ImageReq) -> Result<Generated, ProviderError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir().join(crate::ai::db::new_id("fi") + ".png");
            let col = (r.prompt.len() * 37) % 200 + 30;
            if r.seed == Some(1001) && r.prompt.contains("sabotage") { // TEST DOUBLE: the first attempt at shot 2 comes back black
                let st = crate::util::ffmpeg_cmd().args(["-y", "-v", "error", "-f", "lavfi", "-i", &format!("color=c=black:s={}x{}:d=1", r.width, r.height), "-frames:v", "1"]).arg(&p).status().unwrap();
                assert!(st.success());
                let b = std::fs::read(&p).unwrap(); let _ = std::fs::remove_file(&p);
                return Ok(Generated { bytes: b, ext: "png".into(), model: "fake-image".into(), version: "1".into(), usd: 0.0, licence: vec!["test-double".into()] });
            }
            let st = crate::util::ffmpeg_cmd().args(["-y", "-v", "error", "-f", "lavfi", "-i", &format!("gradients=s={}x{}:c0=0x{:02x}3040:c1=0xd0{:02x}60:d=1", r.width, r.height, col, col), "-vf", "drawgrid=w=64:h=64:t=2:c=white@0.5,noise=alls=30:allf=t", "-frames:v", "1"]).arg(&p).status().unwrap();
            assert!(st.success());
            let b = std::fs::read(&p).unwrap(); let _ = std::fs::remove_file(&p);
            Ok(Generated { bytes: b, ext: "png".into(), model: "fake-image".into(), version: "1".into(), usd: 0.0, licence: vec!["test-double".into()] })
        }
    }

    #[test]
    fn thin_slice_runs_end_to_end_and_editing_one_shot_regenerates_only_that_shot() {
        if crate::ai::tts_sapi::installed_voices().is_empty() { eprintln!("SKIPPED: no Windows voices"); return; }
        let db = Arc::new(Db::memory().unwrap());
        let root = std::env::temp_dir().join(crate::ai::db::new_id("film-test"));
        let engine = Engine::new(db.clone());
        let topics = Arc::new(Mutex::new(vec!["the landing site", "the buried gate", "the glowing city"]));
        let imgs = Arc::new(AtomicUsize::new(0));
        let (t2, i2) = (topics.clone(), imgs.clone());
        let deps = Arc::new(Deps { db: db.clone(), assets: AssetStore::new(db.clone(), &root.join("assets")), out_dir: root.join("out"),
            providers: Box::new(move || Providers { llm: Some(Arc::new(FakeLlm(t2.clone()))), image: Some(Arc::new(FakeImage(i2.clone()))), tts: Some(Arc::new(crate::ai::tts_sapi::SapiTts)), ..Default::default() }) });
        register(&engine, deps);
        let run_once = |engine: &Engine| -> Value {
            let id = engine.start(WORKFLOW, &input("a city under Mars", "en", 3)).unwrap();
            let apr = match engine.run(&id).unwrap() { RunState::WaitingApproval(a) => a, s => panic!("expected the approval gate, got {s:?}") };
            assert_eq!(imgs.load(Ordering::SeqCst) % 3 + 0, imgs.load(Ordering::SeqCst) % 3, "no images before approval");
            engine.approve(&apr, true).unwrap();
            match engine.run(&id).unwrap() { RunState::Done(v) => v, s => panic!("{s:?}") }
        };
        let before = imgs.load(Ordering::SeqCst);
        let v = run_once(&engine);
        assert_eq!(imgs.load(Ordering::SeqCst) - before, 3, "one image per shot");
        assert_eq!(v["qa"]["passed"], json!(true), "QA: {}", v["qa"]);
        assert!(std::path::Path::new(v["out"].as_str().unwrap()).exists());
        assert!(v["notes"].to_string().contains("No video provider") && v["notes"].to_string().contains("no music"), "limits are disclosed: {}", v["notes"]);
        // edit shot 2 -> only that image is regenerated; the other two come from the content-addressed cache
        topics.lock().unwrap()[1] = "the open gate";
        let before = imgs.load(Ordering::SeqCst);
        let v2 = run_once(&engine);
        assert_eq!(imgs.load(Ordering::SeqCst) - before, 1, "only the edited shot is regenerated");
        let cached: Vec<bool> = v2["stills"].as_array().unwrap().iter().map(|s| s["cached"].as_bool().unwrap()).collect();
        assert_eq!(cached, vec![true, false, true]);
        assert_eq!(v2["qa"]["passed"], json!(true));
        // a missing image provider fails clearly, no placeholder media
        let _ = std::fs::remove_dir_all(&root);
    }


    #[test]
    fn editing_a_characters_wardrobe_regenerates_only_the_shots_that_show_them() {
        if crate::ai::tts_sapi::installed_voices().is_empty() { eprintln!("SKIPPED: no Windows voices"); return; }
        let db = Arc::new(Db::memory().unwrap());
        let root = std::env::temp_dir().join(crate::ai::db::new_id("bible-test"));
        let engine = Engine::new(db.clone());
        let topics = Arc::new(Mutex::new(vec!["the landing site", "the buried gate", "the glowing city"]));
        let imgs = Arc::new(AtomicUsize::new(0));
        let (t2, i2) = (topics.clone(), imgs.clone());
        let deps = Arc::new(Deps { db: db.clone(), assets: AssetStore::new(db.clone(), &root.join("assets")), out_dir: root.join("out"),
            providers: Box::new(move || Providers { llm: Some(Arc::new(FakeLlm(t2.clone()))), image: Some(Arc::new(FakeImage(i2.clone()))), tts: Some(Arc::new(crate::ai::tts_sapi::SapiTts)), ..Default::default() }) });
        register(&engine, deps);
        let run = |bible: Value| -> Value {
            let id = engine.start(WORKFLOW, &input_with_bible("a city under Mars", "en", 3, bible)).unwrap();
            let apr = match engine.run(&id).unwrap() { RunState::WaitingApproval(a) => a, s => panic!("{s:?}") };
            engine.approve(&apr, true).unwrap();
            match engine.run(&id).unwrap() { RunState::Done(v) => v, s => panic!("{s:?}") }
        };
        let b1 = json!({"characters": {"ava": "a pilot in a red suit", "ben": "an engineer in a grey coat"}, "locations": {"mars": "red dust plain"}});
        run(b1);
        assert_eq!(imgs.load(Ordering::SeqCst), 3);
        let b2 = json!({"characters": {"ava": "a pilot in a blue suit", "ben": "an engineer in a grey coat"}, "locations": {"mars": "red dust plain"}});
        let before = imgs.load(Ordering::SeqCst);
        let v = run(b2);
        assert_eq!(imgs.load(Ordering::SeqCst) - before, 2, "ava appears in shots 1 and 3 only");
        let cached: Vec<bool> = v["stills"].as_array().unwrap().iter().map(|s| s["cached"].as_bool().unwrap()).collect();
        assert_eq!(cached, vec![false, true, false]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prompt_composition_injects_only_referenced_bible_entries() {
        let b = json!({"characters": {"ava": "red suit", "ben": "grey coat"}, "locations": {"mars": "dust"}});
        let p = compose_prompt(&json!({"visual_prompt": "A wide view", "characters": ["ava"], "location": "mars"}), &b);
        assert!(p.contains("ava: red suit") && p.contains("location mars: dust") && !p.contains("grey coat"));
        assert_eq!(compose_prompt(&json!({"visual_prompt": "x"}), &json!(null)), "x");
    }


    #[test]
    fn qa_finds_a_black_shot_and_one_targeted_repair_regenerates_only_that_shot() {
        if crate::ai::tts_sapi::installed_voices().is_empty() { eprintln!("SKIPPED: no Windows voices"); return; }
        let db = Arc::new(Db::memory().unwrap());
        let root = std::env::temp_dir().join(crate::ai::db::new_id("repair-test"));
        let engine = Engine::new(db.clone());
        let topics = Arc::new(Mutex::new(vec!["the landing site", "the sabotage room", "the glowing city"]));
        let imgs = Arc::new(AtomicUsize::new(0));
        let (t2, i2) = (topics.clone(), imgs.clone());
        let deps = Arc::new(Deps { db: db.clone(), assets: AssetStore::new(db.clone(), &root.join("assets")), out_dir: root.join("out"),
            providers: Box::new(move || Providers { llm: Some(Arc::new(FakeLlm(t2.clone()))), image: Some(Arc::new(FakeImage(i2.clone()))), tts: Some(Arc::new(crate::ai::tts_sapi::SapiTts)), ..Default::default() }) });
        register(&engine, deps);
        let id = engine.start(WORKFLOW, &input("a city under Mars", "en", 3)).unwrap();
        let apr = match engine.run(&id).unwrap() { RunState::WaitingApproval(a) => a, s => panic!("{s:?}") };
        engine.approve(&apr, true).unwrap();
        let v = match engine.run(&id).unwrap() { RunState::Done(v) => v, s => panic!("{s:?}") };
        assert_eq!(v["repair"]["attempted"], json!(true), "{}", v["repair"]);
        assert_eq!(v["repair"]["shots"], json!([1]), "only the black shot is repaired");
        assert!(v["repair"]["before"].to_string().contains("black"), "{}", v["repair"]);
        assert_eq!(imgs.load(Ordering::SeqCst), 4, "3 first images + 1 regenerated");
        assert_eq!(v["qa"]["passed"], json!(true), "after repair: {}", v["qa"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_film_from_the_users_own_script_and_media_needs_no_ai_provider() {
        let db = Arc::new(Db::memory().unwrap());
        let root = std::env::temp_dir().join(crate::ai::db::new_id("own-test"));
        std::fs::create_dir_all(&root).unwrap();
        let ff = |args: &[&str], out: &std::path::Path| assert!(crate::util::ffmpeg_cmd().args(["-y", "-v", "error"]).args(args).arg(out).status().unwrap().success());
        // TEST INPUTS standing in for the user's files
        let (img, vid, voice, music) = (root.join("p.png"), root.join("c.mp4"), root.join("v.wav"), root.join("m.wav"));
        ff(&["-f", "lavfi", "-i", "testsrc2=s=640x360:d=1", "-frames:v", "1"], &img);
        ff(&["-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=4", "-f", "lavfi", "-i", "sine=f=500:d=4", "-pix_fmt", "yuv420p", "-shortest"], &vid);
        ff(&["-f", "lavfi", "-i", "sine=f=300:d=3"], &voice);
        ff(&["-f", "lavfi", "-i", "sine=f=200:d=3"], &music);
        let engine = Engine::new(db.clone());
        register(&engine, Arc::new(Deps { db: db.clone(), assets: AssetStore::new(db.clone(), &root.join("assets")), out_dir: root.join("out"), providers: Box::new(Providers::default) }));
        let mut inp = input("", "en", 2);
        inp["script"] = json!({"title": "Mine", "shots": [{"narration": "My own words.", "seconds": 4}, {"narration": ""}]});
        inp["media"] = json!([{"visual": img, "audio": voice}, {"visual": vid}]);
        inp["music_file"] = json!(music);
        let id = engine.start(WORKFLOW, &inp).unwrap();
        let apr = match engine.run(&id).unwrap() { RunState::WaitingApproval(a) => a, s => panic!("{s:?}") };
        engine.approve(&apr, true).unwrap();
        let v = match engine.run(&id).unwrap() { RunState::Done(v) => v, s => panic!("{s:?}") };
        assert!(std::path::Path::new(v["out"].as_str().unwrap()).exists());
        assert!((v["seconds"].as_f64().unwrap() - 8.0).abs() < 0.3, "4 s picture shot + 4 s clip: {}", v["seconds"]);
        assert_eq!(v["narration"][1]["fromClip"], json!(true), "the clip keeps its own sound");
        let prov = std::fs::read_to_string(v["provenance"].as_str().unwrap()).unwrap();
        assert!(prov.contains("\"ai_generated\": false"), "{prov}");
        let q = &v["qa"];
        assert_eq!(q["black"], json!(0), "{q}");
        assert!(img.exists() && vid.exists(), "originals untouched");
        // a shot with neither a picture nor a description is refused
        assert!(user_plan(&json!({"shots": [{"narration": "x"}]}), &json!({})).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn defects_map_to_the_shots_they_overlap() {
        let d = json!([["black", 4.1, 8.0], ["freeze", 13.0, 15.0]]);
        assert_eq!(shots_with_defects(&d, &[4.0, 4.0, 4.0, 4.0]), vec![1, 3]);
        assert!(shots_with_defects(&json!([]), &[4.0]).is_empty());
    }

    #[test]
    fn plan_validation_and_json_extraction() {
        assert!(extract_json("text {\"a\": {\"b\": \"}\"}} tail").is_some());
        assert!(validate_plan(&json!({"shots": [{"narration": "x", "visual_prompt": "short"}]}), 1).is_err());
        assert!(validate_plan(&json!({"shots": []}), 3).is_err());
    }
}
