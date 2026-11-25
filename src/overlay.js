// Full-screen selection layer drawn over the real desktop: hover a window to pick it, drag to draw a region,
// adjust with handles, and (while recording) show a click-through frame around what is being captured.
const T = window.__TAURI__;
const inv = (c, a) => T.core.invoke(c, a);
const emit = (payload) => T.event.emit("overlay-result", payload);
const $ = (id) => document.getElementById(id);
const sel = $("sel"), badge = $("badge"), hint = $("hint"), cx = $("cx"), cy = $("cy"), count = $("count");

const dpr = window.devicePixelRatio || 1;
let mon = { x: 0, y: 0, width: innerWidth * dpr, height: innerHeight * dpr };
let mode = "idle";                 // idle | pick-window | pick-region | armed-region | armed-window | recording | countdown
let region = null;                 // css px, relative to this overlay: {x,y,w,h}
let windows = [];                  // absolute physical px, front-most first
let hover = null;
let drag = null;

const toPhys = (r) => ({ x: Math.round(r.x * dpr), y: Math.round(r.y * dpr), w: Math.round(r.w * dpr), h: Math.round(r.h * dpr) });
const fromPhys = (r) => ({ x: r.x / dpr, y: r.y / dpr, w: r.w / dpr, h: r.h / dpr });
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));

function frame(r, cls = "") {
  sel.className = cls;
  Object.assign(sel.style, { display: "block", left: `${r.x}px`, top: `${r.y}px`, width: `${r.w}px`, height: `${r.h}px` });
}
function setBadge(r, text, sub = "") {
  badge.style.display = "block";
  badge.innerHTML = `${text}${sub ? `<small>${sub}</small>` : ""}`;
  const top = r.y > 44 ? r.y - 40 : r.y + 8;
  badge.style.left = `${clamp(r.x, 8, innerWidth - 220)}px`; badge.style.top = `${top}px`;
}
function showHint(html) { hint.style.display = html ? "block" : "none"; hint.innerHTML = html ?? ""; }
function reset() {
  sel.style.display = "none"; badge.style.display = "none"; cx.style.display = cy.style.display = "none"; count.style.display = "none";
  document.body.className = ""; showHint(null); hover = null; drag = null;
}

// ------------------------------------------------------------ window picking
function windowAt(e) {
  const ax = mon.x + e.clientX * dpr, ay = mon.y + e.clientY * dpr;
  return windows.find((w) => ax >= w.x && ax < w.x + w.width && ay >= w.y && ay < w.y + w.height) ?? null;
}
const winCss = (w) => ({ x: (w.x - mon.x) / dpr, y: (w.y - mon.y) / dpr, w: w.width / dpr, h: w.height / dpr });

// ------------------------------------------------------------ region adjusting
function drawRegion(final = false) {
  frame(region, "armed");
  const p = toPhys(region);
  setBadge(region, `${p.w} × ${p.h}`, `${p.x}, ${p.y}`);
  emit({ type: "region", region: p, final });
}
function normalise(r) {
  r.w = Math.max(24, r.w); r.h = Math.max(24, r.h);
  r.x = clamp(r.x, 0, innerWidth - r.w); r.y = clamp(r.y, 0, innerHeight - r.h);
  return r;
}

