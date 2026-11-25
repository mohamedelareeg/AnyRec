# ADR-0009 Compliance by design
Status: accepted (user approved the direction on 26 Nov 2026)
Context: EU AI Act Art. 50 has applied since 2 Aug 2026; Art. 50(2) marking grace to 2 Dec 2026 only for systems placed on the market before 2 Aug 2026 (law-firm sources; confirm against the Official Journal). Meta supports `is_ai_generated` on media containers; YouTube has a synthetic-content flag.
Decision: Embed C2PA/metadata marking on generated outputs, set platform AI flags on publish, record consent artifacts for cloned voices/likenesses, keep a licence ledger per output.
Consequences: Marking tooling must be chosen and tested in Milestone 2.
