// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The installer. It is this same program: outside of its place in Program Files it offers to install itself.
//!
//! The window runs as the person who opened it. Only one step needs an administrator, and Windows asks for that once:
//! a second start of this file, `place`, copies the program, writes the entry under Installed apps, and makes a task that
//! Windows starts with the person. Because of that task PcPiper never has to ask again. The history, the settings and
//! the shortcuts belong to the person, so the first part looks after them.
//!
//! `PcPiper-setup.exe --silent` installs or updates without a window, `PcPiper.exe remove --silent [--history]` removes it.
use crate::*;
use pcpiper_ui::{kit, look, SetupWindow};
use std::{os::windows::process::CommandExt, sync::{atomic::AtomicUsize, Arc}, path::{Path, PathBuf}, process::Command};
use whoisthere_core::{store::Store, win::{fetch::system_folder, folder as place_of, process, wall, wide, Place}};
use windows_sys::{core::GUID, Win32::{Foundation::*, System::{Com::*, Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}}};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PcPiper";
const OPENS: &str = r"Software\Classes\pcpiper";
/// How the addresses begin that the website opens this program with.
pub const LINK: &str = "pcpiper:";
const LINKED: &str = if DEV { "Local\\PcPiper-link-dev" } else { "Local\\PcPiper-link" };
const TASK: &str = "PcPiper";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const NO_WINDOW: u32 = 0x0800_0000;
/// What the second part says when the person did not allow it.
pub const REFUSED: i32 = 2;
const DEV: bool = cfg!(debug_assertions);
const CLOSE: &str = if DEV { "Local\\PcPiper-close-dev" } else { "Local\\PcPiper-close" };
const CLOSE_HELPER: &str = if DEV { "Local\\PcPiper-close-helper-dev" } else { "Local\\PcPiper-close-helper" };
pub const WINDOW: &str = if DEV { "Local\\PcPiper-native-dev" } else { "Local\\PcPiper-native" };
const HELPER: &str = if DEV { "Local\\PcPiper-helper-dev" } else { "Local\\PcPiper-helper" };

/// A folder for tests, which are not allowed to touch the computer. There nobody is asked, and Windows hears of nothing.
fn test_place() -> Option<PathBuf> { if DEV { std::env::var_os("PCPIPER_PLACE").map(PathBuf::from) } else { None } }
fn home() -> PathBuf { test_place().or_else(|| place_of(Place::Programs).map(|p| p.join("PcPiper"))).unwrap_or_default() }
/// The program that runs is the installed one.
pub fn installed() -> bool { std::env::current_exe().is_ok_and(|me| same(&me, &exe())) }
pub fn exe() -> PathBuf { home().join("PcPiper.exe") }
/// Where 0.0.1 was, for one person only and with the history inside.
fn old_home() -> Option<PathBuf> { if test_place().is_some() { return None; } place_of(Place::Local).map(|p| p.join("Programs").join("PcPiper")) }

/// What the person chose for the first time.
#[derive(Clone, Copy)]
struct Wish { background: bool, startup: bool, desktop: bool }

