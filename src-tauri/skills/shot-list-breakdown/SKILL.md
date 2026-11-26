---
name: shot-list-breakdown
description: Break a script into numbered shots with framing, duration and the file or picture each needs.
license: Proprietary, part of AnyRec
metadata:
  anyrec-triggers: "shot list, storyboard, shots, framing, breakdown, لقطات, ستوريبورد"
  anyrec-tools: "film.script"
---

# Shot list
For each shot: number, seconds (3-8 for narration), framing (wide, medium, close), subject, action, and source: an attached file id or a visual_prompt.
- Vary framing between neighbouring shots.
- A visual_prompt describes one image: subject, setting, light, camera. No text or logos inside it.
- Check that shot lengths cover their narration.
- When the user attached files, use them and say which shots still lack a picture before calling film__script.
