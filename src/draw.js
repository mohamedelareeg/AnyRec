// Screen annotation layer for tutorials: pen, highlighter and fading laser pointer drawn on top of everything,
// so the strokes are captured in the recording.
const T = window.__TAURI__;
const cv = document.getElementById("c"), ctx = cv.getContext("2d");
let tool = { kind: "pen", color: "#ff3b4e", width: 5 };
let strokes = [], cur = null;

function fitCanvas() { cv.width = innerWidth * devicePixelRatio; cv.height = innerHeight * devicePixelRatio; ctx.scale(devicePixelRatio, devicePixelRatio); }
fitCanvas(); addEventListener("resize", fitCanvas);

const LASER_MS = 1400;
function paint() {
  ctx.clearRect(0, 0, innerWidth, innerHeight);
  const now = performance.now();
  strokes = strokes.filter((s) => s.kind !== "laser" || now - s.t < LASER_MS);
  for (const s of strokes) {
    ctx.save(); ctx.lineCap = ctx.lineJoin = "round"; ctx.strokeStyle = s.color;
    if (s.kind === "highlighter") { ctx.globalAlpha = 0.38; ctx.lineWidth = s.width * 3.2; ctx.lineCap = "butt"; }
    else if (s.kind === "laser") { ctx.globalAlpha = Math.max(0, 1 - (now - s.t) / LASER_MS); ctx.lineWidth = s.width; ctx.shadowColor = s.color; ctx.shadowBlur = 14; }
    else ctx.lineWidth = s.width;
    ctx.beginPath(); s.pts.forEach((p, i) => (i ? ctx.lineTo(p[0], p[1]) : ctx.moveTo(p[0], p[1])));
    if (s.pts.length === 1) ctx.lineTo(s.pts[0][0] + 0.1, s.pts[0][1]);
    ctx.stroke(); ctx.restore();
  }
  requestAnimationFrame(paint);
}
paint();

cv.addEventListener("mousedown", (e) => { cur = { ...tool, pts: [[e.clientX, e.clientY]], t: performance.now() }; strokes.push(cur); });
addEventListener("mousemove", (e) => { if (cur) { cur.pts.push([e.clientX, e.clientY]); cur.t = performance.now(); } });
addEventListener("mouseup", () => { cur = null; });
addEventListener("keydown", (e) => { if (e.key === "Escape") T.event.emit("draw-closed", {}); });

T.event.listen("draw-cmd", (ev) => {
  const c = ev.payload;
  if (c.tool) tool = { ...tool, kind: c.tool };
  if (c.color) tool.color = c.color;
  if (c.width) tool.width = c.width;
  if (c.clear) strokes = [];
  if (c.undo) { const i = strokes.map((s) => s.kind).lastIndexOf(strokes.filter((s) => s.kind !== "laser").at(-1)?.kind); if (i >= 0) strokes.splice(i, 1); }
});