/// Where the part with the rights keeps a newer version for a moment. Only administrators can write there, so nobody can put another file in its place.
pub fn waiting() -> PathBuf { home().join("update") }
/// Tests do not have an hour.
pub fn hurry() -> bool { test_place().is_some() }
const UPDATES: &str = if DEV { "Local\\PcPiper-updates-dev" } else { "Local\\PcPiper-updates" };
/// What the window tells the part with the rights: apps go through its proxy, it is seen, only the small one is seen, the person wants the new version now. The last one is said by that part: it could not do it.
#[derive(Clone, Copy)]
pub enum Sign { Busy, Seen, Small, Now, Failed }
fn sign(s: Sign) -> String { format!("Local\\PcPiper-{}{}", ["busy", "seen", "small", "now", "failed"][s as usize], if DEV { "-dev" } else { "" }) }
pub fn shows(s: Sign) -> bool { runs(&sign(s)) }
/// A newer version takes the place of this one in a few minutes.
pub fn soon() -> bool { runs(UPDATES) }
pub fn announce() { let _ = first(UPDATES); }
pub fn open_now() -> bool { runs(WINDOW) }
/// The window leads apps through a proxy, Tor or a VPN just now. Nobody takes that away from under them.
pub fn busy() -> bool { shows(Sign::Busy) }
pub fn show(s: Sign, on: bool) { static HELD: Mutex<[Option<usize>; 5]> = Mutex::new([None; 5]); let mut h = HELD.lock().unwrap_or_else(|e| e.into_inner()); let h = &mut h[s as usize]; unsafe { if on && h.is_none() { *h = Some(CreateMutexW(std::ptr::null(), 0, wide(&sign(s)).as_ptr()) as usize); } else if !on { if let Some(x) = h.take() { CloseHandle(x as HANDLE); } } } }
/// How far the part with the rights is: 1 it closes the old version, 2 it copies, 3 it sets it up in Windows. The names go away with that part.
fn step_name(n: usize) -> String { format!("Local\\PcPiper-step-{n}{}", if DEV { "-dev" } else { "" }) }
fn step(n: usize) { unsafe { CreateMutexW(std::ptr::null(), 0, wide(&step_name(n)).as_ptr()); } if test_place().is_some() { std::thread::sleep(Duration::from_millis(250)); } }
/// What the window shows of it: the names of the steps, and which of them each of the five parts of the work is.
fn steps(remove: bool, old: bool) -> (&'static [&'static str], [usize; 5]) {
    if remove { (&["Permission from Windows", "Close PcPiper", "Take the program away", "Tidy up"], [0, 1, 2, 2, 3]) }
    else if old { (&["Permission from Windows", "Close the old version", "Copy the new version", "Set it up in Windows", "Start it again"], [0, 1, 2, 3, 4]) }
    else { (&["Permission from Windows", "Copy PcPiper", "Set it up in Windows", "Shortcuts and start"], [0, 1, 1, 2, 3]) }
}
/// Shows one step after the other, each long enough to be read, until all are done or `stop` says that it went wrong.
fn follow(w: slint::Weak<SetupWindow>, at: Arc<AtomicUsize>, stop: Arc<AtomicBool>, all: usize, which: [usize; 5]) {
    let (mut shown, mut since) = (0, std::time::Instant::now());
    while !stop.load(Relaxed) && (shown < all || since.elapsed() < Duration::from_millis(450)) {
        std::thread::sleep(Duration::from_millis(40));
        if at.load(Relaxed) < all { if let Some(n) = (1..=3).rev().find(|n| runs(&step_name(*n))) { at.fetch_max(which[n], Relaxed); } }
        if shown < at.load(Relaxed) && since.elapsed() >= Duration::from_millis(380) { shown += 1; since = std::time::Instant::now(); let _ = w.upgrade_in_event_loop(move |w| w.set_step(shown as i32)); }
    }
}
/// Only the installed program, and only with the rights, looks after its own replacement.
fn guard(who: String) { static ONE: std::sync::Once = std::sync::Once::new(); if installed() && (process::me().1 || hurry()) { ONE.call_once(|| { std::thread::spawn(move || update::guard(&who)); }); } }
/// The part with the rights runs, and is the installed one.
pub fn helped() -> bool { installed() && runs(HELPER) }
/// How the window comes back after an update: as the small one, or only beside the clock. Explorer passes no words on, so they lie in a file for a moment.
fn as_file() -> PathBuf { backend::data_dir().join("as") }
pub fn as_before() -> Option<String> { let f = as_file(); let s = std::fs::read_to_string(&f).ok()?; let new = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t < Duration::from_secs(90)); let _ = std::fs::remove_file(f); Some(s).filter(|s| new && matches!(s.as_str(), "small" | "tray")) }
/// The counting goes on, and a window that was open comes back. Explorer opens it, so it has no rights that it should not have.
fn again(open: bool, how: &str) {
    if open && !how.is_empty() { let _ = std::fs::write(as_file(), how); }
    if hurry() { let _ = Command::new(exe()).arg("background").current_dir(home()).spawn(); return; }
    for _ in 0..5 { let _ = schtasks(&["/run", "/tn", TASK]); std::thread::sleep(Duration::from_secs(2)); if runs(HELPER) { break; } }
    if open { if let Some(w) = system_folder().parent() { let _ = Command::new(w.join("explorer.exe")).arg(exe()).spawn(); } }
}

