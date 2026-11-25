// Recording performance report: a heat map of CPU / RAM / capture rate / dropped frames, plus plain-language advice.
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const fmt = (n, d = 0) => (Number.isFinite(n) ? n.toFixed(d) : "–");

/** green (good) → yellow → red (bad), t in 0..1 */
const heat = (t) => { t = Math.max(0, Math.min(1, t)); return `hsl(${Math.round(125 * (1 - t))} 70% ${40 + (t > 0.7 ? 4 : 0)}%)`; };

function bins(samples, max = 110) {
  if (samples.length <= max) return samples.map((s) => [s]);
  const k = Math.ceil(samples.length / max), out = [];
  for (let i = 0; i < samples.length; i += k) out.push(samples.slice(i, i + k));
  return out;
}
const avg = (a, f) => a.reduce((x, s) => x + f(s), 0) / Math.max(1, a.length);

const ROWS = [
  { k: "cpu", label: "PC CPU", unit: "%", f: (s) => s.cpu, t: (v) => v / 100, tip: "Whole-PC processor use" },
  { k: "appCpu", label: "AnyRec CPU", unit: "%", f: (s) => s.appCpu, t: (v) => v / 35, tip: "AnyRec + the video encoder (FFmpeg)" },
  { k: "mem", label: "PC RAM", unit: "%", f: (s) => s.mem, t: (v) => (v - 40) / 55, tip: "Whole-PC memory in use" },
  { k: "fps", label: "Capture rate", unit: " fps", f: (s) => s.fps, t: (v, tg) => 1 - Math.min(1, v / (tg * 1.0)), tip: "Frames grabbed from the screen per second (target = your frame rate)" },
  { k: "repeats", label: "Repeated frames", unit: "", f: (s) => s.repeats, t: (v, tg) => v / (tg * 0.25), tip: "Frames repeated because capture or the encoder fell behind" },
  { k: "stall", label: "Encoder wait", unit: " ms", f: (s) => s.stallMs, t: (v) => v / 400, tip: "Time per second spent waiting for the encoder" },
  { k: "grab", label: "Capture time", unit: " ms", f: (s) => s.grabMs, t: (v, tg) => v / (1000 / tg), tip: "Time to grab one frame (must stay below one frame interval)" },
];

export function perfVerdict(p) {
  const s = p.summary ?? {}, tg = p.target || 30;
  const tips = []; let level = "ok", head = "Smooth recording";
  const rep = s.repeats ?? 0, pct = (rep / Math.max(1, s.frames ?? 1)) * 100;
  if (pct > 8 || (s.stallMs ?? 0) > 2500) { level = "bad"; head = "The recording struggled"; }
  else if (pct > 1.5 || (s.stallMs ?? 0) > 700) { level = "warn"; head = "Mostly smooth, with some dropouts"; }
  if (rep > 0) tips.push(`${rep} frame${rep === 1 ? "" : "s"} (${fmt(pct, 1)}%) had to be repeated to keep the video in time.`);
  if (p.backend && /GDI/i.test(p.backend)) tips.push("Capture used the slow compatibility engine (GDI). Choose “Automatic” capture in the recorder's Video tab for GPU capture.");
  if (p.encoder === "cpu" && (s.avgAppCpu ?? 0) > 18) tips.push("The CPU encoder is busy. Set Encoder to Automatic so a hardware encoder (NVENC / Quick Sync / AMF) is used.");
  if ((s.avgCpu ?? 0) > 85) tips.push("The whole PC was above 85% CPU. Close heavy apps or lower the resolution / frame rate.");
  if ((s.avgMem ?? 0) > 90) tips.push("Memory was above 90%. Close browsers or other large apps before recording.");
  if ((s.avgGrabMs ?? 0) > 1000 / tg) tips.push("Capturing one frame takes longer than one frame interval; reduce the frame rate or the capture area.");
  if (!tips.length) tips.push("No dropped frames, no encoder waits and plenty of headroom.");
  return { level, head, tips };
}

