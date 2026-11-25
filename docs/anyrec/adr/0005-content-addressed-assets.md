# ADR-0005 Content-addressed assets with lineage
Status: accepted (user approved the direction on 26 Nov 2026)
Decision: key = sha256(normalised inputs, model id, model version, params, seed). Lineage edges mark downstream assets stale on upstream change. Files stored under the user data dir; metadata in SQLite.
Consequences: Enables per-shot regeneration; requires deterministic normalisation of inputs.
