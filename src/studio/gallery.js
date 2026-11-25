// Visual preset galleries for the Studio left panel: animated previews on hover, search, categories.
import { ANIM_IN, ANIM_OUT, ANIM_LOOP, TRANSITIONS, FX_PRESETS, cssFilter, applyTransition } from "./engine.js";

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

// CSS keyframes that imitate each preset in the hover preview (the real result comes from the keyframe engine).
const KF = {
  "zoom-in": "0%{transform:scale(.05)}45%,100%{transform:none}", pop: "0%{transform:scale(.2)}30%{transform:scale(1.15)}50%,100%{transform:none}",
  "spin-in": "0%{transform:rotate(-180deg) scale(.1)}60%,100%{transform:none}", drop: "0%{transform:translateY(-120%)}35%{transform:translateY(6%)}50%,100%{transform:none}",
  rise: "0%{transform:translateY(120%)}45%,100%{transform:none}", bounce: "0%{transform:translateY(-130%)}30%{transform:none}42%{transform:translateY(-20%)}54%{transform:none}62%{transform:translateY(-6%)}70%,100%{transform:none}",
  swing: "0%{transform:rotate(-40deg)}30%{transform:rotate(14deg)}50%{transform:rotate(-6deg)}70%,100%{transform:none}", whip: "0%{transform:translateX(140%)}22%{transform:translateX(-8%)}34%,100%{transform:none}",
  elastic: "0%{transform:scale(.1)}25%{transform:scale(1.25)}40%{transform:scale(.9)}55%{transform:scale(1.06)}70%,100%{transform:none}", "tilt-in": "0%{transform:rotate(-25deg) scale(.6)}40%,100%{transform:none}",
  "zoom-big": "0%{transform:scale(3)}50%,100%{transform:none}", "flick-left": "0%{transform:translateX(-140%) rotate(-20deg)}30%,100%{transform:none}", "flick-right": "0%{transform:translateX(140%) rotate(20deg)}30%,100%{transform:none}",
  "slide-left": "0%{transform:translateX(-140%)}45%,100%{transform:none}", "slide-right": "0%{transform:translateX(140%)}45%,100%{transform:none}", "slide-up": "0%{transform:translateY(140%)}45%,100%{transform:none}", "slide-down": "0%{transform:translateY(-140%)}45%,100%{transform:none}",
  "fade-in": "0%{opacity:0}60%,100%{opacity:1}",
  "zoom-out": "0%,55%{transform:none}100%{transform:scale(.05)}", "spin-out": "0%,55%{transform:none}100%{transform:rotate(180deg) scale(.1)}", shrink: "0%,55%{transform:none}100%{transform:scale(.3)}",
  "out-left": "0%,55%{transform:none}100%{transform:translateX(-140%)}", "out-right": "0%,55%{transform:none}100%{transform:translateX(140%)}", "out-up": "0%,55%{transform:none}100%{transform:translateY(-140%)}", "out-down": "0%,55%{transform:none}100%{transform:translateY(140%)}",
  "tilt-out": "0%,55%{transform:none}100%{transform:rotate(25deg) scale(.6)}", "zoom-huge": "0%,55%{transform:none}100%{transform:scale(3)}", "flick-out-left": "0%,60%{transform:none}100%{transform:translateX(-140%) rotate(-20deg)}", "flick-out-right": "0%,60%{transform:none}100%{transform:translateX(140%) rotate(20deg)}",
  "fade-out": "0%,40%{opacity:1}100%{opacity:0}",
  "ken-in": "0%{transform:scale(1)}100%{transform:scale(1.5)}", "ken-out": "0%{transform:scale(1.5)}100%{transform:scale(1)}", "pan-left": "0%{transform:scale(1.4) translateX(14%)}100%{transform:scale(1.4) translateX(-14%)}", "pan-right": "0%{transform:scale(1.4) translateX(-14%)}100%{transform:scale(1.4) translateX(14%)}",
  "pan-up": "0%{transform:scale(1.4) translateY(14%)}100%{transform:scale(1.4) translateY(-14%)}", "pan-down": "0%{transform:scale(1.4) translateY(-14%)}100%{transform:scale(1.4) translateY(14%)}",
  pulse: "0%,100%{transform:scale(1)}50%{transform:scale(1.18)}", float: "0%,100%{transform:translateY(0)}50%{transform:translateY(-16%)}", sway: "0%,100%{transform:rotate(-6deg)}50%{transform:rotate(6deg)}",
  shake: "0%,100%{transform:translateX(0)}25%{transform:translateX(-6%)}75%{transform:translateX(6%)}", heartbeat: "0%,100%{transform:scale(1)}15%{transform:scale(1.25)}30%{transform:scale(1)}45%{transform:scale(1.2)}", spin: "0%{transform:rotate(0)}100%{transform:rotate(360deg)}",
};
let styled = false;
function ensureStyle() {
  if (styled) return; styled = true;
  const st = document.createElement("style");
  st.textContent = Object.entries(KF).map(([k, v]) => `@keyframes gk-${k}{${v}}`).join("\n");
  document.head.append(st);
}

