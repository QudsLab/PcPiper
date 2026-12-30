// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Watches the way into the own network: whether somebody took the place of the router, or offers a copy of the
//! Wi-Fi network. Only what Windows knows anyway is compared; nothing is sent.
use crate::win::{lan::Neighbour, wifi::Air};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::Ipv4Addr, time::{Duration, Instant}};

#[derive(Default)]
pub struct Router { base: Option<(Vec<Ipv4Addr>, Ipv4Addr, String)>, /** When it was last seen. */ seen: Option<Instant>, pub bad: String }
impl Router {
    /// Gives back a warning when it is a new one. Another network, or a pause, begins anew: there another router is right.
    pub fn step(&mut self, ours: &[Ipv4Addr], router: Option<Ipv4Addr>, all: &[Neighbour], now: Instant) -> Option<String> {
        if self.seen.is_some_and(|t| now.duration_since(t) > Duration::from_secs(40)) || self.base.as_ref().is_some_and(|b| b.0 != ours || router.is_some_and(|r| r != b.1)) { *self = Router::default(); }
        let r = router?; let mac = &all.iter().find(|n| n.ip == r)?.mac; self.seen = Some(now);
        let Some((_, _, was)) = &self.base else { self.base = Some((ours.to_vec(), r, mac.clone())); return None };
        if was == mac { self.bad.clear(); return None; }
        let other = all.iter().find(|n| n.mac == *mac && n.ip != r).map_or(String::new(), |n| format!(", the device at {}", n.ip));
        let say = format!("The router {r} was {was} and is now {mac}{other}"); if say == self.bad { return None; } self.bad = say.clone(); Some(say)
    }
    /// The person knows why.
    pub fn trust(&mut self) { *self = Router::default(); }
}

/// What was learned about a network with this name.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Known { open: bool, stations: Vec<String> }
/// The makers of two stations are the same. Routers with several networks change other bits of the first number.
fn alike(a: &str, b: &str) -> bool { a.get(3..8).is_some() && a.get(3..8) == b.get(3..8) }
/// `now` is the network this computer is in, `near` are all it hears. The second is true when `known` has to be written down.
pub fn twin(now: &Air, near: &[Air], known: &mut HashMap<String, Known>) -> (Option<String>, bool) {
    let n = &now.name; if n.is_empty() || now.station.is_empty() { return (None, false); }
    let Some(k) = known.get_mut(n) else { known.insert(n.clone(), Known { open: now.open, stations: vec![now.station.clone()] }); return (None, true) };
    if now.open && !k.open { return (Some(format!("“{n}” had a password before and has none now. This may be a copy of it")), false); }
    if !now.open && near.iter().any(|a| a.name == *n && a.open) { return (Some(format!("There is a second “{n}” without a password near you. This may be a copy of it")), false); }
    if k.stations.contains(&now.station) { return (None, false); }
    let strange = !k.stations.iter().any(|s| alike(s, &now.station)); k.stations.push(now.station.clone()); if k.stations.len() > 64 { k.stations.remove(0); }
    (strange.then(|| format!("“{n}” comes from a device that was not there before, {}. A new router or repeater does that too", now.station)), true)
}

#[test]
fn notices_another_router() {
    let (a, z) = (Ipv4Addr::new(192, 168, 0, 5), Ipv4Addr::new(192, 168, 0, 1)); let n = |ip: [u8; 4], mac: &str| Neighbour { mac: mac.into(), ip: ip.into(), sure: true }; let t = Instant::now(); let s = |n: u64| t + Duration::from_secs(n); let mut r = Router::default();
    let good = [n([192, 168, 0, 1], "AA"), n([192, 168, 0, 9], "BB")]; let bad = [n([192, 168, 0, 1], "BB"), n([192, 168, 0, 9], "BB")];
    assert_eq!(r.step(&[a], Some(z), &good, s(0)), None); assert_eq!(r.step(&[a], Some(z), &good, s(5)), None); let w = r.step(&[a], Some(z), &bad, s(10)).unwrap(); assert!(w.ends_with("is now BB, the device at 192.168.0.9"), "{w}"); assert_eq!((r.step(&[a], Some(z), &bad, s(15)), r.bad.is_empty()), (None, false)); assert_eq!((r.step(&[a], Some(z), &good, s(20)), r.bad.as_str()), (None, ""));
    // Somewhere else, after a pause, or because the person said so, it is right.
    assert_eq!(r.step(&[Ipv4Addr::new(192, 168, 0, 7)], Some(z), &bad, s(25)), None); assert_eq!(r.step(&[Ipv4Addr::new(192, 168, 0, 7)], Some(z), &good, s(90)), None); assert!(r.step(&[Ipv4Addr::new(192, 168, 0, 7)], Some(z), &bad, s(95)).is_some()); r.trust(); assert_eq!(r.step(&[Ipv4Addr::new(192, 168, 0, 7)], Some(z), &bad, s(100)), None);
}
#[test]
fn notices_a_copy_of_the_wifi() {
    let air = |name: &str, station: &str, open: bool| Air { name: name.into(), station: station.into(), open }; let mut k = HashMap::new(); let home = air("Home", "AA:11:22:00:00:01", false);
    assert_eq!(twin(&home, std::slice::from_ref(&home), &mut k), (None, true)); assert_eq!(twin(&home, &[home.clone(), air("Cafe", "CC:00:00:00:00:01", true)], &mut k), (None, false)); assert_eq!(twin(&air("Home", "AE:11:22:00:00:09", false), &[], &mut k), (None, true), "another part of the same set");
    assert!(twin(&home, &[air("Home", "DD:00:00:00:00:01", true)], &mut k).0.unwrap().contains("second")); assert!(twin(&air("Home", "DD:00:00:00:00:01", true), &[], &mut k).0.unwrap().contains("had a password")); assert!(twin(&air("Home", "DD:44:55:00:00:01", false), &[], &mut k).0.unwrap().contains("not there before")); assert_eq!(twin(&air("Home", "DD:44:55:00:00:01", false), &[], &mut k), (None, false)); assert_eq!(twin(&air("Cafe", "CC:00:00:00:00:01", true), &[], &mut k), (None, true));
}
