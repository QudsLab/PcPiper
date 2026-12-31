// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! A proxy on this computer that sends each app its own way: straight, or through a SOCKS or HTTP
//! proxy, Tor or an OpenVPN tunnel. Windows needs no driver for this, but only apps that follow its proxy setting come here.
//! It sees names of servers, never what is inside an encrypted connection.
use crate::{model::{kin, same, Carried}, now, win::{lan, net, process, proxy::SCRIPT}, Res};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet, VecDeque}, io::{self, Read, Write}, net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Arc, Mutex, MutexGuard}, time::Duration};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Kind { Socks, Socks4, Http, /** An HTTP proxy that is itself reached with encryption. */ Https, Tor, /** `host` is our address inside the tunnel, or empty while it is not there. */ Ovpn, /** The same for WireGuard. */ Wire, /** A VPN that another program has connected: `host` is the name of its adapter. */ Card }
/// Where chosen apps are sent. The first one that fits an app is taken.
#[derive(Clone, Debug)]
pub struct Route { pub id: String, pub kind: Kind, pub host: String, pub port: u16, pub user: String, pub password: String, /** True: only `apps`. False: all except them. */ pub only: bool, pub apps: HashSet<String>, pub places: Places }
impl Route { fn fits(&self, family: &[String]) -> bool { chosen(&self.apps, family) == self.only } }
/// Which servers a profile is for. Nothing in it: all of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places { only: Vec<Place>, not: Vec<Place> }
#[derive(Clone, Debug, PartialEq)]
enum Place { Net(IpAddr, u8), /** This name and those under it. */ Name(String) }
impl Place {
    fn read(t: &str) -> Option<Place> {
        let (a, n) = t.split_once('/').map_or((t, None), |(a, n)| (a, Some(n)));
        if let Ok(ip) = a.parse::<IpAddr>() { let most = if ip.is_ipv4() { 32 } else { 128 }; return Some(Place::Net(ip, n.map_or(Some(most), |n| n.parse().ok().filter(|n| *n <= most))?)); }
        let a = a.trim_start_matches("*.").trim_matches('.'); (n.is_none() && !a.is_empty() && a.len() < 254 && a.chars().any(|c| c.is_ascii_alphabetic()) && a.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))).then(|| Place::Name(a.to_lowercase()))
    }
    fn has(&self, host: &str) -> bool {
        match (self, host.parse::<IpAddr>().map(net::plain)) {
            (Place::Net(IpAddr::V4(a), n), Ok(IpAddr::V4(b))) => (u32::from(*a) ^ u32::from(b)).checked_shr(32 - *n as u32).unwrap_or(0) == 0,
            (Place::Net(IpAddr::V6(a), n), Ok(IpAddr::V6(b))) => (u128::from(*a) ^ u128::from(b)).checked_shr(128 - *n as u32).unwrap_or(0) == 0,
            (Place::Name(a), Err(_)) => host == a || host.strip_suffix(a.as_str()).is_some_and(|h| h.ends_with('.')),
            _ => false,
        }
    }
}
impl Places {
    /// "10.0.0.0/8, example.com, -192.168.1.4": with a minus it is left out.
    pub fn read(t: &str) -> Result<Places, String> {
        let mut p = Places::default();
        for w in t.split([',', ';', ' ', '\n']).map(str::trim).filter(|w| !w.is_empty()) { let (l, a) = match w.strip_prefix('-') { Some(a) => (&mut p.not, a), None => (&mut p.only, w) }; l.push(Place::read(a).ok_or(format!("“{w}” is no address, network or name. Write them as 10.0.0.0/8 or example.com."))?); }
        Ok(p)
    }
    fn fits(&self, host: &str) -> bool { (self.only.is_empty() || self.only.iter().any(|p| p.has(host))) && !self.not.iter().any(|p| p.has(host)) }
}
/// Is this process, or the app it belongs to, one of these? After an update the folder has another number: still the same app.
pub fn chosen<'a>(apps: impl IntoIterator<Item = &'a String>, family: &[String]) -> bool {
    let all: Vec<String> = family.iter().map(|f| same(f)).collect();
    apps.into_iter().any(|a| family.contains(a) || all.contains(&same(a)))
}
/// A process and the apps above it that it is a part of, by path.
pub fn family(path: String, mut parent: impl FnMut(usize) -> Option<String>) -> Vec<String> {
    let mut all = vec![path];
    for i in 0..6 { match parent(i) { Some(p) if kin(all.last().unwrap(), &p) => if !all.contains(&p) { all.push(p) }, _ => break } }
    all
}

/// One connection that came through.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Trip { pub id: u64, pub ts: i64, pub app: String, pub host: String, pub port: u16, /** Empty: straight. */ pub route: String, pub open: bool, pub error: String, pub rx: u64, pub tx: u64 }

const KEEP: usize = 300;
const HEAD: usize = 64 * 1024;
const WAIT: Duration = Duration::from_secs(12);
/// Tor builds a way through three computers first.
const LONG_WAIT: Duration = Duration::from_secs(60);

/// The process, and the paths of it and of the apps it belongs to.
type Who = Arc<dyn Fn(SocketAddr) -> (u32, Vec<String>) + Send + Sync>;
struct Shared { port: u16, routes: Mutex<Vec<Route>>, trips: Mutex<VecDeque<Trip>>, carried: Mutex<HashMap<(u32, String, String, u16), (String, u64, u64)>>, open: Mutex<HashMap<u64, [TcpStream; 2]>>, /** Empty: nobody may name a profile. */ key: Mutex<String>, next: AtomicU64, stop: AtomicBool, who: Who }
pub struct Relay(Arc<Shared>);
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// Which process has this end of a connection inside the computer.
fn owner(peer: SocketAddr) -> (u32, Vec<String>) {
    let Some(pid) = net::sockets().iter().find(|s| !s.udp && s.pid != 0 && s.local == (net::plain(peer.ip()), peer.port())).map(|s| s.pid) else { return (0, vec![String::new()]) };
    let (all, mut at) = (process::list(), pid);
    let above = |_| {
        let me = all.iter().find(|p| p.pid == at)?;
        // A number is given out again: only somebody older can be the parent.
        let up = all.iter().find(|p| p.pid == me.parent && p.pid != 0 && p.created <= me.created)?;
        at = up.pid;
        Some(process::path(at).to_lowercase()).filter(|p| !p.is_empty())
    };
    (pid, family(process::path(pid).to_lowercase(), above))
}

impl Relay {
    pub fn start() -> Res<Relay> { Relay::with(Arc::new(owner)) }
    fn with(who: Who) -> Res<Relay> {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 41877)).or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))?;
        let s = Arc::new(Shared { port: l.local_addr()?.port(), routes: Mutex::default(), trips: Mutex::default(), carried: Mutex::default(), open: Mutex::default(), key: Mutex::default(), next: AtomicU64::new(1), stop: AtomicBool::new(false), who });
        let me = s.clone();
        std::thread::Builder::new().name("relay".into()).spawn(move || for c in l.incoming() {
            if me.stop.load(Relaxed) { return; }
            let (Ok(c), s) = (c, me.clone()) else { continue };
            let _ = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || { let _ = serve(&s, c); });
        })?;
        Ok(Relay(s))
    }
    pub fn port(&self) -> u16 { self.0.port }
    /// The password with which other programs may name a profile.
    pub fn key(&self, key: String) { *lock(&self.0.key) = key; }
    /// Open connections would stay on their old way, so they are closed. Apps connect again by themselves.
    pub fn routes(&self, r: Vec<Route>) { *lock(&self.0.routes) = r; self.cut(); }
    fn cut(&self) { for (_, two) in lock(&self.0.open).drain() { for s in two { let _ = s.shutdown(Shutdown::Both); } } }
    /// Newest first.
    pub fn trips(&self) -> Vec<Trip> { lock(&self.0.trips).iter().rev().cloned().collect() }
    /// The last connections through this profile, in the last seconds, to several servers, all brought nothing.
    pub fn stuck(&self, id: &str) -> bool { let t = lock(&self.0.trips); let l: Vec<&Trip> = t.iter().rev().filter(|t| t.route == id && !(t.open && t.rx == 0)).take(5).collect(); l.len() >= 4 && l.iter().all(|t| !t.error.is_empty() && t.ts + 45 >= now()) && l.iter().map(|t| &t.host).collect::<HashSet<_>>().len() >= 3 }
    /// What went through for each app since the last time.
    pub fn carried(&self) -> Vec<Carried> { std::mem::take(&mut *lock(&self.0.carried)).into_iter().map(|((pid, app, remote, port), (ip, rx, tx))| Carried { pid, app, remote, ip, port, rx, tx }).collect() }
}
impl Drop for Relay { fn drop(&mut self) { self.0.stop.store(true, Relaxed); self.cut(); let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.0.port)); } }

