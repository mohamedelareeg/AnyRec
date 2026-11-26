---
name: failed-job-triage
description: Find why a film or task failed and propose the smallest safe fix.
license: Proprietary, part of AnyRec
metadata:
  anyrec-triggers: "failed, error, stuck, triage, debug, why, فشل, خطأ"
  anyrec-tools: "task.list,task.get,film.status,studio.capabilities"
---

# Failed job triage
1. task__list, then task__get on the failed one: read the failed check, error and history.
2. For films call film__status and studio__capabilities.
3. State the cause with the evidence line. If unknown, say so.
4. Propose one fix, its cost and side effects. Do not retry blindly; a missing provider will fail again.
