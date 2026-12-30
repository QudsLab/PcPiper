// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Warmer light in the evening: by the sun of the place, or from one hour to another. It comes and goes slowly.
use crate::*;
use std::sync::atomic::AtomicU32;

/// Minutes until it is all there, and until it is gone again.
const FADE: f64 = 45.0;
const DAY: f64 = 1440.0;
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan { on: bool, sun: bool, /** Minutes of the day. */ from: f64, to: f64, warm: f64 }
fn plan() -> Plan {
    let v = setting("evening"); let m = |k: &str, or: f64| v[k].as_f64().filter(|m| (0.0..DAY).contains(m)).unwrap_or(or);
    Plan { on: v["on"] == true, sun: v["sun"] != false, from: m("from", 1200.0), to: m("to", 420.0), warm: v["warm"].as_f64().map_or(0.55, |w| w.clamp(0.05, 1.0)) }
}
static TURN: AtomicU32 = AtomicU32::new(0);

/// When the sun goes down and comes up, in minutes of the clock on the wall. The night may last the whole day in winter, or not come at all.
fn sun(lat: f64, lon: f64, day: f64, zone: f64) -> Option<(f64, f64)> {
    let a = std::f64::consts::TAU * (day - 81.0) / 365.0; let tilt = (23.44f64).to_radians() * a.sin(); let lat = lat.clamp(-89.0, 89.0).to_radians();
    // The sun stands a little below the edge when its last light goes.
    let c = ((-0.833f64).to_radians().sin() - lat.sin() * tilt.sin()) / (lat.cos() * tilt.cos()); if c <= -1.0 { return None; }
    let half = if c >= 1.0 { 0.0 } else { c.acos().to_degrees() * 4.0 }; let shift = 9.87 * (2.0 * a).sin() - 7.53 * a.cos() - 1.5 * a.sin(); let noon = 720.0 - 4.0 * lon - shift + zone * 60.0;
    Some(((noon + half).rem_euclid(DAY), (noon - half).rem_euclid(DAY)))
}
/// How much of it is there at a minute: 0 by day, 1 in the night.
fn part(now: f64, from: f64, to: f64) -> f64 { let long = (to - from).rem_euclid(DAY); let long = if long < 1.0 { DAY } else { long }; let at = (now - from).rem_euclid(DAY); if at >= long { 0.0 } else if long >= DAY { 1.0 } else { let f = FADE.min(long / 2.0); (at / f).min((long - at) / f).clamp(0.0, 1.0) } }
fn hours(p: &Plan) -> Option<(f64, f64)> {
    if !p.sun { return Some((p.from, p.to)); }
    let zone = desk::zone() as f64 / 3600.0; let code = setting("home").as_str().filter(|c| c.len() == 2).map(String::from).unwrap_or_else(backend::home_country);
    // A wide country has several clocks. Then the clock tells better where one is.
    let (lon, lat) = pcpiper_ui::world::land(&code).map_or((zone * 15.0, 40.0), |l| l.degrees()); let lon = if (lon - zone * 15.0).abs() > 20.0 { zone * 15.0 } else { lon };
    sun(lat, lon, (whoisthere_core::now() as f64 / 86400.0) % 365.25 + 1.0, zone)
}
fn minute() -> f64 { (whoisthere_core::now() + desk::zone()).rem_euclid(86400) as f64 / 60.0 }
fn share(p: &Plan) -> f64 { hours(p).map_or(0.0, |h| part(minute(), h.0, h.1)) }

/// null: how it stands. Otherwise what shall change: `on`, `sun`, `from`, `to`, `warm`.
pub fn answer(q: &Value) -> Result<Value, String> {
    if let Some(m) = q.as_object() {
        let p = plan(); let mut v = json!({ "on": p.on, "sun": p.sun, "from": p.from, "to": p.to, "warm": p.warm }); for k in ["on", "sun", "from", "to", "warm"] { if let Some(x) = m.get(k) { v[k] = x.clone(); } } keep("evening", &v); if example() {} else if plan().on { resume(); } else { stop(); screens::evening(0.0, false); }
    }
    let p = plan(); let h = hours(&p); let now = share(&p); Ok(json!({ "on": p.on, "sun": p.sun, "from": h.map(|h| h.0), "to": h.map(|h| h.1), "warm": p.warm, "now": if p.on { now } else { 0.0 }, "minute": minute(), "day": (0..48).map(|i| h.map_or(0.0, |h| part(i as f64 * 30.0 + 15.0, h.0, h.1))).collect::<Vec<_>>() }))
}
use super::screens;
pub fn stop() { TURN.fetch_add(1, Relaxed); }
pub fn resume() {
    let turn = TURN.fetch_add(1, Relaxed) + 1; let mut p = plan(); if !p.on { return; } screens::evening(share(&p) * p.warm, true);
    std::thread::spawn(move || { let mut n = 0u32; loop { std::thread::sleep(Duration::from_secs(15)); n += 1; if TURN.load(Relaxed) != turn { return; } if n.is_multiple_of(4) { p = plan(); } let to = share(&p) * p.warm; if TURN.load(Relaxed) != turn { return; } screens::evening(to, n.is_multiple_of(4)); } });
}

#[test]
fn the_evening_comes_and_goes() {
    assert_eq!([part(720.0, 1200.0, 420.0), part(1200.0, 1200.0, 420.0), part(0.0, 1200.0, 420.0), part(419.9, 1200.0, 420.0) .round(), part(421.0, 1200.0, 420.0)], [0.0, 0.0, 1.0, 0.0, 0.0]); assert!((part(1222.5, 1200.0, 420.0) - 0.5).abs() < 1e-9); assert_eq!(part(5.0, 600.0, 600.0), 1.0);
    let near = |a: f64, h: f64, m: f64| (a - h * 60.0 - m).abs() < 12.0;
    // Dhaka at the end of December: down at 17:20, up at 6:39. Berlin in June: down at 21:33, up at 4:43.
    let (d, u) = sun(23.8, 90.4, 361.0, 6.0).unwrap(); assert!(near(d, 17.0, 20.0) && near(u, 6.0, 39.0), "{d} {u}"); let (d, u) = sun(52.5, 13.4, 172.0, 2.0).unwrap(); assert!(near(d, 21.0, 33.0) && near(u, 4.0, 43.0), "{d} {u}");
    assert!(sun(78.0, 15.0, 172.0, 2.0).is_none()); let (d, u) = sun(78.0, 15.0, 355.0, 1.0).unwrap(); assert_eq!(part(720.0, d, u), 1.0);
    let (lon, lat) = pcpiper_ui::world::land("BD").unwrap().degrees(); assert!((lon - 90.3).abs() < 1.5 && (lat - 23.8).abs() < 1.5, "{lon} {lat}");
}