/// Up to the empty line, and not one byte more.
fn head(s: &mut TcpStream, mut got: Vec<u8>) -> io::Result<String> {
    let mut b = [0u8; 1];
    while !got.ends_with(b"\r\n\r\n") { if got.len() > HEAD || s.read(&mut b)? == 0 { return Err(io::ErrorKind::InvalidData.into()); } got.push(b[0]); }
    String::from_utf8(got).map_err(|_| io::ErrorKind::InvalidData.into())
}
/// "name:443", "[::1]:80" or "name" with the usual port.
fn target(t: &str, usual: Option<u16>) -> Option<(String, u16)> {
    let (h, p) = match t.strip_prefix('[') { Some(r) => { let (h, r) = r.split_once(']')?; (h, r.strip_prefix(':')) } None => match t.rsplit_once(':') { Some((h, p)) => (h, Some(p)), None => (t, None) } };
    let port = match p { Some(p) => p.parse().ok()?, None => usual? };
    (port != 0 && !h.is_empty() && h.len() < 256 && h.chars().all(|c| c.is_ascii_alphanumeric() || "-._:%".contains(c))).then(|| (h.trim_end_matches('.').to_lowercase(), port))
}
fn joined(host: &str, port: u16) -> String { if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") } }

enum From { Socks, Connect, /** A request without encryption: what is before and after the address. */ Plain { method: String, path: String, rest: String } }

fn serve(s: &Arc<Shared>, mut c: TcpStream) -> io::Result<()> {
    c.set_read_timeout(Some(WAIT))?;
    let _ = c.set_nodelay(true);
    let peer = c.peer_addr()?;
    let mut b = [0u8; 1];
    c.read_exact(&mut b)?;
    let mut named = None;
    let (how, host, port) = if b[0] == 5 { let (h, p, n, udp) = socks_asked(&mut c, &lock(&s.key).clone())?; if udp { return names(s, c, n); } named = n; (From::Socks, h, p) } else {
        let t = head(&mut c, b.to_vec())?;
        let (first, rest) = t.split_once("\r\n").ok_or(io::ErrorKind::InvalidData)?;
        let mut w = first.split(' ');
        let (method, to) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
        if method == "GET" && to == SCRIPT { return c.write_all(script(s.port).as_bytes()); }
        let bad = |c: &mut TcpStream| c.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        if method == "CONNECT" { let Some((h, p)) = target(to, None) else { return bad(&mut c) }; (From::Connect, h, p) } else {
            let Some(r) = to.strip_prefix("http://") else { return bad(&mut c) };
            let at = r.find('/').unwrap_or(r.len());
            let Some((h, p)) = target(&r[..at], Some(80)) else { return bad(&mut c) };
            let keep = |l: &&str| !["proxy-connection", "proxy-authorization", "connection", "keep-alive"].contains(&l.split(':').next().unwrap_or("").trim().to_lowercase().as_str());
            let rest = rest.lines().filter(|l| !l.is_empty()).filter(keep).fold(String::new(), |o, l| o + l + "\r\n");
            (From::Plain { method: method.into(), path: if at == r.len() { "/".into() } else { r[at..].into() }, rest }, h, p)
        }
    };
    let (pid, family) = (s.who)(peer);
    let app = family[0].clone();
    // A helper such as ProxiFyre or Proxifier brings connections of others: it names the profile itself.
    let route = lock(&s.routes).iter().find(|r| match &named { Some(n) => r.id == *n, None => r.fits(&family) && r.places.fits(&host) }).cloned();
    if named.is_some() && route.is_none() { return c.write_all(&[5, 2, 0, 1, 0, 0, 0, 0, 0, 0]); } // this profile is off; never straight instead
    let route = route.filter(|r| r.places.fits(&host)); // for this server the person wants no profile
    let id = s.next.fetch_add(1, Relaxed);
    { let mut t = lock(&s.trips); t.push_back(Trip { id, ts: now(), app: app.clone(), host: host.clone(), port, route: route.as_ref().map_or(String::new(), |r| r.id.clone()), open: true, ..Default::default() }); if t.len() > KEEP { t.pop_front(); } }
    let change = |f: &dyn Fn(&mut Trip)| if let Some(t) = lock(&s.trips).iter_mut().rev().find(|t| t.id == id) { f(t) };
    // An app may not reach this relay through itself: that would never end.
    let own = |h: &str, p: u16| p == s.port && (h == "localhost" || h.parse::<IpAddr>().is_ok_and(|i| i.is_loopback()));
    let plain_proxy = matches!((&how, &route), (From::Plain { .. }, Some(r)) if matches!(r.kind, Kind::Http | Kind::Https));
    let circle = own(&host, port) || route.as_ref().is_some_and(|r| own(&r.host, r.port));
    // Free proxies drop many connections. So the app is told "connected" first, and what it says is brought to the server again if nothing comes back.
    let shaky = route.as_ref().filter(|r| !circle && matches!(r.kind, Kind::Http | Kind::Https | Kind::Socks | Kind::Socks4));
    let (mut said, mut first, mut told, mut sent) = (vec![], vec![], false, 0);
    let made = if let (Some(r), false) = (shaky, plain_proxy) {
        if !matches!(how, From::Plain { .. }) { granted(&how, &mut c)?; told = true; said = begins(&mut c)?; }
        let hello = is_hello(&said); let by_name = if host.parse::<IpAddr>().is_ok() { server_name(&said) } else { None };
        // An app that is led here from outside only gives an address, and many proxies want the name.
        let ways = match by_name { Some(n) => [n.clone(), host.clone(), n], None => [host.clone(), host.clone(), host.clone()] };
        one_of(r, &app, &ways, port, if hello { &said } else { &[] }).map(|(o, f)| { first = f; if hello { sent = said.len(); said.clear(); } o })
    } else if circle || route.as_ref().is_some_and(|r| own(&r.host, r.port)) { Err("This would go round in circles.".into()) }
        else if plain_proxy { enter(route.as_ref().unwrap()) } else { dial(route.as_ref(), &app, &host, port) };
    let mut out = match made {
        Ok(o) => o,
        Err(e) => {
            change(&|t| { t.open = false; t.error = e.clone(); });
            if told { let _ = c.shutdown(Shutdown::Both); return Ok(()); }
            // Never "try it without me": the app would go straight.
            return match how { From::Socks => c.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]), _ => c.write_all(format!("HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{e}", e.len()).as_bytes()) };
        }
    };
    match how {
        From::Socks | From::Connect => if !told { granted(&how, &mut c)? },
        From::Plain { method, path, rest } => { let r = route.as_ref().filter(|_| plain_proxy); out.write_all(format!("{method} {}{path} HTTP/1.1\r\n{rest}{}Connection: close\r\n\r\n", if r.is_some() { format!("http://{}", joined(&host, port)) } else { String::new() }, r.map_or(String::new(), login)).as_bytes())? }
    }
    for x in [&c, &out] { x.set_read_timeout(None)?; x.set_write_timeout(None)?; }
    lock(&s.open).insert(id, [c.try_clone()?, out.try_clone()?]);
    let ip = match &route { Some(r) if matches!(r.kind, Kind::Tor | Kind::Https) => String::new(), _ => out.peer_addr().map_or(String::new(), |a| net::plain(a.ip()).to_string()) };
    let meter = Arc::new(Meter { s: s.clone(), id, key: (pid, app, host, port), ip });
    if sent > 0 { meter.count(sent, false); } if !said.is_empty() { out.write_all(&said)?; meter.count(said.len(), false); }
    if !first.is_empty() { meter.count(first.len(), true); c.write_all(&first)?; }
    let (mut c2, mut out2, m) = (c.try_clone()?, out.try_clone()?, meter.clone());
    let back = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || pump(&mut out2, &mut c2, &m, true));
    pump(&mut c, &mut out, &meter, false);
    if let Ok(b) = back { let _ = b.join(); }
    lock(&s.open).remove(&id);
    if let Some(t) = lock(&s.trips).iter_mut().rev().find(|t| t.id == id) { t.open = false; }
    Ok(())
}

