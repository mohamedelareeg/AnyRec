# Agent platform (v4 prompt): gap analysis and slice plan - 26 Nov 2026

Status: **slice 1 built** (capability registry, index, A30 checklist in `COVERAGE.md`). The table below was written before it; `COVERAGE.md` is current. Slices 2 to 10 are built (through the world model and governance). Next: slice 11, planning (candidate plans, probes, replanning), which needs a live model to be meaningful.

## Dependency check
The prompt assumes the *Intelligence System Prompt* was run first (LLM gateway, several providers with your own keys, token metering, Brief Builder). The code has one LLM provider (Anthropic) and a cost ledger: **no gateway, model registry or Brief Builder.** The standards the prompt names have not been checked against their specifications.

## Where each section stands
| Section | Feature | Today | Status |
|---|---|---|---|
| A1 | Capability registry and index | tool registry only; no manifests, index or lifecycle | PLANNED |
| A2.1 | MCP server | stdio, tools only; no resources, prompts, tasks, apps or OAuth | partial |
| A2.2 | MCP host | none | PLANNED |
| A3 | Agent Skills | none | PLANNED |
| A4 | Rules | none (fixed system prompt) | PLANNED |
| A5 | Hooks | none (permission checks are built in) | PLANNED |
| A6 | Agents and subagents | one chat agent with a step limit and stop | partial |
| A7 | Automation | publishing scheduler only | PLANNED |
| A8, A21 | Notifications | in-app toasts only | PLANNED |
| A9 | Memory, knowledge, prompt registry | none | PLANNED |
| A10 | Guardrails | permissions, caps, audit, content policy; no sandbox or injection test suite | partial |
| A11 | Tracing, evals, run inspector | audit log and cost ledger | PLANNED |
| A12, A13 | Plugins and hub | simple script plugins only | PLANNED |
| A14-A23 | Autonomous layer | none | PLANNED |
| A24-A29 | Task system | durable linear workflows; no task graph or checklists | partial |

Counting these 15 rows: none complete, 5 partial, 10 planned. The line-by-line A30 checklist does not exist yet and belongs to slice 1.

## Proposed decisions
| Choice | Recommendation | Why |
|---|---|---|
| Sandbox for skill scripts and local MCP servers | ship skills without script execution first; evaluate WASM or a Windows job-object sandbox later | the Linux sandboxes named in the prompt do not run natively in this Windows app |
| MCP implementation | compare the official Rust SDK with the current code after reading the current specification | the prompt's specification claims are unverified |
| Notifications | in-app and Windows notifications first | external channels need your accounts |
| A2A | defer | optional in the prompt |
| World-model storage | tables in the existing SQLite database | no new service |
| Learning | proposals only until evaluations exist | self-change governance |

## Slice plan
1. Capability registry, index and the A30 checklist
2. Task model, dependency executor, checklists and leases
3. Rules and hooks with the built-in safety hooks (settles GAP-016 and GAP-017)
4. Skills (no scripts), MCP host, MCP server completion
5. Agent manifests and subagents, automation, notifications
6. Capabilities hub, then the autonomous layer with its governance first

Each slice is tested and labelled before the next. The Part B runtime text is added to the agent prompt only as the features it describes exist, so the agent is never told it has abilities it lacks.
