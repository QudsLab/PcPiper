// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! One packet taken apart: each field of its heads and of what it carries, and which bytes it stands in.
use whoisthere_model::{packets as tell, Packet};

#[derive(Clone, Debug, PartialEq)]
pub struct Field { pub group: &'static str, pub name: String, pub value: String, /** From and to in all of its bytes, the heads first. */ pub at: (usize, usize) }
struct Out<'a> { b: &'a [u8], l: Vec<Field>, group: &'static str }
impl Out<'_> {
    fn add(&mut self, name: &str, value: impl Into<String>, from: usize, n: usize) { let len = self.b.len(); self.l.push(Field { group: self.group, name: name.into(), value: value.into(), at: (from.min(len), (from + n).min(len)) }); }
    fn two(&self, i: usize) -> u16 { self.b.get(i..i + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]])) }
    fn four(&self, i: usize) -> u32 { self.b.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])) }
    fn ip(&self, i: usize) -> String { self.b.get(i..i + 4).map_or(String::new(), |b| format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])) }
}
pub fn whole(p: &Packet) -> Vec<u8> { [&p.head[..], &p.data[..]].concat() }
fn version(v: u16) -> String { match v { 0x0300 => "SSL 3.0, broken".into(), 0x0301 => "TLS 1.0, old".into(), 0x0302 => "TLS 1.1, old".into(), 0x0303 => "TLS 1.2".into(), 0x0304 => "TLS 1.3".into(), v => format!("{v:04x}") } }
fn cipher(v: u16) -> String { match v { 0x1301 => "AES-128 GCM".into(), 0x1302 => "AES-256 GCM".into(), 0x1303 => "ChaCha20".into(), 0xc02f | 0xc02b => "AES-128 GCM, ECDHE".into(), 0xc030 | 0xc02c => "AES-256 GCM, ECDHE".into(), 0xcca8 | 0xcca9 => "ChaCha20, ECDHE".into(), v => format!("{v:04x}") } }

