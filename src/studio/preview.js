// Real-time canvas compositor for the Studio preview. Mirrors the FFmpeg render: layers, transform, opacity, fades, colour.
import { api } from "../api.js";
import { layerOf, clipEnd, cssFilter, projectDuration, kv, effectiveKeys, CANVAS_OP, srcAt, speedAt } from "./engine.js";

export class Preview {
  constructor(canvas, getProject) {
    this.cv = canvas; this.ctx = canvas.getContext("2d"); this.getProject = getProject;
    this.t = 0; this.playing = false; this.pool = new Map(); this.raf = 0; this.onTime = () => {}; this.onEnd = () => {};
    this.wall = 0; this.base = 0; this.lastDrift = 0; this.showSafe = false;
  }
  project() { return this.getProject(); }

  fit(w, h) {
    const p = this.project(), ar = p.width / p.height;
    let cw = w, ch = w / ar; if (ch > h) { ch = h; cw = h * ar; }
    const dpr = Math.min(devicePixelRatio || 1, 2);
    this.cv.style.width = `${cw}px`; this.cv.style.height = `${ch}px`;
    this.cv.width = Math.round(cw * dpr); this.cv.height = Math.round(ch * dpr);
    this.draw();
  }

  media(c) {
    if (this.pool.has(c.id)) { const m = this.pool.get(c.id); if (m.src.endsWith(encodeURI(c.path).slice(-24)) || m.dataset.path === c.path) return m; this.pool.delete(c.id); }
    let el;
    if (c.kind === "image") { el = new Image(); }
    else { el = document.createElement(c.kind === "audio" ? "audio" : "video"); el.preload = "auto"; el.playsInline = true; el.addEventListener("seeked", () => !this.playing && this.draw()); el.addEventListener("loadeddata", () => !this.playing && this.draw()); }
    el.dataset.path = c.path; el.src = api.srcPath(c.path);
    if (c.kind === "image") el.onload = () => !this.playing && this.draw();
    this.pool.set(c.id, el);
    return el;
  }

  active(t) { return this.project().clips.filter((c) => t >= c.start - 0.0005 && t < clipEnd(c)); }
  expected(c, t) { return srcAt(c, t - c.start); }

  // ---------------------------------------------------------------- transport
  seek(t) {
    this.t = Math.max(0, t);
    for (const c of this.active(this.t)) if (c.kind === "video" || c.kind === "audio") { const m = this.media(c); try { m.currentTime = this.expected(c, this.t); } catch { /* not ready */ } }
    this.draw(); this.onTime(this.t);
  }
  play() {
    if (this.playing) return;
    const end = projectDuration(this.project());
    if (this.t >= end - 0.05) this.t = 0;
    this.playing = true; this.wall = performance.now(); this.base = this.t; this.synced = new Set();
    this.loop();
  }
  pause() { this.playing = false; cancelAnimationFrame(this.raf); for (const m of this.pool.values()) m.pause?.(); this.synced = new Set(); }
  toggle() { this.playing ? this.pause() : this.play(); return this.playing; }

  loop = () => {
    if (!this.playing) return;
    const p = this.project(), end = projectDuration(p);
    this.t = this.base + (performance.now() - this.wall) / 1000;
    if (this.t >= end) { this.t = end; this.pause(); this.draw(); this.onTime(this.t); this.onEnd(); return; }
    const act = new Set(this.active(this.t).map((c) => c.id));
    for (const c of this.active(this.t)) {
      if (c.kind !== "video" && c.kind !== "audio") continue;
      const m = this.media(c), exp = this.expected(c, this.t);
      const tr = p.tracks.find((x) => x.id === c.track);
      m.muted = c.muted || tr?.muted || !c.hasAudio || (p.tracks.some((x) => x.solo) && !tr?.solo); m.volume = Math.min(1, Math.max(0, c.volume * (tr?.vol ?? 1) * (p.master ?? 1) * this.fadeGain(c, this.t)));
      m.playbackRate = Math.min(16, Math.max(0.0625, speedAt(c, this.t - c.start)));
      if (!this.synced.has(c.id)) { this.synced.add(c.id); try { m.currentTime = exp; } catch { /* */ } m.play().catch(() => {}); }
      else if (performance.now() - this.lastDrift > 400 && Math.abs(m.currentTime - exp) > 0.35) { try { m.currentTime = exp; } catch { /* */ } }
    }
    if (performance.now() - this.lastDrift > 400) this.lastDrift = performance.now();
    for (const id of [...this.synced]) if (!act.has(id)) { this.synced.delete(id); this.pool.get(id)?.pause?.(); }
    this.draw(); this.onTime(this.t);
    this.raf = requestAnimationFrame(this.loop);
  };

