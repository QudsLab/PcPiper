// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The first word to our server: PcPiper is here, in this version. The server says that it is ready, notes this computer,
//! and gives a pass; only with it is it asked about addresses. While it is away it only hears a small question that says
//! nothing about this computer, ever more seldom, until it says that it is ready.
use crate::*;
use std::time::Instant;
use whoisthere_core::win::fetch;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
/// While the server is ready, it hears the first word again so often.
const OFTEN: u64 = 15 * MINUTE;
/// What the server said the last time. No time: it is not ready, or was not asked yet.
#[derive(Default)]
struct Known { since: Option<Instant>, ip: bool, pass: String }
static KNOWN: Mutex<Known> = Mutex::new(Known { since: None, ip: false, pass: String::new() });
static AGAIN: AtomicBool = AtomicBool::new(false);
fn known<T>(f: impl FnOnce(&mut Known) -> T) -> T { f(&mut KNOWN.lock().unwrap_or_else(|e| e.into_inner())) }

/// How long to wait for the next question, when the server has been away for so many seconds.
fn pause(away: u64) -> u64 { if away < 10 * MINUTE { MINUTE } else if away < HOUR { 5 * MINUTE } else if away < DAY { 10 * MINUTE } else { HOUR } }
/// Up to a fifth more, so not all computers come back in the same second.
fn apart(secs: u64) -> Duration { Duration::from_secs_f64(secs as f64 * (1.0 + fetch::random::<1>().map_or(0, |b| b[0]) as f64 / 1275.0)) }

pub fn ready() -> bool { known(|k| k.since.is_some()) }
/// Some: the server is ready and knows this computer. None inside: it has nothing about addresses now.
pub fn pass() -> Option<Option<String>> { known(|k| k.since.map(|_| k.ip.then(|| k.pass.clone()))) }
/// As if the server had said it.
#[cfg(test)]
pub fn say(pass: &str) { known(|k| *k = Known { since: Some(Instant::now()), ip: true, pass: pass.into() }); }
/// The server did not answer any more.
pub fn lost() { known(|k| *k = Known::default()); }
/// The pass is not good any more, or something about the person changed.
pub fn again() { AGAIN.store(true, Relaxed); }

fn away() -> bool { !matches!(fetch::ask("GET", &format!("{}/api/v1/ready", account::site()), "", ""), Ok((200, t)) if serde_json::from_str::<Value>(&t).is_ok_and(|v| v["ready"] == true)) }
/// Who gave no name says only the version and the system.
fn first() -> bool {
    let mut v = report::alive(0); if let Some(o) = v.as_object_mut() { o.remove("errors"); }
    let a = match sealed::post("/api/v1/init", "", &v, v["id"].is_object()) {
        Ok(a) => a,
        // Too many ask it at once. It is there, and the pass it gave is good for days: the next time will do.
        Err(e) if e.contains("answered 429") => return known(|k| { if k.since.is_some() { k.since = Some(Instant::now()); } k.since.is_some() }),
        Err(_) => return false
    }; if a["ready"] != true { return false; }
    let pass = a["pass"].as_str().filter(|p| !p.is_empty() && p.len() <= 256 && p.bytes().all(|b| b.is_ascii_graphic())).unwrap_or("");
    known(|k| *k = Known { since: Some(Instant::now()), ip: a["ip"] == true && !pass.is_empty(), pass: pass.into() }); guest::heard(&a); true
}
/// Nothing goes before the first page was answered, and nothing when all of it is turned off.
fn may() -> bool { !guest::waits() && (report::hello() || whose::on()) }

