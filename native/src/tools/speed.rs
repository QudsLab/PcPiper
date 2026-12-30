// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! How fast the line to the internet is, asked at three places one after another: Cloudflare, Speedtest and Fast.
//! Each of them stands somewhere else and measures a little differently, so their middle says more than one alone.
//! Nothing of it happens before the person presses Start.
use crate::*;
use super::records;
use std::{sync::atomic::{AtomicU64, AtomicU32}, time::Instant};
use whoisthere_core::{now, win::{fetch, line}, Res};

pub const PLACES: [&str; 3] = ["cloudflare", "speedtest", "fast"];
/// How long each part is measured. The first second does not count: a connection starts slowly.
const DOWN: f64 = 7.0; const UP: f64 = 6.0; const WARM: f64 = 1.5;
/// Nobody loses more than this for one part, also on a very fast line.
const MOST: u64 = 1_200_000_000;
/// The curve has this many points for each second.
const FINE: f64 = 5.0;

#[derive(Default)]
struct State { on: bool, turn: u32, list: Vec<String>, at: usize, phase: &'static str, since: Option<Instant>, now: f64, /** Of the part that runs, so far. */ mean: f64, peak: f64, curve: Vec<Value>, results: serde_json::Map<String, Value>, last: Vec<Value>, provider: Option<String>, read: bool }
static STATE: Mutex<Option<State>> = Mutex::new(None);
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T { let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner()); let s = g.get_or_insert_default(); if !s.read { s.read = true; s.last = setting("speeds").as_array().cloned().unwrap_or_default(); } f(s) }
pub fn tests() -> Vec<Value> { state(|s| s.last.clone()) }
/// The list of all tests, and what is written down of it.
pub fn change(f: impl FnOnce(&mut Vec<Value>)) { let l = state(|s| { f(&mut s.last); s.last.clone() }); records::save(&l); }
/// What is known of the place that is measured now shows at once, not only when all of it is done.
fn tell(turn: u32, nth: usize, v: Value) { state(|s| if TURN.load(Relaxed) == turn { if let Some(p) = s.list.get(nth).cloned() { let r = s.results.entry(p).or_insert_with(|| json!({})); for (k, x) in v.as_object().into_iter().flatten() { r[k] = x.clone(); } } }); }
/// The number of the test that runs. Another one means: stop.
static TURN: AtomicU32 = AtomicU32::new(0);

