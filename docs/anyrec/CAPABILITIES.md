# AnyRec — Capability matrix (26 Nov 2026)

One status per capability: `IMPLEMENTED+VERIFIED` · `IMPLEMENTED-UNVERIFIED` · `STUBBED` · `PLANNED`.
"Local" / "Hosted" columns are **recommendations from RESEARCH.md**. The "Target platform" table is the original research list; the tables that record built work take precedence.

## Existing product (kept as the render/assembly backbone)
| Capability | Engine | Status | Evidence |
|---|---|---|---|
| Screen/region/window capture | WGC → DXGI → GDI | IMPLEMENTED+VERIFIED (screen, window, effects-on) | Benchmarks 26 Nov: WGC 49–55 fps, 0 repeats after warm-up (`scripts/bench/bench_all.sh`); `perf.json` per recording |
| Hardware encoding | FFmpeg QSV/NVENC/AMF | IMPLEMENTED+VERIFIED (QSV only) | Recordings 26 Nov, `perf.json` encoder=qsv |
| Studio timeline render | FFmpeg filtergraph | IMPLEMENTED+VERIFIED | Real exports 25 Nov (transition, chroma, blend, mask, speed ramp) |
| Live effects (zoom/shake/glitch…) | Rust frame pipeline | IMPLEMENTED+VERIFIED | `fx::tests`, luminance/tint measured on a real recording |
| Offline captions | whisper.cpp base.en | IMPLEMENTED+VERIFIED (English) | transcript editing tested; **Arabic not available** |
| Performance telemetry/heat map | `perf.rs`, `perfview.js` | IMPLEMENTED+VERIFIED | data + dialog reviewed 26 Nov |
| en/ar UI, profiles, wizard, tour, installer | — | IMPLEMENTED+VERIFIED | UI tests 25–26 Nov |

## AI platform foundations (Milestone 1, `src-tauri/src/ai/`)
| Capability | Status | Evidence |
|---|---|---|
| SQLite state (migrations, append-only audit triggers) | IMPLEMENTED+VERIFIED | `ai::db::tests` (3) |
| Content-addressed asset store + lineage + stale cascade | IMPLEMENTED+VERIFIED | `ai::assets::tests` (4): key canonicalisation, cache hit runs generator once, stale only descendants |
| Durable workflow engine (journal, retry/backoff, timeout, approval gates, cancel, emergency stop) | IMPLEMENTED+VERIFIED | `ai::workflow::tests` (8) incl. `survives_a_hard_crash_and_resumes` (child process `abort()`s mid-step; new process resumes; journaled step not re-run) |
| Permission engine (4 modes, caps, allow-list, estop) | IMPLEMENTED+VERIFIED | `ai::perm::tests` (7) |
| Tool registry (schema validation, approval bound to exact args, idempotency, audit without args) | IMPLEMENTED+VERIFIED | `ai::tools::tests` (9); Assistant mode denies a spend tool |
| Cost ledger (job/day/month) | IMPLEMENTED+VERIFIED | `ai::ledger::tests` |
| Secrets in Windows Credential Manager, redacted `Secret` type | IMPLEMENTED+VERIFIED | `ai::secrets::tests` (real credential store round-trip), `architecture_tests` (3) |
| LLM provider: Anthropic Messages API adapter, error classification, billing from configured prices | IMPLEMENTED-UNVERIFIED against the live API | contract tests against a local mock server pass (4); live test `live_anthropic_round_trip` is `#[ignore]`d until `ANTHROPIC_API_KEY` is provided. **No prices are hard-coded; cost shows $0 until the user enters them.** |
| Built-in tools: app.info, media.list, studio.projects, media.delete, llm.complete | IMPLEMENTED+VERIFIED (live app, `scripts/e2e/t_ai.js` 11/11); `llm.complete` itself still needs a real key | - |
| MCP server over the registry | IMPLEMENTED+VERIFIED at protocol level (see below) | `ai::mcp::tests` |
| Hosted-first router with health/circuit breaker | IMPLEMENTED+VERIFIED (see below) | `ai::router::tests` |