const IN_EXTRA = { "slide-left": "Slide from left", "slide-right": "Slide from right", "slide-up": "Slide from bottom", "slide-down": "Slide from top", "fade-in": "Fade in" };
const OUT_EXTRA = { "fade-out": "Fade out" };

const card = (key, label, anim, sub = "") => `<button class="gcard" data-g="${esc(key)}" title="${esc(label)}"><div class="gprev"><i class="gbox" style="--a:gk-${anim}"></i></div><span>${esc(label)}</span>${sub ? `<small>${esc(sub)}</small>` : ""}</button>`;
const section = (t, body, sub = "") => `<div class="ggrp">${esc(t)}${sub ? ` <em>${esc(sub)}</em>` : ""}</div><div class="ggrid">${body}</div>`;

export function animGalleryHtml(q = "") {
  ensureStyle();
  const f = (label) => !q || label.toLowerCase().includes(q.toLowerCase());
  const mk = (obj, pre, extra = {}) => Object.entries({ ...extra, ...obj }).filter(([, l]) => f(l)).map(([k, l]) => card(`${pre}:${k}`, l, k)).join("");
  const parts = [
    ["Entrance", mk(ANIM_IN, "in", IN_EXTRA), "how it appears"],
    ["Exit", mk(ANIM_OUT, "out", OUT_EXTRA), "how it leaves"],
    ["Motion loops", mk(Object.fromEntries(Object.entries(ANIM_LOOP).filter(([k]) => k !== "none")), "loop"), "runs the whole clip"],
    ["Transitions", Object.entries(TRANSITIONS).filter(([, l]) => f(l)).map(([k, l]) => card(`tr:${k}`, l, { dip: "fade-out", pushL: "out-left", pushR: "out-right", pushU: "out-up", pushD: "out-down", zoom: "zoom-huge", spin: "spin-out", whip: "flick-out-left", shrink: "shrink" }[k])).join(""), "between this clip and the one before"],
  ];
  const html = parts.filter(([, b]) => b).map(([t, b, s]) => section(t, b, s)).join("");
  return `<input class="in gsearch" id="gq" placeholder="Search animations…" value="${esc(q)}">${html || '<div class="mut" style="padding:12px">Nothing matches.</div>'}
    <div class="row gap" style="margin-top:14px"><button class="btn sm" data-gx="clear-in">Clear entrance</button><button class="btn sm" data-gx="clear-out">Clear exit</button><button class="btn sm" data-gx="clear-loop">Clear loop</button><button class="btn sm" data-gx="clear-tr">Clear all</button></div>
    <div class="hint" style="margin-top:10px">Select a clip, then click a card. Hover a card to preview the motion.</div>`;
}

export function bindAnimGallery(root, { sel, commit, toast, project, rerender }) {
  const need = () => { const c = sel(); if (!c) toast("Select a clip on the timeline first"); return c; };
  root.querySelectorAll("[data-g]").forEach((b) => (b.onclick = () => {
    const c = need(); if (!c) return; const [t, k] = b.dataset.g.split(":");
    if (t === "in") commit(() => (c.animIn = k)); else if (t === "out") { commit(() => { if (k === "fade-out") c.fadeOut = 0.6; else c.animOut = k; }); }
    else if (t === "loop") commit(() => (c.animLoop = k));
    else if (t === "tr") { const p = project(); let ok = false; commit(() => { ok = applyTransition(p, c, k); }); if (!ok) toast("Place this clip right after another clip on the same track first"); }
  }));
  root.querySelectorAll("[data-g]").forEach((b) => { if (b.dataset.g === "in:fade-in") b.onclick = () => { const c = need(); if (c) commit(() => (c.fadeIn = 0.6)); }; });
  root.querySelectorAll("[data-gx]").forEach((b) => (b.onclick = () => { const c = need(); if (!c) return; const k = b.dataset.gx; commit(() => { if (k === "clear-in" || k === "clear-tr") { c.animIn = "none"; c.fadeIn = 0; } if (k === "clear-out" || k === "clear-tr") { c.animOut = "none"; c.fadeOut = 0; } if (k === "clear-loop" || k === "clear-tr") c.animLoop = "none"; }); }));
  const q = root.querySelector("#gq"); if (q) q.oninput = () => rerender(q.value, q.selectionStart);
}