export function perfHtml(p) {
  const s = p.summary ?? {}, tg = p.target || 30, samples = p.samples ?? [];
  const v = perfVerdict(p);
  const tile = (label, value, sub = "") => `<div class="pt"><small>${label}</small><b>${value}</b>${sub ? `<span>${sub}</span>` : ""}</div>`;
  const cols = bins(samples);
  const rows = ROWS.map((r) => {
    const cells = cols.map((g, i) => { const val = avg(g, r.f), t = r.t(val, tg); return `<i style="background:${heat(t)}" title="${esc(r.label)} · ${fmt(g[0].t)} s: ${fmt(val, r.unit.includes("ms") || r.k === "fps" ? 0 : 0)}${r.unit}"></i>`; }).join("");
    return `<div class="phrow" title="${esc(r.tip)}"><span>${r.label}</span><div class="cells">${cells}</div><em>${fmt(avg(samples, r.f), r.k === "grab" ? 1 : 0)}${r.unit}</em></div>`;
  }).join("");
  const secs = Math.round(p.duration ?? samples.length);
  return `<div class="pv">
    <div class="pverdict ${v.level}"><b>${v.head}</b><ul>${v.tips.map((t) => `<li>${esc(t)}</li>`).join("")}</ul></div>
    <div class="ptiles">
      ${tile("Capture engine", esc(p.backend || "–"), "how frames are grabbed")}
      ${tile("Encoder", esc({ cpu: "CPU (x264)", nvenc: "NVIDIA NVENC", qsv: "Intel Quick Sync", amf: "AMD AMF" }[p.encoder] ?? p.encoder ?? "–"), `${p.width}×${p.height} @ ${tg} fps`)}
      ${tile("Frames", fmt(s.frames), `${fmt(s.avgOutFps, 1)} fps delivered`)}
      ${tile("Repeated", fmt(s.repeats), s.frames ? fmt((s.repeats / s.frames) * 100, 1) + "% of frames" : "")}
      ${tile("PC CPU", fmt(s.avgCpu) + "%", `peak ${fmt(s.maxCpu)}%`)}
      ${tile("AnyRec CPU", fmt(s.avgAppCpu) + "%", `${fmt(s.appMemMb)} MB memory`)}
      ${tile("PC RAM", fmt(s.avgMem) + "%", "average")}
      ${tile("Capture time", fmt(s.avgGrabMs, 1) + " ms", `limit ${fmt(1000 / tg, 1)} ms`)}
    </div>
    <div class="hmap"><div class="hhead"><b>Heat map</b><span>${secs} s · each column ≈ ${fmt(Math.max(1, secs / Math.max(1, cols.length)), 1)} s · <em class="g">good</em> <em class="y">busy</em> <em class="r">problem</em></span></div>${rows}</div>
  </div>`;
}

export function showPerf(p, title = "Recording performance") {
  const ov = document.createElement("div"); ov.className = "overlay";
  ov.innerHTML = `<div class="dlg perfdlg"><div class="row" style="margin-bottom:10px"><h3 style="margin:0">${esc(title)}</h3><span class="sp"></span><button class="btn sm" id="pclose">Close</button></div>${perfHtml(p)}</div>`;
  document.body.append(ov);
  const close = () => ov.remove();
  ov.querySelector("#pclose").onclick = close; ov.addEventListener("pointerdown", (e) => { if (e.target === ov) close(); });
}

/** Short live text for the recording bar. */
export function liveChip(info) {
  const s = info?.sample; if (!s) return { text: "…", cls: "" };
  const bad = s.repeats > 2 || s.stallMs > 250, warn = s.repeats > 0 || s.cpu > 88;
  return { text: `CPU ${Math.round(s.cpu)}% · ${Math.round(s.outFps)} fps${s.repeats ? ` · ${s.repeats} repeated` : ""}`, cls: bad ? "bad" : warn ? "warn" : "ok" };
}
