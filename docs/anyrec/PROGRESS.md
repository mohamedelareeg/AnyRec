# AnyRec AI platform — PROGRESS

**Current phase:** Milestone 2 (thin slice) - **local parts complete and verified; cloud parts blocked on provider choices/keys**. Milestones 0 and 1 complete.
**Last updated:** 26 Nov 2026.

## Editor improvements (26 Nov 2026)
- `views/code.js`: light syntax colouring (JS/TS, Rust, Python, C-like, shell, TOML/YAML, JSON, CSS, HTML/XML, Markdown; none above 200,000 characters), tabs (up to 12), find and replace, go to line, comment toggle, indent and auto-indent with undo kept, status line, "Ask the agent" about selected lines.
- Verified: `scripts/tests/test_code.mjs` (now part of smoke, including a randomised check that colouring never alters text), `scripts/e2e/t_editor.js` 20/20 in a packaged debug build. The last small save fix after that run was covered by the web build only.
- Still not an IDE: no code completion, error checking, language servers, regular-expression or project-wide search and replace, multiple cursors, folding, split views, terminal or git.

## AI Studio workspace (26 Nov 2026)
- File tree with filter, a plain-text editor (line numbers, Ctrl+S, conflict detection, drafts kept while the app runs), `@` mentions of files and rules with suggestions, retry reply, edit last message, copy reply. Change review and command runs were added with the workspace tools.
- Verified: unit tests, `scripts/e2e/t_studio_ide.js` 15/15 in a packaged debug build against a stand-in model server. **No real model.**
- Not an IDE like Cursor: no syntax highlighting, multiple tabs, code completion, inline AI edits, language servers, debugger, terminal panel, git view, codebase indexing or semantic search. Retry does not undo what tools already did.

## Rule files and rules editor (26 Nov 2026)
- `ai/rulefiles.rs`: `.anyrec/rules`, `.cursor/rules` (`description`, `globs`, `alwaysApply`), `AGENTS.md` and `.cursorrules` in the workspace. Four kinds: every chat, matching files, loaded by the agent (`rule.load`), or called with `@name`. Off until the user reviews and enables each file; a changed file switches off; instruction-hijacking text is refused.
- Settings > Rules & hooks: create, edit, delete (Recycle Bin) rule files; edit the app's own rules.
- Verified: unit tests, `scripts/e2e/t_rulefiles.js` 12/12 in a packaged debug build. No live model has followed these rules; `@name` injection and the chat context were unit-tested or read in code only.
- Not done: rule folders in subdirectories, `@file` references in rules, rule generation from a chat beyond `rule.propose`; rules are fixed when a chat starts (except rules arriving with files).

## MCP configuration, resources, prompts and logs (26 Nov 2026)
- `ai/mcp_config.rs`: all servers as one editable `mcpServers` JSON document (Cursor shape) with import from a file. `env` and `headers` values go to the credential store and are never shown again; a stored value does not follow a changed program or address; a changed server loses its tool approvals; new or changed programs are confirmed in a Windows dialog.
- Resources and prompts can be browsed and brought into a chat by the user; per-server log (in memory, stored values hidden).
- Verified: unit tests against the test server, `scripts/e2e/t_mcp_config.js` 12/12 and `scripts/e2e/t_mcp.js` 10/10 in a packaged debug build. The Windows confirmation dialog for local programs was not exercised live, and **no third-party MCP server was tried**.
- Not done: OAuth sign-in, the older SSE transport, `${env:...}` expansion, `cwd`, agents reading resources or prompts by themselves, resource templates and subscriptions, project-level mcp.json.

## Workspace tools and system prompt (26 Nov 2026)
- `ai/workspace.rs`: the user opens a folder; agents list, search and read it, and queue edits, new files and PowerShell commands that only the user's click applies; applied edits can be undone. Key files, `.git`, dependency folders and links leading outside are excluded.
- Longer system prompt (working method, honesty, files, safety), with extra tool-protocol notes for local and non-Anthropic models.
- Verified: unit tests, `scripts/e2e/t_workspace.js` 10/10 in a packaged debug build. No real model has used the tools or the prompt, so the prompt's quality is untested.
- Limits: one folder; no delete or rename; text files up to 1 MB; an approved command is not sandboxed and can do anything the user can; external agents using AnyRec's MCP server can also read the open folder and queue proposals.

