# Gap register - opened 26 Nov 2026

Status: `fixed+verified` | `fixed, unverified` | `open` | `blocked` | `needs your decision`

| ID | Sev | Type | Location | Gap and evidence | Fix | Status |
|---|---|---|---|---|---|---|
| GAP-001 | P0 | insecure | `lib.rs open_url` | link passed to `cmd /C start`, where `&` starts a second command | no shell; link validated | fixed+verified |
| GAP-002 | P0 | insecure | `lib.rs open_path` | any existing file, programs included, could be launched | folders only | fixed+verified |
| GAP-003 | P0 | insecure | `tauri.conf.json` | no content security policy with the global Tauri API: injected markup could call every command | policy added, inline script blocked | fixed+verified |
| GAP-004 | P1 | insecure | `main.js` | imported profile fields inserted unescaped | escaped | fixed, not tested separately |
| GAP-005 | P1 | insecure | `recover_recording` | `cache\..\x` passed the prefix check and could be deleted | resolved-path check | fixed+verified |
| GAP-006 | P1 | insecure | `studio.rs allowed` | `..` accepted for paths that did not exist | same check | fixed+verified (unit) |
| GAP-007 | P1 | insecure | `media.rs write_text` | any extension, `.bat` included | allow-list | fixed+verified |
| GAP-008 | P1 | insecure | export format | used unchecked as a file extension | allow-list | fixed+verified (unit) |
| GAP-009 | P1 | broken | `ai/tools.rs` | an approval could be replayed without limit | consumed on use | fixed+verified (unit) |
| GAP-010 | P1 | broken | emergency stop | cleared by restarting; not shared with MCP tool calls | stored in the database | fixed+verified (unit) |
| GAP-011 | P1 | incomplete | films | a run interrupted by app exit stayed "running" for ever | lease and resume | fixed, unverified live |
| GAP-012 | P2 | broken | `workflow.rs` | cancel during the last step ended as "done" | cancel wins | fixed+verified (unit) |
| GAP-013 | P2 | broken | `agent_send` | a crash inside a run left the chat locked | caught and reported | fixed, unverified |
| GAP-014 | P2 | docs drift | `CAPABILITIES.md` | built items still listed as planned | rows corrected | fixed |
| GAP-015 | P1 | untested | agent, Claude, hosted adapters | never called a real service | run with your keys | blocked (keys) |
| GAP-016 | P1 | design | spend caps | a model with no price counts as $0, so caps cannot stop it (the UI warns) | paid calls are refused until priced | fixed+verified (unit; decided 26 Nov) |
| GAP-017 | P2 | design | plugins | local plugins run with the full app API and require `unsafe-eval` | plugins are off until switched on, pinned to the file content; limited permissions remain open | partly fixed (decided 26 Nov); `unsafe-eval` stays |
| GAP-018 | P2 | insecure | `read_text`, `studio_import` | read any `.json`/`.txt`, import any media path the web view names | choose files on the Rust side | open |
| GAP-019 | P2 | incomplete | emergency stop | a film already running in the MCP process does not halt between steps | engine reads the stored flag | open |
| GAP-020 | P2 | untested | dependencies | no `cargo audit` or `clippy` | install, add to CI | open |
| GAP-021 | P2 | quality | UI and Rust | silent catches; unwraps outside tests | review by area | open |
| GAP-022 | P2 | untested | recording, installer, performance | not re-verified in this audit | benchmark and install run | open |
| GAP-023 | P2 | missing | installer | MCP binary not bundled; FFmpeg added by hand | package both | open |
| GAP-024 | P2 | untested | CI | never run | push to a remote | blocked (no remote) |
| GAP-025 | P2 | i18n | new views | Arabic unreviewed; right-to-left layout of AI Studio unchecked | check and review | open |
| GAP-026 | P2 | missing | LLM calls | no tracing beyond the cost ledger | observability slice | open |
| GAP-027 | P3 | missing | publishing, video and music generation | no adapters; they fail with an explicit message | needs chosen services | blocked (accounts) |

P0: all three fixed. P1: GAP-015 is blocked; the rest are fixed (two without a separate live test).
