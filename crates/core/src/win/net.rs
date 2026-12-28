// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Open connections, network cards and our own addresses.
use std::{collections::HashSet, ffi::c_void, net::{IpAddr, Ipv4Addr, Ipv6Addr}, ptr::null_mut};
use windows_sys::Win32::{NetworkManagement::IpHelper::*, Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC}};

#[derive(Clone, Debug)]
pub struct Socket {
    pub pid: u32,
    pub udp: bool,
    pub local: (IpAddr, u16),
    pub remote: Option<(IpAddr, u16)>,
    pub state: &'static str,
}

fn port(p: u32) -> u16 { u16::from_be(p as u16) }
fn v4(a: u32) -> IpAddr { Ipv4Addr::from(a.to_ne_bytes()).into() }
fn v6(a: [u8; 16]) -> IpAddr { plain(Ipv6Addr::from(a).into()) }
/// ::ffff:1.2.3.4 is 1.2.3.4.
pub fn plain(a: IpAddr) -> IpAddr { a.to_canonical() }

/// Asks for a table that may grow between two questions, and gives its rows.
unsafe fn rows<T: Copy>(ask: impl Fn(*mut c_void, *mut u32) -> u32) -> Vec<T> {
    let mut size = 64 * 1024u32;
    for _ in 0..5 {
        let mut buf = vec![0u32; size as usize / 4 + 1];
        size = (buf.len() * 4) as u32;
        match ask(buf.as_mut_ptr().cast(), &mut size) {
            0 => {
                let n = (buf[0] as usize).min((buf.len() - 1) * 4 / size_of::<T>());
                return (0..n).map(|i| (buf.as_ptr().add(1) as *const T).add(i).read_unaligned()).collect();
            }
            122 => size += 16 * 1024,
            _ => break,
        }
    }
    vec![]
}

pub fn sockets() -> Vec<Socket> {
    let state = |s: u32| match s { 2 => "Listening", 3 | 4 => "Connecting", 5 => "Connected", 6..=10 | 12 => "Closing", 11 => "Closed", _ => "" };
    let tcp = |family: u16| move |b: *mut c_void, n: *mut u32| unsafe { GetExtendedTcpTable(b, n, 0, family as u32, TCP_TABLE_OWNER_PID_ALL, 0) };
    let udp = |family: u16| move |b: *mut c_void, n: *mut u32| unsafe { GetExtendedUdpTable(b, n, 0, family as u32, UDP_TABLE_OWNER_PID, 0) };
    let mut out = vec![];
    unsafe {
        out.extend(rows::<MIB_TCPROW_OWNER_PID>(tcp(AF_INET)).iter().map(|r| Socket { pid: r.dwOwningPid, udp: false, local: (v4(r.dwLocalAddr), port(r.dwLocalPort)), remote: (r.dwState != 2).then(|| (v4(r.dwRemoteAddr), port(r.dwRemotePort))), state: state(r.dwState) }));
        out.extend(rows::<MIB_TCP6ROW_OWNER_PID>(tcp(AF_INET6)).iter().map(|r| Socket { pid: r.dwOwningPid, udp: false, local: (v6(r.ucLocalAddr), port(r.dwLocalPort)), remote: (r.dwState != 2).then(|| (v6(r.ucRemoteAddr), port(r.dwRemotePort))), state: state(r.dwState) }));
        out.extend(rows::<MIB_UDPROW_OWNER_PID>(udp(AF_INET)).iter().map(|r| Socket { pid: r.dwOwningPid, udp: true, local: (v4(r.dwLocalAddr), port(r.dwLocalPort)), remote: None, state: "Listening" }));
        out.extend(rows::<MIB_UDP6ROW_OWNER_PID>(udp(AF_INET6)).iter().map(|r| Socket { pid: r.dwOwningPid, udp: true, local: (v6(r.ucLocalAddr), port(r.dwLocalPort)), remote: None, state: "Listening" }));
    }
    out
}

/// Is this a real network card? Virtual ones (Docker, a VPN) have their own small networks.
pub fn card_of(index: u32) -> bool {
    unsafe {
        let mut r: MIB_IF_ROW2 = std::mem::zeroed();
        r.InterfaceIndex = index;
        GetIfEntry2(&mut r) == 0 && r.InterfaceAndOperStatusFlags._bitfield & 1 == 1
    }
}

/// Bytes all real network cards received and sent. Virtual ones would count the same bytes twice.
pub fn card_bytes() -> (u64, u64) {
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = null_mut();
        if GetIfTable2(&mut t) != 0 || t.is_null() { return (0, 0); }
        let all = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        let sum = all.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 3 == 1).fold((0, 0), |a, r| (a.0 + r.InOctets, a.1 + r.OutOctets));
        FreeMibTable(t.cast());
        sum
    }
}

pub fn own_addresses() -> HashSet<IpAddr> {
    let mut out = HashSet::new();
    unsafe {
        let mut t: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut();
        if GetUnicastIpAddressTable(AF_UNSPEC, &mut t) != 0 || t.is_null() { return out; }
        for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
            match r.Address.si_family {
                AF_INET => { out.insert(v4(r.Address.Ipv4.sin_addr.S_un.S_addr)); }
                AF_INET6 => { out.insert(v6(r.Address.Ipv6.sin6_addr.u.Byte)); }
                _ => {}
            }
        }
        FreeMibTable(t.cast());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sees_its_own_connection() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let c = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (me, there) = (c.local_addr().unwrap(), l.local_addr().unwrap());
        let all = sockets();
        assert!(all.iter().any(|s| s.pid == std::process::id() && s.local == (me.ip(), me.port()) && s.remote == Some((there.ip(), there.port())) && s.state == "Connected"));
        assert!(all.iter().any(|s| s.pid == std::process::id() && s.local.1 == there.port() && s.remote.is_none() && s.state == "Listening"));
        assert!(own_addresses().contains(&"127.0.0.1".parse().unwrap()));
    }
}
