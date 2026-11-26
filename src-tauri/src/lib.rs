mod ai;
mod safety;
mod ai_capabilities;
mod ai_rules;
mod ai_mcp;
mod ai_automation;
mod ai_notify;
mod ai_tasks;
mod ai_tools;
mod dxgi;
mod fx;
mod keys;
mod media;
mod perf;
mod rec;
mod studio;
mod util;

use base64::{engine::general_purpose::STANDARD, Engine};
use rec::{Opts, Recorder};
use serde::{Deserialize, Serialize};
use std::{io::Cursor, sync::atomic::Ordering, sync::Mutex};
use tauri::{ipc::InvokeBody, AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use util::*;
use xcap::Window;

#[derive(Default)]
struct AppState {
    rec: Mutex<Option<Recorder>>,
    /// Capture options last chosen in the dock, used by global hotkeys.
    opts: Mutex<Opts>,
    /// Which monitor the overlay / draw layer currently covers.
    layer_monitor: Mutex<usize>,
    cam_style: Mutex<serde_json::Value>,
    /// Live effects (focus / zoom), shared with the recording thread.
    fx: std::sync::Arc<Mutex<fx::FxCfg>>,
    fx_rect: Mutex<Option<serde_json::Value>>,
    /// Timestamped notes added while recording (saved next to the video as a .notes.json sidecar).
    markers: Mutex<Vec<serde_json::Value>>,
    step: std::sync::atomic::AtomicU32,
}

// ------------------------------------------------------------ windows
#[derive(Serialize, Clone)]
struct MonitorInfo {
    index: usize,
    name: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f32,
    primary: bool,
}

fn monitor_infos() -> Result<Vec<MonitorInfo>, String> {
    Ok(rec::monitors()?
        .iter()
        .enumerate()
        .map(|(i, m)| MonitorInfo {
            index: i,
            name: m.name().unwrap_or_default(),
            x: m.x().unwrap_or(0),
            y: m.y().unwrap_or(0),
            width: m.width().unwrap_or(0),
            height: m.height().unwrap_or(0),
            scale: m.scale_factor().unwrap_or(1.0),
            primary: m.is_primary().unwrap_or(false),
        })
        .collect())
}

fn dock_pos_file() -> std::path::PathBuf {
    data_dir().join("dock.json")
}

fn builder<'a>(app: &'a AppHandle, label: &str, url: &str, w: f64, h: f64) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .inner_size(w, h)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .shadow(false)
}

fn raise_dock(app: &AppHandle) {
    if let Some(d) = app.get_webview_window("dock") {
        let _ = d.set_always_on_top(false);
        let _ = d.set_always_on_top(true);
    }
}

#[tauri::command]
async fn open_dock(app: AppHandle) -> Result<(), String> {
    if let Some(d) = app.get_webview_window("dock") {
        let _ = d.show();
        let _ = d.set_focus();
        return Ok(());
    }
    let mons = monitor_infos()?;
    let m = mons.first().ok_or("no monitor")?.clone();
    let w = builder(&app, "dock", "dock.html", 860.0, 84.0)
        .title("AnyRec Recorder")
        .always_on_top(true)
        .transparent(true)
        .content_protected(true) // never part of the recording
        .build()
        .map_err(es)?;
    let saved: Option<(i32, i32)> = std::fs::read_to_string(dock_pos_file()).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).and_then(|v| Some((v["x"].as_i64()? as i32, v["y"].as_i64()? as i32)));
    let (x, y) = match saved {
        Some((x, y)) if x > m.x - 600 && y >= m.y - 20 && x < m.x + m.width as i32 && y < m.y + m.height as i32 => (x, y),
        _ => (m.x + ((m.width as f32 - 860.0 * m.scale) / 2.0) as i32, m.y + (24.0 * m.scale) as i32),
    };
    let _ = w.set_position(PhysicalPosition::new(x, y));
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.minimize();
    }
    Ok(())
}

#[tauri::command]
fn dock_resize(app: AppHandle, w: f64, h: f64) {
    if let Some(d) = app.get_webview_window("dock") {
        let _ = d.set_size(LogicalSize::new(w, h));
    }
}

#[tauri::command]
fn set_pin(app: AppHandle, pinned: bool) {
    if let Some(d) = app.get_webview_window("dock") {
        let _ = d.set_always_on_top(pinned);
    }
}

fn cover_monitor(app: &AppHandle, label: &str, url: &str, monitor: usize, protect: bool) -> Result<(), String> {
    let mons = monitor_infos()?;
    let m = mons.get(monitor.min(mons.len().saturating_sub(1))).ok_or("no monitor")?.clone();
    *app.state::<AppState>().layer_monitor.lock().unwrap() = m.index;
    let win = match app.get_webview_window(label) {
        Some(w) => w,
        None => builder(app, label, url, 400.0, 300.0).title("AnyRec").always_on_top(true).transparent(true).content_protected(protect).focused(true).build().map_err(es)?,
    };
    let _ = win.set_position(PhysicalPosition::new(m.x, m.y));
    let _ = win.set_size(PhysicalSize::new(m.width, m.height));
    let _ = win.show();
    raise_dock(app);
    Ok(())
}

#[tauri::command]
fn layer_info(state: State<AppState>) -> Result<MonitorInfo, String> {
    let i = *state.layer_monitor.lock().unwrap();
    monitor_infos()?.into_iter().nth(i).ok_or("no monitor".into())
}

