// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The account on the website. The person signs in there, in their own browser; this program only gets a key of its own,
//! which can be taken back there or here. So the person knows the computer again in their account, its name, its system, the version of
//! PcPiper and a sum that stands for this installation go along. Nothing that was measured is sent.
use crate::*;
use std::time::Instant;
use whoisthere_core::{free, win::{fetch, locked_for_me, perf}};

pub fn site() -> String { #[cfg(debug_assertions)] if let Ok(s) = std::env::var("PCPIPER_SITE") { return s; } "https://pcpiper.qudslab.com".into() }
#[derive(Default)]
struct State { read: bool, key: String, name: String, /** What is typed on the website, and where. */ code: String, url: String, /** What only this program knows about the sign-in that waits. */ device: String, waits: bool, turn: u64, error: String, /** Key, name and person of a sign-in that the website began. It counts once the person at this computer says yes. */ offer: Option<(String, String, String)>, /** A link is being checked. */ checks: bool }
static STATE: Mutex<Option<State>> = Mutex::new(None);
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner()); let s = g.get_or_insert_default();
    if !s.read { s.read = true; let v = setting("account"); s.key = v["key"].as_str().and_then(|k| String::from_utf8(locked_for_me(&unhex(k), false)?).ok()).unwrap_or_default(); s.name = v["name"].as_str().unwrap_or("").into(); tell(s); }
    f(s)
}
/// Whoever is signed in gets the list of the website.
fn tell(s: &State) { free::site((!s.key.is_empty()).then(|| (format!("{}/api/v1/servers?limit={}", site(), free::PAGE), s.key.clone()))); }
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect() }
fn save(s: &State) { let key = if s.key.is_empty() { Value::Null } else { locked_for_me(s.key.as_bytes(), true).map_or(Value::Null, |k| json!(hex(&k))) }; keep("account", &json!({ "key": key, "name": s.name })); keep(HEARD, &Value::Null); tell(s); if !s.key.is_empty() { std::thread::spawn(here); } }
/// From time to time the server is asked whether it still knows the token. Without a token nobody is asked anything.
pub fn resume() { state(|_| ()); std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(20)); loop { look(); here(); std::thread::sleep(Duration::from_secs(3600)); } }); }
/// The key of this computer in the account. Empty: nobody is signed in.
pub fn token() -> String { state(|s| s.key.clone()) }
pub fn name() -> String { state(|s| s.name.clone()) }
/// A command in the terminal signed in or out.
#[cfg(target_os = "linux")]
pub fn again() { state(|s| s.read = false); state(|_| ()); }
/// A name as the website takes it. Nobody chose one: that of the computer.
fn named(n: &str) -> String { let clean = |n: &str| n.chars().filter(|c| c.is_ascii_alphanumeric() || " -_.".contains(*c)).take(40).collect::<String>().trim().to_string(); [n, &perf::computer()].map(clean).into_iter().find(|n| !n.is_empty() && n != NAMELESS).unwrap_or(NAMELESS.into()) }
const NAMELESS: &str = "My computer";
/// Which computer this is, for the list in the account. The same computer may be in several accounts.
fn computer(name: &str) -> Value {
    static SUM: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new(); let sum = SUM.get_or_init(|| whoisthere_core::ids::all().remove("machine").and_then(|l| l.into_iter().next()));
    let mut v = json!({ "name": named(name), "os": report::system(), "app_version": env!("CARGO_PKG_VERSION") }); if let Some(s) = sum { v["machine_id"] = json!(s); } v
}
/// The account hears it right after the sign-in, after an update and once a day. What did not arrive is tried again every hour,
/// also after a restart, with what is true then. A no of the website counts as heard: asking again soon changes nothing.
fn here() {
    static ONE: Mutex<()> = Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let key = state(|s| s.key.clone()); let told = json!({ "day": whoisthere_core::now() / 86400, "version": env!("CARGO_PKG_VERSION") }); if key.is_empty() || setting(HEARD) == told { return; }
    let v = computer(""); if !v["machine_id"].is_string() { return; }
    if let Ok((200..=299 | 400 | 403, _)) = fetch::ask("POST", &format!("{}/api/app/devices", site()), &key, &v.to_string()) { if state(|s| s.key == key) { keep(HEARD, &told); } }
}
const HEARD: &str = "accountHeard";
fn look() { let key = state(|s| s.key.clone()); if !key.is_empty() && matches!(known(&key), Ok(false)) { state(|s| if s.key == key { s.key.clear(); s.name.clear(); s.error = "The server ended the sign-in of this computer. You are a guest now.".into(); save(s); }); } }
/// Whether the server gave this token: to a person, or to a computer of a person. A website without relays knows only persons.
fn known(key: &str) -> Result<bool, String> {
    if key.len() > 400 || key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) { return Ok(false); }
    for path in ["account".to_string(), format!("relay/{}?after=0", "0".repeat(64))] { match call("GET", &path, key, &Value::Null)? { (200..=299, _) => return Ok(true), (401, _) => {} (404, _) if path != "account" => {} (429, _) => return Err("Too many tries. Wait a few minutes.".into()), (c, _) => return Err(format!("The server answered {c}.")) } } Ok(false)
}

