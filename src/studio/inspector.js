// Inspector polish: turns the flat property list into collapsible sections and makes every slider value typeable.
const state = new Map(); // "tab|title" -> open?
const FIRST = { clip: "Transform", color: "Adjust", audio: "Levels", anim: "Fades & motion", text: "Content" };
const DEFAULT_CLOSED = /^(crop|mask|keyframes|curve|speed ramp|timing|transition)/i;

export function enhanceInspector(root, c, tab) {
  const panel = root.querySelector(".ipanel"); if (!panel) return;
  const kids = [...panel.children]; const at = kids.findIndex((k) => k.classList.contains("tabs"));
  if (at < 0) return;
  const body = kids.slice(at + 1);
  if (!body.length) return;

  // ---- header: badge + name + duration
  const h = kids[0];
  if (h && h.classList.contains("row")) {
    const name = h.querySelector("h3")?.textContent ?? c.kind;
    const badge = { video: "▶", image: "🖼", audio: "♪", text: "T", shape: "■" }[c.kind] ?? "•";
    h.className = "ihead"; h.innerHTML = `<i class="ibadge k-${c.kind}">${badge}</i><div class="itx"><b>${name.replace(/</g, "&lt;")}</b><small>${c.kind}${c.dur ? ` · ${c.dur.toFixed(2)} s` : ""}${c.speed && c.speed !== 1 ? ` · ${c.speed}×` : ""}</small></div>`;
  }

  // ---- group the body into sections that start at every .grp heading
  const sections = []; let cur = { title: FIRST[tab] ?? "Properties", nodes: [] };
  for (const n of body) {
    if (n.classList?.contains("grp")) { if (cur.nodes.length) sections.push(cur); cur = { title: ((n.firstChild?.nodeType === 3 ? n.firstChild.textContent : n.textContent) || "").replace(/\s+/g, " ").trim() || "Section", nodes: [] }; }
    else cur.nodes.push(n);
  }
  if (cur.nodes.length) sections.push(cur);
  const wrap = document.createElement("div"); wrap.className = "isecs";
  sections.forEach((sec, i) => {
    const key = `${tab}|${sec.title.split(" ").slice(0, 2).join(" ")}`;
    const open = state.has(key) ? state.get(key) : i === 0 || !DEFAULT_CLOSED.test(sec.title);
    const d = document.createElement("details"); d.className = "isec"; d.open = open;
    const sm = document.createElement("summary"); sm.innerHTML = `<span>${sec.title.replace(/</g, "&lt;")}</span><i></i>`;
    d.append(sm); const inner = document.createElement("div"); inner.className = "isec-b"; sec.nodes.forEach((n) => inner.append(n)); d.append(inner);
    d.addEventListener("toggle", () => state.set(key, d.open));
    wrap.append(d);
  });
  body.forEach((n) => { if (n.parentNode === panel) n.remove(); });
  panel.append(wrap);

  // ---- typeable values: click a number, type, Enter
  panel.querySelectorAll(".if").forEach((row) => {
    const r = row.querySelector('input[type="range"]'), v = row.querySelector(".val"); if (!r || !v) return;
    v.contentEditable = "plaintext-only"; v.spellcheck = false; v.title = "Click to type a value"; v.classList.add("typeable");
    v.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); v.blur(); } else if (e.key === "Escape") { v.dataset.cancel = "1"; v.blur(); } e.stopPropagation(); };
    v.onfocus = () => { const t = v.textContent; v.dataset.orig = t; v.dataset.unit = t.replace(/^[-\d.]+/, ""); const sel = getSelection(); const rg = document.createRange(); rg.selectNodeContents(v); sel.removeAllRanges(); sel.addRange(rg); };
    v.onblur = () => {
      if (v.dataset.cancel) { delete v.dataset.cancel; v.textContent = v.dataset.orig; return; }
      const n = parseFloat(v.textContent.replace(",", "."));
      if (!Number.isFinite(n)) { v.textContent = v.dataset.orig; return; }
      const lo = +r.min, hi = +r.max; r.value = Math.min(hi, Math.max(lo, n));
      r.dispatchEvent(new PointerEvent("pointerdown")); r.dispatchEvent(new Event("input", { bubbles: true }));
    };
  });
}
