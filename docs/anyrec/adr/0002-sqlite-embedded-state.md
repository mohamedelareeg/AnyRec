# ADR-0002 SQLite for structured state
Status: proposed
Context: Needs bible, lineage, run journal, audit, quotas, FTS/vector search; today only JSON files. A desktop install cannot require Postgres.
Options: Postgres+pgvector; SQLite+FTS5+sqlite-vec; keep JSON.
Decision: SQLite (WAL) for all structured state; files for media blobs. Postgres remains a future server-tier option behind the same repository interfaces.
Consequences: Single-writer concurrency model; migrations needed from day one.
