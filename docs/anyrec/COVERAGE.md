# A30 master coverage checklist

Every line has a status. `VERIFIED` means a test or an app check exists; the note limits what it covers. Generated 26 Nov 2026; counted by `scripts/coverage.mjs`.

## Production
| Item | Status | Note |
|---|---|---|
| idea to treatment | PLANNED |  |
| idea to screenplay and shot list | IMPLEMENTED-UNVERIFIED | Claude, contract-tested only |
| dialogue (several speakers) | PLANNED |  |
| scene and shot breakdown | IMPLEMENTED-UNVERIFIED | same planning step |
| storyboard review and approval | IMPLEMENTED+VERIFIED | stills shown after production; script approval before |
| character bible | IMPLEMENTED+VERIFIED | prompt injection and cache keys, test image double |
| character reference images | PLANNED |  |
| location bible | IMPLEMENTED+VERIFIED | text descriptions only |
| style guide | PLANNED | one style string per film |
| text-to-video | STUBBED | CapabilityUnavailable |
| image-to-video | STUBBED | CapabilityUnavailable |
| video-to-video | PLANNED |  |
| joint audio-video generation | PLANNED |  |
| image generation | IMPLEMENTED-UNVERIFIED | hosted adapter, mock server only |
| image editing (AI) | PLANNED |  |
| avatars and lip-sync | PLANNED |  |
| upscaling and interpolation | PLANNED |  |
| background generation or removal (AI) | PLANNED | chroma key exists in Studio |
| multilingual TTS | IMPLEMENTED-UNVERIFIED | English Windows voice verified; other languages need a service |
| TTS emotion control | PLANNED |  |
| consented voice cloning | PLANNED |  |
| music generation | STUBBED | own music file supported |
| SFX and ambience generation | PLANNED |  |
| audio cleanup | IMPLEMENTED-UNVERIFIED | Studio voice filter |
| audio source separation | PLANNED |  |
| mixing, ducking and loudness | IMPLEMENTED+VERIFIED | film assembly |
| ASR subtitles | IMPLEMENTED+VERIFIED | English, offline |
| subtitle translation | PLANNED |  |
| RTL titles | PLANNED | not checked |
| AI montage from footage analysis | PLANNED | detector-based cuts only |
| footage analysis and cut list | IMPLEMENTED+VERIFIED | detectors, synthetic footage |
| timeline multi-track editing | IMPLEMENTED+VERIFIED |  |
| transitions, effects and colour | IMPLEMENTED+VERIFIED |  |
| aspect, resolution and frame rate | IMPLEMENTED+VERIFIED |  |
| preview and final render | IMPLEMENTED+VERIFIED |  |
| segmented long-form production | PLANNED |  |
| NLE export (OTIO) | PLANNED |  |
| QA: black, freeze, silence, loudness, duration, integrity | IMPLEMENTED+VERIFIED |  |
| QA: visual quality and continuity | PLANNED |  |
| QA: identity and sync | PLANNED |  |
| targeted regeneration | IMPLEMENTED+VERIFIED | test image double |
| C2PA or watermark | PLANNED |  |
| AI disclosure flags | IMPLEMENTED+VERIFIED | metadata and sidecar |
| licence ledger | IMPLEMENTED-UNVERIFIED | recorded per asset |

## Intelligence
| Item | Status | Note |
|---|---|---|
| any-language intent understanding | PLANNED | depends on the model; not tested |
| Intent Graph | PLANNED |  |
| feasibility check | PLANNED | missing capabilities are refused |
| Brief Builder | PLANNED |  |
| creative directions | PLANNED |  |
| candidate plans | PLANNED |  |
| probes | PLANNED |  |
| replanning | PLANNED |  |
| confidence scores | PLANNED |  |
| world model and situation digest | IMPLEMENTED+VERIFIED | read from app records, digest under about 300 tokens; no provider health, quotas, preferences or analytics; no live model has used it |
| explainability (Why?) | PLANNED | audit reasons exist |

