// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What Linux and macOS each do in their own way for the windows of this program: dialogs, the browser, the clock.
use crate::*;
use std::{io::{Read, Write}, os::{fd::AsRawFd, unix::net::{UnixListener, UnixStream}}, path::{Path, PathBuf}, process::{Command, Stdio}};

const MAC: bool = cfg!(target_os = "macos");

/// Gives back memory that is free. The systems do it by themselves too, only later.
pub fn tidy(_all_of_it: bool) { #[cfg(all(target_os = "linux", target_env = "gnu"))] unsafe { libc::malloc_trim(0); } }
pub fn round(_: &slint::Window) {}
/// The picture in the bar, where the system does not take it from the installed program.
pub fn badge(w: &slint::Window) {
    if MAC { return; } let Some(p) = pcpiper_ui::kit::decode(include_bytes!("../../assets/icon-128.png")) else { return };
    w.with_winit_window(|w| w.set_window_icon(winit::window::Icon::from_rgba(p.as_bytes().to_vec(), p.width(), p.height()).ok()));
}
/// Other systems have no soft glass for such a window.
pub fn front() -> Option<(u32, bool)> { None }
pub fn little(w: &slint::Window) { badge(w); w.with_winit_window(|w| w.set_resizable(false)); }
pub fn menu_theme(_dark: bool) {}
pub fn old_runs() -> bool { false }

/// One program of a name: windows that write the same history twice would count twice. The file stays locked until this one ends.
pub fn first(_: &str) -> bool {
    let dir = backend::data_dir(); let _ = std::fs::create_dir_all(&dir); let Ok(f) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("runs")) else { return true };
    let mine = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0; if mine { std::mem::forget(f); } mine
}
fn door() -> PathBuf { backend::data_dir().join("open") }
/// Tells the one that runs to come to the front, or gives it an address of the website.
pub fn tell(what: &str) -> bool { UnixStream::connect(door()).and_then(|mut s| s.write_all(what.as_bytes())).is_ok() }
pub fn show_other() { tell("show"); }
/// Waits for such words as long as the program is open.
pub fn listen() {
    // Only the one that runs gets here, so what lies there is left from before.
    let _ = std::fs::remove_file(door()); let Ok(l) = UnixListener::bind(door()) else { return }; { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(door(), std::fs::Permissions::from_mode(0o600)); }
    for s in l.incoming().flatten() {
        let _ = s.set_read_timeout(Some(Duration::from_secs(2))); let mut t = String::new(); if s.take(700).read_to_string(&mut t).is_err() { continue; }
        #[cfg(target_os = "linux")] if t == "account" { account::again(); continue; }
        #[cfg(target_os = "linux")] if headless::ON.load(Relaxed) { if t == "leave" { headless::STOP.store(true, Relaxed); } continue; }
        if t == "show" { big::go(big::To::Here); } else if t.starts_with(setup::LINK) { big::go(big::To::Account); account::link(&t); }
    }
}
/// The person signs out, or stops the program from a terminal: the last minute is still written down.
/// Has to be called before there is a second thread.
pub fn heed() {
    unsafe {
        let mut s: libc::sigset_t = std::mem::zeroed(); libc::sigemptyset(&mut s); for n in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] { libc::sigaddset(&mut s, n); } libc::pthread_sigmask(libc::SIG_BLOCK, &s, std::ptr::null_mut());
        std::thread::spawn(move || { let mut n = 0; libc::sigwait(&s, &mut n); #[cfg(target_os = "linux")] headless::STOP.store(true, Relaxed); let _ = slint::invoke_from_event_loop(|| { let _ = slint::quit_event_loop(); }); std::thread::sleep(Duration::from_secs(5)); std::process::exit(0); });
    }
}
/// Drawn by the processor alone: a graphics driver would take more memory than all of this program.
pub fn select() -> Result<(), slint::PlatformError> {
    let b = slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into());
    // The same name as the file that describes the program, so the bar knows which picture belongs to the window.
    #[cfg(target_os = "linux")] let b = b.with_winit_window_attributes_hook(|a| { use winit::platform::wayland::WindowAttributesExtWayland; a.with_name("pcpiper", "pcpiper") });
    b.select()
}

