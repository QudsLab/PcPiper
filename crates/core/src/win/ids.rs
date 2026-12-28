// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What tells this computer from every other one. Nothing of it leaves this file as it is: see `crate::ids`.
use super::{text, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, NetworkManagement::IpHelper::*, Storage::FileSystem::*, System::{Registry::*, SystemInformation::GetSystemFirmwareTable, IO::DeviceIoControl}};

fn told(key: &str, name: &str) -> String { let mut t = [0u16; 256]; let mut n = 512u32; if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY, null_mut(), t.as_mut_ptr().cast(), &mut n) } != 0 { return String::new(); } text(&t) }
/// The name of the processor.
pub fn processor() -> String { told(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString") }
/// Kind and value. Of cards and disks there may be several.
pub fn all() -> Vec<(&'static str, String)> {
    let mut l = vec![("machine", told(r"SOFTWARE\Microsoft\Cryptography", "MachineGuid"))]; l.extend(firmware());
    l.extend(cards().into_iter().map(|c| ("net", c))); l.extend((0..8).filter_map(disk).map(|d| ("disk", d)));
    l.extend((0..4).map(|i| ("gpu", told(&format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"), "MatchingDeviceId"))).filter(|g| g.1.to_lowercase().starts_with(r"pci\"))); l
}
fn firmware() -> Vec<(&'static str, String)> {
    const RSMB: u32 = 0x5253_4D42; let n = unsafe { GetSystemFirmwareTable(RSMB, 0, null_mut(), 0) }; let mut b = vec![0u8; n as usize]; let got = unsafe { GetSystemFirmwareTable(RSMB, 0, b.as_mut_ptr().cast(), n) }; b.truncate(got.min(n) as usize); smbios(b.get(8..).unwrap_or(&[]))
}
/// The table that the maker of the board wrote: number of the computer, serial of the board.
fn smbios(mut b: &[u8]) -> Vec<(&'static str, String)> {
    let mut out = vec![];
    while b.len() >= 4 && b[1] >= 4 && b.len() >= b[1] as usize {
        let (kind, head) = (b[0], &b[..b[1] as usize]); let rest = &b[head.len()..]; let end = rest.windows(2).position(|w| w == [0, 0]).map_or(rest.len(), |i| i + 2); let words: Vec<&[u8]> = rest[..end].split(|c| *c == 0).collect();
        let word = |at: usize| head.get(at).filter(|n| **n > 0).and_then(|n| words.get(*n as usize - 1)).map(|w| String::from_utf8_lossy(w).trim().to_string()).unwrap_or_default();
        match kind { 1 => { if let Some(u) = head.get(8..24) { if u.iter().any(|x| *x != u[0]) { out.push(("hardware", u.iter().map(|x| format!("{x:02x}")).collect())); } } } 2 => out.push(("board", word(7))), 127 => break, _ => {} } b = &rest[end..];
    } out
}
/// The address that was burnt into each real card, also while the system shows another one.
fn cards() -> Vec<String> {
    let mut l = vec![];
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = null_mut(); if GetIfTable2(&mut t) != 0 || t.is_null() { return l; }
        for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
            // The first bit: there is hardware. Wired and wireless only; the filters above a card have its address too.
            if r.InterfaceAndOperStatusFlags._bitfield & 1 == 0 || !matches!(r.Type, 6 | 71) || r.PhysicalAddressLength != 6 { continue; }
            l.push(r.PermanentPhysicalAddress[..6].iter().map(|b| format!("{b:02x}")).collect::<String>());
        } FreeMibTable(t.cast());
    } l
}
/// The serial of a disk that is built in.
fn disk(n: u32) -> Option<String> {
    unsafe {
        let h = CreateFileW(wide(&format!(r"\\.\PhysicalDrive{n}")).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut()); if h == INVALID_HANDLE_VALUE { return None; }
        let (q, mut b, mut got) = ([0u32; 3], [0u8; 1024], 0u32); let ok = DeviceIoControl(h, 0x2D1400, q.as_ptr().cast(), 12, b.as_mut_ptr().cast(), 1024, &mut got, null_mut()) != 0; CloseHandle(h);
        // Byte 28: how it is connected. 7 is USB: it may be in another computer tomorrow.
        if !ok || got < 36 || b[28] == 7 { return None; } let at = u32::from_le_bytes([b[24], b[25], b[26], b[27]]) as usize; if at == 0 || at >= got as usize { return None; }
        let s = &b[at..got as usize]; Some(String::from_utf8_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]).trim().to_string())
    }
}
#[test]
fn reads_the_table_of_the_board() {
    let mut b = vec![1u8, 27, 1, 0, 1, 2, 0, 3]; b.extend(1..=16u8); b.extend([6, 0, 0]); b.extend(b"Maker\0Model\0SN-1\0\0"); b.extend([2, 8, 2, 0, 1, 0, 0, 2]); b.extend(b"Maker\0B-77\0\0"); b.extend([127, 4, 3, 0, 0, 0]);
    assert_eq!(smbios(&b), [("hardware", "0102030405060708090a0b0c0d0e0f10".to_string()), ("board", "B-77".into())]); assert!(smbios(&[1, 200, 0, 0]).is_empty() && smbios(&[]).is_empty());
}
