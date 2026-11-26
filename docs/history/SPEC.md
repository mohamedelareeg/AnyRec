# AnyRec — product spec (v2)

Research basis: how CleanShot X, Loom, the macOS capture toolbar (Shift‑Cmd‑5), Windows Snipping Tool, OBS Studio,
Camtasia, ScreenFlow, Screen Studio, ShareX and Bandicam handle capture. Where public docs were thin, the common
pattern across these tools is used. The decisions below are what AnyRec copies, and why.

## 1. Capture selection — the main UX decision

What the pro tools do, and what we adopt:

| Pattern | Seen in | AnyRec |
|---|---|---|
| Selection happens **on the real desktop**, not in a thumbnail inside the app | macOS toolbar, CleanShot, Snipping Tool, ShareX | **Full‑screen overlay** over the live desktop (dim + crosshair) |
| Window mode = **hover to highlight, click to choose** | macOS, CleanShot, Snipping Tool | Hover outlines the window under the cursor with its title + size; click selects |
| Region = drag, then **adjust with handles** before recording; Enter/Space confirms | macOS, CleanShot | Drag, 8 handles, move by dragging inside, arrow keys nudge 1px (Shift = 10px) |
| Live **size read‑out** while dragging | all | `1280 × 720` badge following the cursor |
| **Aspect/size presets** for the region | CleanShot, Camtasia | 16:9, 4:3, 1:1, 9:16 (vertical), 720p, 1080p, custom W×H typed in the dock |
| Mode switch in a **small toolbar**, not a page | macOS, Snipping Tool | The dock (below) has Screen / Window / Region buttons |
| **Esc cancels**, last region is remembered | all | Esc closes the overlay; last region restored next time |
| Multi‑monitor: overlay covers all, selection snaps to one monitor in Screen mode | macOS, OBS | Overlay on the monitor under the cursor; monitor picker in the dock |
| Recording options live **in the toolbar** before pressing Record | macOS Options menu, Loom | Dock has mic, system audio, camera, cursor, quality, timer, presets |

## 2. The floating dock (outside the app)

A small always‑on‑top window, draggable anywhere, remembers its position.

* **Pin / unpin** — pinned = stays above all windows; unpinned = behaves like a normal window.
* **Collapse** to a thin pill showing only the timer + stop.
* Pre‑record layout: mode (Screen / Window / Region / Camera‑only), source info, preset picker, mic / system /
  camera / cursor toggles, quality, countdown, **Record**, screenshot, settings, close.
* Recording layout: timer, pause/resume, stop, restart, discard, mic mute, camera show/hide, pen/draw, highlight
  cursor, screenshot, minimize.
* Excluded from the recording (content protection) so it never appears in the video.
* Global shortcuts mirror every button.

## 3. Screen + camera together

Camera "card" window, always on top, **included in the recording** (it is on screen):

* Shape: circle, rounded square, square, 16:9 rectangle.
* Size: slider (small → large), snap‑to corners (TL / TR / BL / BR) or free drag, double‑click = full‑screen camera.
* Style: border colour + width, shadow, mirror, brightness/contrast, background blur (CSS filter) and frame colour.
* Device picker (camera + resolution).
* Show/hide while recording without stopping.

## 4. Presets (what a course/tutorial creator needs)

| Preset | Capture | Quality | Audio | Camera | Cursor |
|---|---|---|---|---|---|
| Tutorial | Screen | 1080p 30 | mic + system | bottom‑right circle | highlight + click ripple |
| Course lecture | Screen | 1080p 30 high | mic | bottom‑left rounded | highlight |
| Software demo | Window | 1080p 30 | mic | off | highlight + click ripple |
| Gameplay | Screen | 1080p 60 | system + mic | bottom‑right small | off |
| Quick share | Region | 720p 30 small file | mic | off | highlight |
| Vertical / Shorts | Region 9:16 | 1080×1920 | mic | top | highlight |
| Meeting / call | Screen | 1080p 30 | mic + system | off | off |
| Presenter only | Camera | 1080p 30 | mic | full | — |

User can save current settings as a custom preset.

## 5. Recording settings (all reachable before and, where possible, during recording)

Video: resolution scale (native / 1080p / 720p), fps 24/30/60, quality (small / balanced / high / lossless‑ish),
format MP4 (H.264). Cursor: highlight, click ripple, size/colour. Audio: mic device, system audio, gain,
noise reduction. Timing: countdown 0/3/5/10 s, auto‑stop after N minutes. Output: folder, filename pattern.
Hide desktop icons while recording. Keystroke overlay (show pressed keys). Watermark/logo (planned).

## 6. Roadmap beyond this milestone

Auto‑zoom on clicks, cursor smoothing, background/padding/rounded‑corner "beautify" export, scrolling capture,
GIF/WebP presets, transcript + captions, chapters, upload/share links, per‑clip camera layout in the editor,
multi‑track timeline with text/arrow/spotlight overlays, blur regions in video.
