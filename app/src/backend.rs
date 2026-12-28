// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Where the numbers come from: a collector with administrator rights when there is one, else this program
//! itself. Without the rights everything works except the bytes of each app.
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex}};
#[cfg(windows)]
use std::time::{Duration, Instant};
use whoisthere_core::{engine::Engine, ipc, model::*, Res};
#[cfg(windows)]
use whoisthere_core::win::wide;
#[cfg(windows)]
use windows_sys::Win32::{Foundation::*, System::{Com::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::SW_HIDE}};

#[derive(Default)]
struct Source { /** Open lines to the helper that nobody uses just now. */ free: Vec<ipc::Client>, own: Option<Arc<Engine>> }
static SOURCE: Mutex<Option<Source>> = Mutex::new(None);

/// The history belongs to the person, the program to the computer. A build for testing keeps it beside itself.
pub fn data_dir() -> PathBuf {
    if cfg!(debug_assertions) { return std::env::var_os("PCPIPER_DATA").map(PathBuf::from).unwrap_or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default().join("data")); }
    whoisthere_core::win::folder(whoisthere_core::win::Place::Local).unwrap_or_default().join("PcPiper")
}
/// What is different here: no second part with more rights is needed, and the country comes from the clock.
#[cfg(unix)]
mod other {
    pub fn browse(url: &'static str) -> Result<(), String> { crate::desk::browse(url) }
    pub fn count_traffic() -> Result<(), String> { Err("This system needs no more rights for it.".into()) }
    /// Two letters of the country whose clock is set, else of the language.
    pub fn home_country() -> String {
        let link = std::fs::read_link("/etc/localtime").map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(); let zone = link.split_once("zoneinfo/").map(|z| z.1.to_string()).or_else(|| std::fs::read_to_string("/etc/timezone").ok()).unwrap_or_default();
        let list = ["zone.tab", "tzdata.zi"].iter().find_map(|f| std::fs::read_to_string(format!("/usr/share/zoneinfo/{f}")).ok()).unwrap_or_default(); of_zone(&list, zone.trim()).or_else(|| ["LC_ALL", "LC_TIME", "LANG"].iter().find_map(|k| of_words(&std::env::var(k).ok()?))).unwrap_or_default()
    }
    fn of_zone(list: &str, zone: &str) -> Option<String> { if zone.is_empty() { return None; } list.lines().filter(|l| !l.starts_with('#')).find_map(|l| { let mut p = l.split('\t'); let land = p.next()?; (p.nth(1)? == zone && land.len() == 2).then(|| land.to_string()) }) }
    /// `bn_BD.UTF-8`
    fn of_words(l: &str) -> Option<String> { let land = l.split(['.', '@']).next()?.split_once('_')?.1; (land.len() == 2 && land.bytes().all(|b| b.is_ascii_uppercase())).then(|| land.into()) }
    #[test]
    fn knows_the_country() {
        let l = "# x\nBD\t+2343+09025\tAsia/Dhaka\nDE\t+5230+01322\tEurope/Berlin\tmost\n"; assert_eq!((of_zone(l, "Asia/Dhaka").as_deref(), of_zone(l, "Europe/Berlin").as_deref(), of_zone(l, "Etc/UTC"), of_words("bn_BD.UTF-8").as_deref(), of_words("C.UTF-8")), (Some("BD"), Some("DE"), None, Some("BD"), None)); println!("{:?}", home_country());
    }
}
#[cfg(unix)]
pub use other::*;
/// The task that the installer made: Windows starts the collector with its rights and does not ask again. True: it answers.
#[cfg(windows)]
pub fn wake() -> bool {
    use std::os::windows::process::CommandExt;
    if ipc::Client::open(ipc::PIPE).is_some() { return true; } if cfg!(debug_assertions) { return false; }
    let ok = std::process::Command::new(whoisthere_core::win::fetch::system_folder().join("schtasks.exe")).args(["/run", "/tn", "PcPiper"]).creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success());
    let until = Instant::now() + Duration::from_secs(6); while ok && Instant::now() < until { if ipc::Client::open(ipc::PIPE).is_some() { return true; } std::thread::sleep(Duration::from_millis(60)); } false
}

