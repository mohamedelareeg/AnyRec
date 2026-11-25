# ADR-0004 Hosted-first provider routing, local optional
Status: accepted (user approved the direction on 26 Nov 2026)
Context: Dev PC = 12 GB laptop GPU, ~5 GB free disk. Only Wan 2.2 is a verified permissive open video model; LTX (<$10M revenue), Hunyuan (territory limits), Fish S2 (non-commercial) and ACE-Step weights (licence file unclear) carry traps.
Decision: One interface per capability with licence flags; router prefers hosted providers, enables local workers (ComfyUI/vLLM/whisper) only when they report capability; commercial paths refuse models whose licence flag is unresolved.
Consequences: Cost ledger and budgets are mandatory; offline mode limited to ASR/FFmpeg.
