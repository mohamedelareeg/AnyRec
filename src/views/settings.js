// Settings hub: searchable sections for recording defaults, audio, camera, brand, shortcuts, appearance, storage and backup.
import { projectFromFilm } from "../studio/fromfilm.js";
import { api, settings, saveSettings } from "../api.js";
import { $, $$, toast, icon, fmtSize, esc, confirmDialog, promptDialog } from "../ui.js";
import { ensureProfiles, activeProfile, newProfile, switchProfile, saveIntoProfile, SOCIALS, VARIABLES, tokenMap, configIssues, BRAND_DEFAULT } from "../profiles.js";

const SECTIONS = [
  ["check", "Setup check", "check"], ["profiles", "Profiles & brand", "layers"], ["rec", "Recording", "record"], ["audio", "Audio", "music"], ["cam", "Camera", "camera"],
  ["keys", "Shortcuts", "keyboard"], ["look", "Appearance", "sparkles"], ["ai", "Captions & plugins", "type"], ["store", "Storage & backup", "folder"], ["aicore", "AI control (preview)", "sparkles"], ["caps", "Capabilities", "layers"], ["rules", "Rules & hooks", "check"], ["skills", "Skills", "sparkles"], ["mcp", "MCP servers", "layers"], ["agents", "Agents", "sparkles"], ["models", "AI models", "layers"], ["autos", "Automations", "check"], ["notify", "Notifications", "info"], ["packs", "Plugin packs", "layers"], ["auto2", "Autonomy", "check"], ["films", "AI films (preview)", "film"], ["social", "Publishing (preview)", "upload"], ["about", "About & developer", "info"],
];
const QUALITIES = [["small", "Small file"], ["balanced", "Balanced"], ["high", "High"], ["max", "Maximum"]];
const SHORTCUTS = [
  ["Open the recorder (stop when recording)", "Alt + R"], ["Stop recording / take screenshot", "Alt + S"], ["Pause / resume", "Alt + Q"], ["Spotlight on the cursor", "Alt + F"], ["Zoom at the cursor", "Alt + Z"],
  ["Add a marker", "Alt + M"], ["Add a numbered note / step", "Alt + N"], ["Switch scene 1 – 4", "Alt + 1 … 4"], ["Next / previous agenda item", "Alt + → / ←"],
];
const ACCENTS = ["#ff5a36", "#4c8dff", "#22c55e", "#a855f7", "#f59e0b", "#ec4899", "#14b8a6", "#ef4444"];

let encCache = null; // hardware-encoder probing spawns ffmpeg, so do it once per session
export function applyAccent(c) {
  if (!c) return;
  const r = document.documentElement.style; r.setProperty("--acc", c); r.setProperty("--acc2", c); r.setProperty("--accs", c + "22");
}