## All model providers (26 Nov 2026)
- `ai/llm.rs`: Anthropic, OpenAI, Google Gemini (compatible endpoint), OpenRouter, Groq, Mistral, DeepSeek, xAI, Together, Ollama, LM Studio and custom OpenAI-compatible providers. The agent, helpers, film writing and `llm.complete` use any of them. Settings > AI models.
- Adapts to the service: drops or renames a rejected setting, retries rate limits, estimates tokens when none are reported. Keys are per provider and bound to its address. Loopback providers count as free.
- Verified: unit tests against mock servers and `scripts/e2e/t_models.js` 13/13 in a packaged debug build against a stand-in server. **No real provider or model has been called.**
- Not done: images or audio sent to models, per-model capability detection (context size, tool support is a per-provider switch), native Gemini API, prompt caching outside Anthropic.
- Still to come from the same request: stronger system prompt and file tools, fuller MCP, rules editor, AI Studio workspace.

## Agent platform slice 10: world model and governance (26 Nov 2026)
- `ai/world.rs`: a snapshot built from the database (what needs you, work, films, risks, unavailable capabilities, spend, publishing, projects). Tool `world.query`; a short digest is added to a chat message when it changed (earlier turns are not rewritten).
- `ai/governance.rs`: list of agent-proposed changes with state and switch-off, "ran without a click" activity, one pause switch for automations, task runner and publishing scheduler. A test fails if any agent tool looks like it controls permissions, approvals, hooks, budgets or audit.
- UI: Settings > Autonomy.
- Verified: unit tests, `scripts/e2e/t_autonomy.js` 10/10 in a packaged debug build. No live model has read the digest.
- Not done: automatic evaluation, monitoring and rollback of changes, weekly digest message, "Why?" explanations, trust scores, teach mode, provider health and quotas in the snapshot. The forbidden-tool test checks names; a new tool must still be reviewed for what it does.

## Agent platform slice 9: plugin packs and hub (26 Nov 2026)
- `ai/packs.rs`: a pack is one JSON file (skills, rules, agents, automations; no code). Fully checked before install, installed switched off, enabled together (automations stay off), removed completely. The reviewed content is the content installed.
- Four example packs in `src-tauri/packs/`.
- Hub: overview cards on Settings > Capabilities with attention counts, 30-day tool usage, and "Create with AI" which only drafts a chat message.
- Verified: unit tests (all examples install and uninstall cleanly), `scripts/e2e/t_packs.js` 11/11 in a packaged debug build.
- Not done: signatures, a store, per-project switches, hooks / MCP / notification templates in packs, upgrade of an installed pack, version history, per-capability test buttons. Removing a pack also discards edits to what it added.

## Agent platform slice 8: notifications (26 Nov 2026)
- `ai/notify.rs`: events from tasks, approvals, posts, automation pauses and spend caps become notifications; templates in English and Arabic; collapse, dedupe, quiet hours, escalation, retries.
- Channels: in-app centre (bell), a signed webhook that carries no titles or file names, Windows alerts.
- Verified: unit tests (signature checked against RFC 4231), `scripts/e2e/t_notify.js` 11/11 with a local receiver in a packaged debug build. **Windows alerts have never been shown in a test** (enabling them writes a per-user registry entry); quiet hours and escalation were not waited for live; no outside webhook service tried.
- Not done: web / mobile push, email, Telegram, WhatsApp, Slack, Discord, Teams, SMS, digests, learned timing, approve buttons inside notifications, changing preferences by asking the agent.

## Agent platform slice 7: automations (26 Nov 2026)
- `ai/automation.rs`: daily / weekly / every-N-minutes / manual / event triggers (new recording file, task failed, work finished, post failed), typed conditions, `{{event.field}}` in steps; each firing is a task tree run by the task runner under normal permissions.
- Safety: every automation starts off (agent drafts included), dry run, one run at a time, daily limit, duplicate-event protection, pause after 3 failed runs, automations cannot trigger on their own work, emergency stop and `automation.engine` switch.
- Times are this PC's local time (daylight saving included); missed times are skipped. Runs only while the app is open.
- Verified: unit tests, `scripts/e2e/t_autos.js` 11/11 in a packaged debug build including a real new-file trigger. A timed schedule was only unit-tested, not waited for live.
- Not done: webhooks, platform and analytics triggers, agent and nested actions, visual builder, other time zones, per-automation money caps, retry policies beyond the task's own.
- Disk note: the build folder filled the drive during this slice; builds now run with `CARGO_INCREMENTAL=0`.

