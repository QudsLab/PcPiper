// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Whose addresses the apps talk to: owner, network, place and kind. Our server looks them up, because it has the lists.
//! One address at a time, and only when somebody looks at it. Only addresses of the open net go there, never which app or
//! which name, and each message has a key of its own. What came back is kept here, so an address is asked about once a month at most. Off until the person ticks it, and only while
//! the server said that it is ready and gave a pass.
use crate::*;
use std::{collections::HashMap, net::IpAddr};
use whoisthere_core::{geo, now};

const DAY: i64 = 86400;
const FRESH: i64 = 30 * DAY;
/// The website may not know this yet. That is no mistake of anybody.
const NOT_YET: &str = "The website can not look up addresses yet.";
const AWAY: &str = "The server is not ready now. PcPiper asks it again by itself.";
/// The server gives what it has at once and is done with the rest seconds later. Who is still not done then is left alone for longer.
const SOON: i64 = 15;
/// When an address may be asked about again, although nothing is known about it.
static NEXT: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);

pub fn on() -> bool { setting("whose") == true }
fn counted() -> bool { on() && setting("counted") == true }
fn kept(ips: Vec<String>) -> Vec<Whose> { match ask(&Request::Whose { ips }) { Ok(Reply::Whose(l)) => l, _ => vec![] } }
fn open(ip: &str) -> bool { ip.parse::<IpAddr>().is_ok_and(geo::is_open) }