  fadeGain(c, t) {
    let g = 1; const loc = t - c.start;
    if (c.fadeIn > 0.01) g = Math.min(g, Math.max(0, loc / c.fadeIn));
    if (c.fadeOut > 0.01) g = Math.min(g, Math.max(0, (c.dur - loc) / c.fadeOut));
    return g;
  }

  // ---------------------------------------------------------------- drawing
  draw(t = this.t) {
    const p = this.project(), { ctx, cv } = this;
    const k = cv.width / p.width; // preview pixels per project pixel
    ctx.save(); ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.fillStyle = p.bg || "#000"; ctx.fillRect(0, 0, cv.width, cv.height); ctx.restore();
    const items = this.active(t).filter((c) => ["video", "image", "text", "shape"].includes(c.kind) && !p.tracks.find((x) => x.id === c.track)?.hidden)
      .sort((a, b) => layerOf(p, a.track) - layerOf(p, b.track));
    for (const c of items) this.drawClip(c, t, p, k);
    if (this.showSafe) { const { ctx: g } = this; g.save(); g.strokeStyle = "#ffffff66"; g.setLineDash([6, 6]); g.strokeRect(cv.width * 0.05, cv.height * 0.05, cv.width * 0.9, cv.height * 0.9); g.strokeRect(cv.width * 0.1, cv.height * 0.1, cv.width * 0.8, cv.height * 0.8); g.restore(); }
  }

  drawClip(c, t, p, k) {
    const { ctx } = this, W = p.width * k, H = p.height * k;
    const loc = t - c.start, K = effectiveKeys(c);
    const alpha = kv(K.opacity, loc, c.opacity) * this.fadeGain(c, t);
    if (alpha <= 0.001) return;
    let ox = kv(K.x, loc, c.x) * W, oy = kv(K.y, loc, c.y) * H;
    const prog = Math.min(1, Math.max(0, (t - c.start) / 0.45)), e = 1 - prog;
    if (c.animIn === "slide-left") ox -= e * W * 0.6; else if (c.animIn === "slide-right") ox += e * W * 0.6;
    else if (c.animIn === "slide-up") oy += e * H * 0.6; else if (c.animIn === "slide-down") oy -= e * H * 0.6;
    ctx.save(); ctx.globalAlpha = alpha; if (c.blend && CANVAS_OP[c.blend]) ctx.globalCompositeOperation = CANVAS_OP[c.blend];
    ctx.translate(W / 2 + ox, H / 2 + oy);
    const rot = kv(K.rotation, loc, c.rotation); if (rot) ctx.rotate((rot * Math.PI) / 180);
    if (c.flipH) ctx.scale(-1, 1);
    if (c.kind === "shape") {
      ctx.fillStyle = c.color || "#fff"; const w = c.w * W, h = c.h * H; ctx.fillRect(-w / 2, -h / 2, w, h);
    } else if (c.kind === "text") {
      const size = c.size * k; ctx.font = `${c.bold ? 700 : 400} ${size}px "${c.font}", sans-serif`; ctx.textAlign = "center"; ctx.textBaseline = "middle";
      const lines = String(c.text || "").split("\n"), lh = size * 1.2, bw = Math.max(...lines.map((l) => ctx.measureText(l).width), 1), bh = lh * lines.length;
      if (c.bg) { ctx.fillStyle = c.bg + "d1"; const pad = size * 0.35; ctx.fillRect(-bw / 2 - pad, -bh / 2 - pad * 0.6, bw + pad * 2, bh + pad * 1.2); }
      if (c.shadow) { ctx.shadowColor = "#0009"; ctx.shadowBlur = size * 0.12; ctx.shadowOffsetY = size * 0.05; }
      ctx.fillStyle = c.color || "#fff"; lines.forEach((l, i) => ctx.fillText(l, 0, (i - (lines.length - 1) / 2) * lh));
    } else {
      const m = this.media(c);
      const vw = m.videoWidth || m.naturalWidth, vh = m.videoHeight || m.naturalHeight;
      if (vw && vh && (c.kind === "image" || m.readyState >= 2)) {
        const [cl, ct, cr, cb] = c.crop, sw = vw * (1 - cl - cr), sh = vh * (1 - ct - cb);
        const s0 = Math.min(W / sw, H / sh) * kv(K.scale, loc, c.scale), dw = sw * s0, dh = sh * s0;
        ctx.filter = cssFilter(c.fx, k);
        if (c.fx.chromaOn || (c.mask && c.mask.shape)) this.drawKeyed(m, vw * cl, vh * ct, sw, sh, dw, dh, c.fx, c.mask);
        else ctx.drawImage(m, vw * cl, vh * ct, sw, sh, -dw / 2, -dh / 2, dw, dh);
        ctx.filter = "none";
        if (c.fx.vignette > 0) { const g = ctx.createRadialGradient(0, 0, Math.min(dw, dh) * 0.25, 0, 0, Math.max(dw, dh) * 0.62); g.addColorStop(0, "#0000"); g.addColorStop(1, `rgba(0,0,0,${c.fx.vignette / 100})`); ctx.fillStyle = g; ctx.fillRect(-dw / 2, -dh / 2, dw, dh); }
      }
    }
    ctx.restore();
  }

