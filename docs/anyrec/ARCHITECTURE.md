# AnyRec — Target architecture (Phase 3 proposal)

Adapts the reference design in the prompt to what the audit found: **a single-user Windows desktop app with no server, DB, or queue.** Deviations are justified in ADRs (`adr/`).

## 1. Shape of the system
```mermaid
flowchart LR
  UI[Workspace UI<br/>existing web UI + new screens] -->|Tauri IPC| CORE
  subgraph CORE[Rust core process]
    TR[Tool registry<br/>typed tools + side-effect class]
    PE[Permission engine + audit log + cost ledger]
    WF[Durable workflow engine<br/>SQLite step journal]
    AS[Asset store<br/>content-addressed + lineage]
    DB[(SQLite: bible, assets, runs,<br/>audit, quotas, FTS/vec)]
    RT[Agent runtime<br/>planner + specialists]
    RND[Render backbone<br/>FFmpeg + existing Studio engine]
    TR --- PE
    RT --> TR
    WF --> TR
    WF --> AS --> DB
    PE --> DB
    TR --> RND
  end
  CORE -->|HTTP| PROV
  subgraph PROV[Provider layer]
    H[Hosted APIs: LLM, image, video,<br/>TTS, music, SFX, ASR]
    L[Local workers: ComfyUI / vLLM /<br/>whisper — separate processes]
  end
  CORE -->|OAuth, official APIs| SOC[Publishers: YouTube, TikTok,<br/>Meta, ...]
  EXT[External agents] -->|MCP 2026-07-28| TR
  KS[(OS keystore<br/>tokens, keys)] --- CORE
```

## 2. Key decisions (see ADRs)
| # | Decision | Reason |
|---|---|---|
| 0001 | Stay **Tauri + Rust core + web UI**; add AI as modules inside the existing app | Audit rule 3; existing capture/render/UI are working assets |
| 0002 | **SQLite (embedded)** for all structured state; files for blobs | No server tier on a desktop app; single-binary install |
| 0003 | **Own embedded durable-workflow engine** (step journal in SQLite, timers, signals, human-approval waits) instead of Temporal/Postgres | Temporal needs a server+DB; DBOS needs Postgres; semantics are small and testable |
| 0004 | **Hosted-first provider routing** with local workers optional | Hardware (12 GB laptop GPU, ~5 GB free disk) and licence traps (RESEARCH §C) |
| 0005 | **Content-addressed asset store with lineage** | Incremental regeneration, "change one scene's voice" |
| 0006 | **Tool registry as the single control surface**; MCP server exposes it | Every module AI-controllable without bespoke glue |
| 0007 | **Permission engine + immutable audit**; tokens in OS keystore, never in prompts | Security principle 8 |
| 0008 | **Agent roster** kept small: Director, Writer, Visual (storyboard+character+camera), Audio (voice+music+SFX), Editor, QA, Social (+Analytics). Merged because they run together | Principle 4 |
| 0009 | Compliance by design: C2PA + platform AI flags + consent + licence ledger | EU Art. 50 live since 2 Aug 2026 |

## 3. Data model (SQLite, versioned rows)
`project` · `screenplay(act→sequence→scene→shot)` · `character(ref_assets, embedding, wardrobe_by_scene, voice_profile_id)` · `location` · `style_guide` · `cue(music|sfx, scene_id, spec)` · `timeline(track→clip)` (maps onto the existing Studio project JSON) · `asset(key, kind, uri, inputs[], model, model_version, params, seed, licence_flags)` · `asset_edge(parent, child)` (lineage) · `run(workflow_id, state, plan_json)` · `step(run_id, idx, input_hash, output_asset, attempts, started, ended, cost)` · `approval(run_id, requested_action, status)` · `consent(subject, kind, artifact_uri)` · `quota(platform, account, window, used)` · `audit(actor, tool, args_hash, decision, cost, ts)` · `publication(asset, platform, account, status, remote_id)`.
Asset key = `sha256(normalised inputs ‖ model_id ‖ model_version ‖ params ‖ seed)`; a cache hit returns the stored artifact; a changed upstream marks `asset_edge` children **stale**.

## 4. Contracts (sketch)
```text
Provider<Cap>: describe() -> CapabilityDescriptor{max_duration, resolutions, fps, conditioning[], languages[], cost_model, licence_flags}
               health() ; invoke(req, ctx) -> Artifact | Error{retryable}
Tool:          {name, description, input_schema, output_schema, side_effect: read|write|destructive|spend|publish|account,
                idempotency_key?, estimate(args)->Cost}
Workflow step: pure(fn(input)->asset) with journaled input_hash/output; retries(backoff), timeout, wait_for(approval|timer)
Publisher:     capabilities(), limits(), upload(asset, meta), status(id), analytics(id)  — tokens resolved only inside the adapter
```