// ---------------------------------------------------------------- looks (colour presets)
const SAMPLE = "linear-gradient(135deg,#ff7a59 0%,#ffd166 28%,#06d6a0 52%,#118ab2 76%,#6a4c93 100%)";
export function looksGalleryHtml(q = "", active = "") {
  const items = Object.entries(FX_PRESETS).filter(([, [n]]) => !q || n.toLowerCase().includes(q.toLowerCase()));
  return `<input class="in gsearch" id="gq" placeholder="Search looks…" value="${esc(q)}">
    <div class="ggrid two">${items.map(([k, [n, fx]]) => `<button class="gcard look ${active === k ? "on" : ""}" data-look="${k}" title="${esc(n)}"><div class="gprev lk"><div class="lkimg" style="background:${SAMPLE};filter:${cssFilter(fx, 0.3)}"></div>${fx.vignette ? `<div class="lkv" style="opacity:${fx.vignette / 100}"></div>` : ""}${fx.grain ? `<div class="lkg" style="opacity:${Math.min(0.5, fx.grain / 60)}"></div>` : ""}</div><span>${esc(n)}</span></button>`).join("")}</div>
    <div class="hint" style="margin-top:10px">Select a clip, then click a look. Fine-tune brightness, contrast, blur and more in the clip's Colour tab.</div>`;
}
export function bindLooks(root, { sel, commit, toast, rerender }) {
  root.querySelectorAll("[data-look]").forEach((b) => (b.onclick = () => {
    const c = sel(); if (!c || !["video", "image"].includes(c.kind)) return toast("Select a video or image clip first");
    commit(() => { const ch = { chromaOn: c.fx.chromaOn, chromaColor: c.fx.chromaColor, chromaSim: c.fx.chromaSim, chromaBlend: c.fx.chromaBlend }; c.fx = { ...FX_PRESETS[b.dataset.look][1], ...ch }; });
  }));
  const q = root.querySelector("#gq"); if (q) q.oninput = () => rerender(q.value, q.selectionStart);
}

// ---------------------------------------------------------------- text templates
export const TEXT_CATS = {
  Titles: ["Title", "Subtitle", "Big headline", "Chapter title", "Outro", "Quote", "Handwritten"],
  "Lower thirds": ["Lower third", "Social handle", "Breaking news", "Section label"],
  Callouts: ["Callout", "Step badge", "Price tag", "Countdown 3-2-1", "Subscribe reminder"],
  Captions: ["Caption", "Typewriter note", "Watermark"],
  Fun: ["Neon sign"],
};
export function textGalleryHtml(presets, q = "", cat = "All") {
  const catOf = (n) => Object.entries(TEXT_CATS).find(([, l]) => l.includes(n))?.[0] ?? "Titles";
  const list = presets.map(([n, p], i) => ({ n, p, i, c: catOf(n) })).filter((x) => (cat === "All" || x.c === cat) && (!q || x.n.toLowerCase().includes(q.toLowerCase())));
  const chips = ["All", ...Object.keys(TEXT_CATS)].map((c) => `<button class="chip ${c === cat ? "on" : ""}" data-tcat="${c}">${c}</button>`).join("");
  return `<input class="in gsearch" id="gq" placeholder="Search text styles…" value="${esc(q)}"><div class="chips">${chips}</div>
    <div class="ggrid two">${list.map(({ n, p, i }) => {
      const first = String(p.text ?? n).split("\n")[0]; const size = Math.max(11, Math.min(26, (p.size ?? 60) / 6));
      const fam = p.font ? `font-family:'${p.font}',sans-serif;` : "";
      return `<button class="gcard tcard" data-tp="${i}" title="${esc(n)}"><div class="gprev tp"><span style="${fam}font-size:${size}px;font-weight:${p.bold === false ? 400 : 800};color:${p.color ?? "#fff"};${p.bg ? `background:${p.bg};padding:2px 8px;border-radius:3px;` : "text-shadow:0 1px 4px #000a;"}${p.opacity ? `opacity:${p.opacity};` : ""}">${esc(first)}</span></div><span>${esc(n)}</span>${p.animIn || p.animLoop ? `<small>${[p.animIn, p.animLoop].filter(Boolean).join(" + ")}</small>` : ""}</button>`;
    }).join("") || '<div class="mut" style="padding:12px">Nothing matches.</div>'}</div>`;
}
export function bindTextGallery(root, { presets, add, rerender, state }) {
  root.querySelectorAll("[data-tp]").forEach((b) => (b.onclick = () => add(presets[+b.dataset.tp][1])));
  root.querySelectorAll("[data-tcat]").forEach((b) => (b.onclick = () => { state.cat = b.dataset.tcat; rerender(state.q ?? "", 0); }));
  const q = root.querySelector("#gq"); if (q) q.oninput = () => { state.q = q.value; rerender(q.value, q.selectionStart); };
}
