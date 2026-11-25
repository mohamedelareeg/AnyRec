// Live montage: a pad of one-key actions (Alt+Shift+1…9) that fire effects, big callouts, counters and markers while recording.
// Effects are baked into the video by the Rust frame pipeline (zoom punch, shake, flash, glitch, freeze…); callouts and counters are drawn by the overlay layer.
import { api } from "./api.js";
import { fillTokens } from "./profiles.js";

export const FX_KINDS = {
  punch: ["Zoom punch", "🔍"], shake: ["Screen shake", "📳"], flash: ["White flash", "⚡"], dip: ["Dip to black", "🌑"], glitch: ["Glitch", "👾"], blur: ["Blur pulse", "🌫"], pixel: ["Pixelate", "🟦"],
  vignette: ["Dark vignette", "🕳"], bw: ["Black & white", "🎞"], invert: ["Invert flash", "🔄"], freeze: ["Freeze frame", "🧊"],
  tint_red: ["Red tint", "🟥"], tint_gold: ["Gold tint", "🟨"], tint_blue: ["Blue tint", "🟦"], tint_green: ["Green tint", "🟩"], tint_pink: ["Pink tint", "🟪"],
};
export const CALLOUT_STYLES = { impact: "Impact slam", stamp: "Stamp", slide: "Slide bar", neon: "Neon", gold: "Gold shine", glitch: "Glitch" };
export const COUNTERS = { "": "No counter", kills: "Kills +1", deaths: "Deaths +1", combo: "Combo +1", score: "Score +1" };

const S = (emoji, name, fx = [], text = "", style = "impact", color = "#ff3b3b", extra = {}) => ({ emoji, name, fx, text, style, color, sec: 1.6, counter: "", marker: "", ...extra });

export const KITS = {
  gameplay: { name: "Gameplay", desc: "Kills, clutches, victories and deaths", slots: [
    S("💀", "Kill", ["punch", "flash"], "KILL", "impact", "#ff3b3b", { counter: "kills" }), S("🎯", "Headshot", ["shake", "tint_red"], "HEADSHOT", "stamp", "#ff3b3b", { counter: "kills" }),
    S("🔥", "Clutch", ["vignette", "bw", "punch"], "CLUTCH!", "gold", "#ffd23c", { sec: 2.2 }), S("🏆", "Victory", ["flash", "punch", "tint_gold"], "VICTORY", "gold", "#ffd23c", { sec: 2.6 }),
    S("☠️", "Death", ["glitch", "dip"], "WASTED", "glitch", "#ff3b3b", { counter: "deaths", sec: 2 }), S("🤝", "GG", [], "GG", "neon", "#3bffe0"),
    S("⚡", "Hype", ["punch", "glitch"], "", "impact"), S("⭐", "Highlight", [], "★ HIGHLIGHT", "slide", "#ffd23c", { marker: "Highlight" }),
    S("🔁", "Combo", ["punch"], "COMBO ×{combo}", "impact", "#ff8a3b", { counter: "combo" }) ] },
  fight: { name: "Fight / action", desc: "Hits, combos, K.O. and finishers", slots: [
    S("👊", "Hit", ["shake", "tint_red"], "HIT!", "impact", "#ff3b3b", { counter: "combo" }), S("⚡", "Combo", ["punch"], "COMBO ×{combo}", "impact", "#ff8a3b", { counter: "combo" }),
    S("🛡", "Block", ["tint_blue"], "BLOCKED", "slide", "#4c8dff"), S("✨", "Perfect", ["flash", "tint_gold"], "PERFECT!", "gold", "#ffd23c"),
    S("💥", "K.O.", ["freeze", "flash", "shake"], "K.O.", "stamp", "#ff3b3b", { sec: 2.4, marker: "K.O." }), S("🔔", "Round start", ["dip"], "FIGHT!", "impact", "#ffffff", { sec: 1.8 }),
    S("🌀", "Finisher", ["punch", "glitch", "invert"], "FINISH HIM", "glitch", "#ff3b3b", { sec: 2.2 }), S("🔴", "Critical", ["vignette", "bw"], "CRITICAL", "neon", "#ff3b3b"),
    S("⭐", "Highlight", [], "★ HIGHLIGHT", "slide", "#ffd23c", { marker: "Highlight" }) ] },
  tutorial: { name: "Tutorial", desc: "Emphasis, tips and warnings for teaching", slots: [
    S("🔍", "Emphasize", ["punch"]), S("👀", "Pay attention", ["vignette"], "PAY ATTENTION", "slide", "#4c8dff", { sec: 2 }), S("❗", "Important", ["tint_gold"], "IMPORTANT", "stamp", "#ffd23c"),
    S("💡", "Pro tip", [], "PRO TIP", "neon", "#3bffe0"), S("🙈", "Blur secret", ["blur"], "", "impact"), S("❌", "Avoid this", ["shake", "tint_red"], "AVOID THIS", "stamp", "#ff3b3b"),
    S("✅", "Done", ["flash", "tint_green"], "DONE!", "impact", "#30d158"), S("➡️", "Next step", ["punch"], "NEXT STEP", "slide", "#ffffff", { marker: "Step" }), S("⭐", "Highlight", [], "★", "slide", "#ffd23c", { marker: "Highlight" }) ] },
  talk: { name: "Talk / podcast", desc: "Reactions and cuts for conversations", slots: [
    S("😂", "Laugh", ["shake"], "😂", "impact", "#ffd23c"), S("😮", "Wow", ["punch"], "WOW", "impact", "#ffd23c"), S("👏", "Applause", ["tint_gold"], "👏 👏 👏", "impact", "#ffd23c"),
    S("✔", "Fact check", [], "FACT CHECK", "slide", "#30d158"), S("🔀", "Topic change", ["dip"], "NEXT TOPIC", "slide", "#ffffff", { sec: 2 }), S("💬", "Quote", ["vignette"], "", "impact"),
    S("✂", "Funny cut", ["glitch"], "", "impact"), S("🔇", "Bleep", ["pixel"], "BLEEP", "stamp", "#ff3b3b"), S("⭐", "Highlight", [], "★", "slide", "#ffd23c", { marker: "Highlight" }) ] },
};