## 5. Long-form method (unchanged from the prompt)
Idea → treatment → screenplay → acts/sequences/scenes/shots (≤10–20 s per shot, never claim longer) → continuity anchors (character sheets, location bible, style) → per-shot generation with seeds pinned → per-scene audio → editor agent analyses real clips → QA per shot → regenerate only failures → segment render → concat/master/package. Each stage is a durable DAG node; nothing needs the whole film in memory.

## 6. Resource scheduling
Queues per class: `api-network`, `cpu-render`, `gpu-small`, `gpu-large`. Local GPU workers are *separate processes* reached over HTTP; the scheduler keeps a model resident and batches same-model tasks. Hosted providers dominate in v1; the local path is enabled only when a worker reports capability.

## 7. QA layer
FFmpeg-based checks (decode integrity, `blackdetect`, `freezedetect`, `astats` clipping, `ebur128` loudness, A/V drift) + subtitle-vs-ASR timing + identity similarity vs reference embeddings + VLM review. Every failure → targeted regeneration of that shot only.

## 8. Observability
OpenTelemetry spans for workflow → agent step → tool → provider call (GenAI semantic conventions), per-call token/cost accounting, structured logs with secret redaction, a production-status screen. Existing `perf.json` telemetry becomes the render-stage metric source.

## 9. Workspace UX
Reuse the current shell. New screens (in milestone order): AI assistant + plan review, project dashboard, script/storyboard, Character Studio, generation queue, asset library with lineage view, providers/models/licences, approvals + audit, social accounts, calendar, analytics. Everything the AI does is visible and overridable.

## 10. Roadmap (every milestone ends in a demoable, tested slice)
| M | Slice | Demo / exit test |
|---|---|---|
| 0 | **Stabilise & baseline**: commit current work in logical commits, finish the perf benchmark, add `npm test` / smoke script, CI | `smoke` passes; clean git history |
| 1 | **Foundations**: SQLite schema, asset store + lineage, workflow engine, tool registry, permission/audit/cost ledger, `LLM` provider (Claude) | Kill the process mid-run → run resumes; permission denies a `spend` tool in Assistant mode (tests) |
| 2 | **Thin slice**: idea → script → 3 shots → image+clip → TTS → music → FFmpeg assembly + subtitles → MP4 | Real provider run; honest status labels; golden-media test |
| 3 | Pre-production depth: screenplay structure, storyboard, Character/Location bible, continuity | Edit one character's wardrobe → only affected shots go stale |
| 4 | Audio depth: multi-voice dialogue, music cues, SFX, ducking, loudness, lip-sync, **Arabic voice/ASR** | Blind test result for Arabic; LUFS within target |
| 5 | AI editing engine on real footage analysis | Cut list justified by scdet/VLM output |
| 6 | Long-form scale + incremental re-render | 10-min then 30-min run with a forced worker crash |
| 7 | QA agents + targeted regeneration | Injected defects caught and fixed |
| 8 | Social: YouTube → TikTok → Meta, calendar, analytics, quota ledger | Scheduled private/test uploads; no invented metrics |
| 9 | Autonomy levels + campaigns | Supervised campaign respects caps and allow-list; emergency stop works |

## 11. Top risks
1. **Quality ceiling**: no open model produces a coherent 30-min film; results depend on hosted video models and heavy continuity work. Expect shortfalls, report them.
2. **Cost**: video generation is priced per second; a 30-min film may cost hundreds of USD — needs budgets and previews at proxy quality first.
3. **Licences** (RESEARCH §C) and **Arabic quality** are unproven until spikes run.
4. **Platform access**: TikTok audit (private-only until approved), YouTube quota/audit, Meta app review — weeks of lead time; start paperwork early.
5. **Hardware/disk**: this PC cannot hold large model weights; local inference is optional.
6. **Scope vs. a desktop app**: multi-tenant concerns are deferred; the data model carries `tenant_id` now so a server tier is possible later.
7. **Process**: nothing committed to git yet; performance work still in flight.

## 12. Small safe preparatory refactors proposed (need your OK; none done)
1. Commit the existing work in logical commits (capture overhaul, perf telemetry, UI/installer/i18n).
2. Add `npm test` (engine tests + `cargo test --lib`) and a smoke script wrapping the CDP benchmark.
