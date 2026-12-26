//! The installer. It is this same program: a file with "setup" in its name offers to install itself for the person who
//! started it, without administrator rights. Windows shows it under Installed apps, where it can be removed again.
//!
//! `PcPiper-setup.exe --silent` installs without a window, `PcPiper.exe remove --silent [--history]` removes it.
use crate::*;
use pcpiper_ui::{look, SetupWindow};
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};
use whoisthere_core::win::{process, wide};
use windows_sys::{core::GUID, Win32::{System::{Com::*, Registry::*}, UI::Shell::*}};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PcPiper";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const NO_WINDOW: u32 = 0x0800_0000;

/// None: neither to install nor to remove, so the program itself is wanted.
pub fn run(args: &[String]) -> Result<Option<i32>, slint::PlatformError> {
    let has = |a: &str| args.iter().any(|x| x == a);
    let me = std::env::current_exe().unwrap_or_default();
    let install = args.len() < 3 && me.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup"));
    let remove = args.get(1).is_some_and(|a| a == "remove");
    if !install && !remove { return Ok(None); }
    let Some(home) = folder(&FOLDERID_UserProgramFiles).map(|p| p.join("PcPiper")) else { return Ok(Some(1)) };
    let work = move |tick: bool| if remove { take_away(&home, tick) } else { put(&me, &home, tick) };
    if has("--silent") { return Ok(Some(match work(remove && has("--history")) { Ok(_) => 0, Err(e) => { eprintln!("{e}"); 1 } })); }

    select()?;
    let w = SetupWindow::new()?;
    look::dress(&w, "ash", "liquid", "");
    let home = folder(&FOLDERID_UserProgramFiles).unwrap_or_default().join("PcPiper");
    let old = home.join("PcPiper.exe").is_file();
    w.set_place(home.display().to_string().into());
    if remove {
        w.set_heading("Remove PcPiper".into()); w.set_about("The program and its shortcuts go away.".into());
        w.set_tick("Also delete the history, settings and VPN profiles".into()); w.set_go("Remove".into());
    } else {
        w.set_heading(format!("{} PcPiper {VERSION}", if old { "Update" } else { "Install" }).into());
        w.set_about(if old { "Your history and settings stay." } else { "Only for you, no administrator rights needed." }.into());
        w.set_tick("Shortcut on the desktop".into()); w.set_ticked(true); w.set_go(if old { "Update" } else { "Install" }.into());
    }
    let me = w.as_weak();
    w.on_drag(move || if let Some(w) = me.upgrade() { w.window().with_winit_window(|w| w.drag_window()); });
    w.on_shut(|| { let _ = slint::quit_event_loop(); });
    let me = w.as_weak();
    w.on_act(move || {
        let Some(w) = me.upgrade() else { return };
        if w.get_done() { // it is installed, and "Open" was pressed
            let exe = home.join("PcPiper.exe");
            let _ = Command::new(&exe).current_dir(&home).spawn(); let _ = slint::quit_event_loop(); return;
        }
        match work(w.get_ticked()) {
            Ok(rest) => {
                w.set_trouble("".into()); w.set_done(true); w.set_leave("Close".into());
                if remove { w.set_heading("PcPiper is removed".into()); w.set_about(if rest { "Your history is still in this folder." } else { "Nothing of it is left." }.into()); w.set_go("".into()); }
                else { w.set_heading("PcPiper is installed".into()); w.set_about("You find it in the Start menu.".into()); w.set_go("Open".into()); }
            }
            Err(e) => w.set_trouble(e.into()),
        }
    });
    w.show()?; round(w.window()); badge(w.window());
    slint::run_event_loop()?;
    Ok(Some(0))
}

fn folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let mut p = std::ptr::null_mut();
        let ok = SHGetKnownFolderPath(id, KF_FLAG_CREATE as u32, std::ptr::null_mut(), &mut p) == 0;
        let r = ok.then(|| PathBuf::from(whoisthere_core::win::text_at(p)));
        CoTaskMemFree(p.cast()); r
    }
}
/// Another window of the installed program: its file can not be changed meanwhile.
fn is_open(exe: &Path) -> bool {
    let (mine, exe) = (std::process::id(), exe.to_string_lossy().to_lowercase());
    process::list().iter().any(|p| p.pid != mine && p.name.eq_ignore_ascii_case("PcPiper.exe") && process::path(p.pid).to_lowercase() == exe)
}
fn links() -> [Option<PathBuf>; 2] { [&FOLDERID_Programs, &FOLDERID_Desktop].map(|f| folder(f).map(|p| p.join("PcPiper.lnk"))) }
fn say(what: &str) -> impl Fn(std::io::Error) -> String + '_ { move |e| format!("{what}: {e}") }

