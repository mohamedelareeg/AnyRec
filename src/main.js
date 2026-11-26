import { init, native, api, settings, saveSettings } from "./api.js";
import { toast, $, $$, icon, esc } from "./ui.js";
import { bindBell } from "./notifications.js";
import { renderRecord } from "./views/record.js";
import { renderLibrary } from "./views/library.js";
import { renderEditor } from "./views/editor.js";
import { renderSettings } from "./views/settings.js";
import { renderStudio } from "./studio/studio.js";
import { renderAgent } from "./views/agent.js";
import { renderTasks } from "./views/tasks.js";
import { activeProfile, switchProfile, configIssues } from "./profiles.js";

const app = document.getElementById("app");
const NAV = [["record", "Home", "home"], ["agent", "AI Studio", "sparkles"], ["library", "Library", "library"], ["tasks", "Tasks", "check"], ["studio", "Studio", "studio"], ["settings", "Settings", "settings"]];
let cleanup = null; // runs when leaving a view (stop timers, previews, streams)
export const onLeave = (fn) => { cleanup = fn; };

export const go = (hash) => { location.hash = hash; };

async function route() {
  cleanup?.(); cleanup = null;
  const [page = "record", arg] = location.hash.replace(/^#\/?/, "").split("/");
  const argId = arg ? decodeURIComponent(arg) : arg;
  const active = page === "edit" ? "library" : page;
  const collapsed = settings.navCollapsed ?? innerWidth < 1100;
  const P = activeProfile(settings), issues = configIssues(settings, {}).filter((i) => i.level === "todo").length;
  const GROUPS = [["Create", ["record", "agent", "tasks", "library", "studio"]], ["System", ["settings"]]];
  const nav = GROUPS.map(([g, ids]) => `<div class="ngrp">${g}</div>` + ids.map((id) => { const [, label, ic] = NAV.find((n) => n[0] === id); return `<button class="nv ${id === active ? "on" : ""}" data-go="${id}" title="${label}">${icon(ic, 20)}<span>${label}</span>${id === "settings" && issues ? `<em class="nbadge">${issues}</em>` : ""}</button>`; }).join("")).join("");
  const title = NAV.find((n) => n[0] === active)?.[1] ?? "";
  const full = page === "edit" || page === "studio" || page === "agent";
  app.innerHTML = `<div class="shell ${collapsed ? "collapsed" : ""}"><nav class="side">
      <div class="brandrow"><div class="brand">${icon("dot", 22)}</div><b class="wordmark">AnyRec</b><button class="ncol" id="ncol" title="Collapse / expand the menu">${icon("expand", 16)}</button></div>
      ${nav}
      <div class="sp"></div>
      <button class="nv nbell" id="nbell" title="Notifications">${icon("info", 20)}<span>Notifications</span><em class="nbadge" id="nbadge" hidden></em></button>
      <button class="nrec" id="nrec" title="Open the recorder (Alt+R)">${icon("record", 18)}<span>Record</span><kbd>Alt+R</kbd></button>
      <button class="nprof" id="nprof" title="Switch profile"><i>${P.brand.logo ? `<img src="${api.srcPath(P.brand.logo)}" alt="">` : esc(P.emoji || "🎬")}</i><span><b>${esc(P.name || "")}</b><small>${esc(P.brand.name || "No channel name")}</small></span></button>
      <button class="nver" id="nver" title="About AnyRec and its developer"></button>
    </nav>
    <div class="main">${full ? "" : `<header class="topbar"><h2>${title}</h2><button class="tsearch" id="tsearch">${icon("search", 16)}<span>Search or run a command…</span><kbd>Ctrl K</kbd></button><span class="sp"></span>${issues ? `<button class="tchip warn" id="tissues">${icon("warn", 15)}<span>${issues} to set up</span></button>` : ""}<button class="ib" id="ttour" title="Guided tour">${icon("info", 18)}</button></header>`}<main class="view ${full ? "" : "has-top"}" id="view"></main></div></div>`;
  $$("[data-go]", app).forEach((b) => (b.onclick = () => go(`/${b.dataset.go}`)));
  $("#ncol", app).onclick = () => { const sh = document.querySelector(".shell"); const now = !sh.classList.contains("collapsed"); settings.navCollapsed = now; saveSettings("navCollapsed"); sh.classList.toggle("collapsed", now); };
  bindBell($("#nbell", app), $("#nbadge", app));
  $("#nrec", app).onclick = () => api.openDock().catch((e) => toast(String(e), "err"));
  $("#nver", app).onclick = () => { sessionStorage.setItem("setsec", "about"); go("/settings"); };
  $("#nprof", app).onclick = (e) => profileMenu(e.currentTarget);
  $("#tsearch", app)?.addEventListener("click", () => palette());
  $("#tissues", app)?.addEventListener("click", () => { sessionStorage.setItem("setsec", "check"); go("/settings"); });
  $("#ttour", app)?.addEventListener("click", async () => { const { startTour } = await import("./tour.js"); startTour(); });
  window.__TAURI__?.app?.getVersion?.().then((v) => { const n = document.getElementById("nver"); if (n) n.innerHTML = `v${v}<small>© Mohamed El Sayed</small>`; }).catch(() => {});
  const view = document.getElementById("view");
  const views = { record: renderRecord, library: renderLibrary, edit: renderEditor, settings: renderSettings, studio: renderStudio, agent: renderAgent, tasks: renderTasks };
  try { await (views[page] ?? renderRecord)(view, argId); }
  catch (e) { console.error(e); view.innerHTML = `<div class="empty">${icon("warn", 28)}Something went wrong: ${String(e)}</div>`; }
}

// Profile switcher popover (sidebar)
function profileMenu(anchor) {
  document.querySelector(".pmenu")?.remove();
  const m = document.createElement("div"); m.className = "pmenu";
  const cur = activeProfile(settings);
  m.innerHTML = `<div class="pm-h">Profiles</div>${settings.profiles.map((p) => `<button class="pm-i ${p.id === cur.id ? "on" : ""}" data-pf="${esc(p.id)}"><i>${esc(p.emoji || "🎬")}</i><span><b>${esc(p.name || "")}</b><small>${esc(p.brand.name || "")}</small></span>${p.id === cur.id ? icon("check", 16) : ""}</button>`).join("")}<button class="pm-i" id="pm-manage">${icon("settings", 16)}<span><b>Manage profiles…</b></span></button>`;
  document.body.append(m);
  const r = anchor.getBoundingClientRect(); m.style.left = `${Math.min(r.left, innerWidth - 270)}px`; m.style.bottom = `${innerHeight - r.top + 8}px`;
  const close = (e) => { if (!m.contains(e.target)) { m.remove(); removeEventListener("pointerdown", close, true); } };
  setTimeout(() => addEventListener("pointerdown", close, true), 0);
  m.querySelectorAll("[data-pf]").forEach((b) => (b.onclick = () => { switchProfile(settings, b.dataset.pf); saveSettings(); m.remove(); toast("Profile switched", "ok"); route(); }));
  m.querySelector("#pm-manage").onclick = () => { m.remove(); sessionStorage.setItem("setsec", "profiles"); go("/settings"); };
}

// Plugins: *.js files in %LOCALAPPDATA%\\AnyRec\\plugins get the AnyRec object (see the sample plugin there).
const pluginCmds = [];
async function loadPlugins() {
  const AnyRec = { api, settings, toast, go, registerCommand: (name, fn, ic = "sparkles") => pluginCmds.push([name, ic, fn]) };
  window.AnyRec = AnyRec;
  try { for (const p of await api.listPlugins()) { if (!p.code) continue; /* only plugins the user switched on */ try { new Function("AnyRec", p.code)(AnyRec); } catch (e) { toast(`Plugin ${p.name}: ${e}`, "err"); } } } catch { /* no plugins */ }
}

// Command palette: Ctrl+K from anywhere in the main window.
function palette() {
  if (document.querySelector(".palette")) return;
  const cmds = [["Open the recorder", "record", () => api.openDock()], ["Take a screenshot", "photo", async () => { const id = await api.screenshot({ mode: "screen", monitor: 0 }); go(`/edit/${encodeURIComponent(id)}`); }],
    ["Go to Home", "home", () => go("/record")], ["Go to Library", "library", () => go("/library")], ["Go to Studio", "studio", () => go("/studio")], ["Go to AI Studio", "sparkles", () => go("/agent")], ["Go to Tasks", "check", () => go("/tasks")], ["Go to Settings", "settings", () => go("/settings")],
    ["Open recordings folder", "folder", () => api.openFolder()], ["Record: Screen", "screen", () => { settings.pendingMode = "screen"; saveSettings("pendingMode"); setTimeout(() => api.openDock(), 400); }],
    ["Record: Region", "region", () => { settings.pendingMode = "region"; saveSettings("pendingMode"); setTimeout(() => api.openDock(), 400); }], ["Record: Window", "window", () => { settings.pendingMode = "window"; saveSettings("pendingMode"); setTimeout(() => api.openDock(), 400); }],
    ["Record: Camera only", "camera", () => { settings.pendingMode = "camera"; saveSettings("pendingMode"); setTimeout(() => api.openDock(), 400); }], ...pluginCmds];
  const ov = Object.assign(document.createElement("div"), { className: "overlay palette" });
  ov.innerHTML = `<div class="dlg" style="width:min(560px,92vw);padding:14px"><input class="fld" id="pq" placeholder="Type a command…" style="margin:0 0 8px"><div id="pl"></div></div>`;
  document.body.append(ov);
  const close = () => ov.remove(); let idx = 0, list = cmds;
  const draw = () => { document.getElementById("pl").innerHTML = list.map(([n, ic], i) => `<button class="pitem ${i === idx ? "on" : ""}" data-i="${i}">${icon(ic, 17)}<span>${n}</span></button>`).join("") || '<div class="mut" style="padding:12px">No match</div>'; $$(".pitem").forEach((b) => (b.onclick = () => { close(); list[+b.dataset.i][2](); })); };
  const q = document.getElementById("pq"); q.focus(); draw();
  q.oninput = () => { list = cmds.filter(([n]) => n.toLowerCase().includes(q.value.toLowerCase())); idx = 0; draw(); };
  q.onkeydown = (e) => { if (e.key === "Escape") close(); else if (e.key === "ArrowDown") { idx = Math.min(list.length - 1, idx + 1); draw(); e.preventDefault(); } else if (e.key === "ArrowUp") { idx = Math.max(0, idx - 1); draw(); e.preventDefault(); } else if (e.key === "Enter" && list[idx]) { close(); list[idx][2](); } };
  ov.onmousedown = (e) => { if (e.target === ov) close(); };
}
addEventListener("keydown", (e) => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); palette(); } });