/// Only what we know, short and in one line, so nothing else gets into the window or the database.
fn neat(v: &Value) -> Value {
    let word = |s: &str, n: usize| s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string(); let mut o = json!({});
    for k in ["from", "to", "owner", "network", "country", "region", "city", "kind", "abuse", "host", "timezone"] { if let Some(s) = v[k].as_str().map(|s| word(s, 90)).filter(|s| !s.is_empty()) { o[k] = json!(s); } }
    if let Some(n) = v["asn"].as_u64().filter(|n| *n > 0) { o["asn"] = json!(n); } if let Some(n) = v["first_seen"].as_i64().filter(|n| *n > 0) { o["first_seen"] = json!(n); }
    for k in ["flags", "sources"] { let l: Vec<String> = v[k].as_array().into_iter().flatten().filter_map(|s| s.as_str()).map(|s| word(s, 40)).filter(|s| !s.is_empty()).take(6).collect(); if !l.is_empty() { o[k] = json!(l); } } o
}
/// Only the country is no answer yet: the program knows that by itself.
fn enough(w: &Whose) -> bool { serde_json::from_str::<Value>(&w.data).is_ok_and(|v| ["owner", "network", "asn"].iter().any(|k| !v[*k].is_null())) }
/// What an answer holds about the addresses that were asked for. The second: those the server is not done with.
fn read(a: &Value, asked: &[String], t: i64) -> (Vec<Whose>, Vec<String>) {
    let is = |s: &str| asked.iter().find(|x| x.as_str() == s || x.parse::<IpAddr>().ok() == s.parse().ok()).cloned();
    let l = a["ips"].as_array().into_iter().flatten().filter_map(|v| { let ip = is(v["ip"].as_str()?)?; let d = neat(v); Some(Whose { ip, at: t, owner: d["owner"].as_str().or(d["network"].as_str()).unwrap_or("").into(), data: d.to_string() }) }).collect();
    (l, a["later"].as_array().into_iter().flatten().filter_map(|v| is(v.as_str()?)).collect())
}
fn learn(ips: &[String], count: bool) -> Result<(), String> {
    let pass = greet::pass().ok_or(AWAY)?.ok_or(NOT_YET)?;
    let a = sealed::post("/api/v1/ip", "", &json!({ "v": 2, "ips": ips, "count": count, "pass": pass }), false).map_err(|e| {
        // Its answer begins with these words. Everything else means that there was none.
        match e.strip_prefix("The server answered ").and_then(|c| c.trim_end_matches('.').parse::<u32>().ok()) { Some(404 | 405 | 501) => NOT_YET.into(), Some(401) => { greet::again(); AWAY.into() } Some(c) if c < 500 => e, _ => { greet::lost(); AWAY.to_string() } }
    })?; let t = now(); let (l, later) = read(&a, ips, t);
    // What is only half known is shown already, and asked for again soon, but only once so soon.
    { let mut n = NEXT.lock().unwrap_or_else(|e| e.into_inner()); let n = n.get_or_insert_default(); n.retain(|_, x| *x > t - 120); for ip in ips { if later.contains(ip) { let again = n.contains_key(ip); n.insert(ip.clone(), t + if again { 600 } else { SOON }); } else { match l.iter().find(|w| w.ip == *ip) { None => { n.insert(ip.clone(), t + 6 * 3600); } Some(w) if !enough(w) => { n.insert(ip.clone(), t + 900); } _ => { n.remove(ip); } } } } }
    let l: Vec<Whose> = l.into_iter().map(|mut w| { if later.contains(&w.ip) { w.at -= FRESH + 1; } w }).collect(); if !l.is_empty() { ask(&Request::KeepWhose { list: l }).map_err(|e| e.to_string())?; }
    guest::wanted(&a); Ok(())
}
/// One address for the window. Without the tick nobody is asked. `press`: the person does not want to wait for the next time.
pub fn one(ip: &str, press: bool) -> Result<Value, String> {
    if !open(ip) { return Err("This address is not on the open net.".into()); } let on = on(); if !on { return Ok(json!({ "on": false, "at": null, "data": null })); } let had = kept(vec![ip.into()]).pop(); let old = had.as_ref().is_none_or(|w| w.at < now() - FRESH || !enough(w));
    let waits = !press && NEXT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|n| n.get(ip)).is_some_and(|t| *t > now()); let mut bad = String::new();
    if old && !waits { if let Err(e) = learn(&[ip.into()], counted()) { bad = e; } } let w = kept(vec![ip.into()]).pop().or(had);
    if w.is_none() && !bad.is_empty() { return Err(bad); }
    // Half known ones are kept as if they were old. The window hears when it really was, and that there is more to come.
    let half = w.as_ref().is_some_and(|w| w.at < now() - FRESH) && NEXT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|n| n.contains_key(ip));
    Ok(json!({ "on": true, "half": half, "at": w.as_ref().map(|w| if half { w.at + FRESH + 1 } else { w.at }), "data": w.and_then(|w| serde_json::from_str::<Value>(&w.data).ok()) }))
}
/// Once a day the server hears that a computer is there, if that is ticked. No address goes along.
pub fn round() -> Result<(), String> {
    let day = json!(now() / DAY); if !counted() || setting("countedAt") == day { return Ok(()); } learn(&[], true)?; keep("countedAt", &day); Ok(())
}
/// As long as the program is open.
pub fn resume() { std::thread::sleep(Duration::from_secs(25)); loop { if counted() && greet::ready() { let _ = report::safely(round); } std::thread::sleep(Duration::from_secs(900)); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takes_only_what_it_knows() {
        let asked = ["8.8.8.8".to_string(), "2001:4860:4860::8888".into()]; let (l, later) = read(&json!({ "ips": [{ "ip": "8.8.8.8", "owner": " Example\nCloud ", "asn": 15169, "kind": "hosting", "flags": ["vpn", 7], "city": null, "script": "x", "host": "a.example.net", "timezone": "Europe/Berlin", "first_seen": 7, "lat": 1.5 }, { "ip": "9.9.9.9", "owner": "Nobody asked" }], "later": ["2001:4860:4860:0:0:0:0:8888", "1.1.1.1"] }), &asked, 5);
        assert_eq!((l.len(), l[0].owner.as_str(), l[0].at), (1, "ExampleCloud", 5)); assert_eq!(serde_json::from_str::<Value>(&l[0].data).unwrap(), json!({ "owner": "ExampleCloud", "asn": 15169, "kind": "hosting", "flags": ["vpn"], "host": "a.example.net", "timezone": "Europe/Berlin", "first_seen": 7 })); assert_eq!(later, [asked[1].clone()]);
        assert_eq!(read(&Value::Null, &asked, 5), (vec![], vec![]));
    }
    /// PCPIPER_DATA=<empty folder> PCPIPER_SITE=http://127.0.0.1:<port> cargo test -p pcpiper-native -- --ignored addresses_are_asked_once
    #[test] #[ignore]
    fn addresses_are_asked_once() {
        use std::{io::{Read, Write}, net::TcpListener, sync::Arc}; let site = std::env::var("PCPIPER_SITE").unwrap(); assert!(std::env::var_os("PCPIPER_DATA").is_some()); let host = TcpListener::bind(site.trim_start_matches("http://")).unwrap(); let got: Arc<Mutex<Vec<(String, Value, Value)>>> = Default::default();
        { let got = got.clone(); std::thread::spawn(move || for s in host.incoming() { let mut s = s.unwrap(); let (mut b, mut c) = (vec![], [0; 65536]); let (path, v): (String, Value) = loop { let n = s.read(&mut c).unwrap(); if n == 0 { break Default::default(); } b.extend(&c[..n]); let t = String::from_utf8_lossy(&b).into_owned(); if let Some((h, v)) = t.split_once("\r\n\r\n").and_then(|x| Some((x.0, serde_json::from_str(x.1).ok()?))) { break (h.split(' ').nth(1).unwrap().into(), v); } }; let d = sealed::opened(&path, &v); got.lock().unwrap().push((path, v["key"].clone(), d.clone()));
            let a = json!({ "ips": d["ips"].as_array().into_iter().flatten().filter(|i| *i != "9.9.9.9").map(|i| json!({ "ip": i, "owner": "Example Cloud", "country": "US" })).collect::<Vec<_>>(), "later": if std::env::var_os("PCPIPER_TEST_DONE").is_some() { vec!["9.9.9.9"] } else { vec!["9.9.9.9", "9.9.9.7"] }, "ask": ["device"] }).to_string(); let code = if d["ips"][0] == "9.9.9.8" { 404 } else { 200 }; write!(s, "HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len()).unwrap(); }); }
        let take = || std::mem::take(&mut *got.lock().unwrap()); greet::say("p");
        // Nothing is ticked: nothing goes, not even with a press.
        round().unwrap(); assert_eq!(one("8.8.8.8", true).unwrap(), json!({ "on": false, "at": null, "data": null })); assert!(take().is_empty() && one("192.168.0.1", true).is_err()); keep("whose", &json!(true)); let v = one("8.8.8.8", true).unwrap(); assert!(v["data"]["owner"] == "Example Cloud"); let l = take(); assert_eq!((l.len(), &l[0].2), (1, &json!({ "v": 2, "ips": ["8.8.8.8"], "count": false, "pass": "p" })), "and no device facts, because nobody agreed");
        // Ticked: a new one by itself, a known one not again, and one that waits is left alone.
        keep("whose", &json!(true)); keep("counted", &json!(true)); one("8.8.8.8", false).unwrap(); assert!(take().is_empty()); assert!(one("9.9.9.9", false).unwrap()["data"].is_null()); one("9.9.9.9", false).unwrap(); assert_eq!(take().len(), 1);
        // Half known: shown with its true time, asked again after seconds and not before, and then left alone for longer.
        let v = one("9.9.9.7", false).unwrap(); assert!(v["half"] == true && v["data"]["owner"] == "Example Cloud" && v["at"].as_i64().unwrap() >= now() - 5); one("9.9.9.7", false).unwrap(); assert_eq!(take().len(), 1);
        let wait = |ip: &str| NEXT.lock().unwrap().as_ref().unwrap()[ip] - now(); assert!((1..=SOON).contains(&wait("9.9.9.7"))); NEXT.lock().unwrap().as_mut().unwrap().insert("9.9.9.7".into(), now() - 1); let v = one("9.9.9.7", false).unwrap(); assert!(v["half"] == true && take().len() == 1 && wait("9.9.9.7") > 500);
        NEXT.lock().unwrap().as_mut().unwrap().insert("9.9.9.7".into(), now() - 1); std::env::set_var("PCPIPER_TEST_DONE", "1"); let v = one("9.9.9.7", false).unwrap(); assert!(v["half"] == false && v["at"].as_i64().unwrap() >= now() - 5 && take().len() == 1); one("9.9.9.7", false).unwrap(); assert!(take().is_empty());
        one("1.1.1.1", false).unwrap(); let a = take(); one("1.0.0.1", false).unwrap(); let b = take(); assert!(a[0].1 != b[0].1 && a[0].2["count"] == true, "a new key each time");
        // A website without this part is no mistake: it is said in plain words, and nothing is kept.
        assert_eq!(one("9.9.9.8", true).unwrap_err(), NOT_YET); assert_eq!(take().len(), 1);
        // The server asks which computer this is: only with a name and the tick, and once a day.
        guest::answer(&json!({ "name": "Quiet Otter 42", "whose": true, "counted": true, "facts": false })).unwrap(); one("1.0.0.2", false).unwrap(); assert_eq!(take().len(), 1); keep("facts", &json!(true)); one("1.0.0.3", false).unwrap(); let l = take(); assert_eq!(l.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["/api/v1/ip", "/api/v1/device/facts"]);
        let f = &l[1].2; assert!(f["name"] == "Quiet Otter 42" && !f["device"].as_str().unwrap().is_empty() && f["id"].is_object() && f["computer"]["graphics"].is_array() && f["use"].is_null() && f["mode"].is_null()); one("1.0.0.4", false).unwrap(); assert_eq!(take().len(), 1); let a = guest::answer(&json!({ "all": false })).unwrap(); assert!(a["all"] == false && a["ask"] == false && !one("1.0.0.5", true).unwrap()["on"].as_bool().unwrap()); round().unwrap(); assert!(take().is_empty() && report::hello() && guest::told().is_none()); assert!(guest::answer(&json!({ "all": true })).unwrap()["all"] == true && on() && counted()); backend::close();
    }
}
