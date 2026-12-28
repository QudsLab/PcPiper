// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Which program holds which connection, and how many bytes went through it. The kernel tells the second to everybody,
//! and the first for the programs of the same person.
use super::net::{plain, Socket};
use std::{collections::HashMap, fs, net::{IpAddr, Ipv4Addr, Ipv6Addr}, os::fd::RawFd, sync::Mutex, time::{Duration, Instant}};

fn ip(s: &str) -> Option<IpAddr> {
    let word = |i: usize| u32::from_str_radix(s.get(i * 8..i * 8 + 8)?, 16).ok().map(u32::to_ne_bytes);
    if s.len() == 8 { Some(Ipv4Addr::from(word(0)?).into()) } else { let mut b = [0u8; 16]; for i in 0..4 { b[i * 4..i * 4 + 4].copy_from_slice(&word(i)?); } Some(plain(Ipv6Addr::from(b).into())) }
}
fn end(s: &str) -> Option<(IpAddr, u16)> { let (a, p) = s.split_once(':')?; Some((ip(a)?, u16::from_str_radix(p, 16).ok()?)) }
fn state(n: u8) -> &'static str { match n { 10 => "Listening", 2 | 3 => "Connecting", 1 => "Connected", 4..=6 | 8 | 9 | 11 => "Closing", 7 => "Closed", _ => "" } }

/// The number of a connection -> the process that has it open.
fn owners() -> HashMap<u64, u32> {
    let mut out = HashMap::new();
    for p in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = p.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        for f in fs::read_dir(p.path().join("fd")).into_iter().flatten().flatten() { if let Ok(l) = fs::read_link(f.path()) { if let Some(n) = l.to_str().and_then(|l| l.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()) { out.insert(n, pid); } } }
    }
    out
}
type Owners = (HashMap<u64, u32>, Option<Instant>);
static OWNERS: std::sync::LazyLock<Mutex<Owners>> = std::sync::LazyLock::new(Default::default);
/// Looking through all open files takes time, so it is only done again for a connection that is new.
pub(super) fn owner_of(wanted: &[u64]) -> HashMap<u64, u32> {
    let mut g = OWNERS.lock().unwrap_or_else(|e| e.into_inner()); let age = g.1.map_or(Duration::MAX, |t| t.elapsed());
    if age > Duration::from_secs(20) || wanted.iter().any(|n| *n != 0 && !g.0.contains_key(n)) {
        if age < Duration::from_millis(100) { std::thread::sleep(Duration::from_millis(100) - age); }
        let mut new = owners(); // those nobody is known for are remembered too, so they do not ask for a new look each second
        for n in wanted { new.entry(*n).or_insert(0); } *g = (new, Some(Instant::now()));
    }
    wanted.iter().filter_map(|n| Some((*n, *g.0.get(n)?))).collect()
}
pub fn sockets() -> Vec<Socket> {
    let mut all = vec![];
    for (file, udp) in [("tcp", false), ("tcp6", false), ("udp", true), ("udp6", true)] {
        let t = fs::read_to_string(format!("/proc/net/{file}")).unwrap_or_default();
        for l in t.lines().skip(1) {
            let w: Vec<&str> = l.split_whitespace().collect(); let (Some(local), Some(there), Some(st), Some(n)) = (w.get(1).and_then(|e| end(e)), w.get(2).and_then(|e| end(e)), w.get(3).and_then(|s| u8::from_str_radix(s, 16).ok()), w.get(9).and_then(|n| n.parse::<u64>().ok())) else { continue };
            let remote = (there.1 != 0).then_some(there); let state = if udp { if remote.is_some() { "Connected" } else { "Listening" } } else { state(st) };
            all.push((n, Socket { pid: 0, udp, local, remote, state }));
        }
    }
    let who = owner_of(&all.iter().map(|a| a.0).collect::<Vec<_>>());
    all.into_iter().map(|(n, s)| Socket { pid: who.get(&n).copied().unwrap_or(0), ..s }).collect()
}

