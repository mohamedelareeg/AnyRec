# Implementation audit (A0) - 26 Nov 2026

## Inventory
| Area | Where | Notes |
|---|---|---|
| Desktop shell, commands, hotkeys, windows | `src-tauri/src/lib.rs` | every declared command is registered; the UI calls no missing command |
| Capture, encode, effects | `rec.rs`, `dxgi.rs`, `fx.rs`, `keys.rs`, `perf.rs` | Windows only |
| Library, editors, export | `media.rs`, `src/views/` | |
| Studio timeline | `studio.rs`, `src/studio/` | FFmpeg filtergraph |
| AI core | `src-tauri/src/ai/` | SQLite state, assets, workflows, permissions, tools, ledger, secrets, providers, router, agent, films, footage analysis, publishing calendar, MCP server |
| Tool bindings and AI commands | `ai_tools.rs` | 14 tools; 30 s scheduler thread |
| MCP binary | `bin/anyrec-mcp.rs` | not packaged in the installer |
| Data | `%LOCALAPPDATA%\AnyRec` (database, settings, Studio projects, assets), `Videos\AnyRec` | migrations v1, v2 |
| Windows | main, dock, overlay, draw, cam, fx | one shared permission file |
| Environment variables (names) | `ANTHROPIC_API_KEY`, `ANTHROPIC_MODEL` | keys are otherwise in Windows Credential Manager |
| CI | `.github/workflows/ci.yml` runs `npm run smoke` | never executed: no remote |
| Tests | Rust unit tests, `scripts/tests/t_engine.mjs`, live `scripts/e2e/t_*.js` | 7 Rust tests are ignored (need hardware or a key) |

## Static results
- No `TODO`/`FIXME`/`todo!` markers or test doubles found in production code.
- No secret patterns in git history. `npm audit`: 0 vulnerabilities.
- `cargo audit` and `clippy` are not installed: Rust dependencies and lints are **unverified** (GAP-020).
- About 56 empty `catch` blocks in the UI and about 70 `unwrap`/`expect` calls outside tests (GAP-021).

## Runtime results
- `npm run smoke`: gap scan, UI engine logic, Rust tests, web build, type check.
- Packaged debug build, `scripts/e2e/t_walk.js`: 20 screens including both library editors; no script errors, no policy violations; security probes refused.
- Same build: film from own files -> Studio -> export passed with no policy violations.
- Panel checks (AI, films, publishing, agent, scripted agent stream) passed.
- **Not re-verified here:** screen recording and capture benchmark, camera, overlay and drawing windows, most editor controls, installer build and install, Arabic layout of the new views, any real AI or social service.

## Baseline
Rust unit tests about 31 s; web build under 2 s; debug app build 1 min 53 s with a warm cache. Startup time, memory and render throughput were not measured (GAP-022).