/// None: neither to install nor to remove, so the program itself is wanted.
pub fn run(args: &[String]) -> Result<Option<i32>, slint::PlatformError> {
    let has = |a: &str| args.iter().any(|x| x == a); let word = args.get(1).map_or("", |a| a.as_str());
    let me = std::env::current_exe().unwrap_or_default(); let there = same(&me, &exe());
    // The part with the rights. It has no window, so it says itself what went wrong.
    if word == "place" || word == "unplace" {
        let r = if word == "place" { place(&me, args.get(2).map_or("", |s| s.as_str())) } else { unplace() };
        if let Err(e) = &r { if test_place().is_none() { unsafe { MessageBoxW(std::ptr::null_mut(), wide(e).as_ptr(), wide("PcPiper").as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND); } } }
        return Ok(Some(r.is_err() as i32));
    }
    // The part with the rights fetched this newer version, because the one that is here has a known problem.
    if word == "replace" {
        let open = runs(WINDOW); let how = if shows(Sign::Seen) { "" } else if shows(Sign::Small) { "small" } else { "tray" }; let r = place(&me, args.get(2).map_or("", |s| s.as_str())); if let Err(e) = &r { report::note("error", e); }
        // Whatever came of it, it goes on as before.
        again(open, how); return Ok(Some(r.is_err() as i32));
    }
    // The part without a window that Windows starts.
    if word == "background" {
        // Turned off under "Startup apps" of Windows: then only an open window needs it.
        if tray::denied() && !runs(WINDOW) || !first(HELPER) { return Ok(Some(0)); }
        guard(process::me().0);
        let r = helper::background(&backend::data_dir(), CLOSE_HELPER, || runs(WINDOW)); if matches!(r, Ok(true)) { update::leave(); } return Ok(Some(r.is_err() as i32));
    }
    // Windows starts this with the person, and shows it under "Startup apps". It only sees to it that the part above runs.
    if word == "start" { if there { awake(); } return Ok(Some(0)); }
    if word == "mend" { return Ok(Some(match args.get(2) { Some(w) if there && is_person(w) => task(&exe(), &home(), w).is_err() as i32, _ => 1 })); }
    let remove = word == "remove"; let named = me.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup"));
    let install = !there && if DEV { named && (word.is_empty() || word.starts_with("--")) } else { true };
    if !install && !remove { return Ok(None); }
    let old = exe().is_file();
    if has("--silent") {
        let r = if remove { take_away(has("--history"), &|| ()).map(|_| ()) } else { put((!old).then_some(Wish { background: true, startup: true, desktop: true }), false, None, &|| ()) };
        // Opening it starts the counting too.
        if r.is_ok() && !remove { if has("--open") { open(); } else if test_place().is_none() { let _ = schtasks(&["/run", "/tn", TASK]); } }
        return Ok(Some(match r { Ok(()) => 0, Err(e) => { eprintln!("{e}"); if e == NOT_ALLOWED { REFUSED } else { 1 } } }));
    }

    select()?;
    let w = SetupWindow::new()?;
    look::dress(&w, "ash", "liquid", "");
    w.set_place(home().display().to_string().into()); w.set_first(!remove && !old); w.set_desk(!remove && old); let was = |k: &str| if old { Store::open(&backend::data_dir().join("whoisthere.db")).ok().and_then(|s| s.setting(k).ok().flatten()) } else { None }; if old { w.set_startup_on(was("startup").as_deref() != Some("false") && was("background").as_deref() != Some("false") && !tray::denied()); }
    if remove {
        w.set_heading("Remove PcPiper".into()); w.set_about("The program, its task and its shortcuts go away.".into()); w.set_go("Remove".into()); w.set_history_tick(true);
    } else {
        w.set_heading(format!("{} PcPiper {VERSION}", if old { "Update" } else { "Install" }).into());
        w.set_about(if old { "Your history and settings stay." } else { "Windows asks for administrator access once." }.into()); w.set_go(if old { "Update" } else { "Install" }.into());
    }
    // The mushroom is drawn for just these points of the screen. It jumps, rests, and jumps again; while Windows is asked it does not rest. A jump always goes to its end.
    fn lively(w: slint::Weak<SetupWindow>, began: std::time::Instant, after: std::time::Duration) {
        slint::Timer::single_shot(after, move || { let Some(w) = w.upgrade() else { return }; let (n, next) = kit::film(began.elapsed().as_secs_f64(), 30.0); let step = kit::jump(n); let again = n >= 130 || step.is_none() && w.get_busy();
            let size = (w.get_mark() * w.window().scale_factor()).round() as u32; if n <= 49 || w.get_logo().size().width != size { w.set_logo(kit::mushroom(step.unwrap_or(kit::Step(0, false)), size)); }
            lively(w.as_weak(), if again { std::time::Instant::now() } else { began }, std::time::Duration::from_secs_f64(next)); });
    }
    w.set_logo(kit::mushroom(kit::Step(0, false), (w.get_mark() * w.window().scale_factor()).round() as u32));
    lively(w.as_weak(), std::time::Instant::now(), std::time::Duration::ZERO);
    let me_too = w.as_weak();
    w.on_drag(move || if let Some(w) = me_too.upgrade() { w.window().with_winit_window(|w| w.drag_window()); });
    let me_too = w.as_weak(); w.on_shut(move || { if me_too.upgrade().is_some_and(|w| w.get_busy()) { return; } let _ = slint::quit_event_loop(); });
    w.on_terms(|| { let _ = backend::browse("https://github.com/QudsLab/PcPiper/blob/main/docs/vpn-programs.md"); });
    let weak = w.as_weak();
    w.on_act(move || {
        let Some(w) = weak.upgrade() else { return }; if w.get_busy() { return; } if w.get_ready() { open(); let _ = slint::quit_event_loop(); return; } w.set_trouble("".into());
        let (names, which) = steps(remove, old); let said = (w.get_heading(), w.get_about()); w.set_steps(slint::ModelRc::from(names.iter().map(|n| slint::SharedString::from(*n)).collect::<Vec<_>>().as_slice())); w.set_step(0); w.set_hint("Press Yes when Windows asks".into());
        w.set_heading(if remove { "Removing PcPiper".into() } else { format!("{} PcPiper {VERSION}", if old { "Updating to" } else { "Installing" }) }.into()); w.set_about("This takes a few seconds.".into()); w.set_busy(true);
        let (at, stop) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false))); let show = { let (w, at, stop) = (w.as_weak(), at.clone(), stop.clone()); std::thread::spawn(move || follow(w, at, stop, names.len(), which)) };
        let desk = !remove && w.get_desktop_on(); let wish = (!old).then_some(Wish { background: w.get_background_on(), startup: w.get_background_on() && w.get_startup_on(), desktop: w.get_desktop_on() }); let start = (old && !remove).then(|| w.get_startup_on()); let (weak, history) = (w.as_weak(), w.get_history_on());
        std::thread::spawn(move || {
            let late = || { at.fetch_max(which[4], Relaxed); }; let r = if remove { take_away(history, &late) } else { put(wish, desk, start, &late).map(|_| counts()) };
            if r.is_ok() { at.store(names.len(), Relaxed); } else { stop.store(true, Relaxed); } let _ = show.join();
            let _ = weak.upgrade_in_event_loop(move |w| { w.set_busy(false); match r {
                Ok(on) if !remove => { w.set_done(true); w.set_ready(true); w.set_heading(format!("PcPiper {VERSION} is ready").into()); w.set_about(if old { "You have the newest version." } else { "Thank you for trying it." }.into()); w.set_counts(if on { "It counts already, in the background." } else { "It counts as soon as you open it." }.into()); w.set_go("Open now".into()); w.set_leave("Later".into()); }
                Ok(rest) => { w.set_done(true); w.set_leave("Close".into()); w.set_go("".into()); w.set_heading("PcPiper is removed".into()); w.set_about(if rest { "Your history is still in this folder." } else { "Nothing of it is left." }.into()); if rest { w.set_place(backend::data_dir().display().to_string().into()); } }
                Err(e) => { w.set_heading(said.0); w.set_about(said.1); w.set_trouble(e.into()); }
            } });
        });
    });
    middle(w.window()); w.show()?; middle(w.window()); round(w.window()); badge(w.window());
    // `PCPIPER_SETUP_PICTURE=first.png`: only a picture of the window, nothing is installed.
    #[cfg(debug_assertions)] if let Ok(to) = std::env::var("PCPIPER_SETUP_PICTURE") { if to.contains("first") { w.set_first(true); w.set_desk(false); } if to.contains("ready") { w.set_done(true); w.set_ready(true); w.set_counts("It counts already, in the background.".into()); w.set_go("Open now".into()); w.set_leave("Later".into()); } let w = w.as_weak(); slint::Timer::single_shot(std::time::Duration::from_millis(900), move || { if let Some(b) = w.upgrade().and_then(|w| w.window().take_snapshot().ok()) { let _ = std::fs::write(&to, b.as_bytes()); println!("{}x{}", b.width(), b.height()); } let _ = slint::quit_event_loop(); }); }
    // `PCPIPER_SETUP_FILM=folder`, only into a test folder: it is done for real there, with a picture every 150 ms.
    #[cfg(debug_assertions)] if let (Ok(to), Some(_)) = (std::env::var("PCPIPER_SETUP_FILM"), test_place()) {
        fn shot(w: slint::Weak<SetupWindow>, to: String, n: usize) { slint::Timer::single_shot(Duration::from_millis(150), move || { let Some(u) = w.upgrade() else { return }; if let Ok(b) = u.window().take_snapshot() { let _ = std::fs::write(format!("{to}/{n:03}-{}x{}.raw", b.width(), b.height()), b.as_bytes()); } if n == 3 { u.invoke_act(); } if n > 45 { let _ = slint::quit_event_loop(); return; } shot(w, to, n + 1); }); }
        shot(w.as_weak(), to, 0);
    }
    slint::run_event_loop()?;
    Ok(Some(0))
}
/// Into the middle of the main screen, without the taskbar. Before it is shown its size is reckoned, after that it is known.
fn middle(w: &slint::Window) {
    use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
    let mut a: RECT = unsafe { std::mem::zeroed() }; if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut a as *mut RECT).cast(), 0) } == 0 { return; }
    let s = w.size(); let (x, y) = if w.is_visible() && s.width > 0 { (s.width as i32, s.height as i32) } else { let k = unsafe { GetDpiForSystem() } as f32 / 96.0; ((WIDE * k) as i32, (HIGH * k) as i32) };
    w.set_position(slint::PhysicalPosition::new(a.left + (a.right - a.left - x) / 2, a.top + (a.bottom - a.top - y) / 2));
}
/// The size in `setup.slint`.
const WIDE: f32 = 720.0; const HIGH: f32 = 508.0;
/// From now on it counts without a window, when that is wanted. The task looks into the settings itself.
fn counts() -> bool { if test_place().is_some() { return true; } let _ = schtasks(&["/run", "/tn", TASK]); for _ in 0..30 { if runs(HELPER) { std::thread::sleep(Duration::from_millis(1500)); return runs(HELPER); } std::thread::sleep(Duration::from_millis(100)); } false }
fn open() { let _ = Command::new(exe()).arg("updated").current_dir(home()).spawn(); }

