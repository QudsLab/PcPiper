// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The picture beside the clock. A click shows how bright each screen is, the right button a menu. With "Stay beside the
//! clock" the program goes on there when its windows are closed, so the light of the evening does too.
use crate::*;
use pcpiper_ui::{Light, TrayWindow};
use slint::{Model, ModelRc, PhysicalPosition, VecModel};
use std::{collections::HashMap, sync::{atomic::AtomicIsize, OnceLock}};
use whoisthere_core::win::wide;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}};

/// Windows started it with the person: no window opens.
pub static HIDDEN: AtomicBool = AtomicBool::new(false);
static STAYS: AtomicBool = AtomicBool::new(false);
static HOME: AtomicIsize = AtomicIsize::new(0);
static POP: OnceLock<slint::Weak<TrayWindow>> = OnceLock::new();
static SMALL: OnceLock<slint::Weak<SmallWindow>> = OnceLock::new();
thread_local! { static KEEP: std::cell::RefCell<Option<(TrayWindow, slint::Timer)>> = const { std::cell::RefCell::new(None) }; }
const CALL: &str = if cfg!(debug_assertions) { "Local\\PcPiper-show-dev" } else { "Local\\PcPiper-show" };
const TOLD: u32 = WM_APP + 1;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Another start of the program wants to see the one that runs.
pub fn call() { unsafe { let h = OpenEventW(EVENT_MODIFY_STATE, 0, wide(CALL).as_ptr()); if !h.is_null() { SetEvent(h); CloseHandle(h); } } }
pub fn wait() { unsafe { let h = CreateEventW(std::ptr::null(), 0, 0, wide(CALL).as_ptr()); if h.is_null() { return; } while WaitForSingleObject(h, INFINITE) == 0 { big::go(big::To::Here); } } }
/// The last window was closed. Without a place beside the clock that is the end of the program.
pub fn left() { if !SEEN.big.load(Relaxed) && !SEEN.small.load(Relaxed) && !STAYS.load(Relaxed) { let _ = slint::quit_event_loop(); } }

/// null: whether it stays. {"stays": true} changes it.
pub fn answer(q: &Value) -> Result<Value, String> {
    if let Some(on) = q["stays"].as_bool() { entry(on, wants())?; if on { allow(); } keep("tray", &json!(on)); STAYS.store(on, Relaxed); }
    // The switch "Start with Windows" was turned.
    if let Some(on) = q["startup"].as_bool() { entry(STAYS.load(Relaxed), on)?; if on { allow(); } }
    Ok(json!({ "stays": STAYS.load(Relaxed), "denied": denied() }))
}
fn wants() -> bool { setting("background") != false && setting("startup") != false }
/// What Windows starts with the person, as it stands under "Startup apps" in its settings: the picture beside the clock,
/// or only a look whether the part without a window runs. Only the installed program has a place that stays the same.
pub fn entry(stays: bool, startup: bool) -> Result<(), String> {
    if cfg!(debug_assertions) { return Ok(()); } let word = word(stays, startup);
    let r = match word { Some(w) => { let v = wide(&format!("\"{}\" {w}", setup::exe().display())); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("PcPiper").as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2) } } None => unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("PcPiper").as_ptr()) } };
    if r == 0 || word.is_none() && r == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(std::io::Error::from_raw_os_error(r as i32).to_string()) }
}
fn word(stays: bool, startup: bool) -> Option<&'static str> { if stays { Some("tray") } else if startup { Some("start") } else { None } }
/// The person turned it off under "Startup apps" of Windows, which keeps that apart from the entry.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
pub fn denied() -> bool { let (mut b, mut n) = ([0u8; 64], 64u32); !cfg!(debug_assertions) && unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), wide("PcPiper").as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) } == 0 && b[0] & 1 == 1 }
pub fn allow() { if !cfg!(debug_assertions) { unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), wide("PcPiper").as_ptr()); } } }
pub fn forget() { let _ = entry(false, false); allow(); }
/// The window opens: the entry is as it was chosen, also after an update from a version that had none.
pub fn mend() { if setup::installed() { let _ = entry(setting("tray") == true, wants()); } }

#[test]
fn one_entry_for_both() { assert_eq!([word(true, true), word(true, false), word(false, true), word(false, false)], [Some("tray"), Some("tray"), Some("start"), None]); }