## Target platform (all PLANNED unless stated)
| Capability | Local engine (rec.) | Hosted engine (rec.) | Licence flag | Min hardware | Status |
|---|---|---|---|---|---|
| LLM planning/writing | Ollama/vLLM Qwen-class | Claude API | provider ToS | none (hosted) | PLANNED |
| Text→image | ComfyUI SDXL/FLUX (variant-checked) | image API | **check per variant** | 12 GB VRAM | PLANNED |
| Image/text→video | **Wan 2.2 5B** (Apache-2.0) | Veo/Kling/Seedance/Runway (terms unverified) | Apache-2.0 / ToS | 8–14 GB VRAM + large disk | PLANNED |
| Joint audio+video | LTX-2.x | — | **<$10M revenue condition** | 16 GB+ | PLANNED (spike only) |
| Identity consistency | IP-Adapter/LoRA via ComfyUI | provider reference features | per model | 12 GB | PLANNED |
| Lip-sync | Wan2.2-S2V / open sync model | hosted lip-sync | Apache-2.0 / ToS | 14 GB | PLANNED |
| TTS (English) | Kokoro (unverified licence) | hosted TTS | check | CPU | PLANNED |
| TTS (Arabic MSA/Egyptian) | VoiceTut-TTS (base licence unchecked) | hosted TTS | **check base model** | GPU/CPU | PLANNED — needs blind test |
| Voice cloning | consent-gated, local model only if licence allows | hosted | **Fish S2 excluded (non-commercial)** | — | PLANNED |
| Music | ACE-Step 1.5 | hosted music API | **weights LICENSE unclear** | 8–12 GB | PLANNED |
| SFX | licensed library + generator | hosted | per asset | — | PLANNED |
| ASR/subtitles | whisper.cpp multilingual | hosted ASR | MIT | CPU/GPU | IMPLEMENTED (EN) / PLANNED (AR) |
| Translation | LLM | LLM | ToS | — | PLANNED |
| Scene/shot detection | FFmpeg `scdet` | hosted VLM | LGPL/GPL | CPU | PLANNED |
| Smart reframing | tracker + crop | — | — | CPU/GPU | PLANNED |
| Upscale/interpolate | FFmpeg first | — | — | — | PLANNED |
| C2PA / AI disclosure | c2pa tooling (unverified) | platform flags | — | — | PLANNED |
| Social: YouTube | — | Data API v3 (quotas unresolved) | ToS | — | PLANNED |
| Social: TikTok | — | Content Posting API (**private until audit**) | ToS | — | PLANNED |
| Social: Instagram/Facebook | — | Graph API (`is_ai_generated`) | ToS | — | PLANNED |
| Social: X/LinkedIn/Pinterest/Threads/Reddit | — | not researched | — | — | PLANNED |

