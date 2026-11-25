// Overlay layer shown on top of the screen while recording: everything here is captured into the video.
const T = window.__TAURI__;
const inv = (c, a) => T.core.invoke(c, a);
const stage = document.getElementById("stage");
const dpr = window.devicePixelRatio || 1;
import { build as buildOv, place, esc } from "./overlay-render.js";
import { designStyle } from "./themes.js";
import { ensureProfiles } from "./profiles.js";
const build = (o) => buildOv(o, { areaW: area.w });

let cfg = { overlays: [], keys: { on: false } };
let area = { x: 0, y: 0, w: innerWidth, h: innerHeight };
let t0 = performance.now(), baseMs = 0, recording = false;
const live = new Map(); // overlay id -> { el, visible }

const elapsed = () => (recording ? baseMs + (performance.now() - t0) : 0) / 1000;
function render() {
  stage.innerHTML = `<div class="area" id="area" style="left:${(area.x) / dpr}px;top:${(area.y) / dpr}px;width:${area.w / dpr}px;height:${area.h / dpr}px"></div>`;
  const host = document.getElementById("area");
  live.clear();
  for (const o of cfg.overlays.filter((x) => x.enabled !== false)) {
    const el = build(o);
    host.append(el);
    live.set(o.id, { o, el, visible: false });
  }
  host.insertAdjacentHTML("beforeend", '<div id="keys"></div>');
  const k = cfg.keys ?? {};
  const keysEl = document.getElementById("keys");
  keysEl.style.fontSize = `${k.size ?? 28}px`;
  place(keysEl, { pos: k.pos ?? "bc", mx: 30, my: 40 });
}

function shouldShow(o, t) {
  if (o.hidden) return false;
  const s = o.schedule ?? { mode: "always" };
  if (s.mode === "always" || !s.mode) return true;
  const start = s.startSec ?? 0, dur = Math.max(1, s.durSec ?? 6);
  if (t < start) return false;
  if (s.mode === "once") return t < start + dur;
  const every = Math.max(dur + 1, s.everySec ?? 120);
  return (t - start) % every < dur;
}

function tick() {
  const t = elapsed();
  for (const [id, st] of live) {
    const want = recording ? shouldShow(st.o, t) : true;
    if (want && !st.visible) {
      st.visible = true;
      st.el.classList.remove("out"); st.el.classList.remove("in");
      void st.el.offsetWidth; // restart the animation
      st.el.classList.add("in", st.o.anim ?? "fade");
      st.el.querySelector(".sub")?.classList.remove("go");
      void st.el.offsetWidth;
      st.el.querySelector(".sub")?.classList.add("go");
    } else if (!want && st.visible) {
      st.visible = false;
      st.el.classList.remove("in", "fade", "pop", "slide", "bounce", "none", "zoom", "flip", "drop", "rise", "blur"); st.el.classList.add("out", `x-${st.o.animOut ?? "fade"}`);
    }
    const tm = st.el.querySelector("[data-timer]");
    if (tm) {
      if (st.o.mode === "until") { const ms = Math.max(0, new Date(st.o.target || Date.now()).getTime() - Date.now()), sec = Math.floor(ms / 1000), d = Math.floor(sec / 86400), hh = Math.floor((sec % 86400) / 3600), mm = Math.floor((sec % 3600) / 60), ss = sec % 60; tm.textContent = `${st.o.label ? st.o.label + " " : ""}${d ? d + "d " : ""}${String(hh).padStart(2, "0")}:${String(mm).padStart(2, "0")}:${String(ss).padStart(2, "0")}`; }
      else if (st.o.mode === "clock") tm.textContent = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
      else if (st.o.mode === "countdown") { const left = Math.max(0, (st.o.targetMin ?? 10) * 60 - Math.floor(t)); tm.textContent = `${st.o.label ? st.o.label + " " : ""}${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`; tm.parentElement.style.background = left < 30 ? "rgba(190,30,45,.9)" : ""; }
      else { const s = Math.floor(t); tm.textContent = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; }
    }
    const ck = st.el.querySelector("[data-clock]");
    if (ck) { const d = new Date(), o = st.o; ck.textContent = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: o.seconds ? "2-digit" : undefined, hour12: o.fmt === "12" }); const cd = st.el.querySelector("[data-cdate]"); if (cd) cd.textContent = d.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" }); }
    const pg = st.el.querySelector("[data-prog]");
    if (pg) pg.style.width = `${Math.min(100, (t / Math.max(10, (st.o.targetMin ?? 5) * 60)) * 100)}%`;
  }
  requestAnimationFrame(tick);
}