/// Where the waiting stands: away since when, the next question, and the last first word.
#[derive(Default)]
struct Wait { away: Option<Instant>, next: Option<Instant>, last: Option<Instant> }
impl Wait {
    fn turn(&mut self) {
        let now = Instant::now(); let past = |t: Option<Instant>, s: u64| t.is_none_or(|t| now.duration_since(t).as_secs() >= s);
        if !may() { lost(); *self = Wait { last: self.last, ..Wait::default() }; return; }
        // Asked for once more: not at once again and again, whatever the server says.
        if AGAIN.load(Relaxed) && past(self.last, MINUTE) { AGAIN.store(false, Relaxed); lost(); self.next = None; }
        // Every 15 minutes it says that it is still here, and hears whether the server is ready for addresses.
        if known(|k| k.since.is_some_and(|t| now.duration_since(t).as_secs() < OFTEN)) || self.next.is_some_and(|t| now < t) { return; }
        if self.away.is_none() || !away() { self.last = Some(now); if first() { if self.away.take().is_some() { report::note("info", "The server is ready again"); report::SOON.store(true, Relaxed); } self.next = None; return; } }
        lost(); let since = *self.away.get_or_insert_with(|| { report::note("info", "The server is not ready"); now }); self.next = Some(Instant::now() + apart(pause(since.elapsed().as_secs())));
    }
}
/// As long as the program is open.
pub fn resume() { let mut w = Wait::default(); std::thread::sleep(Duration::from_secs(3)); loop { let _ = report::safely(|| w.turn()); std::thread::sleep(Duration::from_secs(2)); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asks_ever_more_seldom() {
        // Every question from the moment the server went away, over two days.
        let (mut t, mut l) = (0, vec![]); while t < 2 * DAY { t += pause(t); l.push(t); } let between = |a: u64, b: u64| l.iter().filter(|t| **t > a && **t <= b).count();
        assert_eq!((l[0], between(0, 600), between(600, HOUR), between(HOUR, DAY), between(DAY, 2 * DAY)), (60, 10, 10, 138, 24)); assert!((0..500).map(|_| apart(300).as_secs_f64()).all(|s| (300.0..=360.0).contains(&s)));
    }
    /// Against the website itself, running on this computer.
    /// PCPIPER_DATA=<empty folder> PCPIPER_SITE=http://127.0.0.1:<port> cargo test -p pcpiper-native -- --ignored the_website_is_ready
    #[test] #[ignore]
    fn the_website_is_ready() {
        assert!(account::site().starts_with("http://127.0.0.1:") && std::env::var_os("PCPIPER_DATA").is_some()); let mut w = Wait::default(); w.turn(); assert!(!ready()); assert!(!away());
        guest::answer(&json!({ "name": "Quiet Otter 42", "all": true })).unwrap(); w.turn(); assert!(ready() && w.away.is_none()); let p = pass().unwrap().unwrap(); assert!(p.len() > 8);
        let v = whose::one("8.8.8.8", true).unwrap(); println!("{v}"); assert!(v["data"].is_object());
        // Another pass is refused; then the first word goes once more and it works again.
        say("not-a-pass"); assert!(whose::one("1.1.1.1", true).is_err()); w.last = None; w.turn(); assert!(ready() && pass().unwrap().unwrap() != "not-a-pass"); assert!(whose::one("1.1.1.1", true).unwrap()["data"].is_object());
        // Who has no name is welcome too.
        guest::answer(&json!("forget")).unwrap(); w.last = None; w.turn(); assert!(ready() && whose::one("9.9.9.9", true).unwrap()["data"].is_object()); backend::close();
    }
    /// PCPIPER_DATA=<empty folder> PCPIPER_SITE=http://127.0.0.1:<port> cargo test -p pcpiper-native -- --ignored waits_until_the_server_is_ready
    #[test] #[ignore]
    fn waits_until_the_server_is_ready() {
        use std::{io::{Read, Write}, net::TcpListener, sync::Arc}; let site = std::env::var("PCPIPER_SITE").unwrap(); assert!(std::env::var_os("PCPIPER_DATA").is_some()); let host = TcpListener::bind(site.trim_start_matches("http://")).unwrap(); let got: Arc<Mutex<Vec<(String, Value)>>> = Default::default(); let up: Arc<Mutex<(u32, u32, bool)>> = Arc::new(Mutex::new((503, 200, true)));
        { let (got, up) = (got.clone(), up.clone()); std::thread::spawn(move || for s in host.incoming() { let mut s = s.unwrap(); let (mut b, mut c) = (vec![], [0; 65536]); let (path, v): (String, Value) = loop { let n = s.read(&mut c).unwrap(); if n == 0 { break Default::default(); } b.extend(&c[..n]); let t = String::from_utf8_lossy(&b).into_owned(); if let Some((h, v)) = t.split_once("\r\n\r\n") { let path: String = h.split(' ').nth(1).unwrap().into(); if h.starts_with("GET") { break (path, Value::Null); } if let Ok(v) = serde_json::from_str(v) { break (path, v); } } };
            let d = if v.is_null() { v } else { sealed::opened(&path, &v) }; got.lock().unwrap().push((path.clone(), d.clone())); let (code, ips, ip) = *up.lock().unwrap();
            let (code, a) = if path == "/api/v1/ip" { (if d["pass"] == "pass-1" { ips } else { 401 }, json!({ "ips": [{ "ip": d["ips"][0], "owner": "Example Cloud" }] })) } else { (code, json!({ "ready": true, "ip": ip, "pass": "pass-1" })) }; let a = a.to_string(); write!(s, "HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len()).unwrap(); }); }
        let take = || std::mem::take(&mut *got.lock().unwrap()); let paths = || take().into_iter().map(|x| x.0).collect::<Vec<_>>(); let mut w = Wait::default(); let soon = |w: &mut Wait| { w.next = None; w.last = None; };
        // Before the first page is answered nothing goes at all, and no address either.
        w.turn(); assert!(take().is_empty()); guest::answer(&json!({ "name": "Quiet Otter 42", "all": true })).unwrap(); assert!(whose::one("8.8.8.8", true).is_err() && take().is_empty());
        // Away: one first word, then only the small question, and not before its time.
        w.turn(); let l = take(); assert!(l.len() == 1 && l[0].0 == "/api/v1/init" && l[0].1["name"] == "Quiet Otter 42" && l[0].1["id"].is_object() && l[0].1["errors"].is_null()); w.turn(); assert!(take().is_empty() && !ready());
        let left = w.next.unwrap().duration_since(Instant::now()).as_secs(); assert!((55..=72).contains(&left)); soon(&mut w); w.turn(); let l = take(); assert_eq!(l, [("/api/v1/ready".to_string(), Value::Null)]); assert!(whose::one("8.8.8.8", true).is_err() && take().is_empty());
        // It says yes: the first word follows, and only then an address with the pass.
        up.lock().unwrap().0 = 200; soon(&mut w); w.turn(); assert_eq!(paths(), ["/api/v1/ready", "/api/v1/init"]); assert!(ready() && report::SOON.swap(false, Relaxed)); w.turn(); assert!(take().is_empty());
        assert_eq!(whose::one("8.8.8.8", true).unwrap()["data"]["owner"], "Example Cloud"); let l = take(); assert_eq!((l.len(), &l[0].1), (1, &json!({ "v": 2, "ips": ["8.8.8.8"], "count": true, "pass": "pass-1" })));
        // The pass ended: a new first word, but not twice in a minute. A broken server: back to waiting.
        up.lock().unwrap().1 = 401; assert!(whose::one("1.1.1.1", true).is_err()); take(); w.turn(); assert!(take().is_empty()); w.last = None; w.turn(); assert_eq!(paths(), ["/api/v1/init"]); up.lock().unwrap().1 = 500; assert!(whose::one("1.1.1.1", true).is_err() && !ready());
        // Too many ask at once: the pass stays, and it is not taken for away.
        *up.lock().unwrap() = (200, 200, true); soon(&mut w); w.turn(); take(); assert!(ready()); up.lock().unwrap().0 = 429; known(|k| k.since = Instant::now().checked_sub(Duration::from_secs(OFTEN + 1))); w.turn(); assert_eq!(paths(), ["/api/v1/init"]); assert!(ready() && w.away.is_none() && pass().unwrap().as_deref() == Some("pass-1")); w.turn(); assert!(take().is_empty());
        *up.lock().unwrap() = (200, 500, true); lost();
        // Ready, but nothing about addresses: known, and none is sent.
        up.lock().unwrap().2 = false; soon(&mut w); w.turn(); take(); assert!(ready() && whose::one("1.1.1.1", true).is_err() && take().is_empty());
        // All of it is turned off: silence.
        guest::answer(&json!({ "all": false })).unwrap(); keep("hello", &json!(false)); soon(&mut w); w.turn(); assert!(take().is_empty() && !ready()); backend::close();
    }
}
