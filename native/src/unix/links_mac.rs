// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! macOS does not start a second program for an address of the website; it tells the one that runs, with an event of its own kind.
use crate::*;
use std::ffi::c_void;

const fn four(s: &[u8; 4]) -> u32 { u32::from_be_bytes(*s) }
type Handler = extern "C" fn(*const c_void, *mut c_void, *mut c_void) -> i16;
#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn AEInstallEventHandler(class: u32, id: u32, handler: Handler, with: *mut c_void, system: u8) -> i16;
    fn AEGetParamPtr(event: *const c_void, key: u32, want: u32, got: *mut u32, to: *mut c_void, most: isize, size: *mut isize) -> i16;
}
extern "C" fn opened(event: *const c_void, _: *mut c_void, _: *mut c_void) -> i16 {
    let (mut b, mut kind, mut n) = ([0u8; 700], 0u32, 0isize);
    if unsafe { AEGetParamPtr(event, four(b"----"), four(b"utf8"), &mut kind, b.as_mut_ptr().cast(), b.len() as isize, &mut n) } == 0 && n > 0 && n as usize <= b.len() {
        if let Ok(l) = std::str::from_utf8(&b[..n as usize]) { if l.starts_with(setup::LINK) { let l = l.to_string(); std::thread::spawn(move || setup::hand_over(&l)); } }
    } 0
}
/// The windows have to be there already: the system's own way to open addresses is put in place with them.
pub fn hear() { std::thread::sleep(Duration::from_millis(700)); let _ = slint::invoke_from_event_loop(|| { let e = unsafe { AEInstallEventHandler(four(b"GURL"), four(b"GURL"), opened, std::ptr::null_mut(), 0) }; if e != 0 { eprintln!("Addresses of the website will not open here: {e}"); } }); }
