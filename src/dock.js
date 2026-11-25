// The recorder dock: a small always-on-top toolbar (outside the main app) that selects what to capture, holds every
// recording setting, runs live effects, manages on-screen overlays and controls the recording. Pin it, drag it anywhere.
import { api, settings as s, saveSettings, captureOpts, init } from "./api.js";
import { PRESETS, REGION_PRESETS, regionFor } from "./presets.js";
import { icon as ic } from "./icons.js";
import { OV_TYPES, newOverlay, ovFields, SCHEDULES, PACKS, packOverlays } from "./overlays.js";
import { designerHtml, mountDesigner } from "./designer.js";
import { build } from "./overlay-render.js";
import { liveChip } from "./perfview.js";
import { montageHtml, bindMontage, padHtml, bindPad, runSlot, slotsOf, sendCounters } from "./live.js";
import { THEMES } from "./themes.js";

const root = document.getElementById("root");
const $ = (sel, el = document) => el.querySelector(sel);
const $$ = (sel, el = document) => [...el.querySelectorAll(sel)];
const esc = (v) => String(v ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const fmtTime = (ms) => { const t = Math.floor(ms / 1000); return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, "0")}`; };

let mons = [], audioIn = [], audioOut = [], camDevices = [], encoders = ["cpu"];
const ui = { ovTab: "content", liveOpen: false, noteOpen: false, notes: [], panel: null, collapsed: false, pinned: true, draw: false, drawTool: "pen", drawColor: "#ff3b4e", msg: "", camOn: false, starting: false, ovEdit: null, ovPreview: false, naming: false };
let rec = { recording: false, paused: false, muted: false, ms: 0 };
let poll = null, msgTimer = null, autoStop = null;
const ov = { open: false, ready: null, resolve: null };

const COLORS = ["#ff3b4e", "#ff9f0a", "#ffd60a", "#30d158", "#0a84ff", "#bf5af2", "#ffffff"];
const MODES = [["screen", "screen", "Screen"], ["window", "window", "Window"], ["region", "region", "Region"], ["camera", "camera", "Camera"]];

const mon = () => mons[Math.min(s.monitor, mons.length - 1)] ?? { x: 0, y: 0, width: 1920, height: 1080, scale: 1 };
function say(text, ms = 3500) { ui.msg = text; clearTimeout(msgTimer); msgTimer = setTimeout(() => { ui.msg = ""; render(); }, ms); render(); }
function persist() { saveSettings(); api.syncOpts(captureOpts()); }
let reloadTimer;
function overlaysChanged() { persist(); clearTimeout(reloadTimer); reloadTimer = setTimeout(() => api.emit("fx-reload", {}), 450); }

// ------------------------------------------------------------------ geometry
function captureRect() {
  const m = mon();
  if (s.mode === "region" && s.region) return { x: m.x + s.region.x, y: m.y + s.region.y, w: s.region.w, h: s.region.h };
  if (s.mode === "window" && s.winRect) return { ...s.winRect };
  if (s.mode === "camera") { const [w, h] = s.camOnly === "1080" ? [1920, 1080] : [1280, 720]; const cw = Math.min(w, m.width) & ~1, ch = Math.min(h, m.height) & ~1; return { x: m.x + ((m.width - cw) >> 1), y: m.y + ((m.height - ch) >> 1), w: cw, h: ch }; }
  return { x: m.x, y: m.y, w: m.width, h: m.height };
}
const PAD = 12;
function camGeo() {
  const c = s.camera, a = captureRect();
  const w = (c.shape === "wide" ? Math.round(c.size * 1.78) : c.size) + PAD * 2, h = c.size + PAD * 2;
  const x = c.corner.includes("l") ? a.x + c.margin - PAD : a.x + a.w - w - c.margin + PAD;
  const y = c.corner.includes("t") ? a.y + c.margin - PAD : a.y + a.h - h - c.margin + PAD;
  return { x: Math.round(x), y: Math.round(y), w, h };
}
async function placeCam() { if (!(s.cam && s.mode !== "camera")) return; await api.camSetStyle(s.camera); await api.camOpen(camGeo()); ui.camOn = true; }
async function hideCam() { await api.camClose().catch(() => {}); ui.camOn = false; }

// ------------------------------------------------------------------ overlay (selection layer)
async function ensureOverlay() {
  if (ov.open) return;
  ov.ready = new Promise((r) => (ov.resolve = r));
  await api.openOverlay(s.monitor); ov.open = true;
  await Promise.race([ov.ready, new Promise((r) => setTimeout(r, 2000))]);
}
async function ovSend(cmd) { await ensureOverlay(); await api.emit("overlay-cmd", cmd); }
async function ovClose() { if (ov.open) { ov.open = false; await api.closeOverlay().catch(() => {}); } }
async function pickWindow() { await ovSend({ cmd: "pick-window" }); }
async function pickRegion() { await ovSend({ cmd: "pick-region" }); }
async function adjustRegion() { if (!s.region) return pickRegion(); await ovSend({ cmd: "arm-region", region: s.region }); }
async function showFrame() {
  if (rec.recording) return;
  if (s.mode === "window" && s.windowId) {
    try { const w = (await api.windows()).find((x) => x.id === s.windowId); if (w) { s.winRect = { x: w.x, y: w.y, w: w.width, h: w.height }; s.windowTitle = w.title; } else { s.windowId = null; s.winRect = null; } } catch { /* ignore */ }
  }
  if ((s.mode === "window" && s.windowId && s.winRect) || (s.mode === "region" && s.region)) await ovSend({ cmd: "arm-window", rect: captureRect(), title: s.mode === "region" ? "Recording area" : s.windowTitle });
  else await ovClose();
}

api.on("overlay-result", async (r) => {
  if (r.type === "ready") return ov.resolve?.();
  if (r.type === "window") { s.mode = "window"; s.windowId = r.win.id; s.windowTitle = r.win.title; s.winRect = { x: r.win.x, y: r.win.y, w: r.win.w, h: r.win.h }; persist(); await showFrame(); await placeCam(); render(); }
  else if (r.type === "region") { s.mode = "region"; s.region = r.region; if (r.final) { persist(); await placeCam(); } render(); }
  else if (r.type === "confirm") startRecord();
  else if (r.type === "cancel") { await showFrame(); render(); }
});
api.on("dock-action", (a) => a === "toggle-record" && rec.recording && stopRecord());
api.on("draw-closed", () => { if (ui.draw) toggleDraw(); });
api.on("agenda-step", (e) => { const dir = e?.dir ?? 0; for (const o of s.overlays.filter((x) => x.type === "agenda")) { const n = (o.items || "").split("\n").filter((l) => l.trim()).length; o.index = Math.max(0, Math.min(n - 1, (o.index ?? 0) + dir)); } persist(); if (rec.recording) render(); });
api.on("marker-added", (m) => { ui.notes.push(m); if (rec.recording) render(); });
api.on("fx-changed", (cfg) => { s.fx = { ...s.fx, ...cfg }; persist(); render(); });

// ------------------------------------------------------------------ mode + presets
async function setMode(m) {
  if (rec.recording) return;
  const was = s.mode; s.mode = m; persist();
  if (m !== "window" && m !== "region") await ovClose();
  if (m === "window") await pickWindow();
  else if (m === "region") { if (was === "region" || !s.region) await pickRegion(); else await adjustRegion(); }
  if (m === "camera") await hideCam(); else await placeCam();
  render();
}
async function applyPreset(p) {
  const v = structuredClone(p.v);
  if (v.camera) v.camera = { ...s.camera, ...v.camera };
  const rp = v.regionPreset; delete v.regionPreset;
  Object.assign(s, v); s.preset = p.id;
  if (v.mode === "region") { const m = mon(); s.region = regionFor(rp ?? "169", m.width, m.height); }
  persist();
  if (s.mode === "window") await pickWindow(); else if (s.mode === "region") await adjustRegion(); else await ovClose();
  if (s.cam && s.mode !== "camera") await placeCam(); else await hideCam();
  say(`Preset applied: ${p.name}`, 2500);
}
async function setRegionPreset(id) { const m = mon(); s.region = regionFor(id, m.width, m.height); persist(); await adjustRegion(); await placeCam(); render(); }

// ------------------------------------------------------------------ recording control
async function countdown() {
  for (let n = s.countdown; n > 0; n--) { await ovSend({ cmd: "countdown", n }); await new Promise((r) => setTimeout(r, 1000)); }
  if (s.countdown > 0) await api.emit("overlay-cmd", { cmd: "countdown", n: 0 });
}
const needFx = () => true; // the overlay layer also shows numbered steps and hints during every recording
async function startRecord() {
  if (rec.recording || ui.starting) return;
  if (s.mode === "window" && !s.windowId) return (say("Pick a window first"), pickWindow());
  if (s.mode === "region" && !s.region) return (say("Draw a region first"), pickRegion());
  if (s.diskWarn) { try { const free = await api.diskFree(); if (free > 0 && free < 3e9) say(`Only ${(free / 1e9).toFixed(1)} GB free on the recordings drive — free some space soon`, 6000); } catch { /* ignore */ } }
  ui.starting = true; ui.notes = []; render();
  try {
    if (s.mode === "window") await showFrame();
    const r = captureRect();
    const opts = captureOpts();
    if (s.mode === "camera") {
      const m = mon(); Object.assign(opts, { mode: "region", region: { x: r.x - m.x, y: r.y - m.y, w: r.w, h: r.h }, cursor: false, cam: false });
      await api.camSetStyle({ ...s.camera, shape: "square", borderWidth: 0, shadow: false });
      await api.camOpen({ x: r.x - PAD, y: r.y - PAD, w: r.w + PAD * 2, h: r.h + PAD * 2 }); ui.camOn = true;
      await new Promise((res) => setTimeout(res, 900));
    } else await placeCam();
    if (s.mode === "region") opts.region = { ...s.region };
    await api.setFx({ ...s.fx });
    if (ui.ovPreview) { ui.ovPreview = false; await api.closeFx().catch(() => {}); }
    await countdown();
    await api.start(opts);
    rec = { recording: true, paused: false, muted: false, ms: 0 };
    ui.collapsed = false;
    if (needFx() && s.mode !== "camera") { await api.openFx(s.monitor, r); await api.setKeys(!!s.keys?.on); }
    await ovSend(s.mode === "screen" || s.mode === "camera" ? { cmd: "hide" } : { cmd: "recording", rect: r });
    if (s.mode === "screen" || s.mode === "camera") await ovClose();
    startPoll();
    if (s.autoStopMin > 0) autoStop = setTimeout(stopRecord, s.autoStopMin * 60000);
  } catch (e) { say(String(e), 6000); await ovClose(); }
  ui.starting = false; render();
}
let pollTick = 0;
function startPoll() {
  clearInterval(poll);
  poll = setInterval(async () => {
    try {
      const st = await api.status();
      if (!st.recording && rec.recording) { rec.recording = false; return; }
      const changed = st.paused !== rec.paused || st.muted !== rec.muted;
      rec = st;
      const t = $("#t"); if (t) t.textContent = fmtTime(st.ms);
      if (changed) render();
      if ((pollTick = (pollTick + 1) % 4) === 0) { const c = $("#pchip"); if (c) api.perfLive().then((i) => { const l = liveChip(i); c.textContent = l.text; c.className = `perfchip ${l.cls}`; }).catch(() => {}); }
    } catch { /* closing */ }
  }, 250);
}
async function stopRecord() { clearTimeout(autoStop); clearInterval(poll); const b = $("#stop"); if (b) b.disabled = true; try { await api.stop(); } catch (e) { say(String(e), 6000); } }
async function discardTake() {
  clearTimeout(autoStop); clearInterval(poll);
  try { await api.discard(); } catch { /* ignore */ }
  rec = { recording: false, paused: false, muted: false, ms: 0 };
  await api.closeFx().catch(() => {}); await api.setKeys(false).catch(() => {});
  if (ui.draw) await toggleDraw();
  await showFrame(); say("Take discarded"); render();
}
async function restartTake() { await discardTake(); await startRecord(); }
async function toggleDraw() {
  ui.draw = !ui.draw;
  if (ui.draw) { await api.openDraw(s.monitor); await api.emit("draw-cmd", { tool: ui.drawTool, color: ui.drawColor, width: ui.drawTool === "highlighter" ? 8 : 5 }); }
  else await api.closeDraw();
  render();
}
async function shot() {
  try {
    if (s.mode === "camera") return say("Screenshots capture the screen — choose Screen, Window or Region");
    const id = await api.screenshot(captureOpts());
    if (rec.recording) return say("Screenshot saved");
    await api.showMain(); await api.emit("screenshot-saved", id);
  } catch (e) { say(String(e), 6000); }
}
async function closeDock() { if (rec.recording) return; await api.closeRecorder(); }

async function applyScene(n) {
  const sc = (s.scenes ?? [])[n - 1]; if (!sc) return;
  if (sc.camera) s.camera = { ...s.camera, ...sc.camera };
  if (sc.cam !== undefined) { s.cam = sc.cam; if (s.cam && s.mode !== "camera") { await api.camSetStyle(s.camera); await api.camOpen(camGeo()); ui.camOn = true; } else if (!s.cam) await hideCam(); }
  const fxp = {}; if (sc.focus) fxp.focus = sc.focus; if (sc.zoom) fxp.zoom = sc.zoom; if (Object.keys(fxp).length) await setFx(fxp);
  ui.scene = n; persist(); say(`Scene ${n}: ${sc.name}`, 1800);
}
api.on("scene", (n) => applyScene(n));
api.on("live-slot", (n) => runSlot(s, slotsOf(s)[n - 1]));
async function setFx(patch) { s.fx = { ...s.fx, ...patch }; persist(); await api.setFx({ ...s.fx }); render(); }
async function toggleOverlayPreview() {
  ui.ovPreview = !ui.ovPreview;
  if (ui.ovPreview) { await api.openFx(s.monitor, captureRect()); } else await api.closeFx().catch(() => {});
  render();
}

// ------------------------------------------------------------------ form helpers
const seg = (key, opts, obj = "") => `<div class="seg">${opts.map(([v, l]) => `<button data-set="${key}" data-obj="${obj}" data-v='${JSON.stringify(v)}' class="${JSON.stringify((obj ? s[obj] : s)[key]) === JSON.stringify(v) ? "on" : ""}">${l}</button>`).join("")}</div>`;
const sw = (key, obj = "") => `<button class="sw ${(obj ? s[obj] : s)[key] ? "on" : ""}" data-toggle="${key}" data-obj="${obj}"></button>`;
const range = (key, min, max, step, unit = "", obj = "") => { const v = (obj ? s[obj] : s)[key]; return `<input type="range" min="${min}" max="${max}" step="${step}" value="${v}" data-range="${key}" data-obj="${obj}"><span class="val" data-val="${obj}.${key}">${v}${unit}</span>`; };
const row = (label, ctl, hint = "") => `<div class="f"><label>${label}${hint ? `<small>${hint}</small>` : ""}</label>${ctl}</div>`;
const swatches = (key, obj = "") => `<div class="cols">${["#ffffff", "#ffd600", "#ff5a36", "#30d158", "#0a84ff", "#bf5af2", "#111111"].map((c) => `<button class="col ${(obj ? s[obj] : s)[key] === c ? "on" : ""}" style="background:${c}" data-color="${key}" data-obj="${obj}" data-v="${c}"></button>`).join("")}</div>`;
const select = (id, opts, cur) => `<select id="${id}">${opts.map(([v, l]) => `<option value="${esc(v)}" ${cur === v ? "selected" : ""}>${esc(l)}</option>`).join("")}</select>`;

function summary(o) {
  const sc = o.schedule ?? {};
  const when = sc.mode === "interval" ? `every ${sc.everySec ?? 120}s for ${sc.durSec ?? 6}s` : sc.mode === "once" ? `at ${sc.startSec ?? 0}s for ${sc.durSec ?? 6}s` : "always on";
  return `${(o.pos ?? "").toUpperCase()} · ${when}`;
}
const OV_DESC = { logo: "Your brand mark in a corner", subscribe: "Animated button every N minutes", lowerthird: "Name and title bar", text: "Any text, styled", timer: "Elapsed time or countdown", sticker: "Emoji pop-ups", progress: "Bar showing recording progress", banner: "Ticker or announcement strip", goal: "Target with a live counter", stats: "Cards with numbers", agenda: "Course / talk sections, prev + next", social: "Follow badges for your channels", pinned: "Pinned message card", alert: "Live pop-up alerts", frame: "Border around the screen", clock: "Live clock and date", scoreboard: "Two teams with live scores", poll: "Live poll with bars and votes", chat: "Chat / comments feed you can post to" };
function overlaysPanel() {
  const list = s.overlays;
  const adders = Object.entries(OV_TYPES).map(([k, t]) => `<button class="btn sm add" data-addov="${k}">${ic(t.icon, 14)}${t.name}</button>`).join("");
  const items = list.map((o) => `<div class="ovrow ${ui.ovEdit === o.id ? "on" : ""} ${o.enabled === false ? "off" : ""}"><button class="sw ${o.enabled !== false ? "on" : ""}" data-ovtoggle="${o.id}" title="Show / hide"></button><span class="ovn" data-ovedit="${o.id}"><i class="ovic">${ic(OV_TYPES[o.type]?.icon ?? "layers", 16)}</i><span class="ovt"><b>${esc(o.label || OV_TYPES[o.type]?.name)}</b><small>${esc(OV_TYPES[o.type]?.name ?? o.type)} · ${esc(summary(o))}</small></span></span><button class="ib" data-ovdup="${o.id}" title="Duplicate">${ic("copy", 14)}</button><button class="ib" data-ovdel="${o.id}" title="Delete">${ic("trash", 14)}</button></div>`).join("");
  const edit = list.find((o) => o.id === ui.ovEdit);
  const colorSw = (k) => `<div class="cols">${["#ffffff", "#ffd600", "#ff5a36", "#30d158", "#0a84ff", "#bf5af2", "#111111"].map((c) => `<button class="col ${edit?.[k] === c ? "on" : ""}" style="background:${c}" data-ovcolor="${k}" data-v="${c}"></button>`).join("")}<input type="color" value="${edit?.[k] ?? "#ffffff"}" data-ovcolorin="${k}"></div>`;
  const packs = `<div class="ovbar"><button class="btn sm ${ui.ovAdd || !list.length ? "on" : ""}" id="ovaddtoggle">${ic("plus", 14)} Add overlay</button><span class="mut">Packs</span>${Object.entries(PACKS).map(([k, p]) => `<button class="btn sm" data-pack="${k}" title="${esc(p.desc)}">${ic("layers", 14)}${p.name}</button>`).join("")}<span class="sp"></span><span class="mut">Theme for all</span><select id="alltheme"><option value="">Choose…</option>${Object.entries(THEMES).map(([k, t]) => `<option value="${k}">${t.name}</option>`).join("")}</select><button class="btn sm ${ui.ovPreview ? "on" : ""}" id="ovpreview">${ic(ui.ovPreview ? "eyeoff" : "eye", 14)}${ui.ovPreview ? "Hide preview" : "Preview on screen"}</button></div>`;
  const gallery = ui.ovAdd || !list.length ? `<div class="ovgal">${Object.entries(OV_TYPES).map(([k, t]) => `<button class="ovcard" data-addov="${k}"><i>${ic(t.icon, 20)}</i><b>${t.name}</b><small>${esc(OV_DESC[k] ?? "")}</small></button>`).join("")}</div>` : "";
  const right = edit ? `<div class="ovedit">${designerHtml(edit, ui.ovTab, ovFields(edit, { select, colorSw, ic }).split("<!--common-->")[0], (s.designPresets ?? []).filter((d) => true))}</div>`
    : list.length ? `<div class="stagebox"><div class="stagehd"><b>Live layout</b><span class="mut">All visible overlays on a 16:9 screen · click one to edit it</span></div><div class="stagewrap" id="stagewrap"><div class="stage" id="ovstage"></div></div></div>` : "";
  return `${packs}${gallery}
    <div class="ovwrap"><div class="ovlist">${items || `<div class="hint" style="padding:14px 4px">Pick an overlay above or start from a pack.</div>`}</div>${right}</div>`;
}

