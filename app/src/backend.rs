//! Where the numbers come from: a collector with administrator rights when there is one, else this program
//! itself. Without the rights everything works except the bytes of each app.
use std::{path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant}};
use whoisthere_core::{engine::Engine, ipc, model::*, win::wide, Res};
use windows_sys::Win32::{Foundation::*, System::{Com::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::SW_HIDE}};

#[derive(Default)]
struct Source { helper: Option<ipc::Client>, own: Option<Engine> }
static SOURCE: Mutex<Option<Source>> = Mutex::new(None);

/// Portable: everything stays in a folder next to the program.
pub fn data_dir() -> PathBuf { std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default().join("data") }

pub fn ask(q: &Request) -> Res<Reply> {
    let mut g = SOURCE.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_default();
    if s.helper.is_none() {
        s.helper = ipc::Client::open(ipc::PIPE);
        if s.helper.is_some() { s.own = None; } // the helper has taken over: do not measure twice
    }
    if let Some(c) = &mut s.helper {
        match c.ask(q) { Ok(r) => return Ok(r), Err(_) => s.helper = None } // it ended: go on alone
    }
    if s.own.is_none() { s.own = Some(Engine::start(&data_dir())?); }
    Ok(s.own.as_ref().unwrap().answer(q.clone()))
}
/// Writes the last minute down before the program ends.
pub fn close() { if let Some(e) = SOURCE.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|s| s.own.take()) { e.stop(); } }

/// Starts this program once more, as the collector with administrator rights. Windows asks the person first. It ends with this program.
pub fn count_traffic() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = format!("portable \"{}\" {}", data_dir().display(), std::process::id());
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let (verb, file, args) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&args));
        let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        i.fMask = SEE_MASK_NOCLOSEPROCESS;
        (i.lpVerb, i.lpFile, i.lpParameters, i.nShow) = (verb.as_ptr(), file.as_ptr(), args.as_ptr(), SW_HIDE);
        let ok = ShellExecuteExW(&mut i) != 0;
        let why = GetLastError();
        CoUninitialize();
        if !ok { return Err(if why == ERROR_CANCELLED { "You did not allow it, so nothing was changed.".into() } else { std::io::Error::from_raw_os_error(why as i32).to_string() }); }
        let until = Instant::now() + Duration::from_secs(15);
        let mut r = Err("The collector did not answer.".to_string());
        while Instant::now() < until {
            if ipc::Client::open(ipc::PIPE).is_some() { r = Ok(()); break; }
            if !i.hProcess.is_null() && WaitForSingleObject(i.hProcess, 200) == WAIT_OBJECT_0 { r = Err("The collector stopped at once. Is another one running?".into()); break; }
        }
        if !i.hProcess.is_null() { CloseHandle(i.hProcess); }
        r
    }
}

/// Two letters of the country set in Windows: where the lines of the map begin.
pub fn home_country() -> String {
    let mut b = [0u16; 16];
    let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultGeoName(b.as_mut_ptr(), 16) };
    if n <= 0 { String::new() } else { whoisthere_core::win::text(&b) }
}
/// Opens an address of our own list in the browser of the person.
pub fn browse(url: &'static str) -> Result<(), String> {
    let (verb, u) = (wide("open"), wide(url));
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) };
    if r as isize > 32 { Ok(()) } else { Err(format!("Your browser did not open. The address is {url}")) }
}
