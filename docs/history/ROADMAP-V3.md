# AnyRec v3 — scope and phasing

The request is the size of a product line (a recorder + a Premiere/After‑Effects‑style editor + overlay graphics).
It is built in phases, each shipped and tested before the next.

## Phase 1 — UX foundation (visible everywhere)
* One design system: dark "studio" theme, 8‑pt spacing, SVG icon set (no emoji), consistent buttons, inputs, tabs,
  menus, dialogs, tooltips, empty states, focus rings, motion.
* Rebuilt shell: icon rail (Home · Library · Studio · Settings), clearer Home, richer Library, restyled dock.

## Phase 2 — Devices
* Microphone picker (device list, gain, live meter), **system‑audio source picker** (any output device, loopback),
  **camera picker** + resolution, remembered per setup.

## Phase 3 — Live effects while recording (baked into the video)
* Spotlight (dim everything but a circle around the cursor), **focus blur** (blur everything except a spot),
  **smart zoom** (zoom into the cursor on click, ease back), manual zoom hotkey, magnifier, cursor highlight/ripple,
  keystroke display. Toggle from the dock or hotkeys while recording.

## Phase 4 — Overlay manager (shown on screen and recorded)
* Logo (PNG / GIF / WebP / animated), text, **Subscribe animation** (button + bell, every N seconds/minutes),
  lower‑third, timer / clock, progress bar, frames and borders (solid, dashed, glow, neon, gradient, corners),
  stickers. Position, size, opacity, entrance/exit animation, schedule (always / at time / repeat).

## Phase 5 — Studio (multi‑track editor)
* Projects: import recordings and any video / image / audio file, drag to timeline.
* Tracks: video, overlay, audio. Move, trim, split, ripple delete, duplicate, snap, zoom, markers, undo/redo.
* Per‑clip: speed, volume, fades, opacity, position / scale / rotation, crop, colour (brightness, contrast, saturation,
  hue, blur, grayscale, sepia, vignette), text and image/logo clips, transitions (crossfade, dip to black, slide, wipe).
* Real‑time canvas preview; FFmpeg render with progress; presets (YouTube 1080p/4K, vertical, GIF, audio only).

## Later
Keyframes, masks/chroma key, captions (speech‑to‑text), auto‑chapters, motion presets, plugin‑style effects.