function panelHtml() {
  const t = ui.panel;
  if (t === "montage") return montageHtml(s);
  if (t === "presets") return `<div class="grid">${PRESETS.concat((s.customPresets ?? []).map((c) => ({ ...c, desc: "Your preset" }))).map((p) => `<button class="pcard ${s.preset === p.id ? "on" : ""}" data-preset="${p.id}"><b>${esc(p.name)}</b><span>${esc(p.desc)}</span></button>`).join("")}</div>
    <div class="hint">${ui.naming ? `<input class="in" id="pname" placeholder="Preset name"> <button class="btn" id="psave">Save</button> <button class="btn ghost" id="pcancel">Cancel</button>` : `<button class="btn" id="savepreset">${ic("star", 14)} Save current settings as preset</button>`}</div>`;
  if (t === "video") return `<div class="form">${row("Quality", seg("quality", [["small", "Small file"], ["balanced", "Balanced"], ["high", "High"], ["max", "Max"]]))}
    ${row("Frame rate", seg("fps", [[24, "24"], [30, "30"], [60, "60 fps"]]))}
    ${row("Resolution", seg("scaleH", [[0, "Native"], [1080, "1080p"], [720, "720p"], [480, "480p"]]))}
    ${row("Rate control", seg("bitrateKbps", [[0, "Quality (CRF)"], [4000, "4 Mbps"], [8000, "8 Mbps"], [16000, "16 Mbps"], [35000, "35 Mbps"]]), "Fixed bitrate gives a predictable file size")}
    ${row("Keyframe interval", seg("gopSec", [[0, "Auto"], [1, "1 s"], [2, "2 s"], [5, "5 s"]]), "Shorter = easier seeking & editing")}
    ${row("Encoder", select("encsel", [["auto", "Automatic (best available)"], ...encoders.map((e) => [e, { cpu: "CPU (x264)", nvenc: "NVIDIA NVENC", qsv: "Intel Quick Sync", amf: "AMD AMF" }[e] ?? e])], s.encoder ?? "auto"), "Hardware = lower CPU use while recording")}
    ${s.mode === "region" ? row("Region size", select("regpreset", [["", "Choose…"], ...REGION_PRESETS], "")) : ""}
    ${s.mode === "camera" ? row("Camera frame", seg("camOnly", [["720", "720p"], ["1080", "1080p"]])) : ""}</div>
    <div class="hint">Higher quality and 60 fps need more CPU and disk space. Resolution only shrinks, never enlarges.</div>`;
  if (t === "audio") return `<div class="form"><div class="grp">Microphone</div><div></div>
    ${row("Enabled", sw("mic"))}${row("Input device", select("micdev", [["", "System default"], ...audioIn.map((n) => [n, n])], s.micDevice ?? ""))}
    ${row("Volume", range("micGain", 0, 300, 5, "%"))}${row("Live level", `<div class="meter"><b id="meter"></b></div>`)}
    ${row("Noise reduction", sw("noise"), "Removes hiss and rumble")}${row("Peak limiter", sw("limiter"), "Prevents clipping on loud moments")}
    ${row("Mic delay", range("micDelay", 0, 500, 10, " ms"), "Fix audio that arrives early")}${row("System delay", range("sysDelay", 0, 500, 10, " ms"))}
    <div class="grp">System sound</div><div></div>
    ${row("Enabled", sw("system"))}${row("Capture from", select("sysdev", [["", "Default output"], ...audioOut.map((n) => [n, n])], s.sysDevice ?? ""), "The speakers / headset you listen on")}
    ${row("Volume", range("sysGain", 0, 300, 5, "%"))}<div></div></div>`;
  if (t === "camera") return `<div class="form">${row("Show camera card", sw("cam"))}${row("Position", `<div class="corners">${["tl", "tr", "bl", "br"].map((c) => `<button data-corner="${c}" class="${s.camera.corner === c ? "on" : ""}"></button>`).join("")}</div>`)}
    ${row("Camera device", select("camdev", [["", "Default"], ...camDevices.map((d) => [d.deviceId, d.label || "Camera"])], s.camera.deviceId ?? ""))}${row("Resolution", seg("res", [[480, "480p"], [720, "720p"], [1080, "1080p"]], "camera"))}
    ${row("Shape", seg("shape", [["circle", "Circle"], ["rounded", "Rounded"], ["square", "Square"], ["wide", "Wide"]], "camera"))}${row("Size", range("size", 120, 560, 10, "px", "camera"))}
    ${row("Edge margin", range("margin", 0, 120, 4, "px", "camera"))}${row("Border width", range("borderWidth", 0, 16, 1, "px", "camera"))}
    ${row("Border colour", swatches("borderColor", "camera"))}${row("Shadow", sw("shadow", "camera"))}${row("Mirror", sw("mirror", "camera"))}
    ${row("Brightness", range("brightness", 60, 150, 5, "%", "camera"))}${row("Contrast", range("contrast", 60, 150, 5, "%", "camera"))}</div>
    <div class="hint">Drag the camera card anywhere on screen while recording — it is part of the video.</div>`;
  if (t === "effects") return `<div class="form"><div class="grp">Focus on the cursor</div><div></div>
    ${row("Mode", seg("focus", [["off", "Off"], ["dim", "Dim others"], ["blur", "Blur others"]], "fx"), "Alt+F toggles")}${row("Sharp area", range("radius", 100, 520, 10, "px", "fx"))}
    ${row("Dim strength", range("dim", 20, 95, 5, "%", "fx"))}<div></div>
    <div class="grp">Smart zoom</div><div></div>
    ${row("Mode", seg("zoom", [["off", "Off"], ["click", "Zoom on click"], ["always", "Always"]], "fx"), "Alt+Z toggles")}${row("Zoom level", range("zoomLevel", 1.2, 3.5, 0.1, "×", "fx"))}
    <div class="grp">Cursor</div><div></div>
    ${row("Highlight cursor", sw("cursor"))}${row("Click effect", sw("ripple"))}${row("Cursor size", range("cursorSize", 60, 240, 10, "%"))}${row("Highlight colour", swatches("cursorColor"))}
    <div class="grp">Keystrokes</div><div></div>
    ${row("Show pressed keys", sw("on", "keys"), "e.g. “Ctrl + S” on screen")}${row("Position", seg("pos", [["bc", "Bottom"], ["tc", "Top"], ["bl", "Left"], ["br", "Right"]], "keys"))}${row("Key size", range("size", 18, 56, 2, "px", "keys"))}<div></div></div>
    <div class="hint">These effects are drawn into the video while you record. Change them live from the recording bar.</div>`;
  if (t === "overlays") return overlaysPanel();
  if (t === "output") return `<div class="form">${row("Countdown", seg("countdown", [[0, "Off"], [3, "3s"], [5, "5s"], [10, "10s"]]))}
    ${row("Auto-stop after", seg("autoStopMin", [[0, "Never"], [5, "5 min"], [15, "15"], [30, "30"], [60, "60"]]))}
    ${row("File name", `<input class="in" id="nametpl" value="${esc(s.nameTemplate ?? "")}" style="width:300px">`, "Use {date} {time} {mode} {preset}")}
    ${row("After you stop", seg("afterStop", [["edit", "Open editor"], ["studio", "Open in Studio"], ["library", "Library"], ["none", "Nothing"]]))}
    ${row("Low disk-space warning", sw("diskWarn"), "Warns below 3 GB free")}
    ${row("Saved to", `<button class="btn sm" id="openfolder">${ic("folder", 14)} Open folder</button>`)}${row("Script / notes", `<textarea class="in" id="scripttext" rows="3" placeholder="Your talking points — shown only to you while recording" style="width:340px">${esc(s.script ?? "")}</textarea>`)}${row("Library & Studio", `<button class="btn sm" id="openlib">${ic("studio", 14)} Open AnyRec</button>`)}</div>
    <div class="hint"><span class="k">Alt+R</span> recorder · <span class="k">Alt+S</span> stop / screenshot · <span class="k">Alt+Q</span> pause · <span class="k">Alt+F</span> focus · <span class="k">Alt+Z</span> zoom · <span class="k">Alt+M</span> marker · <span class="k">Alt+N</span> numbered step</div>`;
  return "";
}

