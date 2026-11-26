# AnyRec 360 — complete feature catalogue

Goal: one application that covers the whole video workflow — **capture → live production → edit → motion graphics →
audio → export → publish → manage** — combining what people use OBS Studio, Camtasia, ScreenFlow, Loom, Screen Studio,
CleanShot, Premiere Pro, After Effects, DaVinci Resolve, Audacity, Descript and Canva Video for.

Legend: ✅ built · 🟡 partly built · ⬜ planned. Priority: **P1** next · **P2** soon · **P3** later.

---

## 1. Capture sources
| Feature | Status | Notes |
|---|---|---|
| Full screen, multi‑monitor pick | ✅ | |
| Window capture (hover‑to‑pick, real z‑order) | ✅ | skips cloaked/UWP ghosts |
| Region capture with handles, presets, nudge | ✅ | |
| Camera‑only | ✅ | |
| Screen + camera card (shape, size, border, mirror, filters, corner) | ✅ | |
| Multi‑source scenes (screen A + screen B + camera + image) | ⬜ P1 | OBS‑style scene collection |
| Capture all monitors as one canvas | ⬜ P2 | |
| Game capture (DXGI / hooked) for GPU games | ⬜ P2 | desktop‑dup fallback |
| Capture a single audio app (per‑app audio) | ⬜ P2 | WASAPI process loopback |
| Browser source (URL → overlay) | ⬜ P3 | chat, alerts, widgets |
| Image / video / slideshow / text / colour sources | ⬜ P2 | |
| Virtual camera output (use AnyRec as a webcam in Zoom/Meet) | ⬜ P3 | |
| Capture card / HDMI / phone as camera (UVC, NDI) | ⬜ P3 | |
| Scrolling capture (long pages) | ⬜ P3 | |
| Timelapse / interval capture | ⬜ P3 | |
| Screenshot: region, window, delay timer, OCR copy text | 🟡 | screenshot ✅, delay/OCR ⬜ P2 |
| GIF / WebP / APNG direct recording | ⬜ P2 | |
| Cursor: highlight, click ripple, size/colour | ✅ | |
| Cursor: hide, custom cursor image, smoothing, auto‑hide when idle | ⬜ P2 | |
| Hide desktop icons / notifications (focus assist) while recording | ⬜ P2 | |
| Mouse click sounds | ⬜ P3 | |

## 2. Recording engine & quality
| Feature | Status |
|---|---|
| H.264 MP4, 24/30/60 fps, CRF presets, scale‑down | ✅ |
| Audio: mic + system loopback, device pick, gain, noise reduction, mute live | ✅ |
| Pause/resume, countdown, auto‑stop, restart, discard | ✅ |
| Hardware encoders (NVENC / QuickSync / AMF) | ⬜ P1 |
| H.265 / AV1 / ProRes / WebM VP9 (with alpha) outputs | ⬜ P2 |
| Separate audio tracks per source (mic, system, apps) in the file | ⬜ P1 |
| Variable bitrate / CBR / custom bitrate; keyframe interval | ⬜ P2 |
| Dropped‑frame & CPU/GPU/disk meters during recording | ⬜ P1 |
| Replay buffer (save the last 30 s on hotkey) | ⬜ P2 |
| Record to segments (crash‑safe), auto‑recover after crash | ⬜ P1 |
| Schedule a recording (start at time / on app launch) | ⬜ P3 |
| Record webcam as separate file (iso‑record) for re‑framing later | ⬜ P1 |
| Record cursor/click/keystroke **metadata** for post‑production zoom | ⬜ P1 |

