import { api, settings, saveSettings } from "../api.js";
import { $, $$, esc, fmt, fmtSize, thumb, toast, confirmDialog, promptDialog, contextMenu, icon } from "../ui.js";
import { go, onLeave } from "../main.js";

let filter = "all", q = "", favOnly = false;

export async function renderLibrary(el) {
  const s = settings;
  let items = await api.list();
  let selected = new Set();
  let alive = true;
  onLeave(() => { alive = false; removeEventListener("keydown", onKey); });

  const sorters = { newest: (a, b) => b.modified - a.modified, oldest: (a, b) => a.modified - b.modified, name: (a, b) => a.name.localeCompare(b.name), size: (a, b) => b.sizeBytes - a.sizeBytes };
  const isFav = (m) => s.favs.includes(m.id);
  const visible = () => items.filter((m) => (filter === "all" || (filter === "video" ? m.kind === "video" : m.kind === "image")) && (!favOnly || isFav(m)) && m.name.toLowerCase().includes(q.toLowerCase())).sort(sorters[s.sort] ?? sorters.newest);
  const totalBytes = () => items.reduce((a, m) => a + m.sizeBytes, 0);

  el.innerHTML = `<div class="page-h"><div><h1>Library</h1><p id="stats"></p></div>
      <span class="sp row gap"><div class="search">${icon("search", 16)}<input class="srch" id="q" placeholder="Search recordings…" value="${esc(q)}"></div><button class="btn" id="folder">${icon("folder", 16)} Open folder</button></span></div>
    <div class="row wrap toolbar" style="margin-bottom:18px">${[["all", "All", "library"], ["video", "Videos", "film"], ["image", "Screenshots", "image"]].map(([k, l, ic]) => `<button class="tab" data-f="${k}">${icon(ic, 15)}${l}</button>`).join("")}<button class="tab" id="favf">${icon("star", 15)}Favorites</button>
      <span class="sp row gap"><select id="sort" class="sel"><option value="newest">Newest first</option><option value="oldest">Oldest first</option><option value="name">Name</option><option value="size">Largest</option></select>
      <div class="seg"><button data-v="grid" title="Grid">${icon("grid", 16)}</button><button data-v="list" title="List">${icon("list", 16)}</button></div></span></div>
    <div id="content"></div><div class="selbar" id="selbar" hidden></div>`;

  const content = $("#content", el);
  $("#sort", el).value = s.sort;

  function actions(m) {
    return [
      ["Open", () => go(`/edit/${encodeURIComponent(m.id)}`), false, "open"],
      ...(m.kind === "video" ? [["Edit in Studio", () => { s.studioAdd = m.id; saveSettings("studioAdd"); go("/studio"); }, false, "studio"]] : []),
      [isFav(m) ? "Remove from favorites" : "Add to favorites", () => toggleFav(m), false, "star"],
      ["Rename…", () => rename(m), false, "edit"],
      ["-"],
      ["Share / upload…", () => { const r = document.querySelector(`[data-id="${CSS.escape(m.id)}"]`)?.getBoundingClientRect(); contextMenu((r?.left ?? 300) + 20, (r?.top ?? 300) + 40, [["YouTube Studio", () => share("https://studio.youtube.com", m), false, "external"], ["Vimeo", () => share("https://vimeo.com/upload", m), false, "external"], ["Google Drive", () => share("https://drive.google.com/drive/my-drive", m), false, "external"], ["WeTransfer", () => share("https://wetransfer.com", m), false, "external"]]); }, false, "upload"],
      ["Show in folder", () => api.reveal(m.id), false, "folder"],
      ["Copy file path", async () => { await navigator.clipboard.writeText(m.path); toast("Path copied", "ok"); }, false, "copy"],
      ["-"],
      ["Move to Recycle Bin", () => remove([m]), true, "trash"],
    ];
  }
  async function share(url, m) { await api.openUrl(url).catch((e) => toast(String(e), "err")); api.reveal(m.id).catch(() => {}); toast("The file is selected in Explorer — drag it onto the page", "ok"); }
  function toggleFav(m) { s.favs = isFav(m) ? s.favs.filter((x) => x !== m.id) : [...s.favs, m.id]; saveSettings("favs"); draw(); }
  async function rename(m) {
    const name = await promptDialog("Rename", m.name); if (!name || name === m.name) return;
    try { const nid = await api.rename(m.id, name); if (isFav(m)) s.favs = s.favs.map((x) => (x === m.id ? nid : x)); saveSettings("favs"); items = await api.list(); draw(); toast("Renamed", "ok"); } catch (e) { toast(String(e), "err"); }
  }
  async function remove(list) {
    const ok = await confirmDialog(list.length > 1 ? `Move ${list.length} items to the Recycle Bin?` : "Move to Recycle Bin?", list.length > 1 ? "They can be restored from the Windows Recycle Bin." : `“${list[0].name}” can be restored from the Windows Recycle Bin.`);
    if (!ok) return;
    try { await api.remove(list.map((m) => m.id)); s.favs = s.favs.filter((f) => !list.some((m) => m.id === f)); saveSettings("favs"); items = await api.list(); selected.clear(); draw(); toast(`Moved ${list.length} to Recycle Bin`, "ok"); } catch (e) { toast(String(e), "err"); }
  }

  function cardHtml(m) {
    return `<div class="card lib ${selected.has(m.id) ? "sel" : ""}" data-id="${esc(m.id)}"><div class="tw">${thumb(m, 140)}
      <button class="chk ${selected.has(m.id) ? "on" : ""}" data-chk>${selected.has(m.id) ? icon("check", 14) : ""}</button><button class="star ${isFav(m) ? "on" : ""}" data-star>${icon(isFav(m) ? "starfill" : "star", 15)}</button>
      ${m.kind === "video" ? '<span class="dur">…</span>' : ""}<button class="more" data-more>${icon("more", 16)}</button></div>
      <div class="cap"><b>${esc(m.name)}</b><small>${m.kind === "video" ? "Video" : "Screenshot"} · ${fmtSize(m.sizeBytes)} · ${m.day}</small></div></div>`;
  }
  function rowHtml(m) {
    return `<div class="lrow ${selected.has(m.id) ? "sel" : ""}" data-id="${esc(m.id)}"><button class="chk ${selected.has(m.id) ? "on" : ""}" data-chk>${selected.has(m.id) ? icon("check", 14) : ""}</button><div class="tw lt">${thumb(m, 54)}</div>
      <b class="grow">${esc(m.name)} ${isFav(m) ? icon("starfill", 13) : ""}</b><span class="mut w90">${m.kind === "video" ? '<span data-rdur>…</span>' : "Image"}</span><span class="mut w90">${fmtSize(m.sizeBytes)}</span><span class="mut w120">${m.day}</span><button class="more" data-more>${icon("more", 16)}</button></div>`;
  }

  function draw() {
    if (!alive) return;
    const list = visible();
    $("#stats", el).textContent = `${items.length} item${items.length === 1 ? "" : "s"} · ${fmtSize(totalBytes())} on disk`;
    $$("[data-f]", el).forEach((b) => b.classList.toggle("on", !favOnly && b.dataset.f === filter));
    $("#favf", el).classList.toggle("on", favOnly);
    $$(".seg [data-v]", el).forEach((b) => b.classList.toggle("on", b.dataset.v === s.view));
    if (!list.length) {
      content.innerHTML = `<div class="empty">${icon("film", 34)}${items.length ? "No matches — try a different search or filter." : "Nothing here yet.<br>Record your screen or take a screenshot and it will show up here."}</div>`;
    } else if (s.view === "list") {
      content.innerHTML = `<div class="lhead"><span style="width:28px"></span><span style="width:96px"></span><span class="grow">Name</span><span class="w90">Length</span><span class="w90">Size</span><span class="w120">Date</span><span style="width:32px"></span></div>${list.map(rowHtml).join("")}`;
    } else {
      const groups = s.sort === "newest" ? [...new Set(list.map((m) => m.day))] : [null];
      content.innerHTML = groups.map((g) => `${g ? `<div class="grp">${g}</div>` : ""}<div class="grid4">${list.filter((m) => !g || m.day === g).map(cardHtml).join("")}</div>`).join("");
    }
    $$("video[data-dur]", content).forEach((v) => { v.onloadedmetadata = () => { const n = v.closest(".card, .lrow"); const d = n?.querySelector(".dur, [data-rdur]"); if (d && isFinite(v.duration)) d.textContent = fmt(v.duration); }; });
    $$("[data-id]", content).forEach((n) => {
      const m = items.find((x) => x.id === n.dataset.id);
      n.onclick = (e) => {
        if (e.target.closest("[data-chk]") || (selected.size && !e.target.closest("[data-more],[data-star]"))) { selected.has(m.id) ? selected.delete(m.id) : selected.add(m.id); return draw(); }
        if (e.target.closest("[data-star]")) return toggleFav(m);
        if (e.target.closest("[data-more]")) { const r = e.target.getBoundingClientRect(); return contextMenu(r.left, r.bottom + 4, actions(m)); }
        go(`/edit/${encodeURIComponent(m.id)}`);
      };
      n.oncontextmenu = (e) => { e.preventDefault(); contextMenu(e.clientX, e.clientY, actions(m)); };
    });
    const bar = $("#selbar", el);
    bar.hidden = !selected.size;
    bar.innerHTML = selected.size ? `<b>${selected.size} selected</b><button class="btn sm" id="selall">Select all</button><button class="btn sm ghost" id="selno">Clear</button><button class="btn sm danger" id="seldel">${icon("trash", 14)} Recycle Bin</button>` : "";
    if (selected.size) {
      $("#selall", el).onclick = () => { visible().forEach((m) => selected.add(m.id)); draw(); };
      $("#selno", el).onclick = () => { selected.clear(); draw(); };
      $("#seldel", el).onclick = () => remove(items.filter((m) => selected.has(m.id)));
    }
  }

  $$("[data-f]", el).forEach((b) => (b.onclick = () => { filter = b.dataset.f; favOnly = false; draw(); }));
  $("#favf", el).onclick = () => { favOnly = !favOnly; draw(); };
  $("#sort", el).onchange = (e) => { s.sort = e.target.value; saveSettings("sort"); draw(); };
  $$(".seg [data-v]", el).forEach((b) => (b.onclick = () => { s.view = b.dataset.v; saveSettings("view"); draw(); }));
  $("#q", el).oninput = (e) => { q = e.target.value; draw(); };
  $("#folder", el).onclick = () => api.openFolder();
  const onKey = (e) => { if (e.key === "Escape" && selected.size && !document.querySelector(".dialog")) { selected.clear(); draw(); } if (e.key === "Delete" && selected.size && !document.querySelector(".dialog") && e.target.tagName !== "INPUT") remove(items.filter((m) => selected.has(m.id))); };
  addEventListener("keydown", onKey);
  draw();
}
