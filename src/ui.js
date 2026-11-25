import { api } from "./api.js";
import { icon } from "./icons.js";
export { icon };

export const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
export const fmt = (s) => { s = Math.max(0, s || 0); return `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`; };
export const fmtPrecise = (s) => { s = Math.max(0, s || 0); return `${Math.floor(s / 60)}:${(s % 60).toFixed(1).padStart(4, "0")}`; };
export const fmtSize = (b) => (b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : b >= 1048576 ? `${(b / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);
export const $ = (sel, root = document) => root.querySelector(sel);
export const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
export const html = (strings, ...v) => strings.reduce((a, s, i) => a + s + (v[i] ?? ""), "");

/** Real preview of a captured file (video frame or image). */
export function thumb(m, height = 150) {
  const url = api.src(m);
  const style = `width:100%;height:${height}px;object-fit:cover;border-radius:12px;display:block;background:#0b0c10`;
  if (!url) return `<div style="height:${height}px;border-radius:12px;background:linear-gradient(135deg,${m.colors[0]},${m.colors[1]})"></div>`;
  return m.kind === "image"
    ? `<img src="${url}" alt="" loading="lazy" style="${style}">`
    : `<video src="${url}#t=0.1" preload="metadata" muted style="${style}" data-dur></video>`;
}

// -------------------------------------------------------------- toast + dialogs
export function toast(msg, kind = "") {
  const t = Object.assign(document.createElement("div"), { className: `toast ${kind}`, innerHTML: `${icon(kind === "err" ? "warn" : kind === "ok" ? "check" : "info", 16)}<span></span>` });
  t.querySelector("span").textContent = msg;
  document.body.append(t);
  setTimeout(() => t.remove(), kind === "err" ? 5000 : 2400);
}

function modal(inner, { onMount } = {}) {
  return new Promise((resolve) => {
    const ov = Object.assign(document.createElement("div"), { className: "overlay dialog", innerHTML: `<div class="dlg">${inner}</div>` });
    const done = (v) => { ov.remove(); removeEventListener("keydown", key, true); resolve(v); };
    const key = (e) => { if (e.key === "Escape") { e.stopPropagation(); done(null); } };
    addEventListener("keydown", key, true);
    ov.addEventListener("mousedown", (e) => { if (e.target === ov) done(null); });
    document.body.append(ov);
    onMount?.(ov, done);
  });
}

export const confirmDialog = (title, body, okLabel = "Delete", danger = true) =>
  modal(`<h3>${esc(title)}</h3><p class="mut">${esc(body)}</p><div class="row end"><button class="btn ghost" data-no>Cancel</button><button class="btn ${danger ? "danger" : "pri"}" data-ok>${esc(okLabel)}</button></div>`, {
    onMount: (ov, done) => { $("[data-no]", ov).onclick = () => done(false); const ok = $("[data-ok]", ov); ok.onclick = () => done(true); ok.focus(); },
  }).then((v) => !!v);

export const promptDialog = (title, value = "", okLabel = "Save") =>
  modal(`<h3>${esc(title)}</h3><input class="fld" value="${esc(value)}" spellcheck="false"><div class="row end"><button class="btn ghost" data-no>Cancel</button><button class="btn pri" data-ok>${esc(okLabel)}</button></div>`, {
    onMount: (ov, done) => {
      const i = $("input", ov); i.focus(); i.select();
      const ok = () => done(i.value.trim() || null);
      $("[data-no]", ov).onclick = () => done(null); $("[data-ok]", ov).onclick = ok;
      i.onkeydown = (e) => { if (e.key === "Enter") ok(); };
    },
  });

/** Small popup menu at the pointer: items = [[label, fn, danger?]] */
export function contextMenu(x, y, items) {
  $$(".ctx").forEach((m) => m.remove());
  const m = Object.assign(document.createElement("div"), { className: "ctx" });
  m.innerHTML = items.map(([l, , d, ic], i) => (l === "-" ? "<hr>" : `<button data-i="${i}" class="${d ? "danger-t" : ""}">${ic ? icon(ic, 16) : ""}${esc(l)}</button>`)).join("");
  document.body.append(m);
  const r = m.getBoundingClientRect();
  m.style.left = `${Math.min(x, innerWidth - r.width - 8)}px`; m.style.top = `${Math.min(y, innerHeight - r.height - 8)}px`;
  const close = () => { m.remove(); removeEventListener("mousedown", away, true); };
  const away = (e) => { if (!m.contains(e.target)) close(); };
  addEventListener("mousedown", away, true);
  $$("button[data-i]", m).forEach((b) => (b.onclick = () => { close(); items[b.dataset.i][1](); }));
}

export const downloadFreeCopy = async (text) => { await navigator.clipboard.writeText(text); toast("Copied"); };
