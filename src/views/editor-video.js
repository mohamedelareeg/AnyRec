import { showPerf } from "../perfview.js";
import { api, settings, saveSettings } from "../api.js";
import { $, $$, esc, fmt, fmtPrecise, toast, confirmDialog, contextMenu, icon } from "../ui.js";
import { go, onLeave } from "../main.js";

export async function videoEditor(el, m) {
  const url = api.src(m);
  let probe = { duration: 0, hasAudio: false };
  try { probe = await api.probe(m.id); } catch (e) { toast(String(e), "err"); }

  let dur = probe.duration || 1;
  let clips = [{ start: 0, end: dur }], sel = 0, speed = 1, volume = 1, mute = false, playing = false, raf = 0, exporting = false;
  const history = [], future = [];
  const snap = () => JSON.stringify(clips);
  const commit = (fn) => { history.push(snap()); future.length = 0; fn(); render(); };
  const undo = () => { if (!history.length) return; future.push(snap()); clips = JSON.parse(history.pop()); sel = Math.min(sel, clips.length - 1); render(); };
  const redo = () => { if (!future.length) return; history.push(snap()); clips = JSON.parse(future.pop()); sel = Math.min(sel, clips.length - 1); render(); };

  el.innerHTML = `<div class="edit">
    <div class="row"><button class="btn ghost" id="back">${icon("left", 16)} Library</button><b class="etitle" id="title" contenteditable spellcheck="false">${esc(m.name)}</b>
      <span class="sp row" style="gap:8px"><button class="btn" id="perfbtn" hidden>${icon("sliders", 16)} Performance</button><button class="btn" id="studio">${icon("studio", 16)} Edit in Studio</button><button class="btn" id="reveal">${icon("folder", 16)} Show in folder</button><button class="btn" id="del">${icon("trash", 16)} Delete</button><button class="btn pri" id="exp">${icon("download", 16)} Export ${icon("down", 14)}</button></span></div>
    <div class="mid"><div class="stage"><video id="vid" src="${url}" preload="auto"></video><button class="bigplay" id="bigplay">${icon("play", 30)}</button></div>
      <div class="pan sidepan" id="panel">
        <b>Clips</b><div id="clips" class="cliplist"></div>
        <div class="row wrap" style="gap:6px;margin:10px 0 18px"><button class="btn sm" id="setin" title="I">${icon("skipback", 14)} Start here</button><button class="btn sm" id="setout" title="O">End here ${icon("skipfwd", 14)}</button></div>
        <b>Speed</b><div class="row wrap" style="gap:6px;margin:8px 0 18px">${[0.5, 0.75, 1, 1.25, 1.5, 2].map((v) => `<button class="pill ${v === 1 ? "on" : ""}" data-sp="${v}">${v}×</button>`).join("")}</div>
        <b>Volume</b><div class="row" style="gap:10px;margin:8px 0 6px"><input type="range" id="vol" min="0" max="200" value="100" ${probe.hasAudio ? "" : "disabled"}><span class="mut" id="volv" style="width:44px">100%</span></div>
        <div class="line"><span>Mute audio</span><button class="sw" id="mute" ${probe.hasAudio ? "" : "disabled"}></button></div>
        ${probe.hasAudio ? "" : '<div class="mut" style="font-size:12px;margin-top:6px">This video has no audio track.</div>'}
        <div class="mut" style="margin-top:18px;font-size:13px" id="summary"></div>
      </div></div>
    <div class="tlwrap">
      <div class="row tlbar"><button class="rec sm" id="play">${icon("play", 18)}</button><span class="mut" id="clock" style="min-width:110px">0:00.0 / ${fmt(dur)}</span>
        <button class="btn sm" id="split" title="S">${icon("scissors", 14)} Split</button><button class="btn sm" id="rmclip" title="Delete">${icon("trash", 14)} Remove clip</button><button class="btn sm" id="undo" title="Ctrl+Z">${icon("undo", 14)}</button><button class="btn sm" id="redo" title="Ctrl+Y">${icon("redo", 14)}</button>
        <span class="sp mut" style="font-size:12px">Space play · S split · I/O trim · ←/→ seek</span></div>
      <div class="tl" id="tl"><div class="ruler" id="ruler"></div><div class="trk strip" id="strip"></div><div class="trk wave" id="wave"></div><div class="clipsl" id="clipsl"></div><div class="ph" id="ph"></div></div>
    </div></div>`;

  const vid = $("#vid", el), tl = $("#tl", el);
  let alive = true;
  onLeave(() => { alive = false; cancelAnimationFrame(raf); vid.pause(); removeEventListener("keydown", onKey); });

  // -------------------------------------------------------------- timeline rendering
  const pct = (t) => `${(t / dur) * 100}%`;
  function ruler() {
    const step = dur > 600 ? 60 : dur > 120 ? 30 : dur > 40 ? 10 : dur > 15 ? 5 : 1;
    let h = ""; for (let t = 0; t <= dur; t += step) h += `<i style="left:${pct(t)}"><s>${fmt(t)}</s></i>`;
    $("#ruler", el).innerHTML = h;
  }
  function render() {
    const gaps = []; let prev = 0;
    clips.forEach((c) => { if (c.start > prev + 0.01) gaps.push([prev, c.start]); prev = c.end; });
    if (prev < dur - 0.01) gaps.push([prev, dur]);
    $("#clipsl", el).innerHTML = gaps.map(([a, b]) => `<div class="cgap" style="left:${pct(a)};width:${pct(b - a)}"></div>`).join("") +
      clips.map((c, i) => `<div class="cl ${i === sel ? "on" : ""}" data-i="${i}" style="left:${pct(c.start)};width:${pct(c.end - c.start)}"><u class="hl" data-edge="l"></u><span>${i + 1}</span><u class="hr" data-edge="r"></u></div>`).join("");
    $("#clips", el).innerHTML = clips.map((c, i) => `<div class="citem ${i === sel ? "on" : ""}" data-i="${i}"><b>Clip ${i + 1}</b><span>${fmtPrecise(c.start)} → ${fmtPrecise(c.end)}</span><i>${fmt(c.end - c.start)}</i></div>`).join("");
    const total = clips.reduce((a, c) => a + (c.end - c.start), 0) / speed;
    $("#summary", el).textContent = `Result: ${clips.length} clip${clips.length > 1 ? "s" : ""} · ${fmt(total)} long`;
    $("#undo", el).disabled = !history.length; $("#redo", el).disabled = !future.length;
    $$(".citem", el).forEach((n) => (n.onclick = () => { sel = +n.dataset.i; vid.currentTime = clips[sel].start; render(); }));
  }
  function playhead() {
    const t = vid.currentTime || 0;
    $("#ph", el).style.left = pct(t);
    $("#clock", el).textContent = `${fmtPrecise(t)} / ${fmt(dur)}`;
  }

  // -------------------------------------------------------------- playback that skips removed parts
  function tick() {
    if (!alive) return;
    const t = vid.currentTime;
    if (playing) {
      const inside = clips.findIndex((c) => t >= c.start - 0.03 && t < c.end);
      if (inside < 0) {
        const next = clips.find((c) => c.start > t);
        if (next) vid.currentTime = next.start; else { vid.pause(); vid.currentTime = clips[clips.length - 1].end - 0.05; }
      } else if (inside !== sel) { sel = inside; render(); }
    }
    playhead(); raf = requestAnimationFrame(tick);
  }
  const setPlaying = (p) => { playing = p; $("#play", el).innerHTML = icon(p ? "pause" : "play", 18); $("#bigplay", el).style.opacity = p ? 0 : 1; };
  const toggle = () => {
    if (vid.paused) {
      const last = clips[clips.length - 1];
      if (!clips.some((c) => vid.currentTime >= c.start && vid.currentTime < c.end - 0.05)) vid.currentTime = (clips.find((c) => c.start >= vid.currentTime) ?? clips[0]).start;
      else if (vid.currentTime >= last.end - 0.06) vid.currentTime = clips[0].start;
      vid.play();
    } else vid.pause();
  };
  vid.onplay = () => setPlaying(true); vid.onpause = () => setPlaying(false); vid.onended = () => setPlaying(false);
  vid.onloadedmetadata = () => { if (isFinite(vid.duration) && Math.abs(vid.duration - dur) > 0.3 && !probe.duration) { dur = vid.duration; clips = [{ start: 0, end: dur }]; ruler(); render(); } };
  $("#play", el).onclick = $("#bigplay", el).onclick = $(".stage video", el).onclick = toggle;
  raf = requestAnimationFrame(tick);

  // -------------------------------------------------------------- timeline mouse: seek, select, trim
  tl.addEventListener("mousedown", (e) => {
    const rect = tl.getBoundingClientRect(), at = (ev) => Math.min(dur, Math.max(0, ((ev.clientX - rect.left) / rect.width) * dur));
    const edge = e.target.dataset.edge, cl = e.target.closest(".cl");
    if (edge) {
      const i = +cl.dataset.i; sel = i; history.push(snap()); future.length = 0;
      const lo = i > 0 ? clips[i - 1].end : 0, hi = i < clips.length - 1 ? clips[i + 1].start : dur;
      const move = (ev) => { const t = at(ev); if (edge === "l") clips[i].start = Math.min(clips[i].end - 0.2, Math.max(lo, t)); else clips[i].end = Math.max(clips[i].start + 0.2, Math.min(hi, t)); vid.currentTime = edge === "l" ? clips[i].start : clips[i].end - 0.05; render(); };
      const up = () => { removeEventListener("mousemove", move); removeEventListener("mouseup", up); };
      addEventListener("mousemove", move); addEventListener("mouseup", up); e.preventDefault(); return;
    }
    if (cl) { sel = +cl.dataset.i; render(); }
    const seek = (ev) => { vid.currentTime = at(ev); playhead(); };
    seek(e);
    const up = () => { removeEventListener("mousemove", seek); removeEventListener("mouseup", up); };
    addEventListener("mousemove", seek); addEventListener("mouseup", up); e.preventDefault();
  });

  // -------------------------------------------------------------- editing actions
  function split() {
    const t = vid.currentTime, i = clips.findIndex((c) => t > c.start + 0.1 && t < c.end - 0.1);
    if (i < 0) return toast("Move the playhead inside a clip to split it");
    commit(() => { const c = clips[i]; clips.splice(i, 1, { start: c.start, end: t }, { start: t, end: c.end }); sel = i + 1; });
  }
  function removeClip() {
    if (clips.length < 2) return toast("Keep at least one clip — use Delete to remove the whole video");
    commit(() => { clips.splice(sel, 1); sel = Math.max(0, sel - 1); });
  }
  function setIn() { const c = clips[sel], t = vid.currentTime; if (t > c.start && t < c.end - 0.2) commit(() => (c.start = t)); }
  function setOut() { const c = clips[sel], t = vid.currentTime; if (t < c.end && t > c.start + 0.2) commit(() => (c.end = t)); }
  $("#split", el).onclick = split; $("#rmclip", el).onclick = removeClip; $("#undo", el).onclick = undo; $("#redo", el).onclick = redo;
  $("#setin", el).onclick = setIn; $("#setout", el).onclick = setOut;
  $$("[data-sp]", el).forEach((b) => (b.onclick = () => { speed = +b.dataset.sp; vid.playbackRate = speed; $$("[data-sp]", el).forEach((x) => x.classList.toggle("on", x === b)); render(); }));
  $("#vol", el).oninput = (e) => { volume = e.target.value / 100; vid.volume = Math.min(1, volume); $("#volv", el).textContent = `${e.target.value}%`; };
  $("#mute", el).onclick = (e) => { mute = !mute; vid.muted = mute; e.currentTarget.classList.toggle("on", mute); };

  const onKey = (e) => {
    if (e.target.isContentEditable || ["INPUT", "TEXTAREA"].includes(e.target.tagName) || document.querySelector(".dialog")) return;
    const k = e.key.toLowerCase();
    if (e.code === "Space") { e.preventDefault(); toggle(); }
    else if (k === "s" && !e.altKey && !e.ctrlKey) split();
    else if (k === "i") setIn(); else if (k === "o") setOut();
    else if (k === "delete") removeClip();
    else if (k === "z" && e.ctrlKey) { e.preventDefault(); undo(); } else if (k === "y" && e.ctrlKey) { e.preventDefault(); redo(); }
    else if (k === "arrowleft") vid.currentTime = Math.max(0, vid.currentTime - (e.shiftKey ? 5 : 1));
    else if (k === "arrowright") vid.currentTime = Math.min(dur, vid.currentTime + (e.shiftKey ? 5 : 1));
  };
  addEventListener("keydown", onKey);

  // -------------------------------------------------------------- header actions
  $("#back", el).onclick = () => go("/library");
  api.readPerf(m.id).then((pf) => { if (pf && pf.samples?.length) { const b = $("#perfbtn", el); b.hidden = false; b.onclick = () => showPerf(pf, `Performance · ${m.name}`); } }).catch(() => {});
  $("#studio", el).onclick = () => { settings.studioAdd = m.id; saveSettings("studioAdd"); go("/studio"); };
  $("#reveal", el).onclick = () => api.reveal(m.id);
  $("#del", el).onclick = async () => { if (await confirmDialog("Move to Recycle Bin?", `“${m.name}” will be moved to the Recycle Bin.`)) { vid.pause(); await api.remove([m.id]); toast("Moved to Recycle Bin", "ok"); go("/library"); } };
  $("#title", el).onblur = async (e) => {
    const name = e.target.textContent.trim();
    if (!name || name === m.name) { e.target.textContent = m.name; return; }
    try { const nid = await api.rename(m.id, name); m.id = nid; m.name = name; history.replaceState(null, "", `#/edit/${encodeURIComponent(nid)}`); toast("Renamed"); }
    catch (err) { e.target.textContent = m.name; toast(String(err), "err"); }
  };
  $("#title", el).onkeydown = (e) => e.key === "Enter" && (e.preventDefault(), e.target.blur());

  async function doExport(format) {
    if (exporting) return; exporting = true; vid.pause();
    const ov = Object.assign(document.createElement("div"), { className: "overlay", innerHTML: `<div class="dlg center"><div class="spin"></div><h3>Exporting ${format.toUpperCase()}…</h3><p class="mut">This can take a moment for long videos.</p></div>` });
    document.body.append(ov);
    try {
      const nid = await api.exportVideo(m.id, { clips, speed, volume, mute, format, name: "" });
      ov.remove(); toast(`Exported ${nid}`, "ok");
      if (format === "mp4") go(`/edit/${encodeURIComponent(nid)}`); else api.reveal(nid);
    } catch (e) { ov.remove(); toast(String(e), "err"); }
    exporting = false;
  }
  $("#exp", el).onclick = (e) => { const r = e.currentTarget.getBoundingClientRect(); contextMenu(r.left, r.bottom + 6, [["Export as MP4 video", () => doExport("mp4")], ["Export as GIF", () => doExport("gif")], ["Export audio as MP3", () => doExport("mp3")]]); };

  // -------------------------------------------------------------- timeline backgrounds
  ruler(); render(); playhead();
  api.filmstrip(m.id, 24).then((p) => { if (alive) $("#strip", el).style.backgroundImage = `url("${api.srcPath(p)}")`; }).catch(() => {});
  api.waveform(m.id).then((p) => { const w = $("#wave", el); if (!alive || !w) return; if (p) w.style.backgroundImage = `url("${api.srcPath(p)}")`; else w.classList.add("none"); }).catch(() => {});
}
