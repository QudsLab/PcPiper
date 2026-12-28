// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Numbers by which a server knows this computer again, also after a new installation. They are never told as they are:
//! each is turned into a sum that can not be turned back. Making one takes many rounds, because an address of a network
//! card is short enough to be guessed otherwise.
use crate::win::{fetch::sha256, ids};
use std::collections::BTreeMap;

const ROUNDS: usize = 5000;
/// The same on every system and in every version, else nobody is known again.
fn sum(kind: &str, value: &str) -> String { let mut s = format!("pcpiper/{kind}/{}", value.trim().to_lowercase()); for _ in 0..ROUNDS { s = sha256(s.as_bytes()); } s.truncate(32); s }
/// Makers often leave the place empty, or write the same into every board.
fn real(v: &str) -> bool {
    let v = v.trim().to_lowercase(); let plain: String = v.chars().filter(|c| c.is_alphanumeric()).collect(); let first = plain.chars().next();
    plain.len() >= 4 && !plain.chars().all(|c| Some(c) == first) && !plain.starts_with("03000200040005000006") && !["default string", "to be filled", "system serial", "not specified", "not applicable", "none", "serial number", "o.e.m", "0123456789", "123456789", "invalid"].iter().any(|b| v.starts_with(b))
}
fn sums(l: Vec<(&'static str, String)>) -> BTreeMap<&'static str, Vec<String>> {
    let mut o: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    for (k, v) in l { if real(&v) { let s = sum(k, &v); let e = o.entry(k).or_default(); if !e.contains(&s) && e.len() < 8 { e.push(s); } } }
    for l in o.values_mut() { l.sort(); } o
}
/// `machine`: this installation of the system. `hardware` and `board`: the computer itself. `net`, `disk`, `gpu`: its parts.
pub fn all() -> BTreeMap<&'static str, Vec<String>> { sums(ids::all()) }
pub fn processor() -> String { ids::processor().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_nothing_as_it_is_and_always_the_same() {
        let l = || vec![("net", "0011AABBCCDD".to_string()), ("net", "0011aabbccdd ".into()), ("board", "Default string".into()), ("hardware", "00000000-0000-0000-0000-000000000000".into()), ("hardware", "ffffffffffffffffffffffffffffffff".into()), ("machine", String::new())];
        let a = sums(l()); assert_eq!(a.keys().collect::<Vec<_>>(), [&"net"]); assert_eq!(a["net"].len(), 1); assert_eq!(a["net"][0].len(), 32); assert_eq!(a, sums(l())); assert!(!format!("{a:?}").to_lowercase().contains("aabbccdd")); assert_ne!(sum("net", "0011aabbccdd"), sum("disk", "0011aabbccdd"));
    }
    #[test]
    fn this_computer_is_known_again() { let raw = ids::all(); let a = all(); assert_eq!(a, all()); println!("{:?}", a.iter().map(|(k, v)| (*k, v.len())).collect::<Vec<_>>()); let said = format!("{a:?}"); for (_, v) in raw { assert!(v.len() < 6 || !said.contains(&v)); } if cfg!(any(windows, target_os = "macos")) { assert!(a.contains_key("machine")); } }
}