## 3. Live production (OBS‑class)
| Feature | Status |
|---|---|
| Spotlight / focus blur / smart zoom while recording | 🟡 (built, needs more testing) |
| On‑screen overlays: logo, animated logo, subscribe, lower third, timer, progress, frames, stickers, text | ✅ |
| Keystroke display | 🟡 |
| Numbered step badges, hints, private markers, private script | ✅ |
| Draw on screen (pen / highlighter / laser) | ✅ |
| Scenes + hotkey switching, transitions between scenes | ⬜ P1 |
| Filters on sources: chroma key, colour correction, LUT, sharpen, mask | ⬜ P2 |
| Audio mixer: per‑source faders, meters, mute, monitoring, noise gate, compressor, limiter, EQ | ⬜ P1 |
| Streaming (RTMP/SRT → YouTube, Twitch, Facebook, custom) | ⬜ P2 |
| Multi‑stream, stream + record at once | ⬜ P3 |
| Studio mode (preview vs program) | ⬜ P3 |
| Chat/alert overlays, countdown‑to‑start scene, “be right back” scene | ⬜ P3 |
| Teleprompter (scrolling, mirror, speed, separate window) | 🟡 script text ✅, scrolling ⬜ P1 |
| Face tracking / auto‑frame camera, background blur / replace (segmentation) | ⬜ P2 |
| Presenter‑on‑slides mode (import PDF/PPT, advance slides with hotkeys) | ⬜ P2 |
| Remote control (phone as clicker / controller) | ⬜ P3 |

## 4. Studio — editor (Premiere / DaVinci / Camtasia class)
| Feature | Status |
|---|---|
| Multi‑track timeline (video, audio), snapping, zoom, markers, razor, ripple delete | ✅ |
| Import video / image / GIF / audio; media bin; library integration | ✅ |
| Clip: position, scale, rotate, flip, crop, opacity, speed, fades, slide‑ins | ✅ |
| Colour: brightness, contrast, saturation, hue, blur, sepia, B&W, vignette, presets | ✅ |
| Text clips, shapes, logos, dim overlays | ✅ |
| Undo/redo, autosave, project list | ✅ |
| Export MP4 / GIF / MP3 with progress | ✅ |
| **Keyframes** for every property (position, scale, rotation, opacity, volume, effects) + easing curves | ⬜ P1 |
| **Transitions** library (dissolve ✅, dip ✅; wipe, push, zoom, blur, glitch, whip, iris, page curl) | 🟡 P1 |
| Slip / slide / roll / ripple trim tools, in/out points, 3‑point edit | ⬜ P1 |
| Multi‑select, group, nest (compound clips), link audio/video, lock/solo tracks | ⬜ P1 |
| Frame‑accurate scrubbing, JKL shuttle, reverse, freeze frame, time remap (speed ramp curves) | ⬜ P1 |
| Auto‑zoom & pan from recorded cursor/click data (Screen Studio) | ⬜ P1 |
| Cursor styles & smoothing in post, click ripples in post | ⬜ P1 |
| Backgrounds, padding, rounded corners, drop shadow around the screen (“beautify”) | ⬜ P1 |
| Camera layouts per clip (PiP corner, side‑by‑side, full, hidden) + animated switches | ⬜ P1 |
| Masks (shape, feather), track mattes, blend modes, adjustment layers | ⬜ P2 |
| Chroma key, luma key, despill | ⬜ P2 |
| Stabilisation, denoise, sharpen, lens correction, speed‑aware frame blending | ⬜ P2 |
| LUTs, curves, wheels, scopes (waveform/vectorscope/histogram), auto‑colour, match colour | ⬜ P2 |
| Speech‑to‑text **captions** (offline Whisper), styled subtitles, import/export SRT/VTT | ⬜ P1 |
| **Transcript editing** (delete words = cut video), filler‑word & silence removal | ⬜ P1 |
| Auto‑chapters, auto‑summary, titles/description generator | ⬜ P2 |
| Audio: waveform editing, volume keyframes, EQ, compressor, de‑noise, de‑ess, ducking (music dips under voice), loudness normalise (‑14 LUFS), sync by waveform | ⬜ P1 |
| Voice‑over recording directly on the timeline | ⬜ P2 |
| Music & SFX library, royalty‑free packs, audio visualiser | ⬜ P3 |
| Text animation presets (typewriter, word‑by‑word, bounce, glitch), kinetic type | ⬜ P2 |
| Lower‑third / title / callout / arrow / highlight‑box / blur‑box / spotlight templates | 🟡 P1 |
| Annotations over video: arrows, shapes, numbered steps, magnify lens, redaction | ⬜ P1 |
| Stickers, emoji, GIF search, shape library, icon library | ⬜ P3 |
| Templates & brand kit (logo, colours, fonts, intro/outro, watermark) one‑click apply | ⬜ P1 |
| Multi‑cam editing (sync angles, cut live) | ⬜ P3 |
| Proxy media, background render cache, GPU preview, 4K/8K handling | ⬜ P2 |
| Render queue, render in background, presets per platform, batch export | ⬜ P1 |
| Project: save/duplicate/version, relink media, package project, import/export (EDL/XML/FCPXML) | ⬜ P3 |
| Keyboard shortcut editor, custom workspaces, dual monitors | ⬜ P3 |

