//! Other devices in the own network.
use super::{net::card_of, text};
use std::{net::Ipv4Addr, ptr::null_mut};
use windows_sys::Win32::{NetworkManagement::IpHelper::*, Networking::WinSock::*};

#[derive(Clone, Debug, PartialEq)]
pub struct Neighbour { pub mac: String, pub ip: Ipv4Addr }

fn mac(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(":") }

/// Devices this computer has heard of lately. Windows keeps this list itself, nothing is sent.
pub fn neighbours() -> Vec<Neighbour> {
    let mut out = vec![];
    unsafe {
        let mut t: *mut MIB_IPNET_TABLE2 = null_mut();
        if GetIpNetTable2(AF_INET, &mut t) != 0 || t.is_null() { return out; }
        for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
            let ip = Ipv4Addr::from(r.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes());
            let known = (NlnsProbe..=NlnsReachable).contains(&r.State);
            if !known || r.PhysicalAddressLength != 6 || r.PhysicalAddress[0] & 1 == 1 || !ip.is_private() || !card_of(r.InterfaceIndex) { continue; }
            out.push(Neighbour { mac: mac(&r.PhysicalAddress[..6]), ip });
        }
        FreeMibTable(t.cast());
    }
    out
}

/// Our own addresses on real network cards, with the length of the network part.
pub fn ours() -> Vec<(Ipv4Addr, u8)> {
    let mut out = vec![];
    unsafe {
        let mut t: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut();
        if GetUnicastIpAddressTable(AF_INET, &mut t) != 0 || t.is_null() { return out; }
        for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
            let ip = Ipv4Addr::from(r.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes());
            if ip.is_private() && card_of(r.InterfaceIndex) { out.push((ip, r.OnLinkPrefixLength)); }
        }
        FreeMibTable(t.cast());
    }
    out
}

/// Asks every address of the own network who has it. At most 254 addresses for each card.
pub fn ask_all() {
    let mut all = vec![];
    for (ip, _) in ours() { let n = u32::from(ip) & !255; all.extend((1..255).map(|i| Ipv4Addr::from(n + i)).filter(|a| *a != ip)); }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..32 { s.spawn(|| while let Some(ip) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let (mut b, mut n) = ([0u8; 8], 8u32);
        unsafe { SendARP(u32::from_ne_bytes(ip.octets()), 0, b.as_mut_ptr().cast(), &mut n); }
    }); });
}

/// The name a device goes by in this network. Can take some seconds.
pub fn name(ip: Ipv4Addr) -> String {
    unsafe {
        let mut a: SOCKADDR_IN = std::mem::zeroed();
        a.sin_family = AF_INET;
        a.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
        let mut b = [0u16; 256];
        if GetNameInfoW((&a as *const SOCKADDR_IN).cast(), size_of::<SOCKADDR_IN>() as i32, b.as_mut_ptr(), 256, null_mut(), 0, NI_NAMEREQD as i32) != 0 { return String::new(); }
        let n = text(&b);
        ["", ".local", ".lan", ".home", ".localdomain"].iter().rev().find_map(|e| n.strip_suffix(e)).unwrap_or(&n).into()
    }
}

/// The address everything goes through to reach the internet.
pub fn router() -> Option<Ipv4Addr> {
    unsafe {
        let mut t: *mut MIB_IPFORWARD_TABLE2 = null_mut();
        if GetIpForwardTable2(AF_INET, &mut t) != 0 || t.is_null() { return None; }
        let best = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize).iter().filter(|r| r.DestinationPrefix.PrefixLength == 0 && card_of(r.InterfaceIndex)).min_by_key(|r| r.Metric)
            .map(|r| Ipv4Addr::from(r.NextHop.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()));
        FreeMibTable(t.cast());
        best
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_the_own_network() {
        for n in super::neighbours() { assert_eq!(n.mac.len(), 17); assert!(n.ip.is_private()); }
        if let Some(r) = super::router() { assert!(super::ours().iter().any(|o| !o.0.is_loopback()), "{r}"); }
    }
}
