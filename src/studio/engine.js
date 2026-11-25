// Studio project model: tracks, clips, helpers, undo history.
export const uid = () => "c" + Math.random().toString(36).slice(2, 8) + Date.now().toString(36).slice(-3);

export const DEFAULT_FX = { brightness: 0, contrast: 100, saturation: 100, blur: 0, hue: 0, gray: false, sepia: 0, vignette: 0, sharpen: 0, grain: 0, rgbsplit: 0, invert: false, chromaOn: false, chromaColor: "#00ff00", chromaSim: 0.3, chromaBlend: 0.1 };
export const FX_PRESETS = {
  none: ["Original", { ...DEFAULT_FX }],
  vivid: ["Vivid", { ...DEFAULT_FX, contrast: 115, saturation: 140 }],
  bw: ["Black & white", { ...DEFAULT_FX, gray: true, contrast: 110 }],
  warm: ["Warm", { ...DEFAULT_FX, sepia: 25, saturation: 115, brightness: 4 }],
  cool: ["Cool", { ...DEFAULT_FX, hue: -12, saturation: 105, brightness: 2 }],
  faded: ["Faded", { ...DEFAULT_FX, contrast: 85, saturation: 80, brightness: 8 }],
  cinema: ["Cinematic", { ...DEFAULT_FX, contrast: 122, saturation: 90, vignette: 60, brightness: -4 }],
  vintage: ["Vintage", { ...DEFAULT_FX, sepia: 55, contrast: 105, vignette: 40 }],
  glitch: ["Glitch", { ...DEFAULT_FX, rgbsplit: 9, grain: 18, contrast: 112 }],
  punchy: ["Sharp & punchy", { ...DEFAULT_FX, sharpen: 60, contrast: 118, saturation: 125 }],
  noir: ["Film noir", { ...DEFAULT_FX, gray: true, contrast: 135, vignette: 70, grain: 12 }],
  soft: ["Soft focus", { ...DEFAULT_FX, blur: 2.2, brightness: 6 }],
  teal: ["Teal & orange", { ...DEFAULT_FX, contrast: 112, saturation: 118, hue: -8, sepia: 12, vignette: 25 }],
  dream: ["Dreamy", { ...DEFAULT_FX, blur: 1.2, brightness: 10, saturation: 115, contrast: 92 }],
  matrix: ["Matrix green", { ...DEFAULT_FX, hue: 70, saturation: 160, contrast: 120, grain: 10 }],
  neon: ["Neon night", { ...DEFAULT_FX, hue: 28, saturation: 180, contrast: 125, brightness: -6, vignette: 35 }],
  polaroid: ["Polaroid", { ...DEFAULT_FX, sepia: 30, contrast: 92, brightness: 8, saturation: 110, vignette: 30 }],
  hdr: ["HDR pop", { ...DEFAULT_FX, contrast: 128, saturation: 135, sharpen: 70 }],
  moody: ["Moody dark", { ...DEFAULT_FX, brightness: -12, contrast: 120, saturation: 80, vignette: 55 }],
  sunny: ["Golden hour", { ...DEFAULT_FX, sepia: 35, saturation: 130, brightness: 6, hue: 6 }],
  mono: ["Silver mono", { ...DEFAULT_FX, gray: true, contrast: 90, brightness: 6, grain: 8 }],
  arcade: ["Arcade glitch", { ...DEFAULT_FX, rgbsplit: 14, saturation: 150, contrast: 120, grain: 25 }],
};

export const BLENDS = { normal: "Normal", screen: "Screen", multiply: "Multiply", overlay: "Overlay", lighten: "Lighten", darken: "Darken", addition: "Add (glow)", difference: "Difference", softlight: "Soft light", hardlight: "Hard light" };
export const CANVAS_OP = { screen: "screen", multiply: "multiply", overlay: "overlay", lighten: "lighten", darken: "darken", addition: "lighter", difference: "difference", softlight: "soft-light", hardlight: "hard-light" };

export const CANVASES = [
  ["1920x1080", "1080p · 16:9 (YouTube)", 1920, 1080], ["3840x2160", "4K · 16:9", 3840, 2160], ["1280x720", "720p · 16:9", 1280, 720],
  ["1080x1920", "Vertical 9:16 (Shorts / Reels / TikTok)", 1080, 1920], ["1080x1080", "Square 1:1", 1080, 1080], ["1080x1350", "Portrait 4:5", 1080, 1350],
];

