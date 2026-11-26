// Bridge to the Rust backend (Tauri commands) plus persisted settings shared by every window.
const T = () => window.__TAURI__;
const inv = (cmd, args) => T().core.invoke(cmd, args);

export const native = () => !!T()?.core;

import * as PF from "./profiles.js";
const { ensureProfiles } = PF;
export const CAMERA_DEFAULTS = { shape: "circle", size: 260, corner: "br", margin: 28, borderColor: "#ffffff", borderWidth: 5, shadow: true, mirror: true, brightness: 100, contrast: 100, deviceId: null, res: 720 };

const DEFAULTS = {
  // capture
  mode: "screen", monitor: 0, region: null, windowId: null, windowTitle: "",
  mic: true, system: true, cam: false, cursor: false, ripple: false,
  // video
  quality: "balanced", fps: 30, scaleH: 1080, encoder: "auto", capture: "auto", bitrateKbps: 0, gopSec: 0, nameTemplate: "Recording {date} {time}", afterStop: "edit", diskWarn: true, limiter: false, micDelay: 0, sysDelay: 0,
  // audio
  micDevice: null, micGain: 100, sysGain: 100, sysDevice: null, noise: true,
  // live effects + overlays
  fx: { focus: "off", zoom: "off", zoomLevel: 1.8, radius: 230, dim: 62 }, keys: { on: false, pos: "bc", size: 28 }, overlays: [],
  // cursor
  cursorSize: 100, cursorColor: "#ffd600",
  // behaviour
  countdown: 3, autoStopMin: 0, preset: "tutorial",
  camera: { ...CAMERA_DEFAULTS },
  // scenes: one-key layouts while recording (Alt+1..4)
  scenes: [
    { name: "Screen only", cam: false, focus: "off", zoom: "off" },
    { name: "Screen + camera", cam: true, camera: { corner: "br", size: 260, shape: "circle" } },
    { name: "Camera big", cam: true, camera: { corner: "br", size: 520, shape: "rounded" } },
    { name: "Focus on cursor", cam: true, focus: "dim", camera: { corner: "br", size: 260, shape: "circle" } },
  ],
  // library
  view: "grid", sort: "newest", favs: [], customPresets: [],
  // profiles, first-run state, language
  liveKit: "gameplay", liveSlots: null, liveCounters: { kills: 0, deaths: 0, combo: 0, score: 0 },
  profiles: [], activeProfile: "", setupDone: false, toured: false, lang: "en",
};
export const settings = structuredClone(DEFAULTS);
try { window.__anyrec = { settings, PF }; } catch { /* no window */ }

let saveTimer;
// Pass key names to save only those (windows must not overwrite each other's keys with stale copies).
const dirty = new Set();
export function saveSettings(...keys) {
  if (keys.includes("brand") && !keys.includes("profiles")) keys.push("profiles", "activeProfile");
  keys.length ? keys.forEach((k) => dirty.add(k)) : dirty.add("*");
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    if (!native()) return;
    const out = dirty.has("*") ? settings : Object.fromEntries([...dirty].map((k) => [k, settings[k]]));
    dirty.clear();
    inv("save_settings", { settings: out }).catch(() => {});
  }, 250);
}

export async function init() {
  if (!native()) return;
  try {
    const saved = (await inv("load_settings")) ?? {};
    Object.assign(settings, saved);
    settings.camera = { ...CAMERA_DEFAULTS, ...(saved.camera ?? {}) };
    settings.fx = { ...DEFAULTS.fx, ...(saved.fx ?? {}) };
    settings.keys = { ...DEFAULTS.keys, ...(saved.keys ?? {}) };
    if (!Array.isArray(settings.overlays)) settings.overlays = [];
  } catch { /* first run */ }
  ensureProfiles(settings);
}

