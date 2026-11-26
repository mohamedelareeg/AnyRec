// Studio: multi-track video editor — import media, arrange on a timeline, add text / shapes / logos, colour, speed,
// transitions, then render with FFmpeg. Projects are saved automatically.
import { graphHtml, mountGraph } from "./graph.js";
import { enhanceInspector } from "./inspector.js";
import { animGalleryHtml, bindAnimGallery, looksGalleryHtml, bindLooks, textGalleryHtml, bindTextGallery } from "./gallery.js";
import { api, settings, saveSettings } from "../api.js";
import { $, $$, esc, fmt, toast, confirmDialog, promptDialog, contextMenu, icon, thumb, fmtSize } from "../ui.js";
import { onLeave, go } from "../main.js";
import { Preview } from "./preview.js";
import {
  kv, smooth, effectiveKeys, ANIM_IN, ANIM_OUT, ANIM_LOOP, BLENDS, RAMPS, expandRamps, TRANSITIONS, applyTransition, newProject, makeClip, clipEnd, projectDuration, findSlot, overlaps, History, fmtTC, FX_PRESETS, CANVASES, DEFAULT_FX, uid, layerOf, trackEnd,
} from "./engine.js";

const FONTS = ["Segoe UI", "Arial", "Impact", "Georgia", "Verdana", "Trebuchet MS", "Times New Roman", "Consolas", "Comic Sans MS"];
const TEXT_PRESETS = [
  ["Title", { text: "Your Title", size: 120, bold: true, y: 0 }], ["Subtitle", { text: "A short subtitle", size: 56, bold: false, y: 0.12 }],
  ["Lower third", { text: "Name Surname\nRole · Company", size: 46, bold: true, x: -0.22, y: 0.32, bg: "#0b0c10", animIn: "slide-left" }],
  ["Caption", { text: "Caption text goes here", size: 52, bold: true, y: 0.38, bg: "#000000" }], ["Big headline", { text: "BIG IDEA", size: 200, bold: true, color: "#ffd60a", y: 0 }],
  ["Quote", { text: "“Quote of the day”", size: 76, bold: false, y: 0 }], ["Callout", { text: "Look here!", size: 64, bold: true, color: "#111111", bg: "#ffd60a", x: 0.25, y: -0.2 }],
  ["Watermark", { text: "@yourchannel", size: 38, bold: true, x: 0.36, y: 0.42, opacity: 0.6 }],
  ["Chapter title", { text: "CHAPTER 1\nGetting started", size: 96, bold: true, color: "#ffffff", bg: "#e8431f", y: 0, animIn: "slide-left", animOut: "out-right" }],
  ["Step badge", { text: "STEP 1", size: 54, bold: true, color: "#ffffff", bg: "#2563eb", x: -0.36, y: -0.4, animIn: "pop" }],
  ["Subscribe reminder", { text: "SUBSCRIBE  ·  LIKE  ·  SHARE", size: 50, bold: true, color: "#ffffff", bg: "#ff0033", y: 0.4, animIn: "rise", animLoop: "pulse" }],
  ["Social handle", { text: "@yourhandle", size: 44, bold: true, color: "#ffffff", bg: "#7c3aed", x: -0.3, y: 0.42, animIn: "slide-left" }],
  ["Neon sign", { text: "OPEN NOW", size: 150, bold: true, color: "#ff2bd6", y: 0, animLoop: "pulse", font: "Impact" }],
  ["Typewriter note", { text: "Note: this is important", size: 52, bold: false, color: "#22ff88", bg: "#06120c", font: "Consolas", y: 0.3 }],
  ["Outro", { text: "Thanks for watching!", size: 110, bold: true, y: 0, animIn: "zoom-in", animOut: "zoom-out" }],
  ["Countdown 3-2-1", { text: "3", size: 300, bold: true, color: "#ffd60a", y: 0, animIn: "pop" }],
  ["Price tag", { text: "$19.99", size: 120, bold: true, color: "#111111", bg: "#ffd60a", x: 0.25, y: -0.2, animIn: "bounce", animLoop: "sway" }],
  ["Breaking news", { text: "BREAKING  |  Headline goes here", size: 54, bold: true, color: "#ffffff", bg: "#b00020", y: 0.4, animIn: "slide-left" }],
  ["Handwritten", { text: "Look at this!", size: 90, bold: true, color: "#ffee58", font: "Comic Sans MS", y: 0, animIn: "swing" }],
  ["Section label", { text: "Section name", size: 40, bold: true, color: "#ffffff", bg: "#111111", x: -0.3, y: -0.42, animIn: "rise" }],
];
const EXPORT_PRESETS = [
  ["custom", "Custom", {}], ["yt1080", "YouTube 1080p", { f: "mp4", res: 1080, fps: 0, q: 19 }], ["yt4k", "YouTube 4K", { f: "mp4", res: 2160, fps: 0, q: 18 }],
  ["short", "Shorts / Reels / TikTok (use the 9:16 canvas)", { f: "mp4", res: 1920, fps: 30, q: 20 }], ["insta", "Instagram feed (4:5 canvas)", { f: "mp4", res: 1350, fps: 30, q: 21 }],
  ["x720", "Twitter / X · 720p", { f: "mp4", res: 720, fps: 30, q: 23 }], ["small", "WhatsApp / Discord · small 480p", { f: "mp4", res: 480, fps: 24, q: 28 }],
  ["archive", "Archive · max quality", { f: "mp4", res: 0, fps: 0, q: 15 }], ["gif", "Animated GIF", { f: "gif" }], ["mp3", "Audio only (MP3)", { f: "mp3" }],
];
const EXPORT_QUALITY = [["Small file", 28], ["Balanced", 23], ["High", 19], ["Max", 15]];
const RENDER_QUEUE = [];
const KIND_COLOR = { video: "#3b6fe0", image: "#8a4fe0", audio: "#1f9d6b", text: "#d9822b", shape: "#c24b6a" };