fn folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let mut p = std::ptr::null_mut();
        let ok = SHGetKnownFolderPath(id, KF_FLAG_CREATE as u32, std::ptr::null_mut(), &mut p) == 0;
        let r = ok.then(|| PathBuf::from(whoisthere_core::win::text_at(p)));
        CoTaskMemFree(p.cast()); r
    }
}
/// Is there a program that took this name?
fn runs(name: &str) -> bool { unsafe { let h = OpenMutexW(0x0010_0000, 0, wide(name).as_ptr()); if h.is_null() { return GetLastError() == ERROR_ACCESS_DENIED; } CloseHandle(h); true } }
/// The installer may ask the program to close, so it can take its place. Then everything is written down as always.
pub fn wait_to_close() {
    unsafe { let h = CreateEventW(std::ptr::null(), 0, 0, wide(CLOSE).as_ptr()); if h.is_null() || WaitForSingleObject(h, INFINITE) != 0 { return; } }
    let _ = slint::invoke_from_event_loop(|| { let _ = slint::quit_event_loop(); });
}
/// Such an address may only be this long, and says nothing but letters, numbers and what belongs to an address.
fn link_file() -> PathBuf { backend::data_dir().join("link") }
pub fn hand_over(l: &str) {
    if l.len() > 600 || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b":/?&=-_.%".contains(&b)) { return; }
    let _ = std::fs::create_dir_all(backend::data_dir()); if std::fs::write(link_file(), l).is_ok() { unsafe { let h = OpenEventW(EVENT_MODIFY_STATE, 0, wide(LINKED).as_ptr()); if !h.is_null() { SetEvent(h); CloseHandle(h); } } }
}
/// The window waits for such addresses as long as it is open. One that waits already is taken at once.
pub fn wait_for_links() {
    let h = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(LINKED).as_ptr()) };
    loop {
        let old = std::fs::metadata(link_file()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > Duration::from_secs(120));
        if let Ok(l) = std::fs::read_to_string(link_file()) { let _ = std::fs::remove_file(link_file()); if !old { big::go(big::To::Account); account::link(&l); } }
        if h.is_null() || unsafe { WaitForSingleObject(h, INFINITE) } != 0 { return; }
    }
}
/// Closes the window or the part without one, when it runs.
fn close(name: &str, event: &str) -> Result<(), String> {
    if !runs(name) { return Ok(()); }
    unsafe { let h = OpenEventW(EVENT_MODIFY_STATE, 0, wide(event).as_ptr()); if !h.is_null() { SetEvent(h); CloseHandle(h);
        for _ in 0..200 { std::thread::sleep(Duration::from_millis(100)); if !runs(name) { return Ok(()); } } } }
    Err("PcPiper is open. Close it, then try again.".into())
}
/// Ends the part without a window.
pub fn let_go() { let _ = close(HELPER, CLOSE_HELPER); }
fn links() -> [Option<PathBuf>; 2] { if let Some(p) = test_place() { let p = p.with_extension("links"); let _ = std::fs::create_dir_all(&p); return [Some(p.join("menu.lnk")), Some(p.join("desk.lnk"))]; } [&FOLDERID_Programs, &FOLDERID_Desktop].map(|f| folder(f).map(|p| p.join("PcPiper.lnk"))) }
fn say(what: &str) -> impl Fn(std::io::Error) -> String + '_ { move |e| format!("{what}: {e}") }