// ------------------------------------------------------------------ render
function sourceChip() {
  if (s.mode === "screen") return `<div class="chip"><b>Display ${s.monitor + 1}</b><small>${mon().width}×${mon().height}</small>${mons.length > 1 ? `<button id="nextmon">Switch</button>` : ""}</div>`;
  if (s.mode === "window") return `<div class="chip"><b>${s.windowId ? esc(s.windowTitle) : "No window selected"}</b><button id="pickwin">${s.windowId ? "Change" : "Pick"}</button></div>`;
  if (s.mode === "region") return `<div class="chip"><b>${s.region ? `${s.region.w} × ${s.region.h}` : "No area yet"}</b><button id="adjreg">${s.region ? "Adjust" : "Draw"}</button></div>`;
  return `<div class="chip"><b>Camera + mic</b><small>${s.camOnly === "1080" ? "1080p" : "720p"}</small></div>`;
}
const tg = (id, icon, label, on, caret) => `<div class="tgw"><button class="tg ${on ? "on" : "off"}" id="${id}" title="${label}">${ic(icon, 18)}<small>${label}</small><span class="dot"></span></button>${caret ? `<button class="caret" data-open="${caret}" title="Choose device & options">${ic("down", 12)}</button>` : ""}</div>`;
const fxOn = () => s.fx.focus !== "off" || s.fx.zoom !== "off";

