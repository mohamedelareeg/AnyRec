# AnyRec AI platform — PROGRESS

**Current phase:** Phases 0–3 complete as *proposals*. **Waiting for user approval** before any major change (Phase 4).
**Last updated:** 26 Nov 2026.

## Done this session (docs only, no application code touched)
| Item | File | Status |
|---|---|---|
| Orientation, test baseline | `AUDIT.md` §5 | done — `cargo test --lib`: 1 pass / 5 ignored; `node scripts/t_engine.mjs`: pass |
| Full application audit | `AUDIT.md` | done |
| Research (13 claims checked, capability areas) | `RESEARCH.md` | done — many cells still UNVERIFIED-HYPOTHESIS (labelled) |
| Capability matrix | `CAPABILITIES.md` | done |
| Architecture + roadmap | `ARCHITECTURE.md` | done |
| ADRs 0001–0009 | `adr/` | proposed, not accepted |

## Existing-product work still in flight (not part of the AI plan, but unfinished)
- Performance overhaul (WGC capture, writer thread, warm-up, hardware auto-encoder, effects off by default, perf telemetry + heat map, About page). **Nothing is committed to git.**
- Latest benchmark (26 Nov 01:24, effects on: pointer + auto-zoom + focus dim): WGC capture 31 fps, 1 repeated frame, app CPU 12% (was 5 fps / 144 repeats). **Window-mode WGC capture is untested** (the test window was not found); the heat-map dialog has not been viewed live; Studio playback/export timing tests were not run.

## How to check health
- Rust: `cd src-tauri && cargo test --lib`
- Studio logic: `node scripts/t_engine.mjs`
- Capture benchmark (needs dev app on CDP :9222): `bash scripts/bench_all.sh "auto 30" "auto 60"`
- Smoke = the three above; **no single `npm test` exists yet** (Milestone 0).

## Open questions for the user
1. Approve the architecture direction (desktop-first, SQLite, embedded durable engine, hosted-first providers)? Or do you want a server/web tier now?
2. Budget and keys: which providers may I use (LLM, video, TTS, music) and what spend cap per run? None are configured.
3. Hardware: is a larger GPU/disk available for local models, or is hosted-only acceptable?
4. OK to commit the current work in logical commits first (Milestone 0)?
5. Social: do you already have a Google Cloud project, TikTok developer app, and Meta app? TikTok/Meta audits take days to weeks.
6. Scope: the two north-star films are enormous. Proposed first target = Milestone 2 thin slice (idea → 3-shot MP4); agree?

## Next steps (after approval)
Milestone 0 (stabilise, commit, `npm test`, CI) → Milestone 1 (foundations) → Milestone 2 (thin slice). See `ARCHITECTURE.md` §10.