/// False always: nothing is left to tell.
fn put(me: &Path, home: &Path, desktop: bool) -> Result<bool, String> {
    let exe = home.join("PcPiper.exe");
    if is_open(&exe) { return Err("PcPiper is open. Close it, then try again.".into()); }
    std::fs::create_dir_all(home).map_err(say("The folder could not be made"))?;
    // First all of it beside the old one, so a full disk never leaves half a program.
    let new = home.join("PcPiper.new");
    std::fs::copy(me, &new).map_err(say("The file could not be copied"))?;
    std::fs::rename(&new, &exe).map_err(say("The old file could not be replaced"))?;
    let [menu, desk] = links();
    link(&menu.ok_or("Windows did not say where the Start menu is.")?, &exe, home)?;
    if let Some(d) = desk.filter(|_| desktop) { link(&d, &exe, home)?; }
    let size = std::fs::metadata(&exe).map_or(0, |m| m.len() / 1024) as u32;
    let path = exe.display();
    for (name, value) in [
        ("DisplayName", "PcPiper".to_string()), ("DisplayVersion", VERSION.into()), ("Publisher", "QudsLab".into()), ("DisplayIcon", format!("{path},0")), ("InstallLocation", home.display().to_string()),
        ("UninstallString", format!("\"{path}\" remove")), ("QuietUninstallString", format!("\"{path}\" remove --silent")), ("URLInfoAbout", "https://github.com/QudsLab/PcPiper".into()),
    ] { let v = wide(&value); reg(name, REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2)?; }
    for (name, n) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", size)] { reg(name, REG_DWORD, (&n as *const u32).cast(), 4)?; }
    Ok(false)
}
fn reg(name: &str, kind: u32, data: *const core::ffi::c_void, size: u32) -> Result<(), String> {
    match unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(name).as_ptr(), kind, data, size) } { 0 => Ok(()), e => Err(say("Windows did not take the entry")(std::io::Error::from_raw_os_error(e as i32))) }
}

/// True: the history is still there.
fn take_away(home: &Path, history: bool) -> Result<bool, String> {
    let (exe, data) = (home.join("PcPiper.exe"), home.join("data"));
    if is_open(&exe) { return Err("PcPiper is open. Close it, then try again.".into()); }
    // After a crash the proxy setting of Windows may still lead here. Another copy that runs keeps its own.
    if !old_runs() && first("Local\\PcPiper-native") { tunnels::tidy(); }
    backend::close();
    if history && data.exists() { std::fs::remove_dir_all(&data).map_err(say("The history could not be deleted"))?; }
    for l in links().into_iter().flatten() { if l.is_file() { std::fs::remove_file(&l).map_err(say("A shortcut could not be deleted"))?; } }
    if exe.is_file() {
        if std::env::current_exe().is_ok_and(|me| same(&me, &exe)) {
            // A program that runs can be moved, but not deleted. So it goes to the temporary files, and is deleted once it has ended.
            let away = std::env::temp_dir().join(format!("PcPiper-removed-{}.exe", std::process::id()));
            let away = if std::fs::rename(&exe, &away).is_ok() { away } else { exe.clone() }; // on another drive it stays until the end
            let (p, dir) = (away.display(), home.display());
            let _ = Command::new("cmd.exe").raw_arg(format!("/d /c \"for /l %i in (1,1,600) do @if exist \"{p}\" (del /f /q \"{p}\" >nul 2>nul & if exist \"{p}\" ping -n 2 127.0.0.1 >nul) else (rd \"{dir}\" 2>nul & exit)\""))
                .current_dir(std::env::temp_dir()).creation_flags(NO_WINDOW).spawn();
        } else { std::fs::remove_file(&exe).map_err(say("The program could not be deleted"))?; }
    }
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(KEY).as_ptr()); }
    let rest = data.exists();
    if !rest { let _ = std::env::set_current_dir(std::env::temp_dir()); let _ = std::fs::remove_dir(home); }
    Ok(rest)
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
            let mut f: Obj = std::ptr::null_mut();
            if r >= 0 { r = std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const GUID, *mut Obj) -> i32>((**l)[0])(l, &FILE, &mut f); }
            if r >= 0 {
                r = std::mem::transmute::<usize, unsafe extern "system" fn(Obj, *const u16, i32) -> i32>((**f)[6])(f, wide(&at.to_string_lossy()).as_ptr(), 1);
                free(f);
            }
            free(l);
        }
        CoUninitialize();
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