export const api = {
  settings,
  list: () => inv("list_media"),
  async get(id) { return (await this.list()).find((m) => m.id === id); },
  rename: (id, name) => inv("rename_media", { id, name }),
  remove: (ids) => inv("delete_media", { ids }),
  reveal: (id) => inv("reveal_media", { id }),
  openFolder: () => inv("open_recordings_folder"),
  savePng: (id, dataUrl, asCopy, name) => inv("save_png", { id, dataUrl, asCopy, name: name ?? "Annotated" }),
  probe: (id) => inv("probe_media", { id }),
  filmstrip: (id, count) => inv("filmstrip", { id, count }),
  waveform: (id) => inv("waveform", { id }),
  exportVideo: (id, opts) => inv("export_video", { id, opts }),
  monitors: () => inv("list_monitors"),
  windows: () => inv("list_windows"),
  audioInputs: () => inv("list_audio_inputs"),
  preview: (opts) => inv("capture_preview", { opts }),
  screenshot: (opts) => inv("take_screenshot", { opts }),
  syncOpts: (opts) => inv("sync_opts", { opts }).catch(() => {}),
  start: (opts) => inv("start_recording", { opts }),
  stop: () => inv("stop_recording"),
  discard: () => inv("discard_recording"),
  status: () => inv("rec_status"),
  setPaused: (paused) => inv("set_paused", { paused }),
  setMuted: (muted) => inv("set_mic_muted", { muted }),
  showMain: () => inv("show_main_window"),
  // windows
  openDock: () => inv("open_dock"),
  closeRecorder: () => inv("close_recorder"),
  dockResize: (w, h) => inv("dock_resize", { w, h }),
  setPin: (pinned) => inv("set_pin", { pinned }),
  openOverlay: (monitor) => inv("open_overlay", { monitor }),
  closeOverlay: () => inv("close_overlay"),
  overlayPassthrough: (on) => inv("overlay_passthrough", { on }),
  layerInfo: () => inv("layer_info"),
  openDraw: (monitor) => inv("open_draw", { monitor }),
  closeDraw: () => inv("close_draw"),
  camOpen: (geo) => inv("cam_open", { geo }),
  camClose: () => inv("cam_close"),
  camSetStyle: (style) => inv("cam_set_style", { style }),
  camGetStyle: () => inv("cam_get_style"),
  audioOutputs: () => inv("list_audio_outputs"),
  openPath: (path) => inv("open_path", { path }),
  aiStatus: () => inv("ai_status"),
  aiSetHosted: (kind, config) => inv("ai_set_hosted", { kind, config }),
  aiGetHosted: () => inv("ai_get_hosted"),
  socialList: () => inv("social_list"),
  socialSchedule: (a) => inv("social_schedule", a),
  socialCancel: (id) => inv("social_cancel", { id }),
  socialApprove: (id, ok) => inv("social_approve", { id, ok }),
  socialSetLimit: (platform, perDay) => inv("social_set_limit", { platform, perDay }),
  socialMetrics: (id) => inv("social_metrics", { id }),
  notifyList: () => inv("notify_list"),
  notifyRead: (id) => inv("notify_read", { id }),
  notifySettings: () => inv("notify_settings"),
  notifySave: (prefs, secret) => inv("notify_save", { prefs, secret }),
  notifyTest: () => inv("notify_test"),
  autonomyView: () => inv("autonomy_view"),
  autonomyPause: (on) => inv("autonomy_pause", { on }),
  autonomyUndo: (kind, id) => inv("autonomy_undo", { kind, id }),
  packList: () => inv("pack_list"),
  packPreview: (example, path) => inv("pack_preview", { example, path }),
  packInstall: (example, path, hash) => inv("pack_install", { example, path, hash }),
  packEnable: (name, on) => inv("pack_enable", { name, on }),
  packRemove: (name) => inv("pack_remove", { name }),
  hubSummary: () => inv("hub_summary"),
  autoList: () => inv("auto_list"),
  autoAdd: (spec) => inv("auto_add", { spec }),
  autoEnable: (id, on) => inv("auto_enable", { id, on }),
  autoRemove: (id) => inv("auto_remove", { id }),
  autoDryRun: (id) => inv("auto_dry_run", { id }),
  autoRunNow: (id) => inv("auto_run_now", { id }),
  mcpConfig: () => inv("mcp_config"),
  mcpConfigApply: (text, removeMissing) => inv("mcp_config_apply", { text, removeMissing }),
  mcpBrowse: (name) => inv("mcp_browse", { name }),
  mcpRead: (name, uri) => inv("mcp_read", { name, uri }),
  mcpPrompt: (name, prompt, args) => inv("mcp_prompt", { name, prompt, args }),
  mcpLogs: (name) => inv("mcp_logs", { name }),
  mcpList: () => inv("mcp_list"),
  mcpAdd: (name, transport, argv, url, token) => inv("mcp_add", { name, transport, argv, url, token }),
  mcpRefresh: (name) => inv("mcp_refresh", { name }),
  mcpAllow: (server, tool, allowed, sideEffect) => inv("mcp_allow", { server, tool, allowed, sideEffect }),
  mcpEnable: (name, on) => inv("mcp_enable", { name, on }),
  mcpRemove: (name) => inv("mcp_remove", { name }),
  skillList: () => inv("skill_list"),
  skillView: (name) => inv("skill_view", { name }),
  skillImport: (path) => inv("skill_import", { path }),
  skillExport: (name) => inv("skill_export", { name }),
  skillRemove: (name) => inv("skill_remove", { name }),
  rulesList: () => inv("rules_list"),
  ruleAdd: (rule) => inv("rule_add", { rule }),
  ruleEnable: (id, on) => inv("rule_enable", { id, on }),
  ruleRemove: (id) => inv("rule_remove", { id }),
  ruleUpdate: (id, rule) => inv("rule_update", { id, rule }),
  ruleFiles: () => inv("rulefiles_list"),
  ruleFileRead: (path) => inv("rulefile_read", { path }),
  ruleFileSave: (path, text) => inv("rulefile_save", { path, text }),
  ruleFileEnable: (path, on, text) => inv("rulefile_enable", { path, on, text }),
  ruleFileDelete: (path) => inv("rulefile_delete", { path }),
  rulesImport: (path) => inv("rules_import", { path }),
  rulesExport: () => inv("rules_export"),
  setPlugin: (name, on) => inv("set_plugin", { name, on }),
  taskList: () => inv("task_list"),
  taskHistory: (id) => inv("task_history", { id }),
  taskCreate: (title, steps) => inv("task_create", { title, steps }),
  taskCheck: (id, ok, waive, note) => inv("task_check", { id, ok, waive, note }),
  taskControl: (id, action) => inv("task_control", { id, action }),
  taskDecide: (id, ok) => inv("task_decide", { id, ok }),
  capList: (query) => inv("cap_list", { query }),
  capEnable: (id, on) => inv("cap_enable", { id, on }),
  capImport: (path) => inv("cap_import", { path }),
  capRemove: (id) => inv("cap_remove", { id }),
  capExport: (id) => inv("cap_export", { id }),
  llmProviders: () => inv("llm_providers"),
  llmSaveProvider: (id, name, baseUrl, tools) => inv("llm_save_provider", { id, name, baseUrl, tools }),
  llmRemoveProvider: (id) => inv("llm_remove_provider", { id }),
  llmSetKey: (id, value) => inv("llm_set_key", { id, value }),
  llmFetchModels: (id) => inv("llm_fetch_models", { id }),
  llmSetModels: (id, models) => inv("llm_set_models", { id, models }),
  llmSetDefault: (model) => inv("llm_set_default", { model }),
  pickFolder: () => T().dialog.open({ directory: true }),
  workspaceFiles: () => inv("workspace_files"),
  workspaceReadFile: (path) => inv("workspace_read_file", { path }),
  workspaceSave: (path, text, seen) => inv("workspace_save_file", { path, text, seen }),
  agentRewind: (id) => inv("agent_rewind", { id }),
  workspaceView: () => inv("workspace_view"),
  workspaceOpen: (path) => inv("workspace_open", { path }),
  workspaceDecide: (id, action) => inv("workspace_decide", { id, action }),
  agentInfo: () => inv("agent_info"),
  agentSessions: () => inv("agent_sessions"),
  agentGet: (id) => inv("agent_get", { id }),
  agentDelete: (id) => inv("agent_delete", { id }),
  agentStop: (id) => inv("agent_stop", { id }),
  agentSend: (id, text, files, model, effort, agent) => inv("agent_send", { id, text, files, model, effort, agent }),
  agentProfiles: () => inv("agent_profiles"),
  agentProfileAdd: (profile) => inv("agent_profile_add", { profile }),
  agentProfileEnable: (name, on) => inv("agent_profile_enable", { name, on }),
  agentProfileRemove: (name) => inv("agent_profile_remove", { name }),
  filmCaps: () => inv("film_capabilities"),
  filmStart: (idea, language, shots) => inv("film_start", { idea, language, shots }),
  filmStartOwn: (language, script, media, music) => inv("film_start", { idea: "", language, script, media, music }),
  filmStatus: (runId) => inv("film_status", { runId }),
  filmRuns: () => inv("film_runs"),
  filmDecide: (runId, approvalId, ok) => inv("film_decide", { runId, approvalId, ok }),
  filmCancel: (runId) => inv("film_cancel", { runId }),
  aiTools: () => inv("ai_tools"),
  aiCall: (name, args, approvalId) => inv("ai_call", { name, args, approvalId }),
  aiApprove: (id, ok) => inv("ai_approve", { id, ok }),
  aiSetPolicy: (policy) => inv("ai_set_policy", { policy }),
  aiAudit: (limit = 30) => inv("ai_audit", { limit }),
  aiCost: (limit = 20) => inv("ai_cost", { limit }),
  aiEstop: (on) => inv("ai_estop", { on }),
  aiSetKey: (name, value) => inv("ai_set_key", { name, value }),
  aiSetPrice: (model, inputPerMtok, outputPerMtok) => inv("ai_set_price", { model, inputPerMtok, outputPerMtok }),
  perfLive: () => inv("perf_live"),
  readPerf: (id) => inv("read_perf", { id }),
  appInfo: () => inv("app_info"),
  setAutostart: (on) => inv("set_autostart", { on }),
  launchUninstaller: () => inv("launch_uninstaller"),
  clearAppData: (what) => inv("clear_app_data", { what }),
  fxTrigger: (kind, dur) => inv("fx_trigger", { kind, dur }),
  addMarker: (label, show) => inv("add_marker", { label, show }),
  readNotes: (id) => inv("read_notes", { id }),
  readCursor: (id) => inv("read_cursor", { id }),
  diskFree: () => inv("disk_free"),
  whisperStatus: () => inv("whisper_status"),
  transcribe: (path, start, dur) => inv("transcribe", { path, start, dur }),
  writeText: (name, content) => inv("write_text", { name, content }),
  readText: (path) => inv("read_text", { path }),
  openUrl: (url) => inv("open_url", { url }),
  listRecoverable: () => inv("list_recoverable"),
  recover: (path, discard = false) => inv("recover_recording", { path, discard }),
  listPlugins: () => inv("list_plugins"),
  openPluginsFolder: () => inv("open_plugins_folder"),
  setFx: (cfg) => inv("set_fx", { cfg }),
  getFx: () => inv("get_fx"),
  setKeys: (on) => inv("set_keys", { on }),
  openFx: (monitor, rect) => inv("open_fx", { monitor, rect }),
  closeFx: () => inv("close_fx"),
  importAsset: (path) => inv("import_asset", { path }),
  pickFile: (filters, multiple = false) => T().dialog.open({ multiple, filters }),
  studioImport: (paths) => inv("studio_import", { paths }),
  studioSave: (id, project) => inv("studio_save", { id, project }),
  studioLoad: (id) => inv("studio_load", { id }),
  studioList: () => inv("studio_list"),
  studioDelete: (id) => inv("studio_delete", { id }),
  studioRender: (project, opts) => inv("studio_render", { project, opts }),
  stripPath: (path, count) => inv("strip_path", { path, count }),
  wavePath: (path, color) => inv("wave_path", { path, color }),
  probePath: (path) => inv("probe_path", { path }),
  detectSilence: (path, noiseDb = -35, minDur = 0.6) => inv("detect_silence", { path, noiseDb, minDur }),
  detectEncoders: () => inv("detect_encoders"),
  src: (m) => (m?.path ? T().core.convertFileSrc(m.path) : null),
  srcPath: (p) => T().core.convertFileSrc(p),
  on: (event, cb) => T().event.listen(event, (e) => cb(e.payload)),
  emit: (event, payload) => T().event.emit(event, payload),
};

/** Capture options sent to the backend from the saved settings. */
export function captureOpts(extra = {}) {
  const s = settings;
  return {
    mode: s.mode, monitor: s.monitor, region: s.mode === "region" ? s.region : null, windowId: s.windowId,
    mic: s.mic, system: s.system, cursor: s.cursor, cam: s.cam, quality: s.quality, fps: s.fps, scaleH: s.scaleH,
    micDevice: s.micDevice, micGain: s.micGain, sysGain: s.sysGain, sysDevice: s.sysDevice, noise: s.noise,
    cursorSize: s.cursorSize, cursorColor: s.cursorColor, ripple: s.ripple, encoder: s.encoder, capture: s.capture ?? "auto", bitrateKbps: s.bitrateKbps, gopSec: s.gopSec, nameTemplate: s.nameTemplate, presetName: s.preset, micDelayMs: s.micDelay, sysDelayMs: s.sysDelay, limiter: s.limiter, ...extra,
  };
}
