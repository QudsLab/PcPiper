// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The few calls into macOS' own list of devices (IOKit) that are needed.
#![allow(non_upper_case_globals)]
use std::ffi::{c_char, c_void, CStr, CString};
type Ref = *const c_void; type Port = u32;
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(r: Ref); fn CFGetTypeID(r: Ref) -> usize; fn CFDictionaryGetTypeID() -> usize; fn CFNumberGetTypeID() -> usize; fn CFStringGetTypeID() -> usize; fn CFBooleanGetTypeID() -> usize; fn CFBooleanGetValue(r: Ref) -> u8; fn CFDataGetTypeID() -> usize; fn CFDataGetBytePtr(r: Ref) -> *const u8; fn CFDataGetLength(r: Ref) -> isize;
    fn CFStringCreateWithCString(a: Ref, s: *const c_char, e: u32) -> Ref; fn CFStringGetCString(r: Ref, b: *mut c_char, n: isize, e: u32) -> u8; fn CFNumberGetValue(r: Ref, kind: isize, to: *mut c_void) -> u8; fn CFDictionaryGetValue(d: Ref, k: Ref) -> Ref;
}
#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(n: *const c_char) -> Ref; fn IOServiceGetMatchingServices(port: Port, d: Ref, it: *mut Port) -> i32; fn IOIteratorNext(it: Port) -> Port; fn IOObjectRelease(o: Port) -> i32; fn IORegistryEntryGetRegistryEntryID(o: Port, id: *mut u64) -> i32;
    fn IORegistryEntrySearchCFProperty(o: Port, plane: *const c_char, key: Ref, a: Ref, how: u32) -> Ref;
}
const UTF8: u32 = 0x0800_0100;
/// Something of macOS that is given back when nobody needs it any more. Never made of nothing, also not for a moment: giving nothing back ends the program.
pub struct Thing(Ref);
impl Drop for Thing { fn drop(&mut self) { unsafe { CFRelease(self.0) } } }
fn string(s: &str) -> Option<Thing> { let c = CString::new(s).ok()?; let r = unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8) }; (!r.is_null()).then(|| Thing(r)) }
unsafe fn number(r: Ref) -> Option<f64> { if r.is_null() { return None; } if CFGetTypeID(r) == CFBooleanGetTypeID() { return Some(CFBooleanGetValue(r) as f64); } if CFGetTypeID(r) != CFNumberGetTypeID() { return None; } let mut v = 0f64; CFNumberGetValue(r, 13, (&mut v as *mut f64).cast()); Some(v) } // 13: a double
unsafe fn text(r: Ref) -> Option<String> {
    if r.is_null() { return None; } let t = CFGetTypeID(r);
    if t == CFDataGetTypeID() { let b = std::slice::from_raw_parts(CFDataGetBytePtr(r), CFDataGetLength(r).max(0) as usize); return Some(String::from_utf8_lossy(b.split(|c| *c == 0).next()?).into()); }
    if t != CFStringGetTypeID() { return None; } let mut b = [0 as c_char; 512]; (CFStringGetCString(r, b.as_mut_ptr(), 512, UTF8) != 0).then(|| CStr::from_ptr(b.as_ptr()).to_string_lossy().trim().to_string())
}
impl Thing {
    pub fn number(&self) -> Option<f64> { unsafe { number(self.0) } }
    pub fn text(&self) -> Option<String> { unsafe { text(self.0) } }
    pub fn bytes(&self) -> Option<Vec<u8>> { unsafe { if CFGetTypeID(self.0) != CFDataGetTypeID() { return None; } let (b, n) = (CFDataGetBytePtr(self.0), CFDataGetLength(self.0)); if b.is_null() || n <= 0 { return None; } Some(std::slice::from_raw_parts(b, n as usize).to_vec()) } }
    fn get(&self, k: &str) -> Option<Ref> { unsafe { if CFGetTypeID(self.0) != CFDictionaryGetTypeID() { return None; } let k = string(k)?; Some(CFDictionaryGetValue(self.0, k.0)).filter(|r| !r.is_null()) } }
    pub fn number_of(&self, k: &str) -> Option<f64> { self.get(k).and_then(|r| unsafe { number(r) }) }
    pub fn text_of(&self, k: &str) -> Option<String> { self.get(k).and_then(|r| unsafe { text(r) }) }
}
/// A device, or a part of one.
pub struct Device(Port);
impl Drop for Device { fn drop(&mut self) { unsafe { IOObjectRelease(self.0); } } }
#[derive(Clone, Copy)]
pub enum Where { Here = 0, Below = 1, Above = 3 }
impl Device {
    pub fn all(class: &str) -> Vec<Device> {
        let Ok(c) = CString::new(class) else { return vec![] }; let mut out = vec![];
        unsafe { let mut it = 0; if IOServiceGetMatchingServices(0, IOServiceMatching(c.as_ptr()), &mut it) != 0 { return out; } loop { let d = IOIteratorNext(it); if d == 0 { break; } out.push(Device(d)); } IOObjectRelease(it); } out
    }
    pub fn get(&self, key: &str, at: Where) -> Option<Thing> { let k = string(key)?; let r = unsafe { IORegistryEntrySearchCFProperty(self.0, c"IOService".as_ptr(), k.0, std::ptr::null(), at as u32) }; (!r.is_null()).then(|| Thing(r)) }
    pub fn id(&self) -> u64 { let mut n = 0; unsafe { IORegistryEntryGetRegistryEntryID(self.0, &mut n); } n }
}

#[test]
fn what_is_not_there_does_no_harm() { let l = Device::all("IOPlatformExpertDevice"); assert!(!l.is_empty() && Device::all("NoSuchDevice").is_empty()); for w in [Where::Here, Where::Below, Where::Above] { assert!(l[0].get("no such thing", w).is_none()); } assert!(l[0].get("model", Where::Here).and_then(|t| t.text()).is_some_and(|t| !t.is_empty())); }
