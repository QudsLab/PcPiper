// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Other devices in the own network.
use super::{net::card_of, text};
use std::{net::{Ipv4Addr, Ipv6Addr}, ptr::null_mut};
use windows_sys::Win32::{NetworkManagement::IpHelper::*, Networking::WinSock::*};

#[derive(Clone, Debug, PartialEq)]
pub struct Neighbour { pub mac: String, pub ip: Ipv4Addr, /** It answered a moment ago. Windows also remembers those that left long ago. */ pub sure: bool }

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
            out.push(Neighbour { mac: mac(&r.PhysicalAddress[..6]), ip, sure: r.State == NlnsReachable });
        }
        FreeMibTable(t.cast());
    }
    out
}

/// Network cards of every kind, also those of VPN programs: the name Windows shows, what it is, and its address while it is connected.
pub fn cards() -> Vec<(String, String, Option<Ipv4Addr>)> {
    let mut n = 32 * 1024u32;
    for _ in 0..4 {
        let mut b = vec![0u64; n as usize / 8 + 1]; let first = b.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        match unsafe { GetAdaptersAddresses(AF_INET as u32, GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER, null_mut(), first, &mut n) } {
            0 => { let (mut out, mut at) = (vec![], first); unsafe { while !at.is_null() { let a = &*at; if a.IfType != IF_TYPE_SOFTWARE_LOOPBACK { let u = a.FirstUnicastAddress; let ip = (a.OperStatus == 1 && !u.is_null()).then(|| { let s = (*u).Address.lpSockaddr as *const SOCKADDR_IN; Ipv4Addr::from((*s).sin_addr.S_un.S_addr.to_ne_bytes()) }).filter(|i| !i.is_link_local() && !i.is_unspecified()); out.push((super::text_at(a.FriendlyName), super::text_at(a.Description), ip)); } at = a.Next; } } return out; }
            111 => continue, // it became longer, and `n` says how long
            _ => break,
        }
    }
    vec![]
}
pub fn card_ip(name: &str) -> Option<Ipv4Addr> { cards().into_iter().find(|c| c.0 == name)?.2 }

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

/// Our own addresses of IPv6, and the card each belongs to.
pub fn ours6() -> Vec<(Ipv6Addr, u32)> {
    let mut out = vec![];
    unsafe {
        let mut t: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut();
        if GetUnicastIpAddressTable(AF_INET6, &mut t) != 0 || t.is_null() { return out; }
        for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) { let ip = Ipv6Addr::from(r.Address.Ipv6.sin6_addr.u.Byte); if !ip.is_loopback() && r.DadState == IpDadStatePreferred { out.push((ip, r.InterfaceIndex)); } }
        FreeMibTable(t.cast());
    }
    out
}

/// Asks these addresses once whether they are still there, and gives back who answered.
pub fn ask(list: &[Ipv4Addr]) -> Vec<Neighbour> {
    let mut cards = vec![];
    unsafe { let mut t: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut(); if GetUnicastIpAddressTable(AF_INET, &mut t) == 0 && !t.is_null() { for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) { cards.push((u32::from(Ipv4Addr::from(r.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes())), r.OnLinkPrefixLength, r.InterfaceIndex)); } FreeMibTable(t.cast()); } }
    let (next, out) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..list.len().min(8) { s.spawn(|| while let Some(ip) = list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let n = u32::from(*ip); let Some(card) = cards.iter().find(|c| (1..=32).contains(&c.1) && card_of(c.2) && (c.0 ^ n) >> (32 - c.1) == 0) else { continue };
        unsafe { let mut row: MIB_IPNET_ROW2 = std::mem::zeroed(); row.InterfaceIndex = card.2; row.Address.Ipv4.sin_family = AF_INET; row.Address.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets()); if ResolveIpNetEntry2(&mut row, std::ptr::null()) == 0 && row.PhysicalAddressLength == 6 { out.lock().unwrap_or_else(|e| e.into_inner()).push(Neighbour { mac: mac(&row.PhysicalAddress[..6]), ip: *ip, sure: true }); } }
    }); });
    out.into_inner().unwrap_or_else(|e| e.into_inner())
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

/// Ways out that ended tunnels left behind. Windows would send a new tunnel's connections to a server that is long gone.
/// Only ours are meant: whole ways out over a card of OpenVPN, with the high number that `ovpn` gives them.
pub fn forget_old_ways() -> usize {
    unsafe {
        let mut t: *mut MIB_IPFORWARD_TABLE2 = null_mut(); if GetIpForwardTable2(AF_INET, &mut t) != 0 || t.is_null() { return 0; }
        let n = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize).iter().filter(|r| {
            if r.DestinationPrefix.PrefixLength != 0 || !(8000..=9000).contains(&r.Metric) { return false; }
            let mut c: MIB_IF_ROW2 = std::mem::zeroed(); c.InterfaceLuid = r.InterfaceLuid; if GetIfEntry2(&mut c) != 0 { return false; }
            let what = text(&c.Description).to_lowercase(); ["tap-windows", "openvpn", "wintun"].iter().any(|w| what.contains(w)) && DeleteIpForwardEntry2(*r) == 0
        }).count();
        FreeMibTable(t.cast()); n
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_the_own_network() {
        for n in super::neighbours() { assert_eq!(n.mac.len(), 17); assert!(n.ip.is_private()); }
        if let Some(r) = super::router() { let l = super::ask(&[r]); assert!(l.iter().all(|n| n.ip == r && n.mac.len() == 17), "{l:?}");  assert!(super::ours().iter().any(|o| !o.0.is_loopback()), "{r}"); }
    }
}
