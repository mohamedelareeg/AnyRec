// Guided tour: a spotlight stepper over the real UI with Next / Previous / Skip. Steps can switch pages and run a hook first.
import { settings, saveSettings } from "./api.js";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const $q = (s) => document.querySelector(s);
const click = (s) => $q(s)?.click();

export const TOUR = [
  { page: "record", title: "Welcome to AnyRec", body: "A 2-minute tour of everything: recording, overlays, editing and settings. Use <b>Next</b> and <b>Previous</b>, or press <b>Skip</b> any time. You can replay it from Settings → Setup check." },
  { page: "record", sel: ".side", title: "Your four areas", body: "<b>Home</b> starts recordings, <b>Library</b> holds everything you captured, <b>Studio</b> is the full video editor, and <b>Settings</b> controls profiles, devices and defaults." },
  { page: "record", sel: "#open", title: "The recorder dock", body: "This opens a small floating bar that stays on top of other apps (pin it or unpin it). Pick Screen, Window, Region or Camera, choose mic / system sound / camera, and press <b>Record</b>. Shortcut: <kbd>Alt</kbd>+<kbd>R</kbd>." },
  { page: "record", sel: ".modes4", title: "Capture modes", body: "<b>Screen</b> for the whole display, <b>Window</b> to hover and click a single app, <b>Region</b> to drag any rectangle, <b>Camera</b> for webcam only. Screen + camera records the camera as a card on top of your screen." },
  { page: "record", sel: ".presets", title: "Presets", body: "One click sets mode, quality, audio, camera card and cursor style for a job: tutorials, courses, gameplay, podcasts, bug reports and more. Save your own from the dock's Presets tab." },
  { page: "library", sel: "#view", title: "Library", body: "Every recording and screenshot lands here. Open one to trim and annotate, send it to Studio, share it, or export MP4, GIF or MP3." },
  { page: "studio", sel: "#view", title: "Studio", body: "Your projects live here. Create one and drag clips onto a multi-track timeline. Let's open an empty project to look around.", before: async () => { const b = [...document.querySelectorAll("button")].find((x) => /new project/i.test(x.textContent)); b?.click(); await sleep(1200); } },
  { page: "studio", sel: ".st-left", title: "Media, text, animations and looks", body: "Import media, drop in <b>text templates</b>, apply <b>animations and transitions</b>, and try colour <b>looks</b>. Every gallery has search and hover previews." },
  { page: "studio", sel: ".st-stage", title: "Preview", body: "A real-time preview of your composition. Space plays and pauses, S splits at the playhead, Delete removes the selected clip." },
  { page: "studio", sel: ".st-tl", title: "Timeline", body: "Drag clips between tracks, trim the edges, add markers and use the magnet to snap. Right-click a clip for more actions." },
  { page: "studio", sel: "#right", title: "Inspector", body: "Select a clip to edit position, scale, crop, speed ramps, masks, chroma key, blend modes, colour, audio and the keyframe curve editor. Click any number to type a value." },
  { page: "studio", sel: "#export", title: "Export", body: "Render to MP4 at YouTube, Shorts, Instagram or small-file presets, or export a GIF or MP3. Several exports can wait in the queue." },
  { page: "settings", sel: ".snav", title: "Settings", body: "Everything is grouped on the left and searchable. Defaults are already sensible; change only what you need." },
  { page: "settings", sel: '[data-sec="profiles"]', title: "Profiles & brand", body: "Enter your channel, name, handles and logo once. Overlay text uses <b>{variables}</b> like {channel} or {youtube}, so you never retype them. Make one profile per channel, client or course.", before: async () => { click('[data-sec="profiles"]'); await sleep(300); } },
  { page: "settings", sel: '[data-sec="check"]', title: "Setup check", body: "Lists anything missing or worth configuring: captions engine, devices, logo, low disk space. Nothing here blocks recording." },
  { page: "record", title: "You're ready", body: "In the recorder dock, the <b>Overlays</b> tab builds subscribe buttons, lower thirds, timers, goals and more; <b>Effects</b> adds focus, zoom and keystrokes; notes and markers can be added while recording (Alt+M, Alt+N). Happy recording!", last: true },
];

let root = null, idx = 0, steps = TOUR, onDone = null;

async function waitFor(sel, ms = 4000) { const t0 = performance.now(); while (performance.now() - t0 < ms) { const e = $q(sel); if (e && e.getBoundingClientRect().width > 0) return e; await sleep(120); } return null; }

