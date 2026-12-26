//! PcPiper: the large window, page by page, the small one, and its own installer.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[allow(dead_code)]
#[path = "../../app/src/backend.rs"]
mod backend;
#[path = "../../app/src/helper.rs"]
mod helper;
#[path = "../../app/src/icon.rs"]
mod icon;
#[path = "../../app/src/space.rs"]
mod space;
#[path = "../../app/src/tunnels.rs"]
mod tunnels;
mod big;
mod does;
#[cfg(debug_assertions)]
mod demo;
mod little;
mod setup;

use pcpiper_ui::{graph::Point, traffic::Wish, BigWindow, SmallWindow};
use serde_json::{json, Value};
use slint::{winit_030::{winit, WinitWindowAccessor}, ComponentHandle};
use std::{sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc, Mutex}, time::Duration};
use whoisthere_core::model::*;

/// Asks the collector, or in a test build the made up numbers.
fn ask(q: &Request) -> whoisthere_core::Res<Reply> {
    #[cfg(debug_assertions)]
    if demo::wanted() { return demo::answer(q).ok_or("Not in the example".into()); }
    backend::ask(q)
}
fn setting(key: &str) -> Value { match ask(&Request::Setting { key: key.into() }) { Ok(Reply::Setting(Some(s))) => serde_json::from_str(&s).unwrap_or_default(), _ => Value::Null } }
fn keep(key: &str, v: &Value) { let _ = ask(&Request::Set { key: key.into(), value: v.to_string() }); }
fn text(v: &Value, k: &str) -> Option<String> { v[k].as_str().filter(|s| !s.is_empty()).map(String::from) }
fn is_dark(look: &Value) -> bool { look["isDark"].as_bool().unwrap_or(true) }
/// The theme that was chosen, by name.
fn theme(look: &Value) -> String { let d = is_dark(look); text(look, if d { "dark" } else { "light" }).unwrap_or(if d { "ash" } else { "paper" }.into()) }
fn keep_theme(to: &str) {
    let (mut look, dark) = (setting("look"), pcpiper_ui::look::is_dark(to));
    if !look.is_object() { look = json!({ "dark": "ash", "light": "paper", "pair": "liquid", "small": "bars", "graph": "line" }); }
    look["isDark"] = json!(dark); look[if dark { "dark" } else { "light" }] = json!(to);
    keep("look", &look);
}
#[allow(dead_code)]
fn turn() { let mut look = setting("look"); let dark = !is_dark(&look); if !look.is_object() { look = json!({}); } look["isDark"] = json!(dark); let t = theme(&look); keep_theme(&t); }

