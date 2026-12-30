// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Tunnels from the internet to a program on this computer, with cloudflared of Cloudflare. It is a program of its own without a
//! window. Whoever has the address of a tunnel reaches only the one program it was made for, and only as long as the tunnel runs.
use crate::{parts, win, Res};
use serde::Serialize;
use serde_json::Value;
use std::{collections::{HashMap, VecDeque}, io::{BufRead, BufReader, Read, Write}, net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex, MutexGuard}, time::{Duration, Instant}};

const EXE: &str = if cfg!(windows) { "cloudflared.exe" } else { "cloudflared" };
/// The one that was fetched, or one that is installed already.
pub fn program() -> Option<PathBuf> {
    if let Some(p) = parts::inside(parts::Id::Cloud, EXE) { return Some(p); }
    #[cfg(debug_assertions)] if let Some(p) = std::env::var_os("PCPIPER_CLOUDFLARED") { return Some(p.into()); }
    let near = ["ProgramFiles", "ProgramFiles(x86)"].into_iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join("cloudflared")); let way = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    near.chain(way).filter(|d| d.is_absolute()).map(|d| d.join(EXE)).find(|p| p.is_file())
}

/// Where a tunnel leads to, from what a person writes: "3000", "localhost:3000" or a whole address. Only this computer and its own network.
pub fn target(s: &str) -> Res<String> {
    let s = s.trim().trim_end_matches('/'); if let Ok(p) = s.parse::<u16>() { if p > 0 { return Ok(format!("http://localhost:{p}")); } }
    let (how, rest) = s.split_once("://").unwrap_or(("http", s)); const HINT: &str = "Write a port like 3000, or an address like localhost:3000."; if !["http", "https"].contains(&how) || rest.is_empty() || rest.contains(['/', '@', ' ', '?', '#']) { return Err(HINT.into()); }
    let (host, port) = match rest.rsplit_once(':') { Some((h, p)) => (h, p.parse::<u16>().ok().filter(|p| *p > 0).ok_or(HINT)?), None => (rest, if how == "https" { 443 } else { 80 }) };
    let near = host.eq_ignore_ascii_case("localhost") || host.parse::<Ipv4Addr>().is_ok_and(|i| i.is_loopback() || i.is_private()); if !near { return Err("A tunnel can only lead to this computer or to a device of your own network.".into()); }
    Ok(format!("{how}://{}:{port}", host.to_lowercase()))
}
/// Who may come in, one address or "*@example.com" after another.
pub fn guests(s: &str) -> Res<Vec<String>> {
    let l: Vec<String> = s.split([',', ';', ' ', '\n']).map(|m| m.trim().to_lowercase()).filter(|m| !m.is_empty()).collect(); if l.len() > 50 { return Err("At most 50 addresses.".into()); }
    for m in &l { let ok = m.split_once('@').is_some_and(|(a, b)| !a.is_empty() && !a.starts_with('-') && b.contains('.') && !b.contains('@') && m.chars().all(|c| c.is_ascii_alphanumeric() || "@.-_+*".contains(c))); if !ok { return Err(format!("“{m}” is no e-mail address.").into()); } } Ok(l)
}
/// The token of a tunnel, also out of the whole command that Cloudflare shows.
pub fn token(s: &str) -> Res<String> { s.split_whitespace().rev().find(|w| w.len() > 60 && w.len() < 4000 && w.starts_with("eyJ") && w.chars().all(|c| c.is_ascii_alphanumeric() || "+/=-_".contains(c))).map(Into::into).ok_or_else(|| "This is not the token of a tunnel. Cloudflare shows it when you create one, it begins with eyJ.".into()) }

/// Somebody opened something through the tunnel.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Visit { pub ts: i64, pub how: String, pub path: String, pub code: u16, pub ip: String, pub country: String, pub agent: String, #[serde(skip)] ray: String }
/// How a tunnel stands.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Seen { /** Its addresses in the internet, and where each leads to. */ pub urls: Vec<(String, String)>, /** Ways that are open to Cloudflare. */ pub ways: u32, pub asked: u64, pub failed: u64, pub now: u32, pub visits: VecDeque<Visit>, /** Requests in every two seconds, the oldest first. */ pub line: VecDeque<u32>, /** What went wrong last. */ pub error: String, /** It has ended. */ pub over: bool, pub pid: u32, pub since: i64 }
const VISITS: usize = 200; const LINE: usize = 150;