## Agent platform slice 6: agent profiles and helpers (26 Nov 2026)
- `ai/agents.rs`: profiles (instructions, model, effort, tool allow-list, step and spend limits), four built-ins, user and agent-drafted profiles (drafts start off).
- The producer can call up to 3 helpers in parallel (`agent_delegate`): each sees only its task and its allowed tools, cannot delegate, returns a short result; approvals still reach the user; cost counts against the chat.
- Loop guard: the same call three times running is refused, and the run ends if it keeps happening.
- UI: Settings > Agents, agent picker in the chat (fixed per chat).
- Verified: unit tests with a mock model, `scripts/e2e/t_agents.js` in a packaged debug build. **No live model run**, so delegation quality is unknown.
- Not done: helper questions bubbling to the user, handoff messages other than task and result, re-planning, per-agent memory, output schemas, A2A.

## Agent platform slice 5: MCP host and server (26 Nov 2026)
- Specification revision 2026-07-28 read from modelcontextprotocol.io (core, stdio, Streamable HTTP, discovery, versioning, tools, resources, prompts). Pagination, caching, MRTR and subscription pages were not read in full.
- Host (`ai/mcp_host.rs`): local programs and web servers, current revision with fallback to the `initialize` handshake. Tools start off, default to "destructive", are pinned to name + description + schema and re-checked before each call, namespaced `mcp.<server>.<tool>`, capped at 20k characters and 30 calls a minute, failing servers switch off after 5 errors. Local programs get a minimal environment and need a Windows confirmation to add.
- Server: `server/discover`, per-request `_meta`, result types and cache fields, resources and prompts, older clients still served.
- Verified: unit tests against `scripts/e2e/mcp_mock.mjs` (a test double) over stdio and HTTP in both eras; `scripts/e2e/t_mcp.js` in a packaged debug build over HTTP; the real binary answered discover and resources/list. **No real third-party server or client has been tried.** The local-program confirmation dialog was not clicked in a test.
- Not done: sandbox, OAuth, catalog, HTTP server transport, tasks, multi round-trip input, apps, subscriptions, `x-mcp-header`, connection reuse, per-agent server limits.

## Agent platform slice 4: Agent Skills (26 Nov 2026)
- `ai/skills.rs` follows agentskills.io/specification (read 26 Nov): `SKILL.md` frontmatter and naming rules, name and description in the index, body on `skill.load`, reference files on `skill.read`.
- 13 built-in skills in `src-tauri/skills/`. User skills live in `%LOCALAPPDATA%\AnyRec\skills`: quarantined on import, change or agent proposal; phrase scan blocks enabling; scripts are never copied or run.
- Settings > Skills: read, enable, import, export, remove. The agent is given the enabled index when a chat starts.
- Verified: unit tests including a selection check on 10 typical requests (keyword retrieval only), `scripts/e2e/t_skills.js` in a packaged debug build. **Whether a live model picks and follows skills well is untested.**
- Not done: script sandbox, zip/git/registry import, workspace and project scopes, per-skill success tracking, drafting a skill automatically from a finished run. Frontmatter parsing covers the common YAML forms, not all of YAML.

## Agent platform slice 3: rules and hooks (26 Nov 2026)
- `ai/rules.rs`: layered rules (workspace > brand > project > user > session), guidance digest (capped about 600 tokens, fixed per chat), check/block publishing rules (length, required text, banned words, quiet hours in the engine), linter, AGENTS.md import/export. Agent proposals and imports start switched off.
- `ai/hooks.rs`: cost guard, message and result credential redaction (safety, locked), instruction screen and publishing rules (switchable). Blocks are audited.
- Decisions applied: paid model or remote service calls are refused without a price (GAP-016); plugins are off until enabled and switch off when their file changes (GAP-017, partly).
- Verified: unit tests, `scripts/e2e/t_rules.js` in a packaged debug build (agent-proposal step covered by unit test only, because the app was in read-only mode).
- Not done: webhook / judge / human hooks, hook time limits, the other lifecycle events, rules for anything but the agent and publishing, a quiet-hours form in the UI, rule proposal cards in chat, conflict one-click fixes. Redaction matches known key shapes only.

