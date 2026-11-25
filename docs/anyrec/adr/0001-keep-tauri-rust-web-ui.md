# ADR-0001 Keep Tauri + Rust core + web UI
Status: accepted (user approved the direction on 26 Nov 2026)
Context: Audit shows a working Tauri 2 desktop app (capture, FFmpeg render, Studio, installer). Rewriting would discard verified assets.
Options: (a) keep and extend; (b) new server web app; (c) Electron/.NET rewrite.
Decision: (a). AI modules live in the Rust core; heavy inference lives in out-of-process workers.
Consequences: Windows-only for now; no multi-tenant server in v1 (data model carries tenant_id for a later tier).
