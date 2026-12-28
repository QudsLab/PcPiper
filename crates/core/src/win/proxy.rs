// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The proxy setting of Windows, for the person who is signed in. Only the address of the script is changed, and
//! what was there before comes back.
use super::{text_at, wide};
use serde::{Deserialize, Serialize};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::GlobalFree, Networking::WinInet::*};

/// Our script is known by its name, whatever port it had.
pub const SCRIPT: &str = "/whoisthere.pac";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Setting { pub flags: u32, pub script: String }
impl Setting { pub fn ours(&self) -> bool { self.flags & PROXY_TYPE_AUTO_PROXY_URL != 0 && self.script.starts_with("http://127.0.0.1:") && self.script.ends_with(SCRIPT) } }

fn list(o: &mut [INTERNET_PER_CONN_OPTIONW; 2]) -> INTERNET_PER_CONN_OPTION_LISTW { INTERNET_PER_CONN_OPTION_LISTW { dwSize: size_of::<INTERNET_PER_CONN_OPTION_LISTW>() as u32, pszConnection: null_mut(), dwOptionCount: 2, dwOptionError: 0, pOptions: o.as_mut_ptr() } }
pub fn read() -> Option<Setting> {
    unsafe {
        let mut o: [INTERNET_PER_CONN_OPTIONW; 2] = std::mem::zeroed();
        (o[0].dwOption, o[1].dwOption) = (INTERNET_PER_CONN_FLAGS, INTERNET_PER_CONN_AUTOCONFIG_URL);
        let mut l = list(&mut o);
        let mut size = size_of_val(&l) as u32;
        if InternetQueryOptionW(null(), INTERNET_OPTION_PER_CONNECTION_OPTION, (&mut l as *mut INTERNET_PER_CONN_OPTION_LISTW).cast(), &mut size) == 0 { return None; }
        let p = o[1].Value.pszValue;
        let script = text_at(p);
        if !p.is_null() { GlobalFree(p.cast()); }
        Some(Setting { flags: o[0].Value.dwValue, script })
    }
}
pub fn write(s: &Setting) -> Result<(), String> {
    unsafe {
        let mut script = wide(&s.script);
        let mut o: [INTERNET_PER_CONN_OPTIONW; 2] = std::mem::zeroed();
        (o[0].dwOption, o[1].dwOption) = (INTERNET_PER_CONN_FLAGS, INTERNET_PER_CONN_AUTOCONFIG_URL);
        o[0].Value.dwValue = s.flags;
        o[1].Value.pszValue = script.as_mut_ptr();
        let l = list(&mut o);
        if InternetSetOptionW(null(), INTERNET_OPTION_PER_CONNECTION_OPTION, (&l as *const INTERNET_PER_CONN_OPTION_LISTW).cast(), size_of_val(&l) as u32) == 0 { return Err(format!("Windows did not take the proxy setting: {}", std::io::Error::last_os_error())); }
        InternetSetOptionW(null(), INTERNET_OPTION_SETTINGS_CHANGED, null(), 0);
        InternetSetOptionW(null(), INTERNET_OPTION_REFRESH, null(), 0);
        Ok(())
    }
}
/// With our script. A proxy the person set by hand stays, and is used when the script does not answer.
pub fn with_script(old: &Setting, port: u16) -> Setting { Setting { flags: old.flags & !PROXY_TYPE_AUTO_DETECT | PROXY_TYPE_AUTO_PROXY_URL, script: format!("http://127.0.0.1:{port}{SCRIPT}") } }
/// The setting without anything of ours, for when nobody remembers what was there.
pub fn without() -> Setting { Setting { flags: PROXY_TYPE_DIRECT, script: String::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    /// Only reads: a test must not change how this computer reaches the network.
    #[test]
    fn knows_its_own() {
        let now = read().unwrap();
        let ours = with_script(&now, 4000);
        assert!(ours.ours() && !without().ours());
        assert!(!Setting { flags: 5, script: "http://proxy.example/whoisthere.pac".into() }.ours());
    }
}
