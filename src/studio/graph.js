// Keyframe graph editor: an SVG curve view of one animated property. Curves stay piecewise-linear (that is what the FFmpeg
// export understands), so easing presets simply resample a segment into small linear steps.
import { effectiveKeys, kv } from "./engine.js";

export const GRAPH_PROPS = [["x", "Pos X"], ["y", "Pos Y"], ["scale", "Scale"], ["rotation", "Rot"], ["opacity", "Opacity"], ["speed", "Speed"]];
const W = 300, H = 150, PX = 26, PY = 12;

const bounceOut = (u) => { const n = 7.5625, d = 2.75; if (u < 1 / d) return n * u * u; if (u < 2 / d) return n * (u -= 1.5 / d) * u + 0.75; if (u < 2.5 / d) return n * (u -= 2.25 / d) * u + 0.9375; return n * (u -= 2.625 / d) * u + 0.984375; };
export const EASINGS = {
  linear: ["Linear", (u) => u],
  in: ["Ease in", (u) => u * u * u],
  out: ["Ease out", (u) => 1 - (1 - u) ** 3],
  inout: ["Ease in-out", (u) => (u < 0.5 ? 4 * u * u * u : 1 - (-2 * u + 2) ** 3 / 2)],
  back: ["Overshoot", (u) => 1 + 2.70158 * (u - 1) ** 3 + 1.70158 * (u - 1) ** 2],
  bounce: ["Bounce", bounceOut],
  hold: ["Hold (step)", (u) => (u < 0.999 ? 0 : 1)],
};

/** Replace the segment between keys i and i+1 with an eased run of linear sub-keys. */
export function easeSegment(keys, i, name, steps = 10) {
  const f = EASINGS[name]?.[1]; if (!f || i < 0 || i >= keys.length - 1) return keys;
  const a = keys[i], b = keys[i + 1], mid = [];
  for (let s = 1; s < steps; s++) { const u = s / steps; mid.push({ t: +(a.t + (b.t - a.t) * u).toFixed(4), v: +(a.v + (b.v - a.v) * f(u)).toFixed(5) }); }
  if (name === "hold") return [...keys.slice(0, i + 1), { t: +(b.t - 0.001).toFixed(4), v: a.v }, ...keys.slice(i + 1)];
  return [...keys.slice(0, i + 1), ...mid, ...keys.slice(i + 1)];
}

export function graphHtml(c, prop, sel, baked) {
  const keys = (c.keys?.[prop] ?? []).slice().sort((p, q) => p.t - q.t);
  const eff = effectiveKeys(c)[prop] ?? [];
  const show = keys.length ? keys : eff;
  const vals = show.map((k) => k.v).concat([c[prop]]);
  let lo = Math.min(...vals), hi = Math.max(...vals); if (hi - lo < 0.2) { const m = (hi + lo) / 2; lo = m - 0.1; hi = m + 0.1; }
  const pad = (hi - lo) * 0.12; lo -= pad; hi += pad;
  const X = (t) => PX + (t / Math.max(0.1, c.dur)) * (W - PX - 6), Y = (v) => PY + (1 - (v - lo) / (hi - lo)) * (H - PY * 2);
  const pts = []; const N = 90;
  for (let i = 0; i <= N; i++) { const t = (i / N) * c.dur; pts.push(`${X(t).toFixed(1)},${Y(kv(show, t, c[prop])).toFixed(1)}`); }
  const grid = [0, 0.25, 0.5, 0.75, 1].map((f) => { const v = lo + (hi - lo) * f; return `<line x1="${PX}" x2="${W - 6}" y1="${Y(v)}" y2="${Y(v)}" class="gg"/><text x="2" y="${Y(v) + 3}" class="gt">${+v.toFixed(2)}</text>`; }).join("");
  const dots = keys.map((k, i) => `<circle cx="${X(k.t)}" cy="${Y(k.v)}" r="${i === sel ? 6 : 4.5}" class="gd ${i === sel ? "on" : ""}" data-gi="${i}"/>`).join("");
  return `<div class="graph" data-gprop="${prop}">
    <div class="gtabs">${GRAPH_PROPS.map(([k, n]) => `<button data-gp="${k}" class="${k === prop ? "on" : ""}">${n}${(c.keys?.[k]?.length ?? 0) ? ` <i>${c.keys[k].length}</i>` : ""}</button>`).join("")}</div>
    <svg viewBox="0 0 ${W} ${H}" class="gsvg" data-gsvg="1">${grid}
      <polyline points="${pts.join(" ")}" class="gl ${keys.length ? "" : "ghost"}"/>
      <line class="gph" x1="0" x2="0" y1="${PY}" y2="${H - PY}"/>${dots}</svg>
    <div class="gbar">${Object.entries(EASINGS).map(([k, [n]]) => `<button class="btn sm" data-ease="${k}">${n}</button>`).join("")}</div>
    <div class="mut" style="font-size:11px;margin:4px 0">${keys.length ? "Drag points · double-click the graph to add one · Alt-click or right-click a point to delete · pick a point then an easing to shape the segment after it." : "No keyframes on this property yet — the faint line is the preset animation. "} ${!keys.length && eff.length ? `<button class="btn sm" data-bake="1">Bake animation into keyframes</button>` : ""}</div>
    <script type="application/json" class="gmeta">${JSON.stringify({ lo, hi })}</script></div>`;
}

