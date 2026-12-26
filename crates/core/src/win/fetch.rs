//! Getting a file from its maker, and checking that it is what the maker put there. All of it is done by Windows.
use super::{text, wide};
use crate::Res;
use std::{fs::File, io, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Networking::WinHttp::*, Security::{Cryptography::*, WinTrust::*}, System::{Com::*, Registry::*, SystemInformation::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL}};

struct Net(*mut core::ffi::c_void);
impl Drop for Net { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
fn net(h: *mut core::ffi::c_void, host: &str) -> Res<Net> { if h.is_null() { Err(trouble(host)) } else { Ok(Net(h)) } }
fn trouble(host: &str) -> Box<dyn std::error::Error + Send + Sync> {
    match unsafe { GetLastError() } {
        ERROR_WINHTTP_NAME_NOT_RESOLVED | ERROR_WINHTTP_CANNOT_CONNECT => format!("{host} could not be reached. Is this computer online?"),
        ERROR_WINHTTP_TIMEOUT => format!("{host} took too long to answer."),
        ERROR_WINHTTP_SECURE_FAILURE => format!("The connection to {host} is not safe, so nothing was taken from it."),
        n => format!("{host} ended the connection ({n})."),
    }.into()
}

/// Reads an https address and hands over what comes, with the full size when the server tells it (0: it does not).
/// The address of the server is checked by Windows, and it can not lead to one without encryption.
pub fn get(url: &str, mut each: impl FnMut(&[u8], u64) -> Res<()>) -> Res<()> {
    let (host, path) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or("Only https addresses are used.")?;
    let (h16, p16) = (wide(host), wide(&format!("/{path}")));
    unsafe {
        let open = net(WinHttpOpen(wide("downloader/1.0").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0), host)?;
        WinHttpSetTimeouts(open.0, 15_000, 15_000, 30_000, 30_000);
        let to = net(WinHttpConnect(open.0, h16.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0), host)?;
        let r = net(WinHttpOpenRequest(to.0, wide("GET").as_ptr(), p16.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE), host)?;
        if WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 { return Err(trouble(host)); }
        let (mut code, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&mut code as *mut u32).cast(), &mut len, null_mut());
        if code != 200 { return Err(format!("{host} answered {code}.").into()); }
        let (mut size, mut len) = ([0u16; 32], 62u32);
        let total = if WinHttpQueryHeaders(r.0, WINHTTP_QUERY_CONTENT_LENGTH, null(), size.as_mut_ptr().cast(), &mut len, null_mut()) != 0 { text(&size).parse().unwrap_or(0) } else { 0 };
        let mut b = vec![0u8; 64 * 1024];
        loop {
            let mut n = 0u32;
            if WinHttpReadData(r.0, b.as_mut_ptr().cast(), b.len() as u32, &mut n) == 0 { return Err(trouble(host)); }
            if n == 0 { return Ok(()); }
            each(&b[..n as usize], total)?;
        }
    }
}