#[cfg(windows)]
pub static WAKES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Several may ask at the same time: a long question does not hold up the short ones.
pub fn ask(q: &Request) -> Res<Reply> {
    // The part in the background may have to be started first. The window is there meanwhile; who asks something waits.
    #[cfg(windows)] if WAKES.load(std::sync::atomic::Ordering::Relaxed) { static AWAKE: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); AWAKE.get_or_init(wake); }
    let mut line = lock().get_or_insert_default().free.pop();
    loop {
        let used = line.is_some(); let Some(mut c) = line.take().or_else(|| ipc::Client::open(ipc::PIPE)) else { break };
        let own = lock().as_mut().and_then(|s| s.own.take()); drop(own); // the helper has taken over: do not measure twice
        match c.ask(q) {
            Ok(r) => { let mut g = lock(); let l = &mut g.get_or_insert_default().free; if l.len() < 4 { l.push(c); } return Ok(r); }
            // It ended, and perhaps another one took its place: the other lines are old too.
            Err(_) if used => lock().get_or_insert_default().free.clear(),
            Err(_) => break, // go on alone
        }
    }
    let own = { let mut g = lock(); let s = g.get_or_insert_default(); if s.own.is_none() { s.own = Some(Arc::new(Engine::start(&data_dir())?)); } s.own.clone().unwrap() };
    Ok(own.answer(q.clone()))
}
fn lock() -> std::sync::MutexGuard<'static, Option<Source>> { SOURCE.lock().unwrap_or_else(|e| e.into_inner()) }
/// Writes the last minute down before the program ends.
pub fn close() { let own = lock().as_mut().and_then(|s| s.own.take()); if let Some(e) = own { e.stop(); } }

/// Whether the part without a window really sees the bytes of each app. None: there is no such part.
#[cfg(windows)]
fn sees() -> Option<bool> { match ipc::Client::open(ipc::PIPE)?.ask(&Request::Now) { Ok(Reply::Now(s)) => Some(s.traffic == Traffic::On), _ => None } }
#[cfg(windows)]
fn sees_soon(secs: u64) -> Option<bool> { let until = Instant::now() + Duration::from_secs(secs); loop { let now = sees(); if now == Some(true) || Instant::now() > until { return now; } std::thread::sleep(Duration::from_millis(200)); } }
/// Ends a part that runs without the rights, so one with them can take its place.
#[cfg(windows)]
pub static LET_GO: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Starts this program once more, as the collector with administrator rights. Windows asks the person first. It ends with this program.
#[cfg(windows)]
pub fn count_traffic() -> Result<(), String> {
    // An answer alone is not enough: the other part may run without the rights.
    if wake() { match sees_soon(8) { Some(true) => return Ok(()), Some(false) => if let Some(f) = LET_GO.get() { f(); }, None => return Err("The other part of PcPiper does not answer. Close PcPiper and open it again.".into()) } }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // With the rights it also repairs the task of the installer, so this question is asked only once.
    let args = format!("collect \"{}\" {} {}", data_dir().display(), std::process::id(), whoisthere_core::win::process::me().0);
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
            match sees() { Some(true) => { r = Ok(()); break; } Some(false) => r = Err("Windows allowed it, but still does not tell which app sends how much. Close PcPiper and open it again.".into()), None => {} }
            if !i.hProcess.is_null() && WaitForSingleObject(i.hProcess, 200) == WAIT_OBJECT_0 { r = Err("The collector stopped at once. Is another one running?".into()); break; }
        }
        if !i.hProcess.is_null() { CloseHandle(i.hProcess); }
        r
    }
}

/// Two letters of the country set in Windows: where the lines of the map begin.
#[cfg(windows)]
pub fn home_country() -> String {
    let mut b = [0u16; 16];
    let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultGeoName(b.as_mut_ptr(), 16) };
    if n <= 0 { String::new() } else { whoisthere_core::win::text(&b) }
}
/// Opens an address of our own list in the browser of the person.
#[cfg(windows)]
pub fn browse(url: &'static str) -> Result<(), String> {
    let (verb, u) = (wide("open"), wide(url));
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) };
    if r as isize > 32 { Ok(()) } else { Err(format!("Your browser did not open. The address is {url}")) }
}