#[tauri::command]
async fn open_overlay(app: AppHandle, monitor: usize) -> Result<(), String> {
    cover_monitor(&app, "overlay", "overlay.html", monitor, true) // protected: never captured
}

#[tauri::command]
fn close_overlay(app: AppHandle) {
    if let Some(w) = app.get_webview_window("overlay") {
        let _ = w.destroy();
    }
}

#[tauri::command]
fn overlay_passthrough(app: AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("overlay") {
        let _ = w.set_ignore_cursor_events(on);
    }
}

#[tauri::command]
async fn open_draw(app: AppHandle, monitor: usize) -> Result<(), String> {
    cover_monitor(&app, "draw", "draw.html", monitor, false) // not protected: drawings must be recorded
}

#[tauri::command]
fn close_draw(app: AppHandle) {
    if let Some(w) = app.get_webview_window("draw") {
        let _ = w.destroy();
    }
}

#[derive(Deserialize)]
struct Geo {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

/// Camera card: a borderless always-on-top window that is part of the screen, so it is recorded.
#[tauri::command]
async fn cam_open(app: AppHandle, geo: Geo) -> Result<(), String> {
    let win = match app.get_webview_window("cam") {
        Some(w) => w,
        None => builder(&app, "cam", "cam.html", 220.0, 220.0).title("AnyRec Camera").always_on_top(true).transparent(true).focused(false).build().map_err(es)?,
    };
    let _ = win.set_size(PhysicalSize::new(geo.w, geo.h));
    let _ = win.set_position(PhysicalPosition::new(geo.x, geo.y));
    let _ = win.show();
    raise_dock(&app);
    Ok(())
}

#[tauri::command]
fn cam_close(app: AppHandle) {
    if let Some(w) = app.get_webview_window("cam") {
        let _ = w.destroy();
    }
}

#[tauri::command]
fn cam_set_style(app: AppHandle, state: State<AppState>, style: serde_json::Value) {
    *state.cam_style.lock().unwrap() = style.clone();
    let _ = app.emit("cam-style", style);
}

#[tauri::command]
fn cam_get_style(state: State<AppState>) -> serde_json::Value {
    state.cam_style.lock().unwrap().clone()
}

fn close_layers(app: &AppHandle) {
    keys::set_enabled(app, false);
    for label in ["dock", "overlay", "draw", "cam", "fx"] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.destroy();
        }
    }
}

#[tauri::command]
fn close_recorder(app: AppHandle) {
    close_layers(&app);
    show_main(&app);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

async fn finish(app: &AppHandle) -> Result<String, String> {
    let rec = app.state::<AppState>().rec.lock().unwrap().take().ok_or("Not recording")?;
    close_layers(app);
    show_main(app);
    let clog = rec.cursor_log.clone();
    let perf = rec.perf.clone();
    let secs = rec.active_ms.load(Ordering::Relaxed) as f64 / 1000.0;
    let res = tauri::async_runtime::spawn_blocking(move || rec.finish()).await.map_err(es)?;
    match &res {
        Ok(id) => {
            let notes = app.state::<AppState>().markers.lock().unwrap().clone();
            if !notes.is_empty() {
                let stem = std::path::Path::new(id).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let _ = std::fs::write(media_dir().join(format!("{stem}.notes.json")), serde_json::to_string_pretty(&notes).unwrap_or_default());
            }
            let log = clog.lock().map(|l| l.clone()).unwrap_or_default();
            if !log.is_empty() {
                let stem = std::path::Path::new(id).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let _ = std::fs::write(media_dir().join(format!("{stem}.cursor.json")), serde_json::to_string(&log).unwrap_or_default());
            }
            {
                let stem = std::path::Path::new(id).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let info = perf.info.lock().unwrap().clone();
                let j = perf.to_json(info["fps"].as_u64().unwrap_or(30), info["w"].as_u64().unwrap_or(0) as u32, info["h"].as_u64().unwrap_or(0) as u32, secs);
                let _ = std::fs::write(media_dir().join(format!("{stem}.perf.json")), serde_json::to_string(&j).unwrap_or_default());
            }
            let _ = app.emit("recording-finished", id);
        }
        Err(e) => {
            let _ = app.emit("recording-failed", e);
        }
    }
    res
}

// ------------------------------------------------------------ commands: capture
#[tauri::command]
fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    monitor_infos()
}

#[derive(Serialize)]
struct WindowInfo {
    id: u32,
    title: String,
    app: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    z: i32,
}

/// Real Z-order of top-level windows (0 = front-most), straight from Windows.
fn z_ranks() -> std::collections::HashMap<u32, i32> {
    use windows::Win32::UI::WindowsAndMessaging::{GetTopWindow, GetWindow, GW_HWNDNEXT};
    let mut map = std::collections::HashMap::new();
    unsafe {
        let mut cur = GetTopWindow(None).ok();
        let mut i = 0;
        while let Some(h) = cur {
            map.insert(h.0 as usize as u32, i);
            i += 1;
            cur = GetWindow(h, GW_HWNDNEXT).ok();
        }
    }
    map
}

