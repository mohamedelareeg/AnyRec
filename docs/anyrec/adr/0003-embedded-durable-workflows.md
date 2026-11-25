# ADR-0003 Embedded durable-workflow engine
Status: accepted (user approved the direction on 26 Nov 2026)
Context: Long, expensive, multi-hour runs must survive crashes, wait days for approval, and re-run only stale nodes. Research (vendor blogs, unverified): Temporal needs a server+DB; DBOS needs Postgres; Inngest core is BSL; Restate is a binary.
Options: Temporal; DBOS; Restate; hand-rolled journal on SQLite.
Decision: Small in-process engine with Temporal/DBOS semantics (step journal keyed by input hash, retries/backoff, timers, signals, approval waits, cancellation) on SQLite. Interface kept narrow so Temporal can replace it in a server tier.
Consequences: We own correctness; mitigated by crash-injection tests (kill mid-step, assert resume, assert no duplicate paid calls).
