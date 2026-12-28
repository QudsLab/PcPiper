// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What a line is like beside its speed: how long a small packet is on its way, how many get lost, and how long the
//! steps before a page take.
use crate::Res;
use std::{io, net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, ToSocketAddrs}, time::{Duration, Instant}};

/// Asks for an address. The address, and how many milliseconds it took.
pub fn lookup(host: &str) -> Res<(Ipv4Addr, f64)> {
    if let Ok(a) = host.parse() { return Ok((a, 0.0)); }
    let from = Instant::now(); let l = (host, 443).to_socket_addrs(); let took = from.elapsed().as_secs_f64() * 1000.0;
    l.ok().and_then(|mut l| l.find_map(|a| match a { SocketAddr::V4(a) => Some((*a.ip(), took)), _ => None })).ok_or_else(|| format!("{host} has no address.").into())
}
pub fn connect(to: Ipv4Addr, port: u16) -> Res<f64> { let from = Instant::now(); TcpStream::connect_timeout(&SocketAddr::V4(SocketAddrV4::new(to, port)), Duration::from_secs(3))?; Ok(from.elapsed().as_secs_f64() * 1000.0) }

struct Door(i32);
impl Drop for Door { fn drop(&mut self) { unsafe { libc::close(self.0); } } }
fn sum(b: &[u8]) -> u16 { let mut s: u32 = b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]) as u32).sum(); while s > 0xffff { s = (s & 0xffff) + (s >> 16); } !(s as u16) }
/// Sends so many pings, one after another. What came back in milliseconds, and how many were sent.
pub fn pings(to: Ipv4Addr, times: usize, gap: Duration, on: impl Fn() -> bool) -> (Vec<f64>, usize) {
    let (mut l, mut sent) = (vec![], 0);
    // Both systems let everybody send pings, but only pings, over this kind of socket.
    let d = Door(unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_ICMP) }); if d.0 < 0 { return (l, 0); }
    let mut a: libc::sockaddr_in = unsafe { std::mem::zeroed() }; a.sin_family = libc::AF_INET as _; a.sin_addr.s_addr = u32::from_ne_bytes(to.octets());
    let wait = libc::timeval { tv_sec: 0, tv_usec: 100_000 }; unsafe { libc::setsockopt(d.0, libc::SOL_SOCKET, libc::SO_RCVTIMEO, (&wait as *const libc::timeval).cast(), size_of::<libc::timeval>() as _); }
    for n in 0..times {
        // One that does not answer any of the first six does not answer pings at all.
        if !on() || sent >= 6 && l.is_empty() { break; }
        let mut q = [0x50u8; 40]; q[..8].copy_from_slice(&[8, 0, 0, 0, 0x50, 0x43, (n >> 8) as u8, n as u8]); let s = sum(&q); q[2..4].copy_from_slice(&s.to_be_bytes());
        let from = Instant::now(); sent += 1;
        if unsafe { libc::sendto(d.0, q.as_ptr().cast(), q.len(), 0, (&a as *const libc::sockaddr_in).cast(), size_of::<libc::sockaddr_in>() as _) } == q.len() as isize {
            while from.elapsed() < Duration::from_secs(1) {
                let mut b = [0u8; 256]; let got = unsafe { libc::recv(d.0, b.as_mut_ptr().cast(), b.len(), 0) };
                if got <= 0 { let k = io::Error::last_os_error().kind(); if got < 0 && !matches!(k, io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted) { break; } continue; }
                // macOS gives the head of the packet too.
                let b = &b[..got as usize]; let b = if b[0] >> 4 == 4 { &b[((b[0] & 15) as usize * 4).min(b.len())..] } else { b };
                if b.len() >= 8 && b[0] == 0 && b[6..8] == q[6..8] { l.push(from.elapsed().as_secs_f64() * 1000.0); break; }
            }
        }
        std::thread::sleep(gap);
    }
    (l, sent)
}

#[test]
fn pings_this_computer() {
    let me = Ipv4Addr::LOCALHOST; let (l, sent) = pings(me, 5, Duration::ZERO, || true); println!("{l:?} {sent}"); assert!(sent == 0 || l.len() == 5); assert!(l.iter().all(|t| *t < 500.0));
    assert_eq!(pings(me, 5, Duration::ZERO, || false), (vec![], 0)); assert_eq!(lookup("127.0.0.1").unwrap().0, me);
    let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); assert!(connect(me, s.local_addr().unwrap().port()).unwrap() < 1000.0);
}