## 5. Motion graphics (After Effects class)
| Feature | Status |
|---|---|
| Layer transform + opacity + fades | ✅ |
| Keyframe animation graph editor (bezier easing) | ⬜ P1 |
| Pre‑built animated elements: subscribe, like, bell, lower thirds, call‑outs, counters, progress rings, arrows, ticker, social handles | 🟡 (recording overlays ✅; timeline templates ⬜ P1) |
| Shape layers: rectangle, ellipse, polygon, line, path with stroke/fill/gradient | ⬜ P2 |
| Text on path, per‑character animators, text styles | ⬜ P3 |
| Particles, light leaks, glow, glitch, VHS, film grain, lens flare, shake | ⬜ P2 |
| Parent/child layers, null objects, expressions‑lite (wiggle, loop) | ⬜ P3 |
| Lottie / Rive / animated SVG import | ⬜ P2 |
| Alpha video export (ProRes 4444 / WebM VP9) for overlays | ⬜ P2 |
| Motion tracking (point/planar) and attach graphics | ⬜ P3 |
| Camera/3D layer, parallax | ⬜ P3 |

## 6. Audio suite
Per‑source mixer · parametric EQ · compressor · gate · limiter · de‑noise · de‑reverb · voice isolation · ducking ·
loudness meters (LUFS) · pitch/tempo · sound effects · ASIO/WASAPI exclusive · separate stems export · Audacity‑style
destructive editor · podcast mode (multi‑track record, chapter markers).  All ⬜ except noise reduction ✅ and volume/gain ✅.

## 7. Publishing, sharing, collaboration
| Feature | Status |
|---|---|
| Export presets: YouTube 1080p/4K, Shorts/Reels/TikTok 9:16, Instagram 4:5, Twitter/X, LinkedIn, GIF, MP3 | 🟡 P1 |
| One‑click upload (YouTube, Vimeo, Drive, Dropbox, OneDrive), title/description/thumbnail/tags | ⬜ P2 |
| Thumbnail maker (frame + text + brand) | ⬜ P1 |
| Share link / self‑hosted viewer page with comments & reactions, analytics | ⬜ P3 |
| Cloud project sync & team library | ⬜ P3 |
| Auto‑upload watch folder | ⬜ P3 |
| Course tools: chapters, quizzes, SCORM export, slide + video layouts | ⬜ P3 |

## 8. Library & asset management
✅ grid/list, search, filters, favourites, multi‑select, rename, delete→Recycle Bin, real thumbnails.
⬜ P1 tags/colour labels · folders/collections · sort by length/resolution · duplicate finder · storage cleaner ·
transcript search · scene/face search · “used in project” badges · import external folders · cloud backup.

## 9. UX, polish, platform
| Feature | Status |
|---|---|
| Dark design system, SVG icons, consistent components | ✅ |
| Floating dock (pin, drag, collapse), overlay selector, presets | ✅ |
| Onboarding tour, empty states, tooltips, command palette (Ctrl+K), searchable settings | ⬜ P1 |
| Light theme, accent colours, UI scale, language/RTL (Arabic), accessibility (contrast, keyboard) | ⬜ P2 |
| System tray, run at startup, global hotkey editor, notifications | ⬜ P1 |
| Auto‑update, crash reporter, diagnostics export | ⬜ P2 |
| Installer (MSI/NSIS), portable build, code signing | ⬜ P1 |
| Performance: GPU preview, hardware decode, memory limits | ⬜ P2 |
| Plugins / scripting API (JS) for effects, overlays, exporters | ⬜ P3 |
| Cross‑platform (macOS, Linux) | ⬜ P3 |

---

## Implementation order (this milestone → next)
1. **Test & harden** what exists (hotkeys, live effects, overlays, keystrokes, Studio edge cases).
2. **Studio P1 core:** keyframes (opacity/position/scale) + easing, more transitions, multi‑select/ripple tools,
   transcript/silence cut, brand kit, export presets, render queue.
