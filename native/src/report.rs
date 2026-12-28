// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What went wrong, written down, and sent to the developer when the person wants that.
//!
//! Every line is cleaned before it is written: names, addresses, folders, servers and keys never reach the file, so they
//! can not be sent either. By itself PcPiper sends only its own mistakes, and only when the setting `reports` is true.
//! With `hello` it says its version and the system once a day, and what `guest` adds to that when the person agreed. A report of the person goes whenever the person sends one.
use crate::*;
use std::{io::Write, net::IpAddr, path::PathBuf, sync::OnceLock, time::Instant};
use whoisthere_core::now;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The file is cut in two when it grows over this, and only the newer part stays beside it.
const MOST: u64 = 192 * 1024;
/// So much of it goes along.
const SENT: usize = 48 * 1024;
const HOUR: Duration = Duration::from_secs(3600);
/// Own mistakes that are sent by themselves, in one day.
const A_DAY: i64 = 3;

// ---------- cleaning
/// Names that are only in this computer.
fn own_names() -> &'static [(String, &'static str)] {
    static L: OnceLock<Vec<(String, &'static str)>> = OnceLock::new();
    L.get_or_init(|| {
        let mut l: Vec<(String, &'static str)> = vec![]; let mut put = |n: String, to| if n.chars().count() > 2 && !l.iter().any(|x| x.0 == n) { l.push((n, to)); };
        for k in ["USERNAME", "USER", "LOGNAME"] { if let Ok(n) = std::env::var(k) { put(n.to_lowercase(), "<you>"); } }
        if let Some(n) = std::env::var_os("USERPROFILE").or(std::env::var_os("HOME")).and_then(|h| PathBuf::from(h).file_name().map(|n| n.to_string_lossy().to_lowercase())) { put(n, "<you>"); }
        put(whoisthere_core::win::perf::computer().to_lowercase(), "<computer>"); l.sort_by_key(|n| std::cmp::Reverse(n.0.len())); l
    })
}
/// Takes a name out wherever it stands as a word of its own, large or small.
fn without(text: &str, name: &str, to: &str) -> String {
    let low = text.to_lowercase(); if low.len() != text.len() { return if low.contains(name) { to.into() } else { text.into() }; }
    let (mut out, mut at) = (String::new(), 0);
    while let Some(i) = low[at..].find(name).map(|i| i + at) {
        let end = i + name.len(); let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        let whole = edge(low[..i].chars().next_back()) && edge(low[end..].chars().next()); out += &text[at..i]; out += if whole { to } else { &text[i..end] }; at = end;
    }
    out + &text[at..]
}
/// One word: an address, a server, a key, or nothing that has to go.
fn hidden(w: &str) -> Option<&'static str> {
    let w = w.trim_matches(|c: char| matches!(c, '.' | ',' | ':' | '\'' | '!' | '?')); if w.len() < 3 { return None; }
    if w.contains("://") || w.contains('@') || w.starts_with("www.") { return Some("<address>"); }
    let port = w.rsplit_once(':').filter(|p| !p.1.is_empty() && p.1.bytes().all(|b| b.is_ascii_digit())); let host = port.map_or(w, |p| p.0).trim_end_matches('/'); let bare = host.split(['%', '/']).next().unwrap_or(host);
    if w.parse::<IpAddr>().is_ok() || bare.parse::<IpAddr>().is_ok() || w.split('%').next().is_some_and(|a| a.parse::<IpAddr>().is_ok()) { return Some("<address>"); }
    if w.starts_with("S-1-") { return Some("<id>"); }
    let hexes = |sep: char| { let p: Vec<&str> = w.split(sep).collect(); p.len() == 6 && p.iter().all(|h| h.len() == 2 && h.bytes().all(|b| b.is_ascii_hexdigit())) }; if hexes(':') || hexes('-') { return Some("<id>"); }
    // Our own files say where a mistake is.
    if [".rs", ".db"].iter().any(|e| host.ends_with(e)) && !host.contains(['/', '\\']) { return None; }
    let l: Vec<&str> = bare.split('.').collect(); let word = |s: &&str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    if l.len() > 1 && l.iter().all(|s| word(&s)) && l.last().is_some_and(|e| e.chars().count() > 1 && !e.chars().any(|c| c.is_ascii_digit())) { return Some("<server>"); }
    (w.len() >= 20 && w.chars().any(|c| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_alphanumeric() || "+/=_-".contains(c))).then_some("<key>")
}
/// Where a folder begins in this line.
fn path_at(l: &str) -> Option<usize> {
    let c: Vec<(usize, char)> = l.char_indices().collect(); let at = |i: usize| c.get(i).map(|c| c.1);
    (0..c.len()).find(|i| { let new = *i == 0 || !c[*i - 1].1.is_alphanumeric(); match c[*i].1 {
        d if d.is_ascii_alphabetic() => new && at(i + 1) == Some(':') && matches!(at(i + 2), Some('\\' | '/')) && at(i + 3) != Some('/'),
        '\\' => new && at(i + 1) == Some('\\'),
        '/' | '~' => (*i == 0 || !matches!(c[*i - 1].1, '/' | ':' | '<' | '>') && new) && (c[*i].1 == '/' || at(i + 1) == Some('/')) && at(i + 1).is_some_and(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '/')), _ => false } }).map(|i| c[i].0)
}
fn line(l: &str) -> String {
    let mut l = l.to_string();
    // What stands in quotes is a name that somebody gave: of an app, a profile, a network.
    for (a, b) in [('“', '”'), ('"', '"'), ('`', '`')] {
        let (mut out, mut rest) = (String::new(), l.as_str());
        while let Some(i) = rest.find(a) { out += &rest[..i]; let after = &rest[i + a.len_utf8()..]; out += "<name>"; match after.find(b) { Some(j) => rest = &after[j + b.len_utf8()..], None => { rest = ""; break; } } }
        l = out + rest;
    }
    // A folder may have spaces in its name, so all of it goes up to the next colon with a space.
    while let Some(i) = path_at(&l) { let end = l[i..].char_indices().skip(3).find(|(j, c)| matches!(c, '<' | '>' | '|' | '*') || *c == ':' && l[i + j + 1..].starts_with(' ')).map_or(l.len(), |e| i + e.0); l = format!("{}<folder>{}", &l[..i], &l[end..]); }
    for (n, to) in own_names() { l = without(&l, n, to); }
    let split = |c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '{' | '}' | '[' | ']' | '<' | '>' | '=' | '|'); let (mut out, mut word) = (String::new(), String::new());
    for c in l.chars().map(Some).chain([None]) { match c { Some(c) if !split(c) => word.push(c), c => { match hidden(&word) { Some(to) => out += to, None => out += &word } word.clear(); if let Some(c) = c { out.push(c); } } } }
    out
}
/// Without anything that tells who somebody is, where they are, or whom they talk to.
pub fn clean(text: &str) -> String { text.lines().take(12).map(line).collect::<Vec<_>>().join(" / ").chars().filter(|c| !c.is_control()).take(600).collect() }