function barPre() {
  const anyFx = fxOn() || s.keys.on || s.overlays.some((o) => o.enabled !== false);
  return `<div class="bar" data-tauri-drag-region><span class="grip" data-tauri-drag-region>${ic("grip", 16)}</span>
    <div class="seg modes">${MODES.map(([m, i, l]) => `<button data-mode="${m}" class="${s.mode === m ? "on" : ""}">${ic(i, 18)}<small>${l}</small></button>`).join("")}</div>
    ${sourceChip()}<span class="sep"></span>
    ${tg("tg-mic", s.mic ? "mic" : "micoff", "Mic", s.mic, "audio")}${s.mode === "camera" ? "" : tg("tg-sys", s.system ? "speaker" : "speakeroff", "System", s.system, "audio")}${s.mode === "camera" ? "" : tg("tg-cam", "camera", "Camera", s.cam, "camera")}
    ${s.mode === "camera" ? "" : `<div class="tgw"><button class="tg ${anyFx ? "on" : "off"}" data-open="effects" title="Effects & overlays">${ic("sparkles", 18)}<small>Effects</small><span class="dot"></span></button><button class="caret" data-open="overlays" title="Overlays: logo, subscribe, lower third…">${ic("down", 12)}</button></div>`}
    <span class="sp" data-tauri-drag-region></span>
    <button class="tg ${ui.panel === "presets" ? "on" : ""}" id="presetbtn" title="Presets">${ic("wand", 18)}<small>Presets</small></button>
    <button class="tg ${ui.panel && ui.panel !== "presets" ? "on" : ""}" id="settingsbtn" title="All settings">${ic("settings", 18)}<small>Settings</small></button>
    <button class="rec" id="recbtn">${ic("dot", 18)}${ui.starting ? "Starting…" : "Record"}</button>
    <button class="ib" id="shotbtn" title="Screenshot (Alt+S)">${ic("photo", 18)}</button>
    <button class="ib ${ui.pinned ? "on" : ""}" id="pinbtn" title="${ui.pinned ? "Pinned on top — click to unpin" : "Not pinned — click to keep on top"}">${ic("pin", 18)}</button>
    <button class="ib" id="closebtn" title="Close recorder">${ic("x", 18)}</button></div>`;
}
function livePanel() {
  const goals = s.overlays.filter((o) => o.type === "goal"), ags = s.overlays.filter((o) => o.type === "agenda");
  const items = (o) => (o.items || "").split("\n").map((l) => l.trim()).filter(Boolean);
  const sbs = s.overlays.filter((o) => o.type === "scoreboard"), polls = s.overlays.filter((o) => o.type === "poll"), chats = s.overlays.filter((o) => o.type === "chat");
  const pitems = (o) => (o.items || "").split("\n").map((l) => l.trim()).filter(Boolean);
  const more = `<div class="lrow wrap"><b>Show / hide</b>${s.overlays.length ? s.overlays.map((o) => `<button class="chip ${o.hidden ? "" : "on"}" data-ovshow="${o.id}">${esc(o.label || OV_TYPES[o.type]?.name || o.type)}</button>`).join("") : '<span class="mut">no overlays yet</span>'}</div>
    ${sbs.map((o) => `<div class="lrow"><b>${esc(o.teamA)}</b><button class="btn sm" data-sb="${o.id}|A|-1">−</button><span class="mut">${o.scoreA ?? 0}</span><button class="btn sm" data-sb="${o.id}|A|1">+</button><span class="sp"></span><button class="btn sm" data-sb="${o.id}|B|-1">−</button><span class="mut">${o.scoreB ?? 0}</span><button class="btn sm" data-sb="${o.id}|B|1">+</button><b>${esc(o.teamB)}</b></div>`).join("")}
    ${polls.map((o) => `<div class="lrow wrap"><b>${esc(o.title)}</b>${pitems(o).map((t, i) => `<button class="btn sm" data-vote="${o.id}|${i}">${esc(t)} · ${o.votes?.[i] ?? 0}</button>`).join("")}<button class="btn sm ghost" data-vote="${o.id}|reset">Reset</button></div>`).join("")}
    ${chats.map((o) => `<div class="lrow"><b>Chat</b><input class="in" data-chatin="${o.id}" placeholder="Name: message" style="flex:1"><button class="btn sm" data-chatsend="${o.id}">Post</button></div>`).join("")}
    <div class="lrow wrap"><b>Reactions</b>${["❤️", "🔥", "👏", "😂", "😮", "🎉", "👍", "💯"].map((e) => `<button class="btn sm emoji" data-react="${e}">${e}</button>`).join("")}</div>`;
  return `<div class="livepanel">
    ${padHtml(s)}
    ${more}
    ${goals.map((g) => `<div class="lrow"><b>${esc(g.label)}</b><span class="mut">${g.current} / ${g.target}</span><span class="sp"></span><button class="btn sm" data-gadd="${g.id}|-1">−1</button><button class="btn sm" data-gadd="${g.id}|1">+1</button><button class="btn sm" data-gadd="${g.id}|10">+10</button><button class="btn sm" data-gadd="${g.id}|100">+100</button></div>`).join("")}
    ${ags.map((a) => `<div class="lrow"><b>${esc(a.title || "Agenda")}</b><span class="mut">${esc(items(a)[a.index ?? 0] ?? "")} · ${(a.index ?? 0) + 1}/${items(a).length}</span><span class="sp"></span><button class="btn sm" data-astep="${a.id}|-1">${ic("left", 13)} Previous</button><button class="btn sm pri" data-astep="${a.id}|1">Next ${ic("right", 13)}</button></div>`).join("")}
    <div class="lrow"><b>Alert</b><input class="in" id="alerttext" placeholder="Name or message" style="flex:1"><span class="sp"></span>${[["follow", "Follower"], ["sub", "Subscriber"], ["donate", "Donation"], ["raid", "Raid"], ["custom", "Custom"]].map(([k, n]) => `<button class="btn sm" data-alert="${k}">${n}</button>`).join("")}</div>
    ${!goals.length && !ags.length ? '<div class="mut" style="font-size:12px;padding:2px 4px">Add a Goal or Agenda overlay (Overlays tab) to control it live here. Alt+→ / Alt+← also move the agenda.</div>' : ""}</div>`;
}