/// True for windows Windows keeps alive but does not show (suspended UWP apps, other virtual desktops).
fn is_cloaked(id: u32) -> bool {
    use windows::Win32::{Foundation::HWND, Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED}};
    let mut v: u32 = 0;
    unsafe { DwmGetWindowAttribute(HWND(id as usize as *mut _), DWMWA_CLOAKED, &mut v as *mut u32 as *mut _, 4).is_ok() && v != 0 }
}

/// Visible top-level windows, front-most first (used for hover-to-select).
#[tauri::command]
fn list_windows() -> Result<Vec<WindowInfo>, String> {
    let me = std::process::id();
    let ranks = z_ranks();
    let mut out: Vec<WindowInfo> = Window::all()
        .map_err(es)?
        .into_iter()
        .filter_map(|w| {
            let (title, width, height) = (w.title().ok()?, w.width().ok()?, w.height().ok()?);
            if title.trim().is_empty() || w.is_minimized().unwrap_or(false) || width < 120 || height < 80 || w.pid().ok() == Some(me) {
                return None;
            }
            let id = w.id().ok()?;
            if is_cloaked(id) {
                return None;
            }
            Some(WindowInfo { id, title, app: w.app_name().unwrap_or_default(), x: w.x().ok()?, y: w.y().ok()?, width, height, z: ranks.get(&id).copied().unwrap_or(i32::MAX) })
        })
        .collect();
    out.sort_by(|a, b| a.z.cmp(&b.z));
    Ok(out)
}

#[tauri::command(async)] // off the main thread: this takes a moment
fn list_audio_inputs() -> Vec<String> {
    rec::input_device_names()
}

#[tauri::command(async)] // off the main thread: this takes a moment
fn list_audio_outputs() -> Vec<String> {
    rec::output_device_names()
}

// ------------------------------------------------------------ live effects, keystrokes, overlay layer
#[tauri::command]
fn set_fx(app: AppHandle, state: State<AppState>, cfg: fx::FxCfg) {
    *state.fx.lock().unwrap() = cfg.clone();
    let _ = app.emit("fx-changed", cfg);
}

#[tauri::command]
fn get_fx(state: State<AppState>) -> fx::FxCfg {
    state.fx.lock().unwrap().clone()
}

#[tauri::command]
fn set_keys(app: AppHandle, on: bool) {
    keys::set_enabled(&app, on);
}

#[tauri::command]
async fn open_fx(app: AppHandle, state: State<'_, AppState>, monitor: usize, rect: serde_json::Value) -> Result<(), String> {
    *state.fx_rect.lock().unwrap() = Some(rect);
    cover_monitor(&app, "fx", "fx.html", monitor, false)?; // not protected: overlays must be recorded
    if let Some(w) = app.get_webview_window("fx") {
        let _ = w.set_ignore_cursor_events(true);
    }
    Ok(())
}

#[tauri::command]
fn close_fx(app: AppHandle) {
    if let Some(w) = app.get_webview_window("fx") {
        let _ = w.destroy();
    }
}

#[tauri::command]
fn fx_get_rect(state: State<AppState>) -> Option<serde_json::Value> {
    state.fx_rect.lock().unwrap().clone()
}

/// Copy a logo / sticker / sound into AnyRec's asset folder so overlays can use it.
#[tauri::command]
fn import_asset(path: String) -> Result<String, String> {
    let list = studio::import(&[path], "assets")?;
    list.into_iter().next().map(|i| i.path).ok_or("Unsupported file type".into())
}

// ------------------------------------------------------------ studio
#[tauri::command]
async fn studio_import(paths: Vec<String>) -> Result<Vec<studio::Imported>, String> {
    tauri::async_runtime::spawn_blocking(move || studio::import(&paths, "studio-media")).await.map_err(es)?
}

#[tauri::command]
fn studio_save(id: String, project: serde_json::Value) -> Result<(), String> {
    studio::save_project(&id, &project)
}

#[tauri::command]
fn studio_load(id: String) -> Result<serde_json::Value, String> {
    studio::load_project(&id)
}

#[tauri::command]
fn studio_list() -> Vec<serde_json::Value> {
    studio::list_projects()
}

#[tauri::command]
fn studio_delete(id: String) {
    studio::delete_project(&id)
}

#[tauri::command]
async fn studio_render(app: AppHandle, project: studio::Project, opts: studio::RenderOpts) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || studio::render(&app, project, opts)).await.map_err(es)?
}

#[tauri::command]
async fn detect_silence(path: String, noise_db: f64, min_dur: f64) -> Result<Vec<(f64, f64)>, String> {
    let p = std::path::PathBuf::from(&path);
    if !studio::allowed(&p) {
        return Err("path not allowed".into());
    }
    tauri::async_runtime::spawn_blocking(move || media::detect_silence(&p, noise_db, min_dur)).await.map_err(es)?
}

#[tauri::command]
async fn detect_encoders() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(media::detect_encoders).await.map_err(es)
}

#[tauri::command]
fn whisper_status() -> bool {
    media::whisper_ready()
}

#[tauri::command]
async fn transcribe(path: String, start: f64, dur: f64) -> Result<Vec<media::Word>, String> {
    let p = std::path::PathBuf::from(&path);
    if !studio::allowed(&p) {
        return Err("path not allowed".into());
    }
    tauri::async_runtime::spawn_blocking(move || media::transcribe(&p, start, dur)).await.map_err(es)?
}

