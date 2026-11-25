// Overlay designer: live preview + tabs for content, style (themes + full customisation), layout, animation, schedule.
import { build } from "./overlay-render.js";
import { THEMES, FONTS, IDLES, ENTRANCES, EXITS, tokens } from "./themes.js";
import { SCHEDULES } from "./overlays.js";
import { icon as ic } from "./icons.js";

const esc = (v) => String(v ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const TABS = [["content", "Content", "edit"], ["style", "Style", "sparkles"], ["layout", "Layout", "move"], ["effects", "Effects", "wand"], ["animate", "Animate", "play"], ["schedule", "When", "clock"]];
const POS = ["tl", "tc", "tr", "ml", "mc", "mr", "bl", "bc", "br"];
const NO_STYLE = ["progress", "frame", "alert", "logo", "sticker", "text"]; // types without a card surface

const row = (l, c, h = "") => `<div class="df"><label>${l}${h ? `<small>${h}</small>` : ""}</label>${c}</div>`;
const rng = (key, min, max, step, val, unit = "", scope = "d") => `<input type="range" min="${min}" max="${max}" step="${step}" value="${val}" data-${scope}="${key}"><span class="val" data-u="${unit}">${val}${unit}</span>`;
const col = (key, val, scope = "d") => `<input type="color" value="${/^#[0-9a-f]{6}$/i.test(val) ? val : "#ffffff"}" data-${scope}="${key}">`;
const selOpts = (key, opts, cur, scope = "d") => `<select data-${scope}="${key}">${Object.entries(opts).map(([k, n]) => `<option value="${k}" ${cur === k ? "selected" : ""}>${n}</option>`).join("")}</select>`;

export function designerHtml(o, tab, contentHtml, saved = []) {
  const hasCard = !NO_STYLE.includes(o.type);
  const t = tokens(o) ?? {};
  const d = o.design ?? {};
  let body = "";
  if (tab === "content") body = `<div class="dform">${contentHtml}</div><div class="dgrp">Variables <span class="mut">from your profile — click to insert into the field you are editing</span></div><div class="vchips">${["channel", "name", "handle", "tagline", "website", "youtube", "twitch", "tiktok", "instagram", "discord", "year"].map((v) => `<button class="chip" data-var="${v}">{${v}}</button>`).join("")}</div>`;
  else if (tab === "style") {
    body = !hasCard ? `<div class="hint">This element has no card to style. Use Content for colours and Layout / Animate for placement and motion.</div>` : `
      ${saved.length ? `<div class="dgrp">My designs</div><div class="themes">${saved.map((sd, i) => `<button class="dtheme" data-mydesign="${i}" title="${esc(sd.name)}"><div class="dtp" data-tpm="${i}"></div><span>${esc(sd.name)}</span><i class="dx" data-delmy="${i}" title="Delete">×</i></button>`).join("")}</div>` : ""}
      <div class="dgrp">Themes <span class="mut">click to apply · then fine-tune below</span></div>
      <div class="themes">${Object.entries(THEMES).map(([k, th]) => `<button class="dtheme ${d.theme === k ? "on" : ""}" data-theme="${k}" title="${th.name}"><div class="dtp" data-tp="${k}"></div><span>${th.name}</span></button>`).join("")}</div>
      <div class="dgrp">Colours</div><div class="dform">
      ${row("Background", `${col("bg", t.bg ?? "#12131a")}${rng("bgA", 0, 1, 0.02, t.bgA ?? 0.9, "")}`, "colour and opacity")}
      ${row("Gradient", `<input type="checkbox" data-dchk="grad" ${t.bg2 ? "checked" : ""}>${t.bg2 ? `${col("bg2", t.bg2)}${rng("angle", 0, 360, 5, t.angle ?? 135, "°")}` : ""}`)}
      ${row("Text colour", col("fg", t.fg ?? "#ffffff"))}${row("Accent colour", col("accent", t.accent ?? "#ff5a36"))}</div>
      <div class="dgrp">Shape & surface</div><div class="dform">
      ${row("Shape", selOpts("shape", { "": "Rounded", pill: "Pill", notch: "Notched", angled: "Angled", sharp: "Square" }, d.shape ?? t.shape ?? ""))}${row("Corner radius", rng("rad", 0, 60, 1, t.rad ?? 12, "px"))}
      ${row("Border", `${rng("bw", 0, 10, 1, t.bw ?? 0, "px")}${col("bc", /^#/.test(t.bc ?? "") ? t.bc : "#ffffff")}`)}
      ${row("Shadow", selOpts("shadow", { none: "None", sm: "Soft", md: "Medium", lg: "Large", hard: "Hard (offset)", neon: "Neon glow", glow: "Glow" }, t.shadow ?? "md"))}
      ${row("Glass blur", rng("blur", 0, 40, 1, t.blur ?? 0, "px"), "backdrop blur")}${row("Size", rng("scale", 0.5, 2.5, 0.05, t.scale ?? 1, "×"))}</div>
      <div class="dgrp">Typography</div><div class="dform">
      ${row("Font", `<select data-d="font">${FONTS.map((f) => `<option ${((t.font ?? "Segoe UI") === f) ? "selected" : ""}>${f}</option>`).join("")}</select>`)}
      ${row("Weight", selOpts("wt", { 400: "Regular", 500: "Medium", 600: "Semi-bold", 700: "Bold", 800: "Extra bold", 900: "Black" }, String(t.wt ?? 700)))}
      ${row("Letter spacing", rng("ls", -1, 8, 0.5, t.ls ?? 0, "px"))}${row("UPPERCASE", `<input type="checkbox" data-dchk="uc" ${t.uc ? "checked" : ""}>`)}</div>
      <div class="row gap" style="margin-top:10px"><button class="btn sm" data-dact="reset">Reset to theme</button><button class="btn sm" data-dact="brand">Use my brand colours</button><button class="btn sm" data-dact="savedesign">★ Save as my design</button></div>`;
  } else if (tab === "effects") {
    body = !hasCard ? `<div class="hint">Effects apply to overlays that have a card or text surface.</div>` : `
      <div class="dgrp">Text</div><div class="dform">
      ${row("Outline", `${rng("ow", 0, 8, 0.5, t.ow ?? 0, "px")}${col("oc", t.oc ?? "#000000")}`)}
      ${row("Text shadow", selOpts("tsh", { "": "None", soft: "Soft", hard: "Hard", glow: "Glow", neon: "Neon", long: "Long shadow" }, t.tsh ?? ""))}
      ${row("Gradient text", `<input type="checkbox" data-dchk="tg" ${t.tg1 ? "checked" : ""}>${t.tg1 ? `${col("tg1", t.tg1)}${col("tg2", t.tg2 ?? t.accent)}${rng("tga", 0, 360, 15, t.tga ?? 90, "°")}` : ""}`)}</div>
      <div class="dgrp">Surface</div><div class="dform">
      ${row("Glow", `${rng("glr", 0, 60, 1, t.glr ?? 0, "px")}${col("glc", t.glc ?? t.accent ?? "#ff5a36")}`, "outer light")}
      ${row("Border style", selOpts("bsty", { solid: "Solid", dashed: "Dashed", dotted: "Dotted", double: "Double", groove: "Groove" }, t.bsty ?? "solid"))}
      ${row("Animated border", selOpts("bani", { none: "None", rainbow: "Rainbow spin", accent: "Accent sweep", pulse: "Pulse" }, t.bani ?? "none"), "needs a border ≥ 3 px")}
      ${row("Pattern", selOpts("pat", { "": "None", dots: "Dots", stripes: "Stripes", grid: "Grid", scan: "Scanlines" }, t.pat ?? ""))}
      ${row("Padding", rng("pad", 0.4, 2, 0.05, t.pad ?? 1, "×"))}</div>
      <div class="dgrp">Shape &amp; transform</div><div class="dform">
      ${row("Cut-out shape", selOpts("clip", { "": "None", circle: "Circle / oval", hexagon: "Hexagon", diamond: "Diamond", arrow: "Arrow", ticket: "Ticket", para: "Parallelogram" }, t.clip ?? ""), "clips the whole card")}
      ${row("Rotate", rng("rot", -45, 45, 1, t.rot ?? 0, "°"))}${row("Skew", rng("skx", -30, 30, 1, t.skx ?? 0, "°"))}${row("3D tilt", rng("tilt", -50, 50, 1, t.tilt ?? 0, "°"), "idle loops replace skew / tilt")}</div>
      <div class="dgrp">Colour grade</div><div class="dform">
      ${row("Hue shift", rng("fhue", -180, 180, 5, t.fhue ?? 0, "°"))}${row("Saturation", rng("fsat", 0, 250, 5, t.fsat ?? 100, "%"))}${row("Brightness", rng("fbr", 40, 200, 5, t.fbr ?? 100, "%"))}</div>
      <div class="row gap" style="margin-top:10px"><button class="btn sm" data-dact="clearfx">Clear effects</button></div>`;
  } else if (tab === "layout") {
    body = `<div class="dform">${row("Position", `<div class="pos9">${POS.map((p) => `<button data-opos="${p}" class="${o.pos === p ? "on" : ""}"></button>`).join("")}</div>`)}
      ${row("Place freely", `<div class="mscreen" id="msc"><div class="mdot" id="mdot" style="left:${(o.pos === "free" ? o.fx : 0.5) * 100}%;top:${(o.pos === "free" ? o.fy : 0.5) * 100}%"></div><span>drag</span></div>`, "drag inside the mini screen")}
      ${row("Edge margin", rng("margin", 0, 240, 4, o.margin ?? 28, "px", "o"))}${row("Opacity", rng("opacity", 0.1, 1, 0.05, o.opacity ?? 1, "", "o"))}</div>`;
  } else if (tab === "animate") {
    body = `<div class="dform">${row("Entrance", selOpts("anim", ENTRANCES, o.anim ?? "pop", "o"))}${row("Exit", selOpts("animOut", EXITS, o.animOut ?? "fade", "o"))}
      ${hasCard ? row("Idle loop", selOpts("idle", IDLES, d.idle ?? t.idle ?? "none"), "keeps it alive on screen") : ""}</div>
      <div class="row gap" style="margin-top:10px"><button class="btn sm" data-dact="replay">${ic("refresh", 14)} Replay animation</button></div>`;
  } else {
    const sc = o.schedule ?? { mode: "always" };
    body = `<div class="dform">${row("Show", `<div class="seg wrapseg">${Object.entries(SCHEDULES).map(([k, v]) => `<button data-sched="${k}" class="${JSON.stringify(sc) === JSON.stringify(v.v) ? "on" : ""}">${v.label}</button>`).join("")}</div>`)}
      ${sc.mode !== "always" ? `${row("Mode", `<div class="seg"><button data-schedm="interval" class="${sc.mode === "interval" ? "on" : ""}">Repeat</button><button data-schedm="once" class="${sc.mode === "once" ? "on" : ""}">Once</button></div>`)}
      ${row("Start after", rng("startSec", 0, 3600, 5, sc.startSec ?? 0, " s", "s"))}${sc.mode === "interval" ? row("Repeat every", rng("everySec", 10, 1800, 10, sc.everySec ?? 120, " s", "s")) : ""}${row("Visible for", rng("durSec", 1, 120, 1, sc.durSec ?? 6, " s", "s"))}` : ""}</div>`;
  }
  return `<div class="designer"><div class="dprev"><div class="dpbg"><div id="dp"></div></div></div>
    <div class="dtabs">${TABS.map(([k, n, i]) => `<button data-dtab="${k}" class="${tab === k ? "on" : ""}">${ic(i, 14)}${n}</button>`).join("")}</div><div class="dbody">${body}</div></div>`;
}

function renderInto(host, o, areaW = 1100) {
  host.innerHTML = "";
  const el = build(o, { areaW }); el.classList.add("in", o.anim ?? "fade"); host.append(el);
}

/** Wire up the designer: `changed()` persists + reloads overlays, `rerender()` rebuilds the dock panel. */
export function mountDesigner(root, o, { changed, rerender, setTab, brand, savedDesigns = [], saveDesign, deleteDesign }) {
  if (!root) return;
  const prev = root.querySelector("#dp"); if (prev) renderInto(prev, o);
  root.querySelectorAll("[data-tp]").forEach((tile) => { const k = tile.dataset.tp; try { const el = build({ ...o, design: { theme: k } }, { areaW: 600 }); el.classList.add("in", "none"); tile.append(el); } catch { /* ignore */ } });
  root.querySelectorAll("[data-tpm]").forEach((tile) => { const sd = savedDesigns[+tile.dataset.tpm]; try { const el = build({ ...o, design: sd.design }, { areaW: 600 }); el.classList.add("in", "none"); tile.append(el); } catch { /* ignore */ } });
  root.querySelectorAll("[data-mydesign]").forEach((b) => (b.onclick = (e) => { if (e.target.closest("[data-delmy]")) return; o.design = structuredClone(savedDesigns[+b.dataset.mydesign].design); touch(); rerender(); }));
  root.querySelectorAll("[data-delmy]").forEach((x) => (x.onclick = (e) => { e.stopPropagation(); deleteDesign?.(+x.dataset.delmy); }));
  let lastIn = null;
  root.addEventListener("focusin", (e) => { if (e.target.matches('input[type="text"],input:not([type]),textarea')) lastIn = e.target; });
  root.querySelectorAll("[data-var]").forEach((b) => (b.onmousedown = (e) => e.preventDefault(), b.onclick = () => {
    if (!lastIn) return; const v = `{${b.dataset.var}}`, a = lastIn.selectionStart ?? lastIn.value.length, z = lastIn.selectionEnd ?? a;
    lastIn.value = lastIn.value.slice(0, a) + v + lastIn.value.slice(z); lastIn.setSelectionRange(a + v.length, a + v.length); lastIn.dispatchEvent(new Event("input", { bubbles: true })); lastIn.focus();
  }));
  const touch = () => { changed(); const p = root.querySelector("#dp"); if (p) renderInto(p, o); };
  root.querySelectorAll("[data-dtab]").forEach((b) => (b.onclick = () => setTab(b.dataset.dtab)));
  root.querySelectorAll("[data-theme]").forEach((b) => (b.onclick = () => { o.design = { theme: b.dataset.theme }; touch(); rerender(); }));
  const setD = (k, v) => { o.design = { ...(o.design ?? { theme: "darkpro" }), [k]: v }; };
  root.querySelectorAll("[data-d]").forEach((e) => {
    const apply = () => { const k = e.dataset.d; const v = e.type === "range" ? +e.value : e.value; setD(k, ["wt"].includes(k) ? +v : v === "" && k === "shape" ? "" : v); const out = e.parentElement.querySelector(".val"); if (out && e.type === "range") out.textContent = e.value + (out.dataset.u ?? ""); touch(); };
    if (e.tagName === "SELECT") e.onchange = apply; else e.oninput = apply;
  });
  root.querySelectorAll("[data-dchk]").forEach((e) => (e.onchange = () => {
    const k = e.dataset.dchk;
    if (k === "tg") { if (e.checked) { const t = tokens(o) ?? {}; setD("tg1", "#ffffff"); setD("tg2", t.accent ?? "#ff5a36"); setD("tga", 90); } else { o.design = { ...(o.design ?? {}) }; delete o.design.tg1; delete o.design.tg2; } touch(); rerender(); return; }
    if (k === "grad") { if (e.checked) { const t = tokens(o) ?? {}; setD("bg2", t.accent ?? "#ff5a36"); setD("angle", 135); } else { o.design = { ...(o.design ?? {}) }; delete o.design.bg2; if (!o.design.theme) o.design.theme = "darkpro"; o.design.bg2 = null; } touch(); rerender(); }
    else { setD(k, e.checked); touch(); }
  }));
  root.querySelectorAll("[data-o]").forEach((e) => {
    const apply = () => { const k = e.dataset.o; o[k] = e.type === "range" ? +e.value : e.value; const out = e.parentElement.querySelector(".val"); if (out && e.type === "range") out.textContent = e.value + (out.dataset.u ?? ""); touch(); };
    if (e.tagName === "SELECT") e.onchange = apply; else e.oninput = apply;
  });
  root.querySelectorAll("[data-opos]").forEach((b) => (b.onclick = () => { o.pos = b.dataset.opos; touch(); rerender(); }));
  root.querySelectorAll("[data-s]").forEach((e) => (e.oninput = () => { o.schedule = { ...(o.schedule ?? {}), [e.dataset.s]: +e.value }; const out = e.parentElement.querySelector(".val"); if (out) out.textContent = e.value + (out.dataset.u ?? ""); touch(); }));
  root.querySelectorAll("[data-sched]").forEach((b) => (b.onclick = () => { o.schedule = { ...SCHEDULES[b.dataset.sched].v }; touch(); rerender(); }));
  root.querySelectorAll("[data-schedm]").forEach((b) => (b.onclick = () => { o.schedule = { ...(o.schedule ?? {}), mode: b.dataset.schedm }; touch(); rerender(); }));
  root.querySelectorAll("[data-dact]").forEach((b) => (b.onclick = () => {
    const a = b.dataset.dact;
    if (a === "clearfx") { const keep = {}; for (const k of ["theme", "bg", "bg2", "bgA", "angle", "fg", "accent", "shape", "rad", "bw", "bc", "shadow", "blur", "scale", "font", "wt", "ls", "uc", "idle"]) if (o.design?.[k] !== undefined) keep[k] = o.design[k]; o.design = keep; touch(); rerender(); }
    else if (a === "reset") { o.design = { theme: o.design?.theme ?? "darkpro" }; touch(); rerender(); }
    else if (a === "brand") { const br = brand?.() ?? {}; if (br.color) { setD("accent", br.color); if (br.font) setD("font", br.font); } touch(); rerender(); }
    else if (a === "savedesign") saveDesign?.(o);
    else if (a === "replay") { const p = root.querySelector("#dp"); if (p) { const el = p.firstElementChild; el.classList.remove("in", o.anim ?? "fade"); void el.offsetWidth; el.classList.add("in", o.anim ?? "fade"); } }
  }));
  // drag inside the mini screen → free placement
  const msc = root.querySelector("#msc");
  if (msc) msc.onmousedown = (e) => {
    const r = msc.getBoundingClientRect(), move = (ev) => { o.pos = "free"; o.fx = Math.min(1, Math.max(0, (ev.clientX - r.left) / r.width)); o.fy = Math.min(1, Math.max(0, (ev.clientY - r.top) / r.height)); const dot = root.querySelector("#mdot"); dot.style.left = `${o.fx * 100}%`; dot.style.top = `${o.fy * 100}%`; changed(); };
    move(e); const up = () => { removeEventListener("mousemove", move); removeEventListener("mouseup", up); rerender(); }; addEventListener("mousemove", move); addEventListener("mouseup", up); e.preventDefault();
  };
}
