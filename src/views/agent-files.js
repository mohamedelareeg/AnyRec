// AI Studio's workspace side: the file tree, the editor and the @ mention list.
import { api } from "../api.js";
import { toast, $, $$, icon, esc, confirmDialog } from "../ui.js";

// unsaved text survives leaving the screen, until AnyRec closes
const drafts = new Map();

export function filesPanel({ tree, editor, chat, input, onMention }) {
  let root = null, list = [], rules = [], open = null, filter = "";
  const opened = new Set();

  async function refresh() {
    const v = await api.workspaceView();
    root = v.root;
    list = root ? await api.workspaceFiles() : [];
    rules = root ? (await api.ruleFiles()).files.filter((f) => f.enabled) : [];
    if (open && (!root || !list.includes(open.path))) hide();
    draw();
  }
  function rows() {
    if (filter) return list.filter((p) => p.toLowerCase().includes(filter)).slice(0, 200).map((p) => file(p, 0, p));
    const out = [], seen = new Set();
    for (const p of list) {
      const parts = p.split("/");
      let shown = true;
      for (let i = 0; i < parts.length - 1 && shown; i++) {
        const dir = parts.slice(0, i + 1).join("/");
        if (!seen.has(dir)) { seen.add(dir); out.push(`<button class="agf dir" data-dir="${esc(dir)}" style="--d:${i}">${icon(opened.has(dir) ? "folder" : "right", 13)}<span dir="ltr">${esc(parts[i])}</span></button>`); }
        shown = opened.has(dir);
      }
      if (shown) out.push(file(p, parts.length - 1, parts.at(-1)));
      if (out.length > 600) break;
    }
    return out;
  }
  const file = (p, depth, label) => `<button class="agf ${open?.path === p ? "on" : ""}" data-file="${esc(p)}" style="--d:${depth}" title="${esc(p)}"><span dir="ltr">${esc(label)}</span>${drafts.has(`${root}|${p}`) ? "<i>●</i>" : ""}</button>`;
  function draw() {
    if (!root) { tree.innerHTML = '<p class="mut">No folder is open.</p><button class="btn sm pri" id="agfOpen">Open a folder</button>'; $("#agfOpen", tree).onclick = pick; return; }
    const had = document.activeElement?.id === "agfFind";
    tree.innerHTML = `<input class="in" id="agfFind" placeholder="Filter files" value="${esc(filter)}" dir="ltr"><div class="agf-list">${rows().join("") || '<p class="mut">No files.</p>'}</div>`;
    const find = $("#agfFind", tree);
    find.oninput = () => { filter = find.value.toLowerCase(); draw(); };
    if (had) { find.focus(); find.setSelectionRange(find.value.length, find.value.length); }
    $$("[data-dir]", tree).forEach((b) => (b.onclick = () => { const d = b.dataset.dir; if (!opened.delete(d)) opened.add(d); draw(); }));
    $$("[data-file]", tree).forEach((b) => (b.onclick = () => show(b.dataset.file)));
  }
  async function pick() { try { const f = await api.pickFolder(); if (f) { await api.workspaceOpen(typeof f === "string" ? f : f.path); await refresh(); } } catch (e) { toast(String(e), "err"); } }

  function hide() { open = null; editor.hidden = true; editor.innerHTML = ""; chat.hidden = false; }
  async function show(path) {
    try {
      const got = await api.workspaceReadFile(path), key = `${root}|${path}`, draft = drafts.get(key);
      open = { path, key, text: got.text, hash: draft?.hash ?? got.hash };
      chat.hidden = true; editor.hidden = false;
      editor.innerHTML = `<div class="age-bar"><b dir="ltr">${esc(path)}</b><em id="ageState"></em><span class="sp"></span><button class="btn sm" id="ageMention">Mention in chat</button><button class="btn sm" id="ageReload">Reload</button><button class="btn pri sm" id="ageSave">Save</button><button class="btn sm" id="ageClose">Back to chat</button></div>
        <div class="age-body"><pre class="age-nums" aria-hidden="true"></pre><textarea id="ageText" dir="ltr" spellcheck="false" wrap="off" aria-label="File contents"></textarea></div>`;
      const area = $("#ageText", editor), nums = editor.querySelector(".age-nums");
      area.value = draft?.text ?? got.text;
      const mark = () => {
        const dirty = area.value !== open.text.replace(/\r\n/g, "\n");
        const was = drafts.has(key);
        if (dirty) drafts.set(key, { text: area.value, hash: open.hash }); else drafts.delete(key);
        if (was !== dirty) draw();
        $("#ageState", editor).textContent = dirty ? "unsaved" : "";
        const n = area.value.split("\n").length; if (nums.dataset.n !== String(n)) { nums.dataset.n = n; nums.textContent = Array.from({ length: n }, (_, i) => i + 1).join("\n"); }
      };
      area.oninput = () => { mark(); };
      area.onscroll = () => (nums.scrollTop = area.scrollTop);
      const save = async () => {
        // the file keeps its line endings
        const text = open.text.includes("\r\n") ? area.value.replace(/\n/g, "\r\n") : area.value;
        try { open.hash = await api.workspaceSave(path, text, open.hash); open.text = text; mark(); draw(); toast("Saved", "ok"); } catch (e) { toast(String(e), "err"); }
      };
      area.onkeydown = (e) => {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") { e.preventDefault(); save(); }
        else if (e.key === "Tab" && !e.shiftKey) { e.preventDefault(); area.setRangeText("  ", area.selectionStart, area.selectionEnd, "end"); mark(); }
      };
      $("#ageSave", editor).onclick = save;
      $("#ageClose", editor).onclick = () => { hide(); draw(); };
      $("#ageReload", editor).onclick = async () => { if (drafts.has(key) && !(await confirmDialog("Discard unsaved changes?", "The file is read again from disk.", "Discard"))) return; drafts.delete(key); show(path); };
      $("#ageMention", editor).onclick = () => { hide(); draw(); onMention(mentionText(path)); };
      mark(); draw();
    } catch (e) { toast(String(e), "err"); }
  }

  // ---- @ mentions ----
  const mentionText = (p) => (/\s/.test(p) ? `@"${p}"` : `@${p}`);
  const menu = document.createElement("div"); menu.className = "ag-at"; menu.hidden = true; input.parentElement.prepend(menu);
  let found = [], at = 0, start = 0;
  const close = () => { menu.hidden = true; found = []; };
  function suggest() {
    const before = input.value.slice(0, input.selectionStart), m = /(^|\s)@([^\s@"]*)$/.exec(before);
    if (!m || !root) return close();
    const q = m[2].toLowerCase(); start = before.length - m[2].length - 1;
    found = [...rules.filter((r) => r.name.toLowerCase().includes(q)).map((r) => ({ insert: `@${r.name}`, label: r.name, kind: "rule" })),
      ...list.filter((p) => p.toLowerCase().includes(q)).sort((a, b) => a.length - b.length).map((p) => ({ insert: mentionText(p), label: p, kind: "file" }))].slice(0, 8);
    if (!found.length) return close();
    at = 0; paint();
  }
  function paint() {
    menu.hidden = false;
    menu.innerHTML = found.map((f, i) => `<button class="${i === at ? "on" : ""}" data-i="${i}"><small>${f.kind}</small><span dir="ltr">${esc(f.label)}</span></button>`).join("");
    $$("[data-i]", menu).forEach((b) => (b.onpointerdown = (e) => { e.preventDefault(); take(+b.dataset.i); }));
  }
  function take(i) { input.setRangeText(`${found[i].insert} `, start, input.selectionStart, "end"); close(); input.dispatchEvent(new Event("input")); input.focus(); }
  /** True when the key belonged to the mention list. */
  function key(e) {
    if (menu.hidden) return false;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") { at = (at + (e.key === "ArrowDown" ? 1 : found.length - 1)) % found.length; paint(); }
    else if (e.key === "Enter" || e.key === "Tab") take(at);
    else if (e.key === "Escape") { e.stopPropagation(); close(); }
    else return false;
    e.preventDefault(); return true;
  }
  input.addEventListener("blur", () => setTimeout(close, 150));
  return { refresh, suggest, key, show, hide };
}
