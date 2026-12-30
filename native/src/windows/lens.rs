// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What lies behind the overlay, made soft in here. Windows does this only while its transparency effects are on, and nobody should have to know that.
//! The part of the screen below the overlay is asked for through the magnifier of Windows, which can leave the overlay itself out. It is only blurred and drawn: it is never kept or sent.
use crate::*;
use std::{cell::RefCell, time::Instant}; use std::sync::atomic::AtomicBool;
use windows_sys::{core::{w, BOOL}, Win32::{Foundation::{HWND, RECT}, Graphics::Gdi::HRGN, UI::{Magnification::*, WindowsAndMessaging::*}}};

/// How the glass over it looks.
#[derive(Clone, Copy, PartialEq)]
pub struct Glass { pub own: u32, pub much: f32, pub dark: bool, pub scale: f32 }
struct Want { over: isize, glass: Glass }
static WANT: Mutex<Option<Want>> = Mutex::new(None);
static RUNS: AtomicBool = AtomicBool::new(false);
thread_local!(static SEEN_NOW: RefCell<(Vec<[f32; 3]>, usize)> = const { RefCell::new((vec![], 0)) });

/// From now on the overlay lies on soft glass, or, with none, no longer.
pub fn over(w: &SmallWindow, glass: Option<Glass>) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let h = w.window().with_winit_window(|w| w.window_handle().ok().and_then(|h| if let RawWindowHandle::Win32(h) = h.as_raw() { Some(h.hwnd.get()) } else { None })).flatten();
    let want = h.zip(glass).map(|(over, glass)| Want { over, glass }); let any = want.is_some(); if !any && w.get_glass().size().width > 0 { w.set_glass(Default::default()); } *WANT.lock().unwrap() = want;
    if any && !RUNS.swap(true, Relaxed) { let w = w.as_weak(); std::thread::spawn(move || { unsafe { look(w); } RUNS.store(false, Relaxed); }); }
}
/// Takes what Windows hands over, already smaller: each place is the middle of a few.
unsafe extern "system" fn take(_: HWND, from: *mut core::ffi::c_void, h: MAGIMAGEHEADER, _: *mut core::ffi::c_void, _: MAGIMAGEHEADER, _: RECT, _: RECT, _: HRGN) -> BOOL {
    let (w, tall, line) = (h.width as usize, h.height as usize, h.stride as usize); if from.is_null() || w == 0 || tall == 0 || line < w * 4 || h.cbSize < line * tall { return 0; }
    let all = std::slice::from_raw_parts(from.cast::<u8>().add(h.offset as usize), line * (tall - 1) + w * 4);
    SEEN_NOW.with(|s| { let mut s = s.borrow_mut(); let each = s.1.max(1); let (sw, sh) = (w.div_ceil(each), tall.div_ceil(each)); s.0.clear();
        for y in 0..sh { for x in 0..sw {
            let (mut sum, mut n) = ([0u32; 3], 0); for j in y * each..((y + 1) * each).min(tall) { for i in x * each..((x + 1) * each).min(w) { let p = &all[j * line + i * 4..]; for k in 0..3 { sum[k] += p[2 - k] as u32; } n += 1; } }
            s.0.push(sum.map(|v| v as f32 / n as f32));
        } } }); 1
}
unsafe fn look(w: slint::Weak<SmallWindow>) {
    if MagInitialize() == 0 { return; }
    let none = std::ptr::null_mut(); let host = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("Static"), w!("PcPiper glass"), WS_POPUP, 0, 0, 1, 1, none, none, none, std::ptr::null());
    let glass = CreateWindowExW(0, WC_MAGNIFIER, w!(""), WS_CHILD | WS_VISIBLE, 0, 0, 1, 1, host, none, none, std::ptr::null());
    if !host.is_null() && !glass.is_null() && MagSetImageScalingCallback(glass, Some(take)) != 0 {
        let (mut was, mut old, mut drawn, mut size, mut next) = (RECT::default(), vec![], None, (0, 0), Instant::now()); let mut left = 0;
        loop {
            let mut m = MSG::default(); while PeekMessageW(&mut m, none, 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); }
            let Some((over, how)) = WANT.lock().unwrap().as_ref().map(|w| (w.over as HWND, w.glass)) else { break };
            let mut r = RECT::default(); if IsWindowVisible(over) == 0 || GetWindowRect(over, &mut r) == 0 { left += 1; if left > 60 { break; } std::thread::sleep(Duration::from_millis(50)); continue; } left = 0;
            // While it is moved the glass has to keep up. Lying still, a few times a second are enough.
            let moved = (r.left, r.top, r.right, r.bottom) != (was.left, was.top, was.right, was.bottom); if !moved && Instant::now() < next && drawn == Some(how) { std::thread::sleep(Duration::from_millis(16)); continue; }
            was = r; next = Instant::now() + Duration::from_millis(150); let (wide, tall) = (r.right - r.left, r.bottom - r.top); if wide < 8 || tall < 8 { continue; }
            if size != (wide, tall) { SetWindowPos(host, none, 0, 0, wide, tall, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE); SetWindowPos(glass, none, 0, 0, wide, tall, SWP_NOACTIVATE | SWP_NOZORDER); size = (wide, tall); }
            let each = (3.0 * how.scale).round().max(1.0) as usize; SEEN_NOW.with(|s| { let mut s = s.borrow_mut(); s.0.clear(); s.1 = each; }); let mut but = over; MagSetWindowFilterList(glass, MW_FILTERMODE_EXCLUDE, 1, &mut but);
            if MagSetWindowSource(glass, r) == 0 { continue; } let now = SEEN_NOW.with(|s| std::mem::take(&mut s.borrow_mut().0)); if now.is_empty() || (now == old && drawn == Some(how)) { continue; }
            let pic = pcpiper_ui::texture::glass(&now, (wide as usize).div_ceil(each), each, (wide as usize, tall as usize), how.own, how.much, how.dark); (old, drawn) = (now, Some(how));
            if w.upgrade_in_event_loop(move |w| if WANT.lock().unwrap().is_some() { w.set_glass(slint::Image::from_rgb8(pic)); }).is_err() { break; }
        }
    }
    if !host.is_null() { DestroyWindow(host); } MagUninitialize();
}
