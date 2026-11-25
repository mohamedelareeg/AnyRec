# AnyRec AI platform — PROGRESS

**Current phase:** Milestone 0 (stabilise) **complete**. Phases 0-3 proposals approved by the user on 26 Nov 2026. Next: Milestone 1 (foundations).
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

## Milestone 0 results (26 Nov 2026)
| Item | Status | Evidence |
|---|---|---|
| Work committed in logical commits (6 commits on `main`) | IMPLEMENTED+VERIFIED | `git log --oneline`; a fresh `git clone` builds the web app and passes the engine test |
| `npm test` / `npm run smoke` | IMPLEMENTED+VERIFIED | smoke OK in 7 s on the dev PC (engine logic, cargo tests, vite build, cargo check) |
| CI workflow (`.github/workflows/ci.yml`) | IMPLEMENTED-UNVERIFIED | not run yet: needs a GitHub remote |
| Capture performance, screen mode | IMPLEMENTED+VERIFIED | WGC 49-55 fps, 0 repeats at 30/60 fps (see AUDIT) |
| Capture performance, effects on (pointer + auto-zoom + dim) | IMPLEMENTED+VERIFIED | 31 fps capture, 1 repeated frame, app CPU 12% (was 5 fps) |
| Window-mode capture via WGC | IMPLEMENTED+VERIFIED | 1266x712 window: WGC, 34 fps, 1 repeat, app CPU 5% |
| Performance heat-map dialog | IMPLEMENTED+VERIFIED | screenshot review; fixed a CSS class clash |
| Studio playback / export timing | **not measured** | carried to Milestone 1 backlog |
| Finding | - | the PC was at **91% RAM** during recording; this alone can cause lag and is surfaced by the report |

## Known gaps / backlog
- Studio export and editor playback benchmarks; GPU % in the heat map; ffmpeg.exe must be copied into `src-tauri/bin/` before packaging.
- `Videos\AnyRec` was found empty at 01:24 (before my test-file cleanup, which removed only 3-4 files named `Recording 2026-11-26 *`). Cause unknown: it was not removed by any step logged in this work; the user's earlier recordings were not found afterwards.

## How to check health
- Rust: `cd src-tauri && cargo test --lib`
- Studio logic: `node scripts/t_engine.mjs`
- Capture benchmark (needs dev app on CDP :9222): `bash scripts/bench_all.sh "auto 30" "auto 60"`
- Smoke = the three above; **no single `npm test` exists yet** (Milestone 0).

## Open questions for the user (answers pending)
1. Approve the architecture direction (desktop-first, SQLite, embedded durable engine, hosted-first providers)? Or do you want a server/web tier now?
2. Budget and keys: which providers may I use (LLM, video, TTS, music) and what spend cap per run? None are configured.
3. Hardware: is a larger GPU/disk available for local models, or is hosted-only acceptable?
4. OK to commit the current work in logical commits first (Milestone 0)?
5. Social: do you already have a Google Cloud project, TikTok developer app, and Meta app? TikTok/Meta audits take days to weeks.
6. Scope: the two north-star films are enormous. Proposed first target = Milestone 2 thin slice (idea → 3-shot MP4); agree?

## Next steps (after approval)
Milestone 0 (stabilise, commit, `npm test`, CI) → Milestone 1 (foundations) → Milestone 2 (thin slice). See `ARCHITECTURE.md` §10.