/// A connection of the kernel with what went through it so far.
pub(super) struct Counted { pub inode: u64, pub cookie: u64, pub ip: IpAddr, pub port: u16, pub rx: u64, pub tx: u64 }
struct Door(RawFd);
impl Drop for Door { fn drop(&mut self) { unsafe { libc::close(self.0); } } }
/// Asks the kernel for all TCP connections with their counters (sock_diag). None: it does not answer that.
pub(super) fn counted() -> Option<Vec<Counted>> {
    let d = Door(unsafe { libc::socket(libc::AF_NETLINK, libc::SOCK_RAW | libc::SOCK_CLOEXEC, 4) }); if d.0 < 0 { return None; }
    let wait = libc::timeval { tv_sec: 1, tv_usec: 0 }; unsafe { libc::setsockopt(d.0, libc::SOL_SOCKET, libc::SO_RCVTIMEO, (&wait as *const libc::timeval).cast(), size_of::<libc::timeval>() as _); }
    let mut out = vec![]; let mut b = vec![0u8; 1 << 16];
    for family in [libc::AF_INET, libc::AF_INET6] {
        // The head of a question, then: family, TCP, "with tcp_info", every state but listening and closed ones.
        let mut q = vec![0u8; 72]; q[..4].copy_from_slice(&72u32.to_ne_bytes()); q[4..6].copy_from_slice(&20u16.to_ne_bytes()); q[6..8].copy_from_slice(&0x301u16.to_ne_bytes());
        (q[16], q[17], q[18]) = (family as u8, libc::IPPROTO_TCP as u8, 2); q[20..24].copy_from_slice(&(0xfffu32 & !(1 << 10 | 1 << 7 | 1 << 6)).to_ne_bytes());
        if unsafe { libc::send(d.0, q.as_ptr().cast(), q.len(), 0) } != 72 { return None; }
        'all: loop {
            let n = unsafe { libc::recv(d.0, b.as_mut_ptr().cast(), b.len(), 0) }; if n <= 0 { return None; } let mut at = &b[..n as usize];
            while at.len() >= 16 {
                let long = u32::from_ne_bytes(at[..4].try_into().ok()?) as usize; let kind = u16::from_ne_bytes(at[4..6].try_into().ok()?); if long < 16 || long > at.len() { break; }
                match kind { 3 => break 'all, 2 => return None, _ => if let Some(c) = one(&at[16..long]) { out.push(c); } }
                at = &at[long.next_multiple_of(4).min(at.len())..];
            }
        }
    }
    Some(out)
}
/// inet_diag_msg: 4 bytes, two ports, two addresses, card, cookie, 4 numbers, inode; then the parts that were asked for.
fn one(m: &[u8]) -> Option<Counted> {
    let u4 = |at: usize| Some(u32::from_ne_bytes(m.get(at..at + 4)?.try_into().ok()?)); let u8_ = |b: &[u8], at: usize| Some(u64::from_ne_bytes(b.get(at..at + 8)?.try_into().ok()?));
    let port = u16::from_be_bytes(m.get(6..8)?.try_into().ok()?); let to: [u8; 16] = m.get(24..40)?.try_into().ok()?;
    let ip = if m[0] as i32 == libc::AF_INET { Ipv4Addr::from(<[u8; 4]>::try_from(&to[..4]).ok()?).into() } else { plain(Ipv6Addr::from(to).into()) };
    let (cookie, inode) = (u8_(m, 44)?, u4(68)? as u64); let mut at = m.get(72..)?;
    while at.len() >= 4 {
        let long = u16::from_ne_bytes([at[0], at[1]]) as usize; let kind = u16::from_ne_bytes([at[2], at[3]]); if long < 4 || long > at.len() { break; }
        // tcp_info: bytes the other side confirmed, bytes that came.
        if kind == 2 { let i = &at[4..long]; return Some(Counted { inode, cookie, ip, port, tx: u8_(i, 120)?, rx: u8_(i, 128)? }); }
        at = &at[long.next_multiple_of(4).min(at.len())..];
    }
    None
}

#[test]
fn counts_a_connection() {
    use std::io::{Read, Write}; let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let mut a = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap(); let (mut b, _) = l.accept().unwrap();
    a.write_all(&[7; 5000]).unwrap(); b.read_exact(&mut [0; 5000]).unwrap(); std::thread::sleep(Duration::from_millis(50));
    let port = l.local_addr().unwrap().port(); let all = counted().expect("the kernel answers"); let c = all.iter().find(|c| c.port == port).expect("our connection"); assert!((5000..5010).contains(&c.tx), "{}", c.tx);
    assert_eq!(owner_of(&[c.inode]).get(&c.inode), Some(&std::process::id()));
}
