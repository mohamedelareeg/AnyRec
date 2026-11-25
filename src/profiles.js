// Profiles: a named bundle of brand identity (channel, handle, logo, colours, socials) + recorder setup + overlays + saved designs.
// Overlay text can use {variables} that are filled from the active profile, so nothing is typed twice.
export const BRAND_DEFAULT = { name: "", person: "", handle: "", tagline: "", website: "", email: "", color: "#ff5a36", color2: "#ffb36b", font: "Segoe UI", logo: "", socials: {} };
export const SOCIALS = [["youtube", "YouTube"], ["twitch", "Twitch"], ["tiktok", "TikTok"], ["instagram", "Instagram"], ["x", "X / Twitter"], ["facebook", "Facebook"], ["discord", "Discord"], ["linkedin", "LinkedIn"], ["github", "GitHub"], ["kick", "Kick"]];
export const REC_KEYS = ["mode", "preset", "quality", "fps", "scaleH", "encoder", "bitrateKbps", "gopSec", "mic", "system", "cam", "cursor", "ripple", "noise", "limiter", "micGain", "sysGain", "micDevice", "sysDevice", "micDelay", "sysDelay", "countdown", "autoStopMin", "afterStop", "nameTemplate", "cursorSize", "cursorColor", "camera", "fx", "keys", "scenes", "liveKit", "liveSlots"];

export const VARIABLES = [
  ["channel", "Channel / brand name"], ["name", "Your name"], ["handle", "Main handle (@you)"], ["tagline", "Tagline"], ["website", "Website"], ["email", "Email"],
  ...SOCIALS.map(([k, n]) => [k, `${n} handle`]), ["color", "Brand colour"], ["color2", "Second colour"], ["date", "Today's date"], ["year", "Year"],
];

const uid = () => "pf" + Date.now().toString(36) + Math.random().toString(36).slice(2, 5);
const clone = (v) => (v === undefined ? v : structuredClone(v));

export function newProfile(name = "My profile", brand = {}) {
  return { id: uid(), name, emoji: "🎬", brand: { ...BRAND_DEFAULT, ...clone(brand), socials: { ...(brand.socials ?? {}) } }, rec: null, overlays: null, designPresets: null, notes: "", created: Date.now() };
}

/** Make sure settings has at least one profile and that settings.brand points at the active profile's brand. */
export function ensureProfiles(settings) {
  if (!Array.isArray(settings.profiles)) settings.profiles = [];
  if (!settings.profiles.length) settings.profiles.push(newProfile("Default", settings.brand ?? {}));
  let p = settings.profiles.find((x) => x.id === settings.activeProfile);
  if (!p) { p = settings.profiles[0]; settings.activeProfile = p.id; }
  p.brand = { ...BRAND_DEFAULT, ...(p.brand ?? {}), socials: { ...(p.brand?.socials ?? {}) } };
  settings.brand = p.brand; // legacy code keeps reading/writing settings.brand
  setTokenSource(p);
  return p;
}
export const activeProfile = (settings) => ensureProfiles(settings);

export function snapshotRec(settings) { const o = {}; for (const k of REC_KEYS) if (settings[k] !== undefined) o[k] = clone(settings[k]); return o; }

export function saveIntoProfile(settings, p = activeProfile(settings)) {
  p.rec = snapshotRec(settings); p.overlays = clone(settings.overlays ?? []); p.designPresets = clone(settings.designPresets ?? []);
  return p;
}
/** Switch profile: the current setup is saved into the old profile first so nothing is lost. */
export function switchProfile(settings, id, { loadSetup = true } = {}) {
  const old = activeProfile(settings), next = settings.profiles.find((x) => x.id === id);
  if (!next || next === old) return next;
  saveIntoProfile(settings, old);
  settings.activeProfile = next.id;
  if (loadSetup) {
    if (next.rec) Object.assign(settings, clone(next.rec));
    if (next.overlays) settings.overlays = clone(next.overlays);
    if (next.designPresets) settings.designPresets = clone(next.designPresets);
  }
  ensureProfiles(settings);
  return next;
}

