// Overlay design system: themes are sets of design tokens that every overlay type understands.
// An overlay's own `design` object overrides the theme, so everything stays individually customisable.
export const THEMES = {
  glass:     { name: "Glass",        bg: "#ffffff", bgA: 0.16, fg: "#ffffff", accent: "#8ecbff", rad: 18, bw: 1, bc: "#ffffff55", shadow: "lg",   blur: 24, font: "Segoe UI Variable Text", wt: 600, ls: 0,   uc: false },
  darkpro:   { name: "Dark Pro",     bg: "#12131a", bgA: 0.93, fg: "#ffffff", accent: "#ff5a36", rad: 12, bw: 0, bc: "#ffffff22", shadow: "md",   blur: 8,  font: "Segoe UI",               wt: 700, ls: 0,   uc: false },
  neon:      { name: "Neon",         bg: "#0b0614", bgA: 0.9,  fg: "#ffffff", accent: "#ff2bd6", rad: 10, bw: 2, bc: "#ff2bd6", shadow: "neon", blur: 0,  font: "Segoe UI",               wt: 800, ls: 1.5, uc: true,  idle: "glow" },
  minimal:   { name: "Minimal Light",bg: "#ffffff", bgA: 0.97, fg: "#14151a", accent: "#14151a", rad: 8,  bw: 0, bc: "#00000022", shadow: "sm",   blur: 0,  font: "Segoe UI",               wt: 600, ls: 0,   uc: false },
  sunset:    { name: "Sunset",       bg: "#ff5e62", bg2: "#ff9966", angle: 120, bgA: 1, fg: "#ffffff", accent: "#ffffff", rad: 18, bw: 0, bc: "#ffffff55", shadow: "lg", blur: 0, font: "Segoe UI", wt: 800, ls: 0, uc: false },
  aurora:    { name: "Aurora",       bg: "#5b2be0", bg2: "#00c6ff", angle: 135, bgA: 1, fg: "#ffffff", accent: "#e8ffd0", rad: 16, bw: 0, bc: "#ffffff55", shadow: "lg", blur: 0, font: "Segoe UI", wt: 700, ls: 0, uc: false, idle: "shine" },
  cyber:     { name: "Cyber",        bg: "#0d1117", bgA: 0.94, fg: "#00ffd5", accent: "#ffee00", rad: 0,  bw: 2, bc: "#00ffd5", shadow: "neon", blur: 0,  font: "Consolas",               wt: 700, ls: 2,   uc: true,  shape: "notch" },
  pastel:    { name: "Pastel",       bg: "#ffe3ec", bgA: 0.97, fg: "#4a2a3a", accent: "#ff7aa8", rad: 24, bw: 0, bc: "#ffffff", shadow: "sm",   blur: 0,  font: "Trebuchet MS",           wt: 700, ls: 0,   uc: false },
  gaming:    { name: "Gaming",       bg: "#1a0f2e", bg2: "#3b1d7a", angle: 120, bgA: 0.96, fg: "#ffffff", accent: "#ffb300", rad: 4, bw: 2, bc: "#ffb300", shadow: "md", blur: 0, font: "Impact", wt: 400, ls: 1.5, uc: true, shape: "angled" },
  corporate: { name: "Corporate",    bg: "#0b3d91", bgA: 0.97, fg: "#ffffff", accent: "#ffd24d", rad: 6,  bw: 0, bc: "#ffffff33", shadow: "md",   blur: 0,  font: "Verdana",                wt: 600, ls: 0,   uc: false },
  brutal:    { name: "Brutalist",    bg: "#ffd60a", bgA: 1,    fg: "#111111", accent: "#111111", rad: 0,  bw: 3, bc: "#111111", shadow: "hard", blur: 0,  font: "Arial Black",            wt: 900, ls: 0,   uc: true },
  retro:     { name: "Retro Paper",  bg: "#f4e4c1", bgA: 1,    fg: "#3b2a14", accent: "#c0392b", rad: 4,  bw: 2, bc: "#3b2a14", shadow: "hard", blur: 0,  font: "Georgia",                wt: 700, ls: 0,   uc: false },
  forest:    { name: "Forest",       bg: "#12372a", bg2: "#1f6f50", angle: 150, bgA: 0.96, fg: "#eafff4", accent: "#9be564", rad: 14, bw: 0, bc: "#ffffff33", shadow: "md", blur: 0, font: "Segoe UI", wt: 700, ls: 0, uc: false },
  royal:     { name: "Royal Gold",   bg: "#1b1033", bg2: "#2e1a5c", angle: 135, bgA: 0.96, fg: "#fff6dc", accent: "#f5c542", rad: 12, bw: 1, bc: "#f5c542", shadow: "lg", blur: 0, font: "Georgia", wt: 700, ls: 0.5, uc: false },
  ice:       { name: "Ice",          bg: "#eaf6ff", bgA: 0.92, fg: "#0b2a44", accent: "#1c8cff", rad: 16, bw: 1, bc: "#b9dcff", shadow: "md",   blur: 14, font: "Segoe UI",               wt: 700, ls: 0,   uc: false },
};