export function newProject(name = "Untitled project") {
  return {
    id: "p" + Date.now().toString(36), name, width: 1920, height: 1080, fps: 30, bg: "#000000",
    tracks: [{ id: "v3", kind: "video", name: "V3" }, { id: "v2", kind: "video", name: "V2" }, { id: "v1", kind: "video", name: "V1" }, { id: "a1", kind: "audio", name: "A1" }, { id: "a2", kind: "audio", name: "A2" }],
    clips: [], markers: [], created: Date.now(),
  };
}

export function makeClip(kind, props = {}) {
  return {
    id: uid(), kind, name: "", path: "", track: "", start: 0, dur: 5, srcIn: 0, srcDur: 0, speed: 1, volume: 1, muted: false, hasAudio: false,
    opacity: 1, x: 0, y: 0, scale: 1, rotation: 0, flipH: false, animOut: "none", keys: { x: [], y: [], scale: [], rotation: [], opacity: [] }, afx: { voice: false, gate: false, compress: false, bass: 0, treble: 0, duck: false }, fadeIn: 0, fadeOut: 0, crop: [0, 0, 0, 0], fx: { ...DEFAULT_FX }, animIn: "none",
    text: "", font: "Segoe UI", size: 72, color: "#ffffff", bg: "", bold: true, shadow: true, w: 0.4, h: 0.1, ...props,
  };
}

export const clipEnd = (c) => c.start + c.dur;
export const projectDuration = (p) => p.clips.reduce((m, c) => Math.max(m, clipEnd(c)), 0);
export const videoTracks = (p) => p.tracks.filter((t) => t.kind === "video");
export const trackIndexOf = (p, id) => p.tracks.findIndex((t) => t.id === id);
/** Draw order for visual clips: bottom video track first. */
export const layerOf = (p, trackId) => { const vt = videoTracks(p); return vt.length - 1 - vt.findIndex((t) => t.id === trackId); };

export function overlaps(p, trackId, start, dur, ignoreId) {
  return p.clips.some((c) => c.track === trackId && c.id !== ignoreId && start < clipEnd(c) - 0.001 && start + dur > c.start + 0.001);
}
/** First track of `kind` (bottom-up) where [start, start+dur) is free; creates one when all are busy. */
export function findSlot(p, kind, start, dur, ignoreId) {
  const list = p.tracks.filter((t) => t.kind === kind);
  for (const t of [...list].reverse()) if (!overlaps(p, t.id, start, dur, ignoreId)) return t.id;
  const n = list.length + 1, t = { id: `${kind[0]}${n}-${uid()}`, kind, name: `${kind === "video" ? "V" : "A"}${n}` };
  if (kind === "video") p.tracks.unshift(t); else p.tracks.push(t);
  return t.id;
}
export const trackEnd = (p, trackId) => p.clips.filter((c) => c.track === trackId).reduce((m, c) => Math.max(m, clipEnd(c)), 0);

export class History {
  constructor() { this.undoStack = []; this.redoStack = []; }
  snap(p) { return JSON.stringify({ tracks: p.tracks, clips: p.clips, markers: p.markers, width: p.width, height: p.height, fps: p.fps, bg: p.bg }); }
  push(p) { this.undoStack.push(this.snap(p)); if (this.undoStack.length > 120) this.undoStack.shift(); this.redoStack.length = 0; }
  undo(p) { if (!this.undoStack.length) return false; this.redoStack.push(this.snap(p)); Object.assign(p, JSON.parse(this.undoStack.pop())); return true; }
  redo(p) { if (!this.redoStack.length) return false; this.undoStack.push(this.snap(p)); Object.assign(p, JSON.parse(this.redoStack.pop())); return true; }
}

