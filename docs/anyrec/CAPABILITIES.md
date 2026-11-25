# AnyRec — Capability matrix (26 Nov 2026)

One status per capability: `IMPLEMENTED+VERIFIED` · `IMPLEMENTED-UNVERIFIED` · `STUBBED` · `PLANNED`.
"Local" / "Hosted" columns are **recommendations from RESEARCH.md**; nothing in the AI rows exists in the code yet.

## Existing product (kept as the render/assembly backbone)
| Capability | Engine | Status | Evidence |
|---|---|---|---|
| Screen/region/window capture | WGC → DXGI → GDI | IMPLEMENTED+VERIFIED (screen); window/effects path re-test pending | Benchmarks 26 Nov: WGC 49–55 fps, 0 repeats after warm-up (`scripts/bench_all.sh`); `perf.json` per recording |
| Hardware encoding | FFmpeg QSV/NVENC/AMF | IMPLEMENTED+VERIFIED (QSV only) | Recordings 26 Nov, `perf.json` encoder=qsv |
| Studio timeline render | FFmpeg filtergraph | IMPLEMENTED+VERIFIED | Real exports 25 Nov (transition, chroma, blend, mask, speed ramp) |
| Live effects (zoom/shake/glitch…) | Rust frame pipeline | IMPLEMENTED+VERIFIED | `fx::tests`, luminance/tint measured on a real recording |
| Offline captions | whisper.cpp base.en | IMPLEMENTED+VERIFIED (English) | transcript editing tested; **Arabic not available** |
| Performance telemetry/heat map | `perf.rs`, `perfview.js` | IMPLEMENTED-UNVERIFIED (UI) | data verified; report dialog not yet viewed live |
| en/ar UI, profiles, wizard, tour, installer | — | IMPLEMENTED+VERIFIED | UI tests 25–26 Nov |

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
| Durable workflows | embedded SQLite journal | — | own code | — | PLANNED (ADR-0003) |
| Tool registry + MCP server | own, MCP 2026-07-28 | — | MIT/Apache | — | PLANNED |
| Permission engine, audit, cost ledger | own | — | — | — | PLANNED |
| C2PA / AI disclosure | c2pa tooling (unverified) | platform flags | — | — | PLANNED |
| Social: YouTube | — | Data API v3 (quotas unresolved) | ToS | — | PLANNED |
| Social: TikTok | — | Content Posting API (**private until audit**) | ToS | — | PLANNED |
| Social: Instagram/Facebook | — | Graph API (`is_ai_generated`) | ToS | — | PLANNED |
| Social: X/LinkedIn/Pinterest/Threads/Reddit | — | not researched | — | — | PLANNED |