const NOT_ALLOWED: &str = "You did not allow it, so nothing was changed.";
/// Starts this file once more, as administrator, and waits for it. Windows asks the person.
fn with_rights(args: &str) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?; let failed = || Err("That did not work, so nothing was changed.".to_string());
    if test_place().is_some() { return if Command::new(me).args(args.split(' ')).status().is_ok_and(|s| s.success()) { Ok(()) } else { failed() }; }
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let (verb, file, args) = (wide("runas"), wide(&me.to_string_lossy()), wide(args)); let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC; (i.lpVerb, i.lpFile, i.lpParameters, i.nShow) = (verb.as_ptr(), file.as_ptr(), args.as_ptr(), SW_HIDE);
        let ok = ShellExecuteExW(&mut i) != 0; let why = GetLastError(); CoUninitialize();
        if !ok { return Err(if why == ERROR_CANCELLED { NOT_ALLOWED.into() } else { std::io::Error::from_raw_os_error(why as i32).to_string() }); }
        if i.hProcess.is_null() { return failed(); } let mut code = 1; WaitForSingleObject(i.hProcess, INFINITE); GetExitCodeProcess(i.hProcess, &mut code); CloseHandle(i.hProcess);
        if code == 0 { Ok(()) } else { failed() }
    }
}

/// Installs, or with no wish updates: then everything the person chose stays.
fn put(wish: Option<Wish>, desk: bool, start: Option<bool>, late: &dyn Fn()) -> Result<(), String> {
    if let Some(w) = wish {
        // A copy from before this installer may be open. Its history comes along.
        close(WINDOW, CLOSE)?; bring()?;
        let data = backend::data_dir(); std::fs::create_dir_all(&data).map_err(say("The folder for the history could not be made"))?;
        let s = Store::open(&data.join("whoisthere.db")).map_err(|e| e.to_string())?; for (k, on) in [("background", w.background), ("startup", w.startup)] { s.set(k, if on { "true" } else { "false" }).map_err(|e| e.to_string())?; }
        // The programs for a VPN come when it opens: the line above the button says so.
        if s.setting("ready").ok().flatten().is_none() { s.set("ready", r#"{"agreed":true}"#).map_err(|e| e.to_string())?; }
        // What it is for is asked inside, once, and can be skipped there.
        if wish.is_some() { s.set("asks", "true").map_err(|e| e.to_string())?; }
    }
    with_rights(&format!("place {}", process::me().0))?;
    late(); begin(start)?;
    let [menu, at] = links(); link(&menu.ok_or("Windows did not say where the Start menu is.")?, &exe(), &home())?;
    // A shortcut that was there leads to the new place; one that was not wanted is not made.
    if let Some(d) = at.filter(|d| desk || wish.is_some_and(|w| w.desktop) || d.is_file()) { link(&d, &exe(), &home())?; }
    if let Some(old) = old_home() { for f in ["PcPiper.exe", "PcPiper.old", "PcPiper.new"] { let _ = std::fs::remove_file(old.join(f)); } let _ = std::fs::remove_dir(old); unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(KEY).as_ptr()); } }
    Ok(())
}
/// The entry that starts it with Windows, as the settings want it. Some: the person chose just now, in the window of an update.
fn begin(start: Option<bool>) -> Result<(), String> {
    let s = Store::open(&backend::data_dir().join("whoisthere.db")).map_err(|e| e.to_string())?; let on = |k: &str, or: bool| s.setting(k).ok().flatten().map_or(or, |v| v == "true");
    if let Some(yes) = start { for k in ["startup", "background"] { if yes || k == "startup" { s.set(k, if yes { "true" } else { "false" }).map_err(|e| e.to_string())?; } } if yes && test_place().is_none() { tray::allow(); } }
    if test_place().is_some() { return Ok(()); } tray::entry(on("tray", false), on("background", true) && on("startup", true)).map_err(|e| format!("Windows did not take the entry for its start: {e}"))
}
fn is_person(who: &str) -> bool { who.starts_with("S-1-") && who.chars().all(|c| c.is_ascii_digit() || c == '-' || c == 'S') }
/// The part without a window runs, or is started now. When its task is gone, Windows asks the person once for each version, and the task is made again.
pub fn awake() {
    if tray::denied() || runs(HELPER) || schtasks(&["/run", "/tn", TASK]).is_ok() { return; }
    let Ok(s) = Store::open(&backend::data_dir().join("whoisthere.db")) else { return }; let off = |k: &str| s.setting(k).ok().flatten().is_some_and(|v| v == "false"); let asked = json!(VERSION).to_string();
    if off("background") || off("startup") || s.setting("askedRights").ok().flatten().as_ref() == Some(&asked) { return; }
    let _ = s.set("askedRights", &asked); drop(s); if with_rights(&format!("mend {}", process::me().0)).is_ok() { let _ = schtasks(&["/run", "/tn", TASK]); }
}
/// The history of 0.0.1, which was installed for one person and kept it beside itself. It is copied, so nothing is lost.
fn bring() -> Result<(), String> {
    let to = backend::data_dir(); let full = |p: &Path| p.join("whoisthere.db").is_file(); if full(&to) { return Ok(()); }
    let near = old_home().into_iter().map(|p| p.join("data")).find(|p| full(p) && !same(p, &to)); let Some(from) = near else { return Ok(()) };
    let part = to.with_extension("part"); let no = say("The history could not be brought along"); let _ = std::fs::remove_dir_all(&part);
    copy(&from, &part).map_err(&no)?;
    if to.exists() { copy(&part, &to).map_err(&no)?; std::fs::remove_dir_all(&part).map_err(&no) } else { std::fs::rename(&part, &to).map_err(&no) }
}
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? { let f = f?; let (name, kind) = (f.file_name(), f.file_type()?); if kind.is_dir() { if name != "webview" && name != "packets" && name != "update" { copy(&f.path(), &to.join(name))?; } } else if kind.is_file() { std::fs::copy(f.path(), to.join(name))?; } } Ok(())
}

