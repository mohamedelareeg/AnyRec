const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const q = (s) => document.querySelector(s), qa = (s) => [...document.querySelectorAll(s)];
const click = (el) => el?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
const bag = new Set();
const grab = () => {
  const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  let n; while ((n = w.nextNode())) { const p = n.parentElement; if (!p || /SCRIPT|STYLE/.test(p.tagName)) continue; const t = n.nodeValue.replace(/\s+/g, " ").trim(); if (t && /[A-Za-z]{2}/.test(t)) bag.add(t); }
  qa("[placeholder],[title],[aria-label]").forEach((e) => { for (const a of ["placeholder", "title", "aria-label"]) { const v = e.getAttribute(a); if (v && /[A-Za-z]{2}/.test(v)) bag.add(v.trim()); } });
};
const S = window.__anyrec.settings;
document.querySelector('[data-t="skip"]')?.click();
// wizard
S.setupDone = false; const { startWizard } = await import("/src/wizard.js"); startWizard(() => {}); await sleep(800);
for (let i = 0; i < 7; i++) { grab(); if (q("#wznext")) { click(q("#wznext")); await sleep(300); } }
q(".wz")?.remove();
// tour text
const { TOUR } = await import("/src/tour.js"); for (const s of TOUR) { const d = document.createElement("div"); d.innerHTML = s.title + "|" + s.body; d.textContent.split("|").forEach((t) => bag.add(t.trim())); }
// pages
for (const page of ["record", "library", "settings", "studio"]) { location.hash = "#/" + page; await sleep(1500); grab(); }
// settings sections
location.hash = "#/settings"; await sleep(1200);
for (const b of qa("[data-sec]")) { click(b); await sleep(250); grab(); }
// studio
location.hash = "#/studio"; await sleep(1200); click(qa("button").find((b) => /new project/i.test(b.textContent))); await sleep(1500);
for (const t of ["media", "text", "elements", "caps", "anim", "looks"]) { click(qa("[data-lt]").find((b) => b.dataset.lt === t)); await sleep(350); grab(); }
click(qa("[data-lt]").find((b) => b.dataset.lt === "media")); await sleep(300); click(q("[data-addl]")); await sleep(1200);
for (const t of ["clip", "color", "audio", "anim"]) { click(qa("[data-rt]").find((b) => b.dataset.rt === t)); await sleep(350); qa(".isec").forEach((d) => (d.open = true)); grab(); }
click(q("#export")); await sleep(600); grab();
document.querySelector(".dlg,.modal,[role=dialog]")?.querySelector("button")?.click();
// library
location.hash = "#/library"; await sleep(1200); grab();
location.hash = "#/record";
return [...bag].sort();