## LLM layer
| Item | Status | Note |
|---|---|---|
| Anthropic gateway | IMPLEMENTED-UNVERIFIED | never called live |
| OpenAI-compatible, Gemini, Bedrock, custom and local LLMs | PLANNED |  |
| BYOK with validation and discovery | PLANNED | keys stored; no discovery |
| model registry and versioned prices | PLANNED | user-entered prices |
| routing policies | PLANNED |  |
| fallbacks and circuit breakers | IMPLEMENTED+VERIFIED | media providers; agent uses server-side fallback |
| streaming and tools | IMPLEMENTED-UNVERIFIED | mock protocol only |
| JSON output, vision and embeddings | PLANNED |  |
| pre-request cost estimates | IMPLEMENTED-UNVERIFIED | llm.complete only |
| post-request actuals and usage ledger | IMPLEMENTED+VERIFIED |  |
| dashboards | PLANNED |  |
| budgets and caps | IMPLEMENTED+VERIFIED | unpriced paid calls are refused |
| token minimisation techniques | PLANNED |  |
| prompt caching layout | IMPLEMENTED-UNVERIFIED |  |
| batch APIs | PLANNED |  |
| response cache | PLANNED | asset cache covers media |
| router learning | PLANNED |  |

## Agent platform
| Item | Status | Note |
|---|---|---|
| capability registry and index | IMPLEMENTED+VERIFIED | keyword and trigram search; no embeddings |
| MCP server: tools | IMPLEMENTED+VERIFIED | revision 2026-07-28 and older handshake; no third-party client |
| MCP server: resources and prompts | IMPLEMENTED+VERIFIED | 4 read-only resources, 3 prompts; no third-party client |
| MCP Tasks, multi round-trip, Apps | PLANNED |  |
| MCP OAuth and client metadata | PLANNED |  |
| MCP host: catalog, OAuth, stdio sandbox | PLANNED | local and HTTP servers connect; no catalog, OAuth or sandbox |
| MCP host: namespacing, allowlists, poisoning defence, lazy schemas | IMPLEMENTED+VERIFIED | namespacing, per-tool allow, pinning, caps; schemas are not lazy; tested against our own test server only |
| Agent Skills | IMPLEMENTED+VERIFIED | SKILL.md, progressive disclosure, 13 built-ins, folder import/export, scan, agent proposals; no scripts, zip/git import or workspace/project scopes; not tried with a live model |
| layered rules and AGENTS.md | IMPLEMENTED+VERIFIED | agent guidance and publishing checks; no natural-language editor card or per-turn selection |
| hooks | IMPLEMENTED+VERIFIED | five built-in code hooks on four events; no webhook, judge or human hooks, no time limits |
| agent manifests | IMPLEMENTED+VERIFIED | profiles with tools and limits; no output schema or memory scope; no live model |
| subagents, handoffs, loop guards, agent builder | IMPLEMENTED-UNVERIFIED | parallel helpers, repeat guard, drafts by the agent; tested with a mock model only; no question escalation or re-planning |
| A2A | PLANNED |  |
| plugins (bundles) | IMPLEMENTED+VERIFIED | skills, rules, agents, automations; 4 examples; no signatures, per-project switch, hooks or MCP configs inside packs |
| Capabilities hub | IMPLEMENTED+VERIFIED | overview cards, search, usage counts, Create with AI draft; sections live in Settings; no version history or test buttons |

## Automation and tasks
| Item | Status | Note |
|---|---|---|
| task graph, hierarchy and DAG executor | IMPLEMENTED+VERIFIED | tool tasks run one at a time |
| decomposition | PLANNED |  |
| stale propagation | IMPLEMENTED+VERIFIED | asset lineage and task dependencies; nothing triggers it automatically for tasks |
| checklists, definition of done and evidence | IMPLEMENTED+VERIFIED | few validators; no templates |
| derived progress, ETA and burn | IMPLEMENTED-UNVERIFIED | progress only; no ETA or burn |
| leases, heartbeats and checkpoints | IMPLEMENTED+VERIFIED | unit-tested; no live crash test |
| scheduling | IMPLEMENTED-UNVERIFIED | priority and dependencies only |
| human tasks and inbox | IMPLEMENTED+VERIFIED | no due dates or reminders |
| task views | IMPLEMENTED-UNVERIFIED | tree and inbox only |
| natural-language task control | PLANNED | the agent can draft automations, not control tasks |
| templates, recurring tasks, SLAs, escalation | IMPLEMENTED-UNVERIFIED | recurring runs through automations and 3 templates; no task templates, SLAs or escalation |
| automation engine | IMPLEMENTED+VERIFIED | schedules, manual and 4 internal events, conditions, dry run, run limits, auto-pause; no webhook, platform or analytics triggers, no agent actions, no visual builder |
| goals, goal loop and experiments | PLANNED |  |
| Ops agent, runbooks and incidents | PLANNED | one targeted film repair |
| gap detection and self-authoring | PLANNED |  |
| learning loops | PLANNED |  |
| proactive suggestions and idle preparation | PLANNED |  |
| self-change governance | IMPLEMENTED-UNVERIFIED | proposals attributed, off by default, switch-off; no agent tool for controls (tested); no evaluation, monitoring or rollback |

