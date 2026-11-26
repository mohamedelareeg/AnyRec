# AnyRec — Phase 1 Audit (26 Nov 2026)

Scope: the repository as it stands today. No application code was changed for this audit. Evidence is file paths, commands run, and measurements; anything not measured is marked.

## 1. What AnyRec is today
A **Windows desktop screen recorder + video editor** (Tauri 2 shell, Rust backend, vanilla-JS/Vite front end). Single user, single machine, offline-first. There is **no server, no database, no account system, no job queue, and no generative-AI feature**. The only "AI" is optional offline speech-to-text (whisper.cpp) for captions.

| Area | Where | Notes |
|---|---|---|
| App shell, commands, windows, hotkeys | `src-tauri/src/lib.rs` (~1.0k lines) | ~90 Tauri commands; windows: main, dock, overlay, draw, cam, fx |
| Recording engine | `src-tauri/src/rec.rs`, `dxgi.rs`, `perf.rs`, `fx.rs`, `keys.rs` | WGC/DXGI/GDI capture → writer thread → FFmpeg (rawvideo BGRA); audio via cpal (mic + WASAPI loopback); live effects (zoom/focus/live montage) in Rust |
| Media library / export | `src-tauri/src/media.rs` | list/rename/trash, filmstrip, waveform, export MP4/GIF/MP3, encoders probe, whisper transcribe |
| Studio render | `src-tauri/src/studio.rs` | Project JSON → FFmpeg `filter_complex` (trim, scale, rotate, keyframes, masks, chroma key, blend, text, audio fx, loudnorm) |
| UI | `src/*.js`, `src/views/`, `src/studio/` (~4.6k lines) | Hash router; dock/overlay/fx windows; Studio timeline + inspector + galleries; Settings hub; wizard; tour; en/ar + RTL |
| Data | `%LOCALAPPDATA%\AnyRec\settings.json`, `studio\*.json`, `cache\`, `plugins\`, `whisper\`; media in `%USERPROFILE%\Videos\AnyRec` | Plain JSON/files; sidecars `*.notes.json`, `*.cursor.json`, `*.perf.json` |
| Plugins | `%LOCALAPPDATA%\AnyRec\plugins\*.js` | `AnyRec.registerCommand` only; no tool schema |
| Installer | `src-tauri/tauri.conf.json`, `installer/hooks.nsh` | NSIS wizard (en/ar), bundles ffmpeg.exe; built and install/uninstall-tested once |
| Docs | `docs/`, `cliprec-docs/` | `cliprec-docs/` is third-party reference material, not AnyRec design |

## 2. Media capability inventory (measured where stated)
- **Capture**: WGC (GPU) when available, DXGI fallback (fails on this hybrid-GPU laptop with 0x887A0004), GDI fallback. *Measured on the dev PC (1080p, QSV)*: GDI 28 fps / 32–35 ms per frame; WGC 49–55 fps / 9–15 ms; steady-state 0 repeated frames at 30 and 60 fps after the encoder warm-up fix. Effects-on path (zoom + dim + cursor) measured at 19 fps *before* the latest zero-copy change; re-measure pending.
- **Encode**: FFmpeg via stdin pipe; encoders cpu/NVENC/QSV/AMF; `auto` picks hardware.
- **Edit/Render**: FFmpeg filtergraph per project; progress via `-progress`; QSV/NVENC/AMF supported on export.
- **Audio**: cpal mic + loopback, WAV tracks, FFmpeg mix (noise suppress, limiter, loudnorm in Studio).
- **Captions**: whisper.cpp CLI (`-oj -ml 1`), base.en model only (English) — Arabic transcription is **not** available today.
- **No** speech synthesis, image/video/music generation, scene detection, reframing, lip-sync, or LLM use.

## 3. Deployment model and hardware
Desktop, per-user, Windows-only today (Win32/WinRT APIs, WGC, `reg.exe`, NSIS). Dev PC: Windows 11, NVIDIA RTX 3060 Laptop + Intel iGPU (hybrid), ~5 GB free disk at audit time (tight — large model weights are not realistic without external storage). Local GPU inference is therefore **optional**, not first-class, unless the user supplies a bigger disk/GPU.

## 4. Architectural constraints vs. the mission (ranked by how much they block it)
1. **No durable execution.** Work is OS threads inside one process; a crash loses everything except the fragmented MP4 recovery. *Blocks:* long productions, resume, approvals.
2. **No structured project model or asset lineage.** Studio projects are a flat clip list; there is no script/scene/shot/character record, no content-addressed cache, no staleness tracking. *Blocks:* incremental regeneration, continuity.
3. **No provider abstraction or network layer** (no HTTP client dependency, no secrets store, no cost ledger). *Blocks:* every generative capability.
4. **No tool registry / permission engine.** Tauri commands are untyped, ad-hoc, and unscoped; plugins can call anything. *Blocks:* AI control layer, autonomy levels, audit.
5. **Windows-only, single-process, 8 GB-class RAM assumptions.** Local diffusion/video models need separate worker processes (out of process), possibly on another machine.
6. **No database.** JSON files are fine for settings but not for lineage, queues, quotas, audit.
7. **Secrets**: none stored yet; no OS keystore integration. Needed before any OAuth.
8. **Tests**: effectively none (see baseline). No CI, no smoke script.
9. **Repo hygiene**: git repo exists on `main` but **nothing has ever been committed**; the performance overhaul (capture/pipeline/perf telemetry/WGC) is uncommitted and its final benchmark run was still in progress when this audit was written.

## 5. Test baseline (run 26 Nov 2026)
| Suite | Command | Result |
|---|---|---|
| Rust unit | `cd src-tauri && cargo test --lib` | 1 passed (`fx::tests::live_effects_change_frames_and_expire`), 5 ignored benchmarks |
| Studio engine logic | `node scripts/tests/t_engine.mjs` | passed (1,859 animation combinations) |
| UI/E2E | ad-hoc CDP scripts in `scripts/t_*.js` (need the dev app on port 9222) | passed when last run; not automated, not in CI |
| Coverage | not measured | — |
There is no one-command smoke test yet; proposal in `PROGRESS.md`.

## 6. Reusable strengths
FFmpeg orchestration, a working non-linear timeline model, per-second performance telemetry, live-effect pipeline, i18n/RTL layer, profiles/variables system, plugin loader, installer. These become the **render/assembly backbone and workspace UI** of the new platform; the new AI layer is added around them.
