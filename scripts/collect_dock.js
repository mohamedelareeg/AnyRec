const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const click = (el) => el?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
const bag = new Set();
const grab = () => {
  const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  let n; while ((n = w.nextNode())) { const p = n.parentElement; if (!p || /SCRIPT|STYLE/.test(p.tagName)) continue; const t = n.nodeValue.replace(/\s+/g, " ").trim(); if (t && /[A-Za-z]{2}/.test(t)) bag.add(t); }
  qa("[placeholder],[title],[aria-label]").forEach((e) => { for (const a of ["placeholder", "title", "aria-label"]) { const v = e.getAttribute(a); if (v && /[A-Za-z]{2}/.test(v)) bag.add(v.trim()); } });
};
const bs = () => qa("button");
const byText = (t) => bs().find((x) => x.textContent.trim() === t);
grab();
click(byText("Settings")); await sleep(500);
for (const t of ["Presets", "Video", "Audio", "Camera", "Effects", "Overlays", "Output"]) { click(qa(".tabs button, [role=tab], button").filter((x) => x.textContent.trim() === t).pop()); await sleep(500); grab(); }
// overlays: gallery + one overlay of each kind
click(byText("Overlays")); await sleep(500);
const { settings: S } = window.__anyrec;
const kinds = qa(".ovcard").map((b) => b.dataset.addov);
for (const k of kinds) {
  click(q(`.ovcard[data-addov="${k}"]`) ?? byText("Add overlay")); await sleep(300);
  if (!q(".ovcard") && !q(".designer")) { click(q("#ovaddtoggle")); await sleep(200); }
}
grab();
for (const row of qa(".ovn").slice(0, 15)) { click(row); await sleep(350); for (const tb of qa(".dtabs button")) { click(tb); await sleep(200); grab(); } }
// clean up what we added
for (let i = 0; i < 30; i++) { const d = q("[data-ovdel]"); if (!d) break; click(d); await sleep(150); }
S.overlays = [];
return [...bag].sort();
