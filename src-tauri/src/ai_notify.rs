//! Notifications inside the app: the periodic pass, Windows alerts and the commands behind the bell and Settings.
//! Windows alerts have NOT been seen on screen in a test: switching them on writes a per-user registry entry that names the app.
use crate::ai::{self, db::now, notify::{self, Prefs}, secrets, Core};
use serde_json::{json, Value};

const APP_ID: &str = "app.anyrec.desktop";

fn escape(s: &str) -> String { s.chars().filter(|c| !c.is_control()).map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), '\'' => "&apos;".into(), c => c.to_string() }).collect() }
fn toast_xml(message: &str) -> String { format!("<toast><visual><binding template=\"ToastGeneric\"><text>AnyRec</text><text>{}</text></binding></visual></toast>", escape(message)) }

#[cfg(windows)]
fn toast(message: &str) -> Result<(), String> {
    use windows::{core::HSTRING, Data::Xml::Dom::XmlDocument, UI::Notifications::{ToastNotification, ToastNotificationManager}};
    let run = || -> windows::core::Result<()> {
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(toast_xml(message)))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&ToastNotification::CreateToastNotification(&doc)?)
    };
    run().map_err(|e| format!("Windows refused the alert: {}", e.message()))
}
#[cfg(not(windows))]
fn toast(_: &str) -> Result<(), String> { Err("Windows alerts are only available on Windows".into()) }

/// Windows shows alerts from an unpackaged app only once it has a name registered for the current user.
fn register_app_name() -> Result<(), String> {
    let mut c = std::process::Command::new("reg");
    c.args(["add", &format!("HKCU\\Software\\Classes\\AppUserModelId\\{APP_ID}"), "/v", "DisplayName", "/t", "REG_SZ", "/d", "AnyRec", "/f"]);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    if c.output().map_err(|e| e.to_string())?.status.success() { Ok(()) } else { Err("could not register AnyRec for Windows alerts".into()) }
}

fn local_hour(at: i64) -> u32 { ((at + crate::ai_automation::local_offset(at)).rem_euclid(86400) / 3600) as u32 }

pub fn tick(core: &Core) {
    if ai::registry::blocked(&core.db, "automation.notifications").is_some() { return; }
    let at = now();
    notify::collect(&core.db, &core.policy(), at);
    // the emergency stop also stops anything leaving this PC
    if core.stopped() { return; }
    let url = notify::prefs(&core.db).webhook_url;
    notify::deliver(&core.db, at, local_hour(at), &|channel, kind, priority, message| match channel {
        "windows" => toast(message),
        "webhook" if !url.is_empty() => notify::webhook(&url, notify::webhook_secret().as_deref(), kind, priority, message, at),
        _ => Err("this channel is not set up".into()),
    });
}

#[tauri::command]
pub fn notify_list() -> Value { let db = &ai::core().db; json!({"items": notify::list(db), "unread": notify::unread(db)}) }
#[tauri::command]
pub fn notify_read(id: Option<i64>) -> Result<(), String> { notify::mark_read(&ai::core().db, id) }
#[tauri::command]
pub fn notify_settings() -> Value { let db = &ai::core().db; json!({"prefs": notify::prefs(db), "kinds": notify::KINDS.iter().map(|k| json!({"kind": k.0, "priority": k.1, "example": k.3.replace(": {}", "")})).collect::<Vec<_>>(), "hasSecret": secrets::exists("notify-webhook"), "deliveries": notify::deliveries(db)}) }
#[tauri::command]
pub fn notify_save(prefs: Prefs, secret: Option<String>) -> Result<(), String> {
    let db = &ai::core().db;
    let wants_windows = prefs.channels.values().any(|v| v.iter().any(|c| c == "windows"));
    let had_windows = notify::prefs(db).channels.values().any(|v| v.iter().any(|c| c == "windows"));
    notify::set_prefs(db, &prefs)?;
    if wants_windows && !had_windows { register_app_name()?; }
    if let Some(s) = secret.filter(|s| !s.trim().is_empty()) { secrets::set("notify-webhook", s.trim())?; }
    Ok(())
}
#[tauri::command]
pub async fn notify_test() -> Result<(), String> { tauri::async_runtime::spawn_blocking(|| { notify::test_entry(&ai::core().db).map(|_| ()).ok_or("notifications of that kind are switched off".to_string()) }).await.map_err(|e| e.to_string())? }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alert_text_cannot_break_out_of_the_xml() {
        let x = toast_xml("a <b> & \"c\" </text><actions/>");
        assert!(!x.contains("<actions/>") && x.contains("&lt;/text&gt;") && x.matches("<text>").count() == 2);
    }
}
