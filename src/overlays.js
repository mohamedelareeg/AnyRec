// Overlay definitions shown on screen while recording (logo, subscribe animation, lower third, timer, frames…).
export const OV_TYPES = {
  logo: { name: "Logo", icon: "image", defaults: { pos: "tr", width: 180, anim: "fade", margin: 32 } },
  subscribe: { name: "Subscribe", icon: "subscribe", defaults: { pos: "bl", scale: 110, label: "SUBSCRIBE", channel: "{channel}", anim: "bounce", schedule: { mode: "interval", startSec: 20, everySec: 120, durSec: 7 } } },
  lowerthird: { name: "Lower third", icon: "lowerthird", defaults: { pos: "bl", title: "{name}", subtitle: "{tagline}", size: 26, accent: "#ff5a36", lstyle: "bar", anim: "slide", margin: 60, schedule: { mode: "once", startSec: 2, durSec: 8 } } },
  text: { name: "Text", icon: "type", defaults: { pos: "tc", text: "Your text here", size: 44, color: "#ffffff", bg: "", anim: "pop" } },
  timer: { name: "Timer · countdown", icon: "timer", defaults: { pos: "tl", mode: "elapsed", size: 24, anim: "fade", targetMin: 10, label: "" } },
  sticker: { name: "Sticker", icon: "sticker", defaults: { pos: "mr", emoji: "👍", size: 96, anim: "bounce", schedule: { mode: "interval", startSec: 30, everySec: 90, durSec: 4 } } },
  progress: { name: "Progress bar", icon: "progress", defaults: { pos: "bc", targetMin: 10, color: "#ff5a36", thickness: 6, anim: "none" } },
  banner: { name: "Banner / ticker", icon: "align", defaults: { pos: "bc", text: "Welcome! Follow for more · New video every week", scroll: true, height: 54, bgc: "#0b0c10", color: "#ffffff", size: 24, speed: 70, anim: "slide", margin: 0 } },
  goal: { name: "Goal / target", icon: "progress", defaults: { pos: "tr", label: "Follower goal", current: 120, target: 500, style: "bar", color: "#9146ff", width: 420, anim: "slide" } },
  stats: { name: "Stats card", icon: "list", defaults: { pos: "tl", title: "Live stats", items: "Viewers: 128\nLikes: 2.4K\nFollowers: 512", color: "#9146ff", size: 22, anim: "slide" } },
  agenda: { name: "Agenda · previous / next", icon: "layers", defaults: { pos: "ml", title: "Today's agenda", items: "Introduction\nSetup\nMain lesson\nPractice\nSummary", index: 0, style: "list", color: "#ff5a36", size: 22, anim: "slide", margin: 24 } },
  social: { name: "Social / follow", icon: "link", defaults: { pos: "br", platform: "twitch", handle: "{twitch}", cta: "Follow", size: 24, anim: "pop", schedule: { mode: "interval", startSec: 30, everySec: 180, durSec: 8 } } },
  pinned: { name: "Pinned message", icon: "pin", defaults: { pos: "tl", title: "Pinned", text: "Join the Discord · link in the description", color: "#ffd60a", size: 22, anim: "slide" } },
  alert: { name: "Alerts (live)", icon: "bell", defaults: { pos: "tc", size: 30, anim: "bounce", durSec: 5, margin: 70 } },
  clock: { name: "Clock & date", icon: "clock", defaults: { pos: "tr", size: 28, fmt: "24", seconds: false, date: true, anim: "fade", margin: 32 } },
  scoreboard: { name: "Scoreboard", icon: "list", defaults: { pos: "tc", title: "", teamA: "TEAM A", teamB: "TEAM B", scoreA: 0, scoreB: 0, colorA: "#ff3b3b", colorB: "#3b82ff", size: 28, anim: "slide", margin: 40 } },
  poll: { name: "Poll", icon: "layers", defaults: { pos: "mr", title: "Which one?", items: "Option A\nOption B\nOption C", votes: [0, 0, 0], color: "#9146ff", size: 22, anim: "slide", margin: 40 } },
  chat: { name: "Chat / comments", icon: "type", defaults: { pos: "bl", lines: "Alex: Great video!\nSam: Loved this tip 🔥\nNora: Subscribed!", max: 5, size: 20, color: "#9146ff", anim: "slide", margin: 40 } },
  frame: { name: "Frame", icon: "frame", defaults: { pos: "mc", style: "glow", color: "#ff5a36", width: 4, radius: 0, anim: "none" } },
};