addEventListener("mousemove", (e) => {
  if (mode === "pick-window") {
    const w = windowAt(e);
    hover = w;
    if (w) { frame(winCss(w), "win"); setBadge(winCss(w), w.title.slice(0, 48), `${w.width} × ${w.height}`); } else { sel.style.display = "none"; badge.style.display = "none"; }
  } else if (mode === "pick-region") {
    cx.style.display = cy.style.display = "block"; cx.style.top = `${e.clientY}px`; cy.style.left = `${e.clientX}px`;
    if (drag) {
      region = { x: Math.min(drag.x, e.clientX), y: Math.min(drag.y, e.clientY), w: Math.abs(e.clientX - drag.x), h: Math.abs(e.clientY - drag.y) };
      frame(region); const p = toPhys(region); setBadge(region, `${p.w} × ${p.h}`);
    } else { badge.style.display = "block"; badge.textContent = `${Math.round(e.clientX * dpr)}, ${Math.round(e.clientY * dpr)}`; badge.style.left = `${e.clientX + 16}px`; badge.style.top = `${e.clientY + 16}px`; }
  } else if (mode === "armed-region" && drag) {
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y, o = drag.orig;
    if (drag.h === "move") { region = { ...o, x: clamp(o.x + dx, 0, innerWidth - o.w), y: clamp(o.y + dy, 0, innerHeight - o.h) }; }
    else {
      let x0 = o.x, y0 = o.y, x1 = o.x + o.w, y1 = o.y + o.h;
      if (drag.h.includes("w")) x0 = clamp(o.x + dx, 0, x1 - 24); if (drag.h.includes("e")) x1 = clamp(o.x + o.w + dx, x0 + 24, innerWidth);
      if (drag.h.includes("n")) y0 = clamp(o.y + dy, 0, y1 - 24); if (drag.h.includes("s")) y1 = clamp(o.y + o.h + dy, y0 + 24, innerHeight);
      region = { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
    }
    drawRegion(false);
  }
});

addEventListener("mousedown", (e) => {
  if (e.button === 2) return emit({ type: "cancel" });
  if (mode === "pick-window" && hover) {
    const w = hover;
    emit({ type: "window", win: { id: w.id, title: w.title, app: w.app, x: w.x, y: w.y, w: w.width, h: w.height } });
  } else if (mode === "pick-region") {
    drag = { x: e.clientX, y: e.clientY };
  } else if (mode === "armed-region") {
    const h = e.target.dataset?.h;
    if (h) drag = { x: e.clientX, y: e.clientY, h, orig: { ...region } };
    else if (e.target === sel) drag = { x: e.clientX, y: e.clientY, h: "move", orig: { ...region } };
    else { // click outside the frame starts a fresh selection
      mode = "pick-region"; document.body.className = "pickreg"; sel.className = ""; drag = { x: e.clientX, y: e.clientY };
    }
  }
});

addEventListener("mouseup", () => {
  if (!drag) return;
  if (mode === "pick-region") {
    drag = null;
    if (region && region.w > 12 && region.h > 12) { mode = "armed-region"; cx.style.display = cy.style.display = "none"; document.body.className = ""; normalise(region); drawRegion(true); showHint("Adjust the frame · <kbd>Enter</kbd> start recording · <kbd>Esc</kbd> done"); }
    else { sel.style.display = "none"; region = null; }
  } else if (mode === "armed-region") { drag = null; drawRegion(true); }
});

addEventListener("keydown", (e) => {
  if (e.key === "Escape") return emit({ type: "cancel" });
  if (mode === "armed-region" && region) {
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); return emit({ type: "confirm" }); }
    const step = (e.shiftKey ? 10 : 1) / dpr * dpr; // one physical pixel (css = physical / dpr)
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (d) {
      e.preventDefault();
      const s = (e.shiftKey ? 10 : 1) / dpr;
      if (e.ctrlKey) { region.w = Math.max(24, region.w + d[0] * s); region.h = Math.max(24, region.h + d[1] * s); } else { region.x += d[0] * s; region.y += d[1] * s; }
      normalise(region); drawRegion(true);
    }
  }
});

// ------------------------------------------------------------ commands from the dock
T.event.listen("overlay-cmd", async (ev) => {
  const c = ev.payload;
  if (c.cmd === "hide") { mode = "idle"; reset(); }
  else if (c.cmd === "pick-window") {
    reset(); mode = "pick-window"; document.body.className = "pickwin dim";
    try { windows = await inv("list_windows"); } catch { windows = []; }
    showHint("Click the window you want to record · <kbd>Esc</kbd> cancel");
  } else if (c.cmd === "pick-region") {
    reset(); mode = "pick-region"; region = null; document.body.className = "pickreg dim";
    showHint("Drag to select the area to record · <kbd>Esc</kbd> cancel");
  } else if (c.cmd === "arm-region") {
    reset(); mode = "armed-region"; region = normalise(fromPhys(c.region)); drawRegion(false);
    showHint("Adjust the frame · <kbd>Enter</kbd> start recording · <kbd>Esc</kbd> done");
  } else if (c.cmd === "arm-window") {
    reset(); mode = "armed-window"; const r = winCss({ x: c.rect.x, y: c.rect.y, width: c.rect.w, height: c.rect.h });
    frame(r, "armedwin"); setBadge(r, c.title ?? "Window", `${c.rect.w} × ${c.rect.h}`);
    showHint(null); await inv("overlay_passthrough", { on: true });
  } else if (c.cmd === "recording") {
    mode = "recording"; reset(); await inv("overlay_passthrough", { on: true });
    if (c.rect) frame(fromPhysAbs(c.rect), "rec");
  } else if (c.cmd === "countdown") {
    mode = "countdown"; count.style.display = c.n > 0 ? "grid" : "none"; count.textContent = c.n; document.body.className = "";
  }
});
const fromPhysAbs = (r) => ({ x: (r.x - mon.x) / dpr, y: (r.y - mon.y) / dpr, w: r.w / dpr, h: r.h / dpr });

(async () => { try { mon = await inv("layer_info"); } catch { /* keep window size */ } emit({ type: "ready" }); })();
