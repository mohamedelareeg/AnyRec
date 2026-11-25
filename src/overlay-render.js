// Overlay renderer shared by the recording overlay layer (fx.js) and the designer preview in the dock.
import { designStyle } from "./themes.js";
const T = window.__TAURI__;
const dpr = window.devicePixelRatio || 1;
const svg = {
  play: '<svg viewBox="0 0 24 24" width="1.4em" height="1.4em"><rect x="2" y="5" width="20" height="14" rx="4" fill="#fff"/><path d="M10 9l5 3-5 3z" fill="#ff0033"/></svg>',
  check: '<svg viewBox="0 0 24 24" width="1.2em" height="1.2em" fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
  bell: '<svg viewBox="0 0 24 24" width="1.2em" height="1.2em" fill="#fff"><path d="M12 22a2.3 2.3 0 0 0 2.3-2.3H9.7A2.3 2.3 0 0 0 12 22zm7-6.5V11a7 7 0 0 0-5.3-6.8V3.5a1.7 1.7 0 0 0-3.4 0v.7A7 7 0 0 0 5 11v4.5L3.5 17v1h17v-1z"/></svg>',
  hand: '<svg viewBox="0 0 24 24" width="100%" height="100%"><path d="M5 3l14 7.5-6 1.7-2.4 6z" fill="#fff" stroke="#111" stroke-width="1.4" stroke-linejoin="round"/></svg>',
};

export const assetUrl = (p) => (p ? T.core.convertFileSrc(p) : "");
export const esc = (s) => String(s ?? "").replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" }[c]));


export function place(el, o) {
  if (o.pos === "free") {
    el.style.left = `${(o.fx ?? 0.5) * 100}%`; el.style.top = `${(o.fy ?? 0.5) * 100}%`; el.style.right = el.style.bottom = "auto"; el.style.translate = "-50% -50%";
    return;
  }
  const [v, h] = [(o.pos ?? "br")[0], (o.pos ?? "br")[1]];
  const mx = o.margin ?? o.mx ?? 28, my = o.margin ?? o.my ?? 28;
  el.style.left = el.style.right = el.style.top = el.style.bottom = "auto";
  if (h === "l") el.style.left = `${mx}px`; else if (h === "r") el.style.right = `${mx}px`; else { el.style.left = "50%"; el.dataset.cx = "1"; }
  if (v === "t") el.style.top = `${my}px`; else if (v === "b") el.style.bottom = `${my}px`; else { el.style.top = "50%"; el.dataset.cy = "1"; }
  const tx = el.dataset.cx ? "-50%" : "0", ty = el.dataset.cy ? "-50%" : "0";
  el.style.setProperty("--base", `translate(${tx},${ty})`);
  if (tx !== "0" || ty !== "0") el.style.translate = `${tx} ${ty}`;
}