/// With the rights: the program into its folder, the entry, the task.
fn place(me: &Path, who: &str) -> Result<(), String> {
    if !is_person(who) { return Err("Windows did not say who you are.".into()); }
    let (home, exe) = (home(), exe()); let new = std::fs::read(me).map_err(say("The file could not be read"))?;
    std::fs::create_dir_all(&home).map_err(say("The folder could not be made"))?;
    step(1); close(WINDOW, CLOSE)?; close(HELPER, CLOSE_HELPER)?; step(2);
    // First all of it beside the old one, so a full disk never leaves half a program.
    update::put(&exe, &new)?;
    step(3); if test_place().is_none() { if let Err(e) = enter(&exe, &home).and_then(|_| task(&exe, &home, who)) { update::back(&exe); return Err(e); } }
    let _ = std::fs::remove_file(home.join("PcPiper.old"));
    Ok(())
}
/// Only the installed program has a task. One that was deleted or changed is made again.
pub fn mend(who: &str) {
    if is_person(who) && test_place().is_none() && std::env::current_exe().is_ok_and(|me| same(&me, &exe())) { let _ = task(&exe(), &home(), who); guard(who.into()); }
}
fn schtasks(args: &[&str]) -> Result<(), String> {
    let o = Command::new(system_folder().join("schtasks.exe")).args(args).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(format!("Windows did not take the task: {}", String::from_utf8_lossy(&o.stderr).trim())) }
}
fn task(exe: &Path, home: &Path, who: &str) -> Result<(), String> {
    let file = home.join("task.xml"); let b: Vec<u8> = [0xfeffu16].into_iter().chain(task_text(exe, home, who).encode_utf16()).flat_map(u16::to_le_bytes).collect(); std::fs::write(&file, b).map_err(say("The task could not be written"))?;
    let r = schtasks(&["/create", "/tn", TASK, "/xml", &file.to_string_lossy(), "/f"]); let _ = std::fs::remove_file(file); r
}
/// Only administrators can change the task or the program it starts. The person may read and start it.
fn task_text(exe: &Path, home: &Path, who: &str) -> String {
    let x = |p: &Path| p.to_string_lossy().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"); let (exe, home) = (x(exe), x(home));
    format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Author>QudsLab</Author><Description>Counts what every app uses, without a window. It can be turned off in the settings of PcPiper.</Description><SecurityDescriptor>D:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;GRGX;;;{who})</SecurityDescriptor></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{who}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{who}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><AllowHardTerminate>true</AllowHardTerminate><StartWhenAvailable>false</StartWhenAvailable><AllowStartOnDemand>true</AllowStartOnDemand><Enabled>true</Enabled><Hidden>false</Hidden><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>6</Priority></Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>background</Arguments><WorkingDirectory>{home}</WorkingDirectory></Exec></Actions>