// ---------- writing down
fn file() -> PathBuf { backend::data_dir().join("problems.log") }
/// `2026-12-28 09:41:02`, by the clock of the world.
fn stamp(t: i64) -> String {
    let (d, s) = (t.div_euclid(86400), t.rem_euclid(86400)); let z = d + 719_468; let era = z.div_euclid(146_097); let e = z.rem_euclid(146_097); let y = (e - e / 1460 + e / 36524 - e / 146_096) / 365; let doy = e - (365 * y + y / 4 - y / 100); let m = (5 * doy + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 }; format!("{:04}-{month:02}-{:02} {:02}:{:02}:{:02}", y + era * 400 + (month < 3) as i64, doy - (153 * m + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60)
}
/// `kind`: crash and error are mistakes of PcPiper, failed is what a person was told, info is what it did.
fn add(kind: &str, text: &str) {
    static ONE: Mutex<()> = Mutex::new(()); let _g = ONE.try_lock(); let f = file(); if f.parent().is_none_or(|p| std::fs::create_dir_all(p).is_err()) { return; }
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > MOST) { let _ = std::fs::rename(&f, f.with_extension("old")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(f) { let _ = f.write_all(format!("{} {} {kind} {text}\n", now(), stamp(now())).as_bytes()); }
}
/// The same thing again and again is written once a minute.
pub fn note(kind: &'static str, text: &str) {
    static LAST: Mutex<Vec<(String, Instant)>> = Mutex::new(vec![]); let text = clean(text); if text.is_empty() || example() && std::env::var_os("PCPIPER_SITE").is_none() { return; }
    { let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner()); l.retain(|x| x.1.elapsed() < Duration::from_secs(60)); if l.iter().any(|x| x.0 == text) { return; } l.push((text.clone(), Instant::now())); if l.len() > 60 { l.remove(0); } }
    add(kind, &text);
}
/// From now on nothing goes wrong unseen, whichever part of PcPiper this is.
pub fn watch(part: &'static str) {
    static PART: OnceLock<&str> = OnceLock::new(); if PART.set(part).is_err() { return; }
    let _ = whoisthere_core::TELL.set(|s| note("error", s));
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        let what = i.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| i.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = i.location().map(|l| { let p: Vec<&str> = l.file().split(['/', '\\']).collect(); format!("{}:{}", p[p.len().saturating_sub(4)..].join("/"), l.line()) }).unwrap_or_default();
        add("crash", &format!("[{part}, {}] {place}: {}", std::thread::current().name().unwrap_or("a thread"), clean(&what))); before(i);
    }));
    #[cfg(windows)] unsafe { windows_sys::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(fell)); }
    if !example() { add("info", &format!("[{part}] PcPiper {VERSION} starts")); }
}
/// Something outside of Rust broke, a driver for example. The number and the place in the program are enough to find it.
#[cfg(windows)]
unsafe extern "system" fn fell(i: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    if !i.is_null() { unsafe { let r = (*i).ExceptionRecord; if !r.is_null() { let at = (*r).ExceptionAddress as usize; let base = GetModuleHandleW(std::ptr::null()) as usize; let near = at.wrapping_sub(base); add("crash", &format!("Windows stopped it: 0x{:08x} at {}", (*r).ExceptionCode, if near < 1 << 28 { format!("+0x{near:x}") } else { "a part of the system or a driver".into() })); } } }
    0 // Windows goes on as always
}
/// Does something that may break without taking the rest along.
pub fn safely<T>(f: impl FnOnce() -> T) -> Option<T> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok() }

