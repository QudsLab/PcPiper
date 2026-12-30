// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The speed tests that were made. They are kept here, and on our server too when the person ticked that, so they can be
//! loaded again later, with an account or without one.
//!
//! What goes to the server is what stands in the list: when, how fast, the ping, what got lost, and which places measured.
//! It is signed with a key that is only for this, so the server gives a list only to the computer or the account it came from.
use crate::*;
use super::speed;

const PATH: &str = "/api/v1/speed"; const KEY: &str = "speedSigner";
/// As many tests as are shown. The list in the settings may only be this long.
const MOST: usize = 500; const ROOM: usize = 60_000;
const NUMBERS: [&str; 11] = ["down", "up", "peak_down", "peak_up", "ping", "jitter", "loss", "ping_down", "ping_up", "steady", "used"];
/// The website may not know this yet. That is no mistake of anybody.
const NOT_YET: &str = "The website does not keep speed tests yet. They stay on this computer until it does.";

pub fn on() -> bool { setting("speedKeep") == true }
/// A test as it is written down, from the middle of all places and what each of them said.
pub fn of(ts: i64, m: &Value, results: &serde_json::Map<String, Value>) -> Value {
    let mut t = json!({ "ts": ts, "of": results.iter().filter(|r| r.1["down"].is_number()).map(|r| r.0).collect::<Vec<_>>() }); for k in NUMBERS { t[k] = m[k].clone(); } clean(&t).unwrap_or(t)
}
/// What each place said by itself. A test has much of it, so it stands in several settings, and only the page with the past tests asks for it.
const PARTS: i64 = 16; const EACH: [&str; 5] = ["low", "high", "dns", "connect", "ready"];
fn part(ts: i64) -> String { format!("speedPlaces{}", ts.rem_euclid(PARTS)) }
fn said(v: &Value) -> Value {
    let words = |k: &str, n: usize| v[k].as_str().map(|s| s.chars().filter(|c| !c.is_control()).take(n).collect::<String>()).filter(|s| !s.is_empty()); let mut o = json!({});
    for (k, n) in [("server", 48), ("error", 160)] { if let Some(s) = words(k, n) { o[k] = json!(s); } } for k in NUMBERS.into_iter().chain(EACH) { if let Some(n) = number(&v[k]) { o[k] = n; } } o
}
/// One test more in its part, without those that are no longer in the list, and never more than fits.
fn with(old: &Value, ts: i64, results: &serde_json::Map<String, Value>, there: impl Fn(i64) -> bool) -> Value {
    let mut l: Vec<(i64, Value)> = old.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, v.clone()))).filter(|t| t.0 != ts && there(t.0)).collect(); l.push((ts, results.iter().map(|(k, v)| (k.clone(), said(v))).collect::<serde_json::Map<_, _>>().into())); l.sort_by_key(|t| t.0);
    loop { let v: Value = l.iter().map(|(t, v)| (t.to_string(), v.clone())).collect::<serde_json::Map<_, _>>().into(); if l.len() < 2 || v.to_string().len() < ROOM { return v; } l.remove(0); }
}
pub fn keep_places(ts: i64, results: &serde_json::Map<String, Value>) { let all: std::collections::HashSet<i64> = speed::tests().iter().filter_map(|t| t["ts"].as_i64()).collect(); keep(&part(ts), &with(&setting(&part(ts)), ts, results, |t| all.contains(&t))); }
pub fn places(ts: i64) -> Value { setting(&part(ts))[ts.to_string()].clone() }
pub fn forget() { for i in 0..PARTS { if setting(&part(i)).is_object() { keep(&part(i), &json!({})); } } }
fn number(v: &Value) -> Option<Value> { v.as_f64().filter(|v| (0.0..1e13).contains(v)).map(|v| if v >= 1000.0 { json!(v.round() as i64) } else { json!((v * 1000.0).round() / 1000.0) }) }
/// Only what belongs to a test, and only numbers that can be: also what a server sends is looked at like this.
fn clean(t: &Value) -> Option<Value> {
    let mut o = json!({ "ts": t["ts"].as_i64().filter(|t| (1_600_000_000..5_000_000_000).contains(t))? });
    for k in NUMBERS { if let Some(n) = number(&t[k]) { o[k] = n; } }
    if !o["down"].is_number() && !o["up"].is_number() { return None; }
    o["of"] = speed::PLACES.iter().filter(|p| t["of"].as_array().is_some_and(|l| l.iter().any(|x| x == *p))).copied().collect(); Some(o)
}
/// Both lists as one, oldest first, no test twice.
fn joined(mine: &[Value], theirs: Vec<Value>) -> Vec<Value> {
    let mut l = mine.to_vec(); for t in theirs { match l.iter_mut().find(|o| o["ts"] == t["ts"]) { Some(o) => o["sent"] = json!(true), None => l.push(t) } }
    l.sort_by_key(|t| t["ts"].as_i64()); let n = l.len(); if n > MOST { l.drain(..n - MOST); } l
}
/// The newest that fit.
pub fn save(l: &[Value]) { let mut from = 0; loop { let v = json!(l[from..]); if v.to_string().len() < ROOM { keep("speeds", &v); return; } from += 10; } }