function rebuildOverlay(id) {
  const st = live.get(id); if (!st) return;
  const el = build(st.o); el.className = st.el.className; el.style.opacity = st.el.style.opacity;
  const firstChild = el.firstElementChild; if (firstChild && st.el.firstElementChild?.style.opacity) firstChild.style.opacity = st.el.firstElementChild.style.opacity;
  st.el.replaceWith(el); st.el = el;
}
T.event.listen("ov-live", (e) => { const { id, patch } = e.payload; const st = live.get(id); if (!st) return; Object.assign(st.o, patch); rebuildOverlay(id); });
T.event.listen("agenda-step", (e) => {
  const { dir, id } = e.payload;
  for (const [oid, st] of live) { if (st.o.type !== "agenda" || (id && id !== oid)) continue; const n = (st.o.items || "").split("\n").filter((l) => l.trim()).length; st.o.index = Math.max(0, Math.min(n - 1, (st.o.index ?? 0) + dir)); rebuildOverlay(oid);
    if (st.o.style === "chapter") { st.visible = false; } }
});
const ALERTS = { follow: ["❤️", "#e0245e", "New follower"], sub: ["⭐", "#9146ff", "New subscriber"], donate: ["💰", "#17a34a", "Donation"], raid: ["🚀", "#f59e0b", "Raid incoming"], custom: ["🔔", "#0a84ff", ""] };
T.event.listen("alert", (e) => {
  const { kind, text } = e.payload, host = document.getElementById("area"); if (!host) return;
  const cfgA = cfg.overlays.find((o) => o.type === "alert") ?? { pos: "tc", size: 30, durSec: 5, margin: 70 };
  const [em, col, label] = ALERTS[kind] ?? ALERTS.custom;
  const el = document.createElement("div"); el.className = "ov in bounce alertc"; el.style.cssText = `--c:${col};font-size:${cfgA.size ?? 30}px`;
  el.innerHTML = `<span class="ae">${em}</span><div><small>${esc(label)}</small><b>${esc(text || "")}</b></div>`;
  host.append(el); place(el, { pos: cfgA.pos ?? "tc", margin: cfgA.margin ?? 70 });
  setTimeout(() => { el.classList.remove("in", "bounce"); el.classList.add("out"); }, (cfgA.durSec ?? 5) * 1000); setTimeout(() => el.remove(), (cfgA.durSec ?? 5) * 1000 + 500);
});

// numbered step badges (Alt+N) and on-screen hints (typed in the dock)
let monInfo = { x: 0, y: 0 };
T.event.listen("step-badge", (e) => {
  const { n, x, y } = e.payload, host = document.getElementById("area");
  if (!host) return;
  const b = document.createElement("div");
  b.className = "stepb"; b.textContent = n;
  b.style.left = `${(x - monInfo.x) / dpr - area.x / dpr - 22}px`; b.style.top = `${(y - monInfo.y) / dpr - area.y / dpr - 22}px`;
  host.append(b); setTimeout(() => b.classList.add("gone"), 5000); setTimeout(() => b.remove(), 5600);
});
// live montage: big callouts and a counter strip (both are part of the recorded video)
T.event.listen("live-callout", (e) => {
  const host = document.getElementById("area"); if (!host) return;
  const { text, style = "impact", color = "#ff3b3b", sec = 1.6 } = e.payload ?? {};
  const el = document.createElement("div"); el.className = `lcall ${style}`; el.style.setProperty("--c", color); el.style.setProperty("--sec", `${sec}s`);
  el.innerHTML = `<span data-t="${esc(text)}">${esc(text)}</span>`;
  host.append(el); setTimeout(() => el.remove(), sec * 1000 + 400);
});
T.event.listen("live-counter", (e) => {
  const host = document.getElementById("area"); if (!host) return;
  let box = host.querySelector(".lcount"); if (!box) { box = document.createElement("div"); box.className = "lcount"; host.append(box); }
  const items = e.payload?.items ?? [];
  box.innerHTML = items.map((i) => `<div style="--c:${i.color}"><small>${esc(i.label)}</small><b>${i.value}</b></div>`).join(""); box.hidden = !items.length;
});
T.event.listen("live-reaction", (e) => {
  const host = document.getElementById("area"); if (!host) return;
  const n = e.payload?.count ?? 5;
  for (let i = 0; i < n; i++) setTimeout(() => {
    const r = document.createElement("div"); r.className = "react"; r.textContent = e.payload?.emoji ?? "❤️";
    r.style.left = `${70 + Math.random() * 24}%`; r.style.setProperty("--dx", `${(Math.random() - 0.5) * 160}px`); r.style.setProperty("--d", `${2.4 + Math.random() * 1.4}s`); r.style.fontSize = `${32 + Math.random() * 30}px`;
    host.append(r); setTimeout(() => r.remove(), 4200);
  }, i * 110);
});
T.event.listen("hint", (e) => {
  const host = document.getElementById("area"); if (!host) return;
  const h = document.createElement("div"); h.className = "hintb"; h.textContent = e.payload;
  host.append(h); setTimeout(() => h.classList.add("gone"), 4200); setTimeout(() => h.remove(), 4800);
});

// keystrokes
T.event.listen("fx-reload", async () => {
  try { cfg = { overlays: [], keys: { on: false }, ...(await inv("load_settings")) }; ensureProfiles(cfg); } catch { /* keep */ }
  render();
});

T.event.listen("key-pressed", (e) => {
  const box = document.getElementById("keys");
  if (!box || !cfg.keys?.on) return;
  const el = document.createElement("div");
  el.className = "key"; el.textContent = e.payload;
  box.append(el);
  while (box.children.length > 5) box.firstChild.remove();
  setTimeout(() => el.classList.add("fade"), 1500);
  setTimeout(() => el.remove(), 2000);
});

async function poll() {
  try {
    const st = await inv("rec_status");
    recording = st.recording; baseMs = st.ms; t0 = performance.now();
  } catch { /* closing */ }
  setTimeout(poll, 400);
}

(async () => {
  try { cfg = { overlays: [], keys: { on: false }, ...(await inv("load_settings")) }; ensureProfiles(cfg); } catch { /* defaults */ }
  const r = await inv("fx_get_rect").catch(() => null);
  const mon = await inv("layer_info").catch(() => ({ x: 0, y: 0 }));
  monInfo = mon;
  if (r) area = { x: r.x - mon.x, y: r.y - mon.y, w: r.w, h: r.h };
  else area = { x: 0, y: 0, w: innerWidth * dpr, h: innerHeight * dpr };
  render(); poll(); tick();
})();