## Agent platform slice 2: task system (26 Nov 2026)
- `ai/tasks.rs`: task trees with dependencies (cycles refused), checklists, evidence, definition of done, leases/heartbeats/checkpoints, retries, pause/resume/cancel, stale propagation, append-only history, computed progress.
- `ai_tasks.rs`: tool tasks run under the normal permission engine (approval parks the task); films appear as 7-step task trees checked against the real output file; agent tools `task.list/get/create/claim/submit`. The agent cannot pass human checks, waive anything, or satisfy an automatic check with its own report.
- **Tasks** screen: tree, My inbox, tick / waive / approve / pause / cancel / retry, history.
- Verified: unit tests, `scripts/e2e/t_tasks.js` 9/9 in a packaged debug build. Not done: ETA and cost burn, board/timeline/calendar views, templates, recurring tasks, natural-language batch control, parallel execution, assigning people, a live crash-and-resume test.

## Agent platform slice 1: capability registry (26 Nov 2026)
- `ai/registry.rs`: manifests (A1) in the database, validation, built-ins generated from the tool registry (24 entries, index about 570 tokens), availability with a fix per missing need, JSON import (quarantined, untrusted, re-quarantined on change) and export, audited changes.
- Switching off is enforced for tools, the chat agent, both automations and the MCP server. Providers have no switch. The agent can search capabilities but cannot change them.
- Search is keyword plus trigram similarity (English and Arabic words). Not done: embeddings, YAML manifest files, lazy loading of tool schemas in the agent, signature checking, evals.
- A30 checklist: `COVERAGE.md` (148 items), counted by `scripts/coverage.mjs`.

## A0 audit (26 Nov 2026)
Audit in `IMPLEMENTATION_AUDIT.md`, gaps in `GAP_REGISTER.md`, next-platform analysis in `AGENT_PLATFORM.md` (awaiting approval). Fixed: command injection when opening links, program launch through "open folder", missing content security policy, path and file-type checks, approval replay, emergency stop persistence, resume of interrupted films. `scripts/gapscan.mjs` now runs first in smoke and CI.

## AI Studio agent (26 Nov 2026)
- New **AI Studio** view: prompt box with attachments, autonomy / model / effort pickers, streaming thinking and replies, a card per tool call, inline approvals, plan checklist, storyboard with film approval, video preview, Open in Studio, saved chats, stop (button or Esc).
- Engine `ai/agent.rs`: streaming Messages API tool loop (adaptive thinking, history replayed unchanged, server-side refusal fallback, spend caps, emergency stop). Every tool goes through the permission engine; the agent cannot approve a film's script.
- Verified: engine against a local mock of the streaming protocol (5 Rust tests); UI in the running app (`scripts/e2e/t_agent.js` 14/14, `scripts/e2e/t_agent_stream.js` 7/7 with scripted events). **Never run against the real API** (no key). Arabic layout of this view not checked.
- UX basis: published agent-interface articles (plan checklist, visible tool calls, approvals before costly steps, storyboard sign-off). No hands-on study of Cursor, Claude or video-agent products was done.

## Own-material films + Studio hand-off (26 Nov 2026)
- A film can be made with **no AI service**: own script, own pictures/video per shot, typed narration (Windows voice) or own recordings, own music. A video shot without narration keeps its sound. Originals are never modified; shots can also mix own files with generated images.
- A finished film opens in Studio as an editable project (shots, voice, music, captions); Studio export works on it and defaults to loudness normalisation.
- Verified live with generated test files (`scripts/e2e/t_ownfilm.js`, 11/11; film -14.1 LUFS, Studio export -15.0 LUFS). The native file-picker clicks were not automated.
- Limits: a video clip shorter than its shot holds the last frame in the film but leaves a gap in the Studio timeline; the own-material form is not saved across app restarts.

## Everything buildable without keys (26 Nov 2026) - 70 Rust tests, smoke OK, live checks 10/10 + 11/11 + 7/7
Built and verified here: provider router with circuit breaker (`router.rs`); OpenAI-compatible image/speech adapters, contract-tested against a local mock server (`hosted.rs`, configured in Settings > AI films); QA defects mapped to shots with one targeted repair that regenerates only the affected shot (`film.rs` repair step); footage analysis -> cut list where each cut cites its detector measurement, plus rendering (`analyze.rs`, tools `footage.analyze` / `footage.cut`); publishing core: calendar, durable scheduler (30 s tick), approval, allow-list, per-platform daily limits, retry/backoff, AI-disclosure flag, "ten promos over two weeks" slot planner, metrics stored only when a platform reports them (`social.rs`, Settings > Publishing); MCP stdio server over the tool registry (`mcp.rs`, binary `anyrec-mcp`, checked end to end over stdin/stdout); film/social tools registered; Arabic strings for the new panels.
**Not verifiable without accounts/keys (all labelled in CAPABILITIES.md):** real Claude output, real image/voice/video/music services, YouTube/TikTok/Meta adapters (no adapter exists: due posts fail with CapabilityUnavailable), C2PA signing, Arabic voice quality, a real MCP client session.
Backlog: AI editing decisions that need a vision model (this PC has none configured), long-form 10/30-minute runs with real providers, multi-voice dialogue, Studio export timing, GPU % in the heat map, packaging `anyrec-mcp.exe` into the installer.

