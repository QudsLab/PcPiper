// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Which program holds which connection. macOS tells it for the programs of the same person.
use super::net::{plain, Socket};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const LISTFDS: i32 = 1; const SOCKETINFO: i32 = 3; const KIND_SOCKET: u32 = 2;
#[repr(C)] #[derive(Clone, Copy)] struct Fd { fd: i32, kind: u32 }
extern "C" { fn proc_pidfdinfo(pid: i32, fd: i32, flavor: i32, buffer: *mut libc::c_void, size: i32) -> i32; }
fn state(n: i32) -> &'static str { match n { 1 => "Listening", 2 | 3 => "Connecting", 4 => "Connected", 5..=8 | 10 => "Closing", 9 => "Closed", _ => "" } }

/// socket_fdinfo, as macOS writes it: proc_fileinfo (24), socket_info (vinfo_stat 136, then numbers), the part of the protocol.
fn one(pid: u32, b: &[u8]) -> Option<Socket> {
    let i4 = |at: usize| Some(i32::from_ne_bytes(b.get(at..at + 4)?.try_into().ok()?));
    // From the start of socket_info: soi_so 136, soi_pcb 144, type 152, protocol 156, family 160, ..., soi_kind 232, soi_proto 240.
    const S: usize = 24; let (protocol, family, kind) = (i4(S + 156)?, i4(S + 160)?, i4(S + 232)?); if !matches!(kind, 1 | 2) { return None; }
    let p = S + 240; // in_sockinfo: foreign port, local port, ..., vflag at 24, foreign address at 32, local address at 48
    let port = |at: usize| i4(at).map(|v| u16::from_be(v as u16)); let four = b.get(p + 24)? & 1 != 0;
    let ip = |at: usize| -> Option<IpAddr> { let a: [u8; 16] = b.get(at..at + 16)?.try_into().ok()?; Some(if four { Ipv4Addr::new(a[12], a[13], a[14], a[15]).into() } else { let mut a = a; if a[0] == 0xfe && a[1] & 0xc0 == 0x80 { a[2] = 0; a[3] = 0; } plain(Ipv6Addr::from(a).into()) }) };
    if family != libc::AF_INET && family != libc::AF_INET6 { return None; }
    let (there, local) = ((ip(p + 32)?, port(p)?), (ip(p + 48)?, port(p + 4)?)); let udp = protocol == libc::IPPROTO_UDP; if !udp && protocol != libc::IPPROTO_TCP { return None; }
    let remote = (there.1 != 0).then_some(there); let state = if udp { if remote.is_some() { "Connected" } else { "Listening" } } else { state(i4(p + 80)?) };
    (local.1 != 0).then_some(Socket { pid, udp, local, remote, state })
}
pub fn sockets() -> Vec<Socket> {
    let mut out = vec![]; let mut b = vec![0u8; 1024];
    for pid in super::process::pids() {
        let n = unsafe { libc::proc_pidinfo(pid as i32, LISTFDS, 0, std::ptr::null_mut(), 0) }; if n <= 0 { continue; }
        let mut l = vec![Fd { fd: 0, kind: 0 }; n as usize / size_of::<Fd>() + 16]; let n = unsafe { libc::proc_pidinfo(pid as i32, LISTFDS, 0, l.as_mut_ptr().cast(), (l.len() * size_of::<Fd>()) as i32) }; if n <= 0 { continue; }
        for f in &l[..n as usize / size_of::<Fd>()] { if f.kind == KIND_SOCKET { let n = unsafe { proc_pidfdinfo(pid as i32, f.fd, SOCKETINFO, b.as_mut_ptr().cast(), b.len() as i32) }; if n > 0 { out.extend(one(pid, &b[..n as usize])); } } }
    }
    out
}