export const SCHEDULES = {
  always: { label: "Always on", v: { mode: "always" } },
  rep60: { label: "Every minute · 6 s", v: { mode: "interval", startSec: 10, everySec: 60, durSec: 6 } },
  rep120: { label: "Every 2 min · 7 s", v: { mode: "interval", startSec: 20, everySec: 120, durSec: 7 } },
  rep300: { label: "Every 5 min · 8 s", v: { mode: "interval", startSec: 30, everySec: 300, durSec: 8 } },
  once: { label: "Once at start · 8 s", v: { mode: "once", startSec: 2, durSec: 8 } },
};
export const PACKS = {
  course: { name: "Course pack", desc: "Agenda with previous / next, progress bar, section title, timer", make: () => [
    { type: "agenda", pos: "bc", style: "navbar", title: "", margin: 0, size: 22 }, { type: "progress", targetMin: 20, color: "#ff5a36" },
    { type: "lowerthird", title: "Lesson title", subtitle: "Course · Instructor", schedule: { mode: "once", startSec: 2, durSec: 8 } }, { type: "timer", pos: "tl", mode: "elapsed" }] },
  presenter: { name: "Presenter pack", desc: "Now / next card, points list, timer and countdown", make: () => [
    { type: "agenda", pos: "tr", style: "nownext", title: "", size: 24 }, { type: "agenda", pos: "ml", style: "list", title: "Key points", items: "Problem\nIdea\nDemo\nResults\nQ&A" },
    { type: "timer", pos: "tl", mode: "countdown", targetMin: 15, label: "Time left" }] },
  stream: { name: "Live-stream pack", desc: "Goal bar, stats, social follow, pinned message, ticker, alerts", make: () => [
    { type: "goal", pos: "tr" }, { type: "stats", pos: "tl" }, { type: "social", pos: "br", platform: "twitch" }, { type: "pinned", pos: "bl" },
    { type: "banner", pos: "bc", text: "Thanks for watching! Like · Follow · Share" }, { type: "alert", pos: "tc" }] },
  tutorial: { name: "Tutorial pack", desc: "Logo, subscribe animation, lower third, timer", make: () => [
    { type: "logo", pos: "tr" }, { type: "subscribe", pos: "bl" }, { type: "lowerthird", title: "{name}", subtitle: "Tutorial title", schedule: { mode: "once", startSec: 2, durSec: 8 } }] },
};
export function packOverlays(key) { return PACKS[key].make().map((o) => ({ ...newOverlay(o.type), ...o, id: newOverlay(o.type).id })); }

const POS9 = ["tl", "tc", "tr", "ml", "mc", "mr", "bl", "bc", "br"];

export function newOverlay(type) {
  const t = OV_TYPES[type];
  return { id: `ov${Date.now().toString(36)}${Math.random().toString(36).slice(2, 5)}`, type, enabled: true, label: "", pos: "br", margin: 28, opacity: 1, anim: "pop", animOut: "fade", design: { theme: "darkpro" }, schedule: { mode: "always" }, ...structuredClone(t.defaults) };
}