function barRec() {
  const b = (id, icon, title, on = false, red = false) => `<button class="ib ${on ? "on" : ""} ${red ? "red" : ""}" id="${id}" title="${title}">${ic(icon, red ? 20 : 18)}</button>`;
  if (ui.collapsed) return `<div class="bar ${rec.paused ? "paused" : ""}" data-tauri-drag-region><span class="grip" data-tauri-drag-region>${ic("grip", 16)}</span><div class="timer" data-tauri-drag-region><i></i><span id="t">${fmtTime(rec.ms)}</span></div>${b("stop", "stop", "Stop (Alt+S)", false, true)}${b("expand", "expand", "Expand")}</div>`;
  return `<div class="bar ${rec.paused ? "paused" : ""}" data-tauri-drag-region><span class="grip" data-tauri-drag-region>${ic("grip", 16)}</span>
    <div class="timer" data-tauri-drag-region><i></i><span id="t">${fmtTime(rec.ms)}</span></div>
    <span class="perfchip" id="pchip" title="Live recording performance — details appear after you stop"></span>
    ${b("pause", rec.paused ? "play" : "pause", `${rec.paused ? "Resume" : "Pause"} (Alt+Q)`)}${b("stop", "stop", "Stop and save (Alt+S)", false, true)}${b("restart", "refresh", "Restart: discard this take and start over")}${b("discard", "trash", "Discard this take")}<span class="sep"></span>
    ${b("mute", rec.muted ? "micoff" : "mic", rec.muted ? "Unmute microphone" : "Mute microphone", !rec.muted)}
    ${s.mode === "camera" ? "" : b("camtoggle", "camera", "Show / hide camera card", ui.camOn)}
    ${b("fxfocus", "spotlight", "Focus on cursor (Alt+F)", s.fx.focus !== "off")}${b("fxzoom", "magnify", "Zoom on cursor (Alt+Z)", s.fx.zoom !== "off")}
    <span class="scenes">${(s.scenes ?? []).map((sc, i) => `<button class="sc ${ui.scene === i + 1 ? "on" : ""}" data-scene="${i + 1}" title="Scene ${i + 1}: ${esc(sc.name)} (Alt+${i + 1})">${i + 1}</button>`).join("")}</span>
    ${b("drawbtn", "pen", "Draw on screen", ui.draw)}${b("notebtn", "edit", "Add a note / hint (Alt+M marker · Alt+N numbered step)", ui.noteOpen)}${b("livebtn", "sliders", "Live controls: goals, agenda next / previous, alerts", ui.liveOpen)}${b("shotbtn", "photo", "Screenshot")}<span class="sp" data-tauri-drag-region></span>
    ${b("pinbtn", "pin", "Pin on top", ui.pinned)}${b("collapse", "collapse", "Collapse")}</div>
    ${ui.liveOpen ? livePanel() : ""}
    ${ui.noteOpen ? `<div class="drawrow noterow"><input class="in" id="notetext" placeholder="Type a note or hint…" style="flex:1"><label class="chkl"><input type="checkbox" id="noteshow"> show on screen</label><button class="btn sm" id="notesave">${ic("plus", 14)} Add</button><button class="btn sm" id="stepbtn" title="Alt+N">${ic("dot", 14)} Step ${ui.notes.filter((n) => n.kind === "step").length + 1}</button></div>
      <div class="notelist">${ui.notes.slice(-4).map((n) => `<span class="chipn">${fmtTime(n.t * 1000)} · ${esc(n.label)}</span>`).join("") || '<span class="mut" style="font-size:12px">Notes are timestamped and saved with the recording. Add them to chapters in Studio.</span>'}</div>` : ""}
    ${s.script && ui.noteOpen ? `<div class="script"><div class="mut" style="font-size:11px;margin-bottom:4px">Your script (only you see this — it is not recorded)</div><div class="stext">${esc(s.script).replace(/\n/g, "<br>")}</div></div>` : ""}
    ${ui.draw ? `<div class="drawrow">${[["pen", "pen", "Pen"], ["highlighter", "highlighter", "Highlight"], ["laser", "laser", "Laser"]].map(([k, i, l]) => `<button class="btn sm ${ui.drawTool === k ? "on" : ""}" data-drawtool="${k}">${ic(i, 15)}${l}</button>`).join("")}
      <span class="sep"></span><div class="cols">${COLORS.map((c) => `<button class="col ${ui.drawColor === c ? "on" : ""}" style="background:${c}" data-drawcolor="${c}"></button>`).join("")}</div><span class="sp"></span>
      <button class="btn sm" id="drawundo">${ic("undo", 14)} Undo</button><button class="btn sm" id="drawclear">Clear</button></div>` : ""}`;
}