struct Meter { s: Arc<Shared>, id: u64, key: (u32, String, String, u16), ip: String }
impl Meter { fn count(&self, n: usize, received: bool) {
    let add = |rx: &mut u64, tx: &mut u64| if received { *rx += n as u64 } else { *tx += n as u64 };
    if let Some(t) = lock(&self.s.trips).iter_mut().rev().find(|t| t.id == self.id) { add(&mut t.rx, &mut t.tx); }
    let mut c = lock(&self.s.carried); let e = c.entry(self.key.clone()).or_insert_with(|| (self.ip.clone(), 0, 0)); add(&mut e.1, &mut e.2);
} }
fn granted(how: &From, c: &mut TcpStream) -> io::Result<()> { if matches!(how, From::Socks) { c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]) } else { c.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n") } }
/// The start of an encrypted connection. The server has done nothing yet when it does not answer, so it can be sent again.
fn is_hello(b: &[u8]) -> bool { b.len() > 9 && b[0] == 22 && b[1] == 3 && b[5] == 1 && b.len() == 5 + u16::from_be_bytes([b[3], b[4]]) as usize }
/// What the app says first, of an encrypted connection the whole beginning. Nothing, when it waits for the server to speak.
fn begins(c: &mut TcpStream) -> io::Result<Vec<u8>> {
    c.set_read_timeout(Some(Duration::from_millis(700)))?; let mut b = vec![0u8; 5];
    let n = match c.read(&mut b) { Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()), Ok(n) => n, Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => return Ok(vec![]), Err(e) => return Err(e) };
    b.truncate(n); c.set_read_timeout(Some(WAIT))?; if b[0] != 22 { return Ok(b); }
    b.resize(5, 0); c.read_exact(&mut b[n..])?; let more = u16::from_be_bytes([b[3], b[4]]) as usize; if b[1] != 3 || more > 17_000 { return Ok(b); }
    b.resize(5 + more, 0); c.read_exact(&mut b[5..])?; Ok(b)
}
/// The name of the server that stands in the beginning of an encrypted connection.
fn server_name(b: &[u8]) -> Option<String> {
    if !is_hello(b) { return None; } let two = |i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize);
    let mut i = 43; i += 1 + *b.get(i)? as usize; i += 2 + two(i)?; i += 1 + *b.get(i)? as usize; let end = (i + 2 + two(i)?).min(b.len()); i += 2;
    while i + 4 <= end { let n = two(i + 2)?; if two(i)? == 0 { let m = two(i + 7)?; let name = std::str::from_utf8(b.get(i + 9..i + 9 + m)?).ok()?.to_lowercase(); return (*b.get(i + 6)? == 0 && name.contains('.') && name.len() < 254 && name.parse::<IpAddr>().is_err() && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))).then_some(name); } i += 4 + n; }
    None
}
/// Tries the ways one after the other, the next one also when the one before is only slow. The first that brings something is taken.
fn one_of(r: &Route, app: &str, ways: &[String], port: u16, hello: &[u8]) -> Result<(TcpStream, Vec<u8>), String> {
    const NEXT: Duration = Duration::from_millis(1800); const LAST: Duration = Duration::from_secs(20);
    let (say, hear) = std::sync::mpsc::channel(); let from = std::time::Instant::now(); let (mut begun, mut open, mut why) = (0, 0, String::from("The proxy took too long."));
    loop {
        if begun < ways.len() && (open == 0 || from.elapsed() >= NEXT * begun as u32) {
            let (say, r, app, host, hello) = (say.clone(), r.clone(), app.to_string(), ways[begun].clone(), hello.to_vec()); (begun, open) = (begun + 1, open + 1);
            let made = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || { let _ = say.send(dial(Some(&r), &app, &host, port).and_then(|mut s| { if hello.is_empty() { return Ok((s, vec![])); } let bad = |e: io::Error| format!("The proxy brought nothing back: {e}"); s.write_all(&hello).map_err(bad)?; let mut b = vec![0u8; 16 * 1024]; let n = s.read(&mut b).map_err(bad)?; if n == 0 { return Err("The proxy brought nothing back.".into()); } b.truncate(n); Ok((s, b)) })); });
            if made.is_err() { return Err("This computer has no room for another connection.".into()); }
        }
        if open == 0 { return Err(why); }
        let left = LAST.saturating_sub(from.elapsed()); if left.is_zero() { return Err(why); } let wait = if begun < ways.len() { (NEXT * begun as u32).saturating_sub(from.elapsed()).min(left) } else { left };
        match hear.recv_timeout(wait) { Ok(Ok(s)) => return Ok(s), Ok(Err(e)) => { open -= 1; if e.contains("name or password") || e.contains("wants a name") { return Err(e); } why = e; } Err(_) => {} }
    }
}
/// Apps that look up names themselves ask by UDP, which most proxies can not carry. These questions are asked through the profile
/// in another way. Everything else that comes by UDP is dropped: browsers then use an ordinary connection, and nothing goes around the profile.
fn names(s: &Arc<Shared>, mut c: TcpStream, named: Option<String>) -> io::Result<()> {
    let route = named.and_then(|n| lock(&s.routes).iter().find(|r| r.id == n).cloned()); let Some(r) = route else { return c.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]) };
    let u = Arc::new(std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?); let p = u.local_addr()?.port().to_be_bytes(); c.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, p[0], p[1]])?;
    u.set_read_timeout(Some(Duration::from_secs(1)))?; c.set_nonblocking(true)?; let busy = Arc::new(AtomicU64::new(0)); let (mut b, mut last) = (vec![0u8; 65536], std::time::Instant::now());
    loop {
        if s.stop.load(Relaxed) || last.elapsed().as_secs() > 120 || !lock(&s.routes).iter().any(|x| x.id == r.id) { return Ok(()); }
        match c.peek(&mut [0u8; 1]) { Err(e) if e.kind() == io::ErrorKind::WouldBlock => {} _ => return Ok(()) }
        let Ok((n, from)) = u.recv_from(&mut b) else { continue }; last = std::time::Instant::now(); if !from.ip().is_loopback() { continue; }
        let at = match b[..n] { [0, 0, 0, 1, ..] => 10, [0, 0, 0, 4, ..] => 22, _ => continue }; if n < at + 12 || b[at - 2..at] != [0, 53] || busy.load(Relaxed) >= 32 { continue; }
        let (top, q, u, r, end) = (b[..at].to_vec(), b[at..n].to_vec(), u.clone(), r.clone(), busy.clone()); busy.fetch_add(1, Relaxed);
        let made = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || { if let Some(a) = name_answer(&r, &q) { let _ = u.send_to(&[top, a].concat(), from); } end.fetch_sub(1, Relaxed); }); if made.is_err() { busy.fetch_sub(1, Relaxed); }
    }
}
/// The answer to a question for a name, asked through the profile: in a tunnel as it is, through a proxy inside an encrypted page.
fn name_answer(r: &Route, q: &[u8]) -> Option<Vec<u8>> {
    type Known = HashMap<(String, Vec<u8>), (std::time::Instant, Vec<u8>)>; static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let key = (format!("{}|{}:{}", r.id, r.host, r.port), q[2..].to_vec()); if let Some((_, a)) = lock(&KNOWN).get_or_insert_default().get(&key).filter(|a| a.0.elapsed().as_secs() < 60) { return Some([&q[..2], &a[2..]].concat()); }
    let (say, hear) = std::sync::mpsc::channel(); let mut a = None;
    for _ in 0..2 { let (say, r, q) = (say.clone(), r.clone(), q.to_vec()); std::thread::Builder::new().stack_size(256 * 1024).spawn(move || { if let Ok(a) = asked(&r, &q) { let _ = say.send(a); } }).ok()?; if let Ok(x) = hear.recv_timeout(Duration::from_secs(2)) { a = Some(x); break; } }
    drop(say); let a = a.or_else(|| hear.recv_timeout(Duration::from_secs(8)).ok()).filter(|a| a.len() >= 12)?;
    if a[3] & 15 == 0 { let mut k = lock(&KNOWN); let k = k.get_or_insert_default(); if k.len() > 2000 { k.clear(); } k.insert(key, (std::time::Instant::now(), a.clone())); } Some([&q[..2], &a[2..]].concat())
}
fn asked(r: &Route, q: &[u8]) -> Result<Vec<u8>, String> {
    let bad = |e: io::Error| e.to_string();
    if matches!(r.kind, Kind::Ovpn | Kind::Wire | Kind::Card) {
        let mut s = dial(Some(r), "names", "1.1.1.1", 53)?; s.set_read_timeout(Some(WAIT)).map_err(bad)?; s.write_all(&[&(q.len() as u16).to_be_bytes()[..], q].concat()).map_err(bad)?;
        let mut n = [0u8; 2]; s.read_exact(&mut n).map_err(bad)?; let mut a = vec![0u8; u16::from_be_bytes(n) as usize]; s.read_exact(&mut a).map_err(bad)?; return Ok(a);
    }
    const HOST: &str = "cloudflare-dns.com"; let mut t = encrypted(dial(Some(r), "names", HOST, 443)?, HOST)?; t.set_read_timeout(Some(WAIT)).map_err(bad)?;
    t.write_all(&[format!("POST /dns-query HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/dns-message\r\nAccept: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", q.len()).as_bytes(), q].concat()).map_err(bad)?;
    let h = head(&mut t, vec![]).map_err(bad)?.to_lowercase(); let n = h.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|n| n.trim().parse::<usize>().ok()).filter(|n| *n < 65536);
    if h.split(' ').nth(1) != Some("200") { return Err("The name was not found.".into()); } let mut a = vec![0u8; n.ok_or("The name was not found.")?]; t.read_exact(&mut a).map_err(bad)?; Ok(a)
}
fn pump(a: &mut TcpStream, b: &mut TcpStream, m: &Meter, received: bool) {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = match a.read(&mut buf) { Ok(0) => { let _ = b.shutdown(Shutdown::Write); return; } Ok(n) => n, Err(e) if e.kind() == io::ErrorKind::Interrupted => continue, Err(_) => break };
        if b.write_all(&buf[..n]).is_err() { break; }
        m.count(n, received);
    }
    for s in [a, b] { let _ = s.shutdown(Shutdown::Both); }
}

/// Everything inside the own network goes straight, the rest comes here.
fn script(port: u16) -> String {
    let js = format!("function FindProxyForURL(u,h){{h=h.toLowerCase();if(isPlainHostName(h)||h==\"localhost\"||/\\.(local|localhost)$/.test(h))return\"DIRECT\";if(/^\\d+\\.\\d+\\.\\d+\\.\\d+$/.test(h)&&/^(127|10|192\\.168|169\\.254|172\\.(1[6-9]|2\\d|3[01]))\\./.test(h))return\"DIRECT\";if(/^\\[?(::1|f[cde])/.test(h)&&h.indexOf(\":\")>=0)return\"DIRECT\";return\"PROXY 127.0.0.1:{port}\"}}");
    format!("HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{js}", js.len())
}