fn ask(mut data: Value) -> Result<Value, String> {
    sealed::ready(KEY); data["v"] = json!(1); if let Some(id) = guest::id() { data["id"] = id; }
    sealed::send(PATH, &account::token(), &data, Some(KEY)).map_err(|e| if ["404", "405", "501"].iter().any(|c| e.contains(c)) { NOT_YET.into() } else { e })
}
/// What the server does not have yet goes there, when the person wants that.
pub fn send() -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); if !on() { return Ok(()); }
    let l: Vec<Value> = speed::tests().iter().filter(|t| t["sent"] != true).filter_map(clean).collect(); if l.is_empty() { return Ok(()); }
    for part in l.chunks(100) { ask(json!({ "do": "add", "tests": part }))?; speed::change(|all| for t in all.iter_mut() { if part.iter().any(|p| p["ts"] == t["ts"]) { t["sent"] = json!(true); } }); } Ok(())
}
/// Everything the server has of this computer, or of the account. How many of them were new here.
pub fn load() -> Result<usize, String> {
    let (mut got, mut before) = (vec![], Value::Null);
    for _ in 0..10 {
        let a = ask(json!({ "do": "list", "before": before }))?; let l: Vec<Value> = a["tests"].as_array().ok_or("The website gave no usable answer.")?.iter().filter_map(clean).map(|mut t| { t["sent"] = json!(true); t }).collect();
        let first = l.iter().filter_map(|t| t["ts"].as_i64()).min(); got.extend(l); match first { Some(f) if a["more"] == true && got.len() < MOST => before = json!(f), _ => break }
    }
    let was = speed::tests().len(); speed::change(|all| *all = joined(all, got)); Ok(speed::tests().len().saturating_sub(was))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whoever adds something to what is sent has to change this test, and the list in docs/how-it-works.md.
    #[test]
    fn a_test_is_these_numbers_and_nothing_else() {
        let r: serde_json::Map<String, Value> = [("fast".to_string(), json!({ "down": 5.0, "server": "Netflix, Berlin" })), ("cloudflare".into(), json!({ "error": "x" }))].into_iter().collect();
        let t = of(1_700_000_000, &json!({ "down": 271_234_567.8, "up": Value::Null, "ping": 9.41239, "server": "x", "n": 1 }), &r);
        assert_eq!(t, json!({ "ts": 1_700_000_000, "down": 271_234_568, "ping": 9.412, "of": ["fast"] }));
        for bad in [json!({ "ts": 1_700_000_000 }), json!({ "ts": 5, "down": 1.0 }), json!({ "ts": "x", "down": 1.0 }), json!({ "ts": 1_700_000_000, "down": -1.0 }), json!("x")] { assert!(clean(&bad).is_none(), "{bad}"); }
    }
    #[test]
    fn each_place_keeps_what_it_said() {
        let r = |d: f64| -> serde_json::Map<String, Value> { [("fast".to_string(), json!({ "down": d, "low": 2.34567, "server": "Netflix,\u{7} Berlin", "other": 1 })), ("speedtest".into(), json!({ "error": "x".repeat(900) }))].into_iter().collect() };
        let v = with(&Value::Null, 32, &r(5.0), |_| true); assert_eq!(v["32"]["fast"], json!({ "down": 5.0, "low": 2.346, "server": "Netflix, Berlin" })); assert_eq!(v["32"]["speedtest"]["error"].as_str().unwrap().len(), 160);
        // One that left the list goes from here too, and a part never becomes too long for a setting.
        assert!(with(&v, 48, &r(6.0), |t| t != 32)["32"].is_null()); let mut v = Value::Null; for i in 0..400 { v = with(&v, i * PARTS, &r(i as f64), |_| true); } assert!(v.to_string().len() < ROOM && v[(399 * PARTS).to_string()].is_object() && v["0"].is_null());
    }
    #[test]
    fn loads_no_test_twice() {
        let t = |ts: i64| json!({ "ts": ts, "down": 1 }); let l = joined(&[t(3), t(5)], vec![t(5), t(1)]);
        assert_eq!(l.iter().map(|t| (t["ts"].as_i64().unwrap(), t["sent"] == true)).collect::<Vec<_>>(), [(1, false), (3, false), (5, true)]); assert_eq!(joined(&[], (0..600).map(t).collect()).len(), MOST);
    }
    /// The whole way against a server of its own on this computer.
    /// PCPIPER_DATA=<empty folder> PCPIPER_SITE=http://127.0.0.1:<port> cargo test -p pcpiper-native -- --ignored tests_come_back
    #[test] #[ignore]
    fn tests_come_back() {
        use std::{io::{Read, Write}, net::TcpListener, sync::Arc}; let site = std::env::var("PCPIPER_SITE").unwrap(); assert!(std::env::var_os("PCPIPER_DATA").is_some()); let host = TcpListener::bind(site.trim_start_matches("http://")).unwrap(); let has: Arc<Mutex<(Vec<Value>, Vec<Value>, bool)>> = Default::default();
        { let has = has.clone(); std::thread::spawn(move || for s in host.incoming() { let mut s = s.unwrap(); let (mut b, mut c) = (vec![], [0; 65536]); let v: Value = loop { let n = s.read(&mut c).unwrap(); if n == 0 { break Value::Null; } b.extend(&c[..n]); if let Some(v) = String::from_utf8_lossy(&b).split_once("\r\n\r\n").and_then(|x| serde_json::from_str(x.1).ok()) { break v; } };
            let mut h = has.lock().unwrap(); let d = sealed::opened(PATH, &v); h.1.push(v["key"].clone()); let (code, a) = if !h.2 { (404, json!({})) } else if d["do"] == "add" { h.0.extend(d["tests"].as_array().unwrap().clone()); (200, json!({ "ok": true })) } else { let before = d["before"].as_i64().unwrap_or(i64::MAX); let mut l: Vec<Value> = h.0.iter().filter(|t| t["ts"].as_i64().unwrap() < before).cloned().collect(); l.reverse(); let more = l.len() > 2; l.truncate(2); (200, json!({ "tests": l, "more": more })) }; let a = a.to_string();
            write!(s, "HTTP/1.1 {code} x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len()).unwrap(); }); }
        speed::change(|l| *l = (1..=5).map(|i| json!({ "ts": 1_700_000_000 + i, "down": i * 1000, "of": ["fast"] })).collect()); send().unwrap(); assert!(has.lock().unwrap().1.is_empty(), "nobody asked for it");
        keep("speedKeep", &json!(true)); assert_eq!(send().unwrap_err(), NOT_YET); assert!(speed::tests().iter().all(|t| t["sent"] != true)); has.lock().unwrap().2 = true;
        send().unwrap(); assert_eq!(has.lock().unwrap().0.len(), 5); send().unwrap(); assert_eq!(has.lock().unwrap().0.len(), 5, "sent once"); speed::change(|l| l.clear()); assert_eq!(load().unwrap(), 5); assert_eq!(load().unwrap(), 0); assert_eq!(setting("speeds").as_array().unwrap().len(), 5);
        let keys = &has.lock().unwrap().1; assert!(keys.iter().all(|k| *k == keys[0]), "the server knows it again");
    }
}