pub fn fields(p: &Packet) -> Vec<Field> {
    let b = whole(p); let mut o = Out { b: &b, l: vec![], group: "Way through the net, IPv4" }; let h = p.head.len(); let six = h >= 40 && b[0] >> 4 == 6; let (at, kind) = tell::top(&p.head).unwrap_or((h, 0)); let at = at.min(h);
    if six {
        o.group = "Way through the net, IPv6"; let ip = |i: usize| <[u8; 16]>::try_from(&b[i..i + 16]).map_or(String::new(), |a| std::net::Ipv6Addr::from(a).to_string());
        o.add("From", ip(8), 8, 16); o.add("To", ip(24), 24, 16); o.add("Size", format!("{} bytes", o.two(4) as u32 + 40), 4, 2); o.add("Steps left", format!("{} (hop limit)", b[7]), 7, 1); o.add("Carries", match kind { 6 => "TCP", 17 => "UDP", 58 => "ICMPv6", _ => "another protocol" }, 6, 1);
    } else if h >= 20 {
        o.add("From", o.ip(12), 12, 4); o.add("To", o.ip(16), 16, 4); o.add("Size", format!("{} bytes", o.two(2)), 2, 2); o.add("Steps left", format!("{} (TTL)", b[8]), 8, 1); o.add("Carries", match b[9] { 6 => "TCP", 17 => "UDP", 1 => "ICMP", _ => "another protocol" }, 9, 1);
        if b[1] >> 2 != 0 { o.add("Priority", format!("{} (DSCP)", b[1] >> 2), 1, 1); } if b[1] & 3 == 3 { o.add("Line is full", "a router on the way says so", 1, 1); } o.add("Number", o.two(4).to_string(), 4, 2); o.add("Splitting", if b[6] & 0x40 != 0 { "not allowed" } else { "allowed" }, 6, 2);
    }
    if h >= 20 {
        if kind == 6 && h >= at + 20 {
            o.group = "Connection, TCP"; let f = b[at + 13]; let names: Vec<&str> = [(2, "opens (SYN)"), (16, "confirms (ACK)"), (8, "hands over (PSH)"), (1, "ends (FIN)"), (4, "breaks off (RST)"), (32, "urgent (URG)"), (64, "line was full (ECE)")].into_iter().filter(|x| f & x.0 != 0).map(|x| x.1).collect();
            o.add("From port", o.two(at).to_string(), at, 2); o.add("To port", o.two(at + 2).to_string(), at + 2, 2); o.add("Flags", names.join(", "), at + 13, 1); o.add("Place in the stream", o.four(at + 4).to_string(), at + 4, 4); if f & 16 != 0 { o.add("Has all before", o.four(at + 8).to_string(), at + 8, 4); } o.add("Window", format!("{} bytes", o.two(at + 14)), at + 14, 2);
            let mut i = at + 20; while i < h { let (k, n) = (b[i], b.get(i + 1).copied().unwrap_or(0) as usize); if k == 0 { break; } if k == 1 { i += 1; continue; } if n < 2 || i + n > h { break; }
                match k { 2 if n == 4 => o.add("Largest part", format!("{} bytes (MSS)", o.two(i + 2)), i, n), 3 if n == 3 => o.add("Window counts", format!("{} times", 1u32 << b[i + 2].min(14)), i, n), 4 => o.add("Can name gaps", "yes (SACK)", i, n), 5 => o.add("Has a gap", format!("got {} to {} already", o.four(i + 2), o.four(i + 6)), i, n), 8 if n == 10 => o.add("Clock", o.four(i + 2).to_string(), i, n), _ => {} } i += n; }
        } else if kind == 17 && h >= at + 8 { o.group = "Message, UDP"; o.add("From port", o.two(at).to_string(), at, 2); o.add("To port", o.two(at + 2).to_string(), at + 2, 2); o.add("Size", format!("{} bytes", o.two(at + 4)), at + 4, 2); }
        else if kind == 1 || kind == 58 { o.group = "Note about the net, ICMP"; o.add("Kind", format!("{}, {}", b.get(h).copied().unwrap_or(0), b.get(h + 1).copied().unwrap_or(0)), h, 2); o.add("Count", o.two(h + 6).to_string(), h + 6, 2); }
    }
    let d = &b[h..]; if d.is_empty() { return o.l; }
    if !p.udp && d.len() > 5 && (20..=23).contains(&d[0]) && d[1] == 3 { tls(&mut o, h); }
    else if tell::kind(p.port, p.udp) == 4 && p.port == 53 || p.port == 5353 || p.port == 5355 { names(&mut o, if p.udp { h } else { h + 2 }); }
    else if tell::seal(p.port, p.udp, d) == tell::READABLE { web(&mut o, h); }
    else if p.udp && p.port == 443 { o.group = "Encryption, QUIC"; o.add("Head", if d[0] & 0x80 != 0 { "long: the connection begins" } else { "short: content" }, h, 1); if d[0] & 0x80 != 0 && d.len() > 4 { o.add("Version", match o.four(h + 1) { 1 => "1".into(), 0x6b3343cf => "2".into(), v => format!("{v:08x}") }, h + 1, 4); } }
    o.l
}
fn tls(o: &mut Out, h: usize) {
    let b = o.b; o.group = "Encryption, TLS"; let k = b[h]; o.add("Part", match k { 22 => "agreeing on a key", 23 => "content that only the two ends can read", 21 => "a notice", _ => "change to encrypted" }, h, 1); o.add("Size", format!("{} bytes", o.two(h + 3)), h + 3, 2);
    if k != 22 || b.len() < h + 44 { o.add("Written as", version(o.two(h + 1)), h + 1, 2); return; } let hello = b[h + 5]; if hello != 1 && hello != 2 { return; }
    let mut i = h + 43; i += 1 + b[i] as usize; let mut best = o.two(h + 9);
    if hello == 1 { let n = o.two(i) as usize; o.add("Ciphers offered", (n / 2).to_string(), i, 2 + n); i += 2 + n; i += 1 + b.get(i).copied().unwrap_or(0) as usize; } else { o.add("Cipher", cipher(o.two(i)), i, 2); i += 3; }
    let end = (i + 2 + o.two(i) as usize).min(b.len()); i += 2;
    while i + 4 <= end {
        let (k, n) = (o.two(i), o.two(i + 2) as usize); let c = i + 4; if c + n > end { break; }
        match k {
            0 if n > 5 => { let len = o.two(c + 3) as usize; if let Some(s) = b.get(c + 5..(c + 5 + len).min(end)) { o.add("Name of the server", String::from_utf8_lossy(s), c + 5, len); } }
            16 if n > 3 => { let mut l = vec![]; let mut j = c + 2; while j < c + n { let len = b[j] as usize; if let Some(s) = b.get(j + 1..(j + 1 + len).min(end)) { l.push(String::from_utf8_lossy(s).into_owned()); } j += 1 + len; } o.add("Wants to speak", l.join(", "), c, n); }
            43 => { let l: Vec<u16> = if hello == 1 { b.get(c + 1..c + n).map_or(vec![], |b| b.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).filter(|v| v >> 8 == 3).collect()) } else { vec![o.two(c)] }; if let Some(v) = l.iter().max() { best = *v; } }
            _ => {}
        } i = c + n;
    }
    o.add(if hello == 1 { "Newest it can" } else { "Version" }, version(best), h + 9, 2);
}
fn names(o: &mut Out, h: usize) {
    let b = o.b; if b.len() < h + 12 { return; } o.group = "Names, DNS"; let f = o.two(h + 2); let answer = f & 0x8000 != 0; o.add("This is", if answer { "an answer" } else { "a question" }, h + 2, 2); o.add("Number", o.two(h).to_string(), h, 2);
    if answer { o.add("Result", match f & 15 { 0 => "found", 2 => "the server failed", 3 => "there is no such name", 5 => "refused", _ => "an error" }, h + 3, 1); }
    let (mut i, mut l) = (h + 12, vec![]); while let Some(n) = b.get(i).map(|n| *n as usize).filter(|n| (1..64).contains(n)) { let Some(s) = b.get(i + 1..i + 1 + n) else { break }; l.push(String::from_utf8_lossy(s).into_owned()); i += n + 1; }
    if !l.is_empty() { o.add("Name", l.join("."), h + 12, i - h - 12); let k = o.two(i + 1); o.add("Asks for", match k { 1 => "address (A)".into(), 28 => "address, IPv6 (AAAA)".into(), 65 => "how to connect (HTTPS)".into(), 12 => "the name of an address (PTR)".into(), 15 => "mail server (MX)".into(), 16 => "text (TXT)".into(), 33 => "a service (SRV)".to_string(), k => format!("type {k}") }, i + 1, 2); }
    if answer { o.add("Answers", o.two(h + 6).to_string(), h + 6, 2); }
}
fn web(o: &mut Out, h: usize) {
    let b = o.b; let d = &b[h..]; let head = ["GET ", "POST ", "PUT ", "HEAD ", "DELETE ", "OPTIONS ", "PATCH ", "CONNECT ", "HTTP/", "M-SEARCH", "NOTIFY "].iter().any(|m| d.starts_with(m.as_bytes()));
    if !head { return; } o.group = "Web, HTTP"; let mut at = h;
    for (i, l) in d.split(|c| *c == b'\n').take(40).enumerate() { let s = String::from_utf8_lossy(l); let s = s.trim_end(); if s.is_empty() { break; } if i == 0 { o.add("First line", s, at, l.len()); } else if let Some((k, v)) = s.split_once(':') { o.add(k, v.trim(), at, l.len()); } at += l.len() + 1; }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tcp(port: u16, options: &[u8], data: &[u8]) -> Packet { let mut head = vec![0u8; 40 + options.len()]; head[0] = 0x45; head[8] = 57; head[9] = 6; head[12..16].copy_from_slice(&[10, 0, 0, 1]); head[32] = ((5 + options.len() / 4) << 4) as u8; head[33] = 0x12; head[34..36].copy_from_slice(&[1, 0]); head[24..28].copy_from_slice(&[0, 0, 0, 9]); head[40..].copy_from_slice(options); Packet { ip: "8.8.8.8".into(), port, local: 5000, size: 60, head, data: data.to_vec(), out: true, ..Default::default() } }
    #[test]
    fn takes_packets_apart() {
        let p = tcp(80, &[2, 4, 5, 180], b"GET / HTTP/1.1\r\nHost: a.example\r\n\r\nx: y"); let l = fields(&p); let get = |k: &str| l.iter().find(|x| x.name == k).map(|x| x.value.as_str());
        assert_eq!((get("Steps left"), get("Flags"), get("Window"), get("First line"), get("Host"), get("From"), get("Largest part"), get("Place in the stream"), get("x")), (Some("57 (TTL)"), Some("opens (SYN), confirms (ACK)"), Some("256 bytes"), Some("GET / HTTP/1.1"), Some("a.example"), Some("10.0.0.1"), Some("1460 bytes (MSS)"), Some("9"), None));
        let f = l.iter().find(|f| f.name == "Host").unwrap(); assert_eq!(&whole(&p)[f.at.0..f.at.1], b"Host: a.example\r");
        let q = [&[0, 7, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0][..], b"\x01a\x07example\0", &[0, 28, 0, 1]].concat(); let mut p = tcp(53, &[], &q); p.udp = true; p.head[9] = 17; p.head.truncate(28); let l = fields(&p); let get = |k: &str| l.iter().find(|x| x.name == k).map(|x| x.value.as_str()); assert_eq!((get("Name"), get("Asks for"), get("This is")), (Some("a.example"), Some("address, IPv6 (AAAA)"), Some("a question")));
    }
    #[test]
    fn takes_ipv6_apart() {
        let mut p = tcp(443, &[], b""); let mut h = vec![0u8; 40]; h[0] = 0x60; h[5] = 20; h[6] = 6; h[7] = 61; h[23] = 1; h[24] = 0x20; h[25] = 1; h[39] = 9; h.extend(&p.head[20..]); p.head = h; let l = fields(&p); let get = |k: &str| l.iter().find(|x| x.name == k).map(|x| x.value.as_str());
        assert_eq!((get("From"), get("To"), get("Size"), get("Steps left"), get("Flags")), (Some("::1"), Some("2001::9"), Some("60 bytes"), Some("61 (hop limit)"), Some("opens (SYN), confirms (ACK)"))); for n in 0..60 { let mut q = p.clone(); q.head.truncate(n); let _ = fields(&q); }
    }
    #[test]
    fn reads_a_hello() {
        let ext = [&[0, 0, 0, 14, 0, 12, 0, 0, 9][..], b"a.example", &[0, 43, 0, 5, 4, 3, 4, 3, 3], &[0, 16, 0, 5, 0, 3, 2], b"h2"].concat(); let body = [&[3, 3][..], &[9; 32], &[0], &[0, 4, 0x13, 1, 0x13, 2], &[1, 0], &(ext.len() as u16).to_be_bytes(), &ext].concat();
        let d = [&[22, 3, 1][..], &(body.len() as u16 + 4).to_be_bytes(), &[1, 0], &(body.len() as u16).to_be_bytes(), &body].concat(); let p = tcp(443, &[], &d); let l = fields(&p); let get = |k: &str| l.iter().find(|x| x.name == k).map(|x| x.value.as_str()); assert_eq!((get("Name of the server"), get("Newest it can"), get("Wants to speak"), get("Ciphers offered")), (Some("a.example"), Some("TLS 1.3"), Some("h2"), Some("2")));
        // Cut anywhere, and with nonsense in it, it does no harm.
        for n in 0..d.len() { let _ = fields(&tcp(443, &[], &d[..n])); } for n in 0..60 { for port in [443, 53, 80] { for udp in [true, false] { let _ = fields(&Packet { head: vec![0x45; n], data: vec![22, 3, 1, 255, 255, 1, 255, 0], port, udp, ..Default::default() }); } } }
        for s in 0..4000u32 { let r: Vec<u8> = (0..120u32).map(|i| (s.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(40503)) >> 9) as u8).collect(); let _ = fields(&tcp(53, &r[..8], &r)); let _ = fields(&tcp(443, &[], &[&[22, 3, 1, 0, 100, 1 + (s % 2) as u8][..], &r].concat())); }
    }
}
