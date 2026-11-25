//! Global keyboard hook used by the on-screen keystroke display ("press Ctrl + S" captions while recording).
use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};
use tauri::{AppHandle, Emitter};
use windows::Win32::{
    Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, MapVirtualKeyW, MAPVK_VK_TO_CHAR},
        WindowsAndMessaging::{CallNextHookEx, GetMessageW, SetWindowsHookExW, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN},
    },
};

static APP: OnceLock<AppHandle> = OnceLock::new();
pub static ENABLED: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);

fn down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn label(vk: u32) -> Option<String> {
    Some(match vk {
        0x08 => "⌫".into(), 0x09 => "Tab".into(), 0x0D => "Enter".into(), 0x1B => "Esc".into(), 0x20 => "Space".into(),
        0x25 => "←".into(), 0x26 => "↑".into(), 0x27 => "→".into(), 0x28 => "↓".into(),
        0x2E => "Del".into(), 0x24 => "Home".into(), 0x23 => "End".into(), 0x21 => "PgUp".into(), 0x22 => "PgDn".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5 | 0x14 => return None, // pure modifiers
        _ => {
            let c = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF;
            if c == 0 {
                return None;
            }
            char::from_u32(c)?.to_uppercase().to_string()
        }
    })
}

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && ENABLED.load(Ordering::Relaxed) && (wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN) {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if let Some(key) = label(kb.vkCode) {
            let mut parts: Vec<String> = vec![];
            if down(0x11) { parts.push("Ctrl".into()); }
            if down(0x12) { parts.push("Alt".into()); }
            if down(0x10) { parts.push("Shift".into()); }
            if down(0x5B) || down(0x5C) { parts.push("Win".into()); }
            parts.push(key);
            if let Some(app) = APP.get() {
                let _ = app.emit("key-pressed", parts.join(" + "));
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Installs the hook once (on its own thread with a message loop) and then enables/disables emitting.
pub fn set_enabled(app: &AppHandle, on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    if !on || STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let _ = APP.set(app.clone());
    std::thread::spawn(|| unsafe {
        let hmod: HINSTANCE = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
        if SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), Some(hmod), 0).is_err() {
            STARTED.store(false, Ordering::Relaxed);
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
    });
}