3. **Recorder P1 core:** hardware encoders, separate audio stems, iso‑camera file, cursor/click metadata for post zoom,
   crash recovery, performance meters, scenes.
4. **Audio P1:** mixer, compressor/gate/EQ, ducking, loudness normalise.
5. **Polish P1:** command palette, tray, installer, onboarding.

---

# Part 2 — extended ideas (second pass)

## A. AI‑assisted workflow (all offline‑first where possible)
* Auto‑captions (Whisper) in 90+ languages, translation, bilingual subtitles, burn‑in styles (karaoke word highlight, TikTok style).
* **Transcript‑based editing**: delete words to cut video; “remove all um/uh”; search by spoken word; jump‑to.
* **Auto‑cut**: remove silences ✅(Studio), dead air, repeated takes (keep the best), re‑takes detection.
* **Auto‑zoom / auto‑frame**: zoom to cursor, click, typing area, active window; face‑tracking re‑frame to 9:16.
* **Auto‑highlights**: find the best 30–60 s moments for Shorts from a long recording (audio energy + transcript).
* Eye‑contact correction, background removal/blur/replace, studio‑sound voice enhance, “clean up my voice” one click.
* Auto‑chapters, summary, title/description/tags/hashtags, thumbnail suggestion, B‑roll suggestion, music mood match.
* Text‑to‑speech narration (local voices) and voice‑over from script; AI avatar/talking‑head overlay.
* Smart blur: auto‑detect and blur emails, API keys, passwords, faces, licence plates in screen recordings.
* Screen‑understanding: auto step‑by‑step guide (screenshots + text) from a recording; export as PDF/Markdown/HTML help article.

## B. Tutorial / course creator toolkit
* Step overlays ✅, numbered markers ✅, click highlights ✅, keystrokes ✅ — add: callout bubbles that auto‑fade, magnifier lens,
  zoom boxes, arrows that follow the cursor, “focus ring” on the active UI element, scrolling‑text hints, progress chapters.
* Slide mode: import PDF/PPTX/Keynote → slides become scenes; presenter notes in the private script window; laser pointer.
* Quiz / question overlays, timed countdown scenes, interactive chapters, downloadable resources list.
* Branded course templates (intro, module title, outro, watermark, lower thirds) and batch‑apply to a whole course folder.
* Series manager: episodes, naming pattern, consistent intro/outro, bulk export, bulk caption.
* Code‑friendly: font scaling, high‑contrast cursor, “presentation mode” that enlarges UI (zoom the desktop during capture).

## C. Live / stream producer
* Scenes with hotkeys ✅planned, transitions (cut, fade, stinger, slide, swipe), studio‑mode preview.
* Multi‑destination RTMP/SRT/WebRTC, bitrate adaptation, local record + stream with different quality, reconnect.
* Chat reader overlay, alerts (follows, donations), poll/Q&A overlay, countdown, “starting soon” scene, BRB, end screen.
* Guest invite via link (WebRTC) with separate tracks, remote camera from phone, NDI in/out, virtual camera + virtual mic.
* Scoreboard / timer / counter widgets, lower‑third queue with hotkey, instant replay with slow‑mo.

## D. Editor depth
* Timeline: nested sequences, adjustment layers, track matte, blend modes, per‑clip effects stack with reorder/disable/presets,
  copy/paste attributes, paste effects, clip markers, colour labels, search in timeline, magnetic timeline option, gap detection.
* Speed: constant, ramp, reverse, freeze, optical‑flow slow‑mo, frame blending.
* Colour: wheels, curves, HSL, LUT browser, scopes, auto white balance, skin‑tone line, HDR→SDR tone map, before/after split view.
* Audio on timeline: keyframed volume, pan, EQ, compressor, gate, de‑noise, de‑click, sidechain ducking ✅planned, loudness normalise ✅,
  waveform zoom, voice‑over record, audio crossfades, J/L cuts, sync by clap/waveform.
* Titles: template library, animated presets, text styles, fonts (system + Google), emoji, RTL/Arabic shaping, vertical text.
* Export: render queue, background render, range export, per‑platform presets ✅, HEVC/AV1/ProRes/DNxHR, HDR10, alpha, image sequence,
  GIF/WebP/APNG optimiser, audio stems, project archive, burn timecode, watermark on export, size estimator & target file size.
