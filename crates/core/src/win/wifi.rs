// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Which Wi-Fi network this computer is in, and which stations it hears. Windows counts that as knowing where one is,
//! so it is only asked when the person has switched it on.
use super::wide;
use windows_sys::Win32::{Foundation::*, NetworkManagement::WiFi::*, System::LibraryLoader::*};

/// One station with its number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Air { pub name: String, pub station: String, pub open: bool }
fn name(s: &DOT11_SSID) -> String { String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned() }
fn number(b: &[u8; 6]) -> String { b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(":") }

type Open = unsafe extern "system" fn(u32, *const core::ffi::c_void, *mut u32, *mut HANDLE) -> u32;
type Cards = unsafe extern "system" fn(HANDLE, *const core::ffi::c_void, *mut *mut WLAN_INTERFACE_INFO_LIST) -> u32;
type Ask = unsafe extern "system" fn(HANDLE, *const windows_sys::core::GUID, WLAN_INTF_OPCODE, *const core::ffi::c_void, *mut u32, *mut *mut core::ffi::c_void, *mut WLAN_OPCODE_VALUE_TYPE) -> u32;
type Hear = unsafe extern "system" fn(HANDLE, *const windows_sys::core::GUID, *const DOT11_SSID, DOT11_BSS_TYPE, windows_sys::core::BOOL, *const core::ffi::c_void, *mut *mut WLAN_BSS_LIST) -> u32;
type Free = unsafe extern "system" fn(*const core::ffi::c_void);
type Shut = unsafe extern "system" fn(HANDLE, *const core::ffi::c_void) -> u32;

/// The own network, if there is one, and all that is heard. Some Windows have no Wi-Fi at all, so its part is looked for first.
pub fn air() -> Result<(Option<Air>, Vec<Air>), String> {
    const NONE: &str = "This computer has no Wi-Fi."; let bad = |e: u32| if e == ERROR_ACCESS_DENIED { "Windows only tells this when apps may know the location: Settings, Privacy, Location.".to_string() } else { std::io::Error::from_raw_os_error(e as i32).to_string() };
    unsafe {
        let lib = LoadLibraryExW(wide("wlanapi.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32); if lib.is_null() { return Err(NONE.into()); }
        macro_rules! get { ($n:literal, $t:ty) => { match GetProcAddress(lib, concat!($n, "\0").as_ptr()) { Some(f) => std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(f), None => return Err(NONE.into()) } } }
        let (open, cards, ask, hear, free, shut) = (get!("WlanOpenHandle", Open), get!("WlanEnumInterfaces", Cards), get!("WlanQueryInterface", Ask), get!("WlanGetNetworkBssList", Hear), get!("WlanFreeMemory", Free), get!("WlanCloseHandle", Shut));
        let (mut h, mut v) = (std::ptr::null_mut(), 0); if open(2, std::ptr::null(), &mut v, &mut h) != 0 { return Err(NONE.into()); }
        let r = (|| {
            let mut l = std::ptr::null_mut(); let e = cards(h, std::ptr::null(), &mut l); if e != 0 { return Err(bad(e)); } let all: Vec<_> = std::slice::from_raw_parts((*l).InterfaceInfo.as_ptr(), (*l).dwNumberOfItems as usize).iter().map(|c| (c.InterfaceGuid, c.isState)).collect(); free(l.cast()); if all.is_empty() { return Err(NONE.into()); }
            let (mut own, mut near) = (None, vec![]);
            for (card, state) in all {
                if state == wlan_interface_state_connected && own.is_none() { let (mut n, mut p) = (0u32, std::ptr::null_mut()); let e = ask(h, &card, wlan_intf_opcode_current_connection, std::ptr::null(), &mut n, &mut p, std::ptr::null_mut()); if e != 0 { return Err(bad(e)); } let c = &*(p as *const WLAN_CONNECTION_ATTRIBUTES); let a = &c.wlanAssociationAttributes; own = Some(Air { name: name(&a.dot11Ssid), station: number(&a.dot11Bssid), open: c.wlanSecurityAttributes.bSecurityEnabled == 0 }); free(p); }
                let mut l = std::ptr::null_mut(); let e = hear(h, &card, std::ptr::null(), dot11_BSS_type_any, 0, std::ptr::null(), &mut l); if e == ERROR_ACCESS_DENIED { return Err(bad(e)); } if e != 0 { continue; }
                // The bit says that a station wants some kind of encryption.
                let first = std::ptr::addr_of!((*l).wlanBssEntries) as *const WLAN_BSS_ENTRY; for i in 0..(*l).dwNumberOfItems as usize { let b = &*first.add(i); near.push(Air { name: name(&b.dot11Ssid), station: number(&b.dot11Bssid), open: b.usCapabilityInformation & 0x10 == 0 }); } free(l.cast());
            }
            Ok((own, near))
        })(); shut(h, std::ptr::null()); r
    }
}