export const SHADOWS = {
  none: "none", sm: "0 2px 8px rgba(0,0,0,.28)", md: "0 8px 24px rgba(0,0,0,.4)", lg: "0 18px 48px rgba(0,0,0,.5)",
  hard: "6px 6px 0 rgba(0,0,0,.85)", neon: "0 0 10px var(--acc),0 0 28px var(--acc)", glow: "0 0 24px var(--acc)",
};
export const FONTS = ["Segoe UI", "Segoe UI Variable Text", "Arial", "Arial Black", "Impact", "Georgia", "Verdana", "Trebuchet MS", "Times New Roman", "Consolas", "Comic Sans MS", "Courier New", "Tahoma", "Calibri", "Cambria"];
export const IDLES = { none: "None", float: "Float", pulse: "Pulse", glow: "Glow", shine: "Shine sweep", wobble: "Wobble" };
export const ENTRANCES = { fade: "Fade", pop: "Pop", slide: "Slide in", bounce: "Bounce", zoom: "Zoom", flip: "Flip", drop: "Drop", rise: "Rise", blur: "Blur in", none: "None" };
export const EXITS = { fade: "Fade out", pop: "Shrink", slide: "Slide out", zoom: "Zoom out", drop: "Fall", none: "Instant" };

/** Effective design tokens: theme defaults overridden by the overlay's own settings. */
export function tokens(o) {
  const d = o.design ?? {};
  const base = THEMES[d.theme] ?? null;
  if (!base && !Object.keys(d).length) return null; // legacy overlay: keep its original look
  return { ...(base ?? THEMES.darkpro), ...d };
}

