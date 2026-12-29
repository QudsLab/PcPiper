// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What can be told of a packet without another program: of which kind it is, whether somebody could read it, and
//! the small language to look for some of them.
use crate::Packet;

/// The first is number 1. The numbers of the first five are older than the rest, so "Other" stands in the middle.
pub const KINDS: [&str; 12] = ["HTTPS", "HTTP/3", "HTTP", "DNS", "Other", "Ping", "SSH", "Mail", "File sharing", "Time", "Local network", "Remote desktop"];
pub fn kind(port: u16, udp: bool) -> u8 {
    match (port, udp) { (443, false) => 1, (443, true) => 2, (80, _) => 3, (53 | 853, _) => 4, (0, false) => 6, (22, false) => 7, (25 | 110 | 143 | 465 | 587 | 993 | 995, false) => 8, (139 | 445, false) => 9, (123, true) => 10, (67 | 68 | 137 | 138 | 546 | 547 | 1900 | 5353 | 5355, true) => 11, (3389, _) => 12, _ => 5 }
}
/// Whether what is inside could be read by anybody on the way.
pub const EMPTY: u8 = 1; pub const READABLE: u8 = 2; pub const SEALED: u8 = 3; pub const UNCLEAR: u8 = 4;
pub const SEALS: [&str; 4] = ["Nothing inside", "Readable", "Encrypted", "Not clear"];
/// The beginning of what a packet carries is enough for it.
pub fn seal(port: u16, udp: bool, data: &[u8]) -> u8 {
    if data.is_empty() { return EMPTY; } if port == 0 && !udp { return READABLE; }
    if !udp && data.len() > 4 && (20..=23).contains(&data[0]) && data[1] == 3 { return SEALED; }
    // File sharing says at the beginning whether it is encrypted.
    if port == 445 || port == 139 { if let Some([a, b'S', b'M', b'B']) = data.get(4..8) { return if *a == 0xfd { SEALED } else { READABLE }; } }
    match (port, udp) { (443 | 853 | 465 | 993 | 995 | 22 | 5228 | 8443, false) | (443 | 853 | 51820, true) => return SEALED, (53 | 67 | 68 | 80 | 123 | 137 | 138 | 546 | 547 | 1900 | 5353 | 5355, _) => return READABLE, _ => {} }
    let n = data.len().min(192); let good = data[..n].iter().filter(|b| matches!(b, 9 | 10 | 13 | 32..=126)).count(); if good * 10 >= n * 8 { READABLE } else { UNCLEAR }
}
/// Its flags of TCP: 1 ends, 2 opens, 4 breaks off, 16 confirms.
pub fn flags(p: &Packet) -> u8 { if p.udp || p.head.is_empty() { return 0; } if p.port == 0 { return 0; } top(&p.head).and_then(|t| p.head.get(t.0 + 13)).copied().unwrap_or(0) }
/// Where the head of the internet ends, and what comes after it: 6 is TCP, 17 UDP, 1 and 58 notes about the network.
/// None: a later piece of a packet, which has no ports, or no packet at all.
pub fn top(b: &[u8]) -> Option<(usize, u8)> {
    match b.first()? >> 4 {
        4 => { let n = (b[0] & 15) as usize * 4; (n >= 20 && b.len() >= 20 && u16::from_be_bytes([b[6], b[7]]) & 0x1fff == 0).then(|| (n, b[9])) }
        6 => { let (mut at, mut kind) = (40, *b.get(6)?); for _ in 0..8 { match kind { 0 | 43 | 60 => { kind = *b.get(at)?; at += (*b.get(at + 1)? as usize + 1) * 8; } 51 => { kind = *b.get(at)?; at += (*b.get(at + 1)? as usize + 2) * 4; } 44 => { if u16::from_be_bytes([*b.get(at + 2)?, *b.get(at + 3)?]) & 0xfff8 != 0 { return None; } kind = *b.get(at)?; at += 8; } _ => return (b.len() >= at).then_some((at, kind)) } } None }
        _ => None,
    }
}
/// The names that a packet tells of addresses: from the answer of a name server, and from the hello to a server.
pub fn names(p: &Packet) -> Vec<(String, String)> {
    if let Some(n) = p.says.strip_prefix("Says hello to ").and_then(|s| s.split(',').next()) { return vec![(p.ip.clone(), n.into())]; }
    if kind(p.port, p.udp) != 4 { return vec![]; }
    p.says.split_once(" is at ").map_or(vec![], |(n, l)| l.split(", ").filter(|a| a.parse::<std::net::IpAddr>().is_ok()).map(|a| (a.to_string(), n.to_string())).collect())
}