## Social
| Item | Status | Note |
|---|---|---|
| OAuth accounts | PLANNED |  |
| token vault, refresh and expiry | PLANNED |  |
| quota and rate-limit ledgers | PLANNED | daily post limit only |
| YouTube adapter | PLANNED |  |
| TikTok adapter | PLANNED |  |
| Facebook and Instagram adapters | PLANNED |  |
| X, LinkedIn, Pinterest, Reddit and Threads adapters | PLANNED |  |
| repurposing and smart reframe | PLANNED |  |
| per-platform metadata and thumbnails | PLANNED |  |
| calendar and campaigns | IMPLEMENTED+VERIFIED | publisher double |
| publish status and safe retries | IMPLEMENTED+VERIFIED | publisher double |
| analytics dashboard and AI reports | PLANNED | metrics store only |
| Social Media Manager agent | PLANNED |  |

## Notifications
| Item | Status | Note |
|---|---|---|
| event taxonomy and priorities | IMPLEMENTED+VERIFIED | 7 kinds, 3 priorities; no digest priority |
| in-app notification centre | IMPLEMENTED+VERIFIED | bell, unread count, mark read, open; checked every 7 s, not pushed |
| web and mobile push | PLANNED |  |
| email, Telegram, WhatsApp | PLANNED |  |
| Slack, Discord, Teams, SMS, webhooks | PLANNED | signed generic webhook built and checked locally; no chat services or SMS |
| preferences, quiet hours and digests | IMPLEMENTED-UNVERIFIED | per kind and channel, quiet hours (unit-tested); no digests or per-project settings |
| dedupe, escalation and receipts | IMPLEMENTED+VERIFIED | collapse, dedupe, escalation and retries; no read receipts from outside channels |
| secure actionable links | PLANNED |  |
| localised templates and learned timing | IMPLEMENTED-UNVERIFIED | English and Arabic templates, Arabic unreviewed; no learned timing |

## Platform
| Item | Status | Note |
|---|---|---|
| permission engine and autonomy levels | IMPLEMENTED+VERIFIED |  |
| spend caps | IMPLEMENTED+VERIFIED | unpriced paid calls are refused |
| emergency stop | IMPLEMENTED+VERIFIED |  |
| role-based access and tenant isolation | PLANNED | single-user desktop app |
| audit log | IMPLEMENTED+VERIFIED |  |
| secrets vault | IMPLEMENTED+VERIFIED |  |
| prompt-injection defence | IMPLEMENTED-UNVERIFIED | phrase screen, quarantine, attachment limits; no red-team suite |
| sandboxing | PLANNED |  |
| supply-chain checks | IMPLEMENTED-UNVERIFIED | manifest hash and quarantine; npm audit |
| OpenTelemetry tracing | PLANNED |  |
| run inspector and replay | PLANNED |  |
| eval harness and CI gates | PLANNED | CI never run |
| user feedback | PLANNED |  |
| knowledge base and memory UI | PLANNED |  |
| prompt registry | PLANNED |  |
| context budget manager | PLANNED |  |
| RTL and translated UI | IMPLEMENTED-UNVERIFIED | new views unreviewed |
| accessibility | PLANNED |  |
| backups and data export | PLANNED |  |
| data deletion (GDPR) | PLANNED | app data can be cleared |
| EU AI Act Art. 50 compliance | PLANNED | disclosure flag only; not assessed |