function render() {
  const pre = !rec.recording;
  const tabs = [["presets", "Presets"], ["video", "Video"], ["audio", "Audio"], ["camera", "Camera"], ["effects", "Effects"], ["overlays", "Overlays"], ["montage", "Live montage"], ["output", "Output"]];
  root.innerHTML = `<div class="wrap"><div class="dock ${!pre && ui.collapsed ? "mini" : ""}">${pre ? barPre() : barRec()}
    ${pre && ui.panel ? `<div class="panel"><div class="tabs">${tabs.map(([t, l]) => `<button data-tab="${t}" class="${ui.panel === t ? "on" : ""}">${l}</button>`).join("")}</div><div class="pbody">${panelHtml()}</div></div>` : ""}
    ${ui.msg ? `<div class="msg">${esc(ui.msg)}</div>` : ""}</div></div>`;
  bind();
  const w = pre ? 1120 : ui.collapsed ? 250 : 720;
  api.dockResize(w, Math.min($(".wrap").offsetHeight, ui.panel === "overlays" ? 900 : 760)).catch(() => {});
  if (ui.panel === "audio") meter();
}

// ------------------------------------------------------------------ events
let meterStream = null;
async function meter() {
  meterStream?.getTracks().forEach((t) => t.stop()); meterStream = null;
  if (!s.mic) return;
  try {
    meterStream = await navigator.mediaDevices.getUserMedia({ audio: true });
    const ctx = new AudioContext(), an = ctx.createAnalyser(); an.fftSize = 512; ctx.createMediaStreamSource(meterStream).connect(an);
    const d = new Uint8Array(an.fftSize);
    const tick = () => { const m = $("#meter"); if (!m || !meterStream) { ctx.close(); return; } an.getByteTimeDomainData(d); let p = 0; for (const v of d) p = Math.max(p, Math.abs(v - 128)); m.style.width = `${Math.min(100, p * 1.6 * (s.micGain / 100))}%`; requestAnimationFrame(tick); };
    tick();
  } catch { /* permission denied */ }
}
const target = (el) => (el.dataset.obj ? s[el.dataset.obj] : s);

