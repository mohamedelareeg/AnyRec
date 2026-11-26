# Test report

[Documentation](../README.md) · [Gallery](../gallery.md)

Run on 26 November 2026, version 0.1.0, Windows 11, one PC.

## Results
| Suite | Result |
|---|---|
| Rust unit tests | 177 passed, 0 failed, 7 ignored (need hardware or a real key) |
| Editor and Studio logic, gap scan, coverage, web build, Rust check | Passed |
| In-app checks (`python scripts/e2e/run_all.py`) | 274 passed, 0 failed, 3 skipped |
| Recording, screenshot and export (`t_capture`, with a test window open) | 16 passed, 0 failed |

Skipped in the full run: opening an image in the walk-through (the demo library had none), an agent rule proposal refused by the permission mode, and window capture (no test window found in that run; it passed in the separate run).

## What the in-app checks cover
| Area | Scripts |
|---|---|
| Every screen, security probes | `t_walk` |
| Permissions, audit, autonomy | `t_ai`, `t_autonomy` |
| AI Studio, workspace, editor | `t_agent`, `t_agent_stream`, `t_workspace`, `t_studio_ide`, `t_editor` |
| Models, MCP | `t_models`, `t_mcp`, `t_mcp_config` |
| Rules, skills, agents, packs, capabilities | `t_rules`, `t_rulefiles`, `t_skills`, `t_agents`, `t_packs`, `t_caps` |
| Tasks, automations, notifications | `t_tasks`, `t_autos`, `t_notify` |
| Films and publishing | `t_films`, `t_ownfilm`, `t_social` |
| Capture, editing, export | `t_capture` |

## Not tested
- Camera, microphone and system sound capture
- NVIDIA and AMD encoders (only CPU and Intel Quick Sync)
- Real AI model providers, third-party MCP servers, social platforms
- Installing from the released installer, and running the portable zip
- Windows alerts, and the confirmation dialog for local MCP programs
- Other PCs, Windows 10, multiple monitors
