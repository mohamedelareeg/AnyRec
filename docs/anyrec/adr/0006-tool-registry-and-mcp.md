# ADR-0006 Tool registry is the single control surface
Status: accepted (user approved the direction on 26 Nov 2026)
Decision: Every module registers typed tools (JSON Schema in/out, side-effect class read|write|destructive|spend|publish|account, idempotency key, cost estimate). Agents and the UI call tools only through the registry; the same registry is exposed as an MCP server following spec 2026-07-28 (stateless; verify latest).
Consequences: Existing Tauri commands get wrapped gradually; plugins gain schemas.
