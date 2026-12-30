// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Shows the packets themselves, for as long as somebody watches. Windows hands them to administrators
//! over a raw socket; no driver is needed. Only the beginning of each packet is kept in memory; `record` writes
//! them to the disk when the person wants that. What is encrypted stays encrypted.
use super::{lan, net, quic};
use crate::{model::{packets::top, Packet}, moment, record::Recorder, Res};
use std::{collections::{HashMap, VecDeque}, net::{IpAddr, Ipv4Addr, Ipv6Addr}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex, MutexGuard}, time::{Duration, Instant}};
#[cfg(windows)]
use windows_sys::Win32::Networking::WinSock::*;

const KEEP: usize = 6000;
/// This much of what a packet carries is kept.
const BEGINNING: usize = 192;

#[derive(Default)]
struct Heard { list: VecDeque<Packet>, next: u64 }
/// Where packets are written to, and what went wrong with it.
pub type Tape = Arc<Mutex<(Option<Recorder>, String)>>;
pub struct Sniff { heard: Arc<Mutex<Heard>>, pub tape: Tape, stop: Arc<AtomicBool> }
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl Sniff {
    pub fn start() -> Res<Sniff> {
        let s = Sniff { heard: Arc::new(Mutex::new(Heard { next: 1, ..Default::default() })), tape: Arc::default(), stop: Arc::default() };
        let four: Vec<Ipv4Addr> = lan::ours().iter().map(|o| o.0).filter(|a| !a.is_loopback() && !a.is_unspecified()).collect(); let six = lan::ours6();
        let mine: Vec<IpAddr> = four.iter().map(|a| IpAddr::from(*a)).chain(six.iter().map(|a| IpAddr::from(a.0))).collect();
        // One for each card hears all of its addresses of IPv6. Which one it is called by does not matter.
        let mut cards: Vec<(IpAddr, u32)> = four.iter().map(|a| ((*a).into(), 0)).collect(); for (a, card) in six { if !cards.iter().any(|c| c.1 == card) { cards.push((a.into(), card)); } }
        let mut why = "This computer has no address now.".to_string();
        let mut any = false;
        // Where one socket hears all cards, one is enough.
        #[cfg(unix)]
        cards.truncate(1);
        for (a, card) in cards {
            match open(a, card) { Ok(h) => { any = true; let (heard, tape, stop, mine) = (s.heard.clone(), s.tape.clone(), s.stop.clone(), mine.clone()); std::thread::Builder::new().name("packets".into()).spawn(move || listen(h, a.is_ipv6(), &mine, &heard, &tape, &stop))?; } Err(e) => why = e }
        }
        if any { Ok(s) } else { Err(why.into()) }
    }
    /// What came after number `after`, the newest at most.
    pub fn since(&self, after: u64, most: usize, wanted: impl Fn(&Packet) -> bool) -> Vec<Packet> {
        let h = lock(&self.heard);
        let mut l: Vec<Packet> = h.list.iter().rev().take_while(|p| p.n > after).filter(|p| wanted(p)).take(most).cloned().collect();
        l.reverse();
        l
    }
}
impl Drop for Sniff { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

#[cfg(windows)]
struct Raw(SOCKET);
#[cfg(windows)]
impl Drop for Raw { fn drop(&mut self) { unsafe { closesocket(self.0); } } }
#[cfg(windows)]
fn open(at: IpAddr, card: u32) -> Result<Raw, String> {
    let bad = || { let e = std::io::Error::last_os_error(); if e.raw_os_error() == Some(WSAEACCES) { "Windows only shows packets to an administrator.".to_string() } else { e.to_string() } };
    let _ = std::net::UdpSocket::bind("127.0.0.1:0"); // starts the sockets of Windows in this process
    unsafe {
        let h = socket(if at.is_ipv6() { AF_INET6 } else { AF_INET } as i32, SOCK_RAW, if at.is_ipv6() { IPPROTO_IPV6 } else { IPPROTO_IP });
        if h == INVALID_SOCKET { return Err(bad()); }
        let r = Raw(h);
        let ok = match at {
            IpAddr::V4(at) => { let a = SOCKADDR_IN { sin_family: AF_INET, sin_port: 0, sin_addr: IN_ADDR { S_un: IN_ADDR_0 { S_addr: u32::from_ne_bytes(at.octets()) } }, sin_zero: [0; 8] }; bind(h, (&a as *const SOCKADDR_IN).cast(), size_of::<SOCKADDR_IN>() as i32) }
            IpAddr::V6(at) => { let mut a: SOCKADDR_IN6 = std::mem::zeroed(); a.sin6_family = AF_INET6; a.sin6_addr.u.Byte = at.octets(); if at.is_unicast_link_local() { a.Anonymous.sin6_scope_id = card; } let yes = 1u32; setsockopt(h, IPPROTO_IPV6, IPV6_PKTINFO, (&yes as *const u32).cast(), 4); bind(h, (&a as *const SOCKADDR_IN6).cast(), size_of::<SOCKADDR_IN6>() as i32) }
        };
        if ok != 0 { return Err(bad()); }
        // Only what is meant for this computer, not what others in the network say.
        let (how, mut n) = (RCVALL_IPLEVEL as u32, 0u32);
        if WSAIoctl(h, SIO_RCVALL, (&how as *const u32).cast(), 4, std::ptr::null_mut(), 0, &mut n, std::ptr::null_mut(), None) != 0 { return Err(bad()); }
        let (wait, room) = (300u32, 4 * 1024 * 1024u32);
        setsockopt(h, SOL_SOCKET, SO_RCVTIMEO, (&wait as *const u32).cast(), 4);
        setsockopt(h, SOL_SOCKET, SO_RCVBUF, (&room as *const u32).cast(), 4);
        Ok(r)
    }
}

/// The next packet. 0 or less: there was none for a moment.
#[cfg(windows)]
fn hear(h: &Raw, six: bool, b: &mut [u8]) -> i32 {
    let n = if six { take6(h, b) } else { unsafe { recv(h.0, b.as_mut_ptr(), b.len() as i32, 0) } };
    if n < 0 && unsafe { WSAGetLastError() } != WSAETIMEDOUT { std::thread::sleep(Duration::from_millis(200)); } n
}
/// Linux hands out the packets of all cards over one socket, to those who have the right to it.
#[cfg(unix)]
pub(super) struct Raw(i32);
#[cfg(unix)]
impl Drop for Raw { fn drop(&mut self) { unsafe { libc::close(self.0); } } }
#[cfg(target_os = "linux")]
pub(super) fn door() -> Result<Raw, String> {
    unsafe {
        let h = libc::socket(libc::AF_PACKET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, (libc::ETH_P_ALL as u16).to_be() as i32); if h < 0 { return Err("Linux shows packets only after this command, once: sudo setcap cap_net_raw+ep /usr/bin/pcpiper. Then open PcPiper again.".into()); } let r = Raw(h);
        let wait = libc::timeval { tv_sec: 0, tv_usec: 300_000 }; libc::setsockopt(h, libc::SOL_SOCKET, libc::SO_RCVTIMEO, (&wait as *const libc::timeval).cast(), size_of::<libc::timeval>() as _); let room = 4 * 1024 * 1024i32; libc::setsockopt(h, libc::SOL_SOCKET, libc::SO_RCVBUF, (&room as *const i32).cast(), 4); Ok(r)
    }
}
#[cfg(target_os = "macos")]
pub(super) fn door() -> Result<Raw, String> { Err("PcPiper can not show packets on macOS yet.".into()) }
#[cfg(unix)]
fn open(_: IpAddr, _: u32) -> Result<Raw, String> { door() }
#[cfg(unix)]
pub(super) fn hear(h: &Raw, _: bool, b: &mut [u8]) -> i32 { unsafe { libc::recv(h.0, b.as_mut_ptr().cast(), b.len(), 0) as i32 } }

fn listen(h: Raw, six: bool, mine: &[IpAddr], heard: &Mutex<Heard>, tape: &Tape, stop: &AtomicBool) {
    let mut b = vec![0u8; 65536];
    let (mut who, mut asked): (HashMap<(bool, u16), u32>, Option<Instant>) = (HashMap::new(), None);
    while !stop.load(Relaxed) {
        let n = hear(&h, six, &mut b);
        if n <= 0 { continue; }
        let n_all = n as usize;
        let Some(p) = parse(&b[..n_all]) else { continue };
        let out = mine.contains(&p.from.0);
        let (local, there) = if out { (p.from.1, p.to) } else { (p.to.1, p.from) };
        if mine.contains(&there.0) { continue; }
        // Asked again for a port nobody had, but not for each packet.
        let old = asked.map_or(Duration::MAX, |t| t.elapsed());
        if old > Duration::from_secs(2) || (local != 0 && old > Duration::from_millis(150) && !who.contains_key(&(p.udp, local))) {
            who = net::sockets().into_iter().filter(|s| s.pid != 0).map(|s| ((s.udp, s.local.1), s.pid)).collect();
            asked = Some(Instant::now());
        }
        let mut h = lock(heard);
        let n = h.next;
        h.next += 1;
        if h.list.len() >= KEEP { h.list.pop_front(); }
        let one = Packet { n, ts: moment(), pid: who.get(&(p.udp, local)).copied().unwrap_or(0), out, udp: p.udp, local, ip: there.0.to_string(), port: there.1, size: p.size, says: says(&p), data: p.data[..p.data.len().min(BEGINNING)].to_vec(), head: p.head.to_vec(), ..Default::default() };
        h.list.push_back(one.clone());
        drop(h);
        let mut t = lock(tape);
        if let Some(r) = &mut t.0 { if let Err(e) = r.put(&one, &b[..n_all]) { (t.0, t.1) = (None, format!("The packets could not be written: {e}")); } }
    }
}

#[cfg(windows)]
/// Windows gives packets of IPv6 without their head and tells the addresses beside them, so the head is written anew.
/// The bytes after it are the real ones. Where a head is there already, it stays.
fn take6(h: &Raw, b: &mut [u8]) -> i32 {
    type Receive = unsafe extern "system" fn(SOCKET, *mut WSAMSG, *mut u32, *mut core::ffi::c_void, *const core::ffi::c_void) -> i32;
    static HOW: std::sync::OnceLock<Option<Receive>> = std::sync::OnceLock::new();
    let how = HOW.get_or_init(|| unsafe { let (id, mut f, mut n) = (WSAID_WSARECVMSG, None::<Receive>, 0u32); (WSAIoctl(h.0, SIO_GET_EXTENSION_FUNCTION_POINTER, (&id as *const windows_sys::core::GUID).cast(), 16, (&mut f as *mut Option<Receive>).cast(), size_of::<Option<Receive>>() as u32, &mut n, std::ptr::null_mut(), None) == 0).then_some(f).flatten() });
    let Some(how) = how else { std::thread::sleep(Duration::from_secs(1)); return 0 };
    unsafe {
        let mut from: SOCKADDR_IN6 = std::mem::zeroed(); let mut beside = [0u64; 32]; let mut part = WSABUF { len: b.len() as u32 - 40, buf: b.as_mut_ptr().add(40) }; let mut m: WSAMSG = std::mem::zeroed(); (m.name, m.namelen, m.lpBuffers, m.dwBufferCount) = ((&mut from as *mut SOCKADDR_IN6).cast(), size_of::<SOCKADDR_IN6>() as i32, &mut part, 1); m.Control = WSABUF { len: size_of_val(&beside) as u32, buf: beside.as_mut_ptr().cast() };
        let mut n = 0u32; if how(h.0, &mut m, &mut n, std::ptr::null_mut(), std::ptr::null()) != 0 { return -1; } let n = n as usize;
        let mut to = [0u8; 16]; let (all, head) = (std::slice::from_raw_parts(beside.as_ptr().cast::<u8>(), (m.Control.len as usize).min(size_of_val(&beside))), size_of::<CMSGHDR>()); let mut at = 0;
        while at + head <= all.len() { let c = &*(all.as_ptr().add(at) as *const CMSGHDR); if c.cmsg_len < head { break; } if c.cmsg_level == IPPROTO_IPV6 && c.cmsg_type == IPV6_PKTINFO { if let Some(a) = all.get(at + head..at + head + 16) { to.copy_from_slice(a); } } at += c.cmsg_len.div_ceil(8) * 8; }
        dress(b, n, from.sin6_addr.u.Byte, to) as i32
    }
}
#[cfg(any(windows, test))]
/// `n` bytes stand in `b` from the 40th on. Gives back how long the packet is with its head.
fn dress(b: &mut [u8], n: usize, from: [u8; 16], to: [u8; 16]) -> usize {
    let d = &b[40..40 + n]; if n >= 40 && d[0] >> 4 == 6 && u16::from_be_bytes([d[4], d[5]]) as usize + 40 == n { b.copy_within(40..40 + n, 0); return n; }
    let mut h = [0u8; 40]; h[0] = 0x60; h[4..6].copy_from_slice(&(n as u16).to_be_bytes()); h[6] = sort(d); h[7] = 64; h[8..24].copy_from_slice(&from); h[24..].copy_from_slice(&to); b[..40].copy_from_slice(&h); n + 40
}
#[cfg(any(windows, test))]
/// Which of the three it is does not stand beside it. UDP tells its own length, and the notes begin with one of a few numbers.
fn sort(d: &[u8]) -> u8 {
    let two = |i: usize| d.get(i..i + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize); if d.len() >= 8 && two(4) == d.len() { return 17; }
    let long = d.get(12).map_or(0, |b| (b >> 4) as usize * 4); if d.len() >= 20 && (20..=60).contains(&long) && long <= d.len() && d[12] & 15 == 0 && two(0) != 0 && two(2) != 0 && !(d[1] == 0 && (128..=143).contains(&d[0]) && d[13] & 0x3f == 0) { return 6; }
    if d.len() >= 4 && matches!(d[0], 1..=4 | 128..=143) { 58 } else { 59 }
}

pub(super) struct Parsed<'a> { pub udp: bool, /** Notes of IPv6 have other numbers. */ six: bool, pub from: (IpAddr, u16), pub to: (IpAddr, u16), flags: u8, pub size: u32, pub data: &'a [u8], head: &'a [u8] }
pub(super) fn parse(b: &[u8]) -> Option<Parsed<'_>> {
    let two = |b: &[u8], i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]));
    let (head, kind) = top(b)?; let six = b[0] >> 4 == 6;
    // `long`: what it says itself. A file may hold only the beginning of each packet.
    let long = if six { two(b, 4)? as u32 + 40 } else { two(b, 2)? as u32 }; let whole = (long as usize).min(b.len()); if whole < head + 8 { return None; }
    let (from, to): (IpAddr, IpAddr) = if six { let ip = |i: usize| Ipv6Addr::from(<[u8; 16]>::try_from(&b[i..i + 16]).unwrap()).into(); (ip(8), ip(24)) } else { let ip = |i: usize| Ipv4Addr::new(b[i], b[i + 1], b[i + 2], b[i + 3]).into(); (ip(12), ip(16)) };
    let t = &b[head..whole];
    // Pings and what routers say: no ports, so both are 0.
    if kind == if six { 58 } else { 1 } { return Some(Parsed { udp: false, six, from: (from, 0), to: (to, 0), flags: t[1], size: long, data: t, head: &b[..head] }); }
    let (udp, up, flags) = match kind { 17 => (true, 8, 0), 6 => (false, (t.get(12)? >> 4) as usize * 4, *t.get(13)?), _ => return None };
    if up < 8 { return None; }
    Some(Parsed { udp, six, from: (from, two(t, 0)?), to: (to, two(t, 2)?), flags, size: long, data: t.get(up..)?, head: b.get(..head + up)? })
}