#[tauri::command]
fn perf_live(state: State<AppState>) -> serde_json::Value {
    match state.rec.lock().unwrap().as_ref() {
        Some(r) => serde_json::json!({ "sample": r.perf.last(), "backend": r.perf.backend.lock().unwrap().clone(), "encoder": r.perf.encoder.lock().unwrap().clone() }),
        None => serde_json::Value::Null,
    }
}

#[tauri::command]
fn read_perf(id: String) -> serde_json::Value {
    let stem = std::path::Path::new(&id).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    std::fs::read_to_string(media_dir().join(format!("{stem}.perf.json"))).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null)
}

#[tauri::command]
fn fx_trigger(kind: String, dur: Option<f32>) {
    fx::trigger(&kind, dur);
}

#[tauri::command]
fn write_text(name: String, content: String) -> Result<String, String> {
    media::write_text(&name, &content)
}

#[tauri::command]
fn read_text(path: String) -> Result<String, String> {
    // only small JSON / text files picked by the user (profile import)
    if !(path.to_lowercase().ends_with(".json") || path.to_lowercase().ends_with(".txt")) { return Err("Only .json or .txt files can be read".into()); }
    let m = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if m.len() > 4_000_000 { return Err("File is too large".into()); }
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

fn run_hidden(prog: &str, args: &[&str]) -> Option<std::process::Output> {
    let mut c = std::process::Command::new(prog);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.output().ok()
}
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn app_info_value() -> serde_json::Value { app_info() }

#[tauri::command(async)] // off the main thread: this takes a moment
fn app_info() -> serde_json::Value {
    let exe = std::env::current_exe().ok();
    let dir = exe.as_ref().and_then(|e| e.parent().map(|p| p.to_path_buf()));
    let un = dir.as_ref().map(|d| d.join("uninstall.exe")).filter(|p| p.exists());
    let auto = run_hidden("reg", &["query", RUN_KEY, "/v", "AnyRec"]).map(|o| o.status.success()).unwrap_or(false);
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "exe": exe.map(|p| p.to_string_lossy().to_string()),
        "dir": dir.as_ref().map(|p| p.to_string_lossy().to_string()),
        "dataDir": util::data_dir().to_string_lossy().to_string(),
        "installed": un.is_some(),
        "uninstaller": un.map(|p| p.to_string_lossy().to_string()),
        "autostart": auto,
        "ffmpeg": util::ffmpeg_path().to_string_lossy().to_string(),
    })
}

#[tauri::command]
fn set_autostart(on: bool) -> Result<(), String> {
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let val = format!("\"{}\"", exe.to_string_lossy());
        let o = run_hidden("reg", &["add", RUN_KEY, "/v", "AnyRec", "/t", "REG_SZ", "/d", &val, "/f"]).ok_or("could not run reg.exe")?;
        if !o.status.success() { return Err("Could not enable start with Windows".into()); }
    } else {
        let _ = run_hidden("reg", &["delete", RUN_KEY, "/v", "AnyRec", "/f"]);
    }
    Ok(())
}

#[tauri::command]
fn launch_uninstaller() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let un = exe.parent().map(|d| d.join("uninstall.exe")).filter(|p| p.exists()).ok_or("AnyRec was not installed with the installer, so there is nothing to uninstall (this is a portable or development copy).")?;
    std::process::Command::new(un).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Delete regenerable data only (never recordings): "cache", "studio-media", "assets", "whisper", "bin".
#[tauri::command]
fn clear_app_data(what: Vec<String>) -> Result<u64, String> {
    fn size(p: &std::path::Path) -> u64 { walk(p) }
    fn walk(p: &std::path::Path) -> u64 { std::fs::read_dir(p).map(|rd| rd.filter_map(|e| e.ok()).map(|e| { let m = e.metadata(); match m { Ok(m) if m.is_dir() => walk(&e.path()), Ok(m) => m.len(), _ => 0 } }).sum()).unwrap_or(0) }
    let mut freed = 0u64;
    for w in what {
        if !["cache", "studio-media", "assets", "whisper", "bin"].contains(&w.as_str()) { continue; }
        let p = util::data_dir().join(&w);
        freed += size(&p);
        let _ = std::fs::remove_dir_all(&p);
    }
    Ok(freed)
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    let p = std::path::PathBuf::from(&path);
    if !p.is_dir() { return Err("That folder does not exist".into()); } // folders only: opening a file could run it
    std::process::Command::new("explorer").arg(&p).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn disk_free() -> u64 {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::GetDiskFreeSpaceExW};
    let mut free: u64 = 0;
    unsafe {
        let _ = GetDiskFreeSpaceExW(&HSTRING::from(media_dir().to_string_lossy().as_ref()), Some(&mut free), None, None);
    }
    free
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    let url = safety::web_url(&url)?;
    // the protocol handler receives the link as a plain argument: no shell parses it
    std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn().map_err(es)?;
    Ok(())
}

// ------------------------------------------------------------ crash recovery
#[derive(Serialize)]
struct Recoverable {
    path: String,
    name: String,
    #[serde(rename = "sizeMb")]
    size_mb: f64,
    age_min: u64,
}