* Proxy workflow, GPU effects, scrubbing cache, 8K support, hardware decode, low‑memory mode.
* Collaboration: comments on timeline, review links, version history, shared brand kits.

## E. Capture niceties
* “Focus on this window” auto‑switching, follow cursor to other monitor, mask/blur regions live, hide specific windows from capture.
* Click/keystroke audio feedback, laser pointer, spotlight ✅, magnifier, live annotations ✅ with shapes/arrows/text/numbers.
* Webcam: virtual background, beauty/lighting filters, lower‑res preview, flip, crop, shapes ✅, animations (bounce in/out), hide when idle.
* Audio: noise gate/suppression live, push‑to‑talk, push‑to‑mute, per‑app volume, sound‑board with hotkeys, music bed with auto‑duck.
* Recording safety: disk‑space guard, low‑battery warning, auto‑split big files, crash recovery ✅planned, verify file after stop.
* Quick actions after stop: trim now, copy to clipboard, upload, share link, open in Studio, delete, annotate frame.

## F. App‑level
* Command palette ✅ (Ctrl+K), global search (media, projects, transcripts), recent files, pinned projects, drag‑and‑drop everywhere.
* Settings sync/export/import, profiles (work/home/stream), per‑monitor DPI correctness, multi‑language UI incl. RTL Arabic.
* Telemetry‑free by default, local‑only processing, portable mode, enterprise (MSI, policy), auto‑update channels.
* Plugin SDK (JS/WASM) for effects, overlays, exporters, uploaders; theme builder; community template marketplace.
* Accessibility: full keyboard navigation, screen‑reader labels, reduced motion, large‑text mode, colour‑blind safe palette.
* Mobile companion (remote control, camera source, quick review), web viewer for shared links.

## Build order for this pass
Implemented now: **loudness normalise on export**, **hardware encoder choice**, **auto‑remove silences**, **save frame / thumbnail**.
Next: keyframes + easing, transcript editing + captions, audio mixer, scenes, cursor‑data auto‑zoom, render queue, brand kit.

## Status update (latest build)
✅ now built and live-tested: keyframes (position/scale/rotation/opacity, preview + render), cursor/click log + **auto-zoom on clicks**,
per-clip voice enhance / gate / compressor / bass / treble, **music ducking**, brand kit (logo watermark, intro, outro), hardware
encoders for export **and** live recording (Intel QSV verified), loudness normalise, remove silences, save frame, export presets, command palette.
Still ⬜: transcript/captions (needs a speech model download), mixer UI, scenes, streaming, render queue, crash recovery, plugins.

## Status update 2
✅ built and live-tested: offline **captions** (whisper.cpp, 4 styles) + **transcript editing** (cut words, remove fillers) + SRT export,
**audio mixer** (faders, mute, solo, master), **render queue**, **crash recovery** (fragmented live file + Home banner),
**scenes** with Alt+1…4, **plugins** (JS folder → Ctrl+K commands), **share/upload** menu, global hotkeys verified
(Alt+M / N / F / Z / 1–3 injected as real key presses).
Not built (needs accounts, hardware or major engines): live RTMP streaming, OAuth upload, virtual camera, NDI, multi‑cam, motion tracking,
chroma key / masks / blend modes, keyframe graph editor, 3D/particles, mobile companion, cross‑platform builds.

## Status update 3 — overlay design system
✅ 15 themes · designer (Content / Style / Layout with drag placement / Animate / When) · live preview · theme-for-all ·
"My designs" library · 10 entrances, 6 exits, 5 idle loops · automatic readable text on accent colours · verified on all card overlay types.

## Status update 4 - Studio motion & looks
- 13 entrance + 5 exit animation presets, 12 motion loops (Ken Burns, pans, pulse, float, sway, shake, heartbeat, spin), 9 one-click transitions at a cut, 22 colour looks, 22 text templates, 13 shape/matte elements (letterbox, flash, fade, progress strip, highlight). All built on the keyframe system so preview == export. Verified by a 1859-combination key test and a real 1280x720 export (A/B clips, zoom transition, bounce/tilt text, letterbox bar).

