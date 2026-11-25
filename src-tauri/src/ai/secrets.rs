//! API keys / OAuth tokens in the Windows Credential Manager (ADR-0007). A `Secret` never implements Serialize or Display,
//! and its Debug output is redacted, so it cannot end up in a prompt, a trace or a log by accident.
use windows::{
    core::{PCWSTR, PWSTR},
    Win32::Security::Credentials::{CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC},
};

pub struct Secret(String);
impl Secret {
    pub fn new(v: String) -> Secret { Secret(v) }
    /// Only provider / publisher adapters may call this (enforced by `architecture_tests`).
    pub fn expose(&self) -> &str { &self.0 }
}
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Secret(****)") }
}

fn target(name: &str) -> Vec<u16> { format!("AnyRec/{name}").encode_utf16().chain(Some(0)).collect() }

pub fn set(name: &str, value: &str) -> Result<(), String> {
    let mut t = target(name);
    let blob = value.as_bytes();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(t.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&cred, 0).map_err(|e| format!("could not store the secret: {e}")) }
}

pub fn get(name: &str) -> Option<Secret> {
    let t = target(name);
    unsafe {
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        CredReadW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
        let s = String::from_utf8_lossy(bytes).to_string();
        CredFree(p as *const std::ffi::c_void);
        Some(Secret(s))
    }
}

pub fn exists(name: &str) -> bool { get(name).is_some() }

pub fn delete(name: &str) -> Result<(), String> {
    let t = target(name);
    unsafe { CredDeleteW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None).map_err(|e| e.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_in_credential_manager_and_redaction() {
        let name = format!("test-{}", super::super::db::new_id("k"));
        assert!(get(&name).is_none());
        set(&name, "sk-test-123").unwrap();
        let s = get(&name).expect("stored secret");
        assert_eq!(s.expose(), "sk-test-123");
        assert_eq!(format!("{s:?}"), "Secret(****)", "Debug must redact");
        delete(&name).unwrap();
        assert!(get(&name).is_none());
    }
}