#[tauri::command]
fn list_recoverable(state: State<AppState>) -> Vec<Recoverable> {
    if state.rec.lock().unwrap().is_some() {
        return vec![];
    }
    let now = std::time::SystemTime::now();
    std::fs::read_dir(cache_dir()).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        let n = p.file_name()?.to_string_lossy().to_string();
        if !(n.starts_with("tmp-") && n.ends_with(".mp4")) {
            return None;
        }
        let m = e.metadata().ok()?;
        if m.len() < 60_000 {
            return None;
        }
        let age = now.duration_since(m.modified().ok()?).ok()?.as_secs() / 60;
        Some(Recoverable { path: p.to_string_lossy().to_string(), name: n, size_mb: (m.len() as f64 / 1_048_576.0 * 10.0).round() / 10.0, age_min: age })
    }).collect()
}

#[tauri::command]
async fn recover_recording(path: String, discard: bool) -> Result<String, String> {
    let p = std::path::PathBuf::from(&path);
    if !safety::inside(&p, &cache_dir()) {
        return Err("path not allowed".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        if discard {
            let _ = std::fs::remove_file(&p);
            return Ok(String::new());
        }
        let out = media::unique_path(&format!("Recovered {}", stamp()), "mp4");
        let st = ffmpeg_cmd().args(["-y", "-loglevel", "error", "-i"]).arg(&p).args(["-c", "copy", "-movflags", "+faststart"]).arg(&out).status().map_err(|_| FFMPEG_MISSING.to_string())?;
        if !st.success() {
            return Err("This partial recording could not be repaired".into());
        }
        let _ = std::fs::remove_file(&p);
        Ok(out.file_name().unwrap().to_string_lossy().to_string())
    })
    .await
    .map_err(es)?
}

// ------------------------------------------------------------ plugins
fn plugins_dir() -> std::path::PathBuf {
    let d = data_dir().join("plugins");
    let _ = std::fs::create_dir_all(&d);
    let sample = d.join("hello-plugin.js");
    if !sample.exists() && std::fs::read_dir(&d).map(|r| r.count()).unwrap_or(0) == 0 {
        let _ = std::fs::write(&sample, "// AnyRec plugin example — files in this folder are loaded when the app starts.\n// AnyRec.registerCommand(name, fn) adds an entry to the Ctrl+K command palette.\n// AnyRec.api = recorder / library / studio calls, AnyRec.toast(msg), AnyRec.go('/library').\nAnyRec.registerCommand('Plugin: say hello', () => AnyRec.toast('Hello from a plugin!', 'ok'));\n");
    }
    d
}

#[tauri::command]
fn list_plugins() -> Vec<serde_json::Value> { ai_rules::plugin_state(ai::core(), &plugin_files()) }

fn plugin_files() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(plugins_dir()).into_iter().flatten().flatten().filter(|e| e.path().extension().map(|x| x == "js").unwrap_or(false))
        .filter_map(|e| Some((e.file_name().to_string_lossy().to_string(), std::fs::read_to_string(e.path()).ok()?))).collect();
    v.sort();
    v
}

/// The user's switch for one plugin. Enabling pins the file's current content.
#[tauri::command]
fn set_plugin(name: String, on: bool) -> Result<(), String> {
    let (_, code) = plugin_files().into_iter().find(|f| f.0 == name).ok_or("no such plugin")?;
    ai_rules::plugin_switch(ai::core(), &name, &code, on)
}

#[tauri::command]
fn open_plugins_folder() -> Result<(), String> {
    std::process::Command::new("explorer").arg(plugins_dir()).spawn().map_err(es)?;
    Ok(())
}

#[tauri::command]
async fn strip_path(path: String, count: u32) -> Result<String, String> {
    let p = std::path::PathBuf::from(&path);
    if !studio::allowed(&p) {
        return Err("path not allowed".into());
    }
    tauri::async_runtime::spawn_blocking(move || media::filmstrip_path(&p, count)).await.map_err(es)?
}

#[tauri::command]
async fn wave_path(path: String, color: String) -> Result<Option<String>, String> {
    let p = std::path::PathBuf::from(&path);
    if !studio::allowed(&p) {
        return Err("path not allowed".into());
    }
    tauri::async_runtime::spawn_blocking(move || media::waveform_path(&p, &color)).await.map_err(es)?
}

#[tauri::command]
async fn probe_path(path: String) -> Result<media::Probe, String> {
    let p = std::path::PathBuf::from(&path);
    if !studio::allowed(&p) {
        return Err("path not allowed".into());
    }
    tauri::async_runtime::spawn_blocking(move || media::probe(&p)).await.map_err(es)?
}

#[derive(Serialize)]
struct Preview {
    url: String,
    width: u32,
    height: u32,
}

#[tauri::command]
async fn capture_preview(opts: Opts) -> Result<Preview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let img = rec::grab(&rec::open_source(&opts)?)?;
        let (w, h) = (img.width(), img.height());
        let nw = w.min(960);
        let nh = (h as f64 * nw as f64 / w as f64).max(1.0) as u32;
        let small = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
        let mut buf = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(small).to_rgb8().write_to(&mut buf, image::ImageFormat::Jpeg).map_err(es)?;
        Ok(Preview { url: format!("data:image/jpeg;base64,{}", STANDARD.encode(buf.into_inner())), width: w, height: h })
    })
    .await
    .map_err(es)?
}

