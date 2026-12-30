// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Everything that asks Windows something.
pub mod apps;
pub(crate) mod crypt;
pub(crate) mod ids;
pub mod fetch;
pub mod line;
pub mod lan;
pub mod net;
pub mod pages;
pub mod perf;
pub mod process;
pub mod proxy;
pub mod sensors;
pub mod sign;
mod quic;
pub use std::os::windows::process::CommandExt;
pub mod sniff;
pub mod trace;
pub mod wall;
pub mod wifi;

pub enum Place { Desktop, Local, Programs, /** Where older, 32-bit programs are. */ Programs86, Home, Data }
pub fn program_files() -> Option<std::path::PathBuf> { folder(Place::Programs) }
/// Asks Windows, because an environment variable can be changed by anybody.
pub fn folder(place: Place) -> Option<std::path::PathBuf> {
    use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
    unsafe {
        let mut p = std::ptr::null_mut();
        let r = SHGetKnownFolderPath(match place { Place::Desktop => &FOLDERID_Desktop, Place::Local => &FOLDERID_LocalAppData, Place::Programs => &FOLDERID_ProgramFiles, Place::Programs86 => &FOLDERID_ProgramFilesX86, Place::Home => &FOLDERID_Profile, Place::Data => &FOLDERID_ProgramData }, 0, std::ptr::null_mut(), &mut p);
        let s = text_at(p);
        CoTaskMemFree(p.cast());
        (r == 0 && !s.is_empty()).then(|| s.into())
    }
}

/// Locks bytes with a key only this computer has (`shut`), or opens them again.
pub fn locked(data: &[u8], shut: bool) -> Option<Vec<u8>> { lock(data, shut, true) }
/// The same, but only the person who is signed in can open it.
pub fn locked_for_me(data: &[u8], shut: bool) -> Option<Vec<u8>> { lock(data, shut, false) }
fn lock(data: &[u8], shut: bool, everybody: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    unsafe {
        let (input, mut out) = (CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }, CRYPT_INTEGER_BLOB::default());
        let flags = if everybody { CRYPTPROTECT_LOCAL_MACHINE } else { 0 } | CRYPTPROTECT_UI_FORBIDDEN;
        let no = std::ptr::null();
        let ok = if shut { CryptProtectData(&input, no, std::ptr::null(), std::ptr::null(), std::ptr::null(), flags, &mut out) } else { CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags, &mut out) };
        if ok == 0 { return None; }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Some(v)
    }
}

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Text up to the first zero.
pub fn text(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]) }

/// # Safety
/// `p` is null or points at zero-terminated UTF-16.
pub unsafe fn text_at(p: *const u16) -> String {
    if p.is_null() { return String::new(); }
    let mut n = 0;
    while *p.add(n) != 0 { n += 1; }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}