pub fn prepare(small: slint::Weak<SmallWindow>) -> Result<(), slint::PlatformError> {
    std::thread::spawn(|| STAYS.store(setting("tray") == true, Relaxed)); let _ = SMALL.set(small); let w = TrayWindow::new()?; let _ = POP.set(w.as_weak());
    w.on_set(|i, v| if let Some(w) = POP.get().and_then(|w| w.upgrade()) { let l = w.get_lights(); if let Some(mut x) = l.row_data(i as usize) { x.value = v; l.set_row_data(i as usize, x); } send(i as usize, v as f64); });
    w.on_warm(|| if let Some(w) = POP.get().and_then(|w| w.upgrade()) { let on = !w.get_evening(); w.set_evening(on); std::thread::spawn(move || { let r = tools::evening::answer(&json!({ "on": on })); if let Ok(v) = r { evening(&v); } }); });
    w.on_open(|| { hide(); big::go(big::To::Here); }); w.on_quit(|| { let _ = slint::quit_event_loop(); }); w.on_leave(hide);
    let timer = slint::Timer::default();
    // It goes when the person clicks somewhere else.
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(200), || if let Some(w) = POP.get().and_then(|w| w.upgrade()) { thread_local! { static HAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; } let on = w.window().is_visible() && w.window().with_winit_window(|w| w.has_focus()).unwrap_or(false); if HAD.replace(on) && !on && w.window().is_visible() { hide(); } });
    KEEP.with(|k| *k.borrow_mut() = Some((w, timer)));
    #[cfg(debug_assertions)] if example() { if std::env::var_os("PCPIPER_DEMO_TRAY").is_some() { slint::Timer::single_shot(Duration::from_millis(400), show); } return Ok(()); }
    std::thread::Builder::new().name("tray".into()).spawn(icon).map_err(|e| slint::PlatformError::Other(e.to_string()))?; Ok(())
}
pub fn close() { let h = HOME.load(Relaxed); if h != 0 { unsafe { SendMessageW(h as HWND, WM_CLOSE, 0, 0); } } KEEP.with(|k| *k.borrow_mut() = None); }
fn hide() { if let Some(w) = POP.get().and_then(|w| w.upgrade()) { let _ = w.hide(); } }
fn time(m: &Value) -> String { let m = m.as_f64().unwrap_or(0.0).round() as i64 % 1440; format!("{:02}:{:02}", m / 60, m % 60) }
fn evening(v: &Value) { let (on, says) = (v["on"] == true, if v["on"] != true { "Off".to_string() } else if v["from"].is_null() { "The sun stays up".into() } else { format!("{} to {}", time(&v["from"]), time(&v["to"])) }); if let Some(w) = POP.get() { let _ = w.upgrade_in_event_loop(move |w| { w.set_evening(on); w.set_says(says.into()); }); } }

/// Each screen that is shown, and whether its own light can be told. Where not, the picture is made darker.
static ALL: Mutex<Vec<(String, bool)>> = Mutex::new(vec![]);
static WANT: Mutex<Option<HashMap<usize, f64>>> = Mutex::new(None);
fn tool(q: Value) -> Result<Value, String> { #[cfg(debug_assertions)] if example() { return match demo::does(&pcpiper_ui::shell::Job::Tool(q)) { Some(pcpiper_ui::shell::Answer::Json(v)) => Ok(v), _ => Ok(Value::Null) }; } tools::answer(&q) }
/// A screen is slow, so only the newest place of each slider is sent, one after the other.
fn send(i: usize, v: f64) {
    let mut g = WANT.lock().unwrap(); if let Some(m) = &mut *g { m.insert(i, v); return; } *g = Some(HashMap::from([(i, v)])); drop(g);
    std::thread::spawn(|| loop { let one = { let mut g = WANT.lock().unwrap(); let k = g.as_ref().and_then(|m| m.keys().next().copied()); match k { Some(k) => g.as_mut().unwrap().remove(&k).map(|v| (k, v)), None => { *g = None; None } } }; let Some((i, v)) = one else { return }; let s = ALL.lock().unwrap().get(i).cloned(); if let Some((id, own)) = s { let _ = tool(json!({ "screens": if own { json!({ "id": id, "brightness": v }) } else { json!({ "id": id, "dim": 1.0 - v }) } })); } });
}
fn show() {
    let Some(w) = POP.get().and_then(|w| w.upgrade()) else { return }; if w.window().is_visible() { return hide(); }
    let look = setting("look"); pcpiper_ui::look::dress(&w, &theme(&look), text(&look, "pair").as_deref().unwrap_or("liquid"), ""); w.set_asks(true); let _ = w.show(); round(w.window()); place(&w);
    { use winit::platform::windows::WindowExtWindows; w.window().with_winit_window(|w| { w.set_skip_taskbar(true); w.focus_window(); }); }
    std::thread::spawn(|| {
        if let Ok(v) = tool(json!({ "evening": null })) { evening(&v); }
        let l = tool(json!({ "screens": null })).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default(); let mut ids = vec![]; let mut lights = vec![];
        for s in &l { let own = s["set"].as_array().and_then(|l| l.iter().find(|v| v[0] == "brightness")).and_then(|v| v[1].as_f64()); ids.push((s["id"].as_str().unwrap_or("").to_string(), own.is_some())); lights.push(Light { name: s["name"].as_str().unwrap_or("Screen").into(), value: own.unwrap_or(1.0 - s["dim"].as_f64().unwrap_or(0.0)) as f32 }); }
        *ALL.lock().unwrap() = ids; if let Some(w) = POP.get() { let _ = w.upgrade_in_event_loop(move |w| { w.set_asks(false); w.set_lights(ModelRc::new(VecModel::from(lights))); slint::Timer::single_shot(Duration::from_millis(1), || if let Some(w) = POP.get().and_then(|w| w.upgrade()) { place(&w); }); }); }
    });
}
/// Beside the pointer, inside what the taskbar leaves free.
fn place(w: &TrayWindow) {
    let k = w.window().scale_factor(); let size = slint::LogicalSize::new(300.0, w.get_needs().ceil()).to_physical(k); w.window().set_size(size);
    unsafe { let mut p: POINT = std::mem::zeroed(); GetCursorPos(&mut p); if example() { p = POINT { x: 900, y: 9000 }; } let mut i: MONITORINFO = std::mem::zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut i) == 0 { return; } let (r, gap, sw, sh) = (i.rcWork, (10.0 * k) as i32, size.width as i32, size.height as i32);
        w.window().set_position(PhysicalPosition::new((p.x - sw / 2).clamp(r.left + gap, (r.right - sw - gap).max(r.left + gap)), if p.y > (r.top + r.bottom) / 2 { r.bottom - sh - gap } else { r.top + gap })); }
}