function ensureRoot() {
  if (root) return;
  root = document.createElement("div"); root.className = "tour";
  root.innerHTML = `<div class="tour-hl"></div><div class="tour-card" role="dialog"></div>`;
  document.body.append(root);
  addEventListener("keydown", keys, true); addEventListener("resize", place);
}
function keys(e) { if (!root) return; if (e.key === "Escape") { e.preventDefault(); end(false); } else if (e.key === "ArrowRight") { e.preventDefault(); step(1); } else if (e.key === "ArrowLeft") { e.preventDefault(); step(-1); } }

function end(finished) {
  if (!root) return;
  root.remove(); root = null; removeEventListener("keydown", keys, true); removeEventListener("resize", place);
  settings.toured = true; saveSettings("toured");
  onDone?.(finished);
}

let target = null;
function place() {
  if (!root) return;
  const hl = root.querySelector(".tour-hl"), card = root.querySelector(".tour-card");
  const W = innerWidth, H = innerHeight, cw = card.offsetWidth || 360, ch = card.offsetHeight || 200;
  if (!target) { hl.style.cssText = "left:50%;top:50%;width:0;height:0;box-shadow:0 0 0 100vmax rgba(5,6,10,.78)"; card.style.left = `${(W - cw) / 2}px`; card.style.top = `${(H - ch) / 2}px`; return; }
  const r = target.getBoundingClientRect(), pad = 8;
  const x = Math.max(4, r.left - pad), y = Math.max(4, r.top - pad), w = Math.min(W - 8, r.width + pad * 2), h = Math.min(H - 8, r.height + pad * 2);
  hl.style.cssText = `left:${x}px;top:${y}px;width:${w}px;height:${h}px`;
  // card: prefer right of the target, then below, then above, then left; stay inside the window
  const room = { right: W - (x + w), left: x, below: H - (y + h), above: y };
  let cx, cy;
  if (room.right > cw + 24) { cx = x + w + 16; cy = y; }
  else if (room.below > ch + 24) { cx = x; cy = y + h + 16; }
  else if (room.above > ch + 24) { cx = x; cy = y - ch - 16; }
  else if (room.left > cw + 24) { cx = x - cw - 16; cy = y; }
  else { cx = (W - cw) / 2; cy = H - ch - 24; } // target fills the screen: card floats at the bottom
  card.style.left = `${Math.min(Math.max(12, cx), W - cw - 12)}px`; card.style.top = `${Math.min(Math.max(12, cy), H - ch - 12)}px`;
}

async function show(i) {
  idx = Math.max(0, Math.min(steps.length - 1, i)); const s = steps[idx];
  const card = root.querySelector(".tour-card");
  card.classList.add("busy");
  if (s.page && !location.hash.startsWith(`#/${s.page}`)) { location.hash = `#/${s.page}`; await sleep(350); }
  if (s.before) { try { await s.before(); } catch { /* ignore */ } }
  target = s.sel ? await waitFor(s.sel) : null;
  target?.scrollIntoView?.({ block: "nearest", behavior: "instant" });
  const dots = steps.map((_, k) => `<i class="${k === idx ? "on" : k < idx ? "done" : ""}"></i>`).join("");
  card.innerHTML = `<div class="tc-top"><span>Step ${idx + 1} of ${steps.length}</span><button class="tc-x" data-t="skip" title="Skip the tour (Esc)">Skip tour</button></div>
    <h3>${s.title}</h3><div class="tc-body">${s.body}</div>
    <div class="tc-dots">${dots}</div>
    <div class="tc-nav"><button class="btn" data-t="prev" ${idx === 0 ? "disabled" : ""}>Previous</button><span class="sp"></span>${s.last ? '<button class="btn" data-t="dock">Open the recorder</button>' : ""}<button class="btn pri" data-t="next">${idx === steps.length - 1 ? "Finish" : "Next"}</button></div>`;
  card.querySelector('[data-t="skip"]').onclick = () => end(false);
  card.querySelector('[data-t="prev"]').onclick = () => step(-1);
  card.querySelector('[data-t="next"]').onclick = () => step(1);
  const d = card.querySelector('[data-t="dock"]'); if (d) d.onclick = async () => { end(true); try { const { api } = await import("./api.js"); await api.openDock(); } catch { /* ignore */ } };
  card.classList.remove("busy"); place();
  requestAnimationFrame(place);
}
function step(d) { if (!root) return; if (d > 0 && idx >= steps.length - 1) return end(true); show(idx + d); }

export function startTour(opts = {}) {
  if (root) return; steps = opts.steps ?? TOUR; onDone = opts.onDone ?? null; ensureRoot(); show(opts.from ?? 0);
}
