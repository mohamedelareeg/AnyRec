// Recording presets — one click sets capture mode, quality, audio, camera card and cursor style.
const CAM = (o) => ({ shape: "circle", size: 260, corner: "br", margin: 28, borderColor: "#ffffff", borderWidth: 5, shadow: true, mirror: true, brightness: 100, contrast: 100, ...o });

export const PRESETS = [
  { id: "tutorial", name: "Tutorial", icon: "🎓", desc: "Screen + voice + camera in the corner, clicks highlighted",
    v: { mode: "screen", quality: "balanced", fps: 30, scaleH: 1080, mic: true, system: true, cam: true, cursor: false, ripple: false, noise: true, camera: CAM({}) } },
  { id: "course", name: "Course lecture", icon: "📚", desc: "High quality, clean voice, rounded camera bottom-left",
    v: { mode: "screen", quality: "high", fps: 30, scaleH: 1080, mic: true, system: false, cam: true, cursor: false, ripple: false, noise: true, camera: CAM({ shape: "rounded", corner: "bl", size: 280 }) } },
  { id: "demo", name: "Software demo", icon: "💻", desc: "One app window, voice-over, highlighted cursor",
    v: { mode: "window", quality: "balanced", fps: 30, scaleH: 1080, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true } },
  { id: "gameplay", name: "Gameplay", icon: "🎮", desc: "Smooth 60 fps, game sound + mic, small camera",
    v: { mode: "screen", quality: "balanced", fps: 60, scaleH: 1080, mic: true, system: true, cam: true, cursor: false, ripple: false, noise: false, camera: CAM({ size: 200, corner: "tr" }) } },
  { id: "quick", name: "Quick share", icon: "⚡", desc: "Small file for chat and email",
    v: { mode: "region", quality: "small", fps: 24, scaleH: 720, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true } },
  { id: "vertical", name: "Vertical 9:16", icon: "📱", desc: "Shorts / Reels / TikTok",
    v: { mode: "region", regionPreset: "916", quality: "high", fps: 30, scaleH: 1920, mic: true, system: false, cam: true, cursor: false, ripple: false, noise: true, camera: CAM({ shape: "circle", corner: "tl", size: 300 }) } },
  { id: "meeting", name: "Meeting / call", icon: "👥", desc: "Everything you hear and say, no cursor effects",
    v: { mode: "screen", quality: "balanced", fps: 30, scaleH: 1080, mic: true, system: true, cam: false, cursor: false, ripple: false, noise: true } },
  { id: "presenter", name: "Presenter only", icon: "🎙", desc: "Camera and microphone only",
    v: { mode: "camera", quality: "high", fps: 30, scaleH: 0, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true, camera: CAM({ shape: "wide", mirror: true }) } },
  { id: "podcast", name: "Podcast / interview", icon: "🎧", desc: "Wide camera, studio-clean voice, high quality audio", cat: "Talk",
    v: { mode: "camera", quality: "high", fps: 30, scaleH: 1080, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true, limiter: true, camera: CAM({ shape: "wide", mirror: false }) } },
  { id: "webinar", name: "Webinar / live class", icon: "🧑‍🏫", desc: "Screen, voice, camera and a timer for the session", cat: "Teach",
    v: { mode: "screen", quality: "balanced", fps: 30, scaleH: 1080, mic: true, system: true, cam: true, cursor: false, ripple: false, noise: true, limiter: true, camera: CAM({ shape: "rounded", corner: "br", size: 300 }) } },
  { id: "bug", name: "Bug report", icon: "🐞", desc: "Small file, keystrokes shown, clicks highlighted", cat: "Work",
    v: { mode: "window", quality: "small", fps: 24, scaleH: 1080, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true } },
  { id: "product", name: "Product demo 4K", icon: "🎬", desc: "Native resolution, maximum quality, smooth cursor", cat: "Work",
    v: { mode: "screen", quality: "max", fps: 30, scaleH: 0, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true } },
  { id: "lowend", name: "Low-end PC", icon: "🪶", desc: "720p / 24 fps with lighter encoding so nothing lags", cat: "Work",
    v: { mode: "screen", quality: "small", fps: 24, scaleH: 720, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: false } },
  { id: "streamer", name: "Streamer highlights", icon: "📺", desc: "60 fps, game audio, camera top-right, keys on screen", cat: "Create",
    v: { mode: "screen", quality: "high", fps: 60, scaleH: 1080, mic: true, system: true, cam: true, cursor: false, ripple: false, noise: true, limiter: true, camera: CAM({ size: 240, corner: "tr", shape: "rounded" }) } },
  { id: "square", name: "Social square 1:1", icon: "◻️", desc: "Square crop for feeds, camera bottom corner", cat: "Create",
    v: { mode: "region", regionPreset: "11", quality: "high", fps: 30, scaleH: 1080, mic: true, system: false, cam: true, cursor: false, ripple: false, noise: true, camera: CAM({ size: 240, corner: "bl" }) } },
  { id: "walkthrough", name: "Step-by-step guide", icon: "🪜", desc: "Voice-over, numbered steps with Alt+N, spotlight on clicks", cat: "Teach",
    v: { mode: "window", quality: "balanced", fps: 30, scaleH: 1080, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true } },
  { id: "zoomy", name: "Auto-zoom explainer", icon: "🔍", desc: "Zooms into every click so viewers see small UI", cat: "Teach",
    v: { mode: "screen", quality: "high", fps: 30, scaleH: 1080, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true, fx: { focus: "off", zoom: "click", zoomLevel: 2, radius: 230, dim: 62 } } },
  { id: "music", name: "Music / audio capture", icon: "🎵", desc: "System sound only at full quality, no mic", cat: "Talk",
    v: { mode: "screen", quality: "small", fps: 24, scaleH: 480, mic: false, system: true, cam: false, cursor: false, ripple: false, noise: false } },
  { id: "review", name: "Code / design review", icon: "🧐", desc: "Region capture, voice, highlighted cursor with focus dim", cat: "Work",
    v: { mode: "region", regionPreset: "169", quality: "high", fps: 30, scaleH: 1080, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true } },
  { id: "selfie", name: "Selfie message", icon: "🤳", desc: "Camera only, vertical-friendly, short and small", cat: "Talk",
    v: { mode: "camera", quality: "balanced", fps: 30, scaleH: 720, mic: true, system: false, cam: false, cursor: false, ripple: false, noise: true, camera: CAM({ shape: "rounded", mirror: true }) } },
];

export const REGION_PRESETS = [
  ["full", "Full screen"], ["169", "16:9"], ["43", "4:3"], ["11", "1:1"], ["916", "9:16"], ["720", "1280×720"], ["1080", "1920×1080"],
];

/** Region rect (monitor pixels) for a preset, centred on a monitor of size mw × mh. */
export function regionFor(preset, mw, mh) {
  const fixed = { 720: [1280, 720], 1080: [1920, 1080] }[preset];
  let w, h;
  if (preset === "full") [w, h] = [mw, mh];
  else if (fixed) [w, h] = fixed;
  else { const ar = { 169: 16 / 9, 43: 4 / 3, 11: 1, 916: 9 / 16 }[preset] ?? 16 / 9; h = Math.min(mh * 0.8, (mw * 0.8) / ar); w = h * ar; }
  w = Math.min(Math.round(w), mw) & ~1; h = Math.min(Math.round(h), mh) & ~1;
  return { x: ((mw - w) / 2) | 0, y: ((mh - h) / 2) | 0, w, h };
}