/// What one packet of a conversation did, for a drawing of it.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Step { pub ts: f64, pub out: bool, pub does: String, pub size: u32 }
pub fn step(p: &Packet) -> Step {
    let (f, n) = (flags(p), (p.size as usize).saturating_sub(p.head.len()) as u32);
    let does = if !p.udp && p.port != 0 { if f & 2 != 0 { if f & 16 != 0 { "Takes the connection" } else { "Asks for a connection" } } else if f & 4 != 0 { "Breaks off" } else if n == 0 || p.data.is_empty() { if f & 1 != 0 { "Says goodbye" } else { "Got it" } } else { "" } } else { "" };
    Step { ts: p.ts, out: p.out, does: if !does.is_empty() { does.into() } else if p.says.is_empty() { "Data".into() } else { p.says.clone() }, size: n }
}

/// What is known of a packet when it is looked at.
pub struct Look<'a> { pub app: &'a str, pub ip: &'a str, pub name: &'a str, pub port: u16, pub local: u16, pub udp: bool, pub out: bool, pub size: u32, pub flags: u8, pub seal: u8 }
#[derive(Clone, Debug, PartialEq)]
enum Test { App(String), Ip(String), Port(u16), More(u32), Less(u32), Udp(bool), Out(bool), Seal(u8), Flag(u8), Kind(u8), Six(bool), Text(String) }
/// `app:chrome port:443 size>1000 not dns`. Words beside each other must all fit; `or` begins another try. Also understands
/// the usual words of Wireshark, such as `tcp.port == 443` and `ip.addr == 1.1.1.1`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query(Vec<Vec<(bool, Test)>>);
pub fn query(s: &str) -> Query {
    // Words, what stands in quotes as one. A sign between a name and a value belongs to both.
    let mut words: Vec<(String, bool)> = vec![]; let mut now = String::new(); let (mut quote, mut had) = (false, false);
    for c in s.to_lowercase().chars().chain([' ']) { if c == '"' { quote = !quote; had = true; } else if c.is_whitespace() && !quote { if !now.is_empty() || had { words.push((std::mem::take(&mut now), had)); had = false; } } else { now.push(c); } } if !now.is_empty() { words.push((now, true)); }
    let sign = |w: &(String, bool)| !w.1 && ["==", "=", ">", "<", ">=", "<=", "contains"].contains(&w.0.as_str()); let mut l: Vec<(String, bool)> = vec![]; let mut i = 0;
    while i < words.len() { if i + 2 < words.len() && sign(&words[i + 1]) { let op = if words[i + 1].0 == "contains" { ":" } else { &words[i + 1].0 }; l.push((format!("{}{op}{}", words[i].0, words[i + 2].0), false)); i += 3; } else { l.push(words[i].clone()); i += 1; } }
    let mut out: Vec<Vec<(bool, Test)>> = vec![vec![]]; let mut not = false;
    for (w, quoted) in l {
        if !quoted { match w.as_str() { "and" | "&&" => continue, "or" | "||" => { out.push(vec![]); continue; } "not" | "!" => { not = !not; continue; } _ => {} } }
        let mut w = w.as_str(); if !quoted && w.len() > 1 { if let Some(x) = w.strip_prefix(['-', '!']) { w = x; not = !not; } }
        let pair = w.find([':', '=', '>', '<']).filter(|i| *i > 0).map(|i| { let v = w[i..].trim_start_matches([':', '=', '>', '<']); (&w[..i], w[i..].chars().next().unwrap(), v.trim_matches('"')) });
        let test = pair.filter(|p| !p.2.is_empty()).and_then(|(k, op, v)| Some(match k {
            "app" | "program" => Test::App(v.into()), "ip" | "ip.addr" | "ip.src" | "ip.dst" | "addr" | "server" | "host" | "http.host" | "dns.qry.name" => Test::Ip(v.into()), "port" | "tcp.port" | "udp.port" => Test::Port(v.parse().ok()?),
            "size" | "len" | "frame.len" => { let n: u32 = v.parse().ok()?; if op == '<' { Test::Less(n) } else { Test::More(n) } } "text" | "frame" | "data" => Test::Text(v.into()), _ => return None }))
        .or_else(|| if quoted { None } else { Some(match w {
            "tcp" => Test::Udp(false), "udp" => Test::Udp(true), "out" | "sent" => Test::Out(true), "in" | "received" => Test::Out(false), "empty" => Test::Seal(EMPTY), "readable" => Test::Seal(READABLE), "encrypted" => Test::Seal(SEALED), "syn" => Test::Flag(2), "fin" => Test::Flag(1), "rst" | "reset" => Test::Flag(4),
            "tls" | "https" => Test::Kind(1), "quic" | "http3" | "http/3" => Test::Kind(2), "http" => Test::Kind(3), "dns" => Test::Kind(4), "icmp" | "ping" => Test::Kind(6), "ssh" => Test::Kind(7), "smb" => Test::Kind(9), "ntp" => Test::Kind(10), "rdp" => Test::Kind(12), "dhcp" => Test::Port(67), "mdns" => Test::Port(5353), "ssdp" => Test::Port(1900), "ipv6" => Test::Six(true), "ipv4" => Test::Six(false), _ => return None }) });
        out.last_mut().unwrap().push((not, test.unwrap_or_else(|| Test::Text(w.into())))); not = false;
    }
    out.retain(|l| !l.is_empty()); Query(out)
}
impl Query {
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    /// `inside` says whether a text is in what the packet carries. It is asked last, because it takes longest.
    pub fn fits(&self, p: &Look, mut inside: impl FnMut(&str) -> bool) -> bool {
        self.0.is_empty() || self.0.iter().any(|l| [false, true].iter().all(|late| l.iter().filter(|t| matches!(t.1, Test::Text(_)) == *late).all(|(not, t)| *not != match t {
            Test::App(s) => p.app.to_lowercase().contains(s.as_str()), Test::Ip(s) => (if s.parse::<std::net::IpAddr>().is_ok() { p.ip == *s } else { p.ip.starts_with(s.as_str()) }) || p.name.to_lowercase().contains(s.as_str()), Test::Port(n) => p.port == *n || p.local == *n, Test::More(n) => p.size > *n, Test::Less(n) => p.size < *n,
            Test::Udp(u) => p.udp == *u && (*u || p.port != 0), Test::Out(o) => p.out == *o, Test::Seal(s) => p.seal == *s, Test::Flag(f) => p.flags & f != 0, Test::Kind(k) => kind(p.port, p.udp) == *k, Test::Six(s) => p.ip.contains(':') == *s,
            Test::Text(s) => p.app.to_lowercase().contains(s.as_str()) || p.ip.contains(s.as_str()) || p.name.to_lowercase().contains(s.as_str()) || p.port.to_string() == *s || inside(s) })))
    }
}