function bind() {
  $$("[data-mode]").forEach((b) => (b.onclick = () => setMode(b.dataset.mode)));
  const click = (id, fn) => { const e = $(id); if (e) e.onclick = fn; };
  click("#recbtn", startRecord); click("#shotbtn", shot); click("#closebtn", closeDock);
  click("#pinbtn", async () => { ui.pinned = !ui.pinned; await api.setPin(ui.pinned); render(); });
  click("#settingsbtn", () => { ui.panel = ui.panel && ui.panel !== "presets" ? null : "video"; render(); });
  click("#presetbtn", () => { ui.panel = ui.panel === "presets" ? null : "presets"; render(); });
  $$("[data-open]").forEach((b) => (b.onclick = () => { ui.panel = ui.panel === b.dataset.open ? null : b.dataset.open; render(); }));
  click("#nextmon", async () => { s.monitor = (s.monitor + 1) % mons.length; s.region = null; persist(); await ovClose(); render(); });
  click("#pickwin", pickWindow); click("#adjreg", adjustRegion);
  const tgl = (id, key, after) => click(id, async () => { s[key] = !s[key]; persist(); if (after) await after(); render(); });
  tgl("#tg-mic", "mic"); tgl("#tg-sys", "system");
  tgl("#tg-cam", "cam", async () => { if (s.cam) await placeCam(); else await hideCam(); });
  $$("[data-tab]").forEach((b) => (b.onclick = () => { ui.panel = b.dataset.tab; render(); }));
  $$("[data-preset]").forEach((b) => (b.onclick = async () => { const p = PRESETS.concat(s.customPresets ?? []).find((x) => x.id === b.dataset.preset); if (p) { await applyPreset(p); render(); } }));
  click("#savepreset", () => { ui.naming = true; render(); $("#pname")?.focus(); });
  click("#pcancel", () => { ui.naming = false; render(); });
  click("#psave", () => {
    const name = $("#pname")?.value.trim(); ui.naming = false; if (!name) return render();
    const { mode, quality, fps, scaleH, mic, system, cam, cursor, ripple, noise, camera, fx } = s;
    (s.customPresets ??= []).push({ id: `c${Date.now()}`, name, v: { mode, quality, fps, scaleH, mic, system, cam, cursor, ripple, noise, camera: { ...camera }, fx: { ...fx } } }); persist(); say("Preset saved"); render();
  });
  // generic controls (optionally on a nested object: camera / fx / keys)
  $$("[data-set]").forEach((b) => (b.onclick = async () => {
    const t = target(b); t[b.dataset.set] = JSON.parse(b.dataset.v);
    if (b.dataset.obj === "fx") { await setFx({}); return; }
    if (b.dataset.obj === "camera") { persist(); await api.camSetStyle(s.camera); if (["shape", "res"].includes(b.dataset.set) && s.cam && s.mode !== "camera") await api.camOpen(camGeo()); render(); return; }
    persist(); if (b.dataset.obj === "keys") overlaysChanged(); render();
  }));
  $$("[data-toggle]").forEach((b) => (b.onclick = async () => {
    const t = target(b); t[b.dataset.toggle] = !t[b.dataset.toggle];
    if (b.dataset.obj === "camera") { persist(); await api.camSetStyle(s.camera); render(); return; }
    persist(); if (b.dataset.obj === "keys") overlaysChanged(); render();
  }));
  $$("[data-range]").forEach((r) => (r.oninput = async () => {
    const t = target(r); t[r.dataset.range] = +r.value;
    const v = $(`[data-val="${r.dataset.obj}.${r.dataset.range}"]`); if (v) v.textContent = r.value + v.textContent.replace(/[\d.-]/g, "");
    if (r.dataset.obj === "fx") { persist(); await api.setFx({ ...s.fx }); return; }
    if (r.dataset.obj === "camera") { persist(); await api.camSetStyle(s.camera); if (["size", "margin"].includes(r.dataset.range) && s.cam && s.mode !== "camera") await api.camOpen(camGeo()); return; }
    persist();
  }));
  $$("[data-color]").forEach((b) => (b.onclick = async () => { target(b)[b.dataset.color] = b.dataset.v; persist(); if (b.dataset.obj === "camera") await api.camSetStyle(s.camera); render(); }));
  $$("[data-corner]").forEach((b) => (b.onclick = async () => { s.camera.corner = b.dataset.corner; persist(); await api.camSetStyle(s.camera); if (s.cam && s.mode !== "camera") await api.camOpen(camGeo()); render(); }));
  const sel = (id, fn) => { const e = $(id); if (e) e.onchange = () => fn(e.value); };
  sel("#micdev", (v) => { s.micDevice = v || null; persist(); meter(); });
  const ntp = $("#nametpl"); if (ntp) ntp.oninput = () => { s.nameTemplate = ntp.value; persist(); };
  sel("#encsel", (v) => { s.encoder = v; persist(); });
  sel("#sysdev", (v) => { s.sysDevice = v || null; persist(); });
  sel("#camdev", async (v) => { s.camera.deviceId = v || null; persist(); await api.camSetStyle(s.camera); });
  sel("#regpreset", (v) => v && setRegionPreset(v));
  const st = $("#scripttext"); if (st) st.oninput = () => { s.script = st.value; persist(); };
  click("#openfolder", () => api.openFolder()); click("#openlib", () => api.showMain());
  // overlay manager
  $$("[data-addov]").forEach((b) => (b.onclick = () => { const o = newOverlay(b.dataset.addov); s.overlays.push(o); ui.ovEdit = o.id; ui.ovAdd = false; overlaysChanged(); render(); }));
  $$("[data-pack]").forEach((b) => (b.onclick = () => { for (const o of packOverlays(b.dataset.pack)) s.overlays.push(o); overlaysChanged(); say(`${PACKS[b.dataset.pack].name} added — edit each overlay below`, 2500); render(); }));
  $$("[data-ovtoggle]").forEach((b) => (b.onclick = () => { const o = s.overlays.find((x) => x.id === b.dataset.ovtoggle); o.enabled = o.enabled === false; overlaysChanged(); render(); }));
  $$("[data-ovedit]").forEach((b) => (b.onclick = () => { ui.ovEdit = ui.ovEdit === b.dataset.ovedit ? null : b.dataset.ovedit; render(); }));
  $$("[data-ovdel]").forEach((b) => (b.onclick = () => { s.overlays = s.overlays.filter((x) => x.id !== b.dataset.ovdel); if (ui.ovEdit === b.dataset.ovdel) ui.ovEdit = null; overlaysChanged(); render(); }));
  click("#ovpreview", toggleOverlayPreview);
  click("#ovaddtoggle", () => { ui.ovAdd = !ui.ovAdd; render(); });
  $$("[data-ovdup]").forEach((b) => (b.onclick = () => { const o = s.overlays.find((x) => x.id === b.dataset.ovdup); if (!o) return; const c = structuredClone(o); c.id = "ov" + Math.random().toString(36).slice(2, 8); c.label = (o.label || OV_TYPES[o.type]?.name || "") + " copy"; s.overlays.splice(s.overlays.indexOf(o) + 1, 0, c); ui.ovEdit = c.id; overlaysChanged(); render(); }));
  { const sg = $("#ovstage"), wrap = $("#stagewrap");
    if (sg && wrap) {
      const k = wrap.clientWidth / 1920; sg.style.cssText = `width:1920px;height:1080px;transform:scale(${k});transform-origin:0 0`; wrap.style.height = `${1080 * k}px`;
      for (const o of s.overlays) { if (o.enabled === false) continue; try { const el = build(o, { areaW: 1920 }); el.classList.add("in", "none"); el.dataset.ovid = o.id; el.onclick = () => { ui.ovEdit = o.id; render(); }; sg.append(el); } catch { /* ignore */ } }
    } }
  const at = $("#alltheme"); if (at) at.onchange = () => { if (!at.value) return; for (const o of s.overlays) if (!["progress", "frame", "alert", "logo", "sticker", "text"].includes(o.type)) o.design = { theme: at.value }; overlaysChanged(); render(); };
  { const ed = s.overlays.find((x) => x.id === ui.ovEdit); const dz = $(".designer");
    if (ed && dz) mountDesigner(dz, ed, { changed: overlaysChanged, rerender: render, setTab: (t) => { ui.ovTab = t; render(); }, brand: () => s.brand ?? {}, savedDesigns: s.designPresets ?? [], deleteDesign: (i) => { s.designPresets.splice(i, 1); persist(); render(); }, saveDesign: (o) => { (s.designPresets ??= []).push({ name: `${OV_TYPES[o.type]?.name ?? o.type} design`, design: structuredClone(o.design ?? {}) }); persist(); say("Design saved under “My designs”", 2500); render(); } }); }
  const cur = () => s.overlays.find((x) => x.id === ui.ovEdit);
  $$("[data-ovf]").forEach((e) => {
    const apply = () => {
      const o = cur(); if (!o) return;
      const k = e.dataset.ovf; const v = e.type === "checkbox" ? e.checked : e.type === "range" || e.dataset.num ? +e.value : e.value;
      if (k.startsWith("schedule.")) o.schedule = { ...(o.schedule ?? {}), [k.slice(9)]: v }; else o[k] = v;
      const out = e.parentElement?.querySelector(".val"); if (out) out.textContent = e.value + (out.dataset.unit ?? "");
      overlaysChanged();
    };
    if (e.type === "range" || e.type === "text" || e.tagName === "TEXTAREA") e.oninput = apply; else e.onchange = () => { apply(); if (e.tagName === "SELECT") render(); };
  });
  $$("[data-ovpos]").forEach((b) => (b.onclick = () => { const o = cur(); o.pos = b.dataset.ovpos; overlaysChanged(); render(); }));
  $$("[data-ovsched]").forEach((b) => (b.onclick = () => { const o = cur(); o.schedule = { ...SCHEDULES[b.dataset.ovsched].v }; overlaysChanged(); render(); }));
  $$("[data-ovseg]").forEach((b) => (b.onclick = () => { const o = cur(); const [k, v] = b.dataset.ovseg.split("="); if (k.startsWith("schedule.")) o.schedule = { ...(o.schedule ?? {}), [k.slice(9)]: v }; else o[k] = v; overlaysChanged(); render(); }));
  $$("[data-ovcolor]").forEach((b) => (b.onclick = () => { const o = cur(); o[b.dataset.ovcolor] = b.dataset.v; overlaysChanged(); render(); }));
  $$("[data-ovcolorin]").forEach((i) => (i.oninput = () => { const o = cur(); o[i.dataset.ovcolorin] = i.value; overlaysChanged(); }));
  $$("[data-ovfile]").forEach((b) => (b.onclick = async () => {
    try {
      const f = await api.pickFile([{ name: "Images / animations", extensions: ["png", "jpg", "jpeg", "gif", "webp", "apng", "svg"] }]);
      if (!f) return;
      const asset = await api.importAsset(typeof f === "string" ? f : f.path ?? f); const o = cur(); o.src = asset; overlaysChanged(); render();
    } catch (e) { say(String(e), 5000); }
  }));
  // recording controls
  click("#pause", async () => { await api.setPaused(!rec.paused); rec.paused = !rec.paused; render(); });
  click("#stop", stopRecord); click("#restart", restartTake); click("#discard", discardTake); click("#collapse", () => { ui.collapsed = true; render(); }); click("#expand", () => { ui.collapsed = false; render(); });
  click("#mute", async () => { await api.setMuted(!rec.muted); rec.muted = !rec.muted; render(); });
  click("#camtoggle", async () => { if (ui.camOn) await hideCam(); else { await api.camSetStyle(s.camera); await api.camOpen(camGeo()); ui.camOn = true; } render(); });
  click("#fxfocus", () => setFx({ focus: s.fx.focus === "off" ? "dim" : s.fx.focus === "dim" ? "blur" : "off" }));
  click("#fxzoom", () => setFx({ zoom: s.fx.zoom === "off" ? "always" : "off" }));
  click("#drawbtn", toggleDraw);
  click("#livebtn", () => { ui.liveOpen = !ui.liveOpen; render(); });
  if (ui.panel === "montage") bindMontage($(".pbody"), s, { persist, render });
  if (ui.liveOpen) bindPad($(".livepanel"), s);
  const patchOv = (id, patch) => { const o = s.overlays.find((x) => x.id === id); if (!o) return; Object.assign(o, patch); persist(); api.emit("ov-live", { id, patch }); render(); };
  $$("[data-ovshow]").forEach((b) => (b.onclick = () => { const o = s.overlays.find((x) => x.id === b.dataset.ovshow); patchOv(o.id, { hidden: !o.hidden }); }));
  $$("[data-sb]").forEach((b) => (b.onclick = () => { const [id, side, d] = b.dataset.sb.split("|"); const o = s.overlays.find((x) => x.id === id); const k = side === "A" ? "scoreA" : "scoreB"; patchOv(id, { [k]: Math.max(0, (o[k] ?? 0) + +d) }); }));
  $$("[data-vote]").forEach((b) => (b.onclick = () => { const [id, i] = b.dataset.vote.split("|"); const o = s.overlays.find((x) => x.id === id); if (i === "reset") return patchOv(id, { votes: [] }); const v = [...(o.votes ?? [])]; v[+i] = (v[+i] ?? 0) + 1; patchOv(id, { votes: v }); }));
  $$("[data-chatsend]").forEach((b) => (b.onclick = () => { const id = b.dataset.chatsend, inp = $(`[data-chatin="${id}"]`); if (!inp.value.trim()) return; const o = s.overlays.find((x) => x.id === id); patchOv(id, { lines: ((o.lines ? o.lines + "\n" : "") + inp.value.trim()).split("\n").slice(-30).join("\n") }); }));
  $$("[data-react]").forEach((b) => (b.onclick = () => api.emit("live-reaction", { emoji: b.dataset.react, count: 6 })));
  $$("[data-gadd]").forEach((b) => (b.onclick = () => { const [id, d] = b.dataset.gadd.split("|"); const o = s.overlays.find((x) => x.id === id); o.current = Math.max(0, (o.current ?? 0) + +d); persist(); api.emit("ov-live", { id, patch: { current: o.current } }); render(); }));
  $$("[data-astep]").forEach((b) => (b.onclick = () => { const [id, d] = b.dataset.astep.split("|"); const o = s.overlays.find((x) => x.id === id); const n = (o.items || "").split("\n").filter((l) => l.trim()).length; o.index = Math.max(0, Math.min(n - 1, (o.index ?? 0) + +d)); persist(); api.emit("ov-live", { id, patch: { index: o.index } }); render(); }));
  $$("[data-alert]").forEach((b) => (b.onclick = () => { const t = $("#alerttext"); api.emit("alert", { kind: b.dataset.alert, text: t?.value ?? "" }); if (t) t.value = ""; }));
  $$("[data-scene]").forEach((b) => (b.onclick = () => applyScene(+b.dataset.scene)));
  click("#notebtn", () => { ui.noteOpen = !ui.noteOpen; render(); $("#notetext")?.focus(); });
  const addNote = async () => { const t = $("#notetext"); if (!t) return; await api.addMarker(t.value.trim(), $("#noteshow")?.checked).catch((e) => say(String(e))); t.value = ""; t.focus(); };
  click("#notesave", addNote); const nt = $("#notetext"); if (nt) nt.onkeydown = (e) => { if (e.key === "Enter") addNote(); e.stopPropagation(); };
  click("#stepbtn", async () => { const n = ui.notes.filter((x) => x.kind === "step").length + 1; await api.addMarker(`Step ${n}`, false).catch(() => {}); ui.notes[ui.notes.length - 1] && (ui.notes[ui.notes.length - 1].kind = "step"); render(); });
  $$("[data-drawtool]").forEach((b) => (b.onclick = async () => { ui.drawTool = b.dataset.drawtool; await api.emit("draw-cmd", { tool: ui.drawTool, width: ui.drawTool === "highlighter" ? 8 : 5 }); render(); }));
  $$("[data-drawcolor]").forEach((b) => (b.onclick = async () => { ui.drawColor = b.dataset.drawcolor; await api.emit("draw-cmd", { color: ui.drawColor }); render(); }));
  click("#drawclear", () => api.emit("draw-cmd", { clear: true })); click("#drawundo", () => api.emit("draw-cmd", { undo: true }));
}