</Task>"#)
}
/// The entry under Installed apps.
fn enter(exe: &Path, home: &Path) -> Result<(), String> {
    let size = std::fs::metadata(exe).map_or(0, |m| m.len() / 1024) as u32;
    let path = exe.display();
    for (name, value) in [
        ("DisplayName", "PcPiper".to_string()), ("DisplayVersion", VERSION.into()), ("Publisher", "QudsLab".into()), ("DisplayIcon", format!("{path},0")), ("InstallLocation", home.display().to_string()),
        ("UninstallString", format!("\"{path}\" remove")), ("QuietUninstallString", format!("\"{path}\" remove --silent")), ("URLInfoAbout", "https://github.com/QudsLab/PcPiper".into()),
    ] { let v = wide(&value); reg(name, REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2)?; }
    // Addresses that begin with pcpiper: open the program. The website uses them to sign in.
    for (key, name, value) in [("", "", "URL:PcPiper".to_string()), ("", "URL Protocol", String::new()), (r"\DefaultIcon", "", format!("{path},0")), (r"\shell\open\command", "", format!("\"{path}\" \"%1\""))] {
        let v = wide(&value); let e = unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, wide(&format!("{OPENS}{key}")).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2) }; if e != 0 { return Err(say("Windows did not take the entry")(std::io::Error::from_raw_os_error(e as i32))); }
    }
    for (name, n) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", size)] { reg(name, REG_DWORD, (&n as *const u32).cast(), 4)?; }
    Ok(())
}
fn reg(name: &str, kind: u32, data: *const core::ffi::c_void, size: u32) -> Result<(), String> {
    match unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, wide(KEY).as_ptr(), wide(name).as_ptr(), kind, data, size) } { 0 => Ok(()), e => Err(say("Windows did not take the entry")(std::io::Error::from_raw_os_error(e as i32))) }
}

/// True: the history is still there.
fn take_away(history: bool, late: &dyn Fn()) -> Result<bool, String> {
    with_rights("unplace")?; late();
    // After a crash the proxy setting of Windows may still lead here. Another copy that runs keeps its own.
    if test_place().is_none() && !old_runs() && first(WINDOW) { tunnels::tidy(); }
    tools::tidy(); if test_place().is_none() { tray::forget(); }
    for l in links().into_iter().flatten() { if l.is_file() { std::fs::remove_file(&l).map_err(say("A shortcut could not be deleted"))?; unsafe { SHChangeNotify(SHCNE_DELETE as i32, SHCNF_PATHW | SHCNF_FLUSH, wide(&l.to_string_lossy()).as_ptr().cast(), std::ptr::null()); } } }
    let data = backend::data_dir(); if history && data.exists() { std::fs::remove_dir_all(&data).map_err(say("The history could not be deleted"))?; }
    Ok(data.exists())
}
/// With the rights: everything that `place` made, and the rules that stay without the program.
fn unplace() -> Result<(), String> {
    let (home, exe) = (home(), exe()); step(1); close(WINDOW, CLOSE)?; close(HELPER, CLOSE_HELPER)?; step(2);
    if test_place().is_none() { let _ = schtasks(&["/delete", "/tn", TASK, "/f"]); let _ = wall::forget(); let _ = whoisthere_core::hosts::off(); let _ = whoisthere_core::hosts::mine(&[]); let _ = whoisthere_core::win::pages::put(&[]); }
    for f in ["PcPiper.old", "PcPiper.new"] { let _ = std::fs::remove_file(home.join(f)); } let _ = std::fs::remove_dir_all(waiting());
    if exe.is_file() {
        if std::env::current_exe().is_ok_and(|me| same(&me, &exe)) {
            // A program that runs can be moved, but not deleted. So it gets another name, and is deleted once it has ended.
            let away = home.join("PcPiper.old"); std::fs::rename(&exe, &away).map_err(say("The program could not be deleted"))?;
            let (p, dir) = (away.display(), home.display());
            let _ = Command::new(system_folder().join("cmd.exe")).raw_arg(format!("/d /c \"for /l %i in (1,1,600) do @if exist \"{p}\" (del /f /q \"{p}\" >nul 2>nul & if exist \"{p}\" ping -n 2 127.0.0.1 >nul) else (rd \"{dir}\" 2>nul & exit)\""))
                .current_dir(system_folder()).creation_flags(NO_WINDOW).spawn();
        } else { std::fs::remove_file(&exe).map_err(say("The program could not be deleted"))?; let _ = std::fs::remove_dir(&home); }
    }
    if test_place().is_none() { unsafe { for k in [KEY, OPENS] { RegDeleteTreeW(HKEY_LOCAL_MACHINE, wide(k).as_ptr()); } } }
    Ok(())
}
fn same(a: &Path, b: &Path) -> bool { matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b) }

