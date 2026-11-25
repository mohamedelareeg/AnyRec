// First-run setup wizard: profile, devices, recording style, defaults and overlay pack — every step has smart defaults and can be skipped.
import { api, settings, saveSettings } from "./api.js";
import { ensureProfiles, activeProfile, SOCIALS } from "./profiles.js";
import { PRESETS } from "./presets.js";
import { PACKS, packOverlays } from "./overlays.js";
import { icon } from "./icons.js";

const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
let root = null, idx = 0, done = null, env = { mics: [], outs: [], cams: 0 };
const B = () => activeProfile(settings).brand;
const persist = (...k) => saveSettings(...k);

const STEPS = [
  { id: "welcome", title: "Welcome to AnyRec", sub: "Let's set things up in about a minute. Every choice has a good default and you can change all of it later in Settings.",
    html: () => `<div class="wz-hero"><div class="wz-logo">${icon("record", 40)}</div><ul class="wz-list"><li>${icon("check", 16)} Your identity, once — reused by every overlay</li><li>${icon("check", 16)} Microphone, system sound and camera</li><li>${icon("check", 16)} A recording style that fits what you make</li><li>${icon("check", 16)} Optional overlay pack (subscribe, lower third, timer…)</li></ul></div>
      <div class="wz-row" style="margin-top:20px"><span class="mut notr">Language · اللغة</span><div class="seg notr" id="wzlang">${[["en", "English"], ["ar", "العربية"]].map(([v, l]) => `<button data-lang="${v}" class="${(settings.lang ?? "en") === v ? "on" : ""}">${l}</button>`).join("")}</div></div>`,
    bind: (el) => el.querySelectorAll("[data-lang]").forEach((b) => (b.onclick = () => { const v = b.dataset.lang; if ((settings.lang ?? "en") === v) return; settings.lang = v; saveSettings("lang"); setTimeout(() => { api.emit?.("lang-changed", {}); location.reload(); }, 300); })) },
  { id: "profile", title: "Who is recording?", sub: "This fills your overlays automatically with {channel}, {name} and your social handles.",
    html: () => { const b = B(); return `<div class="wz-grid">
      <label>Channel or brand name<input data-b="name" value="${esc(b.name)}" placeholder="My channel"></label>
      <label>Your name<input data-b="person" value="${esc(b.person)}" placeholder="Your name"></label>
      <label>Main handle<input data-b="handle" value="${esc(b.handle)}" placeholder="@yourname"></label>
      <label>Tagline<input data-b="tagline" value="${esc(b.tagline)}" placeholder="Short line under your name"></label>
      <label>YouTube<input data-s="youtube" value="${esc(b.socials?.youtube)}" placeholder="@handle"></label>
      <label>Twitch<input data-s="twitch" value="${esc(b.socials?.twitch)}" placeholder="@handle"></label>
      <label>TikTok<input data-s="tiktok" value="${esc(b.socials?.tiktok)}" placeholder="@handle"></label>
      <label>Instagram<input data-s="instagram" value="${esc(b.socials?.instagram)}" placeholder="@handle"></label></div>
      <div class="wz-row"><button class="btn" id="wzlogo">${icon("image", 15)} ${b.logo ? "Change logo…" : "Choose logo…"}</button>${b.logo ? `<span class="pill ok">Logo set</span>` : '<span class="mut">optional</span>'}<span class="sp"></span><label class="wz-inl">Brand colour <input type="color" data-b="color" value="${b.color}"></label></div>`; },
    bind: (el, rerender) => {
      el.querySelectorAll("[data-b]").forEach((i) => (i.oninput = () => { B()[i.dataset.b] = i.value; ensureProfiles(settings); persist("brand"); }));
      el.querySelectorAll("[data-s]").forEach((i) => (i.oninput = () => { (B().socials ??= {})[i.dataset.s] = i.value; ensureProfiles(settings); persist("brand"); }));
      el.querySelector("#wzlogo").onclick = async () => { try { const f = await api.pickFile([{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }]); if (!f) return; B().logo = await api.importAsset(typeof f === "string" ? f : f.path ?? f); ensureProfiles(settings); persist("brand"); rerender(); } catch { /* ignore */ } };
    } },
  { id: "devices", title: "Sound and camera", sub: "Choose what to record by default. You can change this per recording in the dock.",
    html: () => `<div class="wz-grid one">
      <label>Microphone<select data-d="micDevice"><option value="">System default</option>${env.mics.map((m) => `<option value="${esc(typeof m === "string" ? m : m.id ?? m.name)}" ${settings.micDevice === (typeof m === "string" ? m : m.id ?? m.name) ? "selected" : ""}>${esc(typeof m === "string" ? m : m.name ?? m.id)}</option>`).join("")}</select></label>
      <div class="wz-sw"><span>Record the microphone</span><button class="sw ${settings.mic ? "on" : ""}" data-t="mic"></button></div>
      <div class="wz-sw"><span>Record system sound (what you hear)</span><button class="sw ${settings.system ? "on" : ""}" data-t="system"></button></div>
      <div class="wz-sw"><span>Show my camera on screen ${env.cams ? "" : '<em class="mut">(no camera found)</em>'}</span><button class="sw ${settings.cam ? "on" : ""}" data-t="cam"></button></div>
      <div class="wz-sw"><span>Noise suppression on the mic</span><button class="sw ${settings.noise ? "on" : ""}" data-t="noise"></button></div></div>
      ${env.mics.length ? "" : '<div class="wz-warn">No microphone was found. Connect one or allow microphone access in Windows privacy settings, then reopen the wizard from Settings.</div>'}`,
    bind: (el) => {
      el.querySelector("[data-d]").onchange = (e) => { settings.micDevice = e.target.value || null; persist("micDevice"); };
      el.querySelectorAll("[data-t]").forEach((b) => (b.onclick = () => { const k = b.dataset.t; settings[k] = !settings[k]; b.classList.toggle("on", settings[k]); persist(k); }));
    } },
  { id: "style", title: "What do you record?", sub: "Pick the closest match. It sets mode, quality, audio and the camera card; every value stays editable.",
    html: () => `<div class="wz-presets">${PRESETS.map((p) => `<button class="wz-pc ${settings.preset === p.id ? "on" : ""}" data-pr="${p.id}"><span>${p.icon ?? ""}</span><b>${esc(p.name)}</b><small>${esc(p.desc)}</small></button>`).join("")}</div>`,
    bind: (el) => el.querySelectorAll("[data-pr]").forEach((b) => (b.onclick = () => {
      const p = PRESETS.find((x) => x.id === b.dataset.pr), v = structuredClone(p.v); if (v.camera) v.camera = { ...settings.camera, ...v.camera }; delete v.regionPreset;
      Object.assign(settings, v); settings.preset = p.id; persist(...Object.keys(v), "preset");
      el.querySelectorAll(".wz-pc").forEach((n) => n.classList.toggle("on", n === b));
    })) },
  { id: "defaults", title: "Quality and behaviour", sub: "Smart defaults are selected. Change them only if you know you need to.",
    html: () => `<div class="wz-grid one">
      <label>Quality<select data-k="quality">${[["small", "Small file"], ["balanced", "Balanced (recommended)"], ["high", "High"], ["max", "Maximum"]].map(([v, l]) => `<option value="${v}" ${settings.quality === v ? "selected" : ""}>${l}</option>`).join("")}</select></label>
      <label>Frame rate<select data-k="fps" data-n="1">${[24, 30, 60].map((v) => `<option value="${v}" ${+settings.fps === v ? "selected" : ""}>${v} fps${v === 30 ? " (recommended)" : ""}</option>`).join("")}</select></label>
      <label>Countdown before recording<select data-k="countdown" data-n="1">${[[0, "Off"], [3, "3 seconds (recommended)"], [5, "5 seconds"]].map(([v, l]) => `<option value="${v}" ${+settings.countdown === v ? "selected" : ""}>${l}</option>`).join("")}</select></label>
      <div class="wz-sw"><span>Start AnyRec with Windows</span><button class="sw" data-auto="1"></button></div>
      <label>When a recording stops<select data-k="afterStop">${[["edit", "Open it in the editor"], ["studio", "Open it in Studio"], ["library", "Go to the library"], ["none", "Do nothing"]].map(([v, l]) => `<option value="${v}" ${settings.afterStop === v ? "selected" : ""}>${l}</option>`).join("")}</select></label></div>
      <div class="wz-keys"><span class="k">Alt+R</span> open recorder · <span class="k">Alt+S</span> stop · <span class="k">Alt+Q</span> pause · <span class="k">Alt+M</span> marker · <span class="k">Alt+N</span> note</div>`,
    bind: (el) => { el.querySelectorAll("[data-k]").forEach((s) => (s.onchange = () => { settings[s.dataset.k] = s.dataset.n ? +s.value : s.value; persist(s.dataset.k); }));
      const a = el.querySelector("[data-auto]"); if (a) { api.appInfo().then((i) => a.classList.toggle("on", !!i.autostart)).catch(() => {}); a.onclick = () => { const on = !a.classList.contains("on"); api.setAutostart(on).then(() => a.classList.toggle("on", on)).catch(() => {}); }; } } },
  { id: "overlays", title: "Add overlays?", sub: "Optional. A pack adds ready-made overlays that already use your profile. Edit or remove any of them later.",
    html: () => `<div class="wz-presets">${Object.entries(PACKS).map(([k, p]) => `<button class="wz-pc" data-pk="${k}"><span>${icon("layers", 22)}</span><b>${esc(p.name)}</b><small>${esc(p.desc)}</small></button>`).join("")}<button class="wz-pc on" data-pk=""><span>${icon("close", 22)}</span><b>No overlays for now</b><small>You can add them in the recorder's Overlays tab</small></button></div>`,
    bind: (el) => el.querySelectorAll("[data-pk]").forEach((b) => (b.onclick = () => {
      el.querySelectorAll(".wz-pc").forEach((n) => n.classList.toggle("on", n === b));
      settings.overlays = (settings.overlays ?? []).filter((o) => !o._wiz);
      if (b.dataset.pk) { for (const o of packOverlays(b.dataset.pk)) { o._wiz = true; settings.overlays.push(o); } }
      persist("overlays");
    })) },
  { id: "done", title: "You're all set", sub: "Your profile, devices and recording style are saved.",
    html: () => `<div class="wz-sum">${[["Profile", activeProfile(settings).name + (B().name ? ` · ${B().name}` : "")], ["Preset", PRESETS.find((p) => p.id === settings.preset)?.name ?? "Custom"], ["Quality", `${settings.quality} · ${settings.fps} fps`], ["Microphone", settings.mic ? "On" : "Off"], ["System sound", settings.system ? "On" : "Off"], ["Camera", settings.cam ? "On" : "Off"], ["Overlays", `${(settings.overlays ?? []).length} added`]].map(([a, b]) => `<div><span>${a}</span><b>${esc(b)}</b></div>`).join("")}</div>
      <div class="wz-row" style="margin-top:14px"><button class="btn" id="wzopen">${icon("record", 15)} Open the recorder</button></div>`,
    bind: (el) => { el.querySelector("#wzopen").onclick = async () => { finish(false); try { await api.openDock(); } catch { /* ignore */ } }; } },
];

