# ADR-0007 Permission engine, audit log, secrets
Status: accepted (user approved the direction on 26 Nov 2026)
Decision: Four autonomy modes (Assistant, Approval, Supervised, Autonomous); policy per side-effect class/account/project; spend caps; publish allow-list; emergency stop; append-only audit. OAuth tokens and API keys live in the Windows credential store (envelope-encrypted), are resolved only inside provider/publisher adapters and never serialised into prompts or traces.
Consequences: Architecture tests must fail the build if a token type reaches a prompt builder.