export const slotsOf = (s) => (Array.isArray(s.liveSlots) && s.liveSlots.length ? s.liveSlots : structuredClone(KITS[s.liveKit ?? "gameplay"]?.slots ?? KITS.gameplay.slots));
const counters = (s) => (s.liveCounters ??= { kills: 0, deaths: 0, combo: 0, score: 0 });

function counterItems(s) {
  const c = counters(s);
  return [["kills", "KILLS", "#ff3b3b"], ["deaths", "DEATHS", "#9aa0b4"], ["combo", "COMBO", "#ff8a3b"], ["score", "SCORE", "#ffd23c"]].filter(([k]) => c[k] > 0 || slotsOf(s).some((sl) => sl.counter === k)).map(([k, label, color]) => ({ key: k, label, value: c[k], color }));
}

/** Fire one slot: effects (Rust), callout and counters (overlay layer), marker (sidecar). */
export async function runSlot(s, slot, recording = true) {
  if (!slot) return;
  if (slot.counter) { counters(s)[slot.counter]++; api.emit("live-counter", { items: counterItems(s) }); }
  (slot.fx ?? []).forEach((k, i) => setTimeout(() => api.fxTrigger?.(k).catch(() => {}), i * 70));
  const c = counters(s);
  const text = fillTokens((slot.text ?? "").replace(/\{(combo|kills|deaths|score)\}/g, (m, k) => c[k]));
  if (text) api.emit("live-callout", { text, style: slot.style ?? "impact", color: slot.color ?? "#ff3b3b", sec: slot.sec ?? 1.6 });
  if (slot.marker && recording) api.addMarker(slot.marker, false).catch(() => {});
}
export function resetCounters(s) { s.liveCounters = { kills: 0, deaths: 0, combo: 0, score: 0 }; api.emit("live-counter", { items: counterItems(s) }); }
export function sendCounters(s) { api.emit("live-counter", { items: counterItems(s) }); }