fn call(method: &str, path: &str, key: &str, body: &Value) -> Result<(u32, Value), String> {
    let (code, t) = fetch::ask(method, &format!("{}/api/v1/{path}", site()), key, &if body.is_null() { String::new() } else { body.to_string() }).map_err(|_| "The website does not answer at the moment. Everything else works without it.".to_string())?;
    Ok((code, serde_json::from_str(&t).unwrap_or(Value::Null)))
}
/// {"link": "a name for this computer"}, "open", "leave", "out" or null for the state.
pub fn answer(q: &Value) -> Result<Value, String> {
    if let Some(n) = q["link"].as_str() {
        let turn = state(|s| { s.turn += 1; s.error.clear(); s.waits = false; s.turn });
        let (code, v) = call("POST", "device/start", "", &computer(n))?;
        let (Some(device), Some(show), Some(url)) = (v["device"].as_str(), v["code"].as_str(), v["url"].as_str()) else { return Err(match code { 429 => "Too many tries. Wait a few minutes.", 404 | 405 | 500..=599 => "Signing in does not work on the website at the moment. Try again later. Everything else works without it.", _ => "The website gave no usable answer." }.into()) };
        // The page to sign in has to be on the website itself.
        if !url.strip_prefix(site().as_str()).is_some_and(|r| r.is_empty() || r.starts_with(['/', '?'])) { return Err("The website gave no usable answer.".into()); }
        state(|s| { s.code = show.chars().take(20).collect(); s.url = url.into(); s.device = device.into(); s.waits = true; });
        let (device, wait, until) = (device.to_string(), v["wait"].as_u64().unwrap_or(5).clamp(1, 30), Instant::now() + Duration::from_secs(900));
        std::thread::spawn(move || wait_for(turn, &device, wait, until));
        if q["quiet"] != true { let _ = browse(); }
    }
    // The website began it: is it really the person at this computer?
    if q == "yes" { state(|s| if let Some((k, n, _)) = s.offer.take() { (s.key, s.name) = (k, n); s.error.clear(); save(s); }); }
    if q == "no" { if let Some((k, ..)) = state(|s| s.offer.take()) { let _ = call("DELETE", "session", &k, &Value::Null); } }
    if q == "terms" { if !cfg!(test) { desk::browse(&format!("{}/terms", site()))?; } return Ok(Value::Null); }
    if q == "license" { if !cfg!(test) { desk::browse("https://github.com/QudsLab/PcPiper/blob/main/NOTICE.md")?; } return Ok(Value::Null); }
    if q == "open" { browse()?; }
    if q == "leave" { state(|s| { s.turn += 1; s.waits = false; }); }
    if q == "out" {
        let key = state(|s| std::mem::take(&mut s.key)); state(|s| { s.name.clear(); s.waits = false; s.turn += 1; save(s); });
        // Here it is gone at once. When the website can not be told, the key is still in its list of computers.
        if !key.is_empty() && !matches!(call("DELETE", "session", &key, &Value::Null), Ok((200..=299 | 401, _))) { state(|s| s.error = "Signed out here. The website could not be told, so take this computer off your list there too.".into()); }
    }
    Ok(state(|s| json!({ "linked": !s.key.is_empty(), "name": s.name, "code": s.code, "url": s.url, "waits": s.waits, "checks": s.checks, "offer": s.offer.as_ref().map(|o| &o.2), "error": s.error, "site": site().trim_start_matches("https://") })))
}
/// The website opened `pcpiper://signin?code=…&for=…`. The code works once and for a short time; for it the server gives
/// this program a key of its own. `for` says which sign-in is meant. When it began here, what only this program knows goes along, so the
/// website can tell that browser and program are on the same computer, and nobody has to read or type a code. Else the person is asked first, because any page could open such a link.
pub fn link(l: &str) {
    let Some(q) = l.strip_prefix("pcpiper:").map(|l| l.trim_start_matches('/')).and_then(|l| l.strip_prefix("signin")).and_then(|l| l.trim_start_matches('/').strip_prefix('?')) else { return };
    let part = |k: &str| q.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1).filter(|v| v.len() <= 200 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))).unwrap_or("");
    let code = part("code"); if code.len() < 16 { return; } let show = part("for");
    let (ours, device) = state(|s| { let ours = s.waits && !show.is_empty() && s.code == show; let device = if ours { s.device.clone() } else { String::new() }; s.turn += 1; (s.waits, s.checks) = (false, true); s.error.clear(); (ours, device) });
    let r = call("POST", "device/redeem", "", &{ let mut v = computer(""); v["code"] = json!(code); if ours { v["device"] = json!(device); } v }).and_then(|(c, v)| match c {
        200 => v["token"].as_str().filter(|k| !k.is_empty() && k.len() < 500).map(|k| { let t = |k: &str, or: &str| v[k].as_str().unwrap_or(or).chars().filter(|c| !c.is_control()).take(60).collect::<String>(); (k.to_string(), t("name", "My computer"), t("account", "this account")) }).ok_or("The website gave no usable answer.".into()),
        403 => Err("The browser and PcPiper came from different networks, so the sign-in was refused. Turn off a VPN that carries only one of them and try again.".into()),
        409 => Err("This account has as many computers as it can have. Take one off the list on the website.".into()), 404 | 410 => Err("This link is too old or was used already. Sign in again on the website.".into()), 429 => Err("Too many tries. Wait a few minutes.".into()),
        c => Err(format!("The website answered {c}.")),
    });
    state(|s| { s.checks = false; match r { Ok((k, n, _)) if ours => { (s.key, s.name, s.offer) = (k, n, None); save(s); } Ok(o) => s.offer = Some(o), Err(e) => s.error = e } });
}
fn browse() -> Result<(), String> { let u = state(|s| s.url.clone()); if u.is_empty() { return Ok(()); } if cfg!(test) { return Ok(()); } desk::browse(&u) }
fn wait_for(turn: u64, device: &str, wait: u64, until: Instant) {
    let say = |e: &str| state(|s| if s.turn == turn { (s.waits, s.error) = (false, e.into()); });
    loop {
        for _ in 0..wait * 5 { std::thread::sleep(Duration::from_millis(200)); if state(|s| s.turn != turn) { return; } }
        if Instant::now() > until { return say("That took too long. Press Sign in again."); }
        match call("POST", "device/token", "", &json!({ "device": device })) {
            Ok((200, v)) => { let Some(k) = v["token"].as_str().filter(|k| !k.is_empty() && k.len() < 500) else { return say("The website gave no usable answer.") }; return state(|s| if s.turn == turn { s.key = k.into(); s.name = v["name"].as_str().unwrap_or("").chars().take(60).collect(); s.waits = false; save(s); }); }
            Ok((202 | 429, _)) | Err(_) => {}
            Ok((403, _)) => return say("It was refused on the website."), Ok((409, _)) => return say("This account has as many computers as it can have. Take one off the list on the website."), Ok((410, _)) => return say("That took too long. Press Sign in again."),
            Ok((c, _)) => return say(&format!("The website answered {c}.")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener, sync::atomic::AtomicUsize};
    /// A website that says yes at the second question.
    #[test]
    fn signs_in_and_out() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let base = format!("http://{}", l.local_addr().unwrap()); let me = base.clone(); static N: AtomicUsize = AtomicUsize::new(0); static OUT: AtomicBool = AtomicBool::new(false); static HERE: AtomicUsize = AtomicUsize::new(0);
        std::thread::spawn(move || for mut c in l.incoming().flatten() {
            let mut t = String::new(); let mut b = [0u8; 2048]; loop { let n = c.read(&mut b).unwrap_or(0); t += &String::from_utf8_lossy(&b[..n]); let len = t.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0); if n == 0 || t.split_once("\r\n\r\n").is_some_and(|x| x.1.len() >= len) { break; } }
            let (code, body) = if t.starts_with("POST /api/v1/device/start") { let v: Value = serde_json::from_str(t.split_once("\r\n\r\n").unwrap().1).unwrap(); let mut keys: Vec<_> = v.as_object().unwrap().keys().map(String::as_str).filter(|k| *k != "machine_id").collect(); keys.sort(); assert!(v["name"] == "My-PC" && keys == ["app_version", "name", "os"] && v["machine_id"].as_str().is_none_or(|m| m.len() == 32)); (200, json!({ "device": "d1", "code": "ABCD-EFGH", "url": format!("{me}/link"), "wait": 1, "until": 1 })) } else if t.starts_with("POST /api/v1/device/token") { if N.fetch_add(1, Relaxed) == 0 { (202, json!({})) } else { (200, json!({ "token": "k-1", "name": "My-PC" })) } } else if t.starts_with("POST /api/v1/device/redeem") { assert_eq!(t.contains("\"device\":\"d1\""), t.contains("0123456789abcdef-ours")); if t.contains("0123456789abcdef") { (200, json!({ "token": "good", "name": "My-PC", "account": "someone" })) } else { (403, Value::Null) } } else if t.starts_with("POST /api/app/devices ") { if t.contains("Bearer k-1") { let v: Value = serde_json::from_str(t.split_once("\r\n\r\n").unwrap().1).unwrap(); assert!(["machine_id", "name", "os", "app_version"].iter().all(|k| v[k].as_str().is_some_and(|x| !x.is_empty() && x.len() <= 60))); (if HERE.fetch_add(1, Relaxed) == 0 { 503 } else { 200 }, json!({ "device_id": 7 })) } else { (404, Value::Null) } } else if t.starts_with("GET /api/v1/servers?") && t.contains("Bearer k-1") { (200, json!({ "servers": [{ "kind": "socks5", "host": "8.8.4.4", "port": 1080, "ms": 9 }] })) } else if t.starts_with("GET /api/v1/") { (if t.contains("Bearer good") && t.contains("/relay/") { 200 } else if t.contains("/relay/") { 404 } else { 401 }, json!({})) } else if t.starts_with("DELETE /api/v1/session") { OUT.store(t.contains("Authorization: Bearer k-1"), Relaxed); (204, Value::Null) } else { (404, Value::Null) };
            let body = if body.is_null() { String::new() } else { body.to_string() }; let _ = write!(c, "HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        unsafe { std::env::set_var("PCPIPER_SITE", &base); } state(|s| (s.read, s.key) = (true, String::new()));
        let v = answer(&json!({ "link": "My-PC<>" })).unwrap(); assert_eq!((v["code"].as_str(), v["waits"].as_bool()), (Some("ABCD-EFGH"), Some(true)));
        for _ in 0..60 { if answer(&Value::Null).unwrap()["linked"] == true { break; } std::thread::sleep(Duration::from_millis(100)); }
        assert_eq!(answer(&Value::Null).unwrap()["name"], "My-PC"); assert!(free::SITE.lock().unwrap().as_ref().is_some_and(|s| s.0.starts_with(&base) && s.1 == "k-1"));
        // The account hears which computer this is: at once, again when it did not arrive, and then not before tomorrow.
        if computer("")["machine_id"].is_string() { for _ in 0..50 { if HERE.load(Relaxed) == 1 { break; } std::thread::sleep(Duration::from_millis(100)); } here(); here(); assert_eq!(HERE.load(Relaxed), 2); }
        // The servers of the website come along with the sign-in, without anybody pressing for them, and go with it.
        let l = || free::answer(free::Do::State).good; for _ in 0..50 { if !l().is_empty() { break; } std::thread::sleep(Duration::from_millis(100)); } assert_eq!(l().iter().map(|s| s.host.clone()).collect::<Vec<_>>(), ["8.8.4.4"]);
        assert_eq!(answer(&json!("out")).unwrap()["linked"], false); assert!(OUT.load(Relaxed) && free::SITE.lock().unwrap().is_none() && l().is_empty()); assert_eq!((named("Box 1<>"), named("").is_empty()), ("Box 1".into(), false));
        // A link from the website: somebody who did not begin it here is asked first, and a stranger's page can not sign anybody in.
        link("pcpiper://other?code=0123456789abcdef"); link("pcpiper://signin?code=short"); link("pcpiper://signin?code=0123456789abcdef%22"); assert!(answer(&Value::Null).unwrap()["offer"].is_null());
        link("pcpiper://signin?code=0123456789abcdef&for=ZZZZ"); let v = answer(&Value::Null).unwrap(); assert_eq!((v["linked"].as_bool(), v["offer"].as_str()), (Some(false), Some("someone")));
        assert_eq!(answer(&json!("no")).unwrap()["linked"], false); assert_eq!(answer(&json!("yes")).unwrap()["linked"], false);
        link("pcpiper://signin/?code=0123456789abcdef"); assert_eq!(answer(&json!("yes")).unwrap()["linked"], true); assert!(free::SITE.lock().unwrap().is_some()); look(); assert_eq!(answer(&json!("out")).unwrap()["linked"], false);
        state(|s| (s.waits, s.code, s.device) = (true, "ABCD-EFGH".into(), "d1".into())); link("pcpiper://signin?for=ABCD-EFGH&code=0123456789abcdef-ours"); let v = answer(&Value::Null).unwrap(); assert!(v["linked"] == true && v["offer"].is_null());
        link("pcpiper://signin?code=fedcba9876543210"); assert!(answer(&Value::Null).unwrap()["error"].as_str().unwrap().contains("different networks"));
        // This website has no relays: a key it does not know has ended all the same.
        state(|s| s.key = "ended".into()); look(); assert_eq!(answer(&Value::Null).unwrap()["linked"], false); assert!(free::SITE.lock().unwrap().is_none());
    }
}