/// What a program says. None: it is not there. Err: it ended without an answer.
fn said(program: &str, words: &[&str]) -> Option<Result<String, String>> {
    let o = Command::new(program).args(words).stdin(Stdio::null()).output().ok()?;
    Some(if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) })
}
/// Linux has no dialog of its own; each desktop brings a program for it.
fn dialog(zenity: &[&str], kdialog: &[&str]) -> Result<Option<PathBuf>, String> {
    let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE")); let both = [("zenity", zenity), ("kdialog", kdialog)];
    for i in if kde { [1, 0] } else { [0, 1] } { if let Some(r) = said(both[i].0, both[i].1) { return Ok(r.ok().filter(|p| !p.is_empty()).map(PathBuf::from)); } }
    Err("Your desktop has no program that asks for a file. Install zenity or kdialog.".into())
}
/// The words are given apart from the script, so a name can not become a part of it.
fn script(lines: &[&str], words: &[&str]) -> Result<Option<PathBuf>, String> {
    let mut a: Vec<&str> = lines.iter().flat_map(|l| ["-e", l]).collect(); a.extend(words);
    match said("/usr/bin/osascript", &a) { Some(Ok(p)) => Ok(Some(p).filter(|p| !p.is_empty()).map(PathBuf::from)), Some(Err(e)) if e.contains("-128") => Ok(None), Some(Err(e)) => Err(e), None => Err("macOS did not open its dialog.".into()) }
}
/// Asks where a file shall go. None: they changed their mind.
pub fn save_as(name: &str, kind: &str, end: &str) -> Result<Option<PathBuf>, String> {
    let name = name.replace('/', " "); let p = if MAC { script(&["on run argv", "return POSIX path of (choose file name default name (item 1 of argv))", "end run"], &[&name])? } else {
        dialog(&["--file-selection", "--save", "--confirm-overwrite", "--title=PcPiper", &format!("--filename={name}"), &format!("--file-filter={kind} | *.{end}")], &["--title", "PcPiper", "--getsavefilename", &name, &format!("*.{end}")])?
    };
    Ok(p.map(|p| if p.extension().is_some() { p } else { p.with_extension(end) }))
}
/// Lets the person choose a file. None: they changed their mind.
pub fn ask_file(name: &str, kinds: &str) -> Result<Option<PathBuf>, String> {
    let kinds = if kinds.contains("*.exe") { "*".to_string() } else { kinds.replace(';', " ") };
    if MAC { script(&["return POSIX path of (choose file)"], &[]) } else { dialog(&["--file-selection", "--title=PcPiper", &format!("--file-filter={name} | {kinds}")], &["--title", "PcPiper", "--getopenfilename", ".", &kinds]) }
}
/// Starts a program and does not wait for it, but takes note of its end, as the system wants.
fn start(program: &str, words: &[&std::ffi::OsStr]) -> bool { Command::new(program).args(words).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|mut c| { std::thread::spawn(move || c.wait()); }).is_ok() }
/// Opens a folder, or the folder of a file with the file marked. The file itself is not started.
pub fn show(f: &Path) -> Result<(), String> {
    let kind = std::fs::metadata(f).map_err(|_| "It is not there any more.".to_string())?; if !f.is_absolute() { return Err("This is not a path.".into()); }
    let ok = if MAC { if kind.is_dir() && f.extension().is_none_or(|e| e != "app") { start("/usr/bin/open", &[f.as_os_str()]) } else { start("/usr/bin/open", &["-R".as_ref(), f.as_os_str()]) } } else if kind.is_dir() { start("xdg-open", &[f.as_os_str()]) } else {
        let marked = said("gdbus", &["call", "--session", "--timeout", "3", "--dest", "org.freedesktop.FileManager1", "--object-path", "/org/freedesktop/FileManager1", "--method", "org.freedesktop.FileManager1.ShowItems", &format!("['{}']", address(f)), ""]).is_some_and(|r| r.is_ok());
        marked || f.parent().is_some_and(|d| start("xdg-open", &[d.as_os_str()]))
    };
    if ok { Ok(()) } else { Err("Your desktop did not open the folder.".into()) }
}
/// A path as an address: only letters, numbers and a few signs stand for themselves.
fn address(p: &Path) -> String { use std::os::unix::ffi::OsStrExt; let mut o = "file://".to_string(); for b in p.as_os_str().as_bytes() { if b.is_ascii_alphanumeric() || b"/-_.~".contains(b) { o.push(*b as char); } else { o += &format!("%{b:02X}"); } } o }
/// An address in the browser of the person.
pub fn browse(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") { return Err("This is not an address.".into()); }
    if start(if MAC { "/usr/bin/open" } else { "xdg-open" }, &[url.as_ref()]) { Ok(()) } else { Err(format!("Your browser did not open. The address is {url}")) }
}
#[cfg(target_os = "linux")]
pub fn copy(text: &str) -> Result<(), String> {
    // The program that copied has to stay and hand it out.
    static KEPT: Mutex<Option<arboard::Clipboard>> = Mutex::new(None); let no = |e: arboard::Error| format!("It could not be copied: {e}");
    let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner()); if g.is_none() { *g = Some(arboard::Clipboard::new().map_err(no)?); } let r = g.as_mut().unwrap().set_text(text).map_err(no); if r.is_err() { *g = None; } r
}
#[cfg(target_os = "macos")]
pub fn copy(text: &str) -> Result<(), String> {
    let no = |_| "It could not be copied.".to_string(); let mut c = Command::new("/usr/bin/pbcopy").env("LC_CTYPE", "UTF-8").stdin(Stdio::piped()).spawn().map_err(no)?;
    c.stdin.take().unwrap().write_all(text.as_bytes()).map_err(no)?; if c.wait().map_err(no)?.success() { Ok(()) } else { Err("It could not be copied.".into()) }
}
/// How far the clock on the wall is ahead of the world's, in seconds.
pub fn zone() -> i64 { unsafe { let t = libc::time(std::ptr::null_mut()); let mut m: libc::tm = std::mem::zeroed(); libc::localtime_r(&t, &mut m); m.tm_gmtoff as i64 } }

#[test]
fn paths_become_addresses() { assert_eq!(address(Path::new("/home/a b/it's.txt")), "file:///home/a%20b/it%27s.txt"); assert!(zone().abs() <= 14 * 3600 && browse("file:///etc/passwd").is_err() && show(Path::new("/nowhere/x")).is_err()); }
