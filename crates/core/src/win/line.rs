// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What a line is like beside its speed: how long a small packet is on its way, how many get lost, and how long the
//! steps before a page take. No administrator rights are needed.
use super::wide;
use crate::Res;
use std::{net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream}, time::{Duration, Instant}};
use windows_sys::Win32::NetworkManagement::{Dns::*, IpHelper::*};

/// Asks the name server for an address, past what Windows remembers. The address, and how many milliseconds it took.
pub fn lookup(host: &str) -> Res<(Ipv4Addr, f64)> {
    if let Ok(a) = host.parse() { return Ok((a, 0.0)); }
    unsafe {
        let mut l: *mut DNS_RECORDA = std::ptr::null_mut(); let from = Instant::now();
        let r = DnsQuery_W(wide(host).as_ptr(), DNS_TYPE_A, DNS_QUERY_BYPASS_CACHE, std::ptr::null_mut(), &mut l, std::ptr::null_mut()); let took = from.elapsed().as_secs_f64() * 1000.0;
        if r != 0 { return Err(format!("{host} has no address.").into()); }
        let (mut at, mut found) = (l, None); while !at.is_null() && found.is_none() { if (*at).wType == DNS_TYPE_A { found = Some(Ipv4Addr::from((*at).Data.A.IpAddress.to_ne_bytes())); } at = (*at).pNext; }
        DnsFree(l.cast(), DnsFreeRecordList); found.map(|a| (a, took)).ok_or_else(|| format!("{host} has no address.").into())
    }
}
/// How long a connection takes to open.
pub fn connect(to: Ipv4Addr, port: u16) -> Res<f64> { let from = Instant::now(); TcpStream::connect_timeout(&SocketAddr::V4(SocketAddrV4::new(to, port)), Duration::from_secs(3))?; Ok(from.elapsed().as_secs_f64() * 1000.0) }
/// Sends so many pings, one after another. What came back in milliseconds, and how many were sent.
pub fn pings(to: Ipv4Addr, times: usize, gap: Duration, on: impl Fn() -> bool) -> (Vec<f64>, usize) {
    let (mut l, mut sent) = (vec![], 0);
    unsafe {
        let h = IcmpCreateFile(); if h == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE { return (l, 0); }
        let what = [0x50u8; 32]; let mut back = [0u64; 32];
        for _ in 0..times {
            // One that does not answer any of the first six does not answer pings at all.
            if !on() || sent >= 6 && l.is_empty() { break; } sent += 1; let from = Instant::now();
            let n = IcmpSendEcho(h, u32::from_ne_bytes(to.octets()), what.as_ptr().cast(), what.len() as u16, std::ptr::null(), back.as_mut_ptr().cast(), size_of_val(&back) as u32, 1000);
            if n > 0 && (*back.as_ptr().cast::<ICMP_ECHO_REPLY>()).Status == IP_SUCCESS { l.push(from.elapsed().as_secs_f64() * 1000.0); }
            std::thread::sleep(gap);
        }
        IcmpCloseHandle(h);
    }
    (l, sent)
}

#[test]
fn pings_this_computer() {
    let me = Ipv4Addr::LOCALHOST; let (l, sent) = pings(me, 5, Duration::ZERO, || true); assert_eq!((l.len(), sent), (5, 5)); assert!(l.iter().all(|t| *t < 500.0));
    assert_eq!(pings(me, 5, Duration::ZERO, || false), (vec![], 0)); assert_eq!(lookup("127.0.0.1").unwrap().0, me);
    let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); assert!(connect(me, s.local_addr().unwrap().port()).unwrap() < 1000.0);
}