pub enum Way { /** To this address, for these people or for all. */ Quick(String, Vec<String>), /** One that was made in the account of the person. */ Own(String) }
pub struct Tunnel { seen: Arc<Mutex<Seen>>, stop: Arc<AtomicBool>, thread: Option<std::thread::JoinHandle<()>> }
fn lock(m: &Mutex<Seen>) -> MutexGuard<'_, Seen> { m.lock().unwrap_or_else(|e| e.into_inner()) }

fn command(exe: &Path, dir: &Path, port: u16, way: &Way) -> Res<Command> {
    // A file of settings that the person has for something else would get in the way.
    std::fs::create_dir_all(dir)?; let file = dir.join("settings.yml"); std::fs::write(&file, "no-autoupdate: true\n")?;
    let mut c = Command::new(exe); for (k, _) in std::env::vars_os() { if k.to_string_lossy().starts_with("TUNNEL_") { c.env_remove(k); } }
    c.arg("tunnel").arg("--config").arg(&file).args(["--no-autoupdate", "--loglevel", "debug", "--output", "json", "--metrics", &format!("127.0.0.1:{port}")]);
    match way { Way::Quick(to, only) => { c.args(["--url", to]); if to.starts_with("https:") { c.arg("--no-tls-verify"); } for m in only { c.args(["--allowed-mail", m]); } } Way::Own(token) => { c.env("TUNNEL_TOKEN", token).arg("run"); } }
    Ok(c)
}

