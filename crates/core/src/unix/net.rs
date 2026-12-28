// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Open connections, network cards and our own addresses.
use std::{collections::HashSet, ffi::CStr, net::{IpAddr, Ipv4Addr, Ipv6Addr}};

#[derive(Clone, Debug)]
pub struct Socket { pub pid: u32, pub udp: bool, pub local: (IpAddr, u16), pub remote: Option<(IpAddr, u16)>, pub state: &'static str }
/// ::ffff:1.2.3.4 is 1.2.3.4.
pub fn plain(a: IpAddr) -> IpAddr { a.to_canonical() }
#[cfg(target_os = "linux")]
pub use super::sockets_linux::sockets;
#[cfg(target_os = "macos")]
pub use super::sockets_mac::sockets;

/// An address of a card of this computer.
pub(super) struct Card { pub name: String, pub ip: IpAddr, pub long: u8, pub index: u32, pub up: bool }
pub(super) unsafe fn address(a: *const libc::sockaddr) -> Option<IpAddr> {
    if a.is_null() { return None; }
    match (*a).sa_family as i32 {
        libc::AF_INET => Some(Ipv4Addr::from((*(a as *const libc::sockaddr_in)).sin_addr.s_addr.to_ne_bytes()).into()),
        libc::AF_INET6 => { let mut b = (*(a as *const libc::sockaddr_in6)).sin6_addr.s6_addr; if b[0] == 0xfe && b[1] & 0xc0 == 0x80 { b[2] = 0; b[3] = 0; } Some(plain(Ipv6Addr::from(b).into())) } // macOS writes the number of the card into it
        _ => None,
    }
}
pub(super) fn cards() -> Vec<Card> {
    let mut out = vec![];
    unsafe {
        let mut first: *mut libc::ifaddrs = std::ptr::null_mut(); if libc::getifaddrs(&mut first) != 0 { return out; }
        let mut at = first;
        while !at.is_null() {
            let a = &*at; at = a.ifa_next; let Some(ip) = address(a.ifa_addr) else { continue };
            let long = address_mask(a.ifa_netmask, ip.is_ipv6());
            out.push(Card { name: CStr::from_ptr(a.ifa_name).to_string_lossy().into(), ip, long, index: libc::if_nametoindex(a.ifa_name), up: a.ifa_flags as i32 & (libc::IFF_UP | libc::IFF_RUNNING) == libc::IFF_UP | libc::IFF_RUNNING });
        }
        libc::freeifaddrs(first);
    }
    out
}
unsafe fn address_mask(a: *const libc::sockaddr, six: bool) -> u8 {
    if a.is_null() { return 0; }
    if six { (*(a as *const libc::sockaddr_in6)).sin6_addr.s6_addr.iter().map(|b| b.count_ones() as u8).sum() } else { (*(a as *const libc::sockaddr_in)).sin_addr.s_addr.count_ones() as u8 }
}
/// Is this a real network card? Virtual ones (Docker, a VPN) have their own small networks.
#[cfg(target_os = "linux")]
pub(super) fn real(name: &str) -> bool { std::path::Path::new("/sys/class/net").join(name).join("device").exists() }
#[cfg(target_os = "macos")]
pub(super) fn real(name: &str) -> bool { name.starts_with("en") }

/// Bytes all real network cards received and sent. Virtual ones would count the same bytes twice.
#[cfg(target_os = "linux")]
pub fn card_bytes() -> (u64, u64) {
    let t = std::fs::read_to_string("/proc/net/dev").unwrap_or_default();
    let all: Vec<(&str, u64, u64)> = t.lines().filter_map(|l| { let (n, v) = l.split_once(':')?; let v: Vec<u64> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect(); Some((n.trim(), *v.first()?, *v.get(8)?)) }).filter(|c| c.0 != "lo").collect();
    let sum = |own: bool| all.iter().filter(|c| !own || real(c.0)).fold((0, 0), |a, c| (a.0 + c.1, a.1 + c.2));
    // Inside of a container no card is a real one.
    if all.iter().any(|c| real(c.0)) { sum(true) } else { sum(false) }
}
#[cfg(target_os = "macos")]
pub fn card_bytes() -> (u64, u64) {
    let mut how = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0]; let mut n = 0usize; let mut sum = (0, 0);
    unsafe {
        if libc::sysctl(how.as_mut_ptr(), 6, std::ptr::null_mut(), &mut n, std::ptr::null_mut(), 0) != 0 { return sum; }
        n += 4096; let mut b = vec![0u8; n]; if libc::sysctl(how.as_mut_ptr(), 6, b.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) != 0 { return sum; }
        let mut at = 0;
        while at + 4 <= n {
            let long = u16::from_ne_bytes([b[at], b[at + 1]]) as usize; if long == 0 { break; }
            if b[at + 3] as i32 == libc::RTM_IFINFO2 && at + size_of::<libc::if_msghdr2>() <= n {
                let m = (b.as_ptr().add(at) as *const libc::if_msghdr2).read_unaligned(); let mut name = [0 as libc::c_char; libc::IF_NAMESIZE];
                if !libc::if_indextoname(m.ifm_index as u32, name.as_mut_ptr()).is_null() && real(&CStr::from_ptr(name.as_ptr()).to_string_lossy()) { sum.0 += m.ifm_data.ifi_ibytes; sum.1 += m.ifm_data.ifi_obytes; }
            }
            at += long;
        }
    }
    sum
}
pub fn own_addresses() -> HashSet<IpAddr> { cards().into_iter().map(|c| c.ip).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sees_its_own_connection() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let c = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (me, there) = (c.local_addr().unwrap(), l.local_addr().unwrap()); let pid = std::process::id(); let all = sockets();
        assert!(all.iter().any(|s| s.pid == pid && s.local == (me.ip(), me.port()) && s.remote == Some((there.ip(), there.port())) && s.state == "Connected"), "{all:?}");
        assert!(all.iter().any(|s| s.pid == pid && s.local.1 == there.port() && s.remote.is_none() && s.state == "Listening"), "{all:?}");
        assert!(own_addresses().contains(&"127.0.0.1".parse().unwrap())); assert!(card_bytes().0 > 0 || cards().iter().all(|c| c.ip.is_loopback()));
    }
}
