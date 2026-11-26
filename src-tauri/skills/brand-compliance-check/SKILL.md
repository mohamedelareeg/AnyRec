---
name: brand-compliance-check
description: Check captions, titles and scripts against the user's rules before publishing.
license: Proprietary, part of AnyRec
metadata:
  anyrec-triggers: "brand, compliance, check, guidelines, tone, هوية, مراجعة"
  anyrec-tools: "rule.list"
---

# Brand compliance
- Get rules with rule__list. Only enabled rules count.
- Report each rule as met, broken (quote the text) or not checkable.
- Suggest the smallest rewrite for each broken rule. Never switch rules off to make a check pass.