#[tauri::command]
async fn take_screenshot(opts: Opts) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let img = rec::grab(&rec::open_source(&opts)?)?;
        let path = media::unique_path(&format!("Screenshot {}", stamp()), "png");
        img.save(&path).map_err(es)?;
        Ok(path.file_name().unwrap().to_string_lossy().to_string())
    })
    .await
    .map_err(es)?
}

#[tauri::command]
fn sync_opts(state: State<AppState>, opts: Opts) {
    *state.opts.lock().unwrap() = opts;
}

#[tauri::command]
async fn start_recording(app: AppHandle, state: State<'_, AppState>, opts: Opts) -> Result<(), String> {
    if state.rec.lock().unwrap().is_some() {
        return Err("Already recording".into());
    }
    let o = opts.clone();
    let fxc = state.fx.clone();
    let rec = tauri::async_runtime::spawn_blocking(move || rec::start(o, fxc)).await.map_err(es)??;
    *state.rec.lock().unwrap() = Some(rec);
    state.markers.lock().unwrap().clear();
    state.step.store(0, Ordering::Relaxed);
    // The overlay (if any) becomes a click-through recording frame; make sure the dock stays reachable.
    raise_dock(&app);
    Ok(())
}

#[derive(Serialize)]
struct RecStatus {
    recording: bool,
    paused: bool,
    muted: bool,
    ms: u64,
}

#[tauri::command]
fn rec_status(state: State<AppState>) -> RecStatus {
    match state.rec.lock().unwrap().as_ref() {
        Some(r) => RecStatus { recording: true, paused: r.paused.load(Ordering::Relaxed), muted: r.muted.load(Ordering::Relaxed), ms: r.active_ms.load(Ordering::Relaxed) },
        None => RecStatus { recording: false, paused: false, muted: false, ms: 0 },
    }
}

#[tauri::command]
fn set_paused(state: State<AppState>, paused: bool) -> Result<(), String> {
    let g = state.rec.lock().unwrap();
    g.as_ref().ok_or("Not recording")?.paused.store(paused, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn set_mic_muted(state: State<AppState>, muted: bool) -> Result<(), String> {
    let g = state.rec.lock().unwrap();
    g.as_ref().ok_or("Not recording")?.muted.store(muted, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
async fn stop_recording(app: AppHandle) -> Result<String, String> {
    finish(&app).await
}

/// Stop and delete the current take (restart / discard buttons).
#[tauri::command]
async fn discard_recording(app: AppHandle) -> Result<(), String> {
    let rec = app.state::<AppState>().rec.lock().unwrap().take().ok_or("Not recording")?;
    tauri::async_runtime::spawn_blocking(move || rec.discard()).await.map_err(es)?;
    Ok(())
}

#[tauri::command]
fn show_main_window(app: AppHandle) {
    show_main(&app);
}

fn push_marker(app: &AppHandle, label: String, kind: &str) -> Option<serde_json::Value> {
    let st = app.state::<AppState>();
    let ms = st.rec.lock().unwrap().as_ref()?.active_ms.load(Ordering::Relaxed);
    let m = serde_json::json!({ "t": ms as f64 / 1000.0, "label": label, "kind": kind });
    st.markers.lock().unwrap().push(m.clone());
    let _ = app.emit("marker-added", m.clone());
    Some(m)
}

/// A private note at the current recording time; `show` also pops it up on screen (recorded).
#[tauri::command]
fn add_marker(app: AppHandle, label: String, show: bool) -> Result<(), String> {
    let n = app.state::<AppState>().markers.lock().unwrap().len() + 1;
    let text = if label.trim().is_empty() { format!("Marker {n}") } else { label };
    push_marker(&app, text.clone(), "note").ok_or("Not recording")?;
    if show {
        let _ = app.emit("hint", text);
    }
    Ok(())
}

#[tauri::command]
fn read_cursor(id: String) -> serde_json::Value {
    let stem = std::path::Path::new(&id).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    std::fs::read_to_string(media_dir().join(format!("{stem}.cursor.json"))).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::json!([]))
}

#[tauri::command]
fn read_notes(id: String) -> serde_json::Value {
    let stem = std::path::Path::new(&id).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    std::fs::read_to_string(media_dir().join(format!("{stem}.notes.json"))).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::json!([]))
}

fn cursor_pos() -> (i32, i32) {
    use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

// ------------------------------------------------------------ commands: library
#[tauri::command]
fn list_media() -> Vec<media::Media> {
    media::list()
}

#[tauri::command]
fn rename_media(id: String, name: String) -> Result<String, String> {
    media::rename(&id, &name)
}

#[tauri::command]
fn delete_media(ids: Vec<String>) -> Result<(), String> {
    media::delete(&ids)
}

#[tauri::command]
fn reveal_media(id: String) -> Result<(), String> {
    media::reveal(&id)
}

#[tauri::command]
fn open_recordings_folder() -> Result<(), String> {
    media::open_folder()
}

#[tauri::command]
fn save_png(id: Option<String>, data_url: String, as_copy: bool, name: String) -> Result<String, String> {
    media::save_png(id.as_deref(), &data_url, as_copy, &name)
}

#[tauri::command]
async fn probe_media(id: String) -> Result<media::Probe, String> {
    tauri::async_runtime::spawn_blocking(move || media::probe(&safe_id(&id)?)).await.map_err(es)?
}

#[tauri::command]
async fn filmstrip(id: String, count: u32) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || media::filmstrip(&id, count)).await.map_err(es)?
}

#[tauri::command]
async fn waveform(id: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || media::waveform(&id)).await.map_err(es)?
}

