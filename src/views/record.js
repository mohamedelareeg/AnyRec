import { api, settings, saveSettings } from "../api.js";
import { $, $$, esc, toast, thumb, icon, fmtSize } from "../ui.js";
import { PRESETS } from "../presets.js";
import { go } from "../main.js";

const MODES = [["screen", "screen", "Full screen", "Whole display"], ["window", "window", "Window", "One app"], ["region", "region", "Region", "Draw an area"], ["camera", "camera", "Camera", "Webcam only"]];
const PRESET_ICON = { tutorial: "sparkles", course: "library", demo: "window", gameplay: "play", quick: "gif", vertical: "tiktok", meeting: "speaker", presenter: "mic" };

// Home: the launcher. Capturing happens in the floating recorder dock (outside the app), so the screen stays free.
export async function renderRecord(el) {
  const all = await api.list();
  const recent = all.slice(0, 4);
  const allPresets = PRESETS.concat(settings.customPresets ?? []);
  const showAll = !!el.dataset.allpresets;
  const presets = showAll ? allPresets : allPresets.slice(0, 8);
  const free = await api.diskFree().catch(() => 0);
  const studios = await api.studioList().catch(() => []);
  const lastVideo = all.find((m) => m.kind === "video");
  const bytes = all.reduce((a, m) => a + m.sizeBytes, 0);
  const lost = await api.listRecoverable().catch(() => []);
  el.innerHTML = `
  ${lost.length ? `<div class="recov">${icon("warn", 20)}<div><b>An unfinished recording was found</b><div class="mut">${lost.map((l) => `${l.sizeMb} MB · ${l.age_min} min ago`).join(" · ")} — the app closed before it was saved.</div></div><span class="sp row gap"><button class="btn pri" id="recover">Recover it</button><button class="btn ghost" id="dropold">Discard</button></span></div>` : ""}
  <div class="hero">
    <div><h1>Record. Edit. Publish.</h1><p>Capture your real desktop with camera, voice and live effects — then build the final video in the Studio.</p>
      <div class="stats"><div class="stat"><b>${all.filter((m) => m.kind === "video").length}</b><span>recordings</span></div><div class="stat"><b>${all.filter((m) => m.kind === "image").length}</b><span>screenshots</span></div><div class="stat"><b>${fmtSize(bytes)}</b><span>on disk</span></div></div></div>
    <div class="col" style="gap:12px;align-items:stretch"><button class="rec" id="open">${icon("record", 20)} Open recorder <span class="k" style="background:#fff3;border-color:#fff4;color:#fff">Alt+R</span></button>
      <button class="sec" id="shot">${icon("photo", 18)} Take a screenshot</button></div>
  </div>
  <div class="cont"><div class="ccard" id="cstudio"><i>${icon("studio", 22)}</i><div><small>Continue editing</small><b>${studios[0] ? esc(studios[0].name) : "Start a new Studio project"}</b><span>${studios[0] ? `${studios[0].clips} clips` : "Build a finished video"}</span></div>${icon("right", 18)}</div>
    <div class="ccard" id="clast"><i>${icon("film", 22)}</i><div><small>Last recording</small><b>${lastVideo ? esc(lastVideo.name) : "No recordings yet"}</b><span>${lastVideo ? "Open in the editor" : "Press Record to begin"}</span></div>${icon("right", 18)}</div>
    <div class="ccard" id="cprof"><i>${icon("layers", 22)}</i><div><small>Active profile</small><b>${esc(settings.profiles?.find((p) => p.id === settings.activeProfile)?.name ?? "Default")}</b><span>${esc(settings.brand?.name || "Set your channel name")}</span></div>${icon("right", 18)}</div>
    <div class="ccard disk" id="cdisk"><i>${icon("save", 22)}</i><div><small>Storage</small><b>${fmtSize(bytes)} used</b><span>${free ? `${fmtSize(free)} free on this drive` : "Recordings folder"}</span></div></div></div>
  <div class="modes4">${MODES.map(([m, ic, t, d]) => `<button class="mtile" data-m="${m}"><span class="ico">${icon(ic, 22)}</span><div><b>${t}</b><span>${d}</span></div></button>`).join("")}</div>
  <div class="row" style="margin:6px 0 10px"><div class="grp" style="margin:0">Start from a preset</div><button class="btn ghost sm sp" id="showall">${showAll ? "Show fewer" : `Show all ${allPresets.length}`}</button></div>
  <div class="grid4 presets">${presets.map((p) => `<button class="card pcard" data-p="${esc(p.id)}"><span class="pic">${icon(PRESET_ICON[p.id] ?? "star", 20)}</span><b>${esc(p.name)}</b><small>${esc(p.desc ?? "Your preset")}</small></button>`).join("")}</div>
  ${recent.length ? `<div class="row" style="margin:30px 0 12px"><div class="grp" style="margin:0">Recent</div><button class="btn ghost sm sp" id="all">See all ${icon("right", 14)}</button></div><div class="grid4">${recent.map((m) => `<button class="card" data-open="${esc(m.id)}">${thumb(m, 120)}<div class="cap"><b>${esc(m.name)}</b><small>${m.kind === "video" ? "Video" : "Screenshot"} · ${esc(m.day)}</small></div></button>`).join("")}</div>` : ""}`;

  const rec = $("#recover", el);
  if (rec) { rec.onclick = async () => { for (const l of lost) { try { const id = await api.recover(l.path); toast(`Recovered as ${id}`, "ok"); } catch (e) { toast(String(e), "err"); } } renderRecord(el); }; $("#dropold", el).onclick = async () => { for (const l of lost) await api.recover(l.path, true); renderRecord(el); }; }
  const openDock = () => api.openDock().catch((e) => toast(String(e), "err"));
  $("#open", el).onclick = openDock;
  $("#shot", el).onclick = async () => {
    try { const id = await api.screenshot({ mode: "screen", monitor: settings.monitor ?? 0 }); toast("Screenshot saved", "ok"); go(`/edit/${encodeURIComponent(id)}`); }
    catch (e) { toast(String(e), "err"); }
  };
  const later = async (key, val) => { settings[key] = val; saveSettings(key); await new Promise((r) => setTimeout(r, 400)); openDock(); }; // let the file save before the dock reads it
  $$("[data-m]", el).forEach((b) => (b.onclick = () => later("pendingMode", b.dataset.m)));
  $$("[data-p]", el).forEach((b) => (b.onclick = () => later("pendingPreset", b.dataset.p)));
  $$("[data-open]", el).forEach((b) => (b.onclick = () => go(`/edit/${encodeURIComponent(b.dataset.open)}`)));
  $("#cstudio", el).onclick = () => go(studios[0] ? "/studio" : "/studio");
  $("#clast", el).onclick = () => (lastVideo ? go(`/edit/${encodeURIComponent(lastVideo.id)}`) : openDock());
  $("#cprof", el).onclick = () => { sessionStorage.setItem("setsec", "profiles"); go("/settings"); };
  const sa = $("#showall", el); if (sa) sa.onclick = () => { if (el.dataset.allpresets) delete el.dataset.allpresets; else el.dataset.allpresets = "1"; renderRecord(el); };
  const more = $("#all", el); if (more) more.onclick = () => go("/library");
}