async function boot() {
  if (!native()) {
    app.innerHTML = `<div class="empty" style="padding:120px 20px">AnyRec needs its desktop app.<br>Run <code>npm run tauri dev</code> to open it.</div>`;
    return;
  }
  await init();
  { const { initI18n } = await import("./i18n.js"); initI18n(settings.lang); }
  { const { applyAccent } = await import("./views/settings.js"); applyAccent(settings.accent); document.documentElement.classList.toggle("calm", !!settings.reduceMotion); }
  loadPlugins();
  addEventListener("resize", () => { if (settings.navCollapsed === undefined) document.querySelector(".shell")?.classList.toggle("collapsed", innerWidth < 1100); });
  api.on("lang-changed", () => location.reload());
  addEventListener("hashchange", route);
  api.on("recording-finished", (id) => {
    toast("Recording saved", "ok"); const a = settings.afterStop ?? "edit";
    if (a === "studio") { settings.studioAdd = id; saveSettings("studioAdd"); go("/studio"); } else if (a === "library") go("/library"); else if (a === "none") route(); else go(`/edit/${encodeURIComponent(id)}`);
  });
  api.on("recording-failed", (e) => toast(String(e), "err"));
  api.on("screenshot-saved", (id) => { toast("Screenshot saved", "ok"); go(`/edit/${encodeURIComponent(id)}`); });
  route();
  if (!settings.setupDone) { const { startWizard } = await import("./wizard.js"); startWizard(async (tour) => { route(); if (tour) { const { startTour } = await import("./tour.js"); startTour(); } }); }
}
boot();