const esc = (v) => String(v ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const rng = (o, k, min, max, step, unit = "", label) => `<div class="f"><label>${label}</label><input type="range" min="${min}" max="${max}" step="${step}" value="${o[k] ?? min}" data-ovf="${k}"><span class="val" data-unit="${unit}">${o[k] ?? min}${unit}</span></div>`;
const txt = (o, k, label, ph = "") => `<div class="f"><label>${label}</label><input class="in" type="text" value="${esc(o[k])}" placeholder="${ph}" data-ovf="${k}"></div>`;
const seg = (o, key, opts, label) => `<div class="f"><label>${label}</label><div class="seg">${opts.map(([v, l]) => `<button data-ovseg="${key}=${v}" class="${((key.startsWith("schedule.") ? o.schedule?.[key.slice(9)] : o[key]) ?? "") === v ? "on" : ""}">${l}</button>`).join("")}</div></div>`;

const area = (o, k, label, rows = 4) => `<div class="f" style="align-items:flex-start"><label>${label}</label><textarea class="in" rows="${rows}" data-ovf="${k}" style="width:210px">${esc(o[k])}</textarea></div>`;
const sel = (o, k, opts, label) => `<div class="f"><label>${label}</label><select data-ovf="${k}">${opts.map(([v, l]) => `<option value="${v}" ${o[k] === v ? "selected" : ""}>${l}</option>`).join("")}</select></div>`;
const chk = (o, k, label) => `<div class="f"><label>${label}</label><input type="checkbox" data-ovf="${k}" ${o[k] ? "checked" : ""}></div>`;
const num = (o, k, label, min = 0, max = 100000, step = 1) => `<div class="f"><label>${label}</label><input class="in" type="number" min="${min}" max="${max}" step="${step}" value="${o[k] ?? 0}" data-ovf="${k}" data-num="1" style="width:110px"></div>`;

/** HTML for the edit form of one overlay (event wiring lives in dock.js via data-ov* attributes). */
export function ovFields(o, { select, colorSw, ic }) {
  const sc = o.schedule ?? { mode: "always" };
  const specific = {
    logo: () => `<div class="f"><label>Image / GIF / WebP</label><button class="btn sm" data-ovfile="1">${ic("upload", 14)}${o.src ? "Change file" : "Choose file"}</button></div>${o.src ? `<div class="f"><label></label><small class="mut">${esc(o.src.split(/[\\/]/).pop())}</small></div>` : ""}${rng(o, "width", 40, 700, 10, "px", "Width")}`,
    subscribe: () => `${txt(o, "label", "Button text", "SUBSCRIBE")}${txt(o, "channel", "Channel name", "optional")}${rng(o, "scale", 60, 240, 5, "%", "Size")}`,
    lowerthird: () => `${txt(o, "title", "Title")}${txt(o, "subtitle", "Subtitle")}${seg(o, "lstyle", [["bar", "Bar"], ["box", "Box"], ["minimal", "Minimal"], ["gradient", "Gradient"]], "Style")}<div class="f"><label>Accent</label>${colorSw("accent")}</div>${rng(o, "size", 16, 60, 1, "px", "Text size")}`,
    text: () => `<div class="f"><label>Text</label><input class="in" type="text" value="${esc(o.text)}" data-ovf="text"></div>${rng(o, "size", 16, 140, 2, "px", "Size")}<div class="f"><label>Colour</label>${colorSw("color")}</div>${seg(o, "bg", [["", "None"], ["#000000", "Black"], ["#ff5a36", "Orange"], ["#0a84ff", "Blue"]], "Background")}`,
    timer: () => `${o.mode === "until" ? `<div class="f"><label>Target</label><input class="in" type="datetime-local" value="${esc(o.target ?? "")}" data-ovf="target"></div>` : ""}`+`${seg(o, "mode", [["elapsed", "Recording time"], ["clock", "Clock"], ["countdown", "Countdown"], ["until", "Until a date"]], "Shows")}${o.mode === "countdown" ? `${rng(o, "targetMin", 1, 240, 1, " min", "Counts down from")}${txt(o, "label", "Label", "Time left")}` : ""}${rng(o, "size", 14, 60, 1, "px", "Size")}`,
    clock: () => `${seg(o, "fmt", [["24", "24-hour"], ["12", "12-hour"]], "Format")}${chk(o, "seconds", "Show seconds")}${chk(o, "date", "Show the date")}${txt(o, "label", "Label", "optional, e.g. Live from Cairo")}${rng(o, "size", 16, 80, 1, "px", "Size")}`,
    scoreboard: () => `${txt(o, "title", "Title", "optional, e.g. Round 3")}${txt(o, "teamA", "Team A")}${num(o, "scoreA", "Score A")}<div class="f"><label>Colour A</label>${colorSw("colorA")}</div>${txt(o, "teamB", "Team B")}${num(o, "scoreB", "Score B")}<div class="f"><label>Colour B</label>${colorSw("colorB")}</div>${rng(o, "size", 16, 60, 1, "px", "Size")}<div class="hint">Change the scores live from the recording bar (Live panel).</div>`,
    poll: () => `${txt(o, "title", "Question")}${area(o, "items", "Options (one per line)", 5)}<div class="f"><label>Colour</label>${colorSw("color")}</div>${rng(o, "size", 14, 40, 1, "px", "Size")}<div class="hint">Add votes live from the recording bar (Live panel).</div>`,
    chat: () => `${area(o, "lines", "Messages (Name: text)", 6)}${rng(o, "max", 2, 10, 1, "", "Lines shown")}<div class="f"><label>Accent</label>${colorSw("color")}</div>${rng(o, "size", 14, 36, 1, "px", "Size")}<div class="hint">Post new messages live from the recording bar (Live panel).</div>`,
    banner: () => `${area(o, "text", "Message", 3)}${chk(o, "scroll", "Scrolling ticker")}${o.scroll ? rng(o, "speed", 20, 240, 10, " px/s", "Scroll speed") : ""}${rng(o, "height", 30, 140, 2, "px", "Height")}${rng(o, "size", 14, 60, 1, "px", "Text size")}<div class="f"><label>Text colour</label>${colorSw("color")}</div><div class="f"><label>Background</label>${colorSw("bgc")}</div>${seg(o, "pos", [["bc", "Bottom"], ["tc", "Top"]], "Edge")}`,
    goal: () => `${txt(o, "label", "Label", "Follower goal")}${num(o, "current", "Current")}${num(o, "target", "Target")}${seg(o, "style", [["bar", "Bar"], ["ring", "Ring"], ["slim", "Slim"]], "Style")}<div class="f"><label>Colour</label>${colorSw("color")}</div>${rng(o, "width", 200, 700, 10, "px", "Width")}<div class="hint">Change the current value live during a recording from the dock (Live panel).</div>`,
    stats: () => `${txt(o, "title", "Title")}${area(o, "items", "Lines (Label: value)", 5)}<div class="f"><label>Accent</label>${colorSw("color")}</div>${rng(o, "size", 14, 44, 1, "px", "Text size")}`,
    agenda: () => `${txt(o, "title", "Title", "optional")}${area(o, "items", "Sections / points (one per line)", 6)}${seg(o, "style", [["list", "List"], ["navbar", "Prev · Now · Next bar"], ["nownext", "Now / Next"], ["chips", "Chips"], ["chapter", "Chapter card"]], "Layout")}${num(o, "index", "Current (0 = first)", 0, 99)}<div class="f"><label>Accent</label>${colorSw("color")}</div>${rng(o, "size", 14, 44, 1, "px", "Text size")}<div class="hint">Move to the next / previous section while recording with <b>Alt+→</b> / <b>Alt+←</b> or the Live panel buttons.</div>`,
    social: () => `${sel(o, "platform", [["twitch", "Twitch"], ["tiktok", "TikTok"], ["youtube", "YouTube"], ["instagram", "Instagram"], ["x", "X / Twitter"], ["facebook", "Facebook"], ["discord", "Discord"], ["linkedin", "LinkedIn"], ["kick", "Kick"]], "Platform")}${txt(o, "handle", "Handle / link", "@yourname")}${txt(o, "cta", "Call to action", "Follow")}${rng(o, "size", 14, 48, 1, "px", "Size")}`,
    pinned: () => `${txt(o, "title", "Heading", "Pinned")}${area(o, "text", "Message", 3)}<div class="f"><label>Accent</label>${colorSw("color")}</div>${rng(o, "size", 14, 40, 1, "px", "Text size")}`,
    alert: () => `${rng(o, "size", 16, 60, 1, "px", "Size")}${rng(o, "durSec", 2, 15, 1, " s", "Shown for")}<div class="hint">Trigger alerts live from the recording bar: new follower, subscriber, donation, raid or any custom message.</div>`,
    sticker: () => `${txt(o, "emoji", "Emoji", "👍 🔔 ❤️ 🔥")}${rng(o, "size", 40, 240, 4, "px", "Size")}`,
    progress: () => `${rng(o, "targetMin", 1, 120, 1, " min", "Fills over")}${rng(o, "thickness", 3, 20, 1, "px", "Thickness")}<div class="f"><label>Colour</label>${colorSw("color")}</div>${seg(o, "pos", [["bc", "Bottom"], ["tc", "Top"]], "Edge")}`,
    frame: () => `<div class="f"><label>Style</label>${select("ovstyle", [["solid", "Solid"], ["dashed", "Dashed"], ["glow", "Glow"], ["neon", "Neon"], ["gradient", "Rainbow"], ["corners", "Corner marks"], ["pulse", "Pulsing"]], o.style).replace("<select ", '<select data-ovf="style" ')}</div><div class="f"><label>Colour</label>${colorSw("color")}</div>${rng(o, "width", 1, 24, 1, "px", "Thickness")}${rng(o, "radius", 0, 60, 2, "px", "Corner radius")}`,
  }[o.type]?.() ?? "";
  const place = !["progress", "frame"].includes(o.type) && !(o.type === "banner") && !(o.type === "agenda" && o.style === "navbar");
  return `<div class="oedit-h"><b>${esc(o.label || "")}</b></div>${txt(o, "label", "Name", "optional label")}${specific}<!--common-->
    ${place ? `<div class="f"><label>Position</label><div class="pos9">${POS9.map((p) => `<button data-ovpos="${p}" class="${o.pos === p ? "on" : ""}"></button>`).join("")}</div></div>${rng(o, "margin", 0, 200, 4, "px", "Edge margin")}` : ""}
    ${rng(o, "opacity", 0.1, 1, 0.05, "", "Opacity")}
    ${seg(o, "anim", [["fade", "Fade"], ["pop", "Pop"], ["slide", "Slide"], ["bounce", "Bounce"], ["none", "None"]], "Entrance")}
    <div class="f"><label>When to show</label><div class="seg wrapseg">${Object.entries(SCHEDULES).map(([k, v]) => `<button data-ovsched="${k}" class="${JSON.stringify(sc) === JSON.stringify(v.v) ? "on" : ""}">${v.label}</button>`).join("")}</div></div>
    ${sc.mode !== "always" ? `${seg(o, "schedule.mode", [["interval", "Repeat"], ["once", "Once"]], "Mode")}${rng({ ...sc }, "startSec", 0, 3600, 5, " s", "Start after").replace('data-ovf="startSec"', 'data-ovf="schedule.startSec"')}${sc.mode === "interval" ? rng({ ...sc }, "everySec", 10, 1800, 10, " s", "Repeat every").replace('data-ovf="everySec"', 'data-ovf="schedule.everySec"') : ""}${rng({ ...sc }, "durSec", 1, 120, 1, " s", "Visible for").replace('data-ovf="durSec"', 'data-ovf="schedule.durSec"')}` : ""}`;
}