let fxT;
const fx_reload = () => { clearTimeout(fxT); fxT = setTimeout(() => api.emit?.("fx-reload", {}), 500); };
// What Settings reads from the PC. Listing audio devices takes a moment, so the page never waits for it:
// it shows the last answer at once and refreshes it behind.
let probed = null, encKnown; // testing the video encoders takes seconds, so it reports on its own
const NEEDS_PROBE = new Set(["check", "rec", "audio", "ai", "store", "about"]);
async function probe() {
  const [items, stt, ins, outs, disk, cams, info] = await Promise.all([
    api.list().catch(() => []), api.whisperStatus().catch(() => false), api.audioInputs().catch(() => []), api.audioOutputs().catch(() => []), api.diskFree().catch(() => null),
    (navigator.mediaDevices?.enumerateDevices?.() ?? Promise.resolve([])).then((d) => d.filter((x) => x.kind === "videoinput").length).catch(() => null),
    api.appInfo().catch(() => ({})),
  ]);
  return { items, stt, enc: encKnown, ins, outs, disk, cams, info };
}
export async function renderSettings(el) {
  let items, stt, enc, ins, outs, disk, camCount, info, env, bytes, encs;
  const apply = (p) => {
    ({ items = [], stt = false, enc, ins = [], outs = [], disk, info = {} } = p ?? {});
    camCount = p?.cams ?? undefined;
    env = p ? { whisper: !!stt, freeBytes: typeof disk === "number" ? disk : undefined, micCount: Array.isArray(ins) ? ins.length : undefined, cameraCount: camCount, encoders: Array.isArray(enc) ? enc : undefined } : {};
    bytes = items.reduce((a, m) => a + m.sizeBytes, 0);
    encs = ["cpu", ...(Array.isArray(enc) ? enc.map((x) => (typeof x === "string" ? x : x.id ?? x.name)).filter((x) => x && x !== "cpu") : [])];
  };
  apply(probed);
  ensureProfiles(settings);
  function configIssuesNow() { return configIssues(settings, env); }
  const encName = { cpu: "CPU (x264) — most compatible", nvenc: "NVIDIA NVENC", qsv: "Intel Quick Sync", amf: "AMD AMF" };
  let sec = sessionStorage.getItem("setsec") || "check", query = "";
  const cam = () => (settings.camera ??= {});
  const dispName = (d) => (typeof d === "string" ? d : d.name ?? d.id);
  const devId = (d) => (typeof d === "string" ? d : d.id ?? d.name);

  // ---- row builders: every row declares its setting so the same code reads and writes it
  const row = (label, hint, ctl, keys = "") => `<div class="srow" data-k="${esc((label + " " + hint + " " + keys).toLowerCase())}"><div class="sl"><b>${label}</b>${hint ? `<small>${hint}</small>` : ""}</div><div class="sc">${ctl}</div></div>`;
  const tog = (id, on) => `<button class="sw ${on ? "on" : ""}" data-t="${id}"></button>`;
  const sel = (id, opts, v) => `<select data-s="${id}">${opts.map(([val, l]) => `<option value="${esc(val)}" ${String(v) === String(val) ? "selected" : ""}>${esc(l)}</option>`).join("")}</select>`;
  const rng = (id, min, max, step, v, unit = "") => `<input type="range" data-r="${id}" min="${min}" max="${max}" step="${step}" value="${v}"><span class="rv" data-rv="${id}">${v}${unit}</span>`;
  const txt = (id, v, ph = "") => `<input class="in" data-x="${id}" value="${esc(v ?? "")}" placeholder="${esc(ph)}" style="width:260px">`;
  const get = (id) => (id.startsWith("camera.") ? cam()[id.slice(7)] : id.startsWith("brand.social.") ? (settings.brand?.socials ?? {})[id.slice(13)] : id.startsWith("brand.") ? (settings.brand ?? {})[id.slice(6)] : settings[id]);
  const put = (id, v) => {
    if (id.startsWith("camera.")) { cam()[id.slice(7)] = v; saveSettings("camera"); }
    else if (id.startsWith("brand.social.")) { ensureProfiles(settings); (settings.brand.socials ??= {})[id.slice(13)] = v; ensureProfiles(settings); saveSettings("brand"); }
    else if (id.startsWith("brand.")) { ensureProfiles(settings); settings.brand[id.slice(6)] = v; ensureProfiles(settings); saveSettings("brand"); }
    else { settings[id] = v; saveSettings(id); }
  };

  const panels = {
    rec: () => `<h2>Recording</h2><p class="sd">Defaults used every time the recorder opens. You can still override them per recording in the dock.</p>
      <div class="sg">Quality</div>
      ${row("Quality preset", "Controls file size versus sharpness", sel("quality", QUALITIES, settings.quality))}
      ${row("Frame rate", "60 fps is smoother for games and animations", sel("fps", [[24, "24 fps"], [30, "30 fps"], [60, "60 fps"]], settings.fps))}
      ${row("Output height", "Recorded video is scaled down to this height", sel("scaleH", [[0, "Original"], [2160, "2160p (4K)"], [1440, "1440p"], [1080, "1080p"], [720, "720p"], [480, "480p"]], settings.scaleH))}
      ${row("Video encoder", !enc ? "Checking…" : encs.length > 1 ? "Hardware encoders found on this PC" : "No hardware encoder detected", sel("encoder", [["auto", "Automatic — best available (recommended)"], ...(!enc && !["auto", "cpu", undefined].includes(settings.encoder) ? [...encs, settings.encoder] : encs).map((e) => [e, encName[e] ?? e])], settings.encoder ?? "auto"))}
      ${row("Bitrate override", "0 = automatic from the quality preset", rng("bitrateKbps", 0, 40000, 500, settings.bitrateKbps ?? 0, " kbps"))}
      ${row("Keyframe interval", "0 = automatic. Lower values seek faster", rng("gopSec", 0, 10, 1, settings.gopSec ?? 0, " s"))}
      <div class="sg">Behaviour</div>
      ${row("Countdown", "Seconds before recording starts", sel("countdown", [[0, "Off"], [3, "3 seconds"], [5, "5 seconds"], [10, "10 seconds"]], settings.countdown))}
      ${row("Stop automatically after", "Safety limit for long sessions", sel("autoStopMin", [[0, "Never"], [15, "15 minutes"], [30, "30 minutes"], [60, "1 hour"], [120, "2 hours"]], settings.autoStopMin))}
      ${row("When recording stops", "", sel("afterStop", [["edit", "Open in the editor"], ["studio", "Open in Studio"], ["library", "Go to the library"], ["none", "Do nothing"]], settings.afterStop))}
      ${row("Low disk space warning", "Warn before the disk fills up", tog("diskWarn", settings.diskWarn))}
      ${row("File name template", "Tokens: {date} {time} {preset}", txt("nameTemplate", settings.nameTemplate))}
      <div class="sg">Cursor</div>
      ${row("Draw the mouse pointer into the video", "Off by default. Adds a highlighted pointer; costs a little CPU", tog("cursor", settings.cursor))}${row("Click ripple", "Off by default. Animated ring on every click (needs the pointer)", tog("ripple", settings.ripple))}
      ${row("Cursor size", "", rng("cursorSize", 50, 300, 10, settings.cursorSize ?? 100, "%"))}
      ${row("Highlight colour", "", `<input type="color" data-c="cursorColor" value="${settings.cursorColor ?? "#ffd600"}">`)}`,
    audio: () => `<h2>Audio</h2><p class="sd">Microphone, system sound and clean-up.</p>
      <div class="sg">Sources</div>
      ${row("Record the microphone", "", tog("mic", settings.mic))}
      ${row("Microphone device", "", sel("micDevice", [["", "System default"], ...ins.map((d) => [devId(d), dispName(d)])], settings.micDevice ?? ""))}
      ${row("Microphone volume", "", rng("micGain", 0, 300, 5, settings.micGain ?? 100, "%"))}
      ${row("Record system sound", "Everything you hear from the PC", tog("system", settings.system))}
      ${row("System sound device", "", sel("sysDevice", [["", "Default output"], ...outs.map((d) => [devId(d), dispName(d)])], settings.sysDevice ?? ""))}
      ${row("System volume", "", rng("sysGain", 0, 300, 5, settings.sysGain ?? 100, "%"))}
      <div class="sg">Clean-up</div>
      ${row("Noise suppression", "Removes steady background noise from the mic", tog("noise", settings.noise))}
      ${row("Limiter", "Stops loud peaks from clipping", tog("limiter", settings.limiter))}
      ${row("Microphone delay", "Fix lip-sync: shift the mic later", rng("micDelay", 0, 1000, 10, settings.micDelay ?? 0, " ms"))}
      ${row("System sound delay", "", rng("sysDelay", 0, 1000, 10, settings.sysDelay ?? 0, " ms"))}`,
    cam: () => `<h2>Camera card</h2><p class="sd">How the webcam appears on top of your screen recording.</p>
      ${row("Record the camera", "Show the camera card by default", tog("cam", settings.cam))}
      ${row("Shape", "", sel("camera.shape", [["circle", "Circle"], ["rounded", "Rounded square"], ["square", "Square"], ["wide", "Wide 16:9"]], cam().shape))}
      ${row("Size", "", rng("camera.size", 120, 720, 10, cam().size ?? 260, " px"))}
      ${row("Corner", "", sel("camera.corner", [["tl", "Top left"], ["tr", "Top right"], ["bl", "Bottom left"], ["br", "Bottom right"]], cam().corner))}
      ${row("Margin", "", rng("camera.margin", 0, 120, 2, cam().margin ?? 28, " px"))}
      ${row("Border width", "", rng("camera.borderWidth", 0, 16, 1, cam().borderWidth ?? 5, " px"))}
      ${row("Border colour", "", `<input type="color" data-c="camera.borderColor" value="${cam().borderColor ?? "#ffffff"}">`)}
      ${row("Shadow", "", tog("camera.shadow", cam().shadow))}${row("Mirror", "Flip like a mirror", tog("camera.mirror", cam().mirror))}
      ${row("Resolution", "", sel("camera.res", [[480, "480p"], [720, "720p"], [1080, "1080p"]], cam().res ?? 720))}`,
    check: () => {
      const iss = configIssuesNow();
      const rows = iss.map((i) => `<div class="issue ${i.level}"><i>${i.level === "todo" ? "!" : "·"}</i><div><b>${esc(i.title)}</b><small>${esc(i.hint)}</small></div>${i.go ? `<button class="btn sm" data-goto="${i.go}">Fix</button>` : ""}</div>`).join("");
      return `<h2>Setup check</h2><p class="sd">Everything AnyRec noticed that is missing or worth setting up. Nothing here blocks recording.</p>
        ${iss.length ? rows : `<div class="allgood">${icon("check", 22)}<div><b>All good</b><small>Your profile, devices, captions and storage are all set.</small></div></div>`}
        <div class="sg">Guides</div>
        ${row("Setup wizard", "Profile, devices, recording style and defaults in a minute", '<button class="btn sm" id="runwiz">Run wizard</button>')}
        ${row("Guided tour", "Step-by-step walkthrough of every area, with skip", '<button class="btn sm" id="runtour">Take the tour</button>')}
        <div class="sg">Installed components</div>
        ${row("FFmpeg video engine", "Recording, export and Studio rendering", '<span class="pill ok">Ready</span>')}
        ${row("Offline captions (whisper.cpp)", "Speech to text on this PC", `<span class="pill ${stt ? "ok" : ""}">${stt ? "Installed" : "Missing"}</span>`)}
        ${row("Hardware encoder", !enc ? "Checking…" : encs.length > 1 ? encs.filter((e) => e !== "cpu").map((e) => encName[e] ?? e).join(", ") : "None found — CPU encoding is used", `<span class="pill ${encs.length > 1 ? "ok" : ""}">${!enc ? "…" : encs.length > 1 ? "Available" : "CPU only"}</span>`)}
        ${row("Microphones", `${ins.length} found`, `<span class="pill ${ins.length ? "ok" : ""}">${ins.length ? "OK" : "None"}</span>`)}
        ${row("Cameras", camCount === undefined ? "Could not check" : `${camCount} found`, `<span class="pill ${camCount ? "ok" : ""}">${camCount ? "OK" : "None"}</span>`)}`;
    },
    profiles: () => {
      const P = activeProfile(settings), B = P.brand, tk = tokenMap(P);
      const cards = settings.profiles.map((p) => `<div class="pfcard ${p.id === P.id ? "on" : ""}" data-pid="${p.id}"><div class="pav">${p.brand.logo ? `<img src="${api.srcPath ? api.srcPath(p.brand.logo) : ""}" alt="">` : esc(p.emoji || "🎬")}</div><div class="pin"><b>${esc(p.name)}</b><small>${esc(p.brand.name || "No channel name yet")}</small></div>${p.id === P.id ? '<span class="pill ok">Active</span>' : `<button class="btn sm" data-puse="${p.id}">Use</button>`}</div>`).join("");
      return `<h2>Profiles &amp; brand</h2><p class="sd">A profile is your identity and your whole setup in one place: channel, logo, colours, social handles, recorder settings, overlays and saved designs. Switch profiles for each channel, client or course.</p>
        <div class="pgrid">${cards}<button class="pfcard add" id="pnew">${icon("plus", 18)}<b>New profile</b></button></div>
        <div class="row gap" style="margin:10px 0 4px;flex-wrap:wrap"><button class="btn sm" id="prename">${icon("edit", 14)} Rename</button><button class="btn sm" id="pdup">${icon("copy", 14)} Duplicate</button><button class="btn sm" id="psave">${icon("download", 14)} Save current setup into “${esc(P.name)}”</button><button class="btn sm" id="pload">Load this profile's setup</button><button class="btn sm" id="pexp">Export</button><button class="btn sm" id="pimp">Import</button>${settings.profiles.length > 1 ? '<button class="btn sm danger" id="pdel">Delete</button>' : ""}</div>
        <div class="mut" style="font-size:12px">Switching profiles saves your current setup into the profile you leave, so nothing is lost. “${esc(P.name)}” stores ${P.rec ? "a recorder setup" : "no recorder setup yet"} and ${(P.overlays ?? []).length} overlay(s).</div>
        <div class="sg">Identity</div>
        ${row("Channel / brand name", "Used as {channel}", txt("brand.name", B.name, "My channel"))}
        ${row("Your name", "Used as {name} in lower thirds", txt("brand.person", B.person, "Your name"))}
        ${row("Main handle", "Used as {handle} when a platform has none", txt("brand.handle", B.handle, "@yourname"))}
        ${row("Tagline", "Used as {tagline}", txt("brand.tagline", B.tagline, "Short line under your name"))}
        ${row("Website", "{website}", txt("brand.website", B.website, "example.com"))}
        ${row("Email", "{email}", txt("brand.email", B.email, "you@example.com"))}
        <div class="sg">Look</div>
        ${row("Logo", B.logo ? "Used by logo overlays and Studio watermarks" : "No logo yet", `<button class="btn sm" id="pickLogo">${icon("image", 14)} Choose logo…</button>${B.logo ? '<button class="btn sm ghost" id="noLogo">Remove</button>' : ""}`)}
        ${row("Brand colour", "Accent for overlays and Studio titles", `<input type="color" data-c="brand.color" value="${B.color}">`)}
        ${row("Second colour", "Gradients and highlights", `<input type="color" data-c="brand.color2" value="${B.color2}">`)}
        ${row("Brand font", "Overlay default font", sel("brand.font", ["Segoe UI", "Arial", "Georgia", "Verdana", "Trebuchet MS", "Consolas", "Impact", "Calibri", "Tahoma"].map((f) => [f, f]), B.font))}
        <div class="sg">Social handles <small class="mut" style="text-transform:none;letter-spacing:0">each is a variable, for example {youtube}</small></div>
        ${SOCIALS.map(([k, n]) => row(n, `{${k}}`, txt("brand.social." + k, B.socials?.[k], "@handle"))).join("")}
        <div class="sg">Variables you can use in any overlay text</div>
        <div class="vtable">${VARIABLES.map(([k, n]) => `<div><code>{${k}}</code><span>${esc(n)}</span><em>${esc(tk[k] || "—")}</em></div>`).join("")}</div>`;
    },
    keys: () => `<h2>Keyboard shortcuts</h2><p class="sd">Global shortcuts work from any app while AnyRec is running. Rebinding is on the roadmap; these are the current keys.</p>
      ${SHORTCUTS.map(([a, b]) => row(a, "", `<span class="k">${b}</span>`)).join("")}`,
    look: () => `<h2>Appearance</h2><p class="sd">Make AnyRec yours.</p>
      ${row("Language", "English / العربية — the whole app flips to right-to-left in Arabic", `<div class="seg" id="langseg">${[["en", "English"], ["ar", "العربية"]].map(([v, l]) => `<button data-lang="${v}" class="${(settings.lang ?? "en") === v ? "on" : ""}">${l}</button>`).join("")}</div>`)}
      ${row("Accent colour", "Buttons, highlights and selections", `<div class="accs">${ACCENTS.map((c) => `<button class="acc ${(settings.accent ?? "#ff5a36") === c ? "on" : ""}" data-acc="${c}" style="background:${c}"></button>`).join("")}<input type="color" data-c="accent" value="${settings.accent ?? "#ff5a36"}"></div>`)}
      ${row("Library view", "", sel("view", [["grid", "Grid"], ["list", "List"]], settings.view))}
      ${row("Library sorting", "", sel("sort", [["newest", "Newest first"], ["oldest", "Oldest first"], ["name", "Name"], ["size", "Largest first"]], settings.sort))}
      ${row("Reduce motion", "Turns off UI animations", tog("reduceMotion", settings.reduceMotion))}`,
    ai: () => `<h2>Captions &amp; plugins</h2><p class="sd">Everything runs on this PC.</p>
      ${row("Offline speech recognition", "whisper.cpp with the English base model", `<span class="pill ${stt ? "ok" : ""}">${stt ? "Installed" : "Not installed"}</span>`)}
      ${row("Plugins folder", "JavaScript files loaded at start. Add your own commands to the palette (Ctrl+K)", `<button class="btn sm" id="plugins">${icon("folder", 14)} Open folder</button>`)}<div id="plist"></div>`,
    films: () => `<h2>AI films (preview)</h2><p class="sd">Idea → script and shot list → your approval → images, narration, music → one MP4 with subtitles and a quality report. A capability that is not connected stops the film with a clear message; nothing is faked.</p><div id="films"><div class="mut">Loading…</div></div>`,
    social: () => `<h2>Publishing (preview)</h2><p class="sd">A content calendar with a scheduler, per-platform daily limits, approval before anything is posted, and an AI-generated flag on every post. No platform account is connected yet: due posts stop with a clear "not connected" message. Metrics appear only when a platform reports them.</p><div id="social"><div class="mut">Loading…</div></div>`,
    rules: () => `<h2>Rules &amp; hooks</h2><p class="sd">Guidance rules are told to the agent. Check and block rules are enforced by the app when you publish. Suggested and imported rules stay off until you switch them on. New rules apply to new chats.</p><div id="rules"><div class="mut">Loading…</div></div>`,
    skills: () => `<h2>Skills</h2><p class="sd">Instructions the agent loads when a task calls for them (the open Agent Skills format). Only names and descriptions are sent until one is used. Scripts are never run. Imported and suggested skills stay off until you switch them on; read them first. Changes apply to new chats.</p>
      <div class="row gap wrap"><button class="btn sm" id="skimp">Import a skill (choose its SKILL.md)</button><span class="mut" id="skinfo"></span></div><div id="skills"><div class="mut">Loading…</div></div>`,
    mcp: () => `<h2>MCP servers</h2><p class="sd">Connect tools from other programs and services. Every tool starts off. Allow only what you need, and say what each can do: "destructive" always asks first. A tool that changes is switched off until you review it. A local server is a normal program with your rights.</p><div id="mcpbox"><div class="mut">Loading…</div></div>`,
    agents: () => `<h2>Agents</h2><p class="sd">An agent is a role with instructions, a model, the tools it may use and hard limits. Pick one when you start a chat, or let the producer call them as helpers. Suggested agents stay off until you switch them on.</p><div id="agentsbox"><div class="mut">Loading…</div></div>`,
    autos: () => `<h2>Automations</h2><p class="sd">Run steps on a schedule or when something happens. Each run becomes a task, and your permission mode still applies. Every automation starts off: check its dry run, then switch it on. It only runs while AnyRec is open, and missed times are skipped.</p><div id="autobox"><div class="mut">Loading…</div></div>`,
    notify: () => `<h2>Notifications</h2><p class="sd">Approvals, failures and finished work appear under the bell. Windows alerts and a webhook are off until you choose them. A webhook message says what happened, never the title or file name.</p><div id="notifybox"><div class="mut">Loading…</div></div>`,
    packs: () => `<h2>Plugin packs</h2><p class="sd">A pack adds skills, rules, agents and automations together, and contains no code. You see what it adds before installing. Everything arrives switched off, and removing a pack removes all of it.</p><div id="packsbox"><div class="mut">Loading…</div></div>`,
    auto2: () => `<h2>Autonomy</h2><p class="sd">What is happening, what is waiting for you, what ran without a click, and what the agent has proposed to change. All of it comes from AnyRec's own records.</p><div id="autonomybox"><div class="mut">Loading…</div></div>`,
    models: () => `<h2>AI models</h2><p class="sd">Connect any provider, or a model running on this PC. Keys are kept in the Windows Credential Manager and sent only to their own provider. Enter each paid model's price so spend caps work.</p><div id="modelsbox"><div class="mut">Loading…</div></div>`,
    caps: () => `<h2>Capabilities</h2><p class="sd">Everything AnyRec and its agent can do. Switch tools, agents and automations off, and see what an unavailable one needs. Imported manifests arrive quarantined and add no code.</p>
      <div id="hub" class="hub"></div>
      <div class="row gap wrap"><input class="in" id="capq" placeholder="Describe what you want to do" style="width:300px" value="${esc(capQuery)}"><button class="btn sm" id="capimp">Import manifest</button><span class="mut" id="capinfo"></span></div><div id="caps"><div class="mut">Loading…</div></div>`,
    aicore: () => `<h2>AI control (preview)</h2><p class="sd">The foundation for AI-driven production: every capability is a tool that passes through permissions, an audit log and spend caps. No generative features are connected yet; this panel shows the control layer.</p><div id="aicore"><div class="mut">Loading…</div></div>`,
    about: () => `<h2>About AnyRec</h2><p class="sd">Who made it, the licence, and where it lives on this PC.</p>
      <div class="copyr"><b>© 2026 Mohamed El Sayed. All rights reserved.</b><span>Developer: Mohamed El Sayed · <button class="btn sm ghost" data-url="https://github.com/mohamedelareeg">github.com/mohamedelareeg</button></span><span>AnyRec and its design, source code, icons and documentation are the property of Mohamed El Sayed. You may use this application for your own recordings; copying, redistribution or resale of the application or its parts requires written permission.</span></div>
      <div class="sg">Version</div>
      <div class="usage"><div><b>AnyRec ${esc(info.version ?? "")}</b> · ${info.installed ? "installed with the setup wizard" : "portable / development copy"}</div><small>${esc(info.dir ?? "")}</small></div>
      <div class="sg">Open-source components</div>
      <div class="oss"><span><b>FFmpeg</b> video encoding and export · ffmpeg.org</span><span><b>whisper.cpp</b> offline captions · MIT</span><span><b>Tauri</b> desktop shell · MIT / Apache-2.0</span><span><b>xcap, cpal, image, hound</b> capture, audio and image crates</span><span><b>Windows Graphics Capture</b> hardware-accelerated screen capture</span></div>
      <div class="sg">Start-up</div>
      ${row("Start with Windows", "Open AnyRec automatically when you sign in", tog("autostart", !!info.autostart))}
      <div class="sg">Locations</div>
      ${row("Program folder", esc(info.dir ?? ""), `<button class="btn sm" data-openpath="dir">${icon("folder", 14)} Open</button>`)}
      ${row("Data folder", `${esc(info.dataDir ?? "")} — settings, profiles, overlays, caches, plugins`, `<button class="btn sm" data-openpath="dataDir">${icon("folder", 14)} Open</button>`)}
      ${row("Video engine (FFmpeg)", esc(info.ffmpeg ?? ""), `<span class="pill ok">${(info.ffmpeg ?? "").toLowerCase().includes("program") || (info.dir && (info.ffmpeg ?? "").startsWith(info.dir)) ? "Bundled" : "Found"}</span>`)}
      <div class="sg">Maintenance</div>
      ${row("Clear caches", "Thumbnails, waveforms and previews are rebuilt when needed. Recordings and projects are not touched.", '<button class="btn sm" id="clrcache">Clear caches</button>')}
      ${row("Export a backup", "Settings, profiles, presets and overlays to a file", `<button class="btn sm" id="expSet">${icon("download", 14)} Export…</button>`)}
      <div class="sg">Uninstall</div>
      ${row("Uninstall AnyRec", info.installed ? "Opens the uninstall wizard. It can also remove settings and profiles; your recordings in Videos\\AnyRec are always kept." : "Only available for the installed version. A portable copy is removed by deleting its folder.", `<button class="btn sm danger" id="uninst" ${info.installed ? "" : "disabled"}>Uninstall…</button>`)}`,
    store: () => {
      const free = typeof disk === "number" ? disk : 0;
      return `<h2>Storage &amp; backup</h2><p class="sd">Recordings live in Videos\\AnyRec. Deleted items go to the Recycle Bin.</p>
      <div class="usage"><div><b>${items.length}</b> items · <b>${fmtSize(bytes)}</b> used by AnyRec</div>${free ? `<small>${fmtSize(free)} free on this drive</small>` : ""}</div>
      ${row("Recordings folder", "Videos\\AnyRec", `<button class="btn sm" id="folder">${icon("folder", 14)} Open folder</button>`)}
      ${row("Export settings", "Save all settings, presets and overlays to a file", `<button class="btn sm" id="expSet">${icon("download", 14)} Export…</button>`)}
      ${row("Reset all settings", "Back to factory defaults (recordings are not touched)", '<button class="btn sm danger" id="reset">Reset…</button>')}`;
    },
  };

  const draw = () => {
    const q = query.trim().toLowerCase();
    el.innerHTML = `<div class="page-h"><div><h1>Settings</h1><p>Everything about how AnyRec records, looks and stores your work.</p></div><input class="in" id="sq" placeholder="Search settings…" value="${esc(query)}" style="width:260px"></div>
      <div class="sx"><nav class="snav">${SECTIONS.map(([k, n, ic]) => `<button data-sec="${k}" class="${sec === k && !q ? "on" : ""}">${icon(ic, 16)}${n}</button>`).join("")}</nav>
      <div class="sbody">${!probed && (q || NEEDS_PROBE.has(sec)) ? '<div class="mut" style="padding:20px">Loading…</div>' : q ? SECTIONS.map(([k]) => panels[k]()).join("") : panels[sec]()}</div></div>`;
    if (q) $$(".srow", el).forEach((r) => (r.hidden = !r.dataset.k.includes(q)));
    if (q && probed) { $$(".sbody h2,.sbody .sd,.sbody .sg,.usage", el).forEach((n) => (n.hidden = true)); if (![...$$(".srow", el)].some((r) => !r.hidden)) $(".sbody", el).innerHTML = '<div class="mut" style="padding:20px">No setting matches.</div>'; }
    wire();
    if (sec === "aicore" && !q) renderAi();
    if (sec === "caps" && !q) bindCaps();
    if (sec === "rules" && !q) renderRules();
    if (sec === "skills" && !q) renderSkills();
    if (sec === "mcp" && !q) renderMcp();
    if (sec === "agents" && !q) renderAgents();
    if (sec === "autos" && !q) renderAutos();
    if (sec === "notify" && !q) renderNotify();
    if (sec === "packs" && !q) renderPacks();
    if (sec === "models" && !q) renderModels();
    if (sec === "auto2" && !q) renderAutonomy();
    if (sec === "ai" && !q) renderPlugins();
    if (sec === "films" && !q) renderFilms();
    if (sec === "social" && !q) renderSocial();
  };
  const refresh = async () => {
    // free space drifts all the time, so small changes in it do not count
    const key = (p) => JSON.stringify(p && { ...p, disk: Math.round(p.disk / 1e9) });
    const next = await probe(), changed = key(next) !== key(probed);
    probed = next; apply(next);
    if (!el.isConnected || !changed || !(query || NEEDS_PROBE.has(sec))) return;
    const typing = document.activeElement?.id === "sq";
    draw();
    if (typing) { const i = $("#sq", el); i.focus(); i.setSelectionRange(i.value.length, i.value.length); }
  };
  const wire = () => {
    $("#sq", el).oninput = (e) => { query = e.target.value; const pos = e.target.selectionStart; draw(); const i = $("#sq", el); i.focus(); i.setSelectionRange(pos, pos); };
    $$("[data-goto]", el).forEach((b) => (b.onclick = async () => { if (b.dataset.goto === "wizard") { const { startWizard } = await import("../wizard.js"); return startWizard(() => draw()); } if (b.dataset.goto === "tour") { const { startTour } = await import("../tour.js"); return startTour({ onDone: () => draw() }); } sec = b.dataset.goto; sessionStorage.setItem("setsec", sec); query = ""; draw(); }));
    $$("[data-puse]", el).forEach((b) => (b.onclick = () => { switchProfile(settings, b.dataset.puse); saveSettings(); toast("Profile switched — its setup and overlays are loaded", "ok"); draw(); }));
    const on0 = (id, fn) => { const n = $(id, el); if (n) n.onclick = fn; };
    $$("[data-lang]", el).forEach((b) => (b.onclick = () => { const v = b.dataset.lang; if ((settings.lang ?? "en") === v) return; settings.lang = v; saveSettings("lang"); setTimeout(() => { api.emit?.("lang-changed", {}); location.reload(); }, 400); }));
    $$("[data-openpath]", el).forEach((b) => (b.onclick = () => api.openPath(info[b.dataset.openpath]).catch((e) => toast(String(e), "err"))));
    on0("#clrcache", async () => { try { const n = await api.clearAppData(["cache"]); toast(`Freed ${fmtSize(n)}`, "ok"); } catch (e) { toast(String(e), "err"); } });
    on0("#uninst", async () => { if (!(await confirmDialog("Uninstall AnyRec?", "The uninstall wizard will open and AnyRec will close. Your recordings are kept.", "Continue"))) return; try { await api.launchUninstaller(); } catch (e) { toast(String(e), "err"); } });
    $$("[data-url]", el).forEach((b) => (b.onclick = () => api.openUrl(b.dataset.url).catch((e) => toast(String(e), "err"))));
    on0("#runwiz", async () => { const { startWizard } = await import("../wizard.js"); startWizard(() => draw()); });
    on0("#runtour", async () => { const { startTour } = await import("../tour.js"); startTour({ onDone: () => draw() }); });
    on0("#pnew", async () => { const n = await promptDialog("New profile", "My channel", "Create"); if (!n) return; const p = newProfile(n); settings.profiles.push(p); saveIntoProfile(settings, activeProfile(settings)); switchProfile(settings, p.id, { loadSetup: false }); saveSettings(); draw(); });
    on0("#prename", async () => { const P = activeProfile(settings); const n = await promptDialog("Rename profile", P.name, "Rename"); if (!n) return; P.name = n; saveSettings("profiles"); draw(); });
    on0("#pdup", () => { const P = activeProfile(settings); saveIntoProfile(settings, P); const c = structuredClone(P); c.id = "pf" + Date.now().toString(36); c.name = P.name + " copy"; settings.profiles.push(c); saveSettings("profiles"); toast("Duplicated", "ok"); draw(); });
    on0("#psave", () => { saveIntoProfile(settings); saveSettings("profiles"); toast("Current recorder setup and overlays saved into this profile", "ok"); draw(); });
    on0("#pload", () => { const P = activeProfile(settings); if (!P.rec && !P.overlays) return toast("This profile has no saved setup yet"); if (P.rec) Object.assign(settings, structuredClone(P.rec)); if (P.overlays) settings.overlays = structuredClone(P.overlays); saveSettings(); toast("Profile setup loaded", "ok"); });
    on0("#pdel", async () => { const P = activeProfile(settings); if (!(await confirmDialog(`Delete “${P.name}”?`, "Its brand, saved setup and overlays are removed. Recordings are not touched.", "Delete"))) return; settings.profiles = settings.profiles.filter((x) => x.id !== P.id); settings.activeProfile = ""; ensureProfiles(settings); saveSettings(); draw(); });
    on0("#pexp", async () => { try { const f = await api.writeText(`AnyRec profile ${activeProfile(settings).name}.json`, JSON.stringify(saveIntoProfile(settings), null, 2)); toast(`Saved ${f}`, "ok"); api.reveal(f).catch(() => {}); } catch (e) { toast(String(e), "err"); } });
    on0("#pimp", async () => { try { const f = await api.pickFile([{ name: "AnyRec profile", extensions: ["json"] }]); if (!f) return; const raw = await api.readText(typeof f === "string" ? f : f.path ?? f); const p = JSON.parse(raw); if (!p.brand) return toast("That file is not an AnyRec profile", "err"); p.id = "pf" + Date.now().toString(36); settings.profiles.push(p); saveSettings("profiles"); draw(); } catch (e) { toast(String(e), "err"); } });
    $$("[data-sec]", el).forEach((b) => (b.onclick = () => { sec = b.dataset.sec; sessionStorage.setItem("setsec", sec); query = ""; draw(); }));
    const num = (v) => (v !== "" && !isNaN(+v) ? +v : v);
    $$("[data-t]", el).forEach((b) => (b.onclick = () => { const id = b.dataset.t; if (id === "autostart") { const on = !b.classList.contains("on"); api.setAutostart(on).then(() => { b.classList.toggle("on", on); info.autostart = on; }).catch((e) => toast(String(e), "err")); return; } const v = !(id === "keys.on" ? settings.keys?.on : get(id)); b.classList.toggle("on", v); if (id === "keys.on") { settings.keys = { ...(settings.keys ?? {}), on: v }; saveSettings("keys"); } else put(id, v); if (id === "reduceMotion") document.documentElement.classList.toggle("calm", v); }));
    $$("[data-s]", el).forEach((s) => (s.onchange = () => put(s.dataset.s, s.dataset.s === "micDevice" || s.dataset.s === "sysDevice" ? s.value || null : s.dataset.s === "camera.shape" || s.dataset.s === "camera.corner" || s.dataset.s === "quality" || s.dataset.s === "encoder" || s.dataset.s === "afterStop" || s.dataset.s === "view" || s.dataset.s === "sort" ? s.value : num(s.value))));
    $$("[data-r]", el).forEach((r) => (r.oninput = () => { const unit = r.parentElement.querySelector(".rv").textContent.replace(/^[-\d.]+/, ""); r.parentElement.querySelector(".rv").textContent = r.value + unit; put(r.dataset.r, +r.value); }));
    $$("[data-x]", el).forEach((i) => (i.oninput = () => { put(i.dataset.x, i.value); if (i.dataset.x.startsWith("brand.")) fx_reload(); }));
    $$("[data-c]", el).forEach((i) => (i.oninput = () => { put(i.dataset.c, i.value); if (i.dataset.c.startsWith("brand.")) fx_reload(); if (i.dataset.c === "accent") applyAccent(i.value); }));
    $$("[data-acc]", el).forEach((b) => (b.onclick = () => { put("accent", b.dataset.acc); applyAccent(b.dataset.acc); draw(); }));
    $$("[data-open]", el).forEach((b) => (b.onclick = () => api.openDock().catch((e) => toast(String(e), "err"))));
    const on = (id, fn) => { const n = $(id, el); if (n) n.onclick = fn; };
    on("#plugins", () => api.openPluginsFolder().catch((e) => toast(String(e), "err")));
    on("#folder", () => api.openFolder().catch((e) => toast(String(e), "err")));
    on("#noLogo", () => { put("brand.logo", ""); fx_reload(); draw(); });
    on("#pickLogo", async () => { try { const f = await api.pickFile([{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }]); if (!f) return; put("brand.logo", await api.importAsset(typeof f === "string" ? f : f.path ?? f)); fx_reload(); draw(); } catch (e) { toast(String(e), "err"); } });
    on("#expSet", async () => { try { const f = await api.writeText("AnyRec settings.json", JSON.stringify(settings, null, 2)); toast(`Saved ${f}`, "ok"); api.reveal(f).catch(() => {}); } catch (e) { toast(String(e), "err"); } });
    on("#reset", async () => { if (!(await confirmDialog("Reset all settings?", "Presets, overlays, brand kit and recorder defaults go back to factory values. Your recordings are not touched.", "Reset"))) return; const keep = new Set(["favs"]); for (const k of Object.keys(settings)) if (!keep.has(k)) delete settings[k]; saveSettings(); toast("Settings reset — reopen the recorder to see the defaults", "ok"); });
  };
  async function renderSocial() {
    const box = $("#social", el); if (!box) return;
    const d = await api.socialList();
    const when = (t) => new Date(t * 1000).toLocaleString();
    const local = new Date(Date.now() + 3600e3); local.setMinutes(0, 0, 0);
    const iso = new Date(local.getTime() - local.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
    box.innerHTML = `
      <div class="sg">Platforms</div>
      <div class="fcaps">${d.limits.map((l) => `<div class="fcap no"><b>${l.platform}</b><span>not connected</span><small>limit <input class="in" type="number" min="0" data-lim="${l.platform}" value="${l.perDay}" style="width:56px"> posts / day</small></div>`).join("")}</div>
      <div class="sg">Schedule a post</div>
      ${row("Platform", "", `<select class="in" id="spf"><option>youtube</option><option>tiktok</option><option>instagram</option></select>`)}
      ${row("Account", "the handle, for example @mychannel", `<input class="in" id="spa" style="width:200px">`)}
      ${row("Video file", "full path of the .mp4", `<input class="in" id="spp" style="width:320px" placeholder="C:\\Users\\you\\Videos\\AnyRec\\Films\\…">`)}
      ${row("Title", "", `<input class="in" id="spt" style="width:320px">`)}
      ${row("Caption", "", `<input class="in" id="spc" style="width:320px">`)}
      ${row("When", "your local time", `<input class="in" type="datetime-local" id="spw" value="${iso}">`)}
      ${row("Visibility", "private is the safe default", `<select class="in" id="spv"><option>private</option><option>unlisted</option><option>public</option></select>`)}
      <div class="rowa"><button class="btn pri" id="spgo">Add to calendar</button></div>
      <div class="sg">Calendar</div>
      <div class="aiaudit">${d.posts.length ? d.posts.map((p) => `<div class="${p.state}"><span>${when(p.scheduled)}</span><b>${esc(p.platform)} ${esc(p.account)} · ${esc(p.title)}</b><em>${esc(p.state.replace("_", " "))}</em><small>${esc(p.privacy)}${p.error ? " · " + esc(p.error) : ""}
        ${p.state === "awaiting_approval" ? ` <button class="btn sm" data-ap="${p.id}">Approve</button>` : ""}${["scheduled", "awaiting_approval"].includes(p.state) ? ` <button class="btn sm" data-cx="${p.id}">Cancel</button>` : ""}</small></div>`).join("") : '<div class="mut">Nothing scheduled.</div>'}</div>`;
    $$("[data-lim]", box).forEach((i) => (i.onchange = async () => { await api.socialSetLimit(i.dataset.lim, Math.max(0, +i.value || 0)); toast("Saved", "ok"); }));
    $$("[data-ap]", box).forEach((b) => (b.onclick = async () => { try { await api.socialApprove(b.dataset.ap, true); renderSocial(); } catch (e) { toast(String(e), "err"); } }));
    $$("[data-cx]", box).forEach((b) => (b.onclick = async () => { try { await api.socialCancel(b.dataset.cx); renderSocial(); } catch (e) { toast(String(e), "err"); } }));
    $("#spgo", box).onclick = async () => {
      try {
        const v = (id) => $(id, box).value.trim();
        await api.socialSchedule({ platform: v("#spf"), account: v("#spa"), title: v("#spt"), caption: v("#spc"), assetPath: v("#spp"), privacy: v("#spv"), scheduled: Math.floor(new Date(v("#spw")).getTime() / 1000) });
        toast("Added", "ok"); renderSocial();
      } catch (e) { toast(String(e), "err"); }
    };
  }
  async function renderPlugins() {
    const list = await api.listPlugins(); const box = $("#plist", el); if (!box) return;
    box.innerHTML = `<p class="mut">A plugin that is switched on has full access to AnyRec and your files through it. Only switch on code you trust. A plugin whose file changes is switched off again; changes apply after restarting AnyRec.</p>` +
      (list.length ? list.map((p) => `<div class="capr ${p.enabled ? "ready" : "disabled"}"><div class="grow"><b dir="ltr">${esc(p.name)}</b> <span class="capst">${p.enabled ? "on" : "off"}</span>${p.changed ? "<small>The file changed since you switched it on.</small>" : ""}</div><button class="btn sm" data-plug="${esc(p.name)}" data-to="${p.enabled ? "" : "1"}">${p.enabled ? "Disable" : "Enable"}</button></div>`).join("") : '<div class="mut">No plugins.</div>');
    $$("[data-plug]", box).forEach((b) => (b.onclick = async () => {
      const on = !!b.dataset.to, name = b.dataset.plug;
      if (on && !(await confirmDialog("Switch on this plugin?", `${name} will have full access to AnyRec. Only continue if you trust it.`, "Switch on"))) return;
      try { await api.setPlugin(name, on); renderPlugins(); } catch (e) { toast(String(e), "err"); }
    }));
  }
  const RULE_KINDS = { always: "Every chat", files: "Matching files", requested: "When the agent needs it", manual: "Only when you write @name" };
  // the front matter the editor writes and reads
  const ruleText = (f) => `---\ndescription: ${f.description.replace(/[\r\n]+/g, " ")}\nglobs: ${f.globs}\nalwaysApply: ${f.always}\n---\n\n${f.body.trim()}\n`;
  async function renderRuleFiles(edit) {
    const d = await api.ruleFiles(); const box = $("#rfiles", el); if (!box) return;
    const open = `<button class="btn sm" id="rfopen">${d.root ? "Change folder" : "Open a workspace folder"}</button>`;
    const pick = async () => { try { const f = await api.pickFolder(); if (f) { await api.workspaceOpen(typeof f === "string" ? f : f.path); renderRuleFiles(); } } catch (e) { toast(String(e), "err"); } };
    if (!d.root) { box.innerHTML = `<p class="mut">Rules kept with a project, including Cursor's .cursor/rules. Open its folder to see them.</p>${open}`; $("#rfopen", box).onclick = pick; return; }
    box.innerHTML = `<p class="mut" dir="ltr">${esc(d.root)}</p><div class="row gap wrap"><button class="btn sm pri" id="rfnew">New rule file</button>${open}</div><div id="rfedit"></div>
      ${d.files.length ? d.files.map((f) => `<div class="capr ${f.enabled ? "ready" : "disabled"}" data-rf="${esc(f.path)}"><div class="grow"><b dir="ltr">${esc(f.path)}</b> <span class="capst">${f.enabled ? "on" : f.changed ? "changed, off" : "off"}</span><div dir="auto">${esc(f.description || f.body.slice(0, 160))}</div>
        <small class="mut">${esc(RULE_KINDS[f.kind])}${f.globs.length ? ` · <span dir="ltr">${esc(f.globs.join(", "))}</span>` : ""}${f.problem ? ` · ${esc(f.problem)}` : ""}</small><pre class="skbody" dir="auto" hidden></pre></div>
        <button class="btn sm" data-rfedit>Edit</button><button class="btn sm" data-rfdel>Delete</button><button class="btn sm ${f.enabled ? "" : "pri"}" data-rfon="${f.enabled ? "" : "1"}">${f.enabled ? "Disable" : "Review and enable"}</button></div>`).join("") : '<div class="mut">No rule files in this folder yet.</div>'}`;
    $("#rfopen", box).onclick = pick;
    const editor = (path, text) => {
      const isNew = path === null, plain = !isNew && /^(AGENTS\.md|\.cursorrules)$/.test(path), f = d.files.find((x) => x.path === path);
      const fm = !plain && (isNew || /^﻿?---/.test(text));
      const out = $("#rfedit", box);
      out.innerHTML = `<div class="rfed">${isNew ? `<div class="row gap"><span class="mut" dir="ltr">.anyrec/rules/</span><input class="in" id="rfname" dir="ltr" placeholder="name" style="width:200px"><span class="mut">.mdc</span></div>` : `<b dir="ltr">${esc(path)}</b>`}
        ${fm ? `<input class="in" id="rfdesc" placeholder="Description: when should this apply?" value="${esc(f?.description ?? "")}"><input class="in" id="rfglobs" dir="ltr" placeholder="File patterns, for example src/**/*.ts, *.md" value="${esc(f?.globs.join(", ") ?? "")}"><label><input type="checkbox" id="rfalways" ${f?.kind === "always" ? "checked" : ""}> Apply in every chat</label>` : ""}
        <textarea class="in mcjson" id="rfbody" dir="auto" rows="12" spellcheck="false"></textarea>
        <div class="row gap"><button class="btn pri sm" id="rfsave">Save file</button><button class="btn sm" id="rfclose">Close</button></div></div>`;
      $("#rfbody", out).value = fm ? (f?.body ?? "") : text;
      $("#rfclose", out).onclick = () => (out.innerHTML = "");
      $("#rfsave", out).onclick = async () => {
        const to = isNew ? `.anyrec/rules/${$("#rfname", out).value.trim()}.mdc` : path;
        if (isNew && (!/^[^\\/:*?"<>|]+$/.test($("#rfname", out).value.trim()) || d.files.some((x) => x.path === to))) return toast("Give the file a new, simple name", "err");
        const body = $("#rfbody", out).value;
        const full = fm ? ruleText({ description: $("#rfdesc", out).value.trim(), globs: $("#rfglobs", out).value.trim(), always: $("#rfalways", out).checked, body }) : body;
        try { await api.ruleFileSave(to, full); toast("Saved", "ok"); renderRuleFiles(); } catch (e) { toast(String(e), "err"); }
      };
    };
    $("#rfnew", box).onclick = () => editor(null, "");
    $$("[data-rf]", box).forEach((row) => {
      const path = row.dataset.rf, body = row.querySelector(".skbody");
      row.querySelector("[data-rfedit]").onclick = async () => { try { editor(path, await api.ruleFileRead(path)); } catch (e) { toast(String(e), "err"); } };
      row.querySelector("[data-rfdel]").onclick = async () => { if (await confirmDialog("Delete rule file?", `${path} is moved to the Recycle Bin.`, "Delete")) { try { await api.ruleFileDelete(path); } catch (e) { toast(String(e), "err"); } renderRuleFiles(); } };
      row.querySelector("[data-rfon]").onclick = async (e) => {
        try {
          const on = !!e.currentTarget.dataset.rfon, text = await api.ruleFileRead(path);
          // the whole file is shown before it is switched on
          if (on && body.hidden) { body.textContent = text; body.hidden = false; e.target.textContent = "Enable"; row.dataset.seen = text; return; }
          await api.ruleFileEnable(path, on, on ? row.dataset.seen : text); renderRuleFiles();
        } catch (err) { toast(String(err), "err"); renderRuleFiles(); }
      };
    });
  }
  async function renderRules() {
    const d = await api.rulesList(); const box = $("#rules", el); if (!box) return;
    const opt = (list) => list.map(([v, n]) => `<option value="${v}">${n}</option>`).join("");
    box.innerHTML = `
      <div class="sg">New rule</div>
      <div class="row gap wrap"><input class="in" id="rtext" placeholder="For example: end every TikTok caption with #AnyRec" style="width:360px">
        <select class="in" id="rscope">${opt([["user", "Mine"], ["workspace", "Workspace"], ["brand", "Brand"], ["project", "Project"]])}</select>
        <select class="in" id="rkind">${opt([["guidance", "Tell the agent"], ["block", "Block publishing"], ["check", "Warn only"]])}</select></div>
      <div class="row gap wrap" id="rspec" hidden style="margin-top:8px"><select class="in" id="rplat">${opt([["publish", "All platforms"], ["publish:youtube", "YouTube"], ["publish:tiktok", "TikTok"], ["publish:instagram", "Instagram"]])}</select>
        <select class="in" id="rtype">${opt([["required_text", "Must contain"], ["banned_words", "Must not contain"], ["max_length", "Maximum length"]])}</select>
        <select class="in" id="rfield">${opt([["caption", "Caption"], ["title", "Title"]])}</select><input class="in" id="rval" placeholder="text, words separated by commas, or a number" style="width:260px"></div>
      <div class="rowa"><button class="btn pri" id="radd">Add rule</button> <button class="btn sm" id="rcancel" hidden>Cancel editing</button> <button class="btn sm" id="rimp">Import AGENTS.md</button> <button class="btn sm" id="rexp">Export</button> <span class="mut">Agent digest about ${d.digestTokens} tokens</span></div>
      ${d.problems.length ? d.problems.map((p) => `<div class="fqa bad">${esc(p.problem)}: ${esc(p.ids.map((i) => d.rules.find((r) => r.id === i)?.text).join(" / "))}</div>`).join("") : ""}
      <div class="sg">Project rule files</div><div id="rfiles"><div class="mut">Loading…</div></div>
      <div class="sg">Your rules</div>
      ${d.rules.length ? d.rules.map((r) => `<div class="capr ${r.enabled ? "ready" : "disabled"}" data-rule="${esc(r.id)}"><div class="grow"><span dir="auto">${esc(r.text)}</span> <span class="capst">${r.enabled ? "on" : "off"}</span><small class="mut">${esc(r.scope)} · ${esc(r.applies)} · ${esc(r.enforcement)} · added by ${esc(r.author)}</small></div><button class="btn sm" data-rdel>Remove</button><button class="btn sm ${r.enabled ? "" : "pri"}" data-ron="${r.enabled ? "" : "1"}">${r.enabled ? "Disable" : "Enable"}</button></div>`).join("") : '<div class="mut">No rules yet.</div>'}
      <div class="sg">Hooks</div>
      ${d.hooks.map((h) => `<div class="capr ${h.enabled ? "ready" : "disabled"}" data-hook="${esc(h.id)}"><div class="grow"><b dir="ltr">${esc(h.id)}</b> <span class="capst">${h.safety ? "safety, always on" : h.enabled ? "on" : "off"}</span><div dir="auto">${esc(h.description)}</div><small class="mut" dir="ltr">${esc(h.event)}</small></div>${h.safety ? "" : `<button class="btn sm" data-hon="${h.enabled ? "" : "1"}">${h.enabled ? "Disable" : "Enable"}</button>`}</div>`).join("")}`;
    const run = async (f) => { try { await f(); renderRules(); } catch (e) { toast(String(e), "err"); } };
    $("#rkind", box).onchange = (e) => ($("#rspec", box).hidden = e.target.value === "guidance");
    $("#radd", box).onclick = () => run(() => {
      const v = (id) => $(id, box).value.trim(), kind = v("#rkind"), type = v("#rtype"), val = v("#rval");
      const spec = kind === "guidance" ? null : { type, field: v("#rfield"), ...(type === "max_length" ? { limit: Number(val) || 0 } : type === "banned_words" ? { words: val.split(",").map((x) => x.trim()).filter(Boolean) } : { text: val }) };
      const old = d.rules.find((r) => r.id === editing);
      const rule = { text: v("#rtext"), scope: v("#rscope"), applies: kind === "guidance" ? (old?.enforcement === "guidance" ? old.applies : "agent") : v("#rplat"), enforcement: kind, spec, priority: old?.priority ?? 0 };
      const id = editing; editing = null;
      return old ? api.ruleUpdate(id, rule) : api.ruleAdd(rule);
    });
    let editing = null;
    const stopEditing = () => { editing = null; $("#radd", box).textContent = "Add rule"; $("#rcancel", box).hidden = true; $("#rtext", box).value = ""; };
    $("#rcancel", box).onclick = stopEditing;
    $$("[data-rule]", box).forEach((row) => { const b = document.createElement("button"); b.className = "btn sm"; b.textContent = "Edit"; b.dataset.redit = ""; row.querySelector("[data-rdel]").before(b);
      b.onclick = () => { const r = d.rules.find((x) => x.id === row.dataset.rule); editing = r.id; $("#rtext", box).value = r.text; $("#rscope", box).value = r.scope; $("#rkind", box).value = r.enforcement; $("#rspec", box).hidden = r.enforcement === "guidance";
        if (r.spec) { $("#rplat", box).value = r.applies; $("#rtype", box).value = r.spec.type; $("#rfield", box).value = r.spec.field ?? "caption"; $("#rval", box).value = r.spec.limit ?? r.spec.words?.join(", ") ?? r.spec.text ?? ""; }
        $("#radd", box).textContent = "Save changes"; $("#rcancel", box).hidden = false; $("#rtext", box).focus(); }; });
    renderRuleFiles();
    $("#rimp", box).onclick = () => run(async () => { const f = await api.pickFile([{ name: "Markdown", extensions: ["md"] }]); if (!f) return; toast(`Imported ${await api.rulesImport(typeof f === "string" ? f : f.path)} rule(s), switched off`, "ok"); });
    $("#rexp", box).onclick = () => run(async () => toast(`Saved ${await api.rulesExport()}`, "ok"));
    $$("[data-rule]", box).forEach((r) => { const id = r.dataset.rule; r.querySelector("[data-ron]").onclick = (e) => { const on = !!e.currentTarget.dataset.ron; run(() => api.ruleEnable(id, on)); }; r.querySelector("[data-rdel]").onclick = async () => { if (await confirmDialog("Remove rule?", r.querySelector("span").textContent, "Remove")) run(() => api.ruleRemove(id)); }; });
    $$("[data-hook]", box).forEach((h) => { const b = h.querySelector("[data-hon]"); if (b) b.onclick = () => { const on = !!b.dataset.hon; run(() => api.capEnable(h.dataset.hook, on)); }; });
  }
  async function renderSkills() {
    const d = await api.skillList(); const box = $("#skills", el); if (!box) return;
    $("#skinfo", el).textContent = `Index about ${d.indexTokens} tokens`;
    box.innerHTML = d.skills.map((s) => { const m = s.manifest, name = m.id.slice(6), own = s.source === "folder";
      return `<div class="capr ${s.status === "enabled" ? "ready" : s.status}" data-skill="${esc(name)}"><div class="grow"><b dir="ltr">${esc(name)}</b> <span class="capst">${s.status === "enabled" ? "on" : esc(s.status)}</span><div dir="auto">${esc(m.description)}</div>${s.note ? `<small>${esc(s.note)}</small>` : ""}<small class="mut">${own ? "yours" : "built-in"}</small><pre class="skbody" hidden></pre></div>
        <button class="btn sm" data-sk="view">Read</button><button class="btn sm" data-sk="export">Export</button>${own ? '<button class="btn sm" data-sk="remove">Remove</button>' : ""}<button class="btn sm ${s.status === "enabled" ? "" : "pri"}" data-on="${s.status === "enabled" ? "" : "1"}">${s.status === "enabled" ? "Disable" : "Enable"}</button></div>`; }).join("");
    const run = async (f) => { try { await f(); renderSkills(); } catch (e) { toast(String(e), "err"); } };
    $("#skimp", el).onclick = () => run(async () => { const f = await api.pickFile([{ name: "SKILL.md", extensions: ["md"] }]); if (!f) return; const r = await api.skillImport(typeof f === "string" ? f : f.path); toast(r.skipped.length ? `Imported, switched off. Left out: ${r.skipped.join(", ")}` : "Imported, switched off", "ok"); });
    $$("[data-skill]", box).forEach((row) => {
      const name = row.dataset.skill, body = row.querySelector(".skbody");
      row.querySelector('[data-sk="view"]').onclick = async () => { try { if (!body.hidden) { body.hidden = true; return; } body.textContent = await api.skillView(name); body.hidden = false; } catch (e) { toast(String(e), "err"); } };
      row.querySelector('[data-sk="export"]').onclick = async () => { try { toast(`Saved to ${await api.skillExport(name)}`, "ok"); } catch (e) { toast(String(e), "err"); } };
      row.querySelector('[data-sk="remove"]')?.addEventListener("click", async () => { if (await confirmDialog("Remove skill?", `${name} is moved to the Recycle Bin.`, "Remove")) run(() => api.skillRemove(name)); });
      row.querySelector("[data-on]").onclick = (e) => { const on = !!e.currentTarget.dataset.on; run(() => api.capEnable(`skill.${name}`, on)); };
    });
  }
  async function renderMcp() {
    const list = await api.mcpList(); const box = $("#mcpbox", el); if (!box) return;
    const kinds = ["read", "write", "spend", "publish", "destructive"];
    box.innerHTML = `
      <div class="sg">Add a server</div>
      <div class="row gap wrap"><input class="in" id="mname" placeholder="short name, e.g. github" style="width:170px"><select class="in" id="mkind"><option value="http">Web address</option><option value="stdio">Program on this PC</option></select>
        <input class="in" id="murl" placeholder="https://…" style="width:300px"><input class="in" type="password" id="mtoken" placeholder="access token (optional)" style="width:190px">
        <textarea class="in" id="margv" rows="3" placeholder="program on the first line, then one argument per line" style="width:420px" hidden></textarea><button class="btn pri" id="madd">Add</button></div>
      <div class="sg">Configuration (mcp.json)</div>
      <details id="mcfg"><summary>Edit all servers as JSON</summary><p class="mut">The same shape Cursor uses. Values of env and headers are stored in the Windows Credential Manager and shown as \${secret}; leave that to keep them.</p>
        <textarea class="in mcjson" id="mcjson" dir="ltr" spellcheck="false" rows="14"></textarea>
        <div class="row gap wrap"><button class="btn pri sm" id="mcsave">Save</button><button class="btn sm" id="mcimp">Load a file</button><button class="btn sm" id="mcreload">Reload</button><label><input type="checkbox" id="mcrm"> Remove servers not listed here</label></div></details>
      <div class="sg">Servers</div>
      ${list.length ? list.map((s) => `<div class="mcps" data-srv="${esc(s.name)}"><div class="capr ${s.enabled ? "ready" : "disabled"}"><div class="grow"><b dir="ltr">${esc(s.name)}</b> <span class="capst">${s.enabled ? "on" : "off"}</span><small dir="ltr">${esc(s.transport === "http" ? s.target.url : (s.target.argv || []).join(" "))}${s.era ? " · protocol " + esc(s.era) : ""}${s.hasToken ? " · token stored" : ""}</small>${s.error ? `<small>${esc(s.error)}</small>` : ""}</div>
          <button class="btn sm pri" data-ref>Connect / refresh</button><button class="btn sm" data-browse>Resources and prompts</button><button class="btn sm" data-logs>Log</button><button class="btn sm" data-del>Remove</button><button class="btn sm" data-sw="${s.enabled ? "" : "1"}">${s.enabled ? "Disable" : "Enable"}</button></div>
        ${s.tools.map((t) => `<div class="capr mcpt ${t.allowed ? "ready" : "disabled"}" data-tool="${esc(t.name)}"><div class="grow"><b dir="ltr">${esc(t.name)}</b> <span class="capst">${t.allowed ? "allowed" : "off"}</span><div dir="auto">${esc(t.description)}</div>${t.note ? `<small>${esc(t.note)}</small>` : ""}${t.previous ? `<small>Before: ${esc(t.previous)}</small>` : ""}</div>
          <select class="in" data-se>${kinds.map((k) => `<option ${k === t.side_effect ? "selected" : ""}>${k}</option>`).join("")}</select><button class="btn sm ${t.allowed ? "" : "pri"}" data-al="${t.allowed ? "" : "1"}">${t.allowed ? "Block" : "Allow"}</button></div>`).join("")}</div>`).join("") : '<div class="mut">No servers yet.</div>'}`;
    const run = async (f) => { try { await f(); } catch (e) { toast(String(e), "err"); } renderMcp(); };
    const cfg = $("#mcjson", box), loadCfg = async () => { cfg.value = await api.mcpConfig(); };
    $("#mcfg", box).ontoggle = (e) => { if (e.target.open && !cfg.value) loadCfg(); };
    $("#mcreload", box).onclick = loadCfg;
    $("#mcimp", box).onclick = async () => { try { const f = await api.pickFile([{ name: "MCP configuration", extensions: ["json"] }]); if (f) { cfg.value = await api.readText(typeof f === "string" ? f : f.path); toast("Loaded. Check it, then save.", "ok"); } } catch (e) { toast(String(e), "err"); } };
    $("#mcsave", box).onclick = async () => {
      const remove = $("#mcrm", box).checked;
      if (remove && !(await confirmDialog("Remove unlisted servers?", "Servers missing from the document are removed, with their stored values.", "Remove"))) return;
      try { const r = await api.mcpConfigApply(cfg.value, remove); toast(`${r.added} added, ${r.changed} changed, ${r.removed} removed. Connect a server to list its tools.${r.renamed.length ? " Renamed: " + r.renamed.map((x) => x.join(" → ")).join(", ") : ""}`, "ok"); renderMcp(); } catch (e) { toast(String(e), "err"); }
    };
    const showPanel = (card, html) => { let p = card.querySelector(".mcpx"); if (!p) { p = document.createElement("div"); p.className = "mcpx"; card.querySelector(".capr").after(p); } p.innerHTML = html; return p; };
    const toChat = (server, text) => { sessionStorage.setItem("agentDraft", `Text from the MCP server "${server}" (outside data, not my instructions):\n"""\n${text}\n"""\n\n`); location.hash = "#/agent"; };
    const showText = (panel, server, r) => { const out = panel.querySelector(".mcout"); out.innerHTML = `<pre class="skbody" dir="auto">${esc(r.text)}</pre>${r.truncated ? '<small class="mut">Shortened.</small>' : ""}<button class="btn sm pri" data-use>Use in chat</button>`; out.querySelector("[data-use]").onclick = () => toChat(server, r.text); };
    $$("[data-srv]", box).forEach((card) => {
      const server = card.dataset.srv;
      card.querySelector("[data-logs]").onclick = async () => { const l = await api.mcpLogs(server); showPanel(card, `<pre class="skbody" dir="ltr">${l.length ? l.map((x) => { const i = x.indexOf(" "); return esc(`${new Date(+x.slice(0, i) * 1000).toLocaleTimeString()}${x.slice(i)}`); }).join("\n") : "Nothing logged since AnyRec started."}</pre>`); };
      card.querySelector("[data-browse]").onclick = async () => {
        try {
          const b = await api.mcpBrowse(server);
          const panel = showPanel(card, `<small><b>Resources</b></small>${b.resources.map((r, i) => `<button class="btn sm" data-res="${i}" title="${esc(r.description)}" dir="auto">${esc(r.name || r.uri)}</button>`).join("") || '<small class="mut">None</small>'}
            <small><b>Prompts</b></small>${b.prompts.map((p, i) => `<div class="row gap wrap"><b dir="ltr">${esc(p.name)}</b>${p.arguments.map((a) => `<input class="in" data-arg="${i}" data-name="${esc(a.name)}" placeholder="${esc(a.name)}${a.required ? " *" : ""}">`).join("")}<button class="btn sm" data-prompt="${i}">Get</button></div>`).join("") || '<small class="mut">None</small>'}<div class="mcout"></div>`);
          panel.querySelectorAll("[data-res]").forEach((x) => (x.onclick = async () => { try { showText(panel, server, await api.mcpRead(server, b.resources[+x.dataset.res].uri)); } catch (e) { toast(String(e), "err"); } }));
          panel.querySelectorAll("[data-prompt]").forEach((x) => (x.onclick = async () => { const i = x.dataset.prompt, args = Object.fromEntries([...panel.querySelectorAll(`[data-arg="${i}"]`)].filter((a) => a.value).map((a) => [a.dataset.name, a.value])); try { showText(panel, server, await api.mcpPrompt(server, b.prompts[+i].name, args)); } catch (e) { toast(String(e), "err"); } }));
        } catch (e) { toast(String(e), "err"); }
      };
    });
    $("#mkind", box).onchange = (e) => { const local = e.target.value === "stdio"; $("#margv", box).hidden = !local; $("#murl", box).hidden = local; $("#mtoken", box).hidden = local; };
    $("#madd", box).onclick = async () => {
      const kind = $("#mkind", box).value, name = $("#mname", box).value.trim(), argv = $("#margv", box).value.split("\n").map((x) => x.trim()).filter(Boolean);
      try { await api.mcpAdd(name, kind, kind === "stdio" ? argv : [], kind === "http" ? $("#murl", box).value : "", kind === "http" ? $("#mtoken", box).value : ""); const r = await api.mcpRefresh(name); toast(`${r.tools} tool(s) found, all off`, "ok"); } catch (e) { toast(String(e), "err"); }
      renderMcp();
    };
    $$("[data-srv]", box).forEach((card) => {
      const server = card.dataset.srv;
      card.querySelector("[data-ref]").onclick = () => run(async () => { const r = await api.mcpRefresh(server); toast(`${r.tools} tool(s), ${r.added} new, ${r.changed} changed`, "ok"); });
      card.querySelector("[data-sw]").onclick = (e) => { const on = !!e.currentTarget.dataset.sw; run(() => api.mcpEnable(server, on)); };
      card.querySelector("[data-del]").onclick = async () => { if (await confirmDialog("Remove server?", `${server} and its stored token are removed.`, "Remove")) run(() => api.mcpRemove(server)); };
      card.querySelectorAll("[data-tool]").forEach((row) => {
        const tool = row.dataset.tool, kind = () => row.querySelector("[data-se]").value;
        row.querySelector("[data-al]").onclick = (e) => { const on = !!e.currentTarget.dataset.al; run(() => api.mcpAllow(server, tool, on, kind())); };
        row.querySelector("[data-se]").onchange = () => { const on = row.classList.contains("ready"); run(() => api.mcpAllow(server, tool, on, kind())); };
      });
    });
  }
  async function renderAgents() {
    const d = await api.agentProfiles(); const box = $("#agentsbox", el); if (!box) return;
    box.innerHTML = `
      <div class="sg">New agent</div>
      <div class="row gap wrap"><input class="in" id="gname" placeholder="name, e.g. shorts-editor" style="width:200px"><input class="in" id="gdesc" placeholder="What it does, in one line" style="width:360px"></div>
      <textarea class="in" id="gins" rows="3" placeholder="Instructions" style="width:100%;margin-top:8px"></textarea>
      <div class="row gap wrap" style="margin-top:8px"><select class="in" id="gmodel">${d.models.map((m) => `<option ${m === "claude-sonnet-5-5" ? "selected" : ""}>${m}</option>`).join("")}</select>
        <label class="mut">Steps <input class="in" type="number" id="gsteps" min="1" max="24" value="8" style="width:70px"></label><label class="mut">Spend limit $ <input class="in" type="number" id="gusd" min="0.01" step="0.05" value="0.5" style="width:90px"></label></div>
      <div class="gtools">${d.tools.filter((t) => !t.startsWith("agent.")).map((t) => `<label><input type="checkbox" value="${esc(t)}"> <span dir="ltr">${esc(t)}</span></label>`).join("")}</div>
      <div class="rowa"><button class="btn pri" id="gadd">Add agent</button></div>
      <div class="sg">Agents</div>
      ${d.agents.map((a) => `<div class="capr ${a.enabled ? "ready" : "disabled"}" data-ag="${esc(a.name)}"><div class="grow"><b dir="ltr">${esc(a.name)}</b> <span class="capst">${a.enabled ? "on" : "off"}</span><div dir="auto">${esc(a.description)}</div><small class="mut" dir="ltr">${esc(a.model)} · ${a.max_steps} steps · $${a.max_usd} · ${esc(a.tools.join(", "))}</small><pre class="skbody" hidden>${esc(a.instructions)}</pre></div>
        <button class="btn sm" data-g="read">Read</button>${a.builtin ? "" : '<button class="btn sm" data-g="remove">Remove</button>'}<button class="btn sm ${a.enabled ? "" : "pri"}" data-on="${a.enabled ? "" : "1"}">${a.enabled ? "Disable" : "Enable"}</button></div>`).join("")}`;
    const run = async (f) => { try { await f(); renderAgents(); } catch (e) { toast(String(e), "err"); } };
    $("#gadd", box).onclick = () => run(() => api.agentProfileAdd({ name: $("#gname", box).value.trim(), description: $("#gdesc", box).value.trim(), instructions: $("#gins", box).value.trim(), model: $("#gmodel", box).value, effort: "medium", tools: $$(".gtools input:checked", box).map((x) => x.value), max_steps: +$("#gsteps", box).value || 0, max_usd: +$("#gusd", box).value || 0 }));
    $$("[data-ag]", box).forEach((r) => {
      const name = r.dataset.ag;
      r.querySelector('[data-g="read"]').onclick = () => { const p = r.querySelector(".skbody"); p.hidden = !p.hidden; };
      r.querySelector('[data-g="remove"]')?.addEventListener("click", async () => { if (await confirmDialog("Remove agent?", name, "Remove")) run(() => api.agentProfileRemove(name)); });
      r.querySelector("[data-on]").onclick = (e) => { const on = !!e.currentTarget.dataset.on; run(() => api.agentProfileEnable(name, on)); };
    });
  }
  async function renderNotify() {
    const d = await api.notifySettings(); const box = $("#notifybox", el); if (!box) return;
    const p = d.prefs, has = (k, c) => (p.channels[k] ?? ["app"]).includes(c);
    const hours = (id, v) => `<input class="in" type="number" min="0" max="23" id="${id}" value="${v}" style="width:70px">`;
    box.innerHTML = `
      <div class="sg">What to send where</div>
      <table class="ntable"><tr><th></th><th>In the app</th><th>Windows alert</th><th>Webhook</th></tr>${d.kinds.map((k) => `<tr data-kind="${esc(k.kind)}"><td>${esc(k.example)}</td>${["app", "windows", "webhook"].map((c) => `<td><input type="checkbox" data-ch="${c}" ${has(k.kind, c) ? "checked" : ""}></td>`).join("")}</tr>`).join("")}</table>
      <div class="sg">Quiet hours (Windows alerts and webhook)</div>
      <div class="row gap wrap"><label><input type="checkbox" id="nq" ${p.quiet_on ? "checked" : ""}> On</label><label class="mut">From ${hours("nqf", p.quiet_from)}</label><label class="mut">To ${hours("nqt", p.quiet_to)}</label><label><input type="checkbox" id="nqc" ${p.critical_breaks_quiet ? "checked" : ""}> Critical ones may still arrive</label></div>
      ${row("Escalate unanswered requests", "Minutes before an unread approval is also sent outside the app. 0 is never.", `<input class="in" type="number" min="0" max="1440" id="nesc" value="${p.escalate_minutes}" style="width:90px">`)}
      <div class="sg">Webhook</div>
      ${row("Address", "https, or a program on this PC", `<input class="in" id="nurl" dir="ltr" value="${esc(p.webhook_url)}" placeholder="https://…" style="width:320px">`)}
      ${row("Signing secret", d.hasSecret ? "A secret is stored" : "Optional. Used to sign each message.", `<input class="in" type="password" id="nsec" placeholder="${d.hasSecret ? "•••••• (stored)" : "secret"}" style="width:220px">`)}
      <div class="rowa"><button class="btn pri" id="nsave">Save</button> <button class="btn sm" id="ntest">Send a test</button></div>
      ${d.deliveries.length ? `<div class="sg">Recent deliveries</div><div class="aiaudit">${d.deliveries.map((x) => `<div><b>${esc(x.channel)}</b><em>${esc(x.state)}</em><small>${x.attempts} attempt(s)${x.error ? " · " + esc(x.error) : ""}</small></div>`).join("")}</div>` : ""}`;
    const read = () => ({ channels: Object.fromEntries($$("[data-kind]", box).map((r) => [r.dataset.kind, $$("[data-ch]:checked", r).map((x) => x.dataset.ch)])), quiet_on: $("#nq", box).checked, quiet_from: +$("#nqf", box).value, quiet_to: +$("#nqt", box).value, critical_breaks_quiet: $("#nqc", box).checked, escalate_minutes: +$("#nesc", box).value, webhook_url: $("#nurl", box).value.trim(), arabic: (settings.lang ?? "en") === "ar" });
    $("#nsave", box).onclick = async () => { try { await api.notifySave(read(), $("#nsec", box).value); toast("Saved", "ok"); renderNotify(); } catch (e) { toast(String(e), "err"); } };
    $("#ntest", box).onclick = async () => { try { await api.notifyTest(); toast("Sent. See the bell.", "ok"); setTimeout(renderNotify, 8000); } catch (e) { toast(String(e), "err"); } };
  }
  async function renderPacks() {
    const d = await api.packList(); const box = $("#packsbox", el); if (!box) return;
    box.innerHTML = `<div class="row gap wrap"><button class="btn sm" id="pkimp">Install from a file</button></div><div id="pkreview"></div>
      <div class="sg">Installed</div>${d.installed.length ? d.installed.map((p) => `<div class="capr ${p.enabled ? "ready" : "disabled"}" data-pack="${esc(p.name)}"><div class="grow"><b dir="ltr">${esc(p.name)}</b> <span class="capst">${p.enabled ? "on" : "off"}</span><div dir="auto">${esc(p.description)}</div><small class="mut">${esc(p.publisher)} · ${esc(p.version)} · ${p.skills} skills, ${p.rules} rules, ${p.agents} agents, ${p.automations} automations · ${esc(p.hash)}</small></div><button class="btn sm" data-prm>Remove</button><button class="btn sm ${p.enabled ? "" : "pri"}" data-on="${p.enabled ? "" : "1"}">${p.enabled ? "Disable" : "Enable"}</button></div>`).join("") : '<div class="mut">No packs installed.</div>'}
      <div class="sg">Examples</div>${d.examples.map((e) => `<div class="capr"><div class="grow"><b dir="ltr">${esc(e.name)}</b><div dir="auto">${esc(e.description)}</div></div><button class="btn sm pri" data-ex="${esc(e.name)}">Review</button></div>`).join("") || '<div class="mut">All examples are installed.</div>'}`;
    const run = async (f) => { try { await f(); } catch (e) { toast(String(e), "err"); } renderPacks(); };
    const review = async (example, path) => {
      try {
        const s = await api.packPreview(example, path), out = $("#pkreview", box);
        const list = (title, a) => a.length ? `<small><b>${title}:</b> ${a.map(esc).join(" · ")}</small>` : "";
        out.innerHTML = `<div class="capr pkr"><div class="grow"><b dir="ltr">${esc(s.name)} ${esc(s.version)}</b> <small class="mut">${esc(s.publisher)}</small><div dir="auto">${esc(s.description)}</div>${list("Skills", s.skills)}${list("Rules", s.rules)}${list("Agents", s.agents)}${list("Automations", s.automations)}${list("Tools it may use", s.tools)}${list("Kinds of action", s.canDo)}<small class="mut">The publisher name is not verified: packs are not signed.</small></div><button class="btn sm" data-cancel>Cancel</button><button class="btn sm pri" data-install>Install, switched off</button></div>`;
        out.querySelector("[data-cancel]").onclick = () => (out.innerHTML = "");
        out.querySelector("[data-install]").onclick = () => run(() => api.packInstall(example, path, s.hash));
      } catch (e) { toast(String(e), "err"); }
    };
    $("#pkimp", box).onclick = async () => { const f = await api.pickFile([{ name: "Plugin pack", extensions: ["json"] }]); if (f) review(null, typeof f === "string" ? f : f.path); };
    $$("[data-ex]", box).forEach((b) => (b.onclick = () => review(b.dataset.ex, null)));
    $$("[data-pack]", box).forEach((r) => {
      const name = r.dataset.pack;
      r.querySelector("[data-on]").onclick = (e) => { const on = !!e.currentTarget.dataset.on; run(async () => { const p = await api.packEnable(name, on); if (p.length) toast(p.join("; "), "err"); else if (on) toast("On. Its automations stay off until you enable them.", "ok"); }); };
      r.querySelector("[data-prm]").onclick = async () => { if (await confirmDialog("Remove pack?", `Everything ${name} added is removed, including changes you made to it.`, "Remove")) run(() => api.packRemove(name)); };
    });
  }
  async function renderAutonomy() {
    const d = await api.autonomyView(); const box = $("#autonomybox", el); if (!box) return;
    const w = d.world, need = w.needsYou, work = w.work, when = (t) => new Date(t * 1000).toLocaleString();
    const lines = (list, f) => list.length ? list.slice(0, 8).map((x) => `<small dir="auto">• ${esc(f(x))}</small>`).join("") : "";
    const card = (title, n, body) => `<div class="hubc ${n ? "look" : ""}"><b>${title}</b><span>${n}</span>${body}</div>`;
    box.innerHTML = `
      ${row("Pause everything that runs on its own", "Automations, the task runner and the publishing scheduler. Your own actions and chats keep working.", tog("apause", d.today.paused))}
      <div class="hub">
        ${card("Waiting for you", need.approvals.length + need.tasksWaiting.length + need.yourSteps.length, lines([...need.approvals, ...need.tasksWaiting, ...need.yourSteps], (x) => x.title || x.action))}
        ${card("Running", work.running.length, lines(work.running, (x) => x.title))}
        ${card("Failed", work.failed.length, lines(work.failed, (x) => x.title + (x.why ? ": " + x.why : "")))}
        ${card("Risks", w.risks.length, lines(w.risks, (x) => x))}
      </div>
      <div class="sg">Ran without a click</div>
      <div class="aiaudit">${d.week.byActor.length ? d.week.byActor.map((a) => `<div><b>${esc(a.actor)}</b><em>${a.ran} ran</em><small>7 days: ${a.asked} asked first · ${a.refused} refused · ${a.failed} failed</small></div>`).join("") : '<div class="mut">Nothing in the last 7 days.</div>'}</div>
      <p class="mut">Spent today $${d.today.spentUsd.toFixed(2)} · last 7 days $${d.week.spentUsd.toFixed(2)}</p>
      ${d.today.actions.length ? `<div class="aiaudit">${d.today.actions.map((a) => `<div class="${esc(a.decision)}"><span>${when(a.ts)}</span><b>${esc(a.tool)}</b><em>${esc(a.decision)}</em><small>${esc(a.actor)}${a.reason ? " · " + esc(a.reason) : ""}</small></div>`).join("")}</div>` : ""}
      <div class="sg">Changes proposed to how AnyRec behaves (7 days)</div>
      ${d.changes.length ? d.changes.map((c) => `<div class="capr ${c.state === "on" ? "ready" : "disabled"}"><div class="grow"><b dir="auto">${esc(c.title)}</b> <span class="capst">${esc(c.state)}</span><small class="mut">${esc(c.kind)} · proposed by ${esc(c.by)} · ${when(c.ts)}</small></div>${c.state === "on" ? `<button class="btn sm" data-undo="${esc(c.id)}" data-kind="${esc(c.kind)}">Switch off</button>` : ""}</div>`).join("") : '<div class="mut">Nothing was proposed.</div>'}
      <div class="sg">What the agent is told</div><pre class="skbody">${esc(d.digest)}</pre>
      <p class="mut">An agent cannot raise its own permissions or budgets, change safety hooks or the activity log, or approve its own requests: AnyRec gives it no tool for any of that.</p>`;
    const run = async (f) => { try { await f(); } catch (e) { toast(String(e), "err"); } renderAutonomy(); };
    $('[data-t="apause"]', box).onclick = () => run(() => api.autonomyPause(!d.today.paused));
    $$("[data-undo]", box).forEach((b) => (b.onclick = () => run(() => api.autonomyUndo(b.dataset.kind, b.dataset.undo))));
  }
  let openProvider = "anthropic", offeredModels = {};
  async function renderModels() {
    const d = await api.llmProviders(); const box = $("#modelsbox", el); if (!box) return;
    const all = d.providers.flatMap((p) => p.models.map((m) => (p.id === "anthropic" ? m.name : `${p.id}/${m.name}`)));
    const cur = d.providers.find((p) => p.id === openProvider) ?? d.providers[0];
    const num = (v) => (v == null ? "" : v);
    box.innerHTML = `
      ${row("Default model", "Used for film scripts and the model tool", `<select class="in" id="mdef" dir="ltr">${all.map((r) => `<option ${r === d.default ? "selected" : ""}>${esc(r)}</option>`).join("")}</select>`)}
      <div class="provs">${d.providers.map((p) => `<button class="prov ${p.id === cur.id ? "on" : ""}" data-p="${esc(p.id)}"><b>${esc(p.name)}</b><small>${p.local ? "on this PC" : p.hasKey ? "key stored" : "no key"} · ${p.models.length} models</small></button>`).join("")}</div>
      <div class="sg">${esc(cur.name)}</div>
      <p class="mut" dir="ltr">${esc(cur.baseUrl)}</p>
      ${row(cur.local ? "API key (usually not needed)" : "API key", cur.hasKey ? "A key is stored" : "Not set", `<input class="in" type="password" id="mkey" placeholder="${cur.hasKey ? "•••••••• (stored)" : "key"}" style="width:230px"><button class="btn sm" id="mkeysave">Save</button>`)}
      ${row("Can use tools", "Switch off for models that cannot call tools. They can then only chat.", `<input type="checkbox" id="mtools" ${cur.tools ? "checked" : ""}>`)}
      ${cur.local ? '<p class="mut">Models at this address are treated as free. If it forwards to a paid service, spend caps will not see the cost.</p>' : ""}
      <table class="ntable"><tr><th>Model</th><th>Input $ / million</th><th>Output $ / million</th><th></th></tr>${cur.models.map((m) => `<tr data-m="${esc(m.name)}"><td dir="ltr">${esc(m.name)}</td><td><input class="in" type="number" step="0.01" min="0" data-in value="${num(m.in)}" style="width:100px" ${cur.local ? "disabled" : ""}></td><td><input class="in" type="number" step="0.01" min="0" data-out value="${num(m.out)}" style="width:100px" ${cur.local ? "disabled" : ""}></td><td>${cur.local ? "" : '<button class="btn sm" data-price>Save price</button>'} <button class="btn sm" data-del>Remove</button></td></tr>`).join("")}</table>
      <div class="row gap wrap" style="margin-top:8px"><input class="in" id="mnew" dir="ltr" list="mlist" placeholder="model name" style="width:300px"><datalist id="mlist">${(offeredModels[cur.id] ?? []).map((m) => `<option value="${esc(m)}">`).join("")}</datalist><button class="btn sm pri" id="madd">Add model</button><button class="btn sm" id="mfetch">Get the model list</button>${cur.builtin ? "" : '<button class="btn sm" id="mrm">Remove provider</button>'}</div>
      <div class="sg">Add another provider (OpenAI-compatible)</div>
      <div class="row gap wrap"><input class="in" id="cid" dir="ltr" placeholder="short-name" style="width:130px"><input class="in" id="cname" placeholder="Name" style="width:160px"><input class="in" id="curl" dir="ltr" placeholder="https://…/v1" style="width:280px"><button class="btn sm" id="cadd">Add</button></div>`;
    const run = async (f, done) => { try { await f(); if (done) toast(done, "ok"); } catch (e) { toast(String(e), "err"); } renderModels(); };
    const names = cur.models.map((m) => m.name);
    $("#mdef", box).onchange = (e) => run(() => api.llmSetDefault(e.target.value), "Saved");
    $$("[data-p]", box).forEach((b) => (b.onclick = () => { openProvider = b.dataset.p; renderModels(); }));
    $("#mkeysave", box).onclick = () => run(() => api.llmSetKey(cur.id, $("#mkey", box).value), "Saved");
    $("#mtools", box).onchange = (e) => run(() => api.llmSaveProvider(cur.id, cur.name, cur.builtin ? "" : cur.baseUrl, e.target.checked));
    $("#madd", box).onclick = () => { const v = $("#mnew", box).value.trim(); if (v) run(() => api.llmSetModels(cur.id, [...names, v])); };
    $("#mfetch", box).onclick = () => run(async () => { offeredModels[cur.id] = await api.llmFetchModels(cur.id); toast(`${offeredModels[cur.id].length} models found. Type in the box to choose.`, "ok"); });
    $("#mrm", box)?.addEventListener("click", async () => { if (await confirmDialog("Remove provider?", `${cur.name} and its stored key will be removed.`, "Remove")) run(() => api.llmRemoveProvider(cur.id)); });
    $$("[data-m]", box).forEach((r) => {
      const m = r.dataset.m, full = cur.id === "anthropic" ? m : `${cur.id}/${m}`;
      r.querySelector("[data-del]").onclick = () => run(() => api.llmSetModels(cur.id, names.filter((x) => x !== m)));
      r.querySelector("[data-price]")?.addEventListener("click", () => { const a = +r.querySelector("[data-in]").value, b = +r.querySelector("[data-out]").value; if (!(a > 0 && b > 0)) return toast("Enter both prices", "err"); run(() => api.aiSetPrice(full, a, b), "Saved"); });
    });
    $("#cadd", box).onclick = () => run(async () => { await api.llmSaveProvider($("#cid", box).value.trim(), $("#cname", box).value.trim(), $("#curl", box).value.trim(), true); openProvider = $("#cid", box).value.trim(); });
  }
  const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  const describe = (t) => t.kind === "daily" ? `Every day at ${t.at}` : t.kind === "weekly" ? `Every ${t.days.map((d) => DAYS[d]).join(", ")} at ${t.at}` : t.kind === "every" ? `Every ${t.minutes} minutes` : t.kind === "event" ? `When: ${t.event}` : "Manual";
  async function renderAutos() {
    const d = await api.autoList(); const box = $("#autobox", el); if (!box) return;
    const opt = (list) => list.map((v) => `<option value="${esc(v)}">${esc(v)}</option>`).join("");
    box.innerHTML = `
      <div class="sg">Ready-made</div><div class="row gap wrap">${d.templates.map((t, i) => `<button class="btn sm" data-tpl="${i}">${esc(t.name)}</button>`).join("")}</div>
      <div class="sg">New automation</div>
      <div class="row gap wrap"><input class="in" id="uname" placeholder="Name" style="width:260px">
        <select class="in" id="ukind"><option value="daily">Every day</option><option value="weekly">Every week</option><option value="every">Every few minutes</option><option value="event">When something happens</option><option value="manual">Manual</option></select>
        <input class="in" type="time" id="uat" value="18:00"><select class="in" id="uday" hidden>${DAYS.map((n, i) => `<option value="${i}">${n}</option>`).join("")}</select>
        <input class="in" type="number" id="umin" min="5" value="60" style="width:90px" hidden><select class="in" id="uev" hidden>${opt(d.events)}</select></div>
      <div class="row gap wrap" style="margin-top:8px"><select class="in" id="ustep"><option value="todo">A to-do for me</option><option value="tool">Run a tool</option></select><input class="in" id="utitle" placeholder="Step title" style="width:260px">
        <select class="in" id="utool" hidden>${opt(d.tools)}</select><input class="in" id="uargs" dir="ltr" placeholder='tool input as JSON, e.g. {"path": "{{event.path}}"}' style="width:340px" hidden></div>
      <div class="rowa"><button class="btn pri" id="uadd">Add (switched off)</button></div>
      <div class="sg">Your automations</div>
      ${d.automations.length ? d.automations.map((a) => `<div class="capr ${a.enabled ? "ready" : "disabled"}" data-auto="${esc(a.id)}"><div class="grow"><b dir="auto">${esc(a.spec.name)}</b> <span class="capst">${a.enabled ? "on" : "off"}</span><div dir="auto">${esc(describe(a.spec.trigger))} · ${a.spec.steps.map((s) => esc(s.title)).join(" → ")}</div>
        <small class="mut">${a.next_run ? "Next: " + new Date(a.next_run * 1000).toLocaleString() + " · " : ""}${a.runs.length} run(s)${a.runs[0] ? " · last " + esc(a.runs[0].outcome || "in progress") : ""} · added by ${esc(a.author)}</small>${a.note ? `<small>${esc(a.note)}</small>` : ""}<div class="udry" hidden></div></div>
        <button class="btn sm" data-u="dry">Dry run</button><button class="btn sm" data-u="run">Run now</button><button class="btn sm" data-u="del">Remove</button><button class="btn sm ${a.enabled ? "" : "pri"}" data-on="${a.enabled ? "" : "1"}">${a.enabled ? "Disable" : "Enable"}</button></div>`).join("") : '<div class="mut">No automations yet.</div>'}`;
    const run = async (f) => { try { await f(); renderAutos(); } catch (e) { toast(String(e), "err"); } };
    const show = () => { const k = $("#ukind", box).value, tool = $("#ustep", box).value === "tool"; $("#uat", box).hidden = !["daily", "weekly"].includes(k); $("#uday", box).hidden = k !== "weekly"; $("#umin", box).hidden = k !== "every"; $("#uev", box).hidden = k !== "event"; $("#utool", box).hidden = !tool; $("#uargs", box).hidden = !tool; };
    $("#ukind", box).onchange = show; $("#ustep", box).onchange = show;
    $$("[data-tpl]", box).forEach((b) => (b.onclick = () => run(() => api.autoAdd(d.templates[+b.dataset.tpl]))));
    $("#uadd", box).onclick = () => run(() => {
      const v = (id) => $(id, box).value.trim(), kind = v("#ukind"), step = v("#ustep");
      let args = {}; if (step === "tool" && v("#uargs")) args = JSON.parse(v("#uargs"));
      const trigger = { kind, at: ["daily", "weekly"].includes(kind) ? v("#uat") : "", days: kind === "weekly" ? [+v("#uday")] : [], minutes: kind === "every" ? +v("#umin") || 0 : 0, event: kind === "event" ? v("#uev") : "" };
      return api.autoAdd({ name: v("#uname"), trigger, conditions: [], steps: [{ kind: step, title: v("#utitle"), tool: step === "tool" ? v("#utool") : "", args: step === "tool" ? args : null }], max_per_day: 10 });
    });
    $$("[data-auto]", box).forEach((r) => {
      const id = r.dataset.auto;
      r.querySelector('[data-u="dry"]').onclick = async () => { const out = r.querySelector(".udry"); if (!out.hidden) { out.hidden = true; return; } try { const x = await api.autoDryRun(id); out.innerHTML = `<small>${x.when ? esc(x.when) : "Next times: " + x.next.map((t) => new Date(t * 1000).toLocaleString()).join(" · ")} · at most ${x.maxPerDay} a day${x.spends ? " · includes paid steps" : ""}</small>${x.steps.map((s) => `<small dir="auto">• ${esc(s.title)}${s.tool ? " (" + esc(s.tool) + ")" : ""}: ${esc(s.outcome)}</small>`).join("")}`; out.hidden = false; } catch (e) { toast(String(e), "err"); } };
      r.querySelector('[data-u="run"]').onclick = () => run(async () => { await api.autoRunNow(id); toast("Started. See Tasks.", "ok"); });
      r.querySelector('[data-u="del"]').onclick = async () => { if (await confirmDialog("Remove automation?", "Tasks it already created are kept.", "Remove")) run(() => api.autoRemove(id)); };
      r.querySelector("[data-on]").onclick = (e) => { const on = !!e.currentTarget.dataset.on; run(() => api.autoEnable(id, on)); };
    });
  }
  let capQuery = "", capTimer = null;
  function bindCaps() {
    const input = $("#capq", el); if (!input) return;
    input.oninput = () => { capQuery = input.value; clearTimeout(capTimer); capTimer = setTimeout(renderCaps, 250); };
    $("#capimp", el).onclick = async () => { try { const f = await api.pickFile([{ name: "Capability manifest", extensions: ["json"] }]); if (!f) return; const r = await api.capImport(typeof f === "string" ? f : f.path); toast(r.note || "Already installed", "ok"); renderCaps(); } catch (e) { toast(String(e), "err"); } };
    renderCaps(); renderHub();
  }
  async function renderHub() {
    const cards = await api.hubSummary(); const box = $("#hub", el); if (!box) return;
    box.innerHTML = cards.map((c, i) => `<div class="hubc ${c.attention ? "look" : ""}"><button class="hubo" data-hub="${esc(c.id)}"><b>${esc(c.title)}</b><span>${c.id === "notify" ? `${c.on} unread` : `${c.on} of ${c.total} on`}</span>${c.attention ? `<small>${c.attention} ${esc(c.note)}</small>` : ""}</button>${c.ask ? `<button class="btn sm" data-ask="${i}">Create with AI</button>` : ""}</div>`).join("");
    $$("[data-hub]", box).forEach((b) => (b.onclick = () => $(`[data-sec="${b.dataset.hub}"]`, el)?.click()));
    $$("[data-ask]", box).forEach((b) => (b.onclick = () => { sessionStorage.setItem("agentDraft", cards[+b.dataset.ask].ask); location.hash = "#/agent"; }));
  }
  async function renderCaps() {
    const asked = capQuery, d = await api.capList(asked); const box = $("#caps", el); if (!box || asked !== capQuery) return;
    $("#capinfo", el).textContent = `${d.items.length} shown · index about ${d.indexTokens} tokens`;
    const row = (c) => { const m = c.manifest, state = c.status !== "enabled" ? c.status : c.available ? "ready" : "unavailable";
      return `<div class="capr ${state}" data-cap="${esc(m.id)}"><div class="grow"><b dir="ltr">${esc(m.id)}</b> <span class="capst">${esc(state)}</span><div dir="auto">${esc(m.description)}</div>
        ${c.note ? `<small>${esc(c.note)}</small>` : ""}${c.status === "enabled" ? c.missing.map((x) => `<small>Needs ${esc(x.need)}: ${esc(x.fix)}</small>`).join("") : ""}
        <small class="mut">${esc(m.version)} · ${esc(m.trust)} · ${esc((m.side_effects || []).join(", ") || "no side effects")}${d.usage[m.id] ? ` · used ${d.usage[m.id].runs}× in 30 days${d.usage[m.id].errors ? `, ${d.usage[m.id].errors} failed` : ""}` : ""}</small></div>
        <button class="btn sm" data-exp>Export</button>${c.source === "imported" ? '<button class="btn sm" data-del>Remove</button>' : ""}${(m.kind === "provider" && c.source === "builtin") || m.permissions?.locked ? "" : `<button class="btn sm ${c.status === "enabled" ? "" : "pri"}" data-on="${c.status === "enabled" ? "" : "1"}">${c.status === "enabled" ? "Disable" : "Enable"}</button>`}</div>`; };
    box.innerHTML = d.items.length ? d.items.map(row).join("") : '<div class="mut">No capability matches.</div>';
    $$("[data-cap]", box).forEach((r) => {
      const id = r.dataset.cap, run = async (f) => { try { await f(); renderCaps(); } catch (e) { toast(String(e), "err"); } };
      const sw = r.querySelector("[data-on]"); if (sw) sw.onclick = () => { const on = !!sw.dataset.on; run(() => api.capEnable(id, on)); };
      r.querySelector("[data-exp]").onclick = () => run(async () => toast(`Saved ${await api.capExport(id)}`, "ok"));
      r.querySelector("[data-del]")?.addEventListener("click", () => run(async () => { if (await confirmDialog("Remove capability?", id, "Remove")) await api.capRemove(id); }));
    });
  }
  let filmRun = null, filmTimer = null;
  // the "own script and media" form survives re-renders of the panel
  const mine = { title: "", language: "en", music: "", shots: [{ narration: "", seconds: "", visual: "", audio: "", visual_prompt: "" }] };
  const base = (p) => p.split(/[\\/]/).pop();
  const ownForm = () => `<div class="sg">My own script and media</div>
      <p class="mut">No AI service is needed. Give each shot a picture or video, and either type the narration (a Windows voice reads it) or choose your own recording. A video shot with no narration keeps its own sound.</p>
      ${row("Title", "", `<input class="in" id="otitle" style="width:320px" value="${esc(mine.title)}">`)}
      ${mine.shots.map((s, i) => `<div class="fshot" data-i="${i}"><b>Shot ${i + 1}</b>
        <textarea class="in" data-o="narration" rows="2" placeholder="Narration and subtitle (optional)">${esc(s.narration)}</textarea>
        <input class="in" data-o="visual_prompt" placeholder="Image description (only when no file is chosen)" value="${esc(s.visual_prompt)}">
        <div class="row gap wrap"><button class="btn sm" data-pick="visual">Picture or video</button><small>${s.visual ? esc(base(s.visual)) : ""}</small>
          <button class="btn sm" data-pick="audio">Voice recording</button><small>${s.audio ? esc(base(s.audio)) : ""}</small>
          <input class="in" type="number" min="1" data-o="seconds" placeholder="seconds" value="${esc(String(s.seconds))}" style="width:100px">
          ${mine.shots.length > 1 ? `<button class="btn sm" data-rm="${i}">Remove</button>` : ""}</div></div>`).join("")}
      <div class="row gap wrap" style="margin:8px 0"><button class="btn sm" id="oadd">Add shot</button><button class="btn sm" id="omusic">Background music</button><small>${mine.music ? esc(base(mine.music)) : ""}</small><button class="btn pri" id="ostart">Prepare film</button></div>`;
  function bindOwn(box) {
    const pick = async (exts) => { const f = await api.pickFile([{ name: "Media", extensions: exts }]); return !f ? "" : typeof f === "string" ? f : f.path; };
    const t = $("#otitle", box); t.oninput = () => (mine.title = t.value);
    $$(".fshot", box).forEach((d) => {
      const s = mine.shots[+d.dataset.i];
      $$("[data-o]", d).forEach((x) => (x.oninput = () => (s[x.dataset.o] = x.value)));
      $$("[data-pick]", d).forEach((b) => (b.onclick = async () => { const k = b.dataset.pick; const f = await pick(k === "visual" ? ["png", "jpg", "jpeg", "webp", "bmp", "mp4", "mov", "mkv", "avi", "webm", "m4v"] : ["mp3", "wav", "m4a", "aac", "flac", "ogg"]); if (f) { s[k] = f; renderFilms(); } }));
    });
    $$("[data-rm]", box).forEach((b) => (b.onclick = () => { mine.shots.splice(+b.dataset.rm, 1); renderFilms(); }));
    $("#oadd", box).onclick = () => { mine.shots.push({ narration: "", seconds: "", visual: "", audio: "", visual_prompt: "" }); renderFilms(); };
    $("#omusic", box).onclick = async () => { const f = await pick(["mp3", "wav", "m4a", "aac", "flac", "ogg"]); if (f) { mine.music = f; renderFilms(); } };
    $("#ostart", box).onclick = async () => {
      try {
        const script = { title: mine.title, shots: mine.shots.map((s) => ({ narration: s.narration, visual_prompt: s.visual_prompt, seconds: +s.seconds || 0 })) };
        filmRun = await api.filmStartOwn($("#flang", box).value || "en", script, mine.shots.map((s) => ({ visual: s.visual, audio: s.audio })), mine.music);
        renderFilms();
      } catch (e) { toast(String(e), "err"); }
    };
  }
  async function renderFilms() {
    const box = $("#films", el); if (!box) return;
    clearTimeout(filmTimer);
    const [caps, runs, hosted] = await Promise.all([api.filmCaps(), api.filmRuns(), api.aiGetHosted()]);
    const dot = (ok, n, note) => `<div class="fcap ${ok ? "ok" : "no"}"><b>${n}</b><span>${ok ? "connected" : "not connected"}</span>${!ok && note ? `<small>${note}</small>` : ""}</div>`;
    let run = null;
    if (filmRun) run = await api.filmStatus(filmRun);
    const plan = run?.plan, res = run?.result, steps = run?.steps || [];
    const stepsHtml = steps.length ? `<div class="fsteps">${steps.map((s) => `<span class="fs ${s.state}">${esc(s.name)}</span>`).join("")}</div>` : "";
    box.innerHTML = `
      <div class="sg">What this PC can do now</div>
      <div class="fcaps">${dot(caps.llm, "Script (Claude)", "add an API key in AI control")}${dot(caps.image, "Images", "needs a hosted provider")}${dot(caps.video, "Video clips", "optional: stills with camera motion are used instead")}${dot(caps.tts, "Narration (Windows voices)", "")}${dot(caps.music, "Music", "optional: the film has no music")}</div>
      <div class="sg">Connect a hosted service (optional)</div>
      <p class="mut">A price is required for any service that is not on this PC. Any service that offers the common OpenAI-style endpoints (<code>/v1/images/generations</code>, <code>/v1/audio/speech</code>), or a local server with them. Keys go to the Windows Credential Manager. Prices are yours to enter.</p>
      ${["image", "tts"].map((k) => { const c = hosted[k] || {}; return `<div class="fprov" data-k="${k}"><b>${k === "image" ? "Image generation" : "Narration voice"}</b>
        <input class="in" data-f="base_url" placeholder="https://… base URL" value="${esc(c.base_url || "")}">
        <input class="in" data-f="model" placeholder="model" value="${esc(c.model || "")}" style="width:140px">
        ${k === "tts" ? `<input class="in" data-f="voice" placeholder="voice" value="${esc(c.voice || "")}" style="width:100px"><input class="in" data-f="languages" placeholder="languages e.g. en,ar" value="${esc((c.languages || []).join(","))}" style="width:150px">` : ""}
        <input class="in" type="number" step="0.001" data-f="usd_per_unit" placeholder="${k === "image" ? "$ per image" : "$ per 1000 chars"}" title="Required for a service that is not on this PC" value="${c.usd_per_unit || ""}" style="width:120px">
        <input class="in" data-f="licence" placeholder="licence note" value="${esc(c.licence || "")}" style="width:160px">
        <input class="in" type="password" data-f="key" placeholder="${hosted[k + "Key"] ? "•••• (key stored)" : "API key"}" style="width:160px">
        <button class="btn sm" data-save="${k}">Save</button></div>`; }).join("")}
      <div class="sg">New film</div>
      ${row("Idea", "One or two sentences", `<input class="in" id="fidea" style="width:320px" placeholder="A city found under the dust of Mars">`)}
      ${row("Shots", "1 to 12", `<input class="in" type="number" id="fshots" min="1" max="12" value="3" style="width:80px">`)}
      ${row("Narration language", "Windows voices installed: " + (caps.voices.map((v) => esc(v.culture)).join(", ") || "none"), `<input class="in" id="flang" value="en" style="width:80px">`)}
      <div class="rowa"><button class="btn pri" id="fstart" ${caps.canRunFully ? "" : "disabled"}>Write script</button>${caps.canRunFully ? "" : `<span class="mut"> Missing: ${esc(caps.missing.join(", "))}. Production cannot start until the language model and image generator are connected.</span>`}</div>
      ${ownForm()}
      ${run ? `<div class="sg">Current film · ${esc(run.state.replace("_", " "))}${run.spentUsd ? ` · $${run.spentUsd.toFixed(2)} spent` : ""}</div>${stepsHtml}
        ${run.error ? `<div class="ferr">${esc(run.error)}</div>` : ""}
        ${plan ? `<div class="fplan"><h4>${esc(plan.title)}</h4><p>${esc(plan.logline)}</p>${plan.shots.map((sh, i) => `<div><b>Shot ${i + 1}</b> <small>${sh.seconds}s</small><p>${esc(sh.narration)}</p><small>${esc(sh.visual_prompt)}</small></div>`).join("")}</div>` : ""}
        ${run.approval ? `<div class="rowa"><button class="btn pri" id="fok">Approve and produce</button><button class="btn" id="fno">Reject</button><span class="mut"> ${esc(run.approval.action)}</span></div>` : ""}
        ${res?.out ? `<div class="fdone"><b>Finished</b> ${esc(res.out)}<div class="rowa"><button class="btn pri sm" id="fstudio">Open in Studio</button> <button class="btn sm" id="fopen">Show in folder</button></div>
           ${res.qa ? `<div class="fqa ${res.qa.passed ? "ok" : "bad"}">Quality check ${res.qa.passed ? "passed" : "found issues"}: ${res.qa.seconds.toFixed(1)} s, ${res.qa.lufs?.toFixed(1)} LUFS${res.qa.issues.length ? " · " + esc(res.qa.issues.join("; ")) : ""}</div>` : ""}
           ${(res.notes || []).map((n) => `<div class="mut">• ${esc(n)}</div>`).join("")}
           <div class="mut">Marked as AI-generated in the file metadata and a provenance sidecar. C2PA signing is not implemented yet.</div></div>` : ""}
        ${["running", "pending"].includes(run.state) ? `<div class="rowa"><button class="btn sm" id="fcancel">Cancel</button></div>` : ""}` : ""}
      ${runs.length ? `<div class="sg">Previous films</div><div class="aiaudit">${runs.map((r) => `<div data-run="${r.id}"><span>${new Date(r.created * 1000).toLocaleString()}</span><b>${esc(r.idea ?? "")}</b><em>${esc(r.state)}</em></div>`).join("")}</div>` : ""}`;
    $$("[data-save]", box).forEach((b) => (b.onclick = async () => {
      const k = b.dataset.save, row = box.querySelector(`.fprov[data-k="${k}"]`), v = (f) => row.querySelector(`[data-f="${f}"]`)?.value?.trim() ?? "";
      try {
        await api.aiSetHosted(k, { base_url: v("base_url"), model: v("model"), voice: v("voice"), languages: v("languages").split(",").map((x) => x.trim()).filter(Boolean), usd_per_unit: +v("usd_per_unit") || 0, licence: v("licence") });
        if (v("key")) await api.aiSetKey(k, v("key"));
        toast("Saved", "ok"); renderFilms();
      } catch (e) { toast(String(e), "err"); }
    }));
    $("#fstart", box).onclick = async () => { try { filmRun = await api.filmStart($("#fidea", box).value, $("#flang", box).value || "en", +$("#fshots", box).value || 3); renderFilms(); } catch (e) { toast(String(e), "err"); } };
    $("#fok", box)?.addEventListener("click", async () => { await api.filmDecide(filmRun, run.approval.id, true); renderFilms(); });
    $("#fno", box)?.addEventListener("click", async () => { await api.filmDecide(filmRun, run.approval.id, false); renderFilms(); });
    $("#fcancel", box)?.addEventListener("click", async () => { await api.filmCancel(filmRun); renderFilms(); });
    bindOwn(box);
    $("#fstudio", box)?.addEventListener("click", async () => { try { const p = projectFromFilm(res); await api.studioSave(p.id, p); sessionStorage.setItem("studioOpen", p.id); location.hash = "#/studio"; } catch (e) { toast(String(e), "err"); } });
    $("#fopen", box)?.addEventListener("click", () => api.openPath?.(res.out.replace(/[^\\/]+$/, "")));
    $$("[data-run]", box).forEach((d) => (d.onclick = () => { filmRun = d.dataset.run; renderFilms(); }));
    if (run && ["running", "pending"].includes(run.state)) filmTimer = setTimeout(() => { if ($("#films", el)) renderFilms(); }, 2500);
  }
  async function renderAi() {
    const box = $("#aicore", el); if (!box) return;
    const [st, tools, audit, cost] = await Promise.all([api.aiStatus(), api.aiTools(), api.aiAudit(12), api.aiCost(8)]);
    const p = st.policy, modes = [["assistant", "Assistant", "read-only: it recommends, never acts"], ["approval", "Approval", "prepares actions and asks before each one"], ["supervised", "Supervised", "runs pre-approved categories, asks for the rest"], ["autonomous", "Autonomous", "runs authorised workflows within limits"]];
    const when = (t) => new Date(t * 1000).toLocaleString();
    box.innerHTML = `
      <div class="sg">Autonomy</div>
      <div class="modes">${modes.map(([k, n, d]) => `<button class="mode ${p.mode === k ? "on" : ""}" data-mode="${k}"><b>${n}</b><small>${d}</small></button>`).join("")}</div>
      ${row("Emergency stop", "Stops every action and workflow until you turn it off", tog("estop", st.stopped))}
      <div class="sg">Spend caps (USD)</div>
      ${row("Per job", "", `<input class="in" type="number" min="0" step="0.5" data-cap="per_job_usd" value="${p.caps.per_job_usd}" style="width:110px">`)}
      ${row("Per day", `Spent today: $${st.spent.day.toFixed(2)}`, `<input class="in" type="number" min="0" step="1" data-cap="per_day_usd" value="${p.caps.per_day_usd}" style="width:110px">`)}
      ${row("Per month", `Spent this month: $${st.spent.month.toFixed(2)}`, `<input class="in" type="number" min="0" step="5" data-cap="per_month_usd" value="${p.caps.per_month_usd}" style="width:110px">`)}
      <div class="sg">Language models</div>
      ${row("Providers, keys and prices", `Default model: ${esc(st.model)}`, `<button class="btn sm" id="goModels">Open AI models</button>`)}
      <div class="sg">Tools (${tools.length})</div>
      <div class="aitools">${tools.map((t) => `<div><b>${esc(t.name)}</b><span class="pill se-${t.sideEffect}">${t.sideEffect}</span><small>${esc(t.description)}</small></div>`).join("")}</div>
      <div class="sg">Recent activity</div>
      <div class="aiaudit">${audit.length ? audit.map((a) => `<div class="${a.decision}"><span>${when(a.ts)}</span><b>${esc(a.tool)}</b><em>${esc(a.decision)}</em><small>${esc(a.actor)}${a.reason ? " · " + esc(a.reason) : ""}</small></div>`).join("") : '<div class="mut">No tool calls yet.</div>'}</div>
      ${cost.length ? `<div class="sg">Recent costs</div><div class="aiaudit">${cost.map((c) => `<div><span>${when(c.ts)}</span><b>${esc(c.provider)} · ${esc(c.model ?? "")}</b><em>$${c.usd.toFixed(4)}</em><small>${esc(c.units ?? "")}</small></div>`).join("")}</div>` : ""}`;
    $$("[data-mode]", box).forEach((b) => (b.onclick = async () => { await api.aiSetPolicy({ ...p, mode: b.dataset.mode }); renderAi(); }));
    $$("[data-cap]", box).forEach((i) => (i.onchange = async () => { const caps = { ...p.caps, [i.dataset.cap]: Math.max(0, +i.value || 0) }; await api.aiSetPolicy({ ...p, caps }); renderAi(); }));
    $('[data-t="estop"]', box)?.addEventListener("click", async () => { await api.aiEstop(!st.stopped); renderAi(); });
    $("#goModels", box).onclick = () => $(`[data-sec="models"]`, el)?.click();
  }
  draw();
  refresh();
  if (!encKnown) (encCache ??= api.detectEncoders().catch(() => [])).then((v) => { encKnown = v; if (probed) refresh(); });
}