// ---------------------------------------------------------------- dock UI
const esc = (v) => String(v ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

/** The pad shown while recording (inside the Live panel). */
export function padHtml(s) {
  const sl = slotsOf(s);
  return `<div class="mpad">${sl.slice(0, 9).map((x, i) => `<button class="mbtn" data-mrun="${i}" title="Alt+Shift+${i + 1}"><i>${esc(x.emoji)}</i><b>${esc(x.name)}</b><kbd>${i + 1}</kbd></button>`).join("")}</div>
    <div class="row gap" style="margin:6px 0 0"><span class="mut" style="font-size:12px">Alt+Shift+1…9 from any app · effects are recorded into the video</span><span class="sp"></span><button class="btn sm ghost" data-mreset="1">Reset counters</button></div>`;
}

/** The setup editor (Montage tab, before recording). */
export function montageHtml(s) {
  const kit = s.liveKit ?? "gameplay", sl = slotsOf(s);
  return `<div class="mkits">${Object.entries(KITS).map(([k, v]) => `<button class="mkit ${kit === k ? "on" : ""}" data-mkit="${k}"><b>${v.name}</b><small>${v.desc}</small></button>`).join("")}</div>
    <div class="hint" style="margin:4px 0 8px">Press a pad button or <b>Alt+Shift+1…9</b> while recording to fire its effects, a big callout, a counter and a marker. Effects appear only in the recorded video — start a recording to see them.</div>
    <div class="mslots">${sl.map((x, i) => `<div class="mslot" data-ms="${i}">
      <div class="mhead"><kbd>Alt+Shift+${i + 1}</kbd><input class="in emo" data-mf="emoji" value="${esc(x.emoji)}" maxlength="4"><input class="in" data-mf="name" value="${esc(x.name)}" placeholder="Name"><span class="sp"></span><button class="btn sm" data-mtest="${i}">Test callout</button><button class="ib" data-mdel="${i}" title="Remove">✕</button></div>
      <div class="mfx">${Object.entries(FX_KINDS).map(([k, [n, e]]) => `<button class="chip ${x.fx?.includes(k) ? "on" : ""}" data-mfx="${k}" title="${n}">${e} ${n}</button>`).join("")}</div>
      <div class="mrow2"><input class="in" data-mf="text" value="${esc(x.text)}" placeholder="Callout text — {combo} {kills} {deaths} {channel}">
        <select data-mf="style">${Object.entries(CALLOUT_STYLES).map(([k, n]) => `<option value="${k}" ${x.style === k ? "selected" : ""}>${n}</option>`).join("")}</select>
        <input type="color" data-mf="color" value="${x.color ?? "#ff3b3b"}"><select data-mf="counter">${Object.entries(COUNTERS).map(([k, n]) => `<option value="${k}" ${(x.counter ?? "") === k ? "selected" : ""}>${n}</option>`).join("")}</select>
        <input class="in" data-mf="marker" value="${esc(x.marker)}" placeholder="Marker label (optional)" style="width:150px"></div></div>`).join("")}</div>
    <div class="row gap" style="margin-top:8px">${sl.length < 9 ? '<button class="btn sm" id="maddslot">+ Add action</button>' : ""}<button class="btn sm ghost" id="mresetkit">Reset to “${KITS[kit]?.name ?? "kit"}” defaults</button></div>`;
}

export function bindMontage(root, s, { persist, render }) {
  const sl = () => (s.liveSlots = slotsOf(s));
  root.querySelectorAll("[data-mkit]").forEach((b) => (b.onclick = () => { s.liveKit = b.dataset.mkit; s.liveSlots = structuredClone(KITS[s.liveKit].slots); persist(); render(); }));
  root.querySelectorAll(".mslot").forEach((row) => {
    const i = +row.dataset.ms;
    row.querySelectorAll("[data-mf]").forEach((inp) => { const f = inp.dataset.mf; const on = () => { sl()[i][f] = inp.value; persist(); }; inp.oninput = on; inp.onchange = on; });
    row.querySelectorAll("[data-mfx]").forEach((b) => (b.onclick = () => { const x = sl()[i]; const k = b.dataset.mfx; x.fx = x.fx?.includes(k) ? x.fx.filter((q) => q !== k) : [...(x.fx ?? []), k]; persist(); render(); }));
  });
  root.querySelectorAll("[data-mtest]").forEach((b) => (b.onclick = () => { const x = sl()[+b.dataset.mtest]; runSlot(s, { ...x, counter: "", fx: [], marker: "" }, false); }));
  root.querySelectorAll("[data-mdel]").forEach((b) => (b.onclick = () => { sl().splice(+b.dataset.mdel, 1); persist(); render(); }));
  const add = root.querySelector("#maddslot"); if (add) add.onclick = () => { sl().push({ emoji: "✨", name: "New action", fx: ["punch"], text: "", style: "impact", color: "#ff3b3b", sec: 1.6, counter: "", marker: "" }); persist(); render(); };
  const rst = root.querySelector("#mresetkit"); if (rst) rst.onclick = () => { s.liveSlots = structuredClone(KITS[s.liveKit ?? "gameplay"].slots); persist(); render(); };
}
export function bindPad(root, s) {
  root.querySelectorAll("[data-mrun]").forEach((b) => (b.onclick = () => runSlot(s, slotsOf(s)[+b.dataset.mrun])));
  const r = root.querySelector("[data-mreset]"); if (r) r.onclick = () => resetCounters(s);
}