/// An app that speaks SOCKS5 to us. The first byte is already read.
/// With a name and the right password (`key`) it says which profile it wants. The last one: it wants to send by UDP.
fn socks_asked(c: &mut TcpStream, key: &str) -> io::Result<(String, u16, Option<String>, bool)> {
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let mut n = [0u8; 1];
    c.read_exact(&mut n)?;
    let mut ways = vec![0u8; n[0] as usize];
    c.read_exact(&mut ways)?;
    let mut named = None;
    if ways.contains(&2) && !key.is_empty() {
        c.write_all(&[5, 2])?;
        let mut two = [0u8; 2];
        c.read_exact(&mut two)?;
        let mut user = vec![0u8; two[1] as usize];
        c.read_exact(&mut user)?;
        c.read_exact(&mut n)?;
        let mut word = vec![0u8; n[0] as usize];
        c.read_exact(&mut word)?;
        if word != key.as_bytes() { c.write_all(&[1, 1])?; return Err(bad()); }
        c.write_all(&[1, 0])?;
        named = Some(String::from_utf8(user).map_err(|_| bad())?);
    } else {
        if !ways.contains(&0) { c.write_all(&[5, 0xff])?; return Err(bad()); }
        c.write_all(&[5, 0])?;
    }
    let mut r = [0u8; 4];
    c.read_exact(&mut r)?;
    let host = match r[3] {
        1 => { let mut a = [0u8; 4]; c.read_exact(&mut a)?; IpAddr::from(a).to_string() }
        4 => { let mut a = [0u8; 16]; c.read_exact(&mut a)?; IpAddr::from(a).to_string() }
        3 => { c.read_exact(&mut n)?; let mut a = vec![0u8; n[0] as usize]; c.read_exact(&mut a)?; String::from_utf8(a).map_err(|_| bad())? }
        _ => return Err(bad()),
    };
    let mut p = [0u8; 2];
    c.read_exact(&mut p)?;
    let port = u16::from_be_bytes(p);
    if r[1] == 3 { return Ok((host, port, named, true)); }
    if r[1] != 1 { c.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0])?; return Err(bad()); } // no connections from outside
    target(&joined(&host, port), None).map(|(h, p)| (h, p, named, false)).ok_or_else(bad)
}

fn reach(host: &str, port: u16) -> Result<TcpStream, String> {
    let mut all: Vec<SocketAddr> = (host, port).to_socket_addrs().map_err(|_| format!("{host} was not found."))?.collect();
    all.sort_by_key(|a| a.is_ipv6());
    let mut why = format!("{host} has no address.");
    for a in all.iter().take(4) { match TcpStream::connect_timeout(a, WAIT) { Ok(s) => { let _ = s.set_nodelay(true); return Ok(s); } Err(e) => why = format!("{host} did not answer: {e}") } }
    Err(why)
}
/// The connection to the proxy itself.
fn enter(r: &Route) -> Result<TcpStream, String> { let s = reach(&r.host, r.port)?; if r.kind == Kind::Https { encrypted(s, &r.host) } else { Ok(s) } }

/// Reads only what is there, so nobody waits for one side while the other has something to say.
struct Patient { s: TcpStream, wait: bool }
impl Read for Patient { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { if !self.wait && !ready(&[&self.s], 0)[0] { return Err(io::ErrorKind::WouldBlock.into()); } self.s.read(b) } }
impl Write for Patient { fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.s.write(b) } fn flush(&mut self) -> io::Result<()> { self.s.flush() } }
/// Which of them can be read, or have ended. Waits up to `ms`; -1 is for ever.
#[cfg(windows)]
fn ready(all: &[&TcpStream], ms: i32) -> Vec<bool> {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::*;
    let mut l: Vec<WSAPOLLFD> = all.iter().map(|s| WSAPOLLFD { fd: s.as_raw_socket() as SOCKET, events: POLLRDNORM, revents: 0 }).collect();
    unsafe { WSAPoll(l.as_mut_ptr(), l.len() as u32, ms); }
    l.iter().map(|p| p.revents != 0).collect()
}
#[cfg(unix)]
fn ready(all: &[&TcpStream], ms: i32) -> Vec<bool> {
    use std::os::fd::AsRawFd; let mut l: Vec<libc::pollfd> = all.iter().map(|s| libc::pollfd { fd: s.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
    unsafe { libc::poll(l.as_mut_ptr(), l.len() as _, ms); } l.iter().map(|p| p.revents != 0).collect()
}
/// Windows encrypts and checks who the proxy is. The rest of this file sees an ordinary connection: the near end
/// of a pair inside this program, whose far end is carried over here.
fn encrypted(s: TcpStream, host: &str) -> Result<TcpStream, String> { encrypted_in(s, host, WAIT) }
#[cfg(windows)]
fn greet(p: Patient, host: &str) -> Result<schannel::tls_stream::TlsStream<Patient>, String> {
    use schannel::{schannel_cred::{Direction, SchannelCred}, tls_stream::{Builder, HandshakeError}};
    let cred = SchannelCred::builder().acquire(Direction::Outbound).map_err(|e| e.to_string())?;
    Builder::new().domain(host).connect(cred, p).map_err(|e| match e { HandshakeError::Failure(e) => format!("No safe connection to the proxy: {e}"), _ => "The proxy took too long.".into() })
}
/// The same with a library that comes with the program, and its list of those who may vouch for a server.
#[cfg(unix)]
struct Safe(rustls::StreamOwned<rustls::ClientConnection, Patient>);
#[cfg(unix)]
impl Read for Safe { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { match self.0.read(b) { Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(0), r => r } } }
#[cfg(unix)]
impl Write for Safe { fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.0.write(b) } fn flush(&mut self) -> io::Result<()> { self.0.flush() } }
#[cfg(unix)]
impl Safe { fn get_ref(&self) -> &Patient { self.0.get_ref() } fn get_mut(&mut self) -> &mut Patient { self.0.get_mut() } fn shutdown(&mut self) -> io::Result<()> { self.0.conn.send_close_notify(); self.0.flush() } }
#[cfg(unix)]
#[allow(deprecated)] // newer kinds of keys are not needed to reach a proxy
fn greet(mut p: Patient, host: &str) -> Result<Safe, String> {
    static HOW: std::sync::OnceLock<Arc<rustls::ClientConfig>> = std::sync::OnceLock::new();
    let how = HOW.get_or_init(|| Arc::new(rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().expect("ring knows them").with_root_certificates(webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect::<rustls::RootCertStore>()).with_no_client_auth()));
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|_| "This is not the name of a proxy.")?; let mut c = rustls::ClientConnection::new(how.clone(), name).map_err(|e| e.to_string())?;
    while c.is_handshaking() { c.complete_io(&mut p).map_err(|e| if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) { "The proxy took too long.".into() } else { format!("No safe connection to the proxy: {e}") })?; }
    Ok(Safe(rustls::StreamOwned::new(c, p)))
}
fn encrypted_in(s: TcpStream, host: &str, wait: Duration) -> Result<TcpStream, String> {
    s.set_read_timeout(Some(wait)).and_then(|_| s.set_write_timeout(Some(wait))).map_err(|e| e.to_string())?;
    let mut tls = greet(Patient { s, wait: true }, host)?;
    let pair = || -> io::Result<(TcpStream, TcpStream)> {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let near = TcpStream::connect(l.local_addr()?)?;
        // Somebody else on this computer could be faster than us.
        loop { let (far, who) = l.accept()?; if who == near.local_addr()? { return Ok((near, far)); } }
    };
    let (near, mut far) = pair().map_err(|e| e.to_string())?;
    let _ = (near.set_nodelay(true), far.set_nodelay(true), tls.get_ref().s.set_write_timeout(None), tls.get_ref().s.set_read_timeout(None));
    tls.get_mut().wait = false;
    std::thread::Builder::new().stack_size(256 * 1024).spawn(move || {
        let (mut b, mut open) = (vec![0u8; 32 * 1024], [true, true]); // may the near side still speak, and the proxy?
        while open[1] {
            // Everything that has already arrived first: it may be waiting inside, where no socket tells of it.
            loop { match tls.read(&mut b) { Ok(0) => { open[1] = false; break; } Ok(n) => if far.write_all(&b[..n]).is_err() { open[1] = false; break; }, Err(e) if e.kind() == io::ErrorKind::WouldBlock => break, Err(_) => { open[1] = false; break; } } }
            if !open[1] { break; }
            let r = if open[0] { ready(&[&tls.get_ref().s, &far], -1) } else { ready(&[&tls.get_ref().s], -1) };
            if r.get(1) == Some(&true) { match far.read(&mut b) { Ok(n @ 1..) => if tls.write_all(&b[..n]).and_then(|_| tls.flush()).is_err() { break; }, _ => open[0] = false } }
        }
        let _ = tls.shutdown();
        let _ = far.shutdown(Shutdown::Both);
    }).map_err(|e| e.to_string())?;
    Ok(near)
}