impl Tunnel {
    pub fn start(dir: &Path, way: Way) -> Res<Tunnel> { Self::start_with(&program().ok_or("cloudflared is not here yet.")?, dir, way) }
    fn start_with(exe: &Path, dir: &Path, way: Way) -> Res<Tunnel> {
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port(); let mut c = command(exe, dir, port, &way)?; c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        let (seen, stop) = (Arc::new(Mutex::new(Seen { since: crate::now(), ..Default::default() })), Arc::new(AtomicBool::new(false))); let (tell, begun) = std::sync::mpsc::channel(); let (s, e) = (seen.clone(), stop.clone()); let quick = if let Way::Quick(to, _) = &way { Some(to.clone()) } else { None };
        // One thread has the program from its start to its end, because Linux ends the program together with the thread that began it.
        let thread = std::thread::Builder::new().name("tunnel".into()).spawn(move || {
            let mut child = match bound(&mut c) { Ok(c) => { let _ = tell.send(Ok(())); c } Err(e) => { let _ = tell.send(Err(e.to_string())); return; } }; lock(&s).pid = child.0.id();
            if let Some(out) = child.0.stderr.take() { let (s, to) = (s.clone(), quick.clone()); std::thread::spawn(move || { let mut r = BufReader::new(out); let mut l = vec![]; while { l.clear(); (&mut r).take(256 * 1024).read_until(b'\n', &mut l).is_ok_and(|n| n > 0) } { read(&mut lock(&s), &String::from_utf8_lossy(&l), to.as_deref(), crate::now()); } }); }
            let (mut next, mut last) = (Instant::now(), None::<u64>);
            loop {
                if e.load(Relaxed) { break; } if !matches!(child.0.try_wait(), Ok(None)) { std::thread::sleep(Duration::from_millis(100)); let mut s = lock(&s); s.over = true; s.ways = 0; if s.error.is_empty() { s.error = "cloudflared ended.".into(); } break; }
                if Instant::now() >= next { next = Instant::now() + Duration::from_secs(2);
                    if let Some(to) = quick.as_ref().filter(|_| lock(&s).urls.is_empty()) { if let Some(u) = page(port, "/quicktunnel").and_then(|t| address(&t)) { lock(&s).urls = vec![(u, to.clone())]; } }
                    if let Some(m) = page(port, "/metrics").map(|t| numbers(&t)) { let v = |k: &str| m.get(k).copied().unwrap_or(0.0); let mut s = lock(&s); s.asked = v("cloudflared_tunnel_total_requests") as u64; s.failed = v("cloudflared_tunnel_request_errors") as u64; s.now = v("cloudflared_tunnel_concurrent_requests_per_tunnel") as u32; s.ways = v("cloudflared_tunnel_ha_connections") as u32; let n = s.asked.saturating_sub(last.unwrap_or(s.asked)); last = Some(s.asked); s.line.push_back(n as u32); if s.line.len() > LINE { s.line.pop_front(); } } }
                std::thread::sleep(Duration::from_millis(100));
            }
        })?;
        match begun.recv() { Ok(Ok(())) => Ok(Tunnel { seen, stop, thread: Some(thread) }), Ok(Err(e)) => Err(format!("cloudflared did not start: {e}").into()), Err(_) => Err("cloudflared did not start.".into()) }
    }
    pub fn seen(&self) -> Seen { lock(&self.seen).clone() }
    pub fn forget(&self) { lock(&self.seen).visits.clear(); }
}
impl Drop for Tunnel { fn drop(&mut self) { self.stop.store(true, Relaxed); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

/// A program that ends whenever this one does, also when this one is killed: nobody may stay reachable without knowing it.
struct Bound(Child, #[cfg(windows)] #[allow(dead_code)] Job);
impl Drop for Bound { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
#[cfg(windows)] struct Job(isize);
#[cfg(windows)] impl Drop for Job { fn drop(&mut self) { unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0 as _); } } }
#[cfg(windows)]
fn bound(c: &mut Command) -> std::io::Result<Bound> {
    use win::CommandExt; use windows_sys::Win32::System::JobObjects::*; use std::os::windows::io::AsRawHandle;
    unsafe {
        let j = CreateJobObjectW(std::ptr::null(), std::ptr::null()); if j.is_null() { return Err(std::io::Error::last_os_error()); } let j = Job(j as isize);
        let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed(); i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE; if SetInformationJobObject(j.0 as _, JobObjectExtendedLimitInformation, (&i as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32) == 0 { return Err(std::io::Error::last_os_error()); }
        let b = Bound(c.creation_flags(0x0800_0000).spawn()?, j); if AssignProcessToJobObject(b.1.0 as _, b.0.as_raw_handle() as _) == 0 { return Err(std::io::Error::last_os_error()); } Ok(b)
    }
}
#[cfg(unix)]
fn bound(c: &mut Command) -> std::io::Result<Bound> {
    #[cfg(target_os = "linux")] unsafe { use std::os::unix::process::CommandExt; c.pre_exec(|| { if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 { return Err(std::io::Error::last_os_error()); } Ok(()) }); }
    let _ = win::folder; Ok(Bound(c.spawn()?))
}

/// One line of what cloudflared writes. Of a request only what is shown is taken: no cookies, no keys, nothing after a question mark.
fn read(s: &mut Seen, line: &str, to: Option<&str>, now: i64) {
    let line = line.trim(); let Ok(v) = serde_json::from_str::<Value>(line) else { if !line.is_empty() && !line.starts_with(['{', '\t']) && (s.urls.is_empty() || line.contains("rror")) { s.error = short(line); } return };
    let text = |k: &str| v[k].as_str().unwrap_or(""); let msg = text("message"); let ray = text("cfRay");
    if let (Some(to), true) = (to, s.urls.is_empty()) { if let Some(u) = address(msg) { s.urls = vec![(u, to.into())]; s.error.clear(); } }
    if msg == "Updated to new configuration" { if let Ok(c) = serde_json::from_str::<Value>(text("config")) { s.urls = c["ingress"].as_array().into_iter().flatten().filter_map(|i| Some((format!("https://{}{}", i["hostname"].as_str().filter(|h| host(h))?, i["path"].as_str().filter(|p| p.starts_with('/') && p.chars().all(|c| c.is_ascii_graphic())).unwrap_or("")), i["service"].as_str().unwrap_or("").chars().take(120).collect()))).take(50).collect(); } }
    if msg == "Registered tunnel connection" { s.error.clear(); }
    if v["headers"].is_object() {
        let head = |k: &str| v["headers"].as_object().and_then(|h| h.iter().find(|(n, _)| n.eq_ignore_ascii_case(k))).and_then(|(_, v)| v[0].as_str().or(v.as_str())).unwrap_or("").chars().filter(|c| !c.is_control()).take(300).collect::<String>();
        s.visits.push_front(Visit { ts: now, how: msg.split(' ').next().unwrap_or("").chars().filter(|c| c.is_ascii_alphabetic()).take(10).collect(), path: text("path").chars().filter(|c| !c.is_control()).take(200).collect(), code: 0, ip: head("Cf-Connecting-Ip").parse::<std::net::IpAddr>().map(|i| i.to_string()).unwrap_or_default(), country: Some(head("Cf-Ipcountry")).filter(|c| c.len() == 2 && c != "XX" && c.chars().all(|c| c.is_ascii_uppercase())).unwrap_or_default(), agent: agent(&head("User-Agent")), ray: ray.into() }); s.visits.truncate(VISITS); return;
    }
    if let Some(code) = msg.get(..3).and_then(|c| c.parse::<u16>().ok()).filter(|c| (100..600).contains(c) && !ray.is_empty()) { if let Some(x) = s.visits.iter_mut().find(|x| x.ray == ray) { x.code = code; } if code < 500 { s.error.clear(); } return; }
    if matches!(text("level"), "error" | "fatal") {
        let why = text("error"); let why = if why.is_empty() { msg } else { why }; if why.is_empty() || why.contains("context canceled") { return; }
        s.error = if why.contains("connectex") || why.contains("connection refused") { format!("Nothing answers at {}. Is the program running?", why.split("dial tcp ").nth(1).and_then(|r| r.split(": ").next()).filter(|a| a.len() < 60).unwrap_or("this port")) } else { short(why) };
        if let Some(x) = s.visits.iter_mut().find(|x| !ray.is_empty() && x.ray == ray && x.code == 0) { x.code = 502; }
    }
}
fn short(s: &str) -> String { s.chars().filter(|c| !c.is_control()).take(220).collect() }
fn host(h: &str) -> bool { h.contains('.') && h.len() < 254 && h.chars().all(|c| c.is_ascii_alphanumeric() || ".-*".contains(c)) }
/// The address of a quick tunnel, wherever it stands in a text.
fn address(t: &str) -> Option<String> { let i = t.find(".trycloudflare.com")?; let name: String = t[..i].chars().rev().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<Vec<_>>().into_iter().rev().collect(); (!name.is_empty() && name != "api").then(|| format!("https://{name}.trycloudflare.com")) }
/// The browser or program of a visitor, in one word.
fn agent(a: &str) -> String {
    if a.is_empty() { return String::new(); } let on = [("iPhone", "iPhone"), ("iPad", "iPad"), ("Android", "Android"), ("Windows", "Windows"), ("Mac OS", "macOS"), ("Linux", "Linux")].into_iter().find(|w| a.contains(w.0)).map(|w| w.1);
    let what = [("Edg/", "Edge"), ("OPR/", "Opera"), ("Firefox/", "Firefox"), ("Chrome/", "Chrome"), ("CriOS/", "Chrome"), ("Safari/", "Safari")].into_iter().find(|w| a.contains(w.0)).map_or_else(|| a.split(['/', ' ']).next().unwrap_or("").chars().take(30).collect::<String>(), |w| w.1.into()); match on { Some(o) => format!("{what} on {o}"), None => what }
}
fn page(port: u16, path: &str) -> Option<String> {
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(500)).ok()?; s.set_read_timeout(Some(Duration::from_secs(1))).ok()?; s.write_all(format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let mut t = vec![]; s.take(1 << 20).read_to_end(&mut t).ok()?; Some(String::from_utf8_lossy(&t).split_once("\r\n\r\n")?.1.into())
}
/// Each number by its name; those that are told apart by labels are added up.
fn numbers(t: &str) -> HashMap<String, f64> { let mut m = HashMap::new(); for l in t.lines().filter(|l| !l.starts_with('#')) { if let Some((k, v)) = l.rsplit_once(' ') { if let Ok(v) = v.parse::<f64>() { *m.entry(k.split('{').next().unwrap_or("").to_string()).or_default() += v; } } } m }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leads_only_to_the_own_network() {
        for (a, b) in [("3000", "http://localhost:3000"), (" localhost:8080/ ", "http://localhost:8080"), ("https://127.0.0.1:8443", "https://127.0.0.1:8443"), ("192.168.0.5", "http://192.168.0.5:80")] { assert_eq!(target(a).unwrap(), b); }
        for a in ["", "0", "70000", "example.com:80", "http://8.8.8.8", "file:///c:/", "localhost:3000/x", "a@localhost:1", "--url", "localhost:x"] { assert!(target(a).is_err(), "{a}"); }
        assert_eq!(guests("A@example.com, *@example.org").unwrap(), ["a@example.com", "*@example.org"]); assert!(guests("").unwrap().is_empty() && guests("--x").is_err() && guests("-a@b.c").is_err() && guests("nobody").is_err());
        let t = format!("eyJ{}", "aB3".repeat(40)); assert_eq!(token(&format!("cloudflared.exe service install {t}")).unwrap(), t); assert!(token("eyJshort").is_err() && token("").is_err());
    }
    #[test]
    fn reads_what_it_writes() {
        let mut s = Seen::default(); let go = |s: &mut Seen, l: &str| read(s, l, Some("http://localhost:3000"), 7);
        go(&mut s, r#"{"level":"info","message":"|  https://blue-sky-one.trycloudflare.com   |"}"#); assert_eq!(s.urls, [("https://blue-sky-one.trycloudflare.com".into(), "http://localhost:3000".into())]);
        go(&mut s, r#"{"level":"debug","cfRay":"r1","host":"h","path":"/shop","headers":{"Cf-Connecting-Ip":["203.0.113.9"],"Cf-Ipcountry":["BD"],"Cookie":["secret=1"],"User-Agent":["Mozilla/5.0 (Windows NT 10.0) Chrome/140 Safari/537"]},"message":"GET http://h/shop?key=secret HTTP/1.1"}"#);
        assert_eq!((s.visits[0].how.as_str(), s.visits[0].path.as_str(), s.visits[0].ip.as_str(), s.visits[0].country.as_str(), s.visits[0].agent.as_str(), s.visits[0].code), ("GET", "/shop", "203.0.113.9", "BD", "Chrome on Windows", 0)); assert!(!serde_json::to_string(&s).unwrap().contains("secret"));
        go(&mut s, r#"{"level":"debug","cfRay":"r1","message":"200 OK"}"#); assert_eq!(s.visits[0].code, 200);
        go(&mut s, r#"{"level":"error","cfRay":"r2","error":"Unable to reach the origin service: dial tcp 127.0.0.1:3000: connectex: No connection could be made"}"#); assert_eq!(s.error, "Nothing answers at 127.0.0.1:3000. Is the program running?");
        read(&mut s, r#"{"level":"info","version":1,"config":"{\"ingress\":[{\"hostname\":\"app.example.com\",\"service\":\"http://localhost:8080\"},{\"service\":\"http_status:404\"}]}","message":"Updated to new configuration"}"#, None, 7); assert_eq!(s.urls, [("https://app.example.com".into(), "http://localhost:8080".into())]);
        let m = numbers("# HELP x\ncloudflared_tunnel_total_requests 12\ncloudflared_tunnel_response_by_code{status_code=\"200\"} 5\ncloudflared_tunnel_response_by_code{status_code=\"404\"} 2\n"); assert_eq!((m["cloudflared_tunnel_total_requests"], m["cloudflared_tunnel_response_by_code"]), (12.0, 7.0)); assert_eq!((address("{\"hostname\":\"\"}"), address("https://api.trycloudflare.com")), (None, None));
    }
    /// `PCPIPER_CLOUDFLARED` is the program: a stand-in, or the real one, which then opens a tunnel for a moment.
    #[test] #[ignore]
    fn opens_and_closes() {
        let d = std::env::temp_dir().join(format!("tunnelrun{}", std::process::id())); let exe = PathBuf::from(std::env::var_os("PCPIPER_CLOUDFLARED").unwrap()); let t = Tunnel::start_with(&exe, &d, Way::Quick("http://localhost:3999".into(), vec![])).unwrap(); let from = Instant::now();
        while from.elapsed().as_secs() < 30 && (t.seen().urls.is_empty() || t.seen().ways == 0) { std::thread::sleep(Duration::from_millis(100)); } let s = t.seen(); println!("{s:?}"); assert!(s.urls[0].0.ends_with(".trycloudflare.com") && s.ways > 0 && !s.over);
        let runs = |pid| win::process::list().iter().any(|p| p.pid == pid); assert!(runs(s.pid)); drop(t); assert!(!runs(s.pid)); let _ = std::fs::remove_dir_all(d);
        assert!(Tunnel::start_with(Path::new("Z:/none/x"), &std::env::temp_dir().join("tunnelnone"), Way::Own("eyJ".into())).is_err());
    }
    #[test]
    fn keeps_the_token_off_the_command() {
        let d = std::env::temp_dir().join(format!("tunnel{}", std::process::id())); let c = command(Path::new("x"), &d, 9, &Way::Own("eyJsecret".into())).unwrap(); let a: Vec<_> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect(); assert!(a.last().unwrap() == "run" && !a.join(" ").contains("secret") && c.get_envs().any(|e| e.0 == "TUNNEL_TOKEN" && e.1.is_some()));
        let c = command(Path::new("x"), &d, 9, &Way::Quick("https://localhost:1".into(), vec!["a@b.c".into()])).unwrap(); let a = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" "); assert!(a.ends_with("--url https://localhost:1 --no-tls-verify --allowed-mail a@b.c"), "{a}"); let _ = std::fs::remove_dir_all(d);
    }
}
