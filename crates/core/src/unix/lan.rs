// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Other devices in the own network.
use super::net::{cards as all, real};
use std::{ffi::CStr, net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket}};

#[derive(Clone, Debug, PartialEq)]
pub struct Neighbour { pub mac: String, pub ip: Ipv4Addr, /** It answered a moment ago. The system also remembers those that left. */ pub sure: bool }

/// "0:1b:2:.." as macOS writes it, or "00:1b:02:..".
fn mac(s: &str) -> Option<String> { let b: Vec<u8> = s.split(':').map(|x| u8::from_str_radix(x, 16)).collect::<Result<_, _>>().ok()?; (b.len() == 6 && b[0] & 1 == 0 && b.iter().any(|x| *x != 0)).then(|| b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(":")) }
/// Devices this computer has heard of lately. The system keeps this list itself, nothing is sent.
#[cfg(target_os = "linux")]
pub fn neighbours() -> Vec<Neighbour> {
    std::fs::read_to_string("/proc/net/arp").unwrap_or_default().lines().skip(1).filter_map(|l| { let w: Vec<&str> = l.split_whitespace().collect(); let ip: Ipv4Addr = w.first()?.parse().ok()?; (ip.is_private() && real(w.get(5)?) && *w.get(2)? != "0x0").then_some(Neighbour { mac: mac(w.get(3)?)?, ip, sure: false }) }).collect()
}
#[cfg(target_os = "macos")]
pub fn neighbours() -> Vec<Neighbour> {
    // ? (192.168.1.1) at 0:11:22:33:44:55 on en0 ifscope [ethernet]
    super::told("/usr/sbin/arp", &["-an"]).lines().filter_map(|l| { let ip: Ipv4Addr = l.split_once('(')?.1.split_once(')')?.0.parse().ok()?; let mut w = l.split_once(" at ")?.1.split_whitespace(); let m = mac(w.next()?)?; w.next(); (ip.is_private() && real(w.next()?)).then_some(Neighbour { mac: m, ip, sure: false }) }).collect()
}
pub fn cards() -> Vec<(String, String, Option<Ipv4Addr>)> { all().into_iter().filter(|c| c.up && !c.ip.is_loopback()).filter_map(|c| match c.ip { IpAddr::V4(i) => Some((c.name.clone(), c.name, Some(i))), _ => None }).collect() }
pub fn card_ip(name: &str) -> Option<Ipv4Addr> { cards().into_iter().find(|c| c.0 == name)?.2 }
/// Our own addresses on real network cards, with the length of the network part.
pub fn ours() -> Vec<(Ipv4Addr, u8)> { all().into_iter().filter(|c| c.up && real(&c.name)).filter_map(|c| match c.ip { IpAddr::V4(i) if i.is_private() => Some((i, c.long)), _ => None }).collect() }
pub fn ours6() -> Vec<(Ipv6Addr, u32)> { all().into_iter().filter(|c| c.up).filter_map(|c| match c.ip { IpAddr::V6(i) if !i.is_loopback() => Some((i, c.index)), _ => None }).collect() }
/// Says a word to these addresses. The system then asks whether they are still there, and forgets those that do not answer.
pub fn ask(list: &[Ipv4Addr]) -> Vec<Neighbour> {
    let Ok(s) = UdpSocket::bind("0.0.0.0:0") else { return vec![] }; for a in list { let _ = s.send_to(&[0], (*a, 9)); } if list.is_empty() { return vec![]; } std::thread::sleep(std::time::Duration::from_secs(10));
    neighbours().into_iter().filter(|n| list.contains(&n.ip)).map(|n| Neighbour { sure: true, ..n }).collect()
}
/// Says a word to every address of the own network, so the system has to ask who has it. At most 254 addresses for each card.
pub fn ask_all() {
    let Ok(s) = UdpSocket::bind("0.0.0.0:0") else { return };
    for (ip, _) in ours() { let n = u32::from(ip) & !255; for (i, a) in (1..255).map(|i| Ipv4Addr::from(n + i)).enumerate() { if a != ip { let _ = s.send_to(&[0], (a, 9)); } if i % 16 == 15 { std::thread::sleep(std::time::Duration::from_millis(20)); } } }
    std::thread::sleep(std::time::Duration::from_secs(2));
}
/// The name a device goes by in this network. Can take some seconds.
pub fn name(ip: Ipv4Addr) -> String {
    unsafe {
        let mut a: libc::sockaddr_in = std::mem::zeroed(); a.sin_family = libc::AF_INET as _; a.sin_addr.s_addr = u32::from_ne_bytes(ip.octets()); #[cfg(target_os = "macos")] { a.sin_len = size_of::<libc::sockaddr_in>() as u8; }
        let mut b = [0 as libc::c_char; 256]; if libc::getnameinfo((&a as *const libc::sockaddr_in).cast(), size_of::<libc::sockaddr_in>() as _, b.as_mut_ptr(), 256, std::ptr::null_mut(), 0, libc::NI_NAMEREQD) != 0 { return String::new(); }
        let n = CStr::from_ptr(b.as_ptr()).to_string_lossy().into_owned(); ["", ".local", ".lan", ".home", ".localdomain"].iter().rev().find_map(|e| n.strip_suffix(e)).unwrap_or(&n).into()
    }
}
/// The address everything goes through to reach the internet.
#[cfg(target_os = "linux")]
pub fn router() -> Option<Ipv4Addr> {
    std::fs::read_to_string("/proc/net/route").ok()?.lines().skip(1).filter_map(|l| { let w: Vec<&str> = l.split_whitespace().collect(); (*w.get(1)? == "00000000" && real(w[0])).then_some((w.get(6)?.parse::<u32>().ok()?, Ipv4Addr::from(u32::from_str_radix(w.get(2)?, 16).ok()?.to_ne_bytes()))) }).min().map(|r| r.1)
}
#[cfg(target_os = "macos")]
pub fn router() -> Option<Ipv4Addr> { super::told("/sbin/route", &["-n", "get", "default"]).lines().find_map(|l| l.trim().strip_prefix("gateway:")?.trim().parse().ok()) }

#[cfg(test)]
mod tests {
    #[test]
    fn knows_the_own_network() {
        for n in super::neighbours() { assert_eq!(n.mac.len(), 17); assert!(n.ip.is_private()); } println!("{:?} {:?} {:?}", super::router(), super::ours(), super::cards());
        assert_eq!(super::mac("0:1b:2:a:ff:9"), Some("00:1B:02:0A:FF:09".into())); assert_eq!((super::mac("(incomplete)"), super::mac("ff:ff:ff:ff:ff:ff")), (None, None));
    }
}