fn round(w: &slint::Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::*;
    w.with_winit_window(|w| if let Ok(RawWindowHandle::Win32(h)) = w.window_handle().map(|h| h.as_raw()) {
        let round = DWMWCP_ROUND;
        unsafe { DwmSetWindowAttribute(h.hwnd.get() as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&round as *const i32).cast(), 4); }
    });
}
/// The picture on the taskbar, from the program itself: Windows takes the size that fits, so it is sharp.
fn badge(w: &slint::Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
    w.with_winit_window(|w| if let Ok(RawWindowHandle::Win32(h)) = w.window_handle().map(|h| h.as_raw()) {
        let k = w.scale_factor();
        for (kind, size) in [(ICON_SMALL, 16.0), (ICON_BIG, 32.0)] { unsafe {
            let n = (size * k) as i32;
            let i = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as *const u16, IMAGE_ICON, n, n, LR_SHARED);
            if !i.is_null() { SendMessageW(h.hwnd.get() as _, WM_SETICON, kind as usize, i as isize); }
        } }
    });
}
/// The menu of the right button belongs to Windows. It is dark or light like the window; where Windows does not know this, it stays light.
fn menu_theme(dark: bool) {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    unsafe {
        let ux = LoadLibraryA(c"uxtheme.dll".as_ptr().cast());
        if ux.is_null() { return; }
        // They have only numbers: SetPreferredAppMode and FlushMenuThemes.
        let (Some(mode), Some(flush)) = (GetProcAddress(ux, 135 as *const u8), GetProcAddress(ux, 136 as *const u8)) else { return };
        std::mem::transmute::<_, unsafe extern "system" fn(i32) -> i32>(mode)(if dark { 2 } else { 3 });
        std::mem::transmute::<_, unsafe extern "system" fn()>(flush)();
    }
}
/// One program of a name: windows that write the same history twice would count twice.
fn first(name: &str) -> bool {
    use windows_sys::Win32::{Foundation::{GetLastError, ERROR_ALREADY_EXISTS}, System::Threading::CreateMutexW};
    unsafe { CreateMutexW(std::ptr::null(), 0, whoisthere_core::win::wide(name).as_ptr()); GetLastError() != ERROR_ALREADY_EXISTS }
}
/// It runs already: its window comes to the front.
fn show_other() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    for name in ["PcPiper", "PcPiper, small"] { unsafe {
        let h = FindWindowW(std::ptr::null(), whoisthere_core::win::wide(name).as_ptr());
        if !h.is_null() && IsWindowVisible(h) != 0 { if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } SetForegroundWindow(h); return; }
    } }
}
/// The program before this one, with a browser in it, runs too. Then its proxy setting is not ours to tidy.
fn old_runs() -> bool {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::OpenMutexW};
    unsafe { let h = OpenMutexW(0x0010_0000, 0, whoisthere_core::win::wide(if cfg!(debug_assertions) { "Local\\WhoIsThere-dev" } else { "Local\\WhoIsThere-window" }).as_ptr()); if h.is_null() { return false; } CloseHandle(h); true }
}
/// Drawn by the processor alone: a graphics driver would take more memory than all of this program.
fn select() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into())
        .with_winit_window_attributes_hook(|a| { use winit::platform::windows::WindowAttributesExtWindows; a.with_undecorated_shadow(true) }).select()
}
fn example() -> bool { #[cfg(debug_assertions)] { demo::wanted() } #[cfg(not(debug_assertions))] { false } }

/// Which windows are seen. What nobody sees asks for nothing.
pub struct Seen { pub big: AtomicBool, pub small: AtomicBool, /** The Traffic page is open in the large one. */ pub traffic: AtomicBool }
pub static SEEN: Seen = Seen { big: AtomicBool::new(false), small: AtomicBool::new(false), traffic: AtomicBool::new(true) };
pub static WISH: Mutex<Wish> = Mutex::new(Wish { range: 300.0, part: (0.0, 1.0), chosen: None });

/// Everything that takes time happens here, so the windows never wait.
fn work(big: slint::Weak<BigWindow>, small: slint::Weak<SmallWindow>, wake: mpsc::Receiver<()>) {
    let mut points: Vec<Point> = vec![];
    let (mut b, mut s) = (big::Work::new(big), little::Work::new(small));
    loop {
        let (one, two) = (SEEN.big.load(Relaxed), SEEN.small.load(Relaxed));
        if one || two {
            if let Ok(Reply::Now(now)) = ask(&Request::Now) {
                let mut to = now.ts as f64;
                let last = points.last().map_or(0.0, |p| p.ts);
                if !two && !SEEN.traffic.load(Relaxed) { if !b.show(&now, &points, to) { return; } }
                else if let Ok(Reply::History(h)) = ask(&Request::Live { app: None, after: last }) {
                    points.extend(h.points.iter().filter(|p| p.ts > last).map(big::point));
                    to = h.to as f64;
                    let old = points.partition_point(|p| p.ts <= to - 620.0);
                    points.drain(..old);
                }
                if one && (two || SEEN.traffic.load(Relaxed)) && !b.show(&now, &points, to) { return; }
                if two && !s.show(&now, &points, to) { return; }
            }
        }
        // A choice shows at once. Several at the same time are one.
        match wake.recv_timeout(Duration::from_secs(1)) { Err(mpsc::RecvTimeoutError::Disconnected) => return, _ => while wake.try_recv().is_ok() {} }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    // For tests: pcpiper-native set <key> <value>
    let args: Vec<String> = std::env::args().collect();
    if let [_, set, key, value] = &args[..] { if set == "set" { keep(key, &serde_json::from_str(value).unwrap_or(Value::Null)); backend::close(); return Ok(()); } }
    // The installer and what removes the program are this program too.
    if let Some(code) = setup::run(&args)? { std::process::exit(code); }
    // The collector with administrator rights is this program too.
    let only_small = args.get(1).is_some_and(|a| a == "small");
    if !only_small { if let Some(code) = helper::run() { std::process::exit(code); } }
    if !example() {
        if !first(if cfg!(debug_assertions) { "Local\\PcPiper-native-dev" } else { "Local\\PcPiper-native" }) { show_other(); return Ok(()); }
        whoisthere_core::parts::keep_in(backend::data_dir().join("programs"));
        if !old_runs() { std::thread::spawn(tunnels::tidy); }
    }
    select()?;
    let (tell, wake) = mpsc::channel::<()>();
    let (big, small) = (BigWindow::new()?, SmallWindow::new()?);
    if example() { big.set_name("PcPiper, example".into()); }
    let both = (big.as_weak(), small.as_weak());
    big::prepare(&big, both.1.clone(), tell.clone());
    little::prepare(&small, both.0.clone(), tell);
    if only_small { little::open(&small); } else { big::open(&big); }
    std::thread::spawn(move || work(both.0, both.1, wake));
    slint::run_event_loop()?;
    if !example() { tunnels::close(); }
    backend::close();
    Ok(())
}