// ---------- reading
struct Line { at: i64, kind: String, text: String }
fn lines() -> Vec<Line> {
    let f = file(); let mut t = std::fs::read(f.with_extension("old")).unwrap_or_default(); t.extend(std::fs::read(&f).unwrap_or_default());
    String::from_utf8_lossy(&t).lines().filter_map(|l| { let mut p = l.splitn(5, ' '); let at = p.next()?.parse().ok()?; let (d, h, kind) = (p.next()?, p.next()?, p.next()?); Some(Line { at, kind: kind.into(), text: format!("{d} {h} {kind} {}", p.next()?) }) }).collect()
}
fn bad(l: &Line) -> bool { matches!(l.kind.as_str(), "crash" | "error") }
/// The newest lines, as many as may go along. They are cleaned once more, in case an older version wrote them.
fn tail(l: &[Line]) -> Vec<String> { let mut n = 0; let mut o: Vec<String> = l.iter().rev().take(400).map(|l| { let (a, b) = l.text.split_at_checked(20).unwrap_or(("", &l.text)); format!("{a}{}", if l.kind == "crash" { b.into() } else { line(b) }) }).take_while(|s| { n += s.len(); n < SENT }).collect(); o.reverse(); o }

#[cfg(windows)]
pub fn system() -> String {
    use windows_sys::Win32::System::Registry::*; use whoisthere_core::win::{text, wide};
    let get = |k: &str| { let mut t = [0u16; 128]; let mut n = 256u32; unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").as_ptr(), wide(k).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), t.as_mut_ptr().cast(), &mut n); } text(&t) };
    let b = get("CurrentBuildNumber"); format!("Windows {} {} ({b})", if b.parse::<u32>().unwrap_or(0) >= 22000 { 11 } else { 10 }, get("DisplayVersion"))
}
#[cfg(unix)]
pub fn system() -> String { whoisthere_core::win::process::system() }
/// What this computer is, never whose.
fn about() -> Value {
    static SINCE: OnceLock<Instant> = OnceLock::new(); let up = SINCE.get_or_init(Instant::now).elapsed().as_secs() / 60;
    let mut v = json!({ "version": VERSION, "test": cfg!(debug_assertions), "system": system(), "chip": std::env::consts::ARCH, "open_minutes": up, "saves": pcpiper_ui::shell::WEAK.get(), "threads": std::thread::available_parallelism().map_or(0, |n| n.get()), "memory_gb": (whoisthere_core::win::perf::memory().1 as f64 / (1u64 << 30) as f64).round() as u64 });
    if let Ok(Reply::Now(s)) = ask(&Request::Now) {
        v["graphics"] = json!(s.host.cards.iter().map(|c| &c.name).collect::<Vec<_>>());
        v["admin"] = json!(s.traffic == Traffic::On); v["own_memory_mb"] = json!(s.procs.iter().find(|p| p.pid == std::process::id()).map_or(0, |p| p.ram >> 20));
    }
    let l = setting("look"); let dark = is_dark(&l); v["theme"] = json!(theme(&l)); v["dark"] = json!(dark); v
}
/// Exactly what is sent, so it can be shown before.
fn body(kind: &str, topic: &str, words: &str) -> Value { json!({ "v": 1, "kind": kind, "topic": topic, "note": clean(words), "about": about(), "log": tail(&lines()) }) }

// ---------- sending
fn send(path: &str, v: &Value) -> Result<Value, String> {
    // Only the daily word of a guest who agreed is signed with a key that stays.
    sealed::post(&format!("/api/{path}"), "", v, path == "alive" && v["id"].is_object())
}
fn unsent() -> PathBuf { backend::data_dir().join("unsent.json") }
/// On, until the person turns it off in the settings.
fn wanted() -> bool { setting("reports") != false }
/// Once a day: PcPiper says which version it is on which system, and looks for a new one that mends something. Whoever was asked before the two were apart has given one answer for both.
pub fn hello() -> bool { match setting("hello") { Value::Bool(b) => b, _ => wanted() } }
/// What goes once a day. A person who gave no name yet stays unknown: then it is only the version and the system.
pub fn alive(errors: usize) -> Value { let mut v = json!({ "v": 1, "version": VERSION, "system": system(), "chip": std::env::consts::ARCH, "errors": errors }); if let Some(g) = guest::told() { v["v"] = json!(2); for (k, x) in g.as_object().into_iter().flatten() { v[k] = x.clone(); } } v }
/// The next round tells it again, because something about the person changed.
pub fn again() { let mut s = setting("reported"); if s.is_object() { s["alive"] = Value::Null; keep("reported", &s); } }
/// What waits, own mistakes that are new, and once a day a sign of life.
pub fn round() {
    // The person sent this one already; only the server did not take it.
    if let Ok(b) = std::fs::read(unsent()) { let v: Value = serde_json::from_slice(&b).unwrap_or_default(); let old = std::fs::metadata(unsent()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 14 * 86400); if old || !v.is_object() || send("error", &v).is_ok() { let _ = std::fs::remove_file(unsent()); } }
    let (errors, hello) = (wanted(), hello()); if !errors && !hello { return; }
    let (t, day) = (now(), now() / 86400); let mut s = setting("reported"); if !s.is_object() { s = json!({}); }
    let last = s["at"].as_i64().unwrap_or(t - 86400); let n = if s["day"].as_i64() == Some(day) { s["n"].as_i64().unwrap_or(0) } else { 0 }; let new = lines().iter().filter(|l| bad(l) && l.at > last).count();
    if errors && new > 0 && n < A_DAY && send("error", &body("auto", "", "")).is_ok() { s["at"] = json!(t); s["day"] = json!(day); s["n"] = json!(n + 1); keep("reported", &s); }
    if hello && s["alive"].as_i64() != Some(day) {
        let errors = lines().iter().filter(|l| bad(l) && l.at > t - 86400).count(); if let Ok(a) = send("alive", &alive(errors)) { guest::heard(&a); s["alive"] = json!(day); keep("reported", &s); }
        if !cfg!(test) { crate::update::today(day); }
    }
}
/// As long as the program is open.
pub fn resume() { std::thread::sleep(Duration::from_secs(20)); loop { if !guest::waits() { safely(round); } for _ in 0..HOUR.as_secs() / 5 { std::thread::sleep(Duration::from_secs(5)); if SOON.swap(false, Relaxed) { break; } } } }
/// Not in an hour but now: the person agreed just this moment.
pub static SOON: AtomicBool = AtomicBool::new(false);

/// null for the state, {"show": …} for what would go, {"send": …} sends it, {"on": bool} for sending by itself.
pub fn answer(q: &Value) -> Result<Value, String> {
    if let Some(on) = q["on"].as_bool() { keep("reports", &json!(on)); }
    let of = |v: &Value| body("person", v["topic"].as_str().unwrap_or(""), v["note"].as_str().unwrap_or(""));
    if q["show"].is_object() { return Ok(json!({ "text": serde_json::to_string_pretty(&of(&q["show"])).unwrap_or_default() })); }
    if q["send"].is_object() {
        let v = of(&q["send"]); let mut s = setting("reported"); if !s.is_object() { s = json!({}); } s["at"] = json!(now());
        let sent = send("error", &v); if let Err(e) = &sent { note("failed", e); std::fs::write(unsent(), v.to_string()).map_err(|e| format!("The report could not be kept: {e}"))?; }
        keep("reported", &s); return Ok(json!({ "sent": sent.is_ok(), "kept": sent.is_err() }));
    }
    let last = setting("reported")["at"].as_i64().unwrap_or(now() - 86400); Ok(json!({ "new": lines().iter().filter(|l| bad(l) && l.at > last).count() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takes_out_who_and_where() {
        for (a, b) in [
            (r"C:\Users\Some Body\a.txt: The file is gone.", "<folder>: The file is gone."), ("The file /home/some body/x.txt: denied", "The file <folder>: denied"),
            ("example.com could not be reached. Is this computer online?", "<server> could not be reached. Is this computer online?"), ("192.0.2.7:443 answered 500.", "<address> answered 500."), ("to [2001:db8::1]:80 (fe80::1%4)", "to [<address>]:80 (<address>)"),
            ("https://a.example/x?key=1 failed", "<address>=1 failed"), ("“Office” is off, \"My app\" too", "<name> is off, <name> too"), ("mail to me@example.org.", "mail to <address>"), ("S-1-5-21-100-200 and 00:11:22:aa:bb:cc", "<id> and <id>"),
            ("key 0123456789abcdef0123456789abcdef", "key <key>"), ("index out of bounds: the len is 3 but the index is 7", "index out of bounds: the len is 3 but the index is 7"),
            ("called `Option::unwrap()` on a None value", "called <name> on a None value"), ("PcPiper 0.0.2 at 12.5 MB/s, code 0x80070005", "PcPiper 0.0.2 at 12.5 MB/s, code 0x80070005"), (r"\\server\share\x", "<folder>"),
        ] { assert_eq!(clean(a), b, "{a}"); assert_eq!(clean(&clean(a)), b, "twice: {a}"); }
        assert_eq!(without("Anna and anna, not hannah", "anna", "<you>"), "<you> and <you>, not hannah");
        for (n, _) in own_names() { assert!(!clean(&format!("The computer {n} said no")).to_lowercase().contains(n.as_str())); }
    }
    #[test]
    fn knows_the_date() { assert_eq!(stamp(0), "1970-01-01 00:00:00"); assert_eq!(stamp(951_827_696), "2000-02-29 12:34:56"); assert_eq!(stamp(1_798_416_000), "2026-12-28 00:00:00"); }
    /// Alone, with a folder and a website of its own:
    /// PCPIPER_DATA=<empty folder> PCPIPER_SITE=http://127.0.0.1:<port> cargo test -p pcpiper-native -- --ignored sends_only_what_it_may
    #[test] #[ignore]
    fn sends_only_what_it_may() {
        use std::{io::{Read, Write}, net::TcpListener, sync::{atomic::AtomicU32, Arc}};
        let site = std::env::var("PCPIPER_SITE").unwrap(); assert!(std::env::var_os("PCPIPER_DATA").is_some() && lines().is_empty()); let host = TcpListener::bind(site.trim_start_matches("http://")).unwrap(); let code = Arc::new(AtomicU32::new(200)); let got: Arc<Mutex<Vec<(String, Value)>>> = Default::default();
        { let (code, got) = (code.clone(), got.clone()); std::thread::spawn(move || for s in host.incoming() { let mut s = s.unwrap(); let (mut b, mut c) = (vec![], [0; 65536]); loop { let n = s.read(&mut c).unwrap(); b.extend(&c[..n]); let t = String::from_utf8_lossy(&b).into_owned(); let Some((h, body)) = t.split_once("\r\n\r\n") else { continue }; let long: usize = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|n| n.trim().parse().unwrap())).unwrap(); if body.len() < long { continue; } assert!(!h.to_lowercase().contains("cookie") && !h.to_lowercase().contains("authorization")); let path = h.split(' ').nth(1).unwrap(); got.lock().unwrap().push((path.into(), sealed::opened(path, &serde_json::from_str(body).unwrap()))); break; } let _ = write!(s, "HTTP/1.1 {} X\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}", code.load(Relaxed)); }); }
        let take = || std::mem::take(&mut *got.lock().unwrap()); watch("test");
        // Turned off: a mistake is written down, and nothing leaves.
        keep("reports", &json!(false));
        assert!(safely(|| { let l: Vec<u8> = vec![]; l[now() as usize % 3] }).is_none()); note("error", &format!("{}: could not be opened", std::env::current_dir().unwrap().display())); round(); assert!(take().is_empty()); assert_eq!(answer(&Value::Null).unwrap()["new"], 2);
        // Allowed: the mistake once, and once a day that it runs.
        answer(&json!({ "on": true })).unwrap(); round(); let l = take(); assert_eq!(l.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["/api/error", "/api/alive"]); println!("{:#}\n{}", l[0].1, l[1].1);
        let all = l[0].1.to_string().to_lowercase(); assert!(all.contains("index out of bounds") && all.contains("report.rs:") && all.contains("<folder>: could not be opened")); for (n, _) in own_names() { assert!(!all.contains(n.as_str()), "a name of this computer"); } round(); assert!(take().is_empty());
        // Switched off: a new mistake stays here, but the person can still send it. When the server says no it is kept, and goes later.
        keep("hello", &json!(true)); answer(&json!({ "on": false })).unwrap(); again(); round(); assert_eq!(take().iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["/api/alive"], "each has its own switch"); keep("hello", &json!(false)); std::thread::sleep(Duration::from_millis(1100)); note("error", "Another one"); round(); assert!(take().is_empty()); code.store(503, Relaxed);
        let said = answer(&json!({ "send": { "topic": "slow", "note": "It is slow, write to me@example.org" } })).unwrap(); assert_eq!((said["sent"].as_bool(), said["kept"].as_bool()), (Some(false), Some(true))); assert_eq!(take()[0].1["note"], "It is slow, write to <address>");
        code.store(200, Relaxed); round(); let l = take(); assert_eq!((l.len(), l[0].1["kind"].as_str(), l[0].1["topic"].as_str()), (1, Some("person"), Some("slow"))); round(); assert!(take().is_empty()); assert_eq!(answer(&Value::Null).unwrap()["new"], 0);
        // Never more than some of them a day, however much breaks.
        answer(&json!({ "on": true })).unwrap(); for i in 0..6 { std::thread::sleep(Duration::from_millis(1100)); note("error", &format!("Mistake {}", ["a", "b", "c", "d", "e", "f"][i])); round(); } assert_eq!(take().len(), A_DAY as usize - 1); backend::close();
    }
    #[test]
    fn a_broken_part_does_not_take_the_rest_along() { assert!(safely(|| if now() > 0 { panic!("on purpose") }).is_none()); assert_eq!(safely(|| 3), Some(3)); }
}