import { resolveOverlay } from "./profiles.js";
/** Build an overlay element; {channel}, {handle}, {logo}… come from the active profile. */
export function build(o, ctx = {}) { return buildRaw(resolveOverlay(o), ctx); }
function buildRaw(o, ctx = {}) {
  const wrap = document.createElement("div");
  wrap.className = "ov";
  const fs = o.fontSize ?? 22;
  switch (o.type) {
    case "logo":
      wrap.innerHTML = `<img class="logo" src="${assetUrl(o.src)}" style="width:${o.width ?? 180}px">`;
      break;
    case "text":
      wrap.innerHTML = `<div class="txt" style="font-size:${o.size ?? 40}px;color:${o.color ?? "#fff"};font-weight:${o.bold === false ? 500 : 800};${o.bg ? `background:${o.bg};padding:.3em .7em;border-radius:.4em;` : ""}">${esc(o.text)}</div>`;
      break;
    case "subscribe":
      wrap.innerHTML = `<div class="sub" style="font-size:${(o.scale ?? 100) * 0.2}px">${o.channel ? `<span class="ch">${esc(o.channel)}</span>` : ""}<div class="btn"><span class="a">${svg.play}${esc(o.label || "SUBSCRIBE")}</span><span class="b">${svg.check}SUBSCRIBED</span></div><div class="bell">${svg.bell}</div><div class="hand">${svg.hand}</div></div>`;
      break;
    case "lowerthird":
      wrap.innerHTML = `<div class="lt ${o.lstyle ?? "bar"}" style="font-size:${o.size ?? 26}px;--ac:${o.accent ?? "#ff5a36"}"><i></i><div><b>${esc(o.title)}</b><span>${esc(o.subtitle)}</span></div></div>`;
      break;
    case "timer":
      wrap.innerHTML = `<div class="chipov" style="font-size:${o.size ?? 24}px"><i></i><span data-timer>0:00</span></div>`;
      break;
    case "sticker":
      wrap.innerHTML = `<div style="font-size:${o.size ?? 90}px;line-height:1;filter:drop-shadow(0 6px 14px rgba(0,0,0,.4))">${esc(o.emoji || "👍")}</div>`;
      break;
    case "progress":
      wrap.innerHTML = `<div class="prog" style="--h:${o.thickness ?? 6}px;--c:${o.color ?? "#ff5a36"};${o.pos?.[0] === "t" ? "top:0" : "bottom:0"}"><b data-prog></b></div>`;
      wrap.style.cssText += "left:0;right:0;top:0;bottom:0;opacity:1";
      break;
    case "banner": {
      const txt = esc(o.text || ""), top = (o.pos ?? "bc")[0] === "t";
      wrap.innerHTML = `<div class="banner ${o.scroll ? "sc" : ""}" style="height:${o.height ?? 54}px;background:${o.bgc ?? "#0b0c10"};color:${o.color ?? "#fff"};font-size:${o.size ?? 24}px;--sp:${Math.max(8, (txt.length * (o.size ?? 24) * 0.6 + (ctx.areaW ?? 1200)) / (o.speed ?? 70))}s"><div class="mq"><span>${txt}</span>${o.scroll ? `<span>${txt}</span>` : ""}</div></div>`;
      wrap.style.cssText += `;left:0;right:0;${top ? "top:0" : "bottom:0"};opacity:0`;
      break;
    }
    case "goal": {
      const pct = Math.max(0, Math.min(100, ((o.current ?? 0) / Math.max(1, o.target ?? 1)) * 100)), col = o.color ?? "#9146ff";
      wrap.innerHTML = o.style === "ring"
        ? `<div class="goal ring" style="--c:${col};--p:${pct}"><div class="gring"><b>${Math.round(pct)}%</b></div><div><b>${esc(o.label)}</b><span>${o.current ?? 0} / ${o.target ?? 0}</span></div></div>`
        : `<div class="goal ${o.style === "slim" ? "slim" : ""}" style="--c:${col};width:${o.width ?? 420}px"><div class="gh"><b>${esc(o.label)}</b><span>${o.current ?? 0} / ${o.target ?? 0}</span></div><div class="gbar"><i style="width:${pct}%"></i></div></div>`;
      break;
    }
    case "stats": {
      const rows = (o.items || "").split("\n").map((l) => l.trim()).filter(Boolean).map((l) => { const i = l.indexOf(":"); return i < 0 ? [l, ""] : [l.slice(0, i), l.slice(i + 1).trim()]; });
      wrap.innerHTML = `<div class="stats" style="--c:${o.color ?? "#9146ff"};font-size:${o.size ?? 22}px">${o.title ? `<div class="sth">${esc(o.title)}</div>` : ""}${rows.map(([k, v]) => `<div class="sr"><span>${esc(k)}</span><b>${esc(v)}</b></div>`).join("")}</div>`;
      break;
    }
    case "agenda": {
      const items = (o.items || "").split("\n").map((l) => l.trim()).filter(Boolean); const n = items.length || 1, i = Math.max(0, Math.min(n - 1, o.index ?? 0));
      const ac = o.color ?? "#ff5a36", fs2 = o.size ?? 22;
      if (o.style === "navbar") {
        wrap.innerHTML = `<div class="agenda navb" style="--ac:${ac};font-size:${fs2}px"><div class="np ${i === 0 ? "off" : ""}">← <span>${esc(items[i - 1] ?? "")}</span></div><div class="nn"><small>${o.title ? esc(o.title) + " · " : ""}Section ${i + 1} of ${n}</small><b>${esc(items[i] ?? "")}</b></div><div class="nx ${i >= n - 1 ? "off" : ""}"><span>${esc(items[i + 1] ?? "")}</span> →</div></div>`;
        wrap.style.cssText += ";left:0;right:0;opacity:0;" + ((o.pos ?? "bc")[0] === "t" ? "top:0" : "bottom:0");
      } else if (o.style === "nownext") {
        wrap.innerHTML = `<div class="agenda nownext" style="--ac:${ac};font-size:${fs2}px"><div><small>NOW · ${i + 1}/${n}</small><b>${esc(items[i] ?? "")}</b></div><div class="nxt"><small>NEXT</small><b>${esc(items[i + 1] ?? "— the end —")}</b></div></div>`;
      } else if (o.style === "chips") {
        wrap.innerHTML = `<div class="agenda chips" style="--ac:${ac};font-size:${fs2}px">${items.map((t, k) => `<span class="${k < i ? "done" : k === i ? "now" : ""}">${esc(t)}</span>`).join("")}</div>`;
      } else if (o.style === "chapter") {
        wrap.innerHTML = `<div class="agenda chapter" style="--ac:${ac};font-size:${fs2 * 1.6}px"><small>${o.title ? esc(o.title) + " · " : ""}Section ${i + 1} of ${n}</small><b>${esc(items[i] ?? "")}</b></div>`;
      } else {
        wrap.innerHTML = `<div class="agenda list" style="--ac:${ac};font-size:${fs2}px">${o.title ? `<div class="at">${esc(o.title)}</div>` : ""}${items.map((t, k) => `<div class="ai ${k < i ? "done" : k === i ? "now" : ""}"><i>${k < i ? "✓" : k === i ? "▶" : k + 1}</i><span>${esc(t)}</span></div>`).join("")}</div>`;
      }
      break;
    }
    case "social": {
      const P = { twitch: ["Twitch", "#9146ff"], tiktok: ["TikTok", "#111111"], youtube: ["YouTube", "#ff0033"], instagram: ["Instagram", "#d6249f"], x: ["X", "#000000"], facebook: ["Facebook", "#1877f2"], discord: ["Discord", "#5865f2"], linkedin: ["LinkedIn", "#0a66c2"], kick: ["Kick", "#53fc18"] }[o.platform ?? "twitch"];
      wrap.innerHTML = `<div class="social ${o.platform === "tiktok" ? "tt" : ""}" style="--pc:${P[1]};font-size:${o.size ?? 24}px;${o.platform === "kick" ? "color:#000" : ""}"><i>${P[0][0]}</i><div><small>${esc(o.cta || "Follow")} on ${P[0]}</small><b>${esc(o.handle || "")}</b></div></div>`;
      break;
    }
    case "pinned":
      wrap.innerHTML = `<div class="pinnedm" style="--ac:${o.color ?? "#ffd60a"};font-size:${o.size ?? 22}px"><div class="ph"><span>📌</span>${esc(o.title || "Pinned")}</div><div class="pt">${esc(o.text || "")}</div></div>`;
      break;
    case "alert":
      wrap.style.display = "none"; // alerts are created on demand
      break;
    case "clock":
      wrap.innerHTML = `<div class="clockov" style="font-size:${o.size ?? 28}px"><i></i><div>${o.label ? `<small>${esc(o.label)}</small>` : ""}<b data-clock>--:--</b>${o.date !== false ? `<small data-cdate></small>` : ""}</div></div>`;
      break;
    case "scoreboard":
      wrap.innerHTML = `<div class="scoreb" style="font-size:${o.size ?? 28}px">${o.title ? `<div class="sbt">${esc(o.title)}</div>` : ""}<div class="sbrow"><span class="sa" style="--c:${o.colorA ?? "#ff3b3b"}">${esc(o.teamA)}</span><b>${o.scoreA ?? 0}</b><i>:</i><b>${o.scoreB ?? 0}</b><span class="sb" style="--c:${o.colorB ?? "#3b82ff"}">${esc(o.teamB)}</span></div></div>`;
      break;
    case "poll": {
      const items = (o.items || "").split("\n").map((l) => l.trim()).filter(Boolean), votes = items.map((_, i) => +(o.votes?.[i] ?? 0)), total = votes.reduce((a, b) => a + b, 0);
      wrap.innerHTML = `<div class="pollov" style="font-size:${o.size ?? 22}px;--c:${o.color ?? "#9146ff"}"><b class="pq">${esc(o.title)}</b>${items.map((t, i) => { const pc = total ? Math.round((votes[i] / total) * 100) : 0; return `<div class="pr"><div class="pbar" style="width:${pc}%"></div><span>${esc(t)}</span><em>${pc}%</em></div>`; }).join("")}<small>${total} vote${total === 1 ? "" : "s"}</small></div>`;
      break;
    }
    case "chat": {
      const lines = (o.lines || "").split("\n").map((l) => l.trim()).filter(Boolean).slice(-(o.max ?? 5));
      const hue = (n) => [...n].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7);
      wrap.innerHTML = `<div class="chatov" style="font-size:${o.size ?? 20}px;--c:${o.color ?? "#9146ff"}">${lines.map((l) => { const i = l.indexOf(":"); const n = i > 0 && i < 24 ? l.slice(0, i) : ""; const m = n ? l.slice(i + 1).trim() : l; return `<div class="chl">${n ? `<b style="color:hsl(${hue(n)} 85% 68%)">${esc(n)}</b>` : ""}<span>${esc(m)}</span></div>`; }).join("")}</div>`;
      break;
    }
    case "frame":
      wrap.innerHTML = `<div class="frame ${o.style ?? "solid"}" style="--c:${o.color ?? "#ff5a36"};--w:${o.width ?? 4}px;border-radius:${o.radius ?? 0}px"></div>`;
      wrap.style.cssText += "left:0;right:0;top:0;bottom:0;opacity:1";
      break;
    default: break;
  }
  const ds = designStyle(o);
  if (ds && wrap.firstElementChild && !["progress", "frame", "alert"].includes(o.type)) {
    const card = wrap.firstElementChild; card.style.cssText += ";" + ds.vars; ds.cls.split(" ").forEach((c) => card.classList.add(c));
    if ((o.design?.scale ?? 1) !== 1) card.style.zoom = o.design.scale;
  }
  if (wrap.firstElementChild && o.opacity != null) wrap.firstElementChild.style.opacity = o.opacity;
  if (!["progress", "frame"].includes(o.type)) place(wrap, o);
  return wrap;
}

