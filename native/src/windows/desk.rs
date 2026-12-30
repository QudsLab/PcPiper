// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What only Windows can do for the windows of this program: its corners, its picture on the taskbar, its dialogs, its clock.
use crate::*;
use whoisthere_core::win::wide;

/// Windows keeps memory that was used once in case it is wanted again. This gives back what is free.
/// With `all`, also what lies there unused since the start: whatever is needed after all comes back by itself.
pub fn tidy(all_of_it: bool) {
    use windows_sys::Win32::System::Memory::*; let all = [1u32, 0]; // the version of what is asked, and nothing special
    unsafe { HeapSetInformation(std::ptr::null_mut(), HeapOptimizeResources, all.as_ptr().cast(), 8); HeapCompact(GetProcessHeap(), 0); if all_of_it { windows_sys::Win32::System::Threading::SetProcessWorkingSetSize(windows_sys::Win32::System::Threading::GetCurrentProcess(), usize::MAX, usize::MAX); } }
}
pub fn round(w: &slint::Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::*;
    w.with_winit_window(|w| if let Ok(RawWindowHandle::Win32(h)) = w.window_handle().map(|h| h.as_raw()) {
        let round = DWMWCP_ROUND;
        unsafe { DwmSetWindowAttribute(h.hwnd.get() as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&round as *const i32).cast(), 4); }
    });
}
/// The picture on the taskbar, from the program itself: Windows takes the size that fits, so it is sharp.
pub fn badge(w: &slint::Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
    w.with_winit_window(|w| if let Ok(RawWindowHandle::Win32(h)) = w.window_handle().map(|h| h.as_raw()) {
        let k = w.scale_factor();
        // The taskbar shows 24 points. A larger picture would be made smaller there, and look washed out.
        for (kind, size) in [(ICON_SMALL, 16.0), (ICON_BIG, 24.0)] { unsafe {
            let n = (size * k) as i32;
            let i = LoadImageW(GetModuleHandleW(std::ptr::null()), std::ptr::dangling::<u16>(), IMAGE_ICON, n, n, LR_SHARED);
            if !i.is_null() { SendMessageW(h.hwnd.get() as _, WM_SETICON, kind as usize, i as isize); }
        } }
    });
}
/// The menu of the right button belongs to Windows. It is dark or light like the window; where Windows does not know this, it stays light.
pub fn menu_theme(dark: bool) {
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
pub fn first(name: &str) -> bool {
    use windows_sys::Win32::{Foundation::{GetLastError, ERROR_ALREADY_EXISTS}, System::Threading::CreateMutexW};
    unsafe { CreateMutexW(std::ptr::null(), 0, wide(name).as_ptr()); GetLastError() != ERROR_ALREADY_EXISTS }
}
/// It runs already: its window comes to the front.
pub fn show_other() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    for name in ["PcPiper", "PcPiper, small"] { unsafe {
        let h = FindWindowW(std::ptr::null(), wide(name).as_ptr());
        if !h.is_null() && IsWindowVisible(h) != 0 { if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } SetForegroundWindow(h); return; }
    } }
    // It stands beside the clock only.
    tray::call();
}
/// The program before this one, with a browser in it, runs too. Then its proxy setting is not ours to tidy.
pub fn old_runs() -> bool {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::OpenMutexW};
    unsafe { let h = OpenMutexW(0x0010_0000, 0, wide(if cfg!(debug_assertions) { "Local\\WhoIsThere-dev" } else { "Local\\WhoIsThere-window" }).as_ptr()); if h.is_null() { return false; } CloseHandle(h); true }
}
/// Drawn by the processor alone: a graphics driver would take more memory than all of this program.
pub fn select() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into())
        .with_winit_window_attributes_hook(|a| { use winit::platform::windows::WindowAttributesExtWindows; a.with_undecorated_shadow(true) }).select()
}
/// Asks where a file shall go. None: they changed their mind.
pub fn save_as(name: &str, kind: &str, end: &str) -> Result<Option<std::path::PathBuf>, String> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let (filter, end) = (wide(&format!("{kind}\0*.{end}\0\0")), wide(end));
    let mut file = vec![0u16; 4096]; let n = wide(name); file[..n.len()].copy_from_slice(&n);
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    (o.lpstrFilter, o.lpstrFile, o.nMaxFile, o.lpstrDefExt) = (filter.as_ptr(), file.as_mut_ptr(), file.len() as u32, end.as_ptr());
    o.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_HIDEREADONLY;
    if unsafe { GetSaveFileNameW(&mut o) } == 0 { return Ok(None); }
    Ok(Some(whoisthere_core::win::text(&file).into()))
}
/// Opens a folder in File Explorer, or the folder of a file with the file marked. The file itself is not started.
pub fn show(f: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let kind = std::fs::metadata(f).map_err(|_| "It is not there any more.".to_string())?; let path = f.display().to_string();
    // A quote can not stand in a name, but it would end the words given to the other program.
    if path.contains('"') { return Err("This is not a path.".into()); }
    let mut b = [0u16; 300]; unsafe { windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW(b.as_mut_ptr(), 300); }
    let what = if kind.is_dir() { format!("\"{}\"", if path.ends_with('\\') { format!("{path}.") } else { path }) } else { format!("/select,\"{path}\"") };
    std::process::Command::new(std::path::Path::new(&whoisthere_core::win::text(&b)).join("explorer.exe")).raw_arg(what).spawn().map(|_| ()).map_err(|_| tools::told())
}
/// An address of our own website in the browser of the person.
pub fn browse(url: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    if !url.starts_with("https://") && !url.starts_with("http://") { return Err("This is not an address.".into()); }
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    if r as isize > 32 { Ok(()) } else { Err(format!("Your browser did not open. The address is {url}")) }
}
/// Lets the person choose a file. None: they changed their mind.
pub fn ask_file(name: &str, kinds: &str) -> Result<Option<std::path::PathBuf>, String> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let filter = wide(&format!("{name}\0{kinds}\0\0"));
    let mut file = vec![0u16; 4096];
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    (o.lpstrFilter, o.lpstrFile, o.nMaxFile) = (filter.as_ptr(), file.as_mut_ptr(), file.len() as u32);
    o.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_HIDEREADONLY;
    Ok(if unsafe { GetOpenFileNameW(&mut o) } == 0 { None } else { Some(whoisthere_core::win::text(&file).into()) })
}
pub fn copy(text: &str) -> Result<(), String> {
    use windows_sys::Win32::{Foundation::GlobalFree, System::{DataExchange::*, Memory::*}};
    let t = wide(text);
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 { return Err("Another program holds the clipboard. Try again.".into()); }
        EmptyClipboard();
        let m = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
        let to = if m.is_null() { std::ptr::null_mut() } else { GlobalLock(m) };
        let ok = !to.is_null() && { std::ptr::copy_nonoverlapping(t.as_ptr(), to.cast(), t.len()); GlobalUnlock(m); !SetClipboardData(13, m).is_null() }; // 13: text in Unicode; Windows owns it now
        if !ok && !m.is_null() { GlobalFree(m); }
        CloseClipboard();
        if ok { Ok(()) } else { Err("It could not be copied.".into()) }
    }
}
/// How far the clock on the wall is ahead of the world's, in seconds.
pub fn zone() -> i64 {
    use windows_sys::Win32::System::Time::*;
    unsafe {
        let mut z: TIME_ZONE_INFORMATION = std::mem::zeroed();
        let extra = match GetTimeZoneInformation(&mut z) { TIME_ZONE_ID_DAYLIGHT => z.DaylightBias, TIME_ZONE_ID_STANDARD => z.StandardBias, _ => 0 };
        -(z.Bias + extra) as i64 * 60
    }
}
const TIME_ZONE_ID_STANDARD: u32 = 1;
const TIME_ZONE_ID_DAYLIGHT: u32 = 2;
/// The window that was in front the last time and is none of ours, and its process.
static FRONT: Mutex<(isize, u32, bool)> = Mutex::new((0, 0, false));
/// Which process has the window in front, and whether that fills its screen. While it is one of ours, the one before counts.
pub fn front() -> Option<(u32, bool)> {
    use windows_sys::Win32::{Graphics::Gdi::*, System::Threading::GetCurrentProcessId, UI::WindowsAndMessaging::*};
    let mut g = FRONT.lock().unwrap_or_else(|e| e.into_inner()); unsafe { let h = GetForegroundWindow(); let mut pid = 0; if !h.is_null() { GetWindowThreadProcessId(h, &mut pid); if pid != 0 && pid != GetCurrentProcessId() {
        let mut w = std::mem::zeroed(); let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32;
        let full = GetWindowRect(h, &mut w) != 0 && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) != 0 && { let s = &m.rcMonitor; w.left <= s.left && w.top <= s.top && w.right >= s.right && w.bottom >= s.bottom }; *g = (h as isize, pid, full); } } } (g.1 != 0).then_some((g.1, g.2))
}
pub fn back_to_front() { use windows_sys::Win32::UI::WindowsAndMessaging::*; let h = FRONT.lock().unwrap_or_else(|e| e.into_inner()).0; if h != 0 { unsafe { SetForegroundWindow(h as _); } } }
/// Kept small and away from the taskbar.
pub fn little(w: &slint::Window) { use winit::platform::windows::WindowExtWindows; round(w); badge(w); w.with_winit_window(|w| { w.set_skip_taskbar(true); w.set_resizable(false); }); }