/// A packet from the disk: in words, its heads, and what it carries.
pub fn read(b: &[u8]) -> Option<(String, Vec<u8>, Vec<u8>)> { let p = parse(b)?; Some((says(&p), p.head.to_vec(), p.data.to_vec())) }
/// A packet out of a file of another program. Without a word about the direction the private address, or the higher port, is this side.
pub fn foreign(b: &[u8], ts: f64) -> Option<Packet> {
    let p = parse(b)?; let own = |a: IpAddr| match a { IpAddr::V4(a) => a.is_private() || a.is_loopback(), IpAddr::V6(a) => a.is_unique_local() || a.is_unicast_link_local() || a.is_loopback() }; let out = match (own(p.from.0), own(p.to.0)) { (true, false) => true, (false, true) => false, _ => p.from.1 >= p.to.1 }; let (local, there) = if out { (p.from.1, p.to) } else { (p.to.1, p.from) };
    Some(Packet { ts, out, udp: p.udp, local, ip: there.0.to_string(), port: there.1, size: p.size, says: says(&p), data: p.data[..p.data.len().min(BEGINNING)].to_vec(), head: p.head.to_vec(), ..Default::default() })
}
/// One packet in words.
fn says(p: &Parsed) -> String {
    let d = p.data;
    if !p.udp && p.six && p.from.1 == 0 && p.to.1 == 0 { return match (d.first(), p.flags) { (Some(128), _) => "Asks whether it is there (ping)", (Some(129), _) => "Is there (answer to a ping)", (Some(1), 4) => "Nobody listens on this port", (Some(1), _) => "Can not be reached", (Some(2), _) => "The packet is too large for the way", (Some(3), _) => "Took too many steps on the way", (Some(133), _) => "Looks for the router", (Some(134), _) => "The router says that it is here", (Some(135), _) => "Asks who has an address", (Some(136), _) => "Says which address it has", (Some(137), _) => "Names a better way", (Some(130..=132 | 143), _) => "Says which groups it listens to", _ => "A note about the network" }.into(); }
    if !p.udp && p.from.1 == 0 && p.to.1 == 0 { return match (d.first(), p.flags) { (Some(8), _) => "Asks whether it is there (ping)", (Some(0), _) => "Is there (answer to a ping)", (Some(3), 1) => "This computer can not be reached", (Some(3), 3) => "Nobody listens on this port", (Some(3), 4) => "The packet is too large for the way", (Some(3), _) => "Can not be reached", (Some(11), _) => "Took too many steps on the way", (Some(5), _) => "Names a better way", _ => "A note about the network" }.into(); }
    let port = |n: u16| p.from.1 == n || p.to.1 == n;
    if !p.udp {
        let is = |f: u8| p.flags & f != 0;
        if is(4) { return "Breaks the connection off".into(); }
        if is(2) { return if is(16) { "Accepts the connection" } else { "Opens a connection" }.into(); }
        if d.is_empty() { return if is(1) { "Ends the connection" } else { "Confirms what arrived" }.into(); }
    }
    if p.udp && port(5353) { return near(d).unwrap_or("Talks to devices in the local network (mDNS)".into()); }
    if p.udp && (port(67) || port(68)) { if let Some(s) = dhcp(d) { return s; } }
    if p.udp && (port(546) || port(547)) { return match d.first() { Some(1 | 3 | 5 | 6 | 11) => "Asks for an address (DHCP)", Some(2 | 7) => "Gives an address (DHCP)", _ => "Talks about addresses (DHCP)" }.into(); }
    if p.udp && port(1900) { if d.starts_with(b"M-SEARCH") { return "Looks for devices in the local network (SSDP)".into(); } if d.starts_with(b"NOTIFY") { return "A device says that it is here (SSDP)".into(); } }
    if p.udp && port(137) { if let Some(n) = old_name(d) { return if d[2] & 0x80 == 0 { format!("Looks for the computer {n} (NetBIOS)") } else { format!("Answers for the computer {n} (NetBIOS)") }; } }
    if !p.udp && (port(445) || port(139)) { if let Some(s) = smb(d) { return s; } }
    if !p.udp && d.starts_with(b"SSH-") { let l: String = d.iter().skip(4).take_while(|c| (32..127).contains(*c)).take(60).map(|c| *c as char).collect(); return format!("Says hello as SSH {l}"); }
    if d.starts_with(b"PRI * HTTP/2.0") { return "Begins with HTTP/2, not encrypted".into(); }
    if port(53) || port(5355) { if let Some(s) = dns(if p.udp { d } else { d.get(2..).unwrap_or(&[]) }) { return s; } }
    if let Some((n, second)) = server_name(d) { return format!("Says hello to {n}, encrypted from here on{}", if second && !p.udp { " (HTTP/2)" } else { "" }); }
    if let Some(s) = http(d) { return s; }
    if !p.udp && d.len() > 5 && (20..=23).contains(&d[0]) && d[1] == 3 { return if d[0] == 23 { "Encrypted content" } else { "Agrees on the encryption" }.into(); }
    if p.udp && port(443) {
        if let Some((n, _)) = quic::hello(d).and_then(|h| server_name(&h)) { return format!("Says hello to {n}, encrypted from here on (QUIC)"); }
        return match quic::long(d) { Some((0, _)) => "Names the versions it knows (QUIC)".into(), Some((_, 0)) => "Opens a connection (QUIC)".into(), Some((_, 1)) => "Sends at once, encrypted (QUIC)".into(), Some((_, 2)) => "Agrees on the encryption (QUIC)".into(), Some(_) => "Asks to try again (QUIC)".into(), None => "Encrypted content (QUIC)".into() };
    }
    if p.udp && port(123) { return match d.first().map(|b| b & 7) { Some(4 | 5) => "Tells the time", _ => "Asks for the time" }.into(); }
    if d.is_empty() { "Nothing inside".into() } else { "Content".into() }
}
/// The first line of a request or an answer without encryption.
fn http(d: &[u8]) -> Option<String> {
    if !["GET ", "POST ", "PUT ", "HEAD ", "DELETE ", "OPTIONS ", "PATCH ", "CONNECT ", "HTTP/1."].iter().any(|m| d.starts_with(m.as_bytes())) { return None; }
    let t = String::from_utf8_lossy(&d[..d.len().min(2000)]).into_owned();
    let first: String = t.lines().next()?.chars().take(160).collect();
    let host = t.lines().skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("host")).map(|(_, v)| v.trim().to_string()));
    Some(match host { Some(h) => format!("{} at {h}, not encrypted", first.trim_end_matches(" HTTP/1.1")), None => format!("{first}, not encrypted") })
}
/// The name in the first message of an encrypted connection, and whether HTTP/2 is offered.
fn server_name(d: &[u8]) -> Option<(String, bool)> {
    let two = |i: usize| Some(u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]) as usize);
    if *d.first()? != 22 || *d.get(5)? != 1 { return None; }
    let mut i = 43; // record 5, message 4, version 2, random 32
    i += 1 + *d.get(i)? as usize;
    i += 2 + two(i)?;
    i += 1 + *d.get(i)? as usize;
    let end = i + 2 + two(i)?;
    i += 2;
    let (mut name, mut second) = (None, false);
    // Only the beginning may be there. What was found until then counts.
    while i + 4 <= end {
        let (Some(kind), Some(len)) = (two(i), two(i + 2)) else { break };
        if kind == 16 { second = d.get(i + 6..(i + 4 + len).min(d.len())).is_some_and(|l| l.windows(3).any(|w| w == b"\x02h2")); }
        if kind == 0 { let n = two(i + 7)?; let s = std::str::from_utf8(d.get(i + 9..i + 9 + n)?).ok()?; if !s.chars().all(|c| c.is_ascii_graphic()) { return None; } name = Some(s.to_string()); }
        i += 4 + len;
    }
    name.map(|n| (n, second))
}
/// Who gets which address in the own network.
fn dhcp(d: &[u8]) -> Option<String> {
    if d.get(236..240)? != [99, 130, 83, 99] { return None; } let ip = |b: &[u8]| Ipv4Addr::new(b[0], b[1], b[2], b[3]); let (mut kind, mut want, mut i) = (0, None, 240);
    while let Some(k) = d.get(i).filter(|k| **k != 255) { if *k == 0 { i += 1; continue; } let n = *d.get(i + 1)? as usize; let v = d.get(i + 2..i + 2 + n)?; match (*k, n) { (53, 1) => kind = v[0], (50, 4) => want = Some(ip(v)), _ => {} } i += 2 + n; }
    let given = ip(&d[16..20]); let old = ip(&d[12..16]);
    Some(match kind { 1 => "Looks for somebody who gives addresses (DHCP)".into(), 2 => format!("Offers the address {given} (DHCP)"), 3 => format!("Asks for the address {} (DHCP)", want.unwrap_or(old)), 4 => "Does not take the address (DHCP)".into(), 5 if given.is_unspecified() => "Tells about the network (DHCP)".into(), 5 => format!("Gives the address {given} (DHCP)"), 6 => "Refuses the address (DHCP)".into(), 7 => "Gives its address back (DHCP)".into(), 8 => "Asks about the network (DHCP)".into(), _ => return None })
}
/// Names from the time before DNS: two letters for each letter.
fn old_name(d: &[u8]) -> Option<String> { if *d.get(12)? != 32 { return None; } let n: Vec<u8> = d.get(13..45)?.chunks(2).map(|p| p[0].wrapping_sub(65) << 4 | p[1].wrapping_sub(65) & 15).collect(); let s: String = n[..15].iter().map(|c| *c as char).collect(); let s = s.trim(); (!s.is_empty() && s.chars().all(|c| c.is_ascii_graphic())).then(|| s.into()) }
/// What is done with shared files.
fn smb(d: &[u8]) -> Option<String> {
    let m = d.get(4..8)?; if &m[1..] != b"SMB" { return None; } if m[0] == 0xfd { return Some("Encrypted content of file sharing (SMB 3)".into()); } if m[0] == 0xff { return Some("File sharing of the old kind, which is not safe (SMB 1)".into()); } if m[0] != 0xfe { return None; }
    let (what, answer) = (u16::from_le_bytes([*d.get(16)?, *d.get(17)?]), d.get(20)? & 1 != 0); let s = match what { 0 => "Agrees on the version", 1 => "Signs in", 2 => "Signs out", 3 => "Opens a shared folder", 4 => "Leaves a shared folder", 5 => "Opens a file", 6 => "Closes a file", 7 => "Writes everything down", 8 => "Reads from a file", 9 => "Writes to a file", 10 => "Locks a file", 13 => "Asks whether it is there", 14 => "Lists a folder", 15 => "Waits for changes", 16 => "Asks about a file", 17 => "Changes a file", _ => "Works with files" }; Some(format!("{s}{} (SMB)", if answer { ", answer" } else { "" }))
}
/// Devices of the own network that talk about themselves. Often they answer without having been asked.
fn near(d: &[u8]) -> Option<String> {
    let two = |i: usize| Some(u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]) as usize); let answer = two(2)? & 0x8000 != 0; let (n, _) = name_at(d, 12)?; if n.is_empty() || n.chars().any(char::is_control) { return None; }
    let n = n.strip_suffix(".local").unwrap_or(&n); Some(if answer { format!("Tells about {n} in the local network (mDNS)") } else { format!("Looks for {n} in the local network (mDNS)") })
}
/// A name in a packet, and where it ends. Parts that were there before are only pointed at.
fn name_at(d: &[u8], mut i: usize) -> Option<(String, usize)> {
    let (mut out, mut after, mut jumps) = (vec![], None, 0);
    loop {
        let n = *d.get(i)? as usize;
        if n == 0 { return Some((out.join("."), after.unwrap_or(i + 1))); }
        if n >= 192 { after.get_or_insert(i + 2); jumps += 1; if jumps > 8 { return None; } i = (n & 0x3f) << 8 | *d.get(i + 1)? as usize; continue; }
        if n > 63 || out.len() > 40 { return None; }
        out.push(String::from_utf8_lossy(d.get(i + 1..i + 1 + n)?).into_owned());
        i += n + 1;
    }
}
/// A question for a name, or the answer to it.
fn dns(d: &[u8]) -> Option<String> {
    let two = |i: usize| Some(u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]) as usize);
    let name = |i: usize| name_at(d, i);
    let (flags, answers) = (two(2)?, two(6)?);
    let (q, mut i) = name(12)?;
    if q.is_empty() || !q.chars().all(|c| c.is_ascii_graphic()) { return None; }
    if flags & 0x8000 == 0 { return Some(format!("Asks where {q} is")); }
    i += 4;
    let mut all = vec![];
    for _ in 0..answers.min(12) {
        let (_, j) = name(i)?;
        let (kind, len) = (two(j)?, two(j + 8)?);
        let r = d.get(j + 10..j + 10 + len)?;
        if let (1, Ok(a)) = (kind, <[u8; 4]>::try_from(r)) { all.push(IpAddr::from(a).to_string()); }
        if let (28, Ok(a)) = (kind, <[u8; 16]>::try_from(r)) { all.push(IpAddr::from(a).to_string()); }
        i = j + 10 + len;
    }
    Some(if all.is_empty() { format!("Answer for {q}: no address") } else { format!("{q} is at {}", all.join(", ")) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn packet(udp: bool, flags: u8, ports: (u16, u16), data: &[u8]) -> Vec<u8> {
        let head = if udp { [&ports.0.to_be_bytes()[..], &ports.1.to_be_bytes(), &[0; 4]].concat() } else { [&ports.0.to_be_bytes()[..], &ports.1.to_be_bytes(), &[0; 8], &[0x50, flags], &[0; 6]].concat() };
        let len = (20 + head.len() + data.len()) as u16;
        [&[0x45, 0][..], &len.to_be_bytes(), &[0; 4], &[64, if udp { 17 } else { 6 }, 0, 0], &[192, 168, 0, 5], &[1, 2, 3, 4], &head, data].concat()
    }
    fn words(udp: bool, flags: u8, ports: (u16, u16), data: &[u8]) -> String { let b = packet(udp, flags, ports, data); let p = parse(&b).unwrap(); assert_eq!((p.data, p.from.1, p.to), (data, ports.0, (Ipv4Addr::new(1, 2, 3, 4).into(), ports.1))); says(&p) }
    fn hello(name: &str) -> Vec<u8> {
        let n = name.len() as u16;
        let ext = [&[0, 10, 0, 2, 0, 0][..], &[0, 0], &(n + 5).to_be_bytes(), &(n + 3).to_be_bytes(), &[0], &n.to_be_bytes(), name.as_bytes()].concat();
        let body = [&[3, 3][..], &[9; 32], &[2, 1, 1], &[0, 2, 0x13, 1], &[1, 0], &(ext.len() as u16).to_be_bytes(), &ext].concat();
        [&[22, 3, 1][..], &(body.len() as u16 + 4).to_be_bytes(), &[1, 0], &(body.len() as u16).to_be_bytes(), &body].concat()
    }
    #[test]
    fn reads_packets() {
        assert_eq!(words(false, 2, (5000, 443), b""), "Opens a connection");
        assert_eq!(words(false, 18, (5000, 443), b""), "Accepts the connection");
        assert_eq!(words(false, 24, (5000, 443), &hello("a.example")), "Says hello to a.example, encrypted from here on");
        assert_eq!(words(false, 24, (5000, 443), &[23, 3, 3, 0, 1, 9]), "Encrypted content");
        assert_eq!(words(false, 24, (5000, 80), b"GET /x HTTP/1.1\r\nUser-Agent: y\r\nHost: a.example\r\n\r\n"), "GET /x at a.example, not encrypted");
        assert_eq!(words(true, 0, (5000, 443), &[1, 2]), "Encrypted content (QUIC)");
        let mut b = packet(true, 0, (0, 0), &[]); b[9] = 1; b[20] = 8; let p = foreign(&b, 5.0).unwrap(); assert_eq!((p.says.as_str(), p.port, p.out, p.ip.as_str(), p.head.len(), p.data.len()), ("Asks whether it is there (ping)", 0, true, "1.2.3.4", 20, 8));
        let p = foreign(&packet(false, 2, (5000, 443), b""), 1.0).unwrap(); assert_eq!((p.out, p.local, p.port, whoisthere_model::packets::flags(&p)), (true, 5000, 443, 2));
    }
    /// The same as `packet`, over IPv6: only what comes after the head, as Windows gives it.
    fn six(udp: bool, flags: u8, ports: (u16, u16), data: &[u8]) -> Vec<u8> { let mut b = packet(udp, flags, ports, data).split_off(20); if udp { let n = (b.len() as u16).to_be_bytes(); b[4..6].copy_from_slice(&n); } b }
    #[test]
    fn reads_ipv6() {
        let (a, z): (Ipv6Addr, Ipv6Addr) = ("fd00::5".parse().unwrap(), "2001:db8::9".parse().unwrap()); let dressed = |d: &[u8]| { let mut b = vec![0u8; 2000]; b[40..40 + d.len()].copy_from_slice(d); let n = dress(&mut b, d.len(), a.octets(), z.octets()); b.truncate(n); b };
        let b = dressed(&six(false, 24, (5000, 443), &hello("a.example"))); let p = foreign(&b, 1.0).unwrap(); assert_eq!((p.out, p.udp, p.ip.as_str(), p.port, p.local, p.says.as_str(), whoisthere_model::packets::flags(&p), p.size as usize), (true, false, "2001:db8::9", 443, 5000, "Says hello to a.example, encrypted from here on", 24, b.len()));
        assert_eq!(dressed(&b), b, "a head that is there stays"); let p = foreign(&dressed(&six(true, 0, (5000, 53), b"xy")), 1.0).unwrap(); assert!(p.udp && p.port == 53);
        let note = |k: u8| foreign(&dressed(&[k, 0, 1, 2, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 9, 9, 9, 9, 9, 9, 9]), 1.0).unwrap().says; assert_eq!((note(128).as_str(), note(135).as_str()), ("Asks whether it is there (ping)", "Asks who has an address"));
        // With something between the head and the ports; and a later piece, which has none.
        let mut b = dressed(&[&[17, 0, 1, 4, 0, 0, 0, 0][..], &six(true, 0, (5000, 53), b"xy")].concat()); b[6] = 0; assert_eq!(foreign(&b, 1.0).unwrap().port, 53); b[6] = 44; b[42..44].copy_from_slice(&[0, 0]); assert!(parse(&b).is_some()); b[42..44].copy_from_slice(&[1, 0]); assert!(parse(&b).is_none());
        for n in 0..b.len() { if let Some(p) = parse(&b[..n]) { says(&p); } }
    }
    #[test]
    fn knows_more_languages() {
        let ip = [&[2, 1, 6, 0][..], &[0; 12], &[192, 168, 0, 44], &[0; 216], &[99, 130, 83, 99]].concat(); let d = |k: u8| [&ip[..], &[53, 1, k, 50, 4, 192, 168, 0, 7, 255]].concat();
        assert_eq!((words(true, 0, (68, 67), &d(1)), words(true, 0, (68, 67), &d(3)), words(true, 0, (67, 68), &d(5))), ("Looks for somebody who gives addresses (DHCP)".into(), "Asks for the address 192.168.0.7 (DHCP)".into(), "Gives the address 192.168.0.44 (DHCP)".into()));
        let m = [&[0; 12][..], b"\x0b_googlecast\x04_tcp\x05local\0", &[0, 12, 0, 1]].concat(); assert_eq!(words(true, 0, (5353, 5353), &m), "Looks for _googlecast._tcp in the local network (mDNS)"); let mut a = m.clone(); a[2] = 0x84; assert!(words(true, 0, (5353, 5353), &a).starts_with("Tells about _googlecast"));
        let s = |k: u8, what: u8, back: u8| [&[0, 0, 0, 64, k][..], b"SMB", &[64, 0, 0, 0, 0, 0, 0, 0, what, 0, 0, 0, back, 0, 0, 0]].concat(); assert_eq!((words(false, 24, (5000, 445), &s(0xfe, 8, 0)), words(false, 24, (5000, 445), &s(0xfe, 5, 1)), words(false, 24, (5000, 445), &s(0xfd, 0, 0))), ("Reads from a file (SMB)".into(), "Opens a file, answer (SMB)".into(), "Encrypted content of file sharing (SMB 3)".into()));
        assert_eq!((words(true, 0, (5000, 123), &[0x23; 48]), words(true, 0, (5000, 123), &[0x24; 48])), ("Asks for the time".into(), "Tells the time".into())); assert_eq!(words(false, 24, (5000, 22), b"SSH-2.0-OpenSSH_9.5\r\n"), "Says hello as SSH 2.0-OpenSSH_9.5");
        let n = [&[0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 32][..], &b"OFFICE         \0".iter().flat_map(|c| [65 + (c >> 4), 65 + (c & 15)]).collect::<Vec<_>>(), &[0, 0, 32, 0, 1]].concat(); assert_eq!(words(true, 0, (137, 137), &n), "Looks for the computer OFFICE (NetBIOS)");
        let q = quic::first(&hello("a.example")); assert_eq!(words(true, 0, (5000, 443), &q), "Says hello to a.example, encrypted from here on (QUIC)"); let p = foreign(&packet(true, 0, (5000, 443), &q), 1.0).unwrap(); assert_eq!(whoisthere_model::packets::names(&p), [("1.2.3.4".to_string(), "a.example".to_string())]);
        let mut h = q.clone(); h[0] |= 0x20; assert_eq!(words(true, 0, (5000, 443), &h), "Agrees on the encryption (QUIC)"); for n in 0..q.len() { quic::hello(&q[..n]); } for i in 0..300 { let mut x = q.clone(); x[i] ^= 0xff; quic::hello(&x); }
    }
    /// Only for an administrator: `cargo test -p whoisthere-core hears -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn hears_ipv6() {
        let s = Sniff::start().unwrap(); println!("own addresses: {:?}", lan::ours6()); let u = std::net::UdpSocket::bind("[::]:0").unwrap(); let _ = std::net::TcpStream::connect_timeout(&"[2606:4700:4700::1111]:443".parse().unwrap(), Duration::from_secs(2)); let _ = u.send_to(b"\0\x01\x01\0\0\x01\0\0\0\0\0\0\x07example\x03com\0\0\x1c\0\x01", "[2606:4700:4700::1111]:53"); std::thread::sleep(Duration::from_secs(5));
        let l = s.since(0, 5000, |p| p.ip.contains(':')); for p in l.iter().take(40) { println!("{} {} {} {}:{} {}", if p.out { "out" } else { "in " }, if p.udp { "udp" } else { "tcp" }, p.local, p.ip, p.port, p.says); } println!("{} of IPv6", l.len());
    }
    #[test]
    fn reads_names() {
        let q = [&[0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0][..], b"\x01a\x07example\0", &[0, 1, 0, 1]].concat();
        assert_eq!(words(true, 0, (5000, 53), &q), "Asks where a.example is");
        let mut a = [&q[..], &[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 9, 0, 4, 1, 2, 3, 4]].concat();
        (a[2], a[7]) = (0x81, 1);
        assert_eq!(dns(&a).unwrap(), "a.example is at 1.2.3.4");
    }
    #[test]
    fn broken_ones_do_no_harm() {
        let whole = packet(false, 24, (5000, 443), &hello("a.example"));
        for n in 0..whole.len() { if let Some(p) = parse(&whole[..n]) { says(&p); } }
        for seed in 0..3000u32 { let b: Vec<u8> = (0..90u32).map(|i| (seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(40503)) >> 7) as u8).collect(); dns(&b); server_name(&[&[22, 3, 1, 0, 80, 1][..], &b].concat()); parse(&[&[0x45][..], &b].concat()); }
        assert!(dns(&[&[0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0][..], &[0xc0, 12]].concat()).is_none(), "a name that points at itself");
    }
    /// Whatever somebody in the network sends, reading it must not end the program.
    #[test]
    fn nothing_it_reads_stops_it() {
        let ask = [&[1, 2, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0][..], &[7], b"example", &[3], b"com", &[0, 0, 1, 0, 1]].concat(); let good = [packet(true, 0, (50000, 53), &ask), packet(false, 24, (50000, 443), &hello("example.com")), packet(false, 24, (50000, 80), b"GET / HTTP/1.1\r\nHost: example.com\r\n\r\n"), packet(true, 0, (68, 67), &[1; 300]), packet(true, 0, (137, 137), &[32; 80]), packet(false, 24, (50000, 445), &[0, 0, 0, 90, 0xfe, b'S', b'M', b'B', 0, 0, 0, 0]), packet(true, 0, (50000, 443), &[0xc3; 1200])];
        let mut x = 0x9e37_79b9_7f4a_7c15u64; let mut any = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 9) as usize % n.max(1) };
        for i in 0..60_000 { let mut b = good[i % good.len()].clone(); for _ in 0..1 + any(6) { let at = any(b.len()); b[at] = any(256) as u8; } if any(3) == 0 { b.truncate(any(b.len() + 1)); } let _ = read(&b); let _ = foreign(&b, 1.0); }
    }
}
