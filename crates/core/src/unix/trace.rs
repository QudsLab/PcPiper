// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Counts the bytes of each app. Linux tells for each TCP connection what went through it; with the right to see packets
//! (cap_net_raw) all kinds are counted, also short ones, and the names of servers come from the answers of the name server.
//! macOS counts itself, and its program `nettop` says it.
use super::net::{own_addresses, plain};
use std::{collections::{HashMap, HashSet}, net::{IpAddr, Ipv4Addr}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, time::Instant};
#[cfg(any(target_os = "linux", test))]
use std::time::Duration;
const MAX_FLOWS: usize = 50_000;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Flow { pub pid: u32, pub udp: bool, pub ip: IpAddr, pub port: u16 }
#[derive(Default)]
struct State { flows: HashMap<Flow, (u64, u64)>, names: HashMap<IpAddr, String>, own: HashSet<IpAddr>, asked_own: Option<Instant> }
static STATE: Mutex<Option<State>> = Mutex::new(None);
fn with<T>(f: impl FnOnce(&mut State) -> T) -> T { f(STATE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }

pub fn take() -> HashMap<Flow, (u64, u64)> { with(|s| std::mem::take(&mut s.flows)) }
/// Which program asked for a name is only known on Windows.
pub fn asked(_: &IpAddr) -> Vec<(i64, u32, String)> { vec![] }
pub fn call(ips: impl Iterator<Item = IpAddr>, name: &str) { with(|s| for ip in ips { s.names.entry(ip).or_insert_with(|| name.into()); }); }
pub fn name_of(ip: &IpAddr) -> Option<String> { with(|s| s.names.get(ip).cloned()) }
fn count(mut f: Flow, rx: u64, tx: u64) {
    if rx + tx == 0 || f.ip.is_loopback() || f.ip.is_unspecified() { return; }
    with(|s| {
        if s.asked_own.is_none_or(|t| t.elapsed().as_secs() > 10) { s.own = own_addresses(); s.asked_own = Some(Instant::now()); }
        if s.own.contains(&f.ip) { return; } // stays inside this computer
        if s.flows.len() >= MAX_FLOWS && !s.flows.contains_key(&f) { (f.ip, f.port) = (Ipv4Addr::UNSPECIFIED.into(), 0); }
        let n = s.flows.entry(f).or_default(); n.0 += rx; n.1 += tx;
    });
}

#[derive(Debug)]
pub enum Refused { NeedsAdmin, Other(String) }
pub struct Listener { over: Arc<AtomicBool>, stop: Arc<AtomicBool>, #[cfg(target_os = "macos")] child: Arc<Mutex<std::process::Child>> }
impl Listener { pub fn is_over(&self) -> bool { self.over.load(Relaxed) }
    /// Nobody here tells how many pictures an app shows.
    pub fn frames(&self, _: bool) {}
}

#[cfg(target_os = "linux")]
impl Listener {
    pub fn start() -> Result<Listener, Refused> {
        let l = Listener { over: Arc::default(), stop: Arc::default() }; let (over, stop) = (l.over.clone(), l.stop.clone());
        let raw = super::sniff::door(); if raw.is_err() && super::sockets_linux::counted().is_none() { return Err(Refused::NeedsAdmin); }
        std::thread::Builder::new().name("traffic".into()).spawn(move || { match raw { Ok(h) => packets(h, &stop), Err(_) => counters(&stop) } over.store(true, Relaxed); }).map_err(|e| Refused::Other(e.to_string()))?; Ok(l)
    }
}
/// The counters of the kernel, twice a second. What a connection had before we came is not counted.
#[cfg(target_os = "linux")]
fn counters(stop: &AtomicBool) {
    let mut before: Option<HashMap<u64, (u64, u64)>> = None;
    while !stop.load(Relaxed) {
        if let Some(l) = super::sockets_linux::counted() {
            let who = super::sockets_linux::owner_of(&l.iter().map(|c| c.inode).collect::<Vec<_>>()); let mut now = HashMap::with_capacity(l.len());
            for c in l {
                let old = match &before { None => (c.rx, c.tx), Some(b) => b.get(&c.cookie).copied().unwrap_or((0, 0)) };
                count(Flow { pid: who.get(&c.inode).copied().unwrap_or(0), udp: false, ip: c.ip, port: c.port }, c.rx.saturating_sub(old.0), c.tx.saturating_sub(old.1)); now.insert(c.cookie, (c.rx, c.tx));
            }
            before = Some(now);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
#[cfg(target_os = "linux")]
fn packets(h: super::sniff::Raw, stop: &AtomicBool) {
    let mut b = vec![0u8; 65536]; let mut mine = own_addresses(); let mut looked = Instant::now(); let (mut who, mut asked): (HashMap<(bool, u16), u32>, Option<Instant>) = (HashMap::new(), None);
    while !stop.load(Relaxed) {
        let n = super::sniff::hear(&h, false, &mut b); if n <= 0 { continue; } let Some(p) = super::sniff::parse(&b[..n as usize]) else { continue };
        if looked.elapsed().as_secs() > 10 { mine = own_addresses(); looked = Instant::now(); }
        let out = mine.contains(&plain(p.from.0)); if !out && !mine.contains(&plain(p.to.0)) { continue; } let (local, there) = if out { (p.from.1, p.to) } else { (p.to.1, p.from) };
        if p.udp && !out && there.1 == 53 { answers(p.data); }
        let old = asked.map_or(Duration::MAX, |t| t.elapsed()); if old > Duration::from_secs(2) || local != 0 && old > Duration::from_millis(150) && !who.contains_key(&(p.udp, local)) { who = super::net::sockets().into_iter().filter(|s| s.pid != 0).map(|s| ((s.udp, s.local.1), s.pid)).collect(); asked = Some(Instant::now()); }
        let size = p.size as u64; count(Flow { pid: who.get(&(p.udp, local)).copied().unwrap_or(0), udp: p.udp, ip: plain(there.0), port: there.1 }, if out { 0 } else { size }, if out { size } else { 0 });
    }
}
/// The names in an answer of a name server, each with its addresses.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn answers(d: &[u8]) { if let Some((name, ips)) = answer(d) { with(|s| { if s.names.len() > 20_000 { s.names.clear(); } for ip in ips { s.names.insert(ip, name.clone()); } }); } }
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn answer(d: &[u8]) -> Option<(String, Vec<IpAddr>)> {
    let u2 = |at: usize| Some(u16::from_be_bytes([*d.get(at)?, *d.get(at + 1)?]) as usize); if d.get(2)? & 0x80 == 0 || u2(4)? != 1 { return None; }
    let mut at = 12; let mut name = vec![]; loop { let n = *d.get(at)? as usize; at += 1; if n == 0 { break; } if n > 63 { return None; } name.push(String::from_utf8_lossy(d.get(at..at + n)?).to_lowercase()); at += n; } at += 4;
    let mut ips = vec![];
    for _ in 0..u2(6)?.min(64) {
        loop { let n = *d.get(at)?; if n & 0xc0 == 0xc0 { at += 2; break; } at += 1 + n as usize; if n == 0 { break; } }
        let (kind, long) = (u2(at)?, u2(at + 8)?); at += 10; let v = d.get(at..at + long)?; at += long;
        match (kind, long) { (1, 4) => ips.push(IpAddr::from(<[u8; 4]>::try_from(v).ok()?)), (28, 16) => ips.push(plain(IpAddr::from(<[u8; 16]>::try_from(v).ok()?))), _ => {} }
    }
    Some((name.join("."), ips))
}

/// A terminal: what is read, and what is written to. Into a pipe `nettop` writes only when 16 KB have come together, which takes many seconds.
#[cfg(target_os = "macos")]
fn terminal() -> std::io::Result<(std::fs::File, std::fs::File)> {
    use std::os::fd::FromRawFd; let (mut a, mut b) = (-1, -1); use std::ptr::null_mut as no;
    unsafe {
        if libc::openpty(&mut a, &mut b, no(), no(), no()) != 0 { return Err(std::io::Error::last_os_error()); }
        // Other programs that are started here must not hold it open.
        for f in [a, b] { libc::fcntl(f, libc::F_SETFD, libc::FD_CLOEXEC); } Ok((std::fs::File::from_raw_fd(a), std::fs::File::from_raw_fd(b)))
    }
}
/// `nettop` needs an input that stays open: at one that has ended it looks again and again, with a whole processor core.
/// The input is ours and nothing ever comes. When it ends, because we are done or this program is gone in whatever way, the shell ends `nettop`.
#[cfg(target_os = "macos")]
const WATCH: &str = "/usr/bin/nettop -L 0 -n -x -s 1 -J bytes_in,bytes_out <&0 & p=$!; exec >/dev/null; read -r x; kill -9 $p; wait $p";
#[cfg(target_os = "macos")]
impl Listener {
    pub fn start() -> Result<Listener, Refused> {
        use std::{io::BufRead, process::{Command, Stdio}};
        // One line for each connection, once a second, with everything that went through it so far.
        let (from, out) = terminal().map_err(|e| Refused::Other(e.to_string()))?; let c = Command::new("/bin/sh").args(["-c", WATCH]).stdin(Stdio::piped()).stdout(out).stderr(Stdio::null()).spawn().map_err(|e| Refused::Other(e.to_string()))?;
        let from = std::io::BufReader::new(from);
        let l = Listener { over: Arc::default(), stop: Arc::default(), child: Arc::new(Mutex::new(c)) }; let (over, stop) = (l.over.clone(), l.stop.clone());
        std::thread::Builder::new().name("traffic".into()).spawn(move || {
            let (mut pid, mut round, mut before, mut now) = (0, 0u32, HashMap::<String, (u64, u64)>::new(), HashMap::new());
            for line in from.lines() {
                if stop.load(Relaxed) { break; } let Ok(line) = line else { break };
                match read(&line) {
                    Row::Head => { round += 1; if round > 1 { before = std::mem::take(&mut now); } }
                    Row::Process(p) => pid = p,
                    Row::Talk { key, udp, ip, port, rx, tx } => { let key = format!("{pid} {key}"); let old = if round <= 1 { (rx, tx) } else { before.get(&key).copied().unwrap_or((0, 0)) }; count(Flow { pid, udp, ip, port }, rx.saturating_sub(old.0), tx.saturating_sub(old.1)); now.insert(key, (rx, tx)); }
                    Row::Other => {}
                }
            }
            over.store(true, Relaxed);
        }).map_err(|e| Refused::Other(e.to_string()))?; Ok(l)
    }
}
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, PartialEq)]
enum Row { Head, Process(u32), Talk { key: String, udp: bool, ip: IpAddr, port: u16, rx: u64, tx: u64 }, Other }
/// ",bytes_in,bytes_out," then "Safari.123,5,6," and below it "tcp4 10.0.0.2:50000<->1.2.3.4:443,5,6,".
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn read(l: &str) -> Row {
    if l.contains("bytes_in,bytes_out") { return Row::Head; } let mut w = l.trim_end_matches(',').rsplitn(3, ','); let (Some(tx), Some(rx), Some(name)) = (w.next(), w.next(), w.next()) else { return Row::Other }; let name = name.rsplit(',').next().unwrap_or(name).trim();
    let Some((_, there)) = name.split_once("<->") else { return name.rsplit_once('.').and_then(|(_, p)| p.parse().ok()).map_or(Row::Other, Row::Process) };
    // IPv6 has a point before the port, and may name its card: fe80::1%en0.5353
    let end = if name[3..].starts_with('6') { there.rsplit_once('.') } else { there.rsplit_once(':') };
    let Some((ip, port)) = end.and_then(|(a, p)| Some((a.split('%').next()?.parse::<IpAddr>().ok()?, p.parse().ok()?))) else { return Row::Other };
    Row::Talk { key: name.into(), udp: name.starts_with("udp"), ip: plain(ip), port, rx: rx.parse().unwrap_or(0), tx: tx.parse().unwrap_or(0) }
}
impl Drop for Listener { fn drop(&mut self) { self.stop.store(true, Relaxed); #[cfg(target_os = "macos")] { let mut c = self.child.lock().unwrap_or_else(|e| e.into_inner()); drop(c.stdin.take()); let _ = c.wait(); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] #[cfg(target_os = "macos")]
    fn nettop_rests_and_ends_with_us() {
        let mine = |of: u32| super::super::told("/bin/ps", &["-axo", "pid=,ppid=,comm="]).lines().filter_map(|l| { let mut w = l.split_whitespace(); let (pid, up) = (w.next()?.parse::<i32>().ok()?, w.next()?.parse::<u32>().ok()?); (up == of && l.contains("nettop")).then_some(pid) }).collect::<Vec<_>>();
        // Counted when it has ended, with everything else that ended before.
        let worked = || { let mut u: libc::rusage = unsafe { std::mem::zeroed() }; unsafe { libc::getrusage(libc::RUSAGE_CHILDREN, &mut u) }; [u.ru_utime, u.ru_stime].iter().map(|t| t.tv_sec as f64 + t.tv_usec as f64 / 1e6).sum::<f64>() };
        let before = worked(); let l = Listener::start().unwrap(); let shell = l.child.lock().unwrap().id(); std::thread::sleep(Duration::from_secs(6)); let run = mine(shell); assert_eq!(run.len(), 1, "nettop runs"); assert!(!l.is_over());
        drop(l); assert!(unsafe { libc::kill(run[0], 0) } != 0, "nettop is still there"); let took = worked() - before; println!("nettop worked {took:.2} s of 6"); assert!(took < 3.0, "{took}");
    }
    #[test]
    fn reads_what_nettop_says() {
        assert_eq!((read(",bytes_in,bytes_out,"), read("Google Chrome H.412,10,20,"), read("tcp4 *:22<->*:*,0,0,")), (Row::Head, Row::Process(412), Row::Other));
        assert_eq!(read("tcp4 10.0.0.2:50000<->1.2.3.4:443,5,6,"), Row::Talk { key: "tcp4 10.0.0.2:50000<->1.2.3.4:443".into(), udp: false, ip: "1.2.3.4".parse().unwrap(), port: 443, rx: 5, tx: 6 });
        let Row::Talk { ip, port, udp, .. } = read("udp6 fe80::2%en0.500<->2001:db8::5.443,5,6,") else { panic!() }; assert_eq!((ip, port, udp), ("2001:db8::5".parse().unwrap(), 443, true));
    }
    #[test]
    fn reads_an_answer() {
        let mut d = vec![0, 1, 0x81, 0x80, 0, 1, 0, 2, 0, 0, 0, 0, 3, b'W', b'w', b'w', 2, b'e', b'x', 0, 0, 1, 0, 1]; d.extend([0xc0, 12, 0, 5, 0, 1, 0, 0, 0, 9, 0, 2, 0xc0, 16]); d.extend([0xc0, 16, 0, 1, 0, 1, 0, 0, 0, 9, 0, 4, 9, 8, 7, 6]);
        assert_eq!(answer(&d), Some(("www.ex".into(), vec!["9.8.7.6".parse().unwrap()]))); for n in 0..d.len() { answer(&d[..n]); }
    }
    /// Something real goes over the line and is counted for this program.
    #[test]
    #[ignore = "asks a server"]
    fn counts_this_program() {
        let l = Listener::start().unwrap(); std::thread::sleep(Duration::from_secs(3)); take(); let mut n = 0;
        super::super::fetch::get("https://speed.cloudflare.com/__down?bytes=3000000", |b, _| { n += b.len(); Ok(()) }).unwrap(); std::thread::sleep(Duration::from_secs(3));
        let all = take(); let me: u64 = all.iter().filter(|(f, _)| f.pid == std::process::id()).map(|(_, v)| v.0).sum(); println!("read {n}, counted {me}, over {}", l.is_over()); assert!(me as f64 > n as f64 * 0.9 && (me as f64) < n as f64 * 1.3);
    }
}