function render() {
  const s = STEPS[idx], last = idx === STEPS.length - 1;
  root.innerHTML = `<div class="wz-card"><div class="wz-prog"><i style="width:${((idx + 1) / STEPS.length) * 100}%"></i></div>
    <div class="wz-head"><span class="wz-step">Step ${idx + 1} of ${STEPS.length}</span><button class="wz-skip" id="wzskipall">Skip setup</button></div>
    <h2>${s.title}</h2><p class="wz-sub">${s.sub}</p><div class="wz-body" id="wzbody">${s.html()}</div>
    <div class="wz-nav"><button class="btn" id="wzprev" ${idx === 0 ? "disabled" : ""}>Back</button><span class="sp"></span>${!last && idx > 0 ? '<button class="btn ghost" id="wzskip">Skip this step</button>' : ""}<button class="btn pri" id="wznext">${last ? "Take the tour" : idx === 0 ? "Let's go" : "Next"}</button>${last ? '<button class="btn" id="wzfin">Finish</button>' : ""}</div></div>`;
  s.bind?.(root.querySelector("#wzbody"), render);
  root.querySelector("#wzprev").onclick = () => { idx--; render(); };
  root.querySelector("#wznext").onclick = () => { if (last) finish(true); else { idx++; render(); } };
  const sk = root.querySelector("#wzskip"); if (sk) sk.onclick = () => { idx++; render(); };
  const fin = root.querySelector("#wzfin"); if (fin) fin.onclick = () => finish(false);
  root.querySelector("#wzskipall").onclick = () => finish(false);
}
function finish(tour) {
  if (!root) return;
  for (const o of settings.overlays ?? []) delete o._wiz;
  settings.setupDone = true; ensureProfiles(settings); saveSettings();
  root.remove(); root = null;
  done?.(tour);
}

export async function startWizard(onDone) {
  if (root) return; done = onDone;
  ensureProfiles(settings);
  const [mics, outs] = await Promise.all([api.audioInputs().catch(() => []), api.audioOutputs().catch(() => [])]);
  const cams = await (navigator.mediaDevices?.enumerateDevices?.() ?? Promise.resolve([])).then((d) => d.filter((x) => x.kind === "videoinput").length).catch(() => 0);
  env = { mics: Array.isArray(mics) ? mics : [], outs: Array.isArray(outs) ? outs : [], cams };
  idx = 0; root = document.createElement("div"); root.className = "wz"; document.body.append(root); render();
}