#[tauri::command]
async fn export_video(id: String, opts: media::ExportOpts) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || media::export(&id, opts)).await.map_err(es)?
}

#[tauri::command]
async fn save_camera(request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let bytes = match request.body() {
        InvokeBody::Raw(b) => b.clone(),
        _ => return Err("expected raw bytes".into()),
    };
    tauri::async_runtime::spawn_blocking(move || media::import_webm(&bytes)).await.map_err(es)?
}

// ------------------------------------------------------------ settings (shared by every window, merged on save)
#[tauri::command]
fn load_settings() -> serde_json::Value {
    std::fs::read_to_string(data_dir().join("settings.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null)
}

#[tauri::command]
fn save_settings(settings: serde_json::Value) -> Result<(), String> {
    let mut cur = load_settings();
    match (cur.as_object_mut(), settings.as_object()) {
        (Some(c), Some(n)) => {
            for (k, v) in n {
                c.insert(k.clone(), v.clone());
            }
        }
        _ => cur = settings,
    }
    std::fs::write(data_dir().join("settings.json"), serde_json::to_string_pretty(&cur).map_err(es)?).map_err(es)
}

// ------------------------------------------------------------ app
fn on_hotkey(app: &AppHandle, key: &str) {
    let recording = app.state::<AppState>().rec.lock().unwrap().is_some();
    match (key, recording) {
        ("S", true) => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = finish(&h).await;
            });
        }
        ("S", false) => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let opts = h.state::<AppState>().opts.lock().unwrap().clone();
                match take_screenshot(opts).await {
                    Ok(id) => {
                        show_main(&h);
                        let _ = h.emit("screenshot-saved", id);
                    }
                    Err(e) => {
                        let _ = h.emit("recording-failed", e);
                    }
                }
            });
        }
        ("Q", true) => {
            if let Some(r) = app.state::<AppState>().rec.lock().unwrap().as_ref() {
                let now = !r.paused.load(Ordering::Relaxed);
                r.paused.store(now, Ordering::Relaxed);
            }
        }
        ("R", false) => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = open_dock(h).await;
            });
        }
        ("R", true) => {
            let _ = app.emit("dock-action", "toggle-record");
        }
        ("M", true) => {
            let n = app.state::<AppState>().markers.lock().unwrap().len() + 1;
            push_marker(app, format!("Marker {n}"), "marker");
        }
        ("N", true) => {
            let st = app.state::<AppState>();
            let n = st.step.fetch_add(1, Ordering::Relaxed) + 1;
            let (x, y) = cursor_pos();
            push_marker(app, format!("Step {n}"), "step");
            let _ = app.emit("step-badge", serde_json::json!({ "n": n, "x": x, "y": y }));
        }
        ("ARROWRIGHT", _) | ("ARROWLEFT", _) => {
            let _ = app.emit("agenda-step", serde_json::json!({ "dir": if key == "ARROWRIGHT" { 1 } else { -1 } }));
        }
        ("1", _) | ("2", _) | ("3", _) | ("4", _) => {
            let _ = app.emit("scene", key.parse::<u32>().unwrap_or(1));
        }
        ("F", _) | ("Z", _) => {
            let st = app.state::<AppState>();
            let mut cfg = st.fx.lock().unwrap();
            if key == "F" {
                cfg.focus = if cfg.focus == "off" { "dim".into() } else { "off".into() };
            } else {
                cfg.zoom = if cfg.zoom == "always" { "off".into() } else { "always".into() };
            }
            let c = cfg.clone();
            drop(cfg);
            let _ = app.emit("fx-changed", c);
        }
        _ => {}
    }
}

pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let up0 = shortcut.to_string().to_uppercase();
                    if up0.contains("SHIFT") {
                        for n in 1..=9 { if up0.ends_with(&format!("DIGIT{n}")) { let _ = app.emit("live-slot", n); } }
                        return;
                    }
                    for k in ["S", "Q", "R", "F", "Z", "M", "N", "1", "2", "3", "4", "ARROWRIGHT", "ARROWLEFT"] {
                        let up = shortcut.to_string().to_uppercase();
                        if up.ends_with(&format!("KEY{k}")) || up.ends_with(&format!("DIGIT{k}")) || (k.starts_with("ARROW") && up.ends_with(k)) {
                            on_hotkey(app, k);
                        }
                    }
                })
                .build(),
        )
        .on_window_event(|window, event| {
            if window.label() == "dock" {
                if let tauri::WindowEvent::Moved(p) = event {
                    let _ = std::fs::write(dock_pos_file(), format!("{{\"x\":{},\"y\":{}}}", p.x, p.y));
                }
            }
        })
        .setup(|app| {
            for var in ["ANYREC_MEDIA_DIR", "ANYREC_DATA_DIR"] {
                if let Some(dir) = util::dev_dir(var) { let _ = app.asset_protocol_scope().allow_directory(dir, true); }
            }
            ai_tools::start_scheduler();
            ai_tasks::start_runner();
            // Keep AnyRec itself out of screenshots, previews and recordings.
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_content_protected(true);
            }
            for k in ["Alt+S", "Alt+Q", "Alt+R", "Alt+F", "Alt+Z", "Alt+M", "Alt+N", "Alt+1", "Alt+2", "Alt+3", "Alt+4", "Alt+Right", "Alt+Left", "Alt+Shift+1", "Alt+Shift+2", "Alt+Shift+3", "Alt+Shift+4", "Alt+Shift+5", "Alt+Shift+6", "Alt+Shift+7", "Alt+Shift+8", "Alt+Shift+9"] {
                if let Err(e) = app.global_shortcut().register(k) {
                    eprintln!("could not register {k}: {e}");
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            add_marker, ai_tools::ai_status, ai_tools::ai_tools, ai_tools::ai_call, ai_tools::ai_approve, ai_tools::ai_set_policy, ai_tools::ai_audit, ai_tools::ai_cost, ai_tools::ai_estop, ai_tools::ai_set_key, ai_tools::ai_set_price, ai_tools::ai_set_hosted, ai_tools::ai_get_hosted, ai_tools::social_list, ai_tools::social_schedule, ai_tools::social_cancel, ai_tools::social_approve, ai_tools::social_set_limit, ai_tools::social_plan_slots, ai_tools::social_metrics, ai_mcp::mcp_config, ai_mcp::mcp_config_apply, ai_mcp::mcp_browse, ai_mcp::mcp_read, ai_mcp::mcp_prompt, ai_mcp::mcp_logs, ai_mcp::mcp_list, ai_mcp::mcp_add, ai_mcp::mcp_refresh, ai_mcp::mcp_allow, ai_mcp::mcp_enable, ai_mcp::mcp_remove, ai_notify::notify_list, ai_notify::notify_read, ai_notify::notify_settings, ai_notify::notify_save, ai_notify::notify_test, ai_automation::auto_list, ai_automation::auto_add, ai_automation::auto_enable, ai_automation::auto_remove, ai_automation::auto_dry_run, ai_automation::auto_run_now, ai_capabilities::autonomy_view, ai_capabilities::autonomy_pause, ai_capabilities::autonomy_undo, ai_capabilities::pack_list, ai_capabilities::pack_preview, ai_capabilities::pack_install, ai_capabilities::pack_enable, ai_capabilities::pack_remove, ai_capabilities::hub_summary, ai_capabilities::agent_profiles, ai_capabilities::agent_profile_add, ai_capabilities::agent_profile_enable, ai_capabilities::agent_profile_remove, ai_capabilities::skill_list, ai_capabilities::skill_view, ai_capabilities::skill_import, ai_capabilities::skill_export, ai_capabilities::skill_remove, ai_rules::rules_list, ai_rules::rule_add, ai_rules::rule_enable, ai_rules::rule_update, ai_rules::rulefiles_list, ai_rules::rulefile_read, ai_rules::rulefile_save, ai_rules::rulefile_enable, ai_rules::rulefile_delete, ai_rules::rule_remove, ai_rules::rules_import, ai_rules::rules_export, set_plugin, ai_tasks::task_list, ai_tasks::task_history, ai_tasks::task_create, ai_tasks::task_check, ai_tasks::task_control, ai_tasks::task_decide, ai_capabilities::cap_list, ai_capabilities::cap_enable, ai_capabilities::cap_import, ai_capabilities::cap_remove, ai_capabilities::cap_export, ai_tools::llm_providers, ai_tools::llm_save_provider, ai_tools::llm_remove_provider, ai_tools::llm_set_key, ai_tools::llm_fetch_models, ai_tools::llm_set_models, ai_tools::llm_set_default, ai_tools::workspace_files, ai_tools::workspace_read_file, ai_tools::workspace_save_file, ai_tools::agent_rewind, ai_tools::workspace_view, ai_tools::workspace_open, ai_tools::workspace_decide, ai_tools::agent_info, ai_tools::agent_sessions, ai_tools::agent_get, ai_tools::agent_delete, ai_tools::agent_stop, ai_tools::agent_send, ai_tools::film_capabilities, ai_tools::film_start, ai_tools::film_status, ai_tools::film_runs, ai_tools::film_decide, ai_tools::film_cancel, perf_live, read_perf, fx_trigger, app_info, open_path, set_autostart, launch_uninstaller, clear_app_data, read_notes, read_cursor, list_monitors, list_windows, list_audio_inputs, list_audio_outputs, set_fx, get_fx, set_keys, open_fx, close_fx, fx_get_rect, import_asset, studio_import, studio_save, studio_load, studio_list, studio_delete, studio_render, strip_path, wave_path, probe_path, whisper_status, disk_free, read_text, transcribe, write_text, open_url, list_recoverable, recover_recording, list_plugins, open_plugins_folder, detect_silence, detect_encoders, capture_preview, take_screenshot, sync_opts, start_recording, rec_status,
            set_paused, set_mic_muted, stop_recording, discard_recording, show_main_window, close_recorder, open_dock, dock_resize, set_pin, layer_info,
            open_overlay, close_overlay, overlay_passthrough, open_draw, close_draw, cam_open, cam_close, cam_set_style, cam_get_style,
            list_media, rename_media, delete_media, reveal_media, open_recordings_folder, save_png, probe_media, filmstrip, waveform,
            export_video, save_camera, load_settings, save_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running AnyRec");
}

/// Entry point of the console MCP server binary.
pub fn run_mcp() {
    ai::mcp::serve_stdio(ai::core());
}