/** CSS variables + classes that realise a design on an overlay's card element. */
export function designStyle(o) {
  const t = tokens(o); if (!t) return null;
  const hex = (c, a) => { const h = String(c).replace("#", ""); const n = h.length === 3 ? h.split("").map((x) => x + x).join("") : h; const v = parseInt(n.slice(0, 6), 16); return Number.isFinite(v) ? `rgba(${(v >> 16) & 255},${(v >> 8) & 255},${v & 255},${a})` : c; };
  const lum = (c) => { const h = String(c).replace("#", ""); const n = h.length === 3 ? h.split("").map((x) => x + x).join("") : h; const v = parseInt(n.slice(0, 6), 16); if (!Number.isFinite(v)) return 0; const r = (v >> 16) & 255, g = (v >> 8) & 255, b = v & 255; return (0.299 * r + 0.587 * g + 0.114 * b) / 255; };
  const a = t.bgA ?? 1;
  const fill = t.bg2 ? `linear-gradient(${t.angle ?? 135}deg,${hex(t.bg, a)},${hex(t.bg2, a)})` : hex(t.bg, a);
  const vars = {
    "--bgfill": fill, "--fg": t.fg, "--acc": t.accent, "--ac": t.accent, "--c": t.accent, "--pc": t.accent, "--onacc": lum(t.accent) > 0.6 ? "#111111" : "#ffffff", "--rad": `${t.rad ?? 12}px`, "--bw": `${t.bw ?? 0}px`, "--bc": t.bc ?? "transparent",
    "--sh": (SHADOWS[t.shadow] ?? SHADOWS.md), "--blur": `${t.blur ?? 0}px`, "--font": `"${t.font ?? "Segoe UI"}", sans-serif`, "--wt": t.wt ?? 700, "--ls": `${t.ls ?? 0}px`, "--tt": t.uc ? "uppercase" : "none",
    "--pad": `${t.pad ?? 1}`, "--dscale": `${t.scale ?? 1}`,
  };
  // ---- extra effects (Effects tab)
  const TSH = { soft: "0 2px 6px rgba(0,0,0,.6)", hard: "3px 3px 0 #000", glow: `0 0 12px ${t.accent}`, long: "1px 1px 0 #0006,2px 2px 0 #0006,3px 3px 0 #0006,4px 4px 0 #0006,5px 5px 0 #0006", neon: `0 0 6px #fff,0 0 14px ${t.accent},0 0 28px ${t.accent}` };
  const CLIP = { circle: "ellipse(50% 50% at 50% 50%)", hexagon: "polygon(25% 0,75% 0,100% 50%,75% 100%,25% 100%,0 50%)", diamond: "polygon(50% 0,100% 50%,50% 100%,0 50%)", arrow: "polygon(0 0,88% 0,100% 50%,88% 100%,0 100%)", ticket: "polygon(0 0,100% 0,100% 35%,96% 50%,100% 65%,100% 100%,0 100%,0 65%,4% 50%,0 35%)", para: "polygon(8% 0,100% 0,92% 100%,0 100%)" };
  const PAT = { dots: "radial-gradient(#ffffff26 1.5px,transparent 2px) 0 0/11px 11px", stripes: "repeating-linear-gradient(45deg,#ffffff16 0 6px,transparent 6px 12px)", grid: "linear-gradient(#ffffff14 1px,transparent 1px) 0 0/14px 14px,linear-gradient(90deg,#ffffff14 1px,transparent 1px) 0 0/14px 14px", scan: "repeating-linear-gradient(0deg,#00000030 0 2px,transparent 2px 4px)" };
  if (t.glr > 0) vars["--sh"] = `${vars["--sh"] === "none" ? "" : vars["--sh"] + ","}0 0 ${t.glr}px ${t.glc ?? t.accent}`;
  if (t.ow > 0) { vars["--ow"] = `${t.ow}px`; vars["--oc"] = t.oc ?? "#000000"; }
  if (t.tsh && TSH[t.tsh]) vars["--tsh"] = TSH[t.tsh];
  if (t.tg1) vars["--tgrad"] = `linear-gradient(${t.tga ?? 90}deg,${t.tg1},${t.tg2 ?? t.accent})`;
  if (t.bsty && t.bsty !== "solid") vars["--bsty"] = t.bsty;
  if (t.bani && t.bani !== "none") vars["--bw"] = `${Math.max(t.bw ?? 0, 3)}px`;
  if (t.rot) vars["--rot"] = `${t.rot}deg`;
  if (t.skx || t.tilt) vars["--xf"] = `perspective(700px) rotateY(${t.tilt ?? 0}deg) skewX(${t.skx ?? 0}deg)`;
  if (t.clip && CLIP[t.clip]) vars["--clip"] = CLIP[t.clip];
  if (t.fhue || (t.fsat ?? 100) !== 100 || (t.fbr ?? 100) !== 100) vars["--flt"] = `hue-rotate(${t.fhue ?? 0}deg) saturate(${(t.fsat ?? 100) / 100}) brightness(${(t.fbr ?? 100) / 100})`;
  if (t.pat && PAT[t.pat]) vars["--pat"] = PAT[t.pat];
  if (t.pad && t.pad !== 1) vars["--pad"] = String(t.pad);
  const cls = ["dz", t.ow > 0 ? "x-ow" : "", t.tsh && TSH[t.tsh] ? "x-tsh" : "", t.tg1 ? "x-tgrad" : "", t.bsty && t.bsty !== "solid" ? "x-bsty" : "", t.bani && t.bani !== "none" ? `x-bani x-bani-${t.bani}` : "", t.rot ? "x-rot" : "", t.skx || t.tilt ? "x-xf" : "", t.clip && CLIP[t.clip] ? "x-clip" : "", t.fhue || (t.fsat ?? 100) !== 100 || (t.fbr ?? 100) !== 100 ? "x-flt" : "", t.pat && PAT[t.pat] ? "x-pat" : "", t.shape ? `shape-${t.shape}` : "", t.idle && t.idle !== "none" ? `idle-${t.idle}` : ""].filter(Boolean).join(" ");
  return { vars: Object.entries(vars).map(([k, v]) => `${k}:${v}`).join(";"), cls };
}