/// Through the tunnel: the connection begins at our address in it, so Windows can not send it another way.
#[cfg(windows)]
fn bound(from: &str, to: SocketAddr) -> Result<TcpStream, String> {
    use std::os::windows::io::FromRawSocket;
    use windows_sys::Win32::Networking::WinSock::*;
    let (Ok(IpAddr::V4(from)), SocketAddr::V4(to)) = (from.parse(), to) else { return Err("OpenVPN is not connected yet.".into()) };
    let at = |ip: Ipv4Addr, port: u16| SOCKADDR_IN { sin_family: AF_INET, sin_port: port.to_be(), sin_addr: IN_ADDR { S_un: IN_ADDR_0 { S_addr: u32::from_ne_bytes(ip.octets()) } }, sin_zero: [0; 8] };
    unsafe {
        let h = socket(AF_INET as i32, SOCK_STREAM, IPPROTO_TCP);
        if h == INVALID_SOCKET { return Err(io::Error::last_os_error().to_string()); }
        let s = TcpStream::from_raw_socket(h as _); // closes it whatever happens
        let (a, b, len) = (at(from, 0), at(*to.ip(), to.port()), size_of::<SOCKADDR_IN>() as i32);
        if bind(h, (&a as *const SOCKADDR_IN).cast(), len) != 0 { return Err("The OpenVPN tunnel is gone.".into()); }
        s.set_nonblocking(true).map_err(|e| e.to_string())?;
        if connect(h, (&b as *const SOCKADDR_IN).cast(), len) != 0 && WSAGetLastError() != WSAEWOULDBLOCK { return Err(format!("{} did not answer: {}", to.ip(), io::Error::last_os_error())); }
        let mut p = WSAPOLLFD { fd: h, events: POLLWRNORM, revents: 0 };
        if WSAPoll(&mut p, 1, WAIT.as_millis() as i32) != 1 || p.revents & (POLLERR | POLLHUP) != 0 { return Err(format!("{} did not answer.", to.ip())); }
        s.set_nonblocking(false).map_err(|e| e.to_string())?;
        let _ = s.set_nodelay(true);
        Ok(s)
    }
}
#[cfg(unix)]
fn bound(from: &str, to: SocketAddr) -> Result<TcpStream, String> {
    use std::os::fd::FromRawFd; let (Ok(IpAddr::V4(from)), SocketAddr::V4(to)) = (from.parse(), to) else { return Err("OpenVPN is not connected yet.".into()) };
    let at = |ip: Ipv4Addr, port: u16| { let mut a: libc::sockaddr_in = unsafe { std::mem::zeroed() }; a.sin_family = libc::AF_INET as _; a.sin_port = port.to_be(); a.sin_addr.s_addr = u32::from_ne_bytes(ip.octets()); a };
    unsafe {
        let h = libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0); if h < 0 { return Err(io::Error::last_os_error().to_string()); }
        libc::fcntl(h, libc::F_SETFD, libc::FD_CLOEXEC); let s = TcpStream::from_raw_fd(h); // closes it whatever happens
        let (a, b, len) = (at(from, 0), at(*to.ip(), to.port()), size_of::<libc::sockaddr_in>() as libc::socklen_t);
        if libc::bind(h, (&a as *const libc::sockaddr_in).cast(), len) != 0 { return Err("The OpenVPN tunnel is gone.".into()); }
        s.set_nonblocking(true).map_err(|e| e.to_string())?;
        if libc::connect(h, (&b as *const libc::sockaddr_in).cast(), len) != 0 && io::Error::last_os_error().raw_os_error() != Some(libc::EINPROGRESS) { return Err(format!("{} did not answer: {}", to.ip(), io::Error::last_os_error())); }
        let mut p = libc::pollfd { fd: h, events: libc::POLLOUT, revents: 0 };
        if libc::poll(&mut p, 1, WAIT.as_millis() as i32) != 1 || p.revents & (libc::POLLERR | libc::POLLHUP) != 0 { return Err(format!("{} did not answer.", to.ip())); }
        s.set_nonblocking(false).map_err(|e| e.to_string())?; let _ = s.set_nodelay(true); Ok(s)
    }
}
/// Names are asked for inside the tunnel too, so nobody nearby sees them.
fn looked_up(from: &str, host: &str) -> Result<Ipv4Addr, String> {
    if let Ok(a) = host.parse() { return Ok(a); }
    if host.contains(':') { return Err("This tunnel only knows IPv4.".into()); }
    let mut last = format!("{host} was not found.");
    for server in [[1, 1, 1, 1], [9, 9, 9, 9]] {
        let ask = || -> io::Result<Option<Ipv4Addr>> {
            let mut s = bound(from, (server, 53).into()).map_err(io::Error::other)?;
            s.set_read_timeout(Some(WAIT))?;
            let q = question(host).ok_or(io::ErrorKind::InvalidInput)?;
            s.write_all(&[&(q.len() as u16).to_be_bytes()[..], &q].concat())?;
            let mut n = [0u8; 2];
            s.read_exact(&mut n)?;
            let mut a = vec![0u8; u16::from_be_bytes(n) as usize];
            s.read_exact(&mut a)?;
            Ok(address(&a))
        };
        match ask() { Ok(Some(a)) => return Ok(a), Ok(None) => return Err(last), Err(e) => last = e.to_string() }
    }
    Err(last)
}
fn question(host: &str) -> Option<Vec<u8>> {
    let mut q = vec![0x57, 0x49, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for l in host.split('.') { if l.is_empty() || l.len() > 63 { return None; } q.push(l.len() as u8); q.extend(l.bytes()); }
    q.extend([0, 0, 1, 0, 1]);
    Some(q)
}
/// The first address in an answer.
fn address(a: &[u8]) -> Option<Ipv4Addr> {
    let two = |i: usize| Some(u16::from_be_bytes([*a.get(i)?, *a.get(i + 1)?]) as usize);
    let past = |mut i: usize| loop { match *a.get(i)? as usize { 0 => return Some(i + 1), n if n >= 0xc0 => return Some(i + 2), n => i += n + 1 } };
    let mut i = 12;
    for _ in 0..two(4)? { i = past(i)? + 4; }
    for _ in 0..two(6)? { i = past(i)?; let n = two(i + 8)?; if two(i)? == 1 && n == 4 { let v = a.get(i + 10..i + 14)?; return Some(Ipv4Addr::new(v[0], v[1], v[2], v[3])); } i += 10 + n; }
    None
}
/// Opens a connection to `host` the way `route` says.
pub fn dial(route: Option<&Route>, app: &str, host: &str, port: u16) -> Result<TcpStream, String> {
    let Some(r) = route else { return reach(host, port) };
    if r.kind == Kind::Wire { return looked_up(&r.host, host).and_then(|ip| bound(&r.host, (ip, port).into())).map_err(|e| e.replace("OpenVPN", "WireGuard")); }
    if r.kind == Kind::Ovpn { return bound(&r.host, (looked_up(&r.host, host)?, port).into()); }
    if r.kind == Kind::Card {
        let from = lan::card_ip(&r.host).ok_or_else(|| format!("{} is not connected.", r.host))?.to_string();
        // Names of a company are only known to the servers that its VPN has told Windows.
        let ip = match looked_up(&from, host) { Ok(ip) => ip, Err(e) => (host, port).to_socket_addrs().ok().and_then(|mut l| l.find_map(|a| match a.ip() { IpAddr::V4(a) => Some(a), _ => None })).ok_or(e)? }; return bound(&from, (ip, port).into()).map_err(|e| e.replace("OpenVPN", "VPN"));
    }
    let mut s = enter(r)?;
    let wait = if r.kind == Kind::Tor { LONG_WAIT } else { WAIT };
    let said = |e: io::Error| if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) { "The proxy took too long.".to_string() } else { format!("The proxy ended the connection: {e}") };
    s.set_read_timeout(Some(wait)).and_then(|_| s.set_write_timeout(Some(wait))).map_err(said)?;
    match r.kind {
        // Tor gives every name its own way through the network, so two apps can not be told to be one person.
        Kind::Tor => { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); app.hash(&mut h); socks_ask(&mut s, host, port, &format!("app{:x}", h.finish()), "x") }
        Kind::Socks => socks_ask(&mut s, host, port, &r.user, &r.password),
        Kind::Socks4 => socks4_ask(&mut s, host, port, &r.user),
        _ => http_ask(&mut s, r, host, port),
    }.map_err(|e| if let Some(m) = e.get_ref() { m.to_string() } else { said(e) })?;
    Ok(s)
}
/// The certificate was checked before, so any answer is one of the real page. Many good proxies get a 403 there, because too many people use them.
fn answered(b: &[u8; 12]) -> bool { b.starts_with(b"HTTP/1.") && b[8] == b' ' && b[9..].iter().all(u8::is_ascii_digit) }
/// Ordinary pages of four different houses. Some proxies only let the well-known test pages through and refuse everything else
/// (seen on 31 December 2026), so these are what counts.
pub const PAGES: [&str; 4] = ["www.wikipedia.org", "github.com", "api.ipify.org", "www.microsoft.com"];
const PICKY: &str = "This server only opens some sites";
/// Does the internet come through this way? With none: does it come at all? Pages are asked with encryption, because a proxy or a tunnel can take
/// a connection and never bring anything back, or bring plain pages and open the encrypted ones. Two ordinary pages have to come: one may be blocked where the server is.
pub fn reaches(route: Option<&Route>) -> Result<(), String> {
    fn page(route: Option<&Route>, host: &str, path: &str) -> Result<(), String> {
        let bad = |e: io::Error| e.to_string(); let mut t = encrypted(dial(route, "check", host, 443)?, host)?; t.set_read_timeout(Some(WAIT)).map_err(bad)?;
        t.write_all(format!("HEAD {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes()).map_err(bad)?;
        let mut b = [0u8; 12]; t.read_exact(&mut b).map_err(|_| "Nothing came back.".to_string())?; if answered(&b) { Ok(()) } else { Err("Another page answered.".into()) }
    }
    // All at once: a dead way is found out in the time of one.
    let (hosts, path, need): (&[&'static str], _, _) = if route.is_some() { (&PAGES, "/", 2) } else { (&["cp.cloudflare.com", "www.gstatic.com"], "/generate_204", 1) };
    let (say, hear) = std::sync::mpsc::channel(); for host in hosts.iter().copied() { let (say, route) = (say.clone(), route.cloned()); std::thread::spawn(move || { let _ = say.send(page(route.as_ref(), host, path)); }); } drop(say);
    let (mut why, mut good, mut refused) = (String::from("Nothing came back."), 0, 0); while let Ok(r) = hear.recv() { match r { Ok(()) => { good += 1; if good == need { return Ok(()); } } Err(e) => { if e.starts_with("The proxy answered 4") || e.contains("does not allow") { refused += 1; } why = e; } } }
    Err(if refused > 1 && !why.contains("name or password") { format!("{PICKY}.") } else { why })
}
/// Does this proxy work, and does it leave encrypted connections alone? Asks a page made for such checks.
/// Windows checks who answers, so a proxy that opens the encryption is found out. `page`: an ordinary one, or none for the page of the checks.
pub fn proves(kind: Kind, ip: Ipv4Addr, port: u16, page: Option<&str>, wait: Duration) -> Result<(), String> {
    let (host, path) = page.map_or(("cp.cloudflare.com", "/generate_204"), |p| (p, "/"));
    let bad = |e: io::Error| e.to_string();
    let mut s = TcpStream::connect_timeout(&(ip, port).into(), wait).map_err(bad)?;
    s.set_read_timeout(Some(wait)).and_then(|_| s.set_write_timeout(Some(wait))).map_err(bad)?;
    let r = Route { id: String::new(), kind, host: ip.to_string(), port, user: String::new(), password: String::new(), only: false, apps: HashSet::new(), places: Places::default() };
    match kind { Kind::Socks => socks_ask(&mut s, host, 443, "", ""), Kind::Socks4 => socks4_ask(&mut s, host, 443, ""), Kind::Http => http_ask(&mut s, &r, host, 443), _ => return Err("not a proxy".into()) }.map_err(bad)?;
    let mut t = encrypted_in(s, host, wait)?;
    t.set_read_timeout(Some(wait)).map_err(bad)?;
    t.write_all(format!("HEAD {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes()).map_err(bad)?;
    let mut b = [0u8; 12];
    t.read_exact(&mut b).map_err(bad)?;
    if answered(&b) { Ok(()) } else { Err("wrong answer".into()) }
}
fn socks_ask(s: &mut TcpStream, host: &str, port: u16, user: &str, password: &str) -> io::Result<()> {
    let no = |m: &str| Err(io::Error::other(m.to_string()));
    s.write_all(if user.is_empty() { &[5, 1, 0] } else { &[5, 2, 0, 2] })?;
    let mut two = [0u8; 2];
    s.read_exact(&mut two)?;
    match two {
        [5, 0] => {}
        [5, 2] if !user.is_empty() => {
            if user.len() > 255 || password.len() > 255 { return no("The name or password is too long for SOCKS5."); }
            let mut m = vec![1, user.len() as u8]; m.extend(user.bytes()); m.push(password.len() as u8); m.extend(password.bytes());
            s.write_all(&m)?;
            s.read_exact(&mut two)?;
            if two[1] != 0 { return no("The proxy did not accept the name or password."); }
        }
        [5, _] => return no("The proxy wants a name and password."),
        _ => return no("This is not a SOCKS5 proxy."),
    }
    // Names are not looked up here: the proxy does it, so nobody nearby sees them.
    let mut m = vec![5, 1, 0];
    match host.parse::<IpAddr>() { Ok(IpAddr::V4(a)) => { m.push(1); m.extend(a.octets()); } Ok(IpAddr::V6(a)) => { m.push(4); m.extend(a.octets()); } Err(_) => { m.push(3); m.push(host.len() as u8); m.extend(host.bytes()); } }
    m.extend(port.to_be_bytes());
    s.write_all(&m)?;
    let mut r = [0u8; 4];
    s.read_exact(&mut r)?;
    let more = match r[3] { 4 => 16, 3 => { let mut n = [0u8; 1]; s.read_exact(&mut n)?; n[0] as usize } _ => 4 };
    if r[1] != 0 { return no(match r[1] { 2 => "The proxy does not allow this.", 3 | 4 => "The proxy can not reach this server.", 5 => "The server refused the connection.", 6 => "The server took too long.", _ => "The proxy could not connect." }); }
    s.read_exact(&mut vec![0u8; more + 2])
}
/// The older version. Names are sent along (4a), so the proxy looks them up.
fn socks4_ask(s: &mut TcpStream, host: &str, port: u16, user: &str) -> io::Result<()> {
    let ip = host.parse::<Ipv4Addr>().ok();
    let mut m = vec![4, 1];
    m.extend(port.to_be_bytes());
    m.extend(ip.map_or([0, 0, 0, 1], |a| a.octets()));
    m.extend(user.bytes().filter(|b| *b != 0));
    m.push(0);
    if ip.is_none() { m.extend(host.bytes()); m.push(0); }
    s.write_all(&m)?;
    let mut r = [0u8; 8];
    s.read_exact(&mut r)?;
    match (r[0], r[1]) { (0, 90) => Ok(()), (0, 91) => Err(io::Error::other("The proxy can not reach this server.")), (0, 92 | 93) => Err(io::Error::other("The proxy did not accept the user.")), _ => Err(io::Error::other("This is not a SOCKS4 proxy.")) }
}
fn login(r: &Route) -> String { if r.user.is_empty() { String::new() } else { format!("Proxy-Authorization: Basic {}\r\n", base64(format!("{}:{}", r.user, r.password).as_bytes())) } }
fn http_ask(s: &mut TcpStream, r: &Route, host: &str, port: u16) -> io::Result<()> {
    let to = joined(host, port);
    s.write_all(format!("CONNECT {to} HTTP/1.1\r\nHost: {to}\r\n{}\r\n", login(r)).as_bytes())?;
    let a = head(s, vec![])?;
    match a.split(' ').nth(1).unwrap_or("") { "200" => Ok(()), "407" => Err(io::Error::other("The proxy did not accept the name or password.")), c => Err(io::Error::other(format!("The proxy answered {}.", if c.len() == 3 { c } else { "something else" }))) }
}
fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; (0..4).map(move |i| if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }) }).collect()
}

#[cfg(test)]
mod tests {
    /// A way that takes connections and brings nothing is not "connected".
    #[test]
    fn silent_ways_are_found() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let port = l.local_addr().unwrap().port(); std::thread::spawn(move || for c in l.incoming().flatten() { drop(c); });
        let way = |port| Route { id: "x".into(), kind: Kind::Socks, host: "127.0.0.1".into(), port, user: String::new(), password: String::new(), only: false, apps: Default::default(), places: Places::read("").unwrap() };
        assert!(reaches(Some(&way(port))).is_err()); assert!(reaches(Some(&way(1))).is_err());
    }
    /// The same through a way that works, and without one.
    #[test]
    #[ignore]
    fn working_ways_are_found() {
        let way = |name: String| Route { id: "x".into(), kind: Kind::Card, host: name, port: 0, user: String::new(), password: String::new(), only: false, apps: Default::default(), places: Places::read("").unwrap() };
        let ways: Vec<_> = crate::win::lan::cards().into_iter().filter(|c| c.2.is_some()).map(|c| reaches(Some(&way(c.0)))).collect(); println!("{ways:?}"); assert!(ways.iter().any(|w| w.is_ok())); assert!(reaches(None).is_ok());
    }
    #[test]
    fn knows_the_places() {
        let p = |t: &str, h: &str| super::Places::read(t).unwrap().fits(h); assert!(p("", "a.example") && p("10.0.0.0/8", "10.9.8.7") && !p("10.0.0.0/8", "11.0.0.1") && !p("10.0.0.0/8", "a.example") && p("example.com", "www.example.com") && p("*.example.com", "example.com") && !p("example.com", "notexample.com"));
        assert!(!p("-example.com", "www.example.com") && p("-example.com", "other.org") && !p("10.0.0.0/8 -10.1.0.0/16", "10.1.2.3") && p("10.0.0.0/8 -10.1.0.0/16", "10.2.2.3") && p("0.0.0.0/0", "9.9.9.9") && p("fd00::/8", "fd12::1") && !p("fd00::/8", "2001::1") && p("192.0.2.1", "192.0.2.1") && !p("192.0.2.1", "192.0.2.2"));
        for bad in ["10.0.0.0/33", "a b/c", "12", "-", "ex ample!"] { assert!(super::Places::read(bad).is_err(), "{bad}"); }
    }
    use super::*;
    /// A server that answers with its name and what it was asked.
    fn origin(name: &'static str) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || for c in l.incoming() { let mut c = c.unwrap(); std::thread::spawn(move || { let h = head(&mut c, vec![]).unwrap(); let b = format!("{name}|{h}"); let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{b}", b.len()).as_bytes()); }); });
        p
    }
    /// A SOCKS5 proxy with a password that brings everything to one server.
    fn socks(to: u16) -> (u16, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let (p, seen) = (l.local_addr().unwrap().port(), Arc::new(Mutex::new(vec![])));
        let log = seen.clone();
        std::thread::spawn(move || for c in l.incoming() { let (mut c, log) = (c.unwrap(), log.clone()); std::thread::spawn(move || {
            let mut b = [0u8; 4]; c.read_exact(&mut b).unwrap(); assert_eq!(b, [5, 2, 0, 2]); c.write_all(&[5, 2]).unwrap();
            let mut n = [0u8; 2]; c.read_exact(&mut n).unwrap(); let mut u = vec![0u8; n[1] as usize]; c.read_exact(&mut u).unwrap(); c.read_exact(&mut n[..1]).unwrap(); let mut w = vec![0u8; n[0] as usize]; c.read_exact(&mut w).unwrap();
            if w != b"secret" { c.write_all(&[1, 1]).unwrap(); return; } c.write_all(&[1, 0]).unwrap();
            c.read_exact(&mut b).unwrap(); assert_eq!(b[3], 3); c.read_exact(&mut n[..1]).unwrap(); let mut h = vec![0u8; n[0] as usize + 2]; c.read_exact(&mut h).unwrap(); h.truncate(h.len() - 2);
            log.lock().unwrap().push(String::from_utf8(h).unwrap()); c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
            let mut o = TcpStream::connect(("127.0.0.1", to)).unwrap(); let (mut c2, mut o2) = (c.try_clone().unwrap(), o.try_clone().unwrap()); std::thread::spawn(move || { let _ = io::copy(&mut c2, &mut o2); }); let _ = io::copy(&mut o, &mut c); let _ = c.shutdown(Shutdown::Both);
        }); });
        (p, seen)
    }
    fn say(port: u16, m: &str) -> String { let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap(); c.set_read_timeout(Some(Duration::from_secs(5))).unwrap(); c.write_all(m.as_bytes()).unwrap(); let mut o = vec![]; let mut b = [0u8; 4096]; while let Ok(n @ 1..) = c.read(&mut b) { o.extend(&b[..n]); if String::from_utf8_lossy(&o).contains("\r\n\r\n\r\n") { break; } } String::from_utf8_lossy(&o).into() }
    fn route(port: u16, password: &str, only: bool, apps: &[&str]) -> Route { Route { id: "p".into(), kind: Kind::Socks, host: "127.0.0.1".into(), port, user: "me".into(), password: password.into(), only, apps: apps.iter().map(|a| a.to_string()).collect(), places: Default::default() } }

    #[test]
    fn sends_each_app_its_way() {
        let (o, far) = (origin("near"), origin("far"));
        let (p, seen) = socks(far);
        let app = Arc::new(Mutex::new("a.exe".to_string()));
        let a = app.clone();
        let r = Relay::with(Arc::new(move |_| (7, vec![a.lock().unwrap().clone()]))).unwrap();
        r.routes(vec![route(p, "secret", true, &["a.exe"])]);
        // The chosen app goes through the proxy, which looks up the name itself.
        let ask = format!("GET http://nowhere.invalid:{o}/x?y HTTP/1.1\r\nHost: nowhere.invalid\r\nProxy-Connection: keep-alive\r\n\r\n");
        let t = say(r.port(), &ask);
        assert!(t.contains("far|GET /x?y HTTP/1.1") && t.contains("Connection: close") && !t.contains("Proxy-Connection"), "{t}");
        assert_eq!(*seen.lock().unwrap(), ["nowhere.invalid"]);
        // Another app goes straight, also with CONNECT.
        *app.lock().unwrap() = "b.exe".into();
        let t = say(r.port(), &format!("CONNECT 127.0.0.1:{o} HTTP/1.1\r\n\r\nGET /z HTTP/1.1\r\n\r\n"));
        assert!(t.starts_with("HTTP/1.1 200") && t.contains("near|GET /z"), "{t}");
        // A proxy that refuses must not make the app go straight.
        *app.lock().unwrap() = "a.exe".into();
        r.routes(vec![route(p, "wrong", true, &["a.exe"])]);
        let t = say(r.port(), &ask);
        assert!(t.starts_with("HTTP/1.1 502") && t.contains("name or password"), "{t}");
        // All except the chosen ones.
        r.routes(vec![route(p, "secret", false, &["a.exe"])]);
        assert!(say(r.port(), &format!("GET http://127.0.0.1:{o}/ HTTP/1.1\r\n\r\n")).contains("near|"));
        // Not in circles, no nonsense, and the script is there.
        assert!(say(r.port(), &format!("CONNECT 127.0.0.1:{} HTTP/1.1\r\n\r\n", r.port())).contains("circles"));
        assert!(say(r.port(), "GET /etc HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 400"));
        assert!(say(r.port(), "GET /whoisthere.pac HTTP/1.1\r\n\r\n").contains(&format!("PROXY 127.0.0.1:{}", r.port())));
        std::thread::sleep(Duration::from_millis(100));
        let c = r.carried();
        assert!(c.iter().any(|c| c.pid == 7 && c.app == "a.exe" && c.remote == "nowhere.invalid" && c.rx > 50), "{c:?}");
        assert!(r.trips().iter().any(|t| !t.error.is_empty()) && r.trips().iter().all(|t| !t.open));
    }
    #[test]
    fn helpers_name_the_profile() {
        let (o, far) = (origin("near"), origin("far"));
        let (p, _) = socks(far);
        let r = Relay::with(Arc::new(|_| (7, vec!["helper.exe".into()]))).unwrap();
        r.key("word".into());
        r.routes(vec![route(p, "secret", true, &["a.exe"])]);
        let ask = |user: &str, word: &str| -> io::Result<String> {
            let mut c = TcpStream::connect(("127.0.0.1", r.port()))?;
            c.set_read_timeout(Some(Duration::from_secs(5)))?;
            socks_ask(&mut c, "x.invalid", o, user, word)?;
            c.write_all(b"GET /h HTTP/1.1\r\n\r\n")?;
            let mut b = [0u8; 4096];
            let mut t = String::new();
            while !t.ends_with("\r\n\r\n\r\n") && !t.contains("far|") { let n = c.read(&mut b)?; if n == 0 { break; } t += &String::from_utf8_lossy(&b[..n]); }
            Ok(t)
        };
        assert!(ask("p", "word").unwrap().contains("far|GET /h"));
        assert!(ask("p", "wrong").unwrap_err().to_string().contains("name or password"));
        assert!(ask("off", "word").unwrap_err().to_string().contains("does not allow")); // a profile that is off: never straight
    }
    /// The start of an encrypted connection to this name, only with what matters here.
    fn hello(name: &str) -> Vec<u8> {
        let n = name.len() as u16; let mut x = vec![0, 0]; x.extend((n + 5).to_be_bytes()); x.extend((n + 3).to_be_bytes()); x.push(0); x.extend(n.to_be_bytes()); x.extend(name.bytes());
        let mut b = vec![3, 3]; b.extend([7u8; 32]); b.push(0); b.extend([0, 2, 0x13, 1, 1, 0]); b.extend((x.len() as u16).to_be_bytes()); b.extend(x);
        let mut h = vec![1, 0]; h.extend((b.len() as u16).to_be_bytes()); h.extend(b); let mut r = vec![22, 3, 1]; r.extend((h.len() as u16).to_be_bytes()); r.extend(h); r
    }
    /// A free proxy that says nothing the first two times: the app does not notice, and the proxy hears the name and not the address.
    #[test]
    fn a_shaky_proxy_is_asked_again() {
        assert_eq!(server_name(&hello("api.example.org")).as_deref(), Some("api.example.org")); assert_eq!((server_name(&hello("1.2.3.4")), server_name(&hello("a.b\r\nc")), server_name(b"GET / HTTP/1.1\r\n\r\n")), (None, None, None)); for n in 0..60 { assert!(server_name(&hello("a.example")[..n]).is_none()); }
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let p = l.local_addr().unwrap().port(); let heard = Arc::new(Mutex::new(vec![])); let log = heard.clone();
        std::thread::spawn(move || for (i, c) in l.incoming().enumerate() { let (mut c, log) = (c.unwrap(), log.clone()); std::thread::spawn(move || { let h = head(&mut c, vec![]).unwrap(); log.lock().unwrap().push(h.split(' ').nth(1).unwrap().to_string()); if i == 0 { return; } c.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap(); if i == 1 { return; } let mut b = [0u8; 500]; let n = c.read(&mut b).unwrap(); c.write_all(&[b"echo", &b[..n]].concat()).unwrap(); std::thread::sleep(Duration::from_secs(1)); }); });
        let r = Relay::with(Arc::new(|_| (7, vec!["helper.exe".into()]))).unwrap(); r.key("word".into()); r.routes(vec![Route { kind: Kind::Http, ..route(p, "", true, &["a.exe"]) }]);
        let mut c = TcpStream::connect(("127.0.0.1", r.port())).unwrap(); c.set_read_timeout(Some(Duration::from_secs(8))).unwrap(); socks_ask(&mut c, "93.184.215.14", 443, "p", "word").unwrap(); let h = hello("api.example.org"); c.write_all(&h).unwrap();
        let mut b = vec![0u8; h.len() + 4]; c.read_exact(&mut b).unwrap(); assert_eq!(b, [b"echo", &h[..]].concat()); assert_eq!(*heard.lock().unwrap(), ["api.example.org:443", "93.184.215.14:443", "api.example.org:443"]);
        let t = &r.trips()[0]; assert!(t.error.is_empty() && t.rx == h.len() as u64 + 4 && t.tx == h.len() as u64, "{t:?}"); assert!(!r.stuck("p"));
    }
    /// As an app that is led here from outside: it only gives addresses. Asks for pages one way and the other, and for a name by UDP.
    /// cargo test -p whoisthere-core -- --ignored --nocapture pages_come_through_free_servers
    #[test] #[ignore = "asks the internet"]
    fn pages_come_through_free_servers() {
        const PAGES: [&str; 5] = ["www.bbc.com", "www.google.com", "www.python.org", "pcpiper.qudslab.com", "www.reddit.com"]; let ips: Vec<String> = PAGES.iter().map(|p| (*p, 443).to_socket_addrs().unwrap().find(|a| a.is_ipv4()).unwrap().ip().to_string()).collect();
        fn page(s: TcpStream, host: &str) -> bool { let Ok(mut t) = encrypted_in(s, host, Duration::from_secs(15)) else { return false }; let _ = t.set_read_timeout(Some(WAIT)); let mut b = [0u8; 12]; t.write_all(format!("HEAD / HTTP/1.1\r\nHost: {host}\r\nUser-Agent: curl/8\r\nConnection: close\r\n\r\n").as_bytes()).is_ok() && t.read_exact(&mut b).is_ok() && answered(&b) }
        let (mut not, mut sums) = (vec![], [0, 0, 0]); let from = std::time::Instant::now();
        while not.len() < 4 && from.elapsed().as_secs() < 45 {
            let t = std::time::Instant::now(); let s = match crate::free::pick(None, true, None, &not, None) { Ok(s) => s, Err(e) => { println!("{e}"); break; } }; not.push(s.host.clone()); let took = t.elapsed();
            let way = Route { id: "p".into(), kind: s.kind, host: s.host.clone(), port: s.port, user: String::new(), password: String::new(), only: true, apps: Default::default(), places: Default::default() }; let r = Relay::with(Arc::new(|_| (7, vec!["x".into()]))).unwrap(); r.key("word".into()); r.routes(vec![way.clone()]); let port = r.port();
            let led = |i: usize| { let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap(); c.set_read_timeout(Some(WAIT)).unwrap(); socks_ask(&mut c, &ips[i], 443, "p", "word").is_ok() && page(c, PAGES[i]) }; let bare = |i: usize| dial(Some(&way), "x", &ips[i], 443).is_ok_and(|c| page(c, PAGES[i]));
            let all = |f: &(dyn Fn(usize) -> bool + Sync)| std::thread::scope(|s| (0..5).map(|i| s.spawn(move || f(i) as usize)).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).sum::<usize>()); let (a, b) = (all(&bare) + all(&bare), all(&led) + all(&led)); sums = [sums[0] + a, sums[1] + b, sums[2] + 10];
            let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap(); c.set_read_timeout(Some(WAIT)).unwrap(); let word = |c: &mut TcpStream, m: &[u8], n: usize| { c.write_all(m).unwrap(); let mut b = vec![0u8; n]; c.read_exact(&mut b).unwrap(); b }; word(&mut c, &[5, 1, 2], 2); word(&mut c, b"\x01\x01p\x04word", 2); let a2 = word(&mut c, &[5, 3, 0, 1, 0, 0, 0, 0, 0, 0], 10); let u = std::net::UdpSocket::bind("127.0.0.1:0").unwrap(); u.set_read_timeout(Some(WAIT)).unwrap();
            let q = [&[0, 0, 0, 1, 8, 8, 8, 8, 0, 53][..], &question("api.ipify.org").unwrap()].concat(); let t = std::time::Instant::now(); u.send_to(&q, ("127.0.0.1", u16::from_be_bytes([a2[8], a2[9]]))).unwrap(); let mut b2 = [0u8; 2000]; let name = u.recv(&mut b2).ok().and_then(|n| address(&b2[10..n]));
            println!("{:?} {} picked in {took:.1?}: before {a} of 10, now {b} of 10, a name by UDP: {} in {:.1?}", s.kind, s.country, name.is_some(), t.elapsed());
        }
        println!("before {}, now {} of {}", sums[0], sums[1], sums[2]);
    }
    /// A proxy that refuses ordinary sites is no internet, whatever it does with the test pages.
    #[test]
    fn a_picky_proxy_is_not_connected() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || for c in l.incoming() { let mut c = c.unwrap(); let _ = head(&mut c, vec![]); let _ = c.write_all(b"HTTP/1.1 403 Forbidden\r\n\r\n"); });
        assert!(reaches(Some(&Route { kind: Kind::Http, ..route(p, "", true, &[]) })).unwrap_err().contains("only opens some sites"));
    }
    /// PCPIPER_WAY=<address>:<port of an HTTP proxy that only opens test pages>
    #[test] #[ignore = "needs such a proxy"]
    fn a_real_picky_proxy_is_found() {
        let w: SocketAddr = std::env::var("PCPIPER_WAY").unwrap().parse().unwrap(); let IpAddr::V4(ip) = w.ip() else { panic!() }; println!("test page: {:?}", proves(Kind::Http, ip, w.port(), None, WAIT));
        let r = reaches(Some(&Route { kind: Kind::Http, host: ip.to_string(), ..route(w.port(), "", true, &[]) })); println!("ordinary pages: {r:?}"); assert!(r.is_err());
    }
    #[test]
    fn finds_the_app_of_a_connection() {
        let o = origin("near");
        let r = Relay::start().unwrap();
        assert!(say(r.port(), &format!("GET http://127.0.0.1:{o}/ HTTP/1.1\r\n\r\n")).contains("near|"));
        assert_eq!(r.trips()[0].app, std::env::current_exe().unwrap().to_string_lossy().to_lowercase());
    }
    #[test]
    fn older_socks_and_names_in_a_tunnel() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || { let (mut c, _) = l.accept().unwrap(); let mut b = [0u8; 21]; c.read_exact(&mut b).unwrap(); c.write_all(&[0, 90, 0, 0, 0, 0, 0, 0, b'k']).unwrap(); b });
        let r = Route { kind: Kind::Socks4, ..route(p, "", true, &[]) };
        let mut s = dial(Some(&r), "a", "example.x", 80).unwrap();
        let mut k = [0u8; 1];
        s.read_exact(&mut k).unwrap();
        assert_eq!((&t.join().unwrap()[..], k), (&b"\x04\x01\x00\x50\x00\x00\x00\x01me\x00example.x\x00"[..], *b"k"));
        assert_eq!(question("a.bc").unwrap()[12..], [1, b'a', 2, b'b', b'c', 0, 0, 1, 0, 1]);
        let mut a = question("a.bc").unwrap(); a[7] = 2;
        a.extend([0xc0, 12, 0, 5, 0, 1, 0, 0, 0, 9, 0, 2, 0xc0, 12]); // an alias first
        a.extend([0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 9, 0, 4, 10, 0, 0, 7]);
        assert_eq!((address(&a), address(&a[..20])), (Some(Ipv4Addr::new(10, 0, 0, 7)), None));
        // Bound to an address: works inside this computer, and says so when there is no tunnel.
        let o = origin("near");
        assert!(bound("127.0.0.1", ([127, 0, 0, 1], o).into()).is_ok());
        assert!(dial(Some(&Route { kind: Kind::Ovpn, host: String::new(), ..r }), "a", "1.2.3.4", 80).unwrap_err().contains("not connected"));
    }
    #[test]
    fn small_things() {
        assert_eq!((base64(b"me:pw"), base64(b"a"), base64(b"")), ("bWU6cHc=".into(), "YQ==".into(), String::new()));
        assert_eq!(target("[::1]:80", None), Some(("::1".into(), 80)));
        assert_eq!(target("Example.com.", Some(80)), Some(("example.com".into(), 80)));
        assert!(target("a b:1", None).is_none() && target("x:0", None).is_none() && target("x\r\ny:1", None).is_none());
    }
}