/** Wire the graph. api: { c, getProp, setProp, getSel, setSel, commit, begin, live, rerender, now } */
export function mountGraph(root, a) {
  const g = root.querySelector(".graph"); if (!g) return;
  const c = a.c, prop = g.dataset.gprop, svg = g.querySelector("svg");
  const meta = JSON.parse(g.querySelector(".gmeta").textContent), { lo, hi } = meta;
  const keysOf = () => ((c.keys ??= { x: [], y: [], scale: [], rotation: [], opacity: [] })[prop] ??= []);
  const toT = (px) => Math.min(c.dur, Math.max(0, ((px - PX) / (W - PX - 6)) * c.dur));
  const toV = (py) => lo + (1 - (py - PY) / (H - PY * 2)) * (hi - lo);
  const pos = (e) => { const r = svg.getBoundingClientRect(); return [((e.clientX - r.left) / r.width) * W, ((e.clientY - r.top) / r.height) * H]; };
  const ph = g.querySelector(".gph"); const t = Math.min(c.dur, Math.max(0, a.now() - c.start)); const px = PX + (t / Math.max(0.1, c.dur)) * (W - PX - 6); ph.setAttribute("x1", px); ph.setAttribute("x2", px);

  g.querySelectorAll("[data-gp]").forEach((b) => (b.onclick = () => { a.setProp(b.dataset.gp); a.setSel(-1); a.rerender(); }));
  g.querySelector("[data-bake]")?.addEventListener("click", () => a.commit(() => { const e = effectiveKeys(c); c.keys = { ...(c.keys ?? {}), x: e.x, y: e.y, scale: e.scale, rotation: e.rotation }; c.animIn = "none"; c.animOut = "none"; c.animLoop = "none"; }));
  g.querySelectorAll("[data-ease]").forEach((b) => (b.onclick = () => a.commit(() => {
    const arr = keysOf().sort((p, q) => p.t - q.t); if (arr.length < 2) return;
    const sel = a.getSel(); const segs = sel >= 0 && sel < arr.length - 1 ? [sel] : arr.map((_, i) => i).slice(0, -1).reverse();
    let out = arr; for (const i of segs) out = easeSegment(out, i, b.dataset.ease);
    c.keys[prop] = out;
  })));
  svg.ondblclick = (e) => { if (e.target.dataset.gi) return; const [x, y] = pos(e); a.commit(() => { const arr = keysOf(); const tt = +toT(x).toFixed(3); if (!arr.length) { arr.push({ t: 0, v: c[prop] }); } arr.push({ t: tt, v: +toV(y).toFixed(4) }); arr.sort((p, q) => p.t - q.t); }); };
  g.querySelectorAll("[data-gi]").forEach((d) => {
    const i = +d.dataset.gi;
    d.oncontextmenu = (e) => { e.preventDefault(); a.commit(() => { keysOf().sort((p, q) => p.t - q.t).splice(i, 1); }); a.setSel(-1); };
    d.onpointerdown = (e) => {
      e.preventDefault();
      if (e.altKey) { a.commit(() => { keysOf().sort((p, q) => p.t - q.t).splice(i, 1); }); a.setSel(-1); return; }
      a.begin(); const arr = keysOf().sort((p, q) => p.t - q.t); const k = arr[i]; a.setSel(i);
      d.setPointerCapture(e.pointerId); let moved = false;
      d.onpointermove = (m) => {
        moved = true; const [x, y] = pos(m);
        const tmin = i > 0 ? arr[i - 1].t + 0.01 : 0, tmax = i < arr.length - 1 ? arr[i + 1].t - 0.01 : c.dur;
        k.t = +Math.min(tmax, Math.max(tmin, toT(x))).toFixed(3); k.v = +toV(y).toFixed(4);
        d.setAttribute("cx", PX + (k.t / Math.max(0.1, c.dur)) * (W - PX - 6)); d.setAttribute("cy", PY + (1 - (k.v - lo) / (hi - lo)) * (H - PY * 2));
        a.live();
      };
      d.onpointerup = () => { d.onpointermove = null; a.rerender(); if (moved) a.live(true); };
    };
  });
}