fn note(h: HWND, what: u32) {
    unsafe {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed(); n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; (n.hWnd, n.uID, n.uFlags, n.uCallbackMessage) = (h, 1, NIF_ICON | NIF_MESSAGE | NIF_TIP, TOLD);
        let size = GetSystemMetrics(SM_CXSMICON); n.hIcon = LoadImageW(GetModuleHandleW(std::ptr::null()), std::ptr::dangling::<u16>(), IMAGE_ICON, size, size, LR_SHARED); let t = wide("PcPiper"); n.szTip[..t.len()].copy_from_slice(&t); Shell_NotifyIconW(what, &n);
    }
}
unsafe extern "system" fn told(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    static AGAIN: OnceLock<u32> = OnceLock::new(); let again = *AGAIN.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
    match m {
        TOLD => { match l as u32 { WM_LBUTTONUP => { let _ = slint::invoke_from_event_loop(show); } WM_LBUTTONDBLCLK => { let _ = slint::invoke_from_event_loop(hide); big::go(big::To::Here); } WM_RBUTTONUP => menu(h), _ => {} } 0 }
        WM_CLOSE => { note(h, NIM_DELETE); DestroyWindow(h); 0 } WM_DESTROY => { PostQuitMessage(0); 0 }
        // The taskbar was started anew and has forgotten everybody.
        m if m == again => { note(h, NIM_ADD); 0 } _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe fn menu(h: HWND) {
    let m = CreatePopupMenu(); let evening = setting("evening")["on"] == true;
    for (i, name, on) in [(1, "Open PcPiper", false), (2, "Small window", SEEN.small.load(Relaxed)), (3, "Screens", false), (4, "Evening light", evening), (5, "Stay beside the clock", STAYS.load(Relaxed)), (0, "", false), (6, "Quit", false)] { AppendMenuW(m, if i == 0 { MF_SEPARATOR } else if on { MF_CHECKED } else { MF_STRING }, i, wide(name).as_ptr()); }
    let mut p: POINT = std::mem::zeroed(); GetCursorPos(&mut p); SetForegroundWindow(h); let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, h, std::ptr::null()); PostMessageW(h, WM_NULL, 0, 0); DestroyMenu(m);
    match c {
        1 => big::go(big::To::Here), 3 => big::go(big::To::Page(9)), 6 => { let _ = slint::invoke_from_event_loop(|| { let _ = slint::quit_event_loop(); }); }
        2 => if let Some(w) = SMALL.get() { let _ = w.upgrade_in_event_loop(|w| if SEEN.small.load(Relaxed) { w.invoke_shut(); } else { little::open(&w); }); },
        4 => { std::thread::spawn(move || tools::evening::answer(&json!({ "on": !evening }))); } 5 => { let _ = answer(&json!({ "stays": !STAYS.load(Relaxed) })); let _ = slint::invoke_from_event_loop(left); } _ => {}
    }
}
fn icon() {
    unsafe {
        let (name, me) = (wide("PcPiperTray"), GetModuleHandleW(std::ptr::null())); let c = WNDCLASSW { lpfnWndProc: Some(told), hInstance: me, lpszClassName: name.as_ptr(), ..std::mem::zeroed() }; RegisterClassW(&c);
        // Not a window for messages only: those are not told when the taskbar starts anew.
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, name.as_ptr(), name.as_ptr(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), me, std::ptr::null()); if h.is_null() { return; } HOME.store(h as isize, Relaxed); note(h, NIM_ADD);
        let mut m: MSG = std::mem::zeroed(); while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); } HOME.store(0, Relaxed);
    }
}