/// {"start": ["cloudflare", …]}, "stop", "forget" or null for the state. {"keep": bool}: the server keeps the tests too. "load" gets them from there.
pub fn answer(q: &Value) -> Result<Value, String> {
    if let Some(l) = q["start"].as_array() {
        let list: Vec<String> = PLACES.iter().filter(|p| l.iter().any(|x| x == *p)).map(|p| p.to_string()).collect(); if list.is_empty() { return Err("Choose where to measure.".into()); }
        let turn = TURN.fetch_add(1, Relaxed) + 1; state(|s| { (s.on, s.turn, s.at, s.phase, s.now) = (true, turn, 0, "ping", 0.0); s.list = list.clone(); s.curve.clear(); s.results.clear(); });
        std::thread::spawn(move || run(turn, &list));
    }
    if q == "stop" { TURN.fetch_add(1, Relaxed); state(|s| (s.on, s.phase, s.now) = (false, "", 0.0)); }
    if q == "forget" { state(|s| s.last.clear()); keep("speeds", &json!([])); records::forget(); }
    let mut said = Value::Null;
    if let Some(on) = q["keep"].as_bool() { keep("speedKeep", &json!(on)); if on { records::send()?; said = json!("Your speed tests are on the server too."); } }
    if q == "load" { said = json!(match records::load()? { 0 => "The server has no other tests of you.".to_string(), 1 => "One test was loaded.".into(), n => format!("{n} tests were loaded.") }); }
    // What the places said in one of the tests from before.
    let places = q["places"].as_i64().map(|ts| json!({ ts.to_string(): records::places(ts) }));
    let keeps = records::on(); Ok(state(|s| json!({ "places": places, "keeps": keeps, "said": said, "mean": s.mean, "peak": s.peak, "on": s.on, "at": s.list.get(s.at), "list": s.list, "phase": s.phase, "part": s.since.map_or(0.0, |t| (t.elapsed().as_secs_f64() / match s.phase { "down" => DOWN, "up" => UP, _ => 2.0 }).min(1.0)), "now": s.now, "curve": s.curve, "results": s.results, "middle": middle(&s.results), "last": s.last, "provider": s.provider })))
}
/// What the line most likely can do: the middle of all that answered.
fn middle(r: &serde_json::Map<String, Value>) -> Value {
    let of = |k: &str| { let l: Vec<f64> = r.values().filter_map(|v| v[k].as_f64()).filter(|v| *v > 0.0).collect(); if l.is_empty() { Value::Null } else { json!(l.iter().sum::<f64>() / l.len() as f64) } };
    json!({ "down": of("down"), "up": of("up"), "ping": of("ping"), "jitter": of("jitter"), "loss": mean0(r, "loss"), "low": of("low"), "high": of("high"), "ping_down": of("ping_down"), "ping_up": of("ping_up"), "peak_down": of("peak_down"), "peak_up": of("peak_up"), "steady": of("steady"), "dns": of("dns"), "connect": of("connect"), "ready": of("ready"),
        "used": r.values().filter_map(|v| v["used"].as_f64()).sum::<f64>(), "n": r.values().filter(|v| v["down"].as_f64().is_some_and(|v| v > 0.0)).count() })
}
/// A part that can be nothing at all, such as what got lost.
fn mean0(r: &serde_json::Map<String, Value>, k: &str) -> Value { let l: Vec<f64> = r.values().filter_map(|v| v[k].as_f64()).collect(); if l.is_empty() { Value::Null } else { json!(l.iter().sum::<f64>() / l.len() as f64) } }
/// Who the line belongs to, as the server at the other end sees it. Asked only when a test runs.
fn provider() -> Option<String> { #[cfg(test)] if std::env::var("PCPIPER_SPEED").is_ok() { return None; } let v: Value = serde_json::from_str(&page("https://speed.cloudflare.com/meta").ok()?).ok()?; v["asOrganization"].as_str().map(|s| s.chars().filter(|c| !c.is_control()).take(40).collect()) }
fn run(turn: u32, list: &[String]) {
    let on = move || TURN.load(Relaxed) == turn;
    std::thread::spawn(move || { let p = provider(); if on() { state(|s| if p.is_some() { s.provider = p; }); } });
    for (i, place) in list.iter().enumerate() {
        if !on() { return; } state(|s| if on() { (s.at, s.phase, s.since, s.now, s.mean, s.peak) = (i, "ping", Some(Instant::now()), 0.0, 0.0, 0.0); });
        belongs(&["speed.cloudflare.com", "www.speedtest.net", "fast.com", "api.fast.com"].map(String::from));
        let r = find(place).and_then(|p| { belongs(&p.down.iter().chain(p.up.iter().map(|u| &u.0)).chain([&p.ping]).map(|u| u.split("://").last().unwrap_or("").split('/').next().unwrap_or("").to_string()).collect::<Vec<_>>()); measure(turn, i, &p) }); if !on() { return; }
        state(|s| { s.results.insert(place.clone(), match r { Ok(v) => v, Err(e) => json!({ "error": e.to_string() }) }); });
    }
    let new = state(|s| { if !on() { return None; } (s.on, s.phase, s.now) = (false, "", 0.0); let m = middle(&s.results); (m["down"].is_number() || m["up"].is_number()).then(|| (records::of(now(), &m, &s.results), s.results.clone())) });
    if let Some((t, r)) = new { let ts = t["ts"].as_i64().unwrap_or(0); change(|l| l.push(t)); records::keep_places(ts, &r); let _ = records::send(); }
}

/// What goes to these hosts now is a speed test, and stands in every list under that name instead of ours.
fn belongs(hosts: &[String]) {
    use std::net::ToSocketAddrs; let mut ips: Vec<String> = hosts.iter().flat_map(|h| { let h = h.trim(); if h.rsplit(':').next().is_some_and(|p| p.parse::<u16>().is_ok()) { h.to_socket_addrs() } else { format!("{h}:443").to_socket_addrs() }.into_iter().flatten().map(|a| a.ip().to_string()).collect::<Vec<_>>() }).collect();
    ips.sort(); ips.dedup(); let _ = ask(&Request::Tests { ips });
}
/// The addresses of one place.
#[derive(Debug, Default)]
struct Place { name: String, ping: String, down: Vec<String>, up: Vec<(String, u32)> }
fn page(url: &str) -> Res<String> { let mut b = vec![]; fetch::get(url, |x, _| { b.extend_from_slice(x); if b.len() > 6 << 20 { Err("The answer is too long.".into()) } else { Ok(()) } })?; Ok(String::from_utf8_lossy(&b).into_owned()) }
fn find(place: &str) -> Res<Place> {
    #[cfg(test)] if let Ok(s) = std::env::var("PCPIPER_SPEED") { return Ok(Place { name: "Test".into(), ping: format!("{s}/ping"), down: vec![format!("{s}/down")], up: vec![(format!("{s}/up"), 400_000)] }); }
    let clean = |s: &str| s.chars().filter(|c| !c.is_control()).take(48).collect::<String>();
    Ok(match place {
        "cloudflare" => {
            // Which of its places answers: three letters of the nearest airport.
            let t = page("https://speed.cloudflare.com/cdn-cgi/trace").unwrap_or_default(); let port = t.lines().find_map(|l| l.strip_prefix("colo=")).unwrap_or("");
            Place { name: clean(port), ping: "https://speed.cloudflare.com/__down?bytes=0".into(), down: vec!["https://speed.cloudflare.com/__down?bytes=50000000".into()], up: vec![("https://speed.cloudflare.com/__up".into(), 25_000_000)] }
        }
        "speedtest" => {
            let l: Value = serde_json::from_str(&page("https://www.speedtest.net/api/js/servers?engine=js&limit=5&https_functional=true")?).map_err(|_| "Speedtest gave no usable answer.")?;
            // The nearest five are asked, and the one that answers first is taken, as Speedtest does it itself.
            let near: Vec<(f64, String, String)> = std::thread::scope(|s| l.as_array().into_iter().flatten().take(5).filter_map(|v| { let h = v["host"].as_str().filter(|h| h.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.:".contains(&b)))?.to_string(); let name = format!("{}, {}", v["sponsor"].as_str().unwrap_or(""), v["name"].as_str().unwrap_or("")); Some(s.spawn(move || { let l = fetch::round_trips(&format!("https://{h}/hello"), 2, || true).ok()?; Some((l.into_iter().fold(f64::MAX, f64::min), h, name)) })) }).collect::<Vec<_>>().into_iter().filter_map(|t| t.join().ok()?).collect());
            let (_, h, name) = near.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).ok_or("No server of Speedtest answers.")?;
            Place { name: clean(&name), ping: format!("https://{h}/hello"), down: vec![format!("https://{h}/download?size=50000000")], up: vec![(format!("https://{h}/upload"), 25_000_000)] }
        }
        _ => {
            // Its own page has the word that its server wants to hear.
            let home = page("https://fast.com/")?; let js = home.match_indices("app-").map(|(i, _)| home[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || "-.".contains(*c)).collect::<String>()).find(|j| j.ends_with(".js")).ok_or("Fast gave no usable answer.")?;
            let t = page(&format!("https://fast.com/{js}"))?; let token: String = t.split_once("token:\"").ok_or("Fast gave no usable answer.")?.1.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            let v: Value = serde_json::from_str(&page(&format!("https://api.fast.com/netflix/speedtest/v2?https=true&token={token}&urlCount=5"))?).map_err(|_| "Fast gave no usable answer.")?;
            let l: Vec<(String, String)> = v["targets"].as_array().into_iter().flatten().filter_map(|t| { let u = t["url"].as_str()?; let host = u.strip_prefix("https://")?.split('/').next()?; host.ends_with(".nflxvideo.net").then(|| (u.to_string(), format!("Netflix, {}", t["location"]["city"].as_str().unwrap_or("nearby")))) }).collect(); if l.is_empty() { return Err("Fast named no server.".into()); }
            let part = |u: &str, n: u32| u.replacen("/speedtest?", &format!("/speedtest/range/0-{n}?"), 1);
            Place { name: clean(&l[0].1), ping: part(&l[0].0, 0), down: l.iter().map(|u| part(&u.0, 26_214_400)).collect(), up: l.iter().map(|u| (part(&u.0, 26_214_400), 25_000_000)).collect() }
        }
    })
}
/// What one way of the line did: bits in a second, the best second, how even it was from 0 to 1, bytes, and the delay meanwhile.
struct Flood { mean: f64, peak: f64, steady: f64, used: u64, ping: Option<f64> }
fn middle_of(mut l: Vec<f64>) -> Option<f64> { l.sort_by(f64::total_cmp); l.get(l.len() / 2).copied() }
/// Many connections at once until the time is over. Meanwhile small requests go to `ping`: a full line makes them wait.
fn flood(turn: u32, nth: usize, many: usize, secs: f64, phase: &'static str, ping: &str, one: impl Fn(usize, &dyn Fn(usize) -> Res<()>) -> Res<()> + Sync) -> Res<Flood> {
    let (bytes, from, why) = (AtomicU64::new(0), Instant::now(), Mutex::new(String::new())); state(|s| if TURN.load(Relaxed) == turn { (s.phase, s.since, s.now, s.mean, s.peak) = (phase, Some(from), 0.0, 0.0, 0.0); });
    let on = || TURN.load(Relaxed) == turn && from.elapsed().as_secs_f64() < secs && bytes.load(Relaxed) < MOST; let mut marks: Vec<(f64, u64)> = vec![(0.0, 0)];
    let mut windows = vec![]; let waits = std::thread::scope(|s| {
        let on = &on; let waits = s.spawn(move || { std::thread::sleep(Duration::from_millis(1200)); fetch::round_trips(ping, 200, || { std::thread::sleep(Duration::from_millis(180)); on() }).unwrap_or_default() });
        for i in 0..many { let (one, bytes, why) = (&one, &bytes, &why); s.spawn(move || {
            let mut bad = 0; while on() { let r = one(i, &|n| { bytes.fetch_add(n as u64, Relaxed); if on() { Ok(()) } else { Err("over".into()) } }); if let Err(e) = r { if !on() { return; } bad += 1; *why.lock().unwrap() = e.to_string(); if bad > 3 { return; } std::thread::sleep(Duration::from_millis(250)); } }
        }); }
        while on() {
            std::thread::sleep(Duration::from_secs_f64(1.0 / FINE)); let (t, b) = (from.elapsed().as_secs_f64(), bytes.load(Relaxed)); marks.push((t, b));
            // The last second, so the line does not tremble. The start is in none of it, neither in the curve nor in the peak: at first only the memory of this computer fills, which looks faster than any line.
            let old = marks[marks.len().saturating_sub(FINE as usize + 1)]; let v = (b - old.1) as f64 * 8.0 / (t - old.0).max(0.05); let counts = t >= WARM + 1.0; if counts { windows.push(v); } let from = marks.iter().copied().rfind(|m| m.0 <= WARM.min(t / 3.0)).unwrap_or(marks[0]); let mean = (b - from.1) as f64 * 8.0 / (t - from.0).max(0.1); state(|s| if TURN.load(Relaxed) == turn { (s.now, s.mean, s.peak) = (v, mean, windows.iter().copied().fold(mean, f64::max)); if counts { s.curve.push(json!([nth, (phase == "up") as u8, v.round()])); } });
            if t > 5.0 && b == 0 { break; }
        }
        waits.join().unwrap_or_default()
    });
    let end = marks[marks.len() - 1]; if end.1 == 0 { let w = why.into_inner().unwrap(); return Err(if w.is_empty() { "Nothing came through.".to_string() } else { w }.into()); }
    // Without the start. What stands still for a moment counts too: it is how the line is.
    let start = marks.iter().copied().rfind(|m| m.0 <= WARM.min(end.0 / 3.0)).unwrap_or(marks[0]); let mean = (end.1 - start.1) as f64 * 8.0 / (end.0 - start.0).max(0.1);
    // On a very fast line it can be over before anything counts. Then the average is all there is.
    if windows.is_empty() { windows.push(mean); state(|s| if TURN.load(Relaxed) == turn { for _ in 0..FINE as usize { s.curve.push(json!([nth, (phase == "up") as u8, mean.round()])); } }); }
    let m = windows.iter().sum::<f64>() / windows.len().max(1) as f64; let away = (windows.iter().map(|v| (v - m).powi(2)).sum::<f64>() / windows.len().max(1) as f64).sqrt();
    Ok(Flood { mean, peak: windows.iter().copied().fold(mean, f64::max), steady: if m > 0.0 { (1.0 - away / m).clamp(0.0, 1.0) } else { 0.0 }, used: end.1, ping: middle_of(waits) })
}
fn measure(turn: u32, nth: usize, p: &Place) -> Res<Value> {
    let on = || TURN.load(Relaxed) == turn;
    // The steps before a page: the name, the connection, and all of it until the first answer.
    let host = p.ping.split_once("://").map_or("", |h| h.1).split('/').next().unwrap_or("").to_string(); let (host, port) = host.rsplit_once(':').map_or((host.clone(), 443), |(h, n)| (h.into(), n.parse().unwrap_or(443)));
    let at = line::lookup(&host).ok(); let connect = at.and_then(|a| middle_of((0..3).filter_map(|_| line::connect(a.0, port).ok()).collect())); let from = Instant::now(); let ready = fetch::round_trips(&p.ping, 0, on).ok().map(|_| from.elapsed().as_secs_f64() * 1000.0);
    // Pings show what gets lost: a request of the web is sent again without a word.
    let (back, sent) = at.map_or((vec![], 0), |a| line::pings(a.0, 40, Duration::from_millis(25), on)); let loss = (!back.is_empty()).then(|| 1.0 - back.len() as f64 / sent as f64);
    let mut l = fetch::round_trips(&p.ping, 12, on)?; if back.len() > 9 { l = back; } let shake = if l.len() > 1 { l.windows(2).map(|w| (w[0] - w[1]).abs()).sum::<f64>() / (l.len() - 1) as f64 } else { 0.0 }; l.sort_by(f64::total_cmp); let ping = l.get(l.len() / 2).copied();
    tell(turn, nth, json!({ "server": p.name, "ping": ping, "jitter": shake, "low": l.first(), "high": l.last(), "loss": loss, "dns": at.map(|a| a.1).filter(|t| *t > 0.0), "connect": connect, "ready": ready }));
    let down = flood(turn, nth, 6, DOWN, "down", &p.ping, |i, tell| fetch::get(&p.down[i % p.down.len()], |b, _| tell(b.len())))?;
    tell(turn, nth, json!({ "down": down.mean, "peak_down": down.peak, "steady": down.steady, "ping_down": down.ping, "used": down.used }));
    // A place that takes nothing still told how fast the other way is.
    let up = flood(turn, nth, 4, UP, "up", &p.ping, |i, tell| { let u = &p.up[i % p.up.len()]; fetch::send(&u.0, u.1, tell) }).ok();
    Ok(json!({ "server": p.name, "ping": ping, "jitter": shake, "low": l.first(), "high": l.last(), "loss": loss, "dns": at.map(|a| a.1).filter(|t| *t > 0.0), "connect": connect, "ready": ready, "down": down.mean, "up": up.as_ref().map(|u| u.mean), "peak_down": down.peak, "peak_up": up.as_ref().map(|u| u.peak), "steady": down.steady, "ping_down": down.ping, "ping_up": up.as_ref().and_then(|u| u.ping), "used": down.used + up.as_ref().map_or(0, |u| u.used) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener};
    /// A server that gives and takes as fast as it can.
    #[test]
    fn measures_and_takes_the_middle() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let base = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || for mut c in l.incoming().flatten() { std::thread::spawn(move || loop {
            let mut head = vec![]; let mut b = [0u8; 1]; while !head.ends_with(b"\r\n\r\n") { if c.read(&mut b).unwrap_or(0) == 0 { return; } head.push(b[0]); } let t = String::from_utf8_lossy(&head).to_lowercase();
            let mut left = t.lines().find_map(|l| l.strip_prefix("content-length: ")?.trim().parse::<usize>().ok()).unwrap_or(0); let mut big = vec![0u8; 65536]; while left > 0 { let n = c.read(&mut big[..left.min(65536)]).unwrap_or(0); if n == 0 { return; } left -= n; std::thread::sleep(Duration::from_millis(2)); }
            let n = if t.contains("/down") { 2_000_000 } else { 5 }; if write!(c, "HTTP/1.1 200 x\r\nContent-Length: {n}\r\n\r\n").is_err() { return; } let mut left = n; while left > 0 { let k = left.min(65536); if c.write_all(&big[..k]).is_err() { return; } left -= k; if n > 5 { std::thread::sleep(Duration::from_millis(2)); } }
        }); });
        unsafe { std::env::set_var("PCPIPER_SPEED", &base); } state(|s| s.last.clear()); assert!(answer(&json!({ "start": ["nobody"] })).is_err());
        answer(&json!({ "start": ["fast"] })).unwrap(); let mut seen = std::collections::HashSet::new(); let v = loop { let v = answer(&Value::Null).unwrap(); seen.insert(v["phase"].as_str().unwrap().to_string()); if v["on"] == false { break v; } std::thread::sleep(Duration::from_millis(60)); };
        assert!(seen.contains("down") && seen.contains("up"), "{seen:?}"); let r = &v["results"]["fast"]; assert!(r["down"].as_f64().unwrap() > 1e6 && r["up"].as_f64().unwrap() > 1e6 && r["ping"].as_f64().unwrap() < 200.0, "{v}"); for k in ["low", "high", "connect", "ready", "peak_down", "peak_up", "steady", "ping_down", "used"] { assert!(r[k].as_f64().is_some_and(|v| v > 0.0), "{k} {r}"); } assert_eq!(r["loss"], 0.0); assert!(r["peak_down"].as_f64() >= r["down"].as_f64() && r["steady"].as_f64() <= Some(1.0)); assert!(v["curve"].as_array().unwrap().len() > 25); { let l = v["curve"].as_array().unwrap(); for (way, k) in [(0, "peak_down"), (1, "peak_up")] { let top = l.iter().filter(|c| c[1] == way).filter_map(|c| c[2].as_f64()).fold(0.0, f64::max); assert!((top - r[k].as_f64().unwrap()).abs() <= 1.0 || top < r[k].as_f64().unwrap(), "the curve is never above its peak"); } } assert!(records::places(v["last"][0]["ts"].as_i64().unwrap()).is_null() || records::places(v["last"][0]["ts"].as_i64().unwrap())["fast"]["down"].is_number());
        // Stopped at once, and nothing of it is written down.
        answer(&json!({ "start": ["fast", "cloudflare"] })).unwrap(); std::thread::sleep(Duration::from_millis(400)); let v = answer(&json!("stop")).unwrap(); assert_eq!(v["on"], false); assert_eq!(v["last"].as_array().unwrap().len(), 1);
        let mut m = serde_json::Map::new(); for (k, d) in [("a", json!({ "down": 100.0, "up": 20.0 })), ("b", json!({ "down": 50.0, "up": null })), ("c", json!({ "error": "x" }))] { m.insert(k.into(), d); } let v = middle(&m); assert_eq!((v["down"].as_f64(), v["up"].as_f64(), v["n"].as_u64()), (Some(75.0), Some(20.0), Some(2)));
    }
    /// Really asks the three places. Only by hand: it takes data.
    #[test]
    #[ignore]
    fn asks_the_real_ones() { state(|s| s.read = true); for p in PLACES { match find(p) { Ok(f) => println!("{p}: {} server(s), delay {:?}", f.down.len(), fetch::round_trips(&f.ping, 3, || true)), Err(e) => panic!("{p}: {e}") } } }
}