#[test]
fn looks_for_packets() {
    let p = Look { app: "Google Chrome", ip: "1.2.3.4", name: "cdn.example.com", port: 443, local: 5000, udp: false, out: true, size: 900, flags: 18, seal: SEALED }; let is = |q: &str| query(q).fits(&p, |s| "secret word".contains(s));
    for q in ["", "ipv4", "chrome", "app:chrome port:443", "tcp.port == 443", "ip.addr==1.2.3", "size>800 size<1000", "not dns", "-udp syn encrypted", "dns or tls", "\"secret word\"", "server:example", "443", "frame contains secret", "!rst && out", "ip:1.2.3.4", "not app:\"google earth\" app:\"google chrome\""] { assert!(is(q), "{q}"); }
    for q in ["udp", "ipv6", "mdns", "firefox", "port:80", "size>900", "not chrome", "in", "readable", "dns or http", "\"other word\"", "ip:2.", "ip:1.2.3.40", "not app:\"google chrome\"", "chrome udp"] { assert!(!is(q), "{q}"); }
    for q in ["\"", ":", "port:", "a:b:c", "not", "or or", "size>x", "- !", "é\"ö", "== =="] { let _ = is(q); } assert!(query(" and or ").is_empty());
}
#[test]
fn knows_what_is_encrypted() {
    assert_eq!([seal(443, false, &[23, 3, 3, 0, 1]), seal(80, false, b"GET / HTTP"), seal(443, true, &[1]), seal(9999, false, b"hello there"), seal(9999, false, &[0, 200, 1, 7, 250, 3]), seal(443, false, &[]), seal(9999, false, &[23, 3, 3, 0, 9, 1])], [SEALED, READABLE, SEALED, READABLE, UNCLEAR, EMPTY, SEALED]);
    let p = |says: &str, port| Packet { says: says.into(), ip: "1.1.1.1".into(), port, udp: port == 53, ..Default::default() }; assert_eq!(names(&p("a.example is at 1.2.3.4, ::1", 53)).len(), 2); assert_eq!(names(&p("Says hello to b.example, encrypted from here on", 443)), [("1.1.1.1".to_string(), "b.example".to_string())]); assert!(names(&p("x is at 9.9.9.9", 80)).is_empty());
    assert_eq!((KINDS[kind(443, false) as usize - 1], KINDS[kind(5000, true) as usize - 1], KINDS[kind(0, false) as usize - 1]), ("HTTPS", "Other", "Ping"));
}
