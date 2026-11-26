// AI Studio's workspace side: the file tree, the editor and the @ mention list.
import { api } from "../api.js";
import { toast, $, $$, icon, esc, confirmDialog } from "../ui.js";
import { highlight, language, findAll, lineOf, startOfLine, indent, newline, toggleComment } from "./code.js";

// unsaved text and open tabs survive leaving the screen, until AnyRec closes
const drafts = new Map(), opened_files = new Map();
let tabs = [], tabsRoot = null;

export function filesPanel({ tree, editor, chat, input, onMention }) {
  let root = null, list = [], rules = [], open = null, visible = false, filter = "";
  const opened = new Set();

  async function refresh() {
    const v = await api.workspaceView();
    root = v.root;
    list = root ? await api.workspaceFiles() : [];
    rules = root ? (await api.ruleFiles()).files.filter((f) => f.enabled) : [];
    // tabs belong to one folder, and a file that is gone loses its tab unless it holds unsaved text
    if (tabsRoot !== root) { tabs = []; tabsRoot = root; if (visible) hide(); }
    tabs = tabs.filter((p) => list.includes(p) || drafts.has(`${root}|${p}`));
    if (open && !tabs.includes(open.path)) hide();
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

  // the conversation comes back; the open tabs stay for next time
  function hide() { editor.hidden = true; chat.hidden = false; visible = false; open = null; }
  function closeEditor() { hide(); draw(); }
  async function closeTab(path) {
    const key = `${root}|${path}`;
    if (drafts.has(key) && !(await confirmDialog("Discard unsaved changes?", `${path} has changes that are not saved.`, "Discard"))) return;
    drafts.delete(key);
    const i = tabs.indexOf(path); tabs.splice(i, 1); opened_files.delete(key);
    if (open?.path !== path) return open ? tabBar() : undefined;
    const next = tabs[Math.min(i, tabs.length - 1)];
    if (next) show(next); else closeEditor();
  }
  function tabBar() {
    const bar = editor.querySelector(".age-tabs"); if (!bar) return;
    bar.innerHTML = tabs.map((p) => `<span class="age-tab ${open?.path === p ? "on" : ""}"><button data-go="${esc(p)}" title="${esc(p)}" dir="ltr">${esc(p.split("/").pop())}${drafts.has(`${root}|${p}`) ? " <i>●</i>" : ""}</button><button data-shut="${esc(p)}" title="Close tab">×</button></span>`).join("");
    $$("[data-go]", bar).forEach((b) => (b.onclick = () => show(b.dataset.go)));
    $$("[data-shut]", bar).forEach((b) => (b.onclick = () => closeTab(b.dataset.shut)));
  }
  async function show(path) {
    try {
      const key = `${root}|${path}`, draft = drafts.get(key);
      let file = opened_files.get(key);
      // a file without unsaved changes is read again, so it is never stale
      if (!file || !draft) { const got = await api.workspaceReadFile(path); file = { path, key, text: got.text, hash: got.hash, caret: file?.caret ?? 0, top: file?.top ?? 0 }; opened_files.set(key, file); }
      if (draft) file.hash = draft.hash;
      if (!tabs.includes(path)) { tabs.push(path); if (tabs.length > 12) { const old = tabs.findIndex((p) => !drafts.has(`${root}|${p}`)); if (old >= 0) tabs.splice(old, 1); } }
      open = file; visible = true;
      chat.hidden = true; editor.hidden = false;
      mount(file, draft);
      draw();
    } catch (e) { toast(String(e), "err"); }
  }
  function mount(file, draft) {
    const { path, key } = file, lang = language(path);
    editor.innerHTML = `<div class="age-tabs" role="tablist"></div>
      <div class="age-bar"><b dir="ltr">${esc(path)}</b><em id="ageState"></em><span class="sp"></span><button class="btn sm" id="ageFind" title="Find and replace (Ctrl+F)">Find</button><button class="btn sm" id="ageAsk" title="Ask the agent about the selected lines">Ask the agent</button><button class="btn sm" id="ageMention">Mention in chat</button><button class="btn sm" id="ageReload">Reload</button><button class="btn pri sm" id="ageSave" title="Ctrl+S">Save</button><button class="btn sm" id="ageClose">Back to chat</button></div>
      <div class="age-find" hidden><input class="in" id="ageQ" placeholder="Find" dir="auto"><span id="ageCount" class="mut"></span><button class="btn sm" id="agePrev">Previous</button><button class="btn sm" id="ageNext">Next</button><label><input type="checkbox" id="ageCase"> Match case</label><input class="in" id="ageR" placeholder="Replace with" dir="auto"><button class="btn sm" id="ageRep">Replace</button><button class="btn sm" id="ageAll">Replace all</button><button class="btn sm" id="ageFindX" title="Close">×</button></div>
      <div class="age-find" id="ageGoto" hidden><input class="in" id="ageLine" type="number" min="1" placeholder="Line number"><button class="btn sm" id="ageGo">Go</button></div>
      <div class="age-body"><pre class="age-nums" aria-hidden="true"></pre><div class="age-code"><pre class="age-hl" aria-hidden="true"></pre><textarea id="ageText" dir="ltr" spellcheck="false" wrap="off" autocomplete="off" aria-label="File contents"></textarea></div></div>
      <div class="age-status" dir="ltr"><span id="agePos"></span><span>${esc(lang ?? "plain text")}</span><span>${file.text.includes("\r\n") ? "CRLF" : "LF"}</span></div>`;
    const q = (x) => editor.querySelector(x);
    const area = q("#ageText"), nums = q(".age-nums"), colours = q(".age-hl");
    area.value = draft?.text ?? file.text;
    let frame = 0;
    const paint = () => { frame = 0; colours.innerHTML = `${highlight(area.value, lang)}\n `; sync(); };
    const sync = () => { colours.scrollTop = nums.scrollTop = area.scrollTop; colours.scrollLeft = area.scrollLeft; file.top = area.scrollTop; };
    const position = () => { const v = area.value, at = area.selectionStart; file.caret = at; const sel = area.selectionEnd - at; $("#agePos", editor).textContent = `Line ${lineOf(v, at)}, column ${at - v.lastIndexOf("\n", at - 1)}${sel ? ` (${sel} selected)` : ""}`; };
    const mark = () => {
      const dirty = area.value !== file.text.replace(/\r\n/g, "\n"), was = drafts.has(key);
      if (dirty) drafts.set(key, { text: area.value, hash: file.hash }); else drafts.delete(key);
      $("#ageState", editor).textContent = dirty ? "unsaved" : "";
      if (was !== dirty) { draw(); tabBar(); }
      const n = area.value.split("\n").length; if (nums.dataset.n !== String(n)) { nums.dataset.n = n; nums.textContent = `${Array.from({ length: n }, (_, i) => i + 1).join("\n")}\n `; }
    };
    // through the browser's own editing, so Ctrl+Z still works
    const change = (e) => {
      if (!e) return;
      area.focus(); area.setSelectionRange(e.from, e.to);
      if (!document.execCommand(e.insert ? "insertText" : "delete", false, e.insert)) { area.setRangeText(e.insert, e.from, e.to, "end"); area.dispatchEvent(new Event("input")); }
      area.setSelectionRange(e.start, e.end); position();
    };
    const goTo = (from, to = from) => { area.focus(); area.setSelectionRange(from, to); const h = parseFloat(getComputedStyle(area).lineHeight) || 19; area.scrollTop = Math.max(0, (lineOf(area.value, from) - 1) * h - area.clientHeight / 3); sync(); position(); };
    area.oninput = () => { mark(); position(); if (!frame) frame = requestAnimationFrame(paint); if (!q(".age-find").hidden) matches(); };
    area.onscroll = sync;
    area.onkeyup = area.onclick = area.onselect = position;
    const save = async () => {
      // the file keeps its line endings
      const text = file.text.includes("\r\n") ? area.value.replace(/\n/g, "\r\n") : area.value;
      try { file.hash = await api.workspaceSave(path, text, file.hash); file.text = text; if (area.isConnected && !editor.hidden) mark(); else drafts.delete(key); draw(); tabBar(); toast("Saved", "ok"); } catch (e) { toast(String(e), "err"); }
    };

    // find and replace
    const found = () => findAll(area.value, $("#ageQ", editor).value, $("#ageCase", editor).checked);
    const matches = () => { const m = found(), i = m.indexOf(area.selectionStart); $("#ageCount", editor).textContent = $("#ageQ", editor).value ? (m.length ? `${i >= 0 ? i + 1 : "–"} of ${m.length}` : "no matches") : ""; return m; };
    const step = (back) => {
      const m = found(), len = $("#ageQ", editor).value.length; if (!m.length) return matches();
      const at = area.selectionStart, selected = area.selectionEnd - at === len && m.includes(at);
      const next = back ? ([...m].reverse().find((x) => x < at) ?? m.at(-1)) : (m.find((x) => (selected ? x > at : x >= at)) ?? m[0]);
      const keep = document.activeElement; goTo(next, next + len); matches(); if (keep && keep !== area) keep.focus();
    };
    const replaceOne = () => { const len = $("#ageQ", editor).value.length, at = area.selectionStart, to = $("#ageR", editor).value; if (!len || area.selectionEnd - at !== len || !found().includes(at)) return step(false); change({ from: at, to: at + len, insert: to, start: at + to.length, end: at + to.length }); step(false); };
    const replaceAll = () => { const m = found(), len = $("#ageQ", editor).value.length, to = $("#ageR", editor).value; if (!m.length) return; let v = area.value; for (const x of [...m].reverse()) v = v.slice(0, x) + to + v.slice(x + len); change({ from: 0, to: area.value.length, insert: v, start: m[0], end: m[0] }); matches(); toast(`${m.length} replaced`, "ok"); };
    const openFind = () => { const bar = q(".age-find"); bar.hidden = false; $("#ageGoto", editor).hidden = true; const sel = area.value.slice(area.selectionStart, area.selectionEnd); if (sel && !sel.includes("\n")) $("#ageQ", editor).value = sel; $("#ageQ", editor).focus(); $("#ageQ", editor).select(); matches(); };
    const openGoto = () => { $("#ageGoto", editor).hidden = false; q(".age-find").hidden = true; $("#ageLine", editor).focus(); };
    const shut = () => { q(".age-find").hidden = true; $("#ageGoto", editor).hidden = true; area.focus(); };
    $("#ageFind", editor).onclick = openFind;
    $("#ageQ", editor).oninput = () => { matches(); };
    $("#ageCase", editor).onchange = matches;
    $("#ageQ", editor).onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); step(e.shiftKey); } };
    $("#ageR", editor).onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); replaceOne(); } };
    $("#ageNext", editor).onclick = () => step(false); $("#agePrev", editor).onclick = () => step(true);
    $("#ageRep", editor).onclick = replaceOne; $("#ageAll", editor).onclick = replaceAll; $("#ageFindX", editor).onclick = shut;
    const jump = () => { const n = Math.max(1, +$("#ageLine", editor).value || 1); shut(); goTo(startOfLine(area.value, n)); };
    $("#ageGo", editor).onclick = jump; $("#ageLine", editor).onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); jump(); } };

    editor.onkeydown = (e) => {
      const mod = e.ctrlKey || e.metaKey, k = e.key.toLowerCase(), a = area.selectionStart, b = area.selectionEnd;
      const take = (fn) => { e.preventDefault(); e.stopPropagation(); fn(); };
      if (mod && k === "s") return take(save);
      if (mod && (k === "f" || k === "h")) return take(openFind);
      if (mod && k === "g") return take(openGoto);
      if (mod && k === "w") return take(() => closeTab(path));
      if (e.key === "Escape" && (!q(".age-find").hidden || !$("#ageGoto", editor).hidden)) return take(shut);
      if (e.target !== area || e.isComposing) return;
      if (e.key === "Tab" && !mod) return take(() => change(indent(area.value, a, b, e.shiftKey)));
      if (e.key === "Enter" && !mod && !e.shiftKey) return take(() => change(newline(area.value, a, b, lang)));
      if (mod && e.key === "/") return take(() => change(toggleComment(area.value, a, b, lang)));
    };
    $("#ageSave", editor).onclick = save;
    $("#ageClose", editor).onclick = closeEditor;
    $("#ageReload", editor).onclick = async () => { if (drafts.has(key) && !(await confirmDialog("Discard unsaved changes?", "The file is read again from disk.", "Discard"))) return; drafts.delete(key); show(path); };
    $("#ageMention", editor).onclick = () => { closeEditor(); onMention(mentionText(path)); };
    $("#ageAsk", editor).onclick = () => {
      const v = area.value, a = area.selectionStart, b = area.selectionEnd;
      const part = a === b ? "" : `lines ${lineOf(v, a)}-${lineOf(v, Math.max(a, b - 1))}:\n\`\`\`\n${v.slice(a, b).slice(0, 6000).replace(/\n$/, "")}\n\`\`\`\n`;
      const unsaved = drafts.has(key) ? "(The editor has unsaved changes.)\n" : "";
      closeEditor(); onMention(`${mentionText(path)} ${part}${unsaved}`);
    };
    tabBar(); mark(); paint();
    area.setSelectionRange(file.caret, file.caret); area.scrollTop = file.top; sync(); position();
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