/// A shortcut. Windows only makes them through objects, whose functions are called here by their place in the table.
fn link(at: &Path, to: &Path, folder: &Path) -> Result<(), String> {
    type Obj = *mut *const [usize; 21];
    type Text = unsafe extern "system" fn(Obj, *const u16) -> i32;
    const LINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    const FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    unsafe fn free(o: Obj) { unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(Obj) -> u32>((**o)[2])(o); } }
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let mut l: Obj = std::ptr::null_mut();
        let mut r = CoCreateInstance(&ShellLink, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &LINK, (&mut l as *mut Obj).cast());
        if r >= 0 {
            // SetDescription, SetWorkingDirectory, SetPath
            for (place, text) in [(7, "What every app uses, and who it talks to"), (9, &*folder.to_string_lossy()), (20, &*to.to_string_lossy())] {
                if r >= 0 { r = std::mem::transmute::<usize, Text>((**l)[place])(l, wide(text).as_ptr()); }
            }
            // SetIconLocation: said outright, so a picture of an older version is not kept.
            if r >= 0 { r = std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const u16, i32) -> i32>((**l)[17])(l, wide(&to.to_string_lossy()).as_ptr(), 0); }
            let mut f: Obj = std::ptr::null_mut();
            if r >= 0 { r = std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const GUID, *mut Obj) -> i32>((**l)[0])(l, &FILE, &mut f); }
            if r >= 0 {
                r = std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const u16, i32) -> i32>((**f)[6])(f, wide(&at.to_string_lossy()).as_ptr(), 1);
                free(f);
            }
            free(l);
        }
        CoUninitialize();
        // The desktop shows it at once, not only after the next look into the folder.
        let (at16, dir16) = (wide(&at.to_string_lossy()), wide(&at.parent().unwrap_or(at).to_string_lossy()));
        SHChangeNotify(SHCNE_CREATE as i32, SHCNF_PATHW, at16.as_ptr().cast(), std::ptr::null()); SHChangeNotify(SHCNE_UPDATEITEM as i32, SHCNF_PATHW, at16.as_ptr().cast(), std::ptr::null()); SHChangeNotify(SHCNE_UPDATEDIR as i32, SHCNF_PATHW | SHCNF_FLUSH, dir16.as_ptr().cast(), std::ptr::null()); SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
        if r >= 0 && !at.is_file() { return Err(format!("The shortcut could not be made in {}.", at.parent().unwrap_or(at).display())); }
        if r < 0 { Err(format!("The shortcut could not be made (0x{r:08x}).")) } else { Ok(()) }
    }
}

#[test]
fn makes_a_shortcut() {
    let dir = std::env::temp_dir().join(format!("pcpiper-link-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (at, exe) = (dir.join("PcPiper.lnk"), std::env::current_exe().unwrap());
    link(&at, &exe, &dir).unwrap();
    let b = std::fs::read(&at).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(&b[..8], &[0x4c, 0, 0, 0, 1, 0x14, 2, 0]);
    let name: Vec<u8> = exe.file_name().unwrap().to_string_lossy().encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert!(b.windows(name.len()).any(|w| w == name));
}

#[test]
fn writes_a_task() {
    let t = task_text(Path::new(r"C:\A & B\PcPiper.exe"), Path::new(r"C:\A & B"), "S-1-5-21-1");
    assert!(t.contains(r"<Command>C:\A &amp; B\PcPiper.exe</Command>") && t.contains("<RunLevel>HighestAvailable</RunLevel>") && t.matches("S-1-5-21-1").count() == 3);
    assert!(place(Path::new("x"), "S-1-5</UserId>").is_err()); let me = process::me().0; assert!(me.starts_with("S-1-5-"), "{me}");
}
#[test]
fn brings_the_history() {
    let d = std::env::temp_dir().join(format!("pcpiper-bring-{}", std::process::id())); std::fs::create_dir_all(d.join("a/disk")).unwrap(); std::fs::create_dir_all(d.join("a/webview")).unwrap();
    std::fs::write(d.join("a/whoisthere.db"), "mine").unwrap(); std::fs::write(d.join("a/disk/C.scan"), "c").unwrap(); copy(&d.join("a"), &d.join("b")).unwrap();
    assert!(d.join("a/whoisthere.db").is_file() && d.join("b/whoisthere.db").is_file() && d.join("b/disk/C.scan").is_file() && !d.join("b/webview").exists()); std::fs::remove_dir_all(d).unwrap();
}