## Milestone 3 (partial) + Films panel (26 Nov 2026)
Done and verified: story bible (characters, locations) injected into every shot that references them, so editing one character's wardrobe regenerates only those shots (`ai::film::tests`, 51 Rust tests pass); Settings > "AI films (preview)" panel (capability cards, idea form, plan review with approve/reject, step progress, QA result, notes about what was missing) checked live in the app (`scripts/e2e/t_films.js`, 7/7) - start is refused with `CapabilityUnavailable` while no image provider exists.
Not done: screenplay structure/storyboard images, continuity checks beyond prompt injection, Arabic translations of the new panel (strings are English only for now), and everything that needs real providers (image/video/music/Arabic voice), real LLM output, or platform apps (Milestones 4-9).

## Milestone 2 results (26 Nov 2026)
Built: provider capability traits (`ai/capabilities.rs`), Windows SAPI text-to-speech (`tts_sapi.rs`), FFmpeg assembly + QA (`assemble.rs`), durable `thin_slice` workflow (`film.rs`: plan -> approval gate -> visuals -> narration -> music -> assemble -> qa).
Verified (48 Rust tests pass): real English speech from installed Windows voices; 3-shot film assembly with burned subtitles, narration, ducked music, two-pass loudness (-14 +/- 1.5 LUFS), AI-disclosure metadata, .srt/.vtt/provenance sidecars; QA detects black/frozen/silent/wrong-loudness defects; end-to-end workflow with test doubles for LLM+image (tests only) and real TTS + real FFmpeg; editing one shot regenerates only that shot.
**Not done / not verifiable here:** no image, video or music provider exists -> those steps fail with `CapabilityUnavailable` (no placeholder media in the product path); no Arabic voice installed; real LLM call untested (no API key); no UI to start a film yet.
Test-infra fix: the emergency-stop flag is per-thread in test builds (parallel tests used to halt each other).

## Milestone 1 results (26 Nov 2026)
Code: `src-tauri/src/ai/` (db, assets, workflow, perm, ledger, tools, provider, secrets, mod) + `src-tauri/src/ai_tools.rs` (built-in tools + Tauri commands) + Settings > "AI control (preview)".
| Exit criterion | Result | Evidence |
|---|---|---|
| Kill the process mid-run -> run resumes | PASS | `ai::workflow::tests::survives_a_hard_crash_and_resumes`: a child process `abort()`s inside step 2; a new process opens the same SQLite file, finds the run via `unfinished()`, resumes; step 1 ran once, step 2 twice (at-least-once for the interrupted step), step 3 once |
| Permission engine denies a spend tool in Assistant mode | PASS | `ai::tools::tests::assistant_mode_denies_a_spend_tool_and_never_runs_it` |
| 40 Rust tests, 0 failures (2 ignored: live API test, crash helper) | PASS | `cargo test --lib ai::` |
| Live app: tools, permissions, approval, estop, audit, Settings panel | PASS (11/11) | `scripts/e2e/t_ai.js` through the running app (note: it left append-only audit rows in the real database by design) |
| LLM provider against the live API | NOT RUN | needs `ANTHROPIC_API_KEY`; contract tests use a local mock server |
Known limits: a timed-out step's thread keeps running (documented); costs are $0 until the user enters model prices (none hard-coded); only one LLM provider; no router/circuit breaker yet; MCP server not built.

## Done this session (docs only, no application code touched)
| Item | File | Status |
|---|---|---|
| Orientation, test baseline | `AUDIT.md` §5 | done — `cargo test --lib`: 1 pass / 5 ignored; `node scripts/tests/t_engine.mjs`: pass |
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

- Rust: `cd src-tauri && cargo test --lib`
- Studio logic: `node scripts/tests/t_engine.mjs`
- Capture benchmark (needs dev app on CDP :9222): `bash scripts/bench/bench_all.sh "auto 30" "auto 60"`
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