addEventListener("keydown", (e) => { if (e.key === "Escape" && ui.panel) { ui.panel = null; render(); } });

(async () => {
  await init();
  try { const { initI18n } = await import("./i18n.js"); initI18n(s.lang); api.on("lang-changed", () => location.reload()); } catch { /* ignore */ }
  try { mons = await api.monitors(); } catch { mons = []; }
  try { audioIn = await api.audioInputs(); } catch { audioIn = []; }
  try { audioOut = await api.audioOutputs(); } catch { audioOut = []; }
  api.detectEncoders().then((l) => { encoders = l; if (ui.panel === "video") render(); }).catch(() => {});
  try { camDevices = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === "videoinput"); } catch { camDevices = []; }
  s.monitor = Math.min(s.monitor, Math.max(0, mons.length - 1));
  if (!(s.region && [s.region.x, s.region.y, s.region.w, s.region.h].every(Number.isFinite))) s.region = null;
  if (s.pendingPreset) { const p = PRESETS.concat(s.customPresets ?? []).find((x) => x.id === s.pendingPreset); s.pendingPreset = null; if (p) await applyPreset(p); persist(); }
  if (s.pendingMode) { const m = s.pendingMode; s.pendingMode = null; if (["screen", "window", "region", "camera"].includes(m)) s.mode = m; persist(); }
  api.syncOpts(captureOpts());
  api.setFx({ ...s.fx }).catch(() => {});
  const st = await api.status().catch(() => null);
  if (st?.recording) { rec = st; startPoll(); }
  render();
  if (!rec.recording) {
    if (s.mode === "window" && !s.windowId) pickWindow(); else if (s.mode === "region" && !s.region) pickRegion();
    else if (s.mode === "window" || s.mode === "region") showFrame().then(placeCam); else placeCam();
  }
})();