export const fmtTC = (t, fps = 30) => { t = Math.max(0, t); const m = Math.floor(t / 60), s = Math.floor(t % 60), f = Math.floor((t % 1) * fps); return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}:${String(f).padStart(2, "0")}`; };

/** CSS filter string for the canvas preview (mirrors the FFmpeg filters used when rendering). */
export function cssFilter(fx, scale = 1) {
  const f = [];
  if (fx.brightness) f.push(`brightness(${1 + fx.brightness / 100})`);
  if (fx.contrast !== 100) f.push(`contrast(${fx.contrast / 100})`);
  if (fx.saturation !== 100) f.push(`saturate(${fx.saturation / 100})`);
  if (fx.hue) f.push(`hue-rotate(${fx.hue}deg)`);
  if (fx.gray) f.push("grayscale(1)");
  if (fx.invert) f.push("invert(1)");
  if (fx.sepia) f.push(`sepia(${fx.sepia / 100})`);
  if (fx.blur) f.push(`blur(${fx.blur * scale}px)`);
  return f.join(" ") || "none";
}

/** Piecewise-linear keyframe value at clip-local time `loc` (same maths as the FFmpeg expression used when rendering). */
export function kv(keys, loc, base) {
  if (!keys || !keys.length) return base;
  const k = [...keys].sort((a, b) => a.t - b.t);
  if (loc <= k[0].t) return k[0].v;
  for (let i = 0; i < k.length - 1; i++) if (loc < k[i + 1].t) return k[i].v + ((k[i + 1].v - k[i].v) * (loc - k[i].t)) / Math.max(0.0001, k[i + 1].t - k[i].t);
  return k[k.length - 1].v;
}
export const smooth = (x) => x * x * (3 - 2 * x);

export const ANIM_IN = { "zoom-in": "Zoom in", pop: "Pop", "spin-in": "Spin in", drop: "Drop in", rise: "Rise up", bounce: "Bounce in", swing: "Swing in", whip: "Whip in", elastic: "Elastic", "tilt-in": "Tilt in", "zoom-big": "Zoom from huge", "flick-left": "Flick from left", "flick-right": "Flick from right" };
export const ANIM_LOOP = { none: "None", "ken-in": "Ken Burns · slow zoom in", "ken-out": "Ken Burns · slow zoom out", "pan-left": "Slow pan left", "pan-right": "Slow pan right", "pan-up": "Slow pan up", "pan-down": "Slow pan down", pulse: "Pulse", float: "Float up & down", sway: "Sway", shake: "Shake", heartbeat: "Heartbeat", spin: "Slow spin" };
export const TRANSITIONS = {
  dip: "Dip to black", pushL: "Push left", pushR: "Push right", pushU: "Push up", pushD: "Push down",
  zoom: "Zoom through", spin: "Spin through", whip: "Whip pan", shrink: "Shrink & pop",
};
export const ANIM_OUT = { "zoom-out": "Zoom out", "tilt-out": "Tilt out", "zoom-huge": "Zoom to huge", "flick-out-left": "Flick left", "flick-out-right": "Flick right", "spin-out": "Spin out", shrink: "Shrink away", "out-left": "Slide out ←", "out-right": "Slide out →", "out-up": "Slide out ↑", "out-down": "Slide out ↓" };

/** The clip's keyframes plus the ones generated by its entrance / exit animation preset (user keys win). */
export function effectiveKeys(c) {
  const k = { x: [...(c.keys?.x ?? [])], y: [...(c.keys?.y ?? [])], scale: [...(c.keys?.scale ?? [])], rotation: [...(c.keys?.rotation ?? [])], opacity: [...(c.keys?.opacity ?? [])] };
  const had = { x: k.x.length > 0, y: k.y.length > 0, scale: k.scale.length > 0, rotation: k.rotation.length > 0 };
  const b = c.scale, d = c.dur;
  const loop = c.animLoop;
  const looped = {};
  if (loop && loop !== "none") {
    const wave = (prop, base, amp, per) => { if (had[prop]) return; per = Math.max(per, d / 10); const n = Math.max(2, Math.ceil((d / per) * 8)); for (let i = 0; i <= n; i++) { const tt = Math.min(d, (i / 8) * per); k[prop].push({ t: tt, v: base + amp * Math.sin((i / 8) * Math.PI * 2) }); if (tt >= d) break; } looped[prop] = true; had[prop] = true; };
    const lin = (prop, a0, a1) => { if (had[prop]) return; k[prop].push({ t: 0, v: a0 }, { t: d, v: a1 }); looped[prop] = true; had[prop] = true; };
    if (loop === "ken-in") lin("scale", b, b * 1.18);
    else if (loop === "ken-out") lin("scale", b * 1.18, b);
    else if (loop.startsWith("pan-")) {
      lin("scale", b * 1.2, b * 1.2);
      if (loop === "pan-left") lin("x", c.x + 0.08, c.x - 0.08); else if (loop === "pan-right") lin("x", c.x - 0.08, c.x + 0.08);
      else if (loop === "pan-up") lin("y", c.y + 0.08, c.y - 0.08); else lin("y", c.y - 0.08, c.y + 0.08);
    }
    else if (loop === "pulse") wave("scale", b, b * 0.06, 1);
    else if (loop === "heartbeat") wave("scale", b, b * 0.1, 0.8);
    else if (loop === "float") wave("y", c.y, 0.02, 2.5);
    else if (loop === "sway") wave("rotation", c.rotation, 3, 3);
    else if (loop === "shake") wave("x", c.x, 0.006, 0.12);
    else if (loop === "spin") lin("rotation", c.rotation, c.rotation + 360 * Math.max(0.1, d / 20));
  }
  const put = (p, pts) => { if (!had[p]) k[p].push(...pts); };
  const a = c.animIn;
  if (a === "zoom-in") put("scale", [{ t: 0, v: b * 0.05 }, { t: 0.45, v: b }]);
  else if (a === "pop") put("scale", [{ t: 0, v: b * 0.2 }, { t: 0.3, v: b * 1.15 }, { t: 0.5, v: b }]);
  else if (a === "spin-in") { put("rotation", [{ t: 0, v: c.rotation - 180 }, { t: 0.6, v: c.rotation }]); put("scale", [{ t: 0, v: b * 0.1 }, { t: 0.6, v: b }]); }
  else if (a === "drop") put("y", [{ t: 0, v: c.y - 0.7 }, { t: 0.35, v: c.y + 0.03 }, { t: 0.5, v: c.y }]);
  else if (a === "rise") put("y", [{ t: 0, v: c.y + 0.7 }, { t: 0.45, v: c.y }]);
  else if (a === "bounce") put("y", [{ t: 0, v: c.y - 0.8 }, { t: 0.3, v: c.y }, { t: 0.42, v: c.y - 0.08 }, { t: 0.54, v: c.y }, { t: 0.62, v: c.y - 0.025 }, { t: 0.7, v: c.y }]);
  else if (a === "swing") put("rotation", [{ t: 0, v: c.rotation - 40 }, { t: 0.3, v: c.rotation + 14 }, { t: 0.5, v: c.rotation - 6 }, { t: 0.7, v: c.rotation }]);
  else if (a === "whip") put("x", [{ t: 0, v: c.x + 1.1 }, { t: 0.22, v: c.x - 0.04 }, { t: 0.34, v: c.x }]);
  else if (a === "elastic") put("scale", [{ t: 0, v: b * 0.1 }, { t: 0.25, v: b * 1.25 }, { t: 0.4, v: b * 0.9 }, { t: 0.55, v: b * 1.06 }, { t: 0.7, v: b }]);
  else if (a === "tilt-in") { put("rotation", [{ t: 0, v: c.rotation - 25 }, { t: 0.4, v: c.rotation }]); put("scale", [{ t: 0, v: b * 0.6 }, { t: 0.4, v: b }]); }
  else if (a === "zoom-big") put("scale", [{ t: 0, v: b * 3 }, { t: 0.5, v: b }]);
  else if (a === "flick-left") { put("x", [{ t: 0, v: c.x - 1 }, { t: 0.3, v: c.x }]); put("rotation", [{ t: 0, v: c.rotation - 20 }, { t: 0.3, v: c.rotation }]); }
  else if (a === "flick-right") { put("x", [{ t: 0, v: c.x + 1 }, { t: 0.3, v: c.x }]); put("rotation", [{ t: 0, v: c.rotation + 20 }, { t: 0.3, v: c.rotation }]); }
  const o = c.animOut, e = Math.min(0.5, d / 2);
  if (o === "tilt-out") { put("rotation", [{ t: d - e, v: c.rotation }, { t: d, v: c.rotation + 25 }]); put("scale", [{ t: d - e, v: b }, { t: d, v: b * 0.6 }]); }
  else if (o === "zoom-huge") put("scale", [{ t: d - e, v: b }, { t: d, v: b * 3 }]);
  else if (o === "flick-out-left") { put("x", [{ t: d - 0.3, v: c.x }, { t: d, v: c.x - 1 }]); put("rotation", [{ t: d - 0.3, v: c.rotation }, { t: d, v: c.rotation - 20 }]); }
  else if (o === "flick-out-right") { put("x", [{ t: d - 0.3, v: c.x }, { t: d, v: c.x + 1 }]); put("rotation", [{ t: d - 0.3, v: c.rotation }, { t: d, v: c.rotation + 20 }]); }
  if (o === "zoom-out") put("scale", [{ t: d - e, v: b }, { t: d, v: b * 0.05 }]);
  else if (o === "spin-out") { put("rotation", [{ t: d - 0.5, v: c.rotation }, { t: d, v: c.rotation + 180 }]); put("scale", [{ t: d - 0.5, v: b }, { t: d, v: b * 0.1 }]); }
  else if (o === "shrink") put("scale", [{ t: d - e, v: b }, { t: d, v: b * 0.3 }]);
  else if (o === "out-left") put("x", [{ t: d - e, v: c.x }, { t: d, v: c.x - 0.9 }]);
  else if (o === "out-right") put("x", [{ t: d - e, v: c.x }, { t: d, v: c.x + 0.9 }]);
  else if (o === "out-up") put("y", [{ t: d - e, v: c.y }, { t: d, v: c.y - 0.9 }]);
  else if (o === "out-down") put("y", [{ t: d - e, v: c.y }, { t: d, v: c.y + 0.9 }]);
  // an entrance and an exit on the same property need a flat segment between them so interpolation stays correct
  for (const p of ["x", "y", "scale", "rotation"]) if ((!had[p] || looped[p]) && k[p].length) {
    const base = p === "scale" ? b : p === "rotation" ? c.rotation : c[p];
    if (a && ANIM_IN[a] && o && ANIM_OUT[o] && k[p].length) { k[p].sort((m, n) => m.t - n.t); }
    if (!k[p].some((q) => q.t <= 0.001)) k[p].unshift({ t: 0, v: base });
    if (!k[p].some((q) => q.t >= d - 0.001)) k[p].push({ t: d, v: base });
    k[p].sort((m, n) => m.t - n.t);
  }
  return k;
}

/** Apply a transition between a clip and the clip just before it on the same track. Built from fades + entrance/exit presets so
 *  preview and render stay identical. Returns false when there is no neighbour to transition from. */
export function applyTransition(p, clip, kind, dur = 0.5) {
  const prev = p.clips.filter((x) => x.track === clip.track && x.id !== clip.id && Math.abs(clipEnd(x) - clip.start) < 0.06).sort((a, b) => b.start - a.start)[0];
  if (!prev) return false;
  const d = Math.min(dur, prev.dur / 2, clip.dur / 2);
  const set = {
    dip: () => { prev.fadeOut = d; clip.fadeIn = d; },
    pushL: () => { prev.animOut = "out-left"; clip.animIn = "slide-right"; }, pushR: () => { prev.animOut = "out-right"; clip.animIn = "slide-left"; },
    pushU: () => { prev.animOut = "out-up"; clip.animIn = "slide-up"; }, pushD: () => { prev.animOut = "out-down"; clip.animIn = "slide-down"; },
    zoom: () => { prev.animOut = "zoom-huge"; clip.animIn = "zoom-big"; }, spin: () => { prev.animOut = "spin-out"; clip.animIn = "spin-in"; },
    whip: () => { prev.animOut = "flick-out-left"; clip.animIn = "whip"; }, shrink: () => { prev.animOut = "shrink"; clip.animIn = "pop"; },
  }[kind];
  if (!set) return false;
  prev.animOut = "none"; clip.animIn = "none"; prev.fadeOut = 0; clip.fadeIn = 0;
  set();
  return true;
}

// ------------------------------------------------------------------ speed ramps
/** Playback speed at clip-local time `loc` (keyframed in c.keys.speed, otherwise the constant c.speed). */
export function speedAt(c, loc) { const k = c.keys?.speed; return k && k.length ? Math.max(0.05, kv(k, loc, c.speed)) : c.speed; }
/** Source-media time shown at clip-local time `loc` (the integral of the speed curve; exact for piecewise-linear curves). */
export function srcAt(c, loc) {
  const k = c.keys?.speed; if (!k || !k.length) return c.srcIn + loc * c.speed;
  const pts = [0, ...k.map((q) => q.t).filter((t) => t > 0 && t < loc), loc].sort((a, b) => a - b);
  let s = 0; for (let i = 0; i < pts.length - 1; i++) s += ((speedAt(c, pts[i]) + speedAt(c, pts[i + 1])) / 2) * (pts[i + 1] - pts[i]);
  return c.srcIn + s;
}
export const hasRamp = (c) => !!(c.keys?.speed && c.keys.speed.length > 1);
export const RAMPS = {
  slowmid: ["Slow-mo in the middle", (d) => [[0, 1], [d * 0.3, 1], [d * 0.45, 0.3], [d * 0.6, 0.3], [d * 0.75, 1], [d, 1]]],
  hype: ["Hype ramp (fast / slow / fast)", (d) => [[0, 3], [d * 0.35, 3], [d * 0.5, 0.35], [d * 0.7, 0.35], [d * 0.85, 3], [d, 3]]],
  speedup: ["Speed up", (d) => [[0, 1], [d, 4]]],
  slowdown: ["Slow down", (d) => [[0, 2], [d, 0.3]]],
  freezeend: ["Ease to a stop", (d) => [[0, 1], [d * 0.7, 1], [d, 0.06]]],
  burst: ["Burst at the start", (d) => [[0, 0.3], [Math.min(0.8, d / 3), 0.3], [Math.min(1.2, d / 2), 1.5], [d, 1]]],
  pulse: ["Beat pulse", (d) => { const a = []; for (let t = 0; t < d; t += 1) a.push([t, 1], [Math.min(d, t + 0.25), 0.4], [Math.min(d, t + 0.6), 1.6]); a.push([d, 1]); return a; }],
};

/** Replace each speed-ramped clip by constant-speed pieces (small steps on slopes). Keys, fades and animations are baked per piece. */
export function expandRamps(clips) {
  const out = [];
  for (const c of clips) {
    if (c.kind !== "video" || !hasRamp(c)) { out.push(c); continue; }
    const k = c.keys, d = c.dur, K = (arr, loc, base) => kv(arr, loc, base);
    const alpha = (t) => { let g = 1; if (c.fadeIn > 0.01) g = Math.min(g, Math.max(0, t / c.fadeIn)); if (c.fadeOut > 0.01) g = Math.min(g, Math.max(0, (d - t) / c.fadeOut)); return K(k.opacity ?? [], t, c.opacity) * g; };
    const bp = [0, ...k.speed.map((q) => q.t).filter((t) => t > 0.01 && t < d - 0.01), d].sort((a, b) => a - b);
    const cuts = [];
    for (let i = 0; i < bp.length - 1; i++) {
      const a = bp[i], b = bp[i + 1];
      if (Math.abs(speedAt(c, a) - speedAt(c, b)) < 0.02) cuts.push([a, b]);
      else { const n = Math.max(1, Math.ceil((b - a) / 0.25)); for (let j = 0; j < n; j++) cuts.push([a + ((b - a) * j) / n, a + ((b - a) * (j + 1)) / n]); }
    }
    const needOp = (k.opacity?.length ?? 0) > 0 || c.fadeIn > 0.01 || c.fadeOut > 0.01;
    cuts.forEach(([a, b], i) => {
      const len = b - a, s0 = srcAt(c, a), s1 = srcAt(c, b);
      const seg2 = (arr, base) => (arr && arr.length ? [{ t: 0, v: K(arr, a, base) }, { t: len, v: K(arr, b, base) }] : []);
      out.push({
        ...c, id: `${c.id}_r${i}`, start: c.start + a, dur: len, srcIn: s0, speed: Math.max(0.05, (s1 - s0) / len),
        keys: { x: seg2(k.x, c.x), y: seg2(k.y, c.y), scale: seg2(k.scale, c.scale), rotation: seg2(k.rotation, c.rotation), opacity: needOp ? [{ t: 0, v: alpha(a) }, { t: len, v: alpha(b) }] : [], speed: [] },
        fadeIn: 0, fadeOut: 0, animIn: i === 0 ? c.animIn : "none", animOut: "none",
      });
    });
  }
  return out;
}