pub fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    let r = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    if r != 0 { return String::new(); }
    out.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn random<const N: usize>() -> Option<[u8; N]> { let mut b = [0u8; N]; (unsafe { BCryptGenRandom(null_mut(), b.as_mut_ptr(), N as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } == 0).then_some(b) }

/// Who signed this program. Nothing when it is not signed, or was changed afterwards.
pub fn signer(file: &Path) -> Option<String> {
    let name = wide(&file.to_string_lossy());
    unsafe {
        let mut f: WINTRUST_FILE_INFO = std::mem::zeroed();
        (f.cbStruct, f.pcwszFilePath) = (size_of::<WINTRUST_FILE_INFO>() as u32, name.as_ptr());
        let mut d: WINTRUST_DATA = std::mem::zeroed();
        (d.cbStruct, d.dwUIChoice, d.fdwRevocationChecks, d.dwUnionChoice, d.dwStateAction) = (size_of::<WINTRUST_DATA>() as u32, WTD_UI_NONE, WTD_REVOKE_NONE, WTD_CHOICE_FILE, WTD_STATEACTION_VERIFY);
        d.Anonymous.pFile = &mut f;
        let mut how = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let good = WinVerifyTrust(INVALID_HANDLE_VALUE as HWND, &mut how, (&mut d as *mut WINTRUST_DATA).cast()) == 0;
        let who = (|| {
            if !good { return None; }
            let p = WTHelperProvDataFromStateData(d.hWVTStateData);
            if p.is_null() { return None; }
            let s = WTHelperGetProvSignerFromChain(p, 0, 0, 0);
            if s.is_null() { return None; }
            let c = WTHelperGetProvCertFromChain(s, 0);
            if c.is_null() { return None; }
            let mut t = [0u16; 256];
            CertGetNameStringW((*c).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, null(), t.as_mut_ptr(), 256);
            Some(text(&t))
        })();
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(INVALID_HANDLE_VALUE as HWND, &mut how, (&mut d as *mut WINTRUST_DATA).cast());
        who
    }
}

/// The kind of processor this computer really has, also when this program was made for another one.
pub fn processor() -> &'static str {
    let (mut a, mut native) = (0, 0);
    if unsafe { IsWow64Process2(GetCurrentProcess(), &mut a, &mut native) } == 0 { return std::env::consts::ARCH; }
    match native { IMAGE_FILE_MACHINE_ARM64 => "aarch64", IMAGE_FILE_MACHINE_AMD64 => "x86_64", IMAGE_FILE_MACHINE_I386 => "x86", _ => "other" }
}
pub fn system_folder() -> PathBuf { let mut b = [0u16; 300]; unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 300); } text(&b).into() }
/// Whether Windows knows a driver or service of this name.
pub fn has_service(name: &str) -> bool {
    let mut k = null_mut();
    unsafe { let r = RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(&format!("SYSTEM\\CurrentControlSet\\Services\\{name}")).as_ptr(), 0, KEY_READ, &mut k); if r == 0 { RegCloseKey(k); } r == 0 }
}

/// Opens an installer for the person, who goes through it. Windows asks for permission itself. Returns when it is closed.
/// `_held` keeps the file from being exchanged between our check and the start.
pub fn install(file: &Path, _held: &File, how: &str) -> Result<(), String> {
    let msi = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("msi"));
    let (exe, args) = if msi { (system_folder().join("msiexec.exe"), format!("/i \"{}\" {how}", file.display())) } else { (file.into(), String::new()) };
    unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let (exe, args) = (wide(&exe.to_string_lossy()), wide(&args));
        let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        (i.lpFile, i.lpParameters, i.nShow) = (exe.as_ptr(), args.as_ptr(), SW_SHOWNORMAL);
        let ok = ShellExecuteExW(&mut i) != 0;
        let why = GetLastError();
        let mut code = 0;
        if ok && !i.hProcess.is_null() { WaitForSingleObject(i.hProcess, INFINITE); GetExitCodeProcess(i.hProcess, &mut code); CloseHandle(i.hProcess); }
        if com >= 0 { CoUninitialize(); }
        if !ok { return Err(if why == ERROR_CANCELLED { "You did not allow it, so nothing was installed.".into() } else { io::Error::from_raw_os_error(why as i32).to_string() }); }
        match code { 0 | 3010 | 1641 => Ok(()), 1602 => Err("You closed the installer, so nothing was installed.".into()), n => Err(format!("The installer stopped ({n}).")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_files() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let dir = std::env::temp_dir().join(format!("sign{}", std::process::id()));
        std::fs::write(&dir, b"not signed").unwrap();
        assert_eq!(signer(&dir), None);
        std::fs::remove_file(&dir).unwrap();
        assert!(random::<16>().unwrap() != random::<16>().unwrap());
        assert!(has_service("Tcpip") && !has_service("no such service") && system_folder().join("msiexec.exe").is_file());
        assert!(get("http://example.com/", |_, _| Ok(())).is_err());
    }
}