// ---------------------------------------------------------------- variables
let TOK = {};
export function tokenMap(p) {
  const b = p?.brand ?? {}, s = b.socials ?? {}, now = new Date();
  const m = { channel: b.name, name: b.person || b.name, handle: b.handle, tagline: b.tagline, website: b.website, email: b.email, color: b.color, color2: b.color2, logo: b.logo, date: now.toLocaleDateString(), year: String(now.getFullYear()) };
  for (const [k] of SOCIALS) m[k] = s[k] || b.handle || "";
  return m;
}
export function setTokenSource(p) { TOK = tokenMap(p); }
export const tokens = () => TOK;
/** Replace {variables}; unknown or empty ones are left readable as {name}. */
export const fillTokens = (str) => (typeof str === "string" && str.includes("{") ? str.replace(/\{(\w+)\}/g, (m, k) => (TOK[k] ? TOK[k] : m)) : str);
/** A copy of an overlay with every text field resolved against the active profile. */
export function resolveOverlay(o) {
  const out = {};
  for (const [k, v] of Object.entries(o)) out[k] = typeof v === "string" && !["id", "type", "src", "pos", "anim", "animOut"].includes(k) ? fillTokens(v) : v;
  if (o.type === "logo" && !o.src && TOK.logo) out.src = TOK.logo;
  return out;
}

// ---------------------------------------------------------------- health check
/** Things the user still needs to set up. Each item: { id, level: "todo" | "warn", title, hint, go?: section } */
export function configIssues(settings, env = {}) {
  const p = activeProfile(settings), b = p.brand, out = [];
  if (!b.name) out.push({ id: "brand-name", level: "todo", title: "Channel / brand name is empty", hint: "Overlays that use {channel} will show the placeholder.", go: "profiles" });
  if (!b.logo) out.push({ id: "brand-logo", level: "warn", title: "No logo in the active profile", hint: "Logo overlays and Studio watermarks need one.", go: "profiles" });
  if (!b.handle && !Object.values(b.socials ?? {}).some(Boolean)) out.push({ id: "brand-social", level: "warn", title: "No social handles yet", hint: "Social / follow overlays need at least one handle.", go: "profiles" });
  if (env.whisper === false) out.push({ id: "whisper", level: "warn", title: "Offline speech recognition is not installed", hint: "Needed for automatic captions and transcript editing.", go: "ai" });
  if (env.freeBytes !== undefined && env.freeBytes < 5e9) out.push({ id: "disk", level: "warn", title: "Less than 5 GB free on the recordings drive", hint: "Long recordings may stop early.", go: "store" });
  if (env.micCount === 0) out.push({ id: "mic", level: "todo", title: "No microphone found", hint: "Connect one or allow microphone access in Windows privacy settings.", go: "audio" });
  if (env.cameraCount === 0 && settings.cam) out.push({ id: "cam", level: "warn", title: "Camera card is on but no camera was found", hint: "Plug in a webcam or turn the camera off.", go: "cam" });
  if (env.encoders && env.encoders.length <= 1) out.push({ id: "hw", level: "warn", title: "No hardware video encoder detected", hint: "Recording works on the CPU; update your GPU driver for lighter recording.", go: "rec" });
  const bad = (settings.overlays ?? []).filter((o) => o.enabled !== false && o.type === "logo" && !o.src && !b.logo);
  if (bad.length) out.push({ id: "ov-logo", level: "todo", title: `${bad.length} logo overlay(s) have no image`, hint: "Set a logo in your profile and they fill themselves.", go: "profiles" });
  if (!settings.setupDone) out.push({ id: "setup", level: "todo", title: "First-run setup was not completed", hint: "The wizard walks through the essentials in a minute.", go: "wizard" });
  if (!settings.toured) out.push({ id: "tour", level: "warn", title: "You haven't taken the tour yet", hint: "A short step-by-step guide to every part of AnyRec.", go: "tour" });
  return out;
}
