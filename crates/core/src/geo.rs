// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Which country an address belongs to, from a table inside the program. Nothing is asked over the network.
//!
//! `geo.bin` is made by `tools/geo.mjs`: "WITG", the number of countries, their two letters, the number of
//! IPv4 and IPv6 ranges, then the starts (4 and 8 bytes) and the country of each range (1 byte).
use std::net::IpAddr;

static DATA: &[u8] = include_bytes!("geo.bin");
struct Table { names: &'static [u8], four: &'static [u8], four_of: &'static [u8], six: &'static [u8], six_of: &'static [u8] }
fn table() -> Table {
    let n = |o: usize| u32::from_le_bytes(DATA[o..o + 4].try_into().unwrap()) as usize;
    let (c, a, b) = (n(4), n(8), n(12));
    let (names, rest) = DATA[16..].split_at(c * 2);
    let (four, rest) = rest.split_at(a * 4);
    let (four_of, rest) = rest.split_at(a);
    let (six, six_of) = rest.split_at(b * 8);
    Table { names, four, four_of, six, six_of }
}

/// Two letters, "LAN" for the own network, or empty when nobody knows.
pub fn country(ip: IpAddr) -> &'static str {
    let near = match ip {
        IpAddr::V4(a) => a.is_private() || a.is_link_local() || a.is_loopback() || a.is_multicast() || a.is_broadcast(),
        IpAddr::V6(a) => a.is_loopback() || a.is_multicast() || a.segments()[0] & 0xfe00 == 0xfc00 || a.segments()[0] & 0xffc0 == 0xfe80,
    };
    if near { return "LAN"; }
    if ip.is_unspecified() { return ""; }
    let t = table();
    let which = match ip {
        IpAddr::V4(a) => last(t.four_of.len(), |i| u32::from_le_bytes(t.four[i * 4..i * 4 + 4].try_into().unwrap()) <= u32::from(a)).map(|i| t.four_of[i]),
        IpAddr::V6(a) => { let top = (u128::from(a) >> 64) as u64; last(t.six_of.len(), |i| u64::from_le_bytes(t.six[i * 8..i * 8 + 8].try_into().unwrap()) <= top).map(|i| t.six_of[i]) }
    };
    match which { Some(i) if i > 0 => { let o = (i as usize - 1) * 2; std::str::from_utf8(&t.names[o..o + 2]).unwrap_or("") } _ => "" }
}
/// An address of the open net. All others are at home, or stand for nobody, so there is nothing to ask about them.
pub fn is_open(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => { let [x, y, z, _] = a.octets(); country(ip) != "LAN" && x != 0 && x < 224 && !(x == 100 && y & 0xc0 == 64 || x == 192 && y == 0 && (z == 0 || z == 2) || x == 198 && y & 0xfe == 18 || x == 198 && y == 51 && z == 100 || x == 203 && y == 0 && z == 113) }
        IpAddr::V6(a) => match a.to_ipv4_mapped() { Some(a) => is_open(a.into()), None => { let s = a.segments(); s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && s[1] == 0xdb8) } }
    }
}
/// The country of an address as it stands in the log. Many small servers of one country are one line there, with the country in its place.
pub fn of(ip: &str) -> &str { if is_land(ip) { ip } else { ip.parse().map_or("", country) } }
pub fn is_land(ip: &str) -> bool { matches!(ip.len(), 2 | 3) && ip.bytes().all(|b| b.is_ascii_uppercase()) }
/// The last of `n` sorted entries that fits.
fn last(n: usize, fits: impl Fn(usize) -> bool) -> Option<usize> {
    let (mut lo, mut hi) = (0, n);
    while lo < hi { let m = (lo + hi) / 2; if fits(m) { lo = m + 1 } else { hi = m } }
    lo.checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_open_net_is_asked_about() { for (a, b) in [("8.8.8.8", true), ("100.63.1.1", true), ("2001:4860:4860::8888", true), ("10.1.2.3", false), ("100.100.1.1", false), ("203.0.113.9", false), ("224.0.0.1", false), ("255.255.255.255", false), ("0.0.0.0", false), ("::1", false), ("fe80::1", false), ("fd00::1", false), ("2001:db8::1", false), ("::ffff:192.168.0.1", false)] { assert_eq!(is_open(a.parse().unwrap()), b, "{a}"); } }
    #[test]
    fn knows_countries() {
        let c = |s: &str| country(s.parse().unwrap());
        assert_eq!((c("192.168.1.1"), c("fe80::1"), c("127.0.0.1"), c("0.0.0.0")), ("LAN", "LAN", "LAN", ""));
        assert_eq!((c("8.8.8.8"), c("193.0.6.139"), c("2001:4860:4860::8888"), c("202.4.96.1")), ("US", "NL", "US", "BD")); assert_eq!((of("8.8.8.8"), of("BR"), of("LAN"), of(""), of("::"), is_land("::1")), ("US", "BR", "LAN", "", "", false));
    }
}