export async function renderStudio(el) {
  el.classList.add("view-studio");
  let project = null, preview = null, saveT = 0, alive = true;
  const gal = { q: "", cat: "All" };
  let gProp = "scale", gSel = -1, selId = null, pps = 80, snapOn = true, tool = "select", leftTab = "media", rightTab = "clip", clipboard = null, ctxTrack = null;
  const hist = new History();
  const strips = new Map(), waves = new Map();
  onLeave(() => { alive = false; clearTimeout(saveT); flushSave(); preview?.dispose(); removeEventListener("keydown", onKey); removeEventListener("resize", layoutPreview); });

  const sel = () => project?.clips.find((c) => c.id === selId) ?? null;
  const flushSave = () => { if (project) api.studioSave(project.id, project).catch(() => {}); };
  const saveSoon = () => { clearTimeout(saveT); saveT = setTimeout(flushSave, 700); };

  // ================================================================== projects home
  async function showProjects() {
    preview?.dispose(); preview = null; project = null; selId = null;
    const list = await api.studioList();
    el.classList.remove("view-studio");
    el.innerHTML = `<div class="page-h"><div><h1>Studio</h1><p>Build a finished video from your recordings and any media: multi-track timeline, text, logos, colour, speed, transitions and export.</p></div>
      <span class="sp"><button class="btn pri lg" id="new">${icon("plus", 18)} New project</button></span></div>
      ${list.length ? `<div class="grp">Your projects</div><div class="grid4">${list.map((p) => `<div class="card proj" data-id="${esc(p.id)}"><div class="projth">${icon("studio", 34)}</div><div class="cap"><b>${esc(p.name)}</b><small>${p.clips} clip${p.clips === 1 ? "" : "s"}</small></div><button class="more" data-del="${esc(p.id)}" title="Delete project">${icon("trash", 15)}</button></div>`).join("")}</div>`
      : `<div class="empty">${icon("studio", 40)}No projects yet.<br>Create one to start editing, or choose “Edit in Studio” on any recording in the Library.</div>`}`;
    $("#new", el).onclick = () => newAndOpen();
    $$(".proj", el).forEach((c) => (c.onclick = (e) => { if (e.target.closest("[data-del]")) return; openProject(c.dataset.id); }));
    $$("[data-del]", el).forEach((b) => (b.onclick = async () => { if (await confirmDialog("Delete project?", "The project file is removed. Your media files are not touched.")) { await api.studioDelete(b.dataset.del); showProjects(); } }));
  }
  async function newAndOpen(name) {
    const p = newProject(name || "Untitled project"); p.media = [];
    await api.studioSave(p.id, p); await openProject(p.id);
  }
  async function openProject(id) {
    project = await api.studioLoad(id); project.media ??= []; project.markers ??= [];
    hist.undoStack = []; hist.redoStack = []; selId = null;
    buildEditor();
    if (settings.studioAdd) { const lib = (await api.list()).find((m) => m.id === settings.studioAdd); settings.studioAdd = null; saveSettings("studioAdd"); if (lib) await addLibraryItem(lib); }
  }

  // ================================================================== editor shell
  function buildEditor() {
    el.classList.add("view-studio");
    el.innerHTML = `<div class="st">
      <div class="st-top"><button class="btn ghost" id="back">${icon("left", 16)} Projects</button><input class="st-name" id="pname" value="${esc(project.name)}" spellcheck="false">
        <select id="canvas" class="sel" title="Canvas size">${CANVASES.map(([k, l]) => `<option value="${k}" ${k === `${project.width}x${project.height}` ? "selected" : ""}>${l}</option>`).join("")}</select>
        <select id="fps" class="sel" title="Frame rate">${[24, 25, 30, 50, 60].map((f) => `<option ${f === project.fps ? "selected" : ""}>${f}</option>`).join("")}</select><span class="mut">fps</span>
        <span class="sp row gap"><button class="btn" id="mixer" title="Audio mixer">${icon("wave", 16)} Mixer</button><button class="btn" id="queue" title="Render queue">${icon("film", 16)} Queue <b id="qn"></b></button><button class="btn" id="undo" title="Undo (Ctrl+Z)">${icon("undo", 16)}</button><button class="btn" id="redo" title="Redo (Ctrl+Y)">${icon("redo", 16)}</button><button class="btn pri" id="export">${icon("download", 16)} Export</button></span></div>
      <div class="st-main"><aside class="st-left"><div class="tabs"><button data-lt="media">${icon("film", 15)}Media</button><button data-lt="text">${icon("type", 15)}Text</button><button data-lt="elements">${icon("layers", 15)}Elements</button><button data-lt="caps">${icon("type", 15)}Captions</button><button data-lt="anim">${icon("sparkles", 15)}Animate</button><button data-lt="looks">${icon("image", 15)}Looks</button></div><div class="st-lbody" id="lbody"></div></aside>
        <section class="st-center"><div class="st-stage" id="stage"><canvas id="cv"></canvas></div>
          <div class="st-tr row"><button class="ibtn" id="tostart" title="Start">${icon("skipback", 18)}</button><button class="rec sm" id="play" title="Play / pause (Space)">${icon("play", 18)}</button><button class="ibtn" id="toend" title="End">${icon("skipfwd", 18)}</button>
            <span id="tc">00:00:00</span><span class="mut" id="dur">/ 00:00:00</span><span class="sp row gap"><button class="ibtn" id="frame" title="Save this frame as an image (thumbnail)">${icon("photo", 17)}</button><button class="ibtn" id="safe" title="Safe margins">${icon("frame", 17)}</button><span class="mut" id="cinfo"></span></span></div></section>
        <aside class="st-right" id="right"></aside></div>
      <div class="st-tl"><div class="st-tlbar row"><button class="ibtn on" data-tool="select" title="Select (V)">${icon("pointer", 17)}</button><button class="ibtn" data-tool="razor" title="Razor: click a clip to cut it (C)">${icon("scissors", 17)}</button>
        <span class="sep"></span><button class="btn sm" id="split" title="Split at playhead (S)">${icon("split", 14)} Split</button><button class="btn sm" id="dup" title="Duplicate (Ctrl+D)">${icon("copy", 14)}</button><button class="btn sm" id="del" title="Delete (Del) · ripple delete: Shift+Del">${icon("trash", 14)}</button><button class="btn sm" id="marker" title="Add marker (M)">${icon("pin", 14)} Marker</button>
        <span class="sep"></span><button class="ibtn on" id="snap" title="Snapping (N)">${icon("magnet", 17)}</button><button class="btn sm" id="addv">${icon("plus", 13)} Video track</button><button class="btn sm" id="adda">${icon("plus", 13)} Audio track</button>
        <span class="sp row gap"><button class="ibtn" id="zout">${icon("zoomout", 17)}</button><input type="range" id="zoom" min="10" max="400" value="80" style="width:120px"><button class="ibtn" id="zin">${icon("zoomin", 17)}</button><button class="btn sm" id="zfit">Fit</button></span></div>
        <div class="st-tlbody"><div class="st-heads" id="heads"></div><div class="st-scroll" id="scroll"><div class="st-canvas" id="tlc"></div></div></div></div></div>`;
    preview = new Preview($("#cv", el), () => project);
    preview.onTime = (t) => { updateTime(t); };
    preview.onEnd = () => { $("#play", el).innerHTML = icon("play", 18); };
    bindShell(); renderLeft(); renderRight(); renderTimeline(); layoutPreview(); preview.seek(0); updateTime(0);
    addEventListener("resize", layoutPreview); addEventListener("keydown", onKey);
    new ResizeObserver(layoutPreview).observe($("#stage", el));
  }
  const layoutPreview = () => { const s = $("#stage", el); if (s && preview) preview.fit(s.clientWidth - 24, s.clientHeight - 24); };
  const updateTime = (t) => {
    $("#tc", el).textContent = fmtTC(t, project.fps); $("#dur", el).textContent = "/ " + fmtTC(projectDuration(project), project.fps);
    const ph = $("#ph", el); if (ph) ph.style.left = `${t * pps}px`;
    const sc = $("#scroll", el);
    if (preview?.playing && ph) { const x = t * pps; if (x > sc.scrollLeft + sc.clientWidth - 40) sc.scrollLeft = x - 80; else if (x < sc.scrollLeft) sc.scrollLeft = Math.max(0, x - 80); }
  };

  // ------------------------------------------------------------------ change management
  function commit(fn, keepSel = true) { hist.push(project); fn(); if (!keepSel && !sel()) selId = null; changed(); }
  function changed(full = true) {
    saveSoon();
    if (full) { renderTimeline(); renderRight(); }
    preview.draw(); updateTime(preview.t);
    $("#undo", el).disabled = !hist.undoStack.length; $("#redo", el).disabled = !hist.redoStack.length;
  }
  const undo = () => { if (hist.undo(project)) { if (!sel()) selId = null; layoutPreview(); changed(); } };
  const redo = () => { if (hist.redo(project)) { if (!sel()) selId = null; layoutPreview(); changed(); } };

  // ------------------------------------------------------------------ shell bindings
  function bindShell() {
    $("#back", el).onclick = async () => { flushSave(); await showProjects(); };
    $("#pname", el).onchange = (e) => { project.name = e.target.value.trim() || "Untitled project"; saveSoon(); };
    $("#canvas", el).onchange = (e) => { const [w, h] = e.target.value.split("x").map(Number); commit(() => { project.width = w; project.height = h; }); layoutPreview(); };
    $("#fps", el).onchange = (e) => commit(() => (project.fps = +e.target.value));
    $("#undo", el).onclick = undo; $("#redo", el).onclick = redo; $("#mixer", el).onclick = mixerDialog; $("#queue", el).onclick = queueDialog; updateQueueBadge();
    $("#export", el).onclick = exportDialog;
    $("#play", el).onclick = () => { const on = preview.toggle(); $("#play", el).innerHTML = icon(on ? "pause" : "play", 18); };
    $("#tostart", el).onclick = () => { preview.pause(); $("#play", el).innerHTML = icon("play", 18); preview.seek(0); };
    $("#toend", el).onclick = () => { preview.pause(); $("#play", el).innerHTML = icon("play", 18); preview.seek(projectDuration(project)); };
    $("#frame", el).onclick = async () => { try { preview.pause(); preview.draw(); const id = await api.savePng(null, $("#cv", el).toDataURL("image/png"), true, `${project.name} frame`); toast(`Saved ${id} to your library`, "ok"); } catch (e) { toast(String(e), "err"); } };
    $("#safe", el).onclick = (e) => { preview.showSafe = !preview.showSafe; e.currentTarget.classList.toggle("on", preview.showSafe); preview.draw(); };
    $$("[data-lt]", el).forEach((b) => (b.onclick = () => { gal.q = "";  leftTab = b.dataset.lt; renderLeft(); }));
    $$("[data-tool]", el).forEach((b) => (b.onclick = () => setTool(b.dataset.tool)));
    $("#split", el).onclick = splitAtPlayhead; $("#dup", el).onclick = duplicateSel; $("#del", el).onclick = () => deleteSel(false);
    $("#marker", el).onclick = addMarker;
    $("#snap", el).onclick = (e) => { snapOn = !snapOn; e.currentTarget.classList.toggle("on", snapOn); };
    $("#addv", el).onclick = () => commit(() => { const n = project.tracks.filter((t) => t.kind === "video").length + 1; project.tracks.unshift({ id: "v" + uid(), kind: "video", name: "V" + n }); });
    $("#adda", el).onclick = () => commit(() => { const n = project.tracks.filter((t) => t.kind === "audio").length + 1; project.tracks.push({ id: "a" + uid(), kind: "audio", name: "A" + n }); });
    const z = (v) => { const old = pps; pps = Math.min(400, Math.max(10, v)); $("#zoom", el).value = pps; const sc = $("#scroll", el); const c = preview.t * old; sc.scrollLeft += preview.t * pps - c; renderTimeline(); };
    $("#zoom", el).oninput = (e) => z(+e.target.value); $("#zin", el).onclick = () => z(pps * 1.3); $("#zout", el).onclick = () => z(pps / 1.3);
    $("#zfit", el).onclick = () => z(Math.max(10, (($("#scroll", el).clientWidth - 60) / Math.max(5, projectDuration(project)))));
    $("#scroll", el).addEventListener("wheel", (e) => { if (e.ctrlKey) { e.preventDefault(); z(pps * (e.deltaY < 0 ? 1.15 : 0.87)); } }, { passive: false });
    $("#scroll", el).addEventListener("scroll", () => { $("#heads", el).scrollTop = $("#scroll", el).scrollTop; });
    $("#undo", el).disabled = true; $("#redo", el).disabled = true;
  }
  function setTool(t) { tool = t; $$("[data-tool]", el).forEach((b) => b.classList.toggle("on", b.dataset.tool === t)); $("#scroll", el).style.cursor = t === "razor" ? "crosshair" : ""; }

  // ================================================================== left panel
  function galRerender(q, caret) { gal.q = q; renderLeft().then(() => { const i = $("#gq", el); if (i) { i.focus(); try { i.setSelectionRange(caret, caret); } catch { /* ignore */ } } }); }
  async function renderLeft() {
    $$("[data-lt]", el).forEach((b) => b.classList.toggle("on", b.dataset.lt === leftTab));
    const body = $("#lbody", el);
    if (leftTab === "media") {
      const lib = await api.list();
      body.innerHTML = `<button class="btn pri" id="import" style="width:100%">${icon("upload", 16)} Import files…</button><div class="mut" style="font-size:12px;margin:8px 0 10px">Video, images, GIFs and audio. Click + or drag onto the timeline.</div>
        ${project.media.length ? `<div class="grp" style="margin:12px 0 8px">Imported</div><div class="mlist">${project.media.map(mediaRow).join("")}</div>` : ""}
        <div class="grp" style="margin:16px 0 8px">From your library</div><div class="mlist">${lib.length ? lib.map((m) => libRow(m)).join("") : '<div class="mut" style="font-size:12px">Nothing recorded yet.</div>'}</div>`;
      $("#import", el).onclick = importFiles;
      $$("[data-addm]", el).forEach((b) => (b.onclick = () => addMedia(project.media.find((m) => m.path === b.dataset.addm))));
      $$("[data-rmm]", el).forEach((b) => (b.onclick = () => { hist.push(project); project.media = project.media.filter((m) => m.path !== b.dataset.rmm); saveSoon(); renderLeft(); }));
      $$("[data-addl]", el).forEach((b) => (b.onclick = () => addLibraryItem(lib.find((m) => m.id === b.dataset.addl))));
      $$("[data-drag]", el).forEach((r) => (r.draggable = true, r.ondragstart = (e) => e.dataTransfer.setData("text/plain", r.dataset.drag)));
      $$("video[data-dur]", body).forEach((v) => { v.onloadedmetadata = () => { const d = v.closest(".mrow")?.querySelector(".md"); if (d && isFinite(v.duration)) d.textContent = fmt(v.duration); }; });
    } else if (leftTab === "text") {
      body.innerHTML = textGalleryHtml(TEXT_PRESETS, gal.q, gal.cat);
      bindTextGallery(body, { presets: TEXT_PRESETS, add: addText, state: gal, rerender: galRerender });
    } else if (leftTab === "elements") {
      body.innerHTML = `<div class="grp" style="margin:0 0 8px">Shapes & mattes</div><div class="mlist">
        <button class="trow" data-el="bar"><span class="tpv">${icon("lowerthird", 16)}</span><b>Banner bar</b><span class="mut">Add</span></button>
        <button class="trow" data-el="box"><span class="tpv">${icon("square", 16)}</span><b>Colour box</b><span class="mut">Add</span></button>
        ${[["letterT", "Letterbox top bar"], ["letterB", "Letterbox bottom bar"], ["sideL", "Side accent bar"], ["underline", "Underline accent"], ["flash", "White flash (0.2 s)"], ["fade", "Black fade layer"], ["progress", "Progress strip"], ["spot", "Highlight box"]].map(([k, n]) => `<button class="trow" data-el="${k}"><span class="tpv">${icon("square", 16)}</span><b>${n}</b><span class="mut">Add</span></button>`).join("")}
        <button class="trow" data-el="dim"><span class="tpv">${icon("layers", 16)}</span><b>Dim overlay (50% black)</b><span class="mut">Add</span></button>
        <button class="trow" data-el="matte"><span class="tpv">${icon("image", 16)}</span><b>Full-screen colour matte</b><span class="mut">Add</span></button></div>
        <div class="grp" style="margin:18px 0 8px">Logo & images</div><button class="btn" id="logo" style="width:100%">${icon("image", 16)} Add logo / image / GIF…</button>
        <div class="mut" style="font-size:12px;margin-top:8px">Animated GIFs play as overlays. Use the Clip tab to resize, move and fade them.</div>
        <div class="grp" style="margin:18px 0 8px">Brand kit</div>
        <input class="in" id="bname" placeholder="Channel / brand name" value="${esc(settings.brand?.name ?? "")}" style="width:100%;margin-bottom:8px"><div class="row gap" style="margin-bottom:8px"><span class="mut">Colour</span><input type="color" id="bcolor" value="${settings.brand?.color ?? "#ff5a36"}"><button class="btn sm" id="blogo">${icon("image", 14)} ${settings.brand?.logo ? "Change logo" : "Choose logo"}</button></div>
        <button class="btn" id="bwater" style="width:100%;margin-bottom:6px">Add logo watermark to the whole video</button><button class="btn" id="bintro" style="width:100%;margin-bottom:6px">Add intro title</button><button class="btn" id="boutro" style="width:100%">Add outro “thanks for watching”</button>`;
      $$("[data-el]", el).forEach((b) => (b.onclick = () => addElement(b.dataset.el)));
      $("#logo", el).onclick = addLogo;
      const brand = () => (settings.brand ??= { name: "", color: "#ff5a36", logo: "" });
      $("#bname", el).oninput = (e) => { brand().name = e.target.value; saveSettings("brand"); }; $("#bcolor", el).oninput = (e) => { brand().color = e.target.value; saveSettings("brand"); };
      $("#blogo", el).onclick = async () => { try { const f = await api.pickFile([{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }]); if (!f) return; brand().logo = await api.importAsset(typeof f === "string" ? f : f.path ?? f); saveSettings("brand"); renderLeft(); } catch (e) { toast(String(e), "err"); } };
      $("#bwater", el).onclick = () => { if (!brand().logo) return toast("Choose a logo first"); const total = Math.max(1, projectDuration(project)); const track = findSlot(project, "video", 0, total); commit(() => { const c = makeClip("image", { name: "Logo watermark", path: brand().logo, track, start: 0, dur: total, scale: 0.12, x: 0.42, y: -0.4, opacity: 0.85 }); project.clips.push(c); selId = c.id; }); };
      $("#bintro", el).onclick = () => { const b = brand(); commit(() => { const track = findSlot(project, "video", 0, 3); const c = makeClip("text", { name: "Intro", track, start: 0, dur: 3, text: b.name || "Your Channel", size: 150, color: b.color, bg: "", fadeIn: 0.5, fadeOut: 0.5 }); project.clips.push(c); selId = c.id; }); };
      $("#boutro", el).onclick = () => { const b = brand(), end = projectDuration(project); commit(() => { const track = findSlot(project, "video", end, 4); const c = makeClip("text", { name: "Outro", track, start: end, dur: 4, text: `Thanks for watching\n${b.name || ""}`, size: 100, color: "#ffffff", bg: b.color, fadeIn: 0.5, fadeOut: 0.5 }); project.clips.push(c); selId = c.id; }); };
    } else if (leftTab === "caps") {
      const c = sel(); const has = c && ["video", "audio"].includes(c.kind) && c.hasAudio;
      body.innerHTML = `<div class="grp" style="margin:0 0 8px">Captions</div><div class="seg" id="capst" style="width:100%">${[["classic", "Classic"], ["yellow", "Bold"], ["karaoke", "Word by word"], ["minimal", "Minimal"]].map(([k, n]) => `<button data-cs="${k}" class="${capStyle === k ? "on" : ""}" style="flex:1">${n}</button>`).join("")}</div>
        <button class="btn pri" id="gencap" style="width:100%;margin-top:10px" ${has ? "" : "disabled"}>${icon("sparkles", 16)} Generate captions from the selected clip</button>
        <div class="mut" style="font-size:12px;margin:6px 0 12px">${has ? "Runs offline on this PC." : "Select a clip that has speech on the timeline first."}</div>
        <button class="btn" id="srtbtn" style="width:100%">${icon("download", 15)} Export captions as SRT</button>
        <div class="grp" style="margin:18px 0 8px">Transcript</div><div id="tbox">${transcriptHtml(c)}</div>`;
      $$("[data-cs]", el).forEach((b) => (b.onclick = () => { capStyle = b.dataset.cs; renderLeft(); }));
      const g = $("#gencap", el); if (g) g.onclick = () => generateCaptions(sel());
      $("#srtbtn", el).onclick = async () => { const t = captionsSrt(); if (!t) return toast("Generate captions first"); try { const f = await api.writeText(`${project.name}.srt`, t); toast(`Saved ${f} to your library folder`, "ok"); api.reveal(f).catch(() => {}); } catch (e) { toast(String(e), "err"); } };
      $$(".tw", el).forEach((w) => (w.onclick = (e) => { const i = +w.dataset.w; wordSel = e.shiftKey && wordSel ? [wordSel[0], i] : [i, i]; $("#tbox", el).innerHTML = transcriptHtml(sel()); bindTranscript(); const t = sel().transcript[i]; preview.seek(sel().start + (t.t0 - sel().srcIn) / sel().speed); }));
      bindTranscript();
    } else if (leftTab === "looks") {
      const c = sel();
      body.innerHTML = looksGalleryHtml(gal.q);
      bindLooks(body, { sel, commit, toast, rerender: galRerender });
    } else {
      body.innerHTML = animGalleryHtml(gal.q);
      bindAnimGallery(body, { sel, commit, toast, project: () => project, rerender: galRerender });
    }
  }
  function bindTranscript() {
    $$(".tw", el).forEach((w) => (w.onclick = (e) => { const i = +w.dataset.w; wordSel = e.shiftKey && wordSel ? [wordSel[0], i] : [i, i]; $("#tbox", el).innerHTML = transcriptHtml(sel()); bindTranscript(); const c = sel(), t = c.transcript[i]; preview.seek(c.start + (t.t0 - c.srcIn) / c.speed); }));
    const cut = $("#cutw", el); if (cut) cut.onclick = () => { const c = sel(); if (!wordSel) return toast("Click a word (Shift-click for a range) first"); const a = c.transcript[Math.min(...wordSel)].t0, b = c.transcript[Math.max(...wordSel)].t1; commit(() => cutSource(c.path, c.track, a, b)); wordSel = null; renderLeft(); };
    const f = $("#cutf", el); if (f) f.onclick = () => { const c = sel(); const list = c.transcript.filter((w) => FILLERS.has(clean(w))).sort((x, y) => y.t0 - x.t0); if (!list.length) return toast("No filler words found"); commit(() => { for (const w of list) cutSource(c.path, c.track, w.t0, w.t1); }); toast(`Removed ${list.length} filler word${list.length > 1 ? "s" : ""}`, "ok"); renderLeft(); };
  }
  const mediaRow = (m) => `<div class="mrow" data-drag="m:${esc(m.path)}"><div class="mth">${m.kind === "audio" ? icon("music", 22) : m.kind === "image" ? `<img src="${api.srcPath(m.path)}" alt="">` : `<video src="${api.srcPath(m.path)}#t=0.2" muted preload="metadata"></video>`}</div><div class="mi"><b>${esc(m.name)}</b><small>${m.kind} · ${fmt(m.duration)}</small></div><button class="ibtn" data-addm="${esc(m.path)}" title="Add to timeline">${icon("plus", 16)}</button><button class="ibtn" data-rmm="${esc(m.path)}" title="Remove from bin">${icon("x", 15)}</button></div>`;
  const libRow = (m) => `<div class="mrow" data-drag="l:${esc(m.id)}"><div class="mth">${thumb(m, 46)}</div><div class="mi"><b>${esc(m.name)}</b><small>${m.kind === "video" ? "Recording" : "Screenshot"} · <span class="md">${m.kind === "video" ? "…" : "image"}</span></small></div><button class="ibtn" data-addl="${esc(m.id)}" title="Add to timeline">${icon("plus", 16)}</button></div>`;

  // ------------------------------------------------------------------ adding things to the timeline
  async function importFiles() {
    try {
      const picked = await api.pickFile([{ name: "Media", extensions: ["mp4", "mov", "mkv", "avi", "webm", "m4v", "gif", "png", "jpg", "jpeg", "webp", "bmp", "mp3", "wav", "m4a", "aac", "flac", "ogg"] }], true);
      if (!picked || (Array.isArray(picked) && !picked.length)) return;
      const paths = (Array.isArray(picked) ? picked : [picked]).map((p) => (typeof p === "string" ? p : p.path ?? p));
      const items = await api.studioImport(paths);
      if (!items.length) return toast("None of those file types are supported", "err");
      hist.push(project); for (const it of items) if (!project.media.some((m) => m.path === it.path)) project.media.push(it);
      saveSoon(); renderLeft(); toast(`Imported ${items.length} file${items.length > 1 ? "s" : ""}`, "ok");
    } catch (e) { toast(String(e), "err"); }
  }
  async function addLibraryItem(m) {
    if (!m) return;
    let dur = 5, hasAudio = false, w = 0, h = 0;
    if (m.kind === "video") { try { const pr = await api.probePath(m.path); dur = pr.duration || 5; hasAudio = pr.hasAudio; w = pr.width; h = pr.height; } catch { /* use defaults */ } }
    if (!project.media.some((x) => x.path === m.path)) project.media.push({ path: m.path, name: m.name, kind: m.kind === "image" ? "image" : "video", duration: m.kind === "image" ? 5 : dur, width: w, height: h, hasAudio });
    addMedia(project.media.find((x) => x.path === m.path));
    if (m.kind === "video") { try { const notes = await api.readNotes(m.id); for (const n of notes) project.markers.push({ t: n.t + preview.t, name: n.label }); if (notes.length) toast(`Imported ${notes.length} recording note${notes.length > 1 ? "s" : ""} as markers`, "ok"); } catch { /* none */ } }
    if (project.clips.length === 1 && w && h && project.width === 1920 && project.height === 1080) matchCanvas(w, h);
    renderLeft();
  }
  function matchCanvas(w, h) {
    const pick = CANVASES.find(([, , cw, ch]) => Math.abs(cw / ch - w / h) < 0.02) ?? null;
    if (pick) { project.width = pick[2]; project.height = pick[3]; $("#canvas", el).value = pick[0]; layoutPreview(); }
  }
  function addMedia(m, at = preview.t, trackId = null) {
    if (!m) return;
    const kind = m.kind;
    const dur = Math.max(0.5, m.duration || 5);
    hist.push(project);
    const lane = kind === "audio" ? "audio" : "video";
    const track = trackId ?? findSlot(project, lane, at, dur);
    const start = overlaps(project, track, at, dur) ? Math.max(at, trackEnd(project, track)) : at;
    const c = makeClip(kind, { name: m.name, path: m.path, track, start, dur, srcDur: kind === "image" ? 0 : m.duration, hasAudio: !!m.hasAudio });
    project.clips.push(c); selId = c.id; changed(); layoutPreview(); preview.seek(preview.t);
  }
  function addText(extra) {
    const dur = 4, track = findSlot(project, "video", preview.t, dur); hist.push(project);
    const c = makeClip("text", { name: "Text", track, start: preview.t, dur, ...extra }); project.clips.push(c); selId = c.id; rightTab = "text"; changed();
  }
  function addElement(kind) {
    const dur0 = 5, track = findSlot(project, "video", preview.t, dur0); hist.push(project);
    const base = { bar: { name: "Banner", color: "#ff5a36", w: 1, h: 0.14, y: 0.36 }, box: { name: "Box", color: "#4c8dff", w: 0.3, h: 0.3 }, dim: { name: "Dim", color: "#000000", w: 1, h: 1, opacity: 0.5 }, matte: { name: "Matte", color: "#101216", w: 1, h: 1 }, letterT: { name: "Letterbox top", color: "#000000", w: 1, h: 0.12, y: -0.44 }, letterB: { name: "Letterbox bottom", color: "#000000", w: 1, h: 0.12, y: 0.44 }, sideL: { name: "Side bar", color: "#ff5a36", w: 0.012, h: 1, x: -0.49 }, underline: { name: "Underline", color: "#ffd60a", w: 0.25, h: 0.008, y: 0.12 }, flash: { name: "White flash", color: "#ffffff", w: 1, h: 1, dur: 0.2 }, fade: { name: "Black fade", color: "#000000", w: 1, h: 1, opacity: 0.85 }, progress: { name: "Progress strip", color: "#2563eb", w: 1, h: 0.012, y: 0.494 }, spot: { name: "Highlight box", color: "#ffd60a", w: 0.3, h: 0.2, opacity: 0.28 } }[kind];
    const c = makeClip("shape", { track, start: preview.t, ...base, dur: base.dur ?? dur0 }); project.clips.push(c); selId = c.id; rightTab = "clip"; changed();
  }
  async function addLogo() {
    try {
      const f = await api.pickFile([{ name: "Images / animations", extensions: ["png", "jpg", "jpeg", "gif", "webp", "bmp"] }]);
      if (!f) return;
      const [it] = await api.studioImport([typeof f === "string" ? f : f.path ?? f]); if (!it) return;
      if (!project.media.some((m) => m.path === it.path)) project.media.push(it);
      const dur = it.kind === "video" ? it.duration : 6, track = findSlot(project, "video", preview.t, dur); hist.push(project);
      const c = makeClip(it.kind === "video" ? "video" : "image", { name: it.name, path: it.path, track, start: preview.t, dur, srcDur: it.kind === "video" ? it.duration : 0, hasAudio: false, scale: 0.22, x: 0.38, y: -0.36 });
      project.clips.push(c); selId = c.id; changed(); renderLeft();
    } catch (e) { toast(String(e), "err"); }
  }

  // ------------------------------------------------------------------ editing operations
  function splitAtPlayhead() {
    const t = preview.t, c = sel() && t > sel().start + 0.05 && t < clipEnd(sel()) - 0.05 ? sel() : project.clips.find((x) => t > x.start + 0.05 && t < clipEnd(x) - 0.05);
    if (!c) return toast("Move the playhead over a clip to split it");
    splitClip(c, t);
  }
  function splitClip(c, t) {
    commit(() => {
      const left = c.dur, cut = t - c.start; const b = { ...structuredClone(c), id: uid(), start: t, dur: left - cut, srcIn: c.srcIn + cut * c.speed, fadeIn: 0 };
      c.dur = cut; c.fadeOut = 0; project.clips.push(b); selId = b.id;
    });
  }
  function duplicateSel() {
    const c = sel(); if (!c) return;
    commit(() => { const track = findSlot(project, c.kind === "audio" ? "audio" : "video", clipEnd(c), c.dur); const n = { ...structuredClone(c), id: uid(), start: clipEnd(c), track }; project.clips.push(n); selId = n.id; });
  }
  function deleteSel(ripple) {
    const c = sel(); if (!c) return;
    commit(() => {
      project.clips = project.clips.filter((x) => x.id !== c.id);
      if (ripple) for (const x of project.clips) if (x.track === c.track && x.start >= clipEnd(c) - 0.001) x.start = Math.max(0, x.start - c.dur);
      selId = null;
    });
  }
  function addMarker() { commit(() => project.markers.push({ t: preview.t, name: "" })); }
  function crossfade(dip = false) {
    const c = sel(); if (!c) return toast("Select the first clip");
    const next = project.clips.filter((x) => x.track === c.track && x.start >= clipEnd(c) - 0.05).sort((a, b) => a.start - b.start)[0];
    if (!next) return toast("There is no clip after this one on the same track");
    const ov = dip ? 0 : Math.min(1, c.dur / 2, next.dur / 2);
    commit(() => {
      const fadeLen = dip ? 0.6 : ov; c.fadeOut = fadeLen; next.fadeIn = fadeLen;
      if (!dip) { next.start = clipEnd(c) - ov; if (overlaps(project, c.track, next.start, next.dur, next.id)) { next.track = findSlot(project, "video", next.start, next.dur, next.id); } }
    });
    toast(dip ? "Dip to black added" : "Cross-dissolve added", "ok");
  }

  // ================================================================== timeline
  const laneRows = () => project.tracks.map((t) => ({ t, h: t.kind === "video" ? 56 : 44 }));
  function renderTimeline() {
    const dur = Math.max(projectDuration(project) + 12, 30), width = Math.ceil(dur * pps);
    const rows = laneRows();
    $("#heads", el).innerHTML = `<div class="hrow ruler-h"></div>` + rows.map(({ t, h }) => `<div class="hrow" style="height:${h}px" data-track="${t.id}"><b>${esc(t.name)}</b><span class="th">${icon(t.kind === "video" ? "film" : "music", 13)}</span>
      <button class="ibtn sm ${t.muted ? "on" : ""}" data-tmute="${t.id}" title="${t.muted ? "Unmute" : "Mute"} track">${icon(t.muted ? "speakeroff" : "speaker", 14)}</button>${t.kind === "video" ? `<button class="ibtn sm ${t.hidden ? "on" : ""}" data-thide="${t.id}" title="Show / hide track">${icon(t.hidden ? "eyeoff" : "eye", 14)}</button>` : ""}</div>`).join("");
    let ticks = ""; const step = pps > 160 ? 1 : pps > 70 ? 2 : pps > 30 ? 5 : pps > 16 ? 10 : 30;
    for (let s = 0; s < dur; s += step) ticks += `<i style="left:${s * pps}px"><s>${fmt(s)}</s></i>`;
    const marks = project.markers.map((m, i) => `<u class="mk" data-mk="${i}" style="left:${m.t * pps}px" title="Marker ${i + 1} (double-click to remove)"></u>`).join("");
    let y = 26, lanes = "";
    const clipsHtml = rows.map(({ t, h }) => {
      const top = y; y += h + 4;
      lanes += `<div class="lane ${t.kind}" data-lane="${t.id}" style="top:${top}px;height:${h}px;width:${width}px"></div>`;
      return project.clips.filter((c) => c.track === t.id).map((c) => clipHtml(c, top, h)).join("");
    }).join("");
    $("#tlc", el).style.width = `${width}px`; $("#tlc", el).style.height = `${y + 10}px`;
    $("#tlc", el).innerHTML = `<div class="ruler2" id="ruler2" style="width:${width}px">${ticks}${marks}</div>${lanes}${clipsHtml}<div class="ph2" id="ph" style="left:${preview.t * pps}px"><i></i></div>`;
    bindTimeline(); fillThumbs();
    $$("[data-tmute]", el).forEach((b) => (b.onclick = () => commit(() => { const t = project.tracks.find((x) => x.id === b.dataset.tmute); t.muted = !t.muted; })));
    $$("[data-thide]", el).forEach((b) => (b.onclick = () => commit(() => { const t = project.tracks.find((x) => x.id === b.dataset.thide); t.hidden = !t.hidden; })));
    $$(".hrow[data-track]", el).forEach((r) => (r.oncontextmenu = (e) => { e.preventDefault(); const tid = r.dataset.track; contextMenu(e.clientX, e.clientY, [["Rename track", async () => { const t = project.tracks.find((x) => x.id === tid); const n = await promptDialog("Track name", t.name); if (n) commit(() => (t.name = n)); }, false, "edit"], ["Delete track and its clips", () => commit(() => { project.clips = project.clips.filter((c) => c.track !== tid); project.tracks = project.tracks.filter((x) => x.id !== tid); }), true, "trash"]]); }));
  }
  function clipHtml(c, top, h) {
    const w = Math.max(3, c.dur * pps), color = KIND_COLOR[c.kind] ?? "#555";
    const label = c.kind === "text" ? (c.text || "Text").split("\n")[0] : c.name || c.kind;
    return `<div class="tc ${c.id === selId ? "on" : ""} k-${c.kind}" data-clip="${c.id}" style="left:${c.start * pps}px;top:${top}px;width:${w}px;height:${h}px;--kc:${color}">
      <span class="tlab">${esc(label)}${c.speed !== 1 ? ` <em>${c.speed}×</em>` : ""}</span>
      ${c.fadeIn > 0.01 ? `<i class="fin" style="width:${c.fadeIn * pps}px"></i>` : ""}${c.fadeOut > 0.01 ? `<i class="fout" style="width:${c.fadeOut * pps}px"></i>` : ""}
      <u class="h l" data-edge="l"></u><u class="h r" data-edge="r"></u></div>`;
  }
  async function fillThumbs() {
    for (const c of project.clips) {
      if (!c.path || !["video", "audio"].includes(c.kind) || !alive) continue;
      const node = $(`[data-clip="${c.id}"]`, el); if (!node) continue;
      const isAudio = c.kind === "audio";
      const cache = isAudio ? waves : strips;
      let url = cache.get(c.path);
      if (url === undefined) { cache.set(c.path, null); try { url = isAudio ? await api.wavePath(c.path, "#7fe2b8") : await api.stripPath(c.path, 24); cache.set(c.path, url ?? false); if (alive) { fillThumbs(); } } catch { cache.set(c.path, false); } continue; }
      if (!url) continue;
      const span = c.dur * c.speed, den = Math.max(0.001, (c.srcDur || span) - span);
      node.style.backgroundImage = `url("${api.srcPath(url)}")`; node.style.backgroundSize = `${((c.srcDur || span) / span) * 100}% 100%`; node.style.backgroundPosition = `${(c.srcIn / den) * 100}% 0`;
      node.classList.add(isAudio ? "wavebg" : "stripbg");
    }
    // waveform for video clips too (thin bar at the bottom) is skipped to keep the timeline light
  }

  function snapT(t, exclude) {
    if (!snapOn) return t;
    const cands = [0, preview.t, ...project.markers.map((m) => m.t)];
    for (const c of project.clips) if (c.id !== exclude) { cands.push(c.start, clipEnd(c)); }
    let best = t, d = 8 / pps;
    for (const x of cands) if (Math.abs(x - t) < d) { best = x; d = Math.abs(x - t); }
    return best;
  }
  const trackAtY = (y) => { let top = 26; for (const { t, h } of laneRows()) { if (y >= top && y < top + h + 4) return t; top += h + 4; } return null; };
  function bindTimeline() {
    const tlc = $("#tlc", el);
    const posX = (e) => e.clientX - tlc.getBoundingClientRect().left, posY = (e) => e.clientY - tlc.getBoundingClientRect().top;
    // scrubbing on the ruler
    $("#ruler2", el).onmousedown = (e) => {
      const was = preview.playing; if (was) { preview.pause(); $("#play", el).innerHTML = icon("play", 18); }
      const mv = (ev) => preview.seek(Math.max(0, posX(ev) / pps)); mv(e);
      const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); }; addEventListener("mousemove", mv); addEventListener("mouseup", up); e.preventDefault();
    };
    $$(".mk", el).forEach((m) => (m.ondblclick = () => commit(() => project.markers.splice(+m.dataset.mk, 1))));
    // lanes: click moves the playhead and clears the selection
    $$(".lane", el).forEach((l) => (l.onmousedown = (e) => { if (e.target !== l) return; selId = null; preview.seek(Math.max(0, posX(e) / pps)); renderTimeline(); renderRight(); }));
    $$(".tc", el).forEach((n) => (n.onmousedown = (e) => {
      const c = project.clips.find((x) => x.id === n.dataset.clip); if (!c || e.button !== 0) return;
      if (tool === "razor") { splitClip(c, snapT(posX(e) / pps, c.id)); return; }
      selId = c.id; $$(".tc", el).forEach((x) => x.classList.toggle("on", x === n)); renderRight();
      const edge = e.target.dataset.edge, startX = e.clientX, startY = e.clientY, orig = { ...c, crop: [...c.crop] };
      let moved = false;
      const mv = (ev) => {
        const dx = (ev.clientX - startX) / pps;
        if (!moved && Math.abs(ev.clientX - startX) < 3 && Math.abs(ev.clientY - startY) < 3) return;
        if (!moved) { hist.push(project); moved = true; }
        if (edge === "l") {
          let ns = snapT(orig.start + dx, c.id); ns = Math.max(0, Math.min(ns, clipEnd(orig) - 0.1));
          const delta = ns - orig.start, nsrc = orig.srcIn + delta * orig.speed;
          if (["video", "audio"].includes(c.kind) && nsrc < 0) { ns = orig.start - orig.srcIn / orig.speed; }
          const d2 = ns - orig.start; c.start = ns; c.dur = orig.dur - d2; c.srcIn = ["video", "audio"].includes(c.kind) ? orig.srcIn + d2 * orig.speed : 0;
        } else if (edge === "r") {
          let ne = snapT(clipEnd(orig) + dx, c.id); let nd = Math.max(0.1, ne - orig.start);
          if (["video", "audio"].includes(c.kind) && c.srcDur) nd = Math.min(nd, (c.srcDur - orig.srcIn) / orig.speed);
          c.dur = nd;
        } else {
          let ns = Math.max(0, snapT(orig.start + dx, c.id)); const ne = snapT(ns + c.dur, c.id); if (snapOn && ne !== ns + c.dur && Math.abs(ne - (ns + c.dur)) < 8 / pps) ns = ne - c.dur;
          const tr = trackAtY(posY(ev)); const lane = c.kind === "audio" ? "audio" : "video";
          let target = c.track; if (tr && tr.kind === lane && !overlaps(project, tr.id, ns, c.dur, c.id)) target = tr.id;
          if (!overlaps(project, target, ns, c.dur, c.id)) { c.start = ns; c.track = target; }
        }
        changed(false); renderTimeline();
      };
      const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); if (moved) { changed(); } };
      addEventListener("mousemove", mv); addEventListener("mouseup", up); e.preventDefault();
    }));
    $$(".tc", el).forEach((n) => (n.oncontextmenu = (e) => {
      e.preventDefault(); const c = project.clips.find((x) => x.id === n.dataset.clip); selId = c.id; renderTimeline(); renderRight();
      contextMenu(e.clientX, e.clientY, [["Split at playhead", splitAtPlayhead, false, "scissors"], ["Duplicate", duplicateSel, false, "copy"], ["-"], ["Delete", () => deleteSel(false), true, "trash"], ["Ripple delete (close the gap)", () => deleteSel(true), true, "trash"]]);
    }));
    // drop media from the bin
    const sc = $("#scroll", el);
    sc.ondragover = (e) => e.preventDefault();
    sc.ondrop = (e) => {
      e.preventDefault(); const d = e.dataTransfer.getData("text/plain"); if (!d) return;
      const t = Math.max(0, (e.clientX - tlc.getBoundingClientRect().left) / pps), tr = trackAtY(e.clientY - tlc.getBoundingClientRect().top);
      (async () => {
        if (d.startsWith("m:")) { const m = project.media.find((x) => x.path === d.slice(2)); addMedia(m, t, tr && tr.kind === (m.kind === "audio" ? "audio" : "video") ? tr.id : null); }
        else if (d.startsWith("l:")) { const lib = (await api.list()).find((m) => m.id === d.slice(2)); if (lib) { preview.t = t; await addLibraryItem(lib); } }
      })();
    };
  }

  // ================================================================== inspector
  const rs = (k, label, min, max, step, unit = "", get = (c) => (c.keys?.[k]?.length ? kv(c.keys[k], preview.t - c.start, c[k]) : c[k]), scale = 1) => `<div class="if"><label>${label}</label><input type="range" min="${min * scale}" max="${max * scale}" step="${step * scale}" value="${+(get(sel()) * scale).toFixed(3)}" data-cp="${k}" data-sc="${scale}"><span class="val" data-u="${unit}">${+(get(sel()) * scale).toFixed(2)}${unit}</span></div>`;
  const sw2 = (k, label) => `<div class="if"><label>${label}</label><button class="sw ${sel()[k] ? "on" : ""}" data-cptoggle="${k}"></button></div>`;
  function renderRight() {
    const box = $("#right", el); const c = sel();
    if (!c) {
      box.innerHTML = `<div class="ipanel"><h3>Project</h3><div class="if"><label>Duration</label><b>${fmtTC(projectDuration(project), project.fps)}</b></div><div class="if"><label>Canvas</label><b>${project.width} × ${project.height}</b></div>
        <div class="if"><label>Background</label><input type="color" id="pbg" value="${project.bg}"></div>
        <div class="hint">Select a clip on the timeline to edit its position, size, colour, speed, audio and animation. Press <span class="k">Space</span> to play, <span class="k">S</span> to split, <span class="k">Del</span> to delete.</div></div>`;
      $("#pbg", el).oninput = (e) => { project.bg = e.target.value; preview.draw(); saveSoon(); }; return;
    }
    const tabs = c.kind === "text" ? [["text", "Text"], ["clip", "Layout"], ["anim", "Animate"]] : c.kind === "shape" ? [["clip", "Shape"], ["anim", "Animate"]]
      : c.kind === "audio" ? [["audio", "Audio"], ["clip", "Timing"]] : [["clip", "Layout"], ["color", "Colour"], ...(c.kind === "video" ? [["audio", "Audio"]] : []), ["anim", "Animate"]];
    if (!tabs.some(([k]) => k === rightTab)) rightTab = tabs[0][0];
    const timing = `<div class="if"><label>Start</label><input class="in n" type="number" step="0.1" min="0" value="${c.start.toFixed(2)}" data-cpn="start"></div><div class="if"><label>Duration</label><input class="in n" type="number" step="0.1" min="0.1" value="${c.dur.toFixed(2)}" data-cpn="dur"></div>`;
    let body = "";
    if (rightTab === "text") body = `<textarea class="in" rows="3" data-cps="text">${esc(c.text)}</textarea><div class="if"><label>Font</label><select data-cps="font">${FONTS.map((f) => `<option ${f === c.font ? "selected" : ""}>${f}</option>`).join("")}</select></div>${rs("size", "Size", 16, 400, 2, " px")}
      <div class="if"><label>Colour</label><input type="color" data-cps="color" value="${c.color}"></div><div class="if"><label>Background</label><div class="row gap"><input type="color" data-cps="bg" value="${c.bg || "#000000"}"><button class="btn sm ${c.bg ? "" : "on"}" data-cpclear="bg">None</button></div></div>${sw2("bold", "Bold")}${sw2("shadow", "Shadow")}`;
    else if (rightTab === "color") body = `<div class="grp" style="margin:0 0 6px">Blend &amp; green screen</div>
      <div class="if"><label>Blend mode</label><select data-cpsel="blend">${Object.entries(BLENDS).map(([v, l]) => `<option value="${v}" ${(c.blend || "normal") === v ? "selected" : ""}>${l}</option>`).join("")}</select></div>
      <div class="if"><label>Chroma key</label><button class="sw ${c.fx.chromaOn ? "on" : ""}" data-chroma="on"></button></div>
      ${c.fx.chromaOn ? `<div class="if"><label>Key colour</label><input type="color" data-chroma="color" value="${c.fx.chromaColor || "#00ff00"}"><button class="btn sm" data-chroma="green">Green</button><button class="btn sm" data-chroma="blue">Blue</button></div>
      <div class="if"><label>Tolerance</label><input type="range" min="0.02" max="0.8" step="0.01" value="${c.fx.chromaSim}" data-chroma="sim"><span class="val">${Math.round(c.fx.chromaSim * 100)}%</span></div>
      <div class="if"><label>Edge softness</label><input type="range" min="0" max="0.5" step="0.01" value="${c.fx.chromaBlend}" data-chroma="blend"><span class="val">${Math.round(c.fx.chromaBlend * 100)}%</span></div>` : ""}
      <div class="grp" style="margin:12px 0 6px">Looks</div><div class="fxp">${Object.entries(FX_PRESETS).map(([k, [n]]) => `<button class="btn sm" data-fxp="${k}">${n}</button>`).join("")}</div>
      ${rs("brightness", "Brightness", -60, 60, 1, "", (x) => x.fx.brightness).replace('data-cp="brightness"', 'data-cpf="brightness"')}${rs("contrast", "Contrast", 40, 180, 1, "%", (x) => x.fx.contrast).replace('data-cp="contrast"', 'data-cpf="contrast"')}
      ${rs("saturation", "Saturation", 0, 220, 1, "%", (x) => x.fx.saturation).replace('data-cp="saturation"', 'data-cpf="saturation"')}${rs("hue", "Hue", -180, 180, 1, "°", (x) => x.fx.hue).replace('data-cp="hue"', 'data-cpf="hue"')}
      ${rs("blur", "Blur", 0, 30, 0.5, " px", (x) => x.fx.blur).replace('data-cp="blur"', 'data-cpf="blur"')}${rs("sepia", "Sepia", 0, 100, 1, "%", (x) => x.fx.sepia).replace('data-cp="sepia"', 'data-cpf="sepia"')}
      ${rs("vignette", "Vignette", 0, 100, 1, "%", (x) => x.fx.vignette).replace('data-cp="vignette"', 'data-cpf="vignette"')}${rs("sharpen", "Sharpen", 0, 100, 1, "%", (x) => x.fx.sharpen ?? 0).replace('data-cp="sharpen"', 'data-cpf="sharpen"')}${rs("grain", "Film grain", 0, 60, 1, "", (x) => x.fx.grain ?? 0).replace('data-cp="grain"', 'data-cpf="grain"')}${rs("rgbsplit", "RGB split (glitch)", 0, 20, 1, " px", (x) => x.fx.rgbsplit ?? 0).replace('data-cp="rgbsplit"', 'data-cpf="rgbsplit"')}<div class="if"><label>Invert colours</label><button class="sw ${c.fx.invert ? "on" : ""}" data-cpfinv="1"></button></div><div class="if"><label>Black & white</label><button class="sw ${c.fx.gray ? "on" : ""}" data-cpfgray="1"></button></div>`;
    else if (rightTab === "audio") body = `${rs("volume", "Volume", 0, 3, 0.05, "×")}${sw2("muted", "Mute clip")}${rs("fadeIn", "Fade in", 0, 5, 0.1, " s")}${rs("fadeOut", "Fade out", 0, 5, 0.1, " s")}${c.kind !== "image" ? rs("speed", "Speed", 0.25, 4, 0.05, "×") : ""}${c.hasAudio ? `<div class="grp" style="margin:12px 0 4px">Voice & dynamics (applied on export)</div>${[["voice", "Voice enhance (de-noise + EQ + compress)"], ["gate", "Noise gate"], ["compress", "Compressor"], ["duck", "Music: dip under other audio"]].map(([k, n]) => `<div class="if"><label style="width:auto;flex:1">${n}</label><button class="sw ${c.afx?.[k] ? "on" : ""}" data-afxt="${k}"></button></div>`).join("")}<div class="if"><label>Bass</label><input type="range" min="-12" max="12" step="1" value="${c.afx?.bass ?? 0}" data-afxr="bass"><span class="val">${c.afx?.bass ?? 0} dB</span></div><div class="if"><label>Treble</label><input type="range" min="-12" max="12" step="1" value="${c.afx?.treble ?? 0}" data-afxr="treble"><span class="val">${c.afx?.treble ?? 0} dB</span></div><div class="grp" style="margin:12px 0 4px">Smart cut</div><button class="btn sm" data-silence="1">${icon("scissors", 14)} Remove silences</button><div class="hint" style="margin-top:6px">Finds pauses longer than 0.6 s and cuts them out.</div>` : '<div class="hint">This clip has no audio track.</div>'}${timing}`;
    else if (rightTab === "anim") body = `${rs("fadeIn", "Fade in", 0, 5, 0.1, " s")}${rs("fadeOut", "Fade out", 0, 5, 0.1, " s")}<div class="if"><label>Entrance</label><select data-cpsel="animIn"><option value="none">None</option><optgroup label="Slide">${[["slide-left", "Slide from left"], ["slide-right", "Slide from right"], ["slide-up", "Slide from bottom"], ["slide-down", "Slide from top"]].map(([v, l]) => `<option value="${v}" ${c.animIn === v ? "selected" : ""}>${l}</option>`).join("")}</optgroup><optgroup label="Motion">${Object.entries(ANIM_IN).map(([v, l]) => `<option value="${v}" ${c.animIn === v ? "selected" : ""}>${l}</option>`).join("")}</optgroup></select></div><div class="if"><label>Motion loop</label><select data-cpsel="animLoop">${Object.entries(ANIM_LOOP).map(([v, l]) => `<option value="${v}" ${(c.animLoop ?? "none") === v ? "selected" : ""}>${l}</option>`).join("")}</select></div><div class="if"><label>Exit</label><select data-cpsel="animOut"><option value="none">None</option>${Object.entries(ANIM_OUT).map(([v, l]) => `<option value="${v}" ${c.animOut === v ? "selected" : ""}>${l}</option>`).join("")}</select></div>
      <div class="grp" style="margin:14px 0 6px">Transition from previous clip</div><div class="fxp">${Object.entries(TRANSITIONS).map(([k, n]) => `<button class="btn sm" data-trans="${k}">${n}</button>`).join("")}<button class="btn sm" data-trans="">Clear</button></div><div class="mut" style="font-size:11px;margin-top:4px">Works when this clip starts right where another one ends on the same track.</div>`;
    else if (c.kind === "shape") body = `<div class="if"><label>Colour</label><input type="color" data-cps="color" value="${c.color}"></div>${rs("w", "Width", 0.02, 1, 0.01, "%", (x) => x.w, 100)}${rs("h", "Height", 0.02, 1, 0.01, "%", (x) => x.h, 100)}${rs("x", "Position X", -0.6, 0.6, 0.005, "%", (x) => x.x, 100)}${rs("y", "Position Y", -0.6, 0.6, 0.005, "%", (x) => x.y, 100)}${rs("opacity", "Opacity", 0, 1, 0.01, "%", (x) => x.opacity, 100)}${rs("rotation", "Rotation", -180, 180, 1, "°")}${timing}`;
    else body = `${rs("x", "Position X", -0.6, 0.6, 0.005, "%", (x) => x.x, 100)}${rs("y", "Position Y", -0.6, 0.6, 0.005, "%", (x) => x.y, 100)}${c.kind !== "text" ? rs("scale", "Scale", 0.05, 4, 0.01, "%", (x) => x.scale, 100) : ""}${rs("rotation", "Rotation", -180, 180, 1, "°")}${rs("opacity", "Opacity", 0, 1, 0.01, "%", (x) => x.opacity, 100)}
      ${c.kind !== "text" ? `<div class="if"><label>Flip</label><button class="sw ${c.flipH ? "on" : ""}" data-cptoggle="flipH"></button></div>` : ""}${["video", "image"].includes(c.kind) ? `<div class="grp" style="margin:10px 0 4px">Crop</div>${["Left", "Top", "Right", "Bottom"].map((n, i) => `<div class="if"><label>${n}</label><input type="range" min="0" max="0.45" step="0.01" value="${c.crop[i]}" data-cpcrop="${i}"><span class="val">${Math.round(c.crop[i] * 100)}%</span></div>`).join("")}` : ""}
      ${c.kind === "video" ? `<div class="grp" style="margin:12px 0 4px">Speed</div>` + rs("speed", "Speed", 0.25, 4, 0.05, "×") + `<div class="grp" style="margin:12px 0 4px">Speed ramp <span class="mut" style="text-transform:none;letter-spacing:0">edit the curve in the Speed tab below</span></div><div class="fxp">${Object.entries(RAMPS).map(([k, [n]]) => `<button class="btn sm" data-ramp="${k}">${n}</button>`).join("")}<button class="btn sm ghost" data-ramp="">Clear ramp</button></div>` : ""}
      ${["video", "image"].includes(c.kind) ? `<div class="grp" style="margin:12px 0 4px">Mask</div>
      <div class="if"><label>Shape</label><select data-mk="shape">${[["", "None"], ["rect", "Rectangle"], ["ellipse", "Ellipse / circle"], ["squircle", "Rounded"]].map(([v, l]) => `<option value="${v}" ${(c.mask?.shape ?? "") === v ? "selected" : ""}>${l}</option>`).join("")}</select></div>
      ${c.mask?.shape ? [["x", "Centre X", 0, 1], ["y", "Centre Y", 0, 1], ["w", "Width", 0.05, 1.5], ["h", "Height", 0.05, 1.5], ["feather", "Feather", 0, 1]].map(([k, n, lo, hi]) => `<div class="if"><label>${n}</label><input type="range" min="${lo}" max="${hi}" step="0.01" value="${c.mask[k]}" data-mkr="${k}"><span class="val">${Math.round(c.mask[k] * 100)}%</span></div>`).join("") + `<div class="if"><label>Invert</label><button class="sw ${c.mask.invert ? "on" : ""}" data-mk="invert"></button></div>` : ""}` : ""}${timing}
      <div class="grp" style="margin:14px 0 6px">Keyframes <span class="mut" style="text-transform:none;letter-spacing:0">at the playhead</span></div>
      ${[["x", "Position X"], ["y", "Position Y"], ["scale", "Scale"], ["rotation", "Rotation"], ["opacity", "Opacity"]].map(([k, n]) => `<div class="if kfrow"><label>${n}</label><span class="mut kfc">${c.keys?.[k]?.length ?? 0} key${(c.keys?.[k]?.length ?? 0) === 1 ? "" : "s"}</span><button class="btn sm" data-kfadd="${k}" title="Add or update a keyframe at the playhead with the current value">${icon("plus", 12)} Key</button><button class="btn sm ghost" data-kfclr="${k}">Clear</button></div>`).join("")}
      <div class="grp" style="margin:14px 0 6px">Curve editor</div>${graphHtml(c, gProp, gSel)}
      ${c.kind === "video" ? `<div class="row gap" style="margin-top:8px"><button class="btn sm" data-autozoom="1">${icon("magnify", 14)} Auto-zoom on clicks</button></div><div class="hint" style="margin-top:6px">Uses the cursor and click data recorded with this video to zoom in on what you clicked.</div>` : ""}
      <div class="row gap" style="margin-top:10px"><button class="btn sm" data-reset="1">Reset transform</button></div>`;
    box.innerHTML = `<div class="ipanel"><div class="row" style="margin-bottom:8px"><h3 style="margin:0">${esc(c.name || c.kind)}</h3><span class="sp mut" style="font-size:12px">${c.kind}</span></div><div class="tabs sm">${tabs.map(([k, l]) => `<button data-rt="${k}" class="${rightTab === k ? "on" : ""}">${l}</button>`).join("")}</div>${body}</div>`;
    bindRight(c);
    try { enhanceInspector(box, c, rightTab); } catch (err) { window.__ierr = String(err.stack ?? err); }
  }
  function bindRight(c) {
    $$("[data-rt]", el).forEach((b) => (b.onclick = () => { rightTab = b.dataset.rt; renderRight(); }));
    const first = () => { if (!first.done) { hist.push(project); first.done = true; } };
    $$("[data-cp]", el).forEach((r) => { r.onpointerdown = () => { first.done = false; first(); }; r.oninput = () => {
      const k = r.dataset.cp, sc = +r.dataset.sc || 1; const val = +r.value / sc;
      if (c.keys?.[k]?.length) { const lt = Math.max(0, preview.t - c.start); const arr = c.keys[k]; const ex = arr.find((q) => Math.abs(q.t - lt) < 0.02); if (ex) ex.v = val; else arr.push({ t: lt, v: val }); } else c[k] = val; const v = r.parentElement.querySelector(".val"); if (v) v.textContent = +(+r.value).toFixed(2) + v.dataset.u;
      if (k === "speed") { c.dur = Math.max(0.1, (c.dur * (c._sp ?? c.speed)) / c.speed); } c._sp = c.speed;
      changed(false); if (["speed", "fadeIn", "fadeOut"].includes(k)) renderTimeline();
    }; });
    $$("[data-cpf]", el).forEach((r) => { r.onpointerdown = () => hist.push(project); r.oninput = () => { c.fx[r.dataset.cpf] = +r.value; const v = r.parentElement.querySelector(".val"); if (v) v.textContent = r.value + v.dataset.u; preview.draw(); saveSoon(); }; });
    $$("[data-cpfinv]", el).forEach((b) => (b.onclick = () => commit(() => (c.fx.invert = !c.fx.invert))));
    $$("[data-cpfgray]", el).forEach((b) => (b.onclick = () => commit(() => (c.fx.gray = !c.fx.gray))));
    $$("[data-fxp]", el).forEach((b) => (b.onclick = () => commit(() => { const ch = { chromaOn: c.fx.chromaOn, chromaColor: c.fx.chromaColor, chromaSim: c.fx.chromaSim, chromaBlend: c.fx.chromaBlend }; c.fx = { ...FX_PRESETS[b.dataset.fxp][1], ...ch }; })));
    $$("[data-cpn]", el).forEach((i) => (i.onchange = () => commit(() => { const k = i.dataset.cpn; c[k] = Math.max(k === "dur" ? 0.1 : 0, +i.value); })));
    $$("[data-cps]", el).forEach((i) => { i.onfocus = () => hist.push(project); i.oninput = () => { c[i.dataset.cps] = i.value; if (i.dataset.cps === "text") renderTimeline(); preview.draw(); saveSoon(); }; });
    $$("[data-cpclear]", el).forEach((b) => (b.onclick = () => commit(() => (c[b.dataset.cpclear] = ""))));
    $$("[data-cptoggle]", el).forEach((b) => (b.onclick = () => commit(() => (c[b.dataset.cptoggle] = !c[b.dataset.cptoggle]))));
    $$("[data-ramp]", el).forEach((b) => (b.onclick = () => commit(() => { c.keys ??= { x: [], y: [], scale: [], rotation: [], opacity: [] }; const k = b.dataset.ramp; c.keys.speed = k ? RAMPS[k][1](c.dur).map(([t, v]) => ({ t: +t.toFixed(3), v })) : []; if (k) gProp = "speed"; preview.seek(preview.t); })));
    $$("[data-mk]", el).forEach((b) => {
      const k = b.dataset.mk;
      if (k === "shape") b.onchange = () => commit(() => { c.mask = { shape: b.value, x: 0.5, y: 0.5, w: 0.6, h: 0.6, feather: 0.1, invert: false, ...(c.mask?.shape ? c.mask : {}), shape: b.value }; });
      else b.onclick = () => commit(() => (c.mask.invert = !c.mask.invert));
    });
    $$("[data-mkr]", el).forEach((r) => { r.onpointerdown = () => hist.push(project); r.oninput = () => { c.mask[r.dataset.mkr] = +r.value; r.parentElement.querySelector(".val").textContent = Math.round(r.value * 100) + "%"; preview.draw(); saveSoon(); }; });
    $$("[data-chroma]", el).forEach((b) => {
      const k = b.dataset.chroma;
      if (k === "on") b.onclick = () => commit(() => (c.fx.chromaOn = !c.fx.chromaOn));
      else if (k === "green" || k === "blue") b.onclick = () => commit(() => (c.fx.chromaColor = k === "green" ? "#00ff00" : "#0000ff"));
      else { b.onpointerdown = () => hist.push(project); b.oninput = () => { const v = k === "color" ? b.value : +b.value; c.fx[k === "color" ? "chromaColor" : k === "sim" ? "chromaSim" : "chromaBlend"] = v; const val = b.parentElement.querySelector(".val"); if (val) val.textContent = Math.round(v * 100) + "%"; preview.draw(); saveSoon(); }; }
    });
    $$("[data-trans]", el).forEach((b) => (b.onclick = () => { const k = b.dataset.trans; hist.push(project); if (!k) { c.animIn = "none"; c.animOut = "none"; c.fadeIn = 0; c.fadeOut = 0; changed(); return; } if (!applyTransition(project, c, k)) { toast("Put this clip right after another clip on the same track first"); return; } changed(); preview.seek(Math.max(0, c.start - 0.3)); }));
    $$("[data-cpsel]", el).forEach((sl) => (sl.onchange = () => commit(() => (c[sl.dataset.cpsel] = sl.value))));
    $$("[data-cpseg]", el).forEach((b) => (b.onclick = () => commit(() => { const [k, v] = b.dataset.cpseg.split("="); c[k] = v; })));
    $$("[data-cpcrop]", el).forEach((r) => { r.onpointerdown = () => hist.push(project); r.oninput = () => { c.crop[+r.dataset.cpcrop] = +r.value; r.parentElement.querySelector(".val").textContent = Math.round(r.value * 100) + "%"; preview.draw(); saveSoon(); }; });
    $$("[data-silence]", el).forEach((b) => (b.onclick = async () => {
      b.disabled = true; b.textContent = "Analysing…";
      try {
        const sil = await api.detectSilence(c.path, -35, 0.6);
        const lo = c.srcIn, hi = c.srcIn + c.dur * c.speed; let keep = [], cur = lo;
        for (const [a, z] of sil) { if (z <= lo || a >= hi) continue; if (a > cur + 0.1) keep.push([cur, Math.min(a, hi)]); cur = Math.max(cur, Math.min(z, hi)); }
        if (cur < hi - 0.1) keep.push([cur, hi]);
        if (!keep.length || (keep.length === 1 && keep[0][0] <= lo + 0.02 && keep[0][1] >= hi - 0.02)) { toast("No silences found"); renderRight(); return; }
        commit(() => {
          const total = keep.reduce((x, [a, z]) => x + (z - a) / c.speed, 0), delta = c.dur - total; let t = c.start;
          project.clips = project.clips.filter((x) => x.id !== c.id);
          for (const x of project.clips) if (x.track === c.track && x.start >= clipEnd(c) - 0.001) x.start = Math.max(0, x.start - delta);
          for (const [a, z] of keep) { project.clips.push({ ...structuredClone(c), id: uid(), start: t, srcIn: a, dur: (z - a) / c.speed, fadeIn: 0, fadeOut: 0 }); t += (z - a) / c.speed; }
          selId = null;
        });
        toast(`Removed ${(c.dur - keep.reduce((x, [a, z]) => x + (z - a) / c.speed, 0)).toFixed(1)} s of silence`, "ok");
      } catch (e) { toast(String(e), "err"); renderRight(); }
    }));
    try { mountGraph($("#right", el), { c, getProp: () => gProp, setProp: (v) => (gProp = v), getSel: () => gSel, setSel: (v) => (gSel = v), commit: (fn) => commit(fn), begin: () => hist.push(project), live: () => { preview.draw(); saveSoon(); }, rerender: () => renderRight(), now: () => preview.t }); } catch (err) { window.__gerr = String(err.stack ?? err); }
    $$("[data-kfadd]", el).forEach((b) => (b.onclick = () => commit(() => {
      const k = b.dataset.kfadd, lt = Math.max(0, +(preview.t - c.start).toFixed(3)); c.keys ??= { x: [], y: [], scale: [], rotation: [], opacity: [] };
      const cur = c.keys[k].length ? kv(c.keys[k], lt, c[k]) : c[k];
      if (!c.keys[k].length && lt > 0.05) c.keys[k].push({ t: 0, v: c[k] }); // keep the start value so the animation begins from it
      const ex = c.keys[k].find((q) => Math.abs(q.t - lt) < 0.02); if (ex) ex.v = cur; else c.keys[k].push({ t: lt, v: cur });
    })));
    $$("[data-kfclr]", el).forEach((b) => (b.onclick = () => commit(() => (c.keys[b.dataset.kfclr] = []))));
    $$("[data-afxt]", el).forEach((b) => (b.onclick = () => commit(() => { c.afx ??= {}; c.afx[b.dataset.afxt] = !c.afx[b.dataset.afxt]; })));
    $$("[data-afxr]", el).forEach((r) => { r.onpointerdown = () => hist.push(project); r.oninput = () => { c.afx ??= {}; c.afx[r.dataset.afxr] = +r.value; r.parentElement.querySelector(".val").textContent = `${r.value} dB`; saveSoon(); }; });
    $$("[data-autozoom]", el).forEach((b) => (b.onclick = async () => {
      b.disabled = true; b.textContent = "Reading cursor data…";
      try {
        const id = c.path.split(/[\\/]/).pop(); const log = await api.readCursor(id);
        if (!log.length) { toast("This video has no recorded cursor data (record it with AnyRec first)", "err"); renderRight(); return; }
        const level = Math.max(1.2, settings.fx?.zoomLevel ?? 1.8), lo = c.srcIn, hi = c.srcIn + c.dur * c.speed;
        const pts = log.map(([t, x, y, d]) => ({ t: t / 1000, x, y, d })).filter((p) => p.t >= lo - 1 && p.t <= hi + 1);
        const clicks = []; let was = 0; for (const p of pts) { if (p.d && !was && p.t >= lo && p.t <= hi) clicks.push(p.t); was = p.d; }
        if (!clicks.length) { toast("No clicks were found in this part of the video"); renderRight(); return; }
        const groups = []; for (const t of clicks) { const g = groups[groups.length - 1]; if (g && t - g.end < 2.2) g.end = t; else groups.push({ start: t, end: t }); }
        const at = (t) => { let best = pts[0]; for (const p of pts) { if (Math.abs(p.t - t) < Math.abs(best.t - t)) best = p; } return best; };
        const sc = [], kx = [], ky = [], clampP = (v, s2) => Math.max(-(s2 - 1) / 2, Math.min((s2 - 1) / 2, v));
        const put = (srcT, z) => { const lt = (srcT - lo) / c.speed; if (lt < 0 || lt > c.dur) return; const p = at(srcT); sc.push({ t: +lt.toFixed(3), v: +z.toFixed(4) }); kx.push({ t: +lt.toFixed(3), v: +clampP(-(p.x - 0.5) * z, z).toFixed(4) }); ky.push({ t: +lt.toFixed(3), v: +clampP(-(p.y - 0.5) * z, z).toFixed(4) }); };
        for (const g of groups) {
          const a = Math.max(lo, g.start - 0.5), b2 = a + 0.7, e0 = g.end + 1.3, e1 = e0 + 0.7;
          for (let i = 0; i <= 6; i++) put(a + ((b2 - a) * i) / 6, 1 + (level - 1) * smooth(i / 6));
          for (let tt = b2 + 0.25; tt < e0; tt += 0.25) put(tt, level);
          for (let i = 0; i <= 6; i++) put(e0 + ((e1 - e0) * i) / 6, level - (level - 1) * smooth(i / 6));
        }
        commit(() => { c.keys = { ...(c.keys ?? {}), scale: sc, x: kx, y: ky }; });
        toast(`Added ${groups.length} smart zoom${groups.length > 1 ? "s" : ""}`, "ok");
      } catch (e) { toast(String(e), "err"); renderRight(); }
    }));
    $$("[data-reset]", el).forEach((b) => (b.onclick = () => commit(() => Object.assign(c, { x: 0, y: 0, scale: 1, rotation: 0, opacity: 1, flipH: false, crop: [0, 0, 0, 0] }))));
  }

  // ================================================================== export
  function renderPayload(o) {
    const vis = (c) => !project.tracks.find((t) => t.id === c.track)?.hidden;
    const anySolo = project.tracks.some((t) => t.solo);
    const clips = project.clips.filter(vis).map((c) => { const t = project.tracks.find((x) => x.id === c.track); return { ...c, keys: { ...effectiveKeys(c), speed: c.keys?.speed ?? [] }, volume: c.volume * (t?.vol ?? 1) * (project.master ?? 1), muted: c.muted || !!t?.muted || (anySolo && !t?.solo) }; })
      .sort((a, b) => (["video", "image", "text", "shape"].includes(a.kind) ? layerOf(project, a.track) : -1) - (["video", "image", "text", "shape"].includes(b.kind) ? layerOf(project, b.track) : -1));
    return { width: project.width, height: project.height, fps: project.fps, bg: project.bg, clips: expandRamps(clips) };
  }
  function exportDialog() {
    if (!project.clips.length) return toast("Add some clips to the timeline first", "err");
    preview.pause();
    const ov = Object.assign(document.createElement("div"), { className: "overlay dialog" });
    const total = projectDuration(project);
    ov.innerHTML = `<div class="dlg" style="width:min(520px,92vw)"><h3>Export video</h3><p class="mut">${fmtTC(total, project.fps)} · ${project.width}×${project.height} · ${project.clips.length} clips</p>
      <div class="xf"><label>Preset</label><select id="xpreset">${EXPORT_PRESETS.map(([k, n]) => `<option value="${k}">${n}</option>`).join("")}</select></div>
      <div class="xf"><label>File name</label><input class="in" id="xname" value="${esc(project.name)}"></div>
      <div class="xf"><label>Format</label><div class="seg" id="xfmt"><button data-f="mp4" class="on">MP4 video</button><button data-f="gif">GIF</button><button data-f="mp3">Audio MP3</button></div></div>
      <div class="xf" id="xrow1"><label>Resolution</label><select id="xres"><option value="0">Same as project (${project.height}p)</option><option value="2160">2160p (4K)</option><option value="1440">1440p</option><option value="1080">1080p</option><option value="720">720p</option><option value="480">480p</option></select></div>
      <div class="xf" id="xrow2"><label>Frame rate</label><select id="xfps"><option value="0">Same as project (${project.fps})</option><option>24</option><option>30</option><option>60</option></select></div>
      <div class="xf" id="xrow4"><label>Encoder</label><select id="xenc"><option value="cpu">CPU (x264 · best quality)</option></select></div>
      <div class="xf" id="xrow5"><label>Loudness</label><label class="chkl2"><input type="checkbox" id="xnorm" ${project.normalize ? "checked" : ""}> Normalise to −14 LUFS (YouTube standard)</label></div>
      <div class="xf" id="xrow3"><label>Quality</label><select id="xq">${EXPORT_QUALITY.map(([n, v], i) => `<option value="${v}" ${i === 2 ? "selected" : ""}>${n}</option>`).join("")}</select></div>
      <div id="xprog" hidden><div class="bar"><b id="xbar"></b></div><div class="mut" id="xtxt" style="margin-top:6px">Rendering…</div></div>
      <div class="row end"><button class="btn ghost" id="xcancel">Close</button><button class="btn" id="xqueue">Add to queue</button><button class="btn pri" id="xgo">${icon("download", 16)} Export</button></div></div>`;
    document.body.append(ov); let fmtSel = "mp4", busy = false, unlisten = null;
    $$("#xfmt button", ov).forEach((b) => (b.onclick = () => { fmtSel = b.dataset.f; $$("#xfmt button", ov).forEach((x) => x.classList.toggle("on", x === b)); ["xrow1", "xrow2", "xrow3", "xrow4"].forEach((id) => ($(`#${id}`, ov).style.display = fmtSel === "mp4" ? "" : "none")); }));
    api.detectEncoders().then((list) => { const sel = $("#xenc", ov); if (!sel) return; const names = { nvenc: "NVIDIA NVENC (fast)", qsv: "Intel Quick Sync (fast)", amf: "AMD AMF (fast)" }; for (const e of list) if (names[e]) sel.insertAdjacentHTML("beforeend", `<option value="${e}">${names[e]}</option>`); }).catch(() => {});
    const setFmt = (f) => $(`#xfmt [data-f="${f}"]`, ov).click();
    $("#xpreset", ov).onchange = (e) => {
      const p = EXPORT_PRESETS.find((x) => x[0] === e.target.value)[2]; if (!p.f) return;
      setFmt(p.f); if (p.res !== undefined) $("#xres", ov).value = [0, 480, 720, 1080, 1440, 2160].includes(p.res) ? p.res : "0";
      if (p.fps !== undefined) $("#xfps", ov).value = p.fps; if (p.q) $("#xq", ov).value = p.q;
      if (["short", "insta"].includes(e.target.value)) toast(`Tip: set the canvas to ${e.target.value === "short" ? "Vertical 9:16" : "Portrait 4:5"} first`);
    };
    $("#xcancel", ov).onclick = () => { if (!busy) { unlisten?.(); ov.remove(); } };
    $("#xqueue", ov).onclick = () => { enqueue({ name: $("#xname", ov).value || project.name, payload: renderPayload(), opts: { name: $("#xname", ov).value, format: fmtSel, crf: +$("#xq", ov).value, scaleH: +$("#xres", ov).value, fps: +$("#xfps", ov).value, audioKbps: 192, normalize: $("#xnorm", ov).checked, encoder: $("#xenc", ov).value } }); ov.remove(); toast("Added to the render queue", "ok"); };
    $("#xgo", ov).onclick = async () => {
      busy = true; $("#xgo", ov).disabled = true; $("#xprog", ov).hidden = false;
      unlisten = await api.on("render-progress", (p) => { $("#xbar", ov).style.width = `${Math.round(p * 100)}%`; $("#xtxt", ov).textContent = `Rendering… ${Math.round(p * 100)}%`; });
      try {
        const id = await api.studioRender(renderPayload(), { name: $("#xname", ov).value, format: fmtSel, crf: +$("#xq", ov).value, scaleH: +$("#xres", ov).value, fps: +$("#xfps", ov).value, audioKbps: 192, normalize: $("#xnorm", ov).checked, encoder: $("#xenc", ov).value });
        $("#xtxt", ov).textContent = "Done!"; unlisten?.(); toast(`Exported ${id}`, "ok");
        $(".row.end", ov).innerHTML = `<button class="btn ghost" id="xclose">Close</button><button class="btn pri" id="xopen">Open in library</button>`;
        $("#xclose", ov).onclick = () => ov.remove(); $("#xopen", ov).onclick = () => { ov.remove(); go(fmtSel === "mp4" ? `/edit/${encodeURIComponent(id)}` : "/library"); };
        if (fmtSel !== "mp4") api.reveal(id).catch(() => {});
      } catch (e) { $("#xtxt", ov).textContent = String(e); $("#xtxt", ov).style.color = "#ff7a7a"; $("#xgo", ov).disabled = false; unlisten?.(); }
      busy = false;
    };
  }


  // ================================================================== render queue (shared across projects)
  function updateQueueBadge() { const n = RENDER_QUEUE.filter((j) => j.status !== "done" && j.status !== "failed").length; const b = $("#qn", el); if (b) b.textContent = n ? `(${n})` : ""; }
  function enqueue(job) { RENDER_QUEUE.push({ ...job, status: "waiting", pct: 0, id: uid() }); updateQueueBadge(); runQueue(); }
  let queueRunning = false;
  async function runQueue() {
    if (queueRunning) return; queueRunning = true;
    let unlisten = null;
    while (true) {
      const job = RENDER_QUEUE.find((j) => j.status === "waiting"); if (!job) break;
      job.status = "rendering"; updateQueueBadge(); refreshQueue();
      unlisten = await api.on("render-progress", (p) => { job.pct = p; refreshQueue(); });
      try { job.out = await api.studioRender(job.payload, job.opts); job.status = "done"; job.pct = 1; toast(`Rendered ${job.out}`, "ok"); } catch (e) { job.status = "failed"; job.err = String(e); toast(`Render failed: ${e}`, "err"); }
      unlisten?.(); updateQueueBadge(); refreshQueue();
    }
    queueRunning = false;
  }
  function refreshQueue() { const box = document.getElementById("qlist"); if (!box) return; box.innerHTML = queueRows(); $$("[data-qopen]", box).forEach((b) => (b.onclick = () => api.reveal(b.dataset.qopen))); $$("[data-qrm]", box).forEach((b) => (b.onclick = () => { const i = RENDER_QUEUE.findIndex((j) => j.id === b.dataset.qrm); if (i >= 0 && RENDER_QUEUE[i].status !== "rendering") RENDER_QUEUE.splice(i, 1); updateQueueBadge(); refreshQueue(); })); }
  const queueRows = () => RENDER_QUEUE.length ? RENDER_QUEUE.map((j) => `<div class="qrow"><div class="grow"><b>${esc(j.name)}</b><div class="mut" style="font-size:12px">${j.status === "failed" ? esc(j.err ?? "failed") : j.status === "done" ? `Done · ${esc(j.out)}` : j.status === "rendering" ? `Rendering ${Math.round(j.pct * 100)}%` : "Waiting"}</div><div class="bar" style="margin-top:6px"><b style="width:${Math.round(j.pct * 100)}%"></b></div></div>${j.status === "done" ? `<button class="btn sm" data-qopen="${esc(j.out)}">Show</button>` : ""}<button class="ibtn" data-qrm="${j.id}" title="Remove">${icon("x", 15)}</button></div>`).join("") : '<div class="mut" style="padding:14px 0">Nothing queued. In the Export dialog choose “Add to queue” to render in the background while you keep editing.</div>';
  function queueDialog() {
    const ov = Object.assign(document.createElement("div"), { className: "overlay dialog", innerHTML: `<div class="dlg" style="width:min(560px,92vw)"><h3>Render queue</h3><div id="qlist">${queueRows()}</div><div class="row end"><button class="btn pri" id="qclose">Close</button></div></div>` });
    document.body.append(ov); $("#qclose", ov).onclick = () => ov.remove(); ov.onmousedown = (e) => { if (e.target === ov) ov.remove(); }; refreshQueue();
  }

  // ================================================================== audio mixer
  function mixerDialog() {
    const ov = Object.assign(document.createElement("div"), { className: "overlay dialog" });
    const strips = project.tracks.map((t) => `<div class="mstrip"><div class="mname">${esc(t.name)}</div><input type="range" orient="vertical" class="mfader" min="0" max="2" step="0.05" value="${t.vol ?? 1}" data-mt="${t.id}"><div class="mval" data-mv="${t.id}">${Math.round((t.vol ?? 1) * 100)}%</div><div class="row gap"><button class="btn sm ${t.muted ? "on" : ""}" data-mm="${t.id}">M</button><button class="btn sm ${t.solo ? "on" : ""}" data-ms="${t.id}">S</button></div></div>`).join("");
    ov.innerHTML = `<div class="dlg" style="width:min(720px,94vw)"><h3>Audio mixer</h3><div class="mixer">${strips}<div class="mstrip master"><div class="mname">Master</div><input type="range" orient="vertical" class="mfader" min="0" max="2" step="0.05" value="${project.master ?? 1}" data-master="1"><div class="mval" data-mv="master">${Math.round((project.master ?? 1) * 100)}%</div></div></div><div class="hint">Faders scale every clip on that track in the preview and in the exported file. Solo (S) plays only the soloed tracks.</div><div class="row end"><button class="btn pri" id="mclose">Done</button></div></div>`;
    document.body.append(ov); $("#mclose", ov).onclick = () => { ov.remove(); renderTimeline(); };
    $$("[data-mt]", ov).forEach((r) => (r.oninput = () => { const t = project.tracks.find((x) => x.id === r.dataset.mt); t.vol = +r.value; $(`[data-mv="${t.id}"]`, ov).textContent = `${Math.round(t.vol * 100)}%`; saveSoon(); }));
    $("[data-master]", ov).oninput = (e) => { project.master = +e.target.value; $('[data-mv="master"]', ov).textContent = `${Math.round(project.master * 100)}%`; saveSoon(); };
    $$("[data-mm]", ov).forEach((b) => (b.onclick = () => { const t = project.tracks.find((x) => x.id === b.dataset.mm); t.muted = !t.muted; b.classList.toggle("on", t.muted); saveSoon(); }));
    $$("[data-ms]", ov).forEach((b) => (b.onclick = () => { const t = project.tracks.find((x) => x.id === b.dataset.ms); t.solo = !t.solo; b.classList.toggle("on", t.solo); saveSoon(); }));
  }

  // ================================================================== captions + transcript editing
  const FILLERS = new Set(["um", "uh", "erm", "er", "ah", "hmm", "uhm", "mm", "mhm"]);
  const clean = (w) => w.text.toLowerCase().replace(/[^a-z']/g, "");
  let capStyle = "classic", wordSel = null;
  function captionTrack() {
    let t = project.tracks.find((x) => x.name === "CC" && x.kind === "video");
    if (!t) { t = { id: "cc" + uid(), kind: "video", name: "CC" }; project.tracks.unshift(t); }
    return t.id;
  }
  async function generateCaptions(c) {
    if (!(await api.whisperStatus())) return toast("The speech model is not installed — see Settings → Captions", "err");
    const ov = Object.assign(document.createElement("div"), { className: "overlay", innerHTML: `<div class="dlg center"><div class="spin"></div><h3>Listening to the audio…</h3><p class="mut">Offline speech recognition. This usually takes a fraction of the clip's length.</p></div>` });
    document.body.append(ov);
    try {
      const words = (await api.transcribe(c.path, c.srcIn, c.dur * c.speed)).map((w) => ({ t0: +(w.t0 + c.srcIn).toFixed(3), t1: +(w.t1 + c.srcIn).toFixed(3), text: w.text }));
      if (!words.length) { ov.remove(); return toast("No speech was found in this clip"); }
      commit(() => {
        c.transcript = words; const track = captionTrack(); const lines = []; let cur = [];
        const flush = () => { if (cur.length) lines.push(cur); cur = []; };
        for (const w of words) { const prev = cur[cur.length - 1]; const text = cur.map((x) => x.text).join(" "); if (capStyle === "karaoke") { flush(); } else if (prev && (w.t0 - prev.t1 > 0.8 || text.length > 36 || cur.length >= 7)) flush(); cur.push(w); }
        flush();
        const st = { classic: { size: 54, color: "#ffffff", bg: "#000000", y: 0.38 }, yellow: { size: 62, color: "#ffd60a", bg: "", y: 0.38 }, karaoke: { size: 120, color: "#ffffff", bg: "", y: 0.0 }, minimal: { size: 44, color: "#ffffff", bg: "", y: 0.4, bold: false } }[capStyle];
        for (const ln of lines) {
          const a = ln[0].t0, z = ln[ln.length - 1].t1, start = c.start + (a - c.srcIn) / c.speed, dur = Math.max(0.3, (z - a) / c.speed);
          project.clips.push(makeClip("text", { name: "Caption", track, start, dur, text: ln.map((x) => x.text).join(" ").replace(/\s+([,.!?])/g, "$1"), bold: true, shadow: true, ...st }));
        }
      });
      ov.remove(); toast(`Added ${project.clips.filter((x) => x.name === "Caption").length} captions`, "ok"); renderLeft();
    } catch (e) { ov.remove(); toast(String(e), "err"); }
  }
  function cutSource(path, track, a, b) {
    const c = project.clips.find((x) => x.path === path && x.track === track && x.srcIn - 0.02 <= a && b <= x.srcIn + x.dur * x.speed + 0.02);
    if (!c) return false;
    const ta = c.start + (a - c.srcIn) / c.speed, tb = c.start + (b - c.srcIn) / c.speed, end = clipEnd(c), delta = tb - ta;
    const right = { ...structuredClone(c), id: uid(), start: ta, srcIn: b, dur: end - tb, fadeIn: 0 };
    c.dur = ta - c.start; c.fadeOut = 0;
    for (const x of project.clips) if (x.track === c.track && x !== c && x.start >= end - 0.001) x.start = Math.max(0, x.start - delta);
    if (right.dur > 0.05) project.clips.push(right);
    if (c.dur < 0.05) project.clips = project.clips.filter((x) => x.id !== c.id);
    return true;
  }
  function transcriptHtml(c) {
    if (!c?.transcript?.length) return '<div class="mut" style="font-size:12px">Select a video or audio clip, then generate captions. The transcript appears here so you can cut words out of the video.</div>';
    const lo = c.srcIn, hi = c.srcIn + c.dur * c.speed;
    const ws = c.transcript.map((w, i) => ({ ...w, i })).filter((w) => w.t0 >= lo - 0.05 && w.t1 <= hi + 0.05);
    return `<div class="twords">${ws.map((w) => `<span class="tw ${FILLERS.has(clean(w)) ? "fill" : ""} ${wordSel && w.i >= Math.min(...wordSel) && w.i <= Math.max(...wordSel) ? "on" : ""}" data-w="${w.i}" title="${fmt(w.t0 - lo)}">${esc(w.text)}</span>`).join(" ")}</div>
      <div class="row gap wrap" style="margin-top:10px"><button class="btn sm" id="cutw">${icon("scissors", 13)} Cut selected words</button><button class="btn sm" id="cutf">Remove filler words (${ws.filter((w) => FILLERS.has(clean(w))).length})</button></div>`;
  }
  function captionsSrt() {
    const caps = project.clips.filter((x) => x.kind === "text" && x.name === "Caption").sort((a, b) => a.start - b.start);
    const ts = (t) => { const ms = Math.round(t * 1000), h = Math.floor(ms / 3600000), m = Math.floor((ms % 3600000) / 60000), s2 = Math.floor((ms % 60000) / 1000); return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s2).padStart(2, "0")},${String(ms % 1000).padStart(3, "0")}`; };
    return caps.map((x, i) => `${i + 1}\n${ts(x.start)} --> ${ts(x.start + x.dur)}\n${x.text}\n`).join("\n");
  }

  // ================================================================== keyboard
  function onKey(e) {
    if (!project || e.target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(e.target.tagName) || document.querySelector(".dialog")) return;
    const k = e.key.toLowerCase();
    if (e.code === "Space") { e.preventDefault(); $("#play", el)?.click(); }
    else if (k === "s" && !e.ctrlKey) splitAtPlayhead();
    else if (k === "delete" || k === "backspace") deleteSel(e.shiftKey);
    else if (k === "z" && e.ctrlKey) { e.preventDefault(); undo(); } else if (k === "y" && e.ctrlKey) { e.preventDefault(); redo(); }
    else if (k === "d" && e.ctrlKey) { e.preventDefault(); duplicateSel(); }
    else if (k === "c" && e.ctrlKey) { clipboard = sel() ? structuredClone(sel()) : clipboard; }
    else if (k === "v" && e.ctrlKey && clipboard) { commit(() => { const n = { ...structuredClone(clipboard), id: uid(), start: preview.t }; n.track = findSlot(project, n.kind === "audio" ? "audio" : "video", n.start, n.dur); project.clips.push(n); selId = n.id; }); }
    else if (k === "c") setTool(tool === "razor" ? "select" : "razor");
    else if (k === "v") setTool("select");
    else if (k === "n") $("#snap", el).click();
    else if (k === "m") addMarker();
    else if (k === "arrowleft") { preview.pause(); preview.seek(preview.t - (e.shiftKey ? 1 : 1 / project.fps)); }
    else if (k === "arrowright") { preview.pause(); preview.seek(preview.t + (e.shiftKey ? 1 : 1 / project.fps)); }
    else if (k === "home") preview.seek(0); else if (k === "end") preview.seek(projectDuration(project));
    else if (k === "+" || k === "=") $("#zin", el).click(); else if (k === "-") $("#zout", el).click();
  }

  // ================================================================== start
  if (settings.studioAdd) {
    const lib = (await api.list()).find((m) => m.id === settings.studioAdd);
    if (lib) { await newAndOpen(`${lib.name}`); return; }
    settings.studioAdd = null;
  }
  const open = sessionStorage.getItem("studioOpen"); // "Open in Studio" from a finished film
  sessionStorage.removeItem("studioOpen");
  if (open) await openProject(open); else await showProjects();
}