## Thin slice (Milestone 2)
| Capability | Status | Evidence |
|---|---|---|
| Text-to-speech, English (Windows voices, offline) | IMPLEMENTED+VERIFIED | `ai::tts_sapi::tests` |
| Text-to-speech, Arabic | STUBBED (CapabilityUnavailable: no voice installed) | explicit error test |
| FFmpeg assembly: Ken Burns, subtitles, ducking, loudness | IMPLEMENTED+VERIFIED | `ai::assemble::tests` (placeholder inputs) |
| Automated QA (duration, loudness, black/freeze/silence) | IMPLEMENTED+VERIFIED | `qa_flags_*` test |
| Thin-slice workflow + incremental regeneration | IMPLEMENTED+VERIFIED with test doubles for LLM/image | `ai::film::tests` |
| Image generation | STUBBED (no provider) | CapabilityUnavailable |
| Video generation | STUBBED (no provider) | CapabilityUnavailable |
| Music generation | STUBBED (no provider) | CapabilityUnavailable |
| Planning with Claude | IMPLEMENTED-UNVERIFIED live (contract-tested only, no key) | `ai::provider::tests` |
| C2PA signing | PLANNED | metadata flag only |
| Story bible + continuity (prompt injection, minimal regeneration) | IMPLEMENTED+VERIFIED (cache-key level, with test image double) | `editing_a_characters_wardrobe_*` |
| Films panel in Settings (create, review, approve, QA result) | IMPLEMENTED+VERIFIED up to the missing-provider refusal; full flow untested with real providers | `scripts/e2e/t_films.js` 7/7 |
| Provider router + circuit breaker | IMPLEMENTED+VERIFIED | `ai::router::tests` (3) |
| Hosted image + speech adapters (OpenAI-compatible shape) | IMPLEMENTED-UNVERIFIED (mock-server contract tests only; no real service called) | `ai::hosted::tests` (5) |
| QA -> shot mapping + one targeted repair | IMPLEMENTED+VERIFIED (image double) | `qa_finds_a_black_shot_*` |
| Footage analysis + justified cut list + render | IMPLEMENTED+VERIFIED on synthetic footage with known structure; detectors only (no content judgement) | `ai::analyze::tests` (3) |
| Publishing calendar, scheduler, approval, limits, retries | IMPLEMENTED+VERIFIED with a publisher double | `ai::social::tests` (7), `scripts/e2e/t_social.js` |
| YouTube / TikTok / Meta adapters | PLANNED (no adapter; due posts fail with CapabilityUnavailable) | - |
| Platform metrics | IMPLEMENTED (store) / no data source yet; never estimated | `ten_promos_*` |
| MCP server (stdio) | IMPLEMENTED+VERIFIED at protocol level and over the real binary; no third-party client tried | `ai::mcp::tests` (3) + manual stdio run |
| Arabic UI for films/publishing panels | IMPLEMENTED (unreviewed by a native speaker) | `src/i18n/ar-ai.js` |
| Film from the user's own script and media (no AI service) | IMPLEMENTED+VERIFIED | `a_film_from_the_users_own_script_*`, `scripts/e2e/t_ownfilm.js` |
| Open a finished film in Studio and export it | IMPLEMENTED+VERIFIED | `scripts/tests/t_engine.mjs`, `scripts/e2e/t_ownfilm.js` |
| AI Studio agent loop (streaming, tools, approvals, stop) | IMPLEMENTED-UNVERIFIED against the live API (mock protocol tests only) | `ai::agent::tests` (5) |
| AI Studio chat view | IMPLEMENTED+VERIFIED in the app with scripted events; no live model | `scripts/e2e/t_agent.js`, `scripts/e2e/t_agent_stream.js` |
| Web view hardening (policy, folder-only open, shell-free links, text-file allow-list, path checks) | IMPLEMENTED+VERIFIED in a packaged debug build | `safety::tests` (3), `scripts/e2e/t_walk.js` |
| One approval = one execution; stored emergency stop | IMPLEMENTED+VERIFIED (unit) | `ai::tools::tests` |
| Resume of films interrupted by app exit | IMPLEMENTED-UNVERIFIED (lease logic unit-tested; no live restart test) | `only_runs_without_a_fresh_lease_are_orphaned` |
| Capability registry, index, availability, on/off, manifest import/export | IMPLEMENTED+VERIFIED (keyword + trigram search; no embeddings, signatures or runtimes for imports) | `ai::registry::tests`, `ai_capabilities::tests`, `scripts/e2e/t_caps.js` |
| Task system: dependency trees, checklists with evidence, leases, tool-task runner, films as tasks, Tasks screen | IMPLEMENTED+VERIFIED (core; see COVERAGE.md for what is missing) | `ai::tasks::tests`, `ai_tasks::tests`, `scripts/e2e/t_tasks.js` |
| Layered rules, built-in hooks, price guard, plugin opt-in | IMPLEMENTED+VERIFIED (core; see COVERAGE.md) | `ai::rules::tests`, `ai::hooks::tests`, `ai_rules::tests`, `scripts/e2e/t_rules.js` |
| Agent Skills (format, 13 built-ins, quarantine, load on demand) | IMPLEMENTED+VERIFIED (no live model; no scripts) | `ai::skills::tests`, `scripts/e2e/t_skills.js` |
| Outside MCP servers (stdio and HTTP) with per-tool allow and pinning | IMPLEMENTED+VERIFIED against a test server only; no sandbox or OAuth | `ai::mcp_host::tests`, `ai_mcp::tests`, `scripts/e2e/t_mcp.js` |
| MCP server: revision 2026-07-28, resources, prompts | IMPLEMENTED+VERIFIED at protocol level; no third-party client | `ai::mcp::tests` |
| Agent profiles, parallel helpers, loop guard | IMPLEMENTED-UNVERIFIED against a live model (mock tests; screen checked) | `ai::agents::tests`, `ai::agent::tests`, `scripts/e2e/t_agents.js` |
| Automations: schedules and events with dry run, limits and auto-pause | IMPLEMENTED+VERIFIED (internal triggers only) | `ai::automation::tests`, `ai_automation::tests`, `scripts/e2e/t_autos.js` |
| Notifications: in-app centre and signed webhook | IMPLEMENTED+VERIFIED (local receiver) | `ai::notify::tests`, `scripts/e2e/t_notify.js` |
| Windows alerts | IMPLEMENTED-UNVERIFIED | never shown in a test |
| Plugin packs and capabilities hub | IMPLEMENTED+VERIFIED (unsigned; core only) | `ai::packs::tests`, `scripts/e2e/t_packs.js` |
| World model, situation digest, change ledger and pause switch | IMPLEMENTED+VERIFIED (core; no live model) | `ai::world::tests`, `ai::governance::tests`, `scripts/e2e/t_autonomy.js` |
| Multiple model providers (hosted, local, custom) | IMPLEMENTED-UNVERIFIED (stand-in servers only; no real provider called) | `ai::llm::tests`, `scripts/e2e/t_models.js` |
| Workspace folder: read, search, reviewed edits and commands | IMPLEMENTED+VERIFIED (no live model) | `ai::workspace::tests`, `scripts/e2e/t_workspace.js` |
| MCP configuration editor, resources, prompts, logs | IMPLEMENTED+VERIFIED (test server only; no OAuth) | `ai::mcp_config::tests`, `scripts/e2e/t_mcp_config.js` |
| Project rule files (Cursor format) and rules editor | IMPLEMENTED+VERIFIED (no live model) | `ai::rulefiles::tests`, `scripts/e2e/t_rulefiles.js` |
| AI Studio file tree, editor, mentions, retry and edit | IMPLEMENTED+VERIFIED (stand-in model only; plain editor) | `scripts/e2e/t_studio_ide.js` |

The full feature checklist of the agent-platform prompt is in [COVERAGE.md](COVERAGE.md).