- Keyframe curve editor (Studio > clip > Curve editor): per-property SVG graph, drag/add/delete points, 7 easing presets (resampled to linear steps so export matches), bake preset animations into keys.
- Masks (rectangle / ellipse / rounded, position, size, feather, invert) and speed ramps (keyframed speed curve with 7 presets, edited in the Speed tab of the curve editor; export splits the clip into constant-speed pieces, preview follows the curve live).
- Studio v2 galleries: wider left panel with Text (22 styled cards, categories, search), Animate (entrance/exit/loop/transition cards with hover motion preview) and Looks (22 colour presets with live thumbnails).
- Settings hub (8 searchable sections: recording, audio, camera, brand, shortcuts, appearance with accent colour, captions/plugins, storage + export/reset) and 12 more recorder presets (20 total).
- Overlay panel v2: add-overlay gallery with descriptions, richer layer rows (type, schedule, duplicate), live 16:9 layout view (click an overlay to edit).
- Studio inspector v2: collapsible sections that remember their state, typeable slider values, clip header; fixed percentage sliders (scale/position/opacity) whose ranges were not scaled.
- Profiles + {variables} in overlays + Setup check (see docs/history/ROADMAP-V4.md for the next queue: wizard, tour, Arabic/RTL, more overlay options, live montage).
- First-run setup wizard (7 steps, skippable) and a 16-step spotlight tour with Next/Previous/Skip; both re-runnable from Settings > Setup check.
- Arabic + RTL: runtime translation layer (English/Arabic, ~900 strings, pattern rules), full right-to-left layout with LTR timelines, language switch in Settings > Appearance and the wizard welcome step; main window and recorder dock covered. Add strings in src/i18n/ar.js and ar-dock.js.
- Live montage: 16 live effects baked into the recording by the frame pipeline (zoom punch, shake, flash, dip, glitch, blur, pixelate, vignette, B&W, invert, freeze, 5 tints), big callouts (6 styles), counters, markers; pad + Alt+Shift+1..9; 4 editable kits (gameplay, fight, tutorial, talk). Verified with a Rust unit test, a real recording (luminance/tint measured) and a UI test.
- More overlay options: 4 new overlay types (Clock & date, Scoreboard, Poll, Chat feed) + timer "until a date"; Effects tab for every overlay (text outline/shadow/gradient, glow, border style, animated rainbow/accent/pulse border, patterns, cut-out shapes, rotate/skew/3D tilt, colour grade); Live panel: show/hide any overlay, score +/-, poll votes, post chat lines, emoji reactions.
- Main layout v2 (labelled collapsible sidebar, top bar with command search + setup badge, profile switcher, Home dashboard) and a real Windows installer (NSIS wizard, English/Arabic, bundled FFmpeg, per-user or all-users, uninstaller with optional data removal, Start with Windows). Settings > About & uninstall. Installer: release/AnyRec_0.1.0_x64-setup.exe.

## Status update 5 - Performance overhaul + About
- Capture: Windows Graphics Capture (GPU) replaces GDI for screen / region / window (GDI kept as "compatibility" fallback). Measured on this PC: capture 55 fps vs 28 fps, 10 ms vs 32-35 ms per frame, zero repeated frames after start-up at 30 and 60 fps.
- Pipeline: capture thread -> bounded queue -> writer thread, whole-frame writes (was 1080 writes per frame), BGRA straight into FFmpeg (no colour conversion on our side), encoder warm-up before the clock starts (no start stutter, audio in sync), automatic hardware encoder (NVENC / Quick Sync / AMF), fast_bilinear scaling.
- Effects are off by default: pointer drawing, click ripple, focus spotlight, auto-zoom, key display. Presets no longer switch them on (only "Auto-zoom explainer" does, by design). Live zoom 77 ms -> 10 ms, blur 71 -> 24 ms per 1080p frame.
- Telemetry: per-second CPU (PC + AnyRec/FFmpeg), RAM, capture fps, grab/write time, repeated frames, encoder stalls -> `<recording>.perf.json`; live chip in the recording bar; Performance report with heat map + advice in the editor.
- About & developer (Settings): Mohamed El Sayed, github.com/mohamedelareeg, copyright notice, open-source credits; installer publisher/copyright; COPYRIGHT.txt.
