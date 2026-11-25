import { api } from "../api.js";
import { $, $$, esc, toast, confirmDialog, promptDialog, icon } from "../ui.js";
import { go, onLeave } from "../main.js";

const TOOLS = [["select", "pointer", "Select / move (V)"], ["arrow", "arrow", "Arrow (A)"], ["line", "minus", "Line (L)"], ["rect", "square", "Rectangle (R)"], ["ellipse", "circle", "Ellipse (E)"], ["pen", "pen", "Pen (P)"], ["hl", "highlighter", "Highlighter (H)"], ["text", "type", "Text (T)"], ["step", "dot", "Step number (N)"], ["blur", "blur", "Blur / pixelate (B)"], ["crop", "crop", "Crop (C)"]];
const COLORS = ["#ff3b4e", "#ff9f0a", "#ffd60a", "#30d158", "#0a84ff", "#bf5af2", "#ffffff", "#111111"];

export async function imageEditor(el, m) {
  const url = api.src(m);
  const loaded = await new Promise((res) => { const i = new Image(); i.crossOrigin = "anonymous"; i.onload = () => res(i); i.onerror = () => res(null); i.src = url; });
  if (!loaded) { el.innerHTML = `<div class="empty">Could not open this image.</div>`; return; }
  const mk = (w, h) => Object.assign(document.createElement("canvas"), { width: w, height: h });
  let base = mk(loaded.naturalWidth, loaded.naturalHeight); base.getContext("2d").drawImage(loaded, 0, 0);
  let objs = [], sel = null, tool = "arrow", color = COLORS[0], width = 6, step = 1, dirty = false, drag = null, textInput = null;
  const hist = [], fut = [];
  const state = () => ({ base, objs: JSON.parse(JSON.stringify(objs)), step });
  const push = () => { hist.push(state()); fut.length = 0; dirty = true; };
  const restore = (s) => { base = s.base; objs = s.objs; step = s.step; sel = null; resize(); draw(); };

  el.innerHTML = `<div class="edit">
    <div class="row"><button class="btn ghost" id="back">${icon("left", 16)} Library</button><b class="etitle" id="title" contenteditable spellcheck="false">${esc(m.name)}</b>
      <span class="sp row" style="gap:8px"><button class="btn ghost" id="reveal">${icon("folder", 16)}</button><button class="btn ghost" id="del">${icon("trash", 16)}</button><button class="btn" id="copy">${icon("copy", 16)} Copy</button><button class="btn" id="savecopy">${icon("save", 16)} Save as copy</button><button class="btn pri" id="save">${icon("check", 16)} Save</button></span></div>
    <div class="imgmid"><div class="toolcol">${TOOLS.map(([k, ic, t]) => `<button class="tool ${k === tool ? "on" : ""}" data-tool="${k}" title="${t}">${icon(ic, 19)}</button>`).join("")}</div>
      <div class="stage imgstage" id="stage"><canvas id="cv"></canvas></div></div>
    <div class="pan row propbar" style="gap:18px">
      <div class="row" style="gap:6px">${COLORS.map((c) => `<button class="sw-c ${c === color ? "on" : ""}" data-c="${c}" style="background:${c}"></button>`).join("")}<input type="color" id="cc" value="${color}" title="Custom color"></div>
      <div class="row" style="gap:8px"><span class="mut">Size</span><input type="range" id="wd" min="2" max="40" value="${width}"><b id="wdv" style="width:26px">${width}</b></div>
      <span class="mut" id="hint" style="font-size:13px"></span>
      <span class="sp row" style="gap:8px"><button class="btn sm" id="undo" title="Ctrl+Z">${icon("undo", 14)} Undo</button><button class="btn sm" id="redo" title="Ctrl+Y">${icon("redo", 14)} Redo</button><button class="btn sm" id="rmobj" title="Delete">${icon("trash", 14)} Delete selected</button></span></div></div>`;

  const cv = $("#cv", el), ctx = cv.getContext("2d"), stage = $("#stage", el);
  let alive = true;
  onLeave(() => { alive = false; removeEventListener("keydown", onKey); removeEventListener("resize", resize); });

  // -------------------------------------------------------------- geometry
  function resize() {
    cv.width = base.width; cv.height = base.height;
    const r = stage.getBoundingClientRect(), s = Math.min((r.width - 24) / base.width, (r.height - 24) / base.height, 1);
    cv.style.width = `${base.width * s}px`; cv.style.height = `${base.height * s}px`;
    draw();
  }
  const pt = (e) => { const r = cv.getBoundingClientRect(); return [((e.clientX - r.left) / r.width) * cv.width, ((e.clientY - r.top) / r.height) * cv.height]; };
  const scale = () => cv.width / cv.getBoundingClientRect().width; // image px per screen px
  const bbox = (o) => {
    if (["rect", "ellipse", "blur"].includes(o.t)) return [Math.min(o.x, o.x + o.w), Math.min(o.y, o.y + o.h), Math.abs(o.w), Math.abs(o.h)];
    if (o.t === "arrow" || o.t === "line") return [Math.min(o.x1, o.x2), Math.min(o.y1, o.y2), Math.abs(o.x2 - o.x1), Math.abs(o.y2 - o.y1)];
    if (o.t === "pen" || o.t === "hl") { const xs = o.pts.map((p) => p[0]), ys = o.pts.map((p) => p[1]); return [Math.min(...xs), Math.min(...ys), Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys)]; }
    if (o.t === "text") { ctx.font = `700 ${o.size}px Segoe UI, sans-serif`; return [o.x, o.y, ctx.measureText(o.s).width, o.size * 1.2]; }
    return [o.x - 22, o.y - 22, 44, 44]; // step
  };
  const segDist = (px, py, x1, y1, x2, y2) => { const dx = x2 - x1, dy = y2 - y1, l = dx * dx + dy * dy || 1, t = Math.max(0, Math.min(1, ((px - x1) * dx + (py - y1) * dy) / l)); return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy)); };
  function hit(o, x, y) {
    const tol = 8 * scale();
    if (o.t === "arrow" || o.t === "line") return segDist(x, y, o.x1, o.y1, o.x2, o.y2) < Math.max(o.w, 4) + tol;
    if (o.t === "pen" || o.t === "hl") return o.pts.some((p, i) => i && segDist(x, y, ...o.pts[i - 1], ...p) < o.w + tol);
    const [bx, by, bw, bh] = bbox(o);
    return x >= bx - tol && x <= bx + bw + tol && y >= by - tol && y <= by + bh + tol;
  }
  const handles = (o) => {
    if (o.t === "arrow" || o.t === "line") return [["p1", o.x1, o.y1], ["p2", o.x2, o.y2]];
    if (["rect", "ellipse", "blur"].includes(o.t)) { const [x, y, w, h] = bbox(o); return [["nw", x, y], ["ne", x + w, y], ["sw", x, y + h], ["se", x + w, y + h]]; }
    return [];
  };

  // -------------------------------------------------------------- drawing
  function drawObj(c, o) {
    c.save(); c.lineCap = "round"; c.lineJoin = "round"; c.strokeStyle = c.fillStyle = o.c; c.lineWidth = "lw" in o ? o.lw : o.w; // shapes keep their size in w/h, stroke in lw
    if (o.t === "line") { c.beginPath(); c.moveTo(o.x1, o.y1); c.lineTo(o.x2, o.y2); c.stroke(); }
    else if (o.t === "arrow") {
      const a = Math.atan2(o.y2 - o.y1, o.x2 - o.x1), h = Math.max(14, o.w * 3.2);
      c.beginPath(); c.moveTo(o.x1, o.y1); c.lineTo(o.x2 - Math.cos(a) * h * 0.6, o.y2 - Math.sin(a) * h * 0.6); c.stroke();
      c.beginPath(); c.moveTo(o.x2, o.y2); c.lineTo(o.x2 - h * Math.cos(a - 0.45), o.y2 - h * Math.sin(a - 0.45)); c.lineTo(o.x2 - h * Math.cos(a + 0.45), o.y2 - h * Math.sin(a + 0.45)); c.closePath(); c.fill();
    } else if (o.t === "rect") c.strokeRect(o.x, o.y, o.w, o.h);
    else if (o.t === "ellipse") { c.beginPath(); c.ellipse(o.x + o.w / 2, o.y + o.h / 2, Math.abs(o.w / 2), Math.abs(o.h / 2), 0, 0, 7); c.stroke(); }
    else if (o.t === "pen" || o.t === "hl") {
      if (o.t === "hl") { c.globalAlpha = 0.38; c.lineWidth = o.w * 3; c.lineCap = "butt"; }
      c.beginPath(); o.pts.forEach((p, i) => (i ? c.lineTo(...p) : c.moveTo(...p))); if (o.pts.length === 1) c.lineTo(o.pts[0][0] + 0.1, o.pts[0][1]); c.stroke();
    } else if (o.t === "text") { c.font = `700 ${o.size}px Segoe UI, sans-serif`; c.textBaseline = "top"; c.lineWidth = o.size / 9; c.strokeStyle = o.c === "#ffffff" ? "#000" : "#fff"; c.strokeText(o.s, o.x, o.y); c.fillText(o.s, o.x, o.y); }
    else if (o.t === "step") { const r = 20 + o.w; c.beginPath(); c.arc(o.x, o.y, r, 0, 7); c.fill(); c.fillStyle = o.c === "#ffffff" || o.c === "#ffd60a" ? "#111" : "#fff"; c.font = `800 ${r * 1.1}px Segoe UI, sans-serif`; c.textAlign = "center"; c.textBaseline = "middle"; c.fillText(String(o.n), o.x, o.y + 1); }
    else if (o.t === "blur") {
      const [x, y, w, h] = bbox(o).map(Math.round); if (w > 1 && h > 1) { const px = Math.max(6, Math.round(Math.min(w, h) / 14)), t = mk(Math.max(1, Math.ceil(w / px)), Math.max(1, Math.ceil(h / px))), tc = t.getContext("2d");
        tc.drawImage(base, x, y, w, h, 0, 0, t.width, t.height); c.imageSmoothingEnabled = false; c.drawImage(t, 0, 0, t.width, t.height, x, y, w, h); }
    }
    c.restore();
  }
  function draw(final = false) {
    ctx.clearRect(0, 0, cv.width, cv.height); ctx.drawImage(base, 0, 0);
    objs.forEach((o) => drawObj(ctx, o));
    if (final) return;
    if (drag?.tool === "crop" && drag.rect) { const [x, y, w, h] = drag.rect; ctx.save(); ctx.fillStyle = "#0008"; ctx.fillRect(0, 0, cv.width, y); ctx.fillRect(0, y + h, cv.width, cv.height - y - h); ctx.fillRect(0, y, x, h); ctx.fillRect(x + w, y, cv.width - x - w, h); ctx.strokeStyle = "#fff"; ctx.setLineDash([8, 6]); ctx.lineWidth = 2 * scale(); ctx.strokeRect(x, y, w, h); ctx.restore(); }
    if (sel) {
      const s = scale(); ctx.save(); ctx.strokeStyle = "#0a84ff"; ctx.lineWidth = 1.5 * s; ctx.setLineDash([6 * s, 4 * s]);
      const [x, y, w, h] = bbox(sel); ctx.strokeRect(x - 4 * s, y - 4 * s, w + 8 * s, h + 8 * s); ctx.setLineDash([]); ctx.fillStyle = "#fff";
      handles(sel).forEach(([, hx, hy]) => { ctx.beginPath(); ctx.rect(hx - 5 * s, hy - 5 * s, 10 * s, 10 * s); ctx.fill(); ctx.stroke(); }); ctx.restore();
    }
  }

  // -------------------------------------------------------------- mouse
  const move = (o, dx, dy) => { for (const k of ["x", "x1", "x2"]) if (k in o) o[k] += dx; for (const k of ["y", "y1", "y2"]) if (k in o) o[k] += dy; if (o.pts) o.pts = o.pts.map(([a, b]) => [a + dx, b + dy]); };
  cv.addEventListener("mousedown", (e) => {
    if (textInput) return commitText();
    const [x, y] = pt(e); e.preventDefault();
    if (tool === "select") {
      const hnd = sel && handles(sel).find(([, hx, hy]) => Math.hypot(hx - x, hy - y) < 12 * scale());
      if (hnd) { push(); drag = { tool: "handle", h: hnd[0], o: sel }; return; }
      const hitObj = [...objs].reverse().find((o) => hit(o, x, y)); sel = hitObj ?? null;
      if (sel) { push(); drag = { tool: "move", x, y }; } draw(); syncProps(); return;
    }
    if (tool === "text") return startText(x, y);
    if (tool === "step") { push(); objs.push({ t: "step", x, y, n: step++, c: color, w: Math.round(width / 3) }); sel = objs.at(-1); draw(); return; }
    if (tool === "crop") { drag = { tool, x, y, rect: [x, y, 0, 0] }; return; }
    push(); sel = null;
    const o = { t: tool, c: color, w: width };
    if (tool === "arrow" || tool === "line") Object.assign(o, { x1: x, y1: y, x2: x, y2: y });
    else if (tool === "pen" || tool === "hl") o.pts = [[x, y]];
    else Object.assign(o, { x, y, w: 0, h: 0, lw: width });
    objs.push(o); drag = { tool, o, x, y };
  });
  addEventListener("mousemove", (e) => {
    if (!drag || !alive) return;
    const [x, y] = pt(e), o = drag.o;
    if (drag.tool === "move") { move(sel, x - drag.x, y - drag.y); drag.x = x; drag.y = y; }
    else if (drag.tool === "handle") {
      const h = drag.h;
      if (h === "p1") Object.assign(o, { x1: x, y1: y }); else if (h === "p2") Object.assign(o, { x2: x, y2: y });
      else { let [bx, by, bw, bh] = bbox(o); const r = bx + bw, b = by + bh; const nx0 = h.includes("w") ? x : bx, ny0 = h.includes("n") ? y : by, nx1 = h.includes("e") ? x : r, ny1 = h.includes("s") ? y : b; Object.assign(o, { x: nx0, y: ny0, w: nx1 - nx0, h: ny1 - ny0 }); }
    } else if (drag.tool === "crop") drag.rect = [Math.min(drag.x, x), Math.min(drag.y, y), Math.abs(x - drag.x), Math.abs(y - drag.y)];
    else if (o) {
      if (o.t === "arrow" || o.t === "line") Object.assign(o, { x2: x, y2: y });
      else if (o.pts) o.pts.push([x, y]);
      else if (["rect", "ellipse", "blur"].includes(o.t)) { o.rw = x - drag.x; o.rh = y - drag.y; o.x = Math.min(drag.x, x); o.y = Math.min(drag.y, y); o.w = Math.abs(x - drag.x); o.h = Math.abs(y - drag.y); }
    }
    draw();
  });
  addEventListener("mouseup", () => {
    if (!drag || !alive) return;
    const d = drag; drag = null;
    if (d.tool === "crop") {
      const [x, y, w, h] = d.rect.map(Math.round);
      if (w > 10 && h > 10) { push(); const nb = mk(w, h); nb.getContext("2d").drawImage(base, x, y, w, h, 0, 0, w, h); objs.forEach((o) => move(o, -x, -y)); base = nb; sel = null; resize(); toast("Cropped"); } else draw();
      return;
    }
    if (d.o && ["rect", "ellipse", "blur"].includes(d.o.t) && d.tool !== "handle" && (d.o.w < 4 || d.o.h < 4)) { objs.pop(); hist.pop(); }
    if (d.o && (d.o.t === "arrow" || d.o.t === "line") && d.tool !== "handle" && Math.hypot(d.o.x2 - d.o.x1, d.o.y2 - d.o.y1) < 6) { objs.pop(); hist.pop(); }
    if (d.o && d.tool !== "handle" && d.tool !== "move") sel = tool === "select" ? sel : null;
    draw(); syncProps();
  });

  // -------------------------------------------------------------- text
  function startText(x, y) {
    const s = scale(), r = cv.getBoundingClientRect(), size = Math.max(18, width * 4);
    const i = Object.assign(document.createElement("input"), { className: "textin", placeholder: "Type…" });
    Object.assign(i.style, { left: `${r.left + x / s}px`, top: `${r.top + y / s}px`, font: `700 ${size / s}px Segoe UI`, color });
    document.body.append(i); i.focus(); textInput = { i, x, y, size };
    i.onkeydown = (e) => { if (e.key === "Enter") commitText(); if (e.key === "Escape") { i.remove(); textInput = null; } e.stopPropagation(); };
    i.onblur = () => setTimeout(() => textInput && commitText(), 0);
  }
  function commitText() { const t = textInput; textInput = null; if (!t) return; const v = t.i.value.trim(); t.i.remove(); if (!v) return; push(); objs.push({ t: "text", x: t.x, y: t.y, s: v, c: color, size: t.size }); sel = objs.at(-1); draw(); }

  // -------------------------------------------------------------- toolbar wiring
  const hints = { select: "Click an object to move it · drag the squares to resize · Delete removes it", arrow: "Drag to draw an arrow", line: "Drag to draw a line", rect: "Drag to draw a rectangle", ellipse: "Drag to draw an ellipse", pen: "Draw freehand", hl: "Highlight text or areas", text: "Click where the text should go", step: "Click to place numbered steps", blur: "Drag over anything private to hide it", crop: "Drag the area to keep" };
  const setTool = (t) => { tool = t; sel = tool === "select" ? sel : null; $$("[data-tool]", el).forEach((b) => b.classList.toggle("on", b.dataset.tool === t)); $("#hint", el).textContent = hints[t]; stage.style.cursor = t === "select" ? "default" : "crosshair"; draw(); };
  function syncProps() { if (sel && "c" in sel) { color = sel.c; $$("[data-c]", el).forEach((b) => b.classList.toggle("on", b.dataset.c === color)); $("#cc", el).value = color; } }
  const applyProp = (k, v) => { if (sel && sel.t !== "blur") { push(); sel[k === "w" && "lw" in sel ? "lw" : k] = v; if (k === "w" && sel.t === "text") { sel.size = Math.max(18, v * 4); } draw(); } };
  $$("[data-tool]", el).forEach((b) => (b.onclick = () => setTool(b.dataset.tool)));
  $$("[data-c]", el).forEach((b) => (b.onclick = () => { color = b.dataset.c; $$("[data-c]", el).forEach((x) => x.classList.toggle("on", x === b)); $("#cc", el).value = color; applyProp("c", color); }));
  $("#cc", el).oninput = (e) => { color = e.target.value; $$("[data-c]", el).forEach((x) => x.classList.remove("on")); applyProp("c", color); };
  $("#wd", el).oninput = (e) => { width = +e.target.value; $("#wdv", el).textContent = width; applyProp("w", width); };
  const undo = () => { if (!hist.length) return; fut.push(state()); restore(hist.pop()); };
  const redo = () => { if (!fut.length) return; hist.push(state()); restore(fut.pop()); };
  const del = () => { if (!sel) return toast("Select an object first (Select tool)"); push(); objs = objs.filter((o) => o !== sel); sel = null; draw(); };
  $("#undo", el).onclick = undo; $("#redo", el).onclick = redo; $("#rmobj", el).onclick = del;
  const onKey = (e) => {
    if (e.target.isContentEditable || ["INPUT", "TEXTAREA"].includes(e.target.tagName) || document.querySelector(".dialog")) return;
    const k = e.key.toLowerCase();
    if (k === "z" && e.ctrlKey) { e.preventDefault(); undo(); } else if (k === "y" && e.ctrlKey) { e.preventDefault(); redo(); }
    else if (k === "delete" || k === "backspace") del();
    else if (!e.ctrlKey && !e.altKey) { const map = { v: "select", a: "arrow", l: "line", r: "rect", e: "ellipse", p: "pen", h: "hl", t: "text", n: "step", b: "blur", c: "crop" }; if (map[k]) setTool(map[k]); }
  };
  addEventListener("keydown", onKey); addEventListener("resize", resize);

  // -------------------------------------------------------------- output
  const flat = () => { const prev = sel; sel = null; draw(true); const out = cv.toDataURL("image/png"); sel = prev; draw(); return out; };
  $("#copy", el).onclick = async () => {
    try { sel = null; draw(true); const blob = await new Promise((r) => cv.toBlob(r, "image/png")); await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]); draw(); toast("Image copied to clipboard", "ok"); }
    catch (e) { draw(); toast(`Could not copy: ${e}`, "err"); }
  };
  $("#save", el).onclick = async () => {
    if (!(await confirmDialog("Overwrite the original?", "Save replaces this file with the edited image. Use “Save as copy” to keep the original.", "Overwrite", false))) return;
    try { await api.savePng(m.id, flat(), false); dirty = false; toast("Saved", "ok"); } catch (e) { toast(String(e), "err"); }
  };
  $("#savecopy", el).onclick = async () => {
    const name = await promptDialog("Save as copy", `${m.name} (edited)`); if (!name) return;
    try { const nid = await api.savePng(m.id, flat(), true, name); dirty = false; toast("Saved a copy", "ok"); go(`/edit/${encodeURIComponent(nid)}`); } catch (e) { toast(String(e), "err"); }
  };
  $("#back", el).onclick = async () => { if (!dirty || (await confirmDialog("Discard changes?", "You have unsaved edits.", "Discard"))) go("/library"); };
  $("#reveal", el).onclick = () => api.reveal(m.id);
  $("#del", el).onclick = async () => { if (await confirmDialog("Move to Recycle Bin?", `“${m.name}” will be moved to the Recycle Bin.`)) { await api.remove([m.id]); toast("Moved to Recycle Bin"); go("/library"); } };
  $("#title", el).onblur = async (e) => {
    const name = e.target.textContent.trim(); if (!name || name === m.name) { e.target.textContent = m.name; return; }
    try { const nid = await api.rename(m.id, name); m.id = nid; m.name = name; history.replaceState(null, "", `#/edit/${encodeURIComponent(nid)}`); toast("Renamed"); } catch (err) { e.target.textContent = m.name; toast(String(err), "err"); }
  };
  $("#title", el).onkeydown = (e) => e.key === "Enter" && (e.preventDefault(), e.target.blur());
  setTool("arrow"); resize();
}