  /** Chroma key preview: draws the frame into a small scratch canvas, clears pixels near the key colour, then paints it. */
  drawKeyed(m, sx, sy, sw, sh, dw, dh, fx, mask) {
    const sc = this.scratch ??= document.createElement("canvas");
    const w = Math.min(640, Math.max(2, Math.round(dw))), h = Math.max(2, Math.round((w * dh) / dw));
    sc.width = w; sc.height = h;
    const g = sc.getContext("2d", { willReadFrequently: true });
    g.clearRect(0, 0, w, h); g.drawImage(m, sx, sy, sw, sh, 0, 0, w, h);
    if (fx.chromaOn) {
    const im = g.getImageData(0, 0, w, h), d = im.data, hx = (fx.chromaColor || "#00ff00").replace("#", "");
    const kr = parseInt(hx.slice(0, 2), 16), kg = parseInt(hx.slice(2, 4), 16), kb = parseInt(hx.slice(4, 6), 16);
    const sim = fx.chromaSim ?? 0.3, bl = Math.max(0.001, fx.chromaBlend ?? 0.1);
    for (let i = 0; i < d.length; i += 4) {
      const dist = Math.sqrt((d[i] - kr) ** 2 + (d[i + 1] - kg) ** 2 + (d[i + 2] - kb) ** 2) / 441.67;
      const a = Math.min(1, Math.max(0, (dist - sim) / bl)); d[i + 3] = d[i + 3] * a;
    }
    g.putImageData(im, 0, 0);
    }
    if (mask && mask.shape) {
      const cx = mask.x * w, cy = mask.y * h, rw = (mask.w * w) / 2, rh = (mask.h * h) / 2;
      g.save(); g.globalCompositeOperation = mask.invert ? "destination-out" : "destination-in";
      const fe = (mask.feather ?? 0) * Math.min(rw, rh); if (fe > 0.5) g.filter = `blur(${fe * 0.5}px)`;
      g.fillStyle = "#fff"; g.beginPath();
      if (mask.shape === "ellipse") g.ellipse(cx, cy, Math.max(1, rw), Math.max(1, rh), 0, 0, Math.PI * 2);
      else if (mask.shape === "squircle") g.roundRect(cx - rw, cy - rh, rw * 2, rh * 2, Math.min(rw, rh) * 0.5);
      else g.rect(cx - rw, cy - rh, rw * 2, rh * 2);
      g.fill(); g.restore();
    }
    this.ctx.drawImage(sc, -dw / 2, -dh / 2, dw, dh);
  }

  dispose() { this.pause(); for (const m of this.pool.values()) { m.pause?.(); m.removeAttribute?.("src"); m.load?.(); } this.pool.clear(); }
}
