// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The first message of a QUIC connection. It is encrypted, but with a key that stands in the packet itself (RFC 9001),
//! so everybody on the way can read which server is asked for. What comes after it stays closed.
use super::crypt::{mac, Aes};

/// Makes a longer key out of another one. At most 32 bytes are asked for, so one round is enough.
fn expand(key: &[u8], label: &str, long: usize) -> Option<Vec<u8>> { let l = format!("tls13 {label}"); let mut b = vec![0, long as u8, l.len() as u8]; b.extend(l.as_bytes()); b.extend([0, 1]); Some(mac(key, &b)?[..long].to_vec()) }
/// The same step hides and shows. Whether the packet was changed on the way is not looked at.
fn turn(aes: &Aes, iv: &[u8], number: u32, data: &[u8]) -> Option<Vec<u8>> {
    let mut c = [0u8; 16]; c[..12].copy_from_slice(iv); for (a, b) in c[8..12].iter_mut().zip(number.to_be_bytes()) { *a ^= b; } let mut o = data.to_vec();
    for (i, p) in o.chunks_mut(16).enumerate() { c[12..].copy_from_slice(&(i as u32 + 2).to_be_bytes()); for (a, b) in p.iter_mut().zip(aes.block(&c)?) { *a ^= b; } } Some(o)
}
/// Key, start and header key of the side that opens the connection.
fn keys(id: &[u8], second: bool) -> Option<[Vec<u8>; 3]> {
    const SALT: [u8; 20] = [0x38, 0x76, 0x2c, 0xf7, 0xf5, 0x59, 0x34, 0xb3, 0x4d, 0x17, 0x9a, 0xe6, 0xa4, 0xc8, 0x0c, 0xad, 0xcc, 0xbb, 0x7f, 0x0a]; const SALT2: [u8; 20] = [0x0d, 0xed, 0xe3, 0xde, 0xf7, 0x00, 0xa6, 0xdb, 0x81, 0x93, 0x81, 0xbe, 0x6e, 0x26, 0x9d, 0xcb, 0xf9, 0xbd, 0x2e, 0xd9];
    let all = mac(if second { &SALT2 } else { &SALT }, id)?; let s = expand(&all, "client in", 32)?; let l = if second { "quicv2" } else { "quic" }; Some([expand(&s, &format!("{l} key"), 16)?, expand(&s, &format!("{l} iv"), 12)?, expand(&s, &format!("{l} hp"), 16)?])
}
/// A number of 1, 2, 4 or 8 bytes, and how long it was.
fn num(b: &[u8]) -> Option<(usize, usize)> { let n = 1usize << (b.first()? >> 6); let v = b.get(..n)?.iter().enumerate().fold(0u64, |v, (i, x)| v << 8 | if i == 0 { x & 63 } else { *x } as u64); Some((v as usize, n)) }
/// Which version, and what kind of packet: 0 opens, 1 sends at once, 2 agrees, 3 asks to try again. None: an ordinary one.
pub fn long(d: &[u8]) -> Option<(u32, u8)> { if d.first()? & 0xc0 != 0xc0 { return None; } let v = u32::from_be_bytes(d.get(1..5)?.try_into().ok()?); let k = d[0] >> 4 & 3; Some((v, if v == 0x6b33_43cf { (k + 3) % 4 } else { k })) }
/// The hello inside the first packet, as if it had come over TCP.
pub fn hello(d: &[u8]) -> Option<Vec<u8>> {
    let (v, kind) = long(d)?; if kind != 0 || v != 1 && v != 0x6b33_43cf { return None; }
    let n = *d.get(5)? as usize; let id = d.get(6..6 + n)?; let mut i = 6 + n; i += 1 + *d.get(i)? as usize; let (t, l) = num(d.get(i..)?)?; i = i.checked_add(l)?.checked_add(t)?; let (len, l) = num(d.get(i..)?)?; i += l; let end = i.checked_add(len)?; if end > d.len() || i + 20 > end { return None; }
    let [key, iv, hide] = keys(id, v != 1)?; let mask = Aes::new(&hide)?.block(d.get(i + 4..i + 20)?.try_into().ok()?)?; let wide = ((d[0] ^ mask[0] & 15) & 3) as usize + 1; let number = (0..wide).fold(0u32, |v, k| v << 8 | (d[i + k] ^ mask[1 + k]) as u32); let p = turn(&Aes::new(&key)?, &iv, number, d.get(i + wide..end.checked_sub(16)?)?)?;
    // The hello comes in pieces, often out of order.
    let (mut out, mut at) = (vec![], 0); while at < p.len() { match p[at] { 0 | 1 => at += 1, 6 => { let (from, a) = num(&p[at + 1..])?; let (long, b) = num(p.get(at + 1 + a..)?)?; at += 1 + a + b; let part = p.get(at..at.checked_add(long)?)?; if from + long > 1 << 14 { return None; } if out.len() < from + long { out.resize(from + long, 0); } out[from..from + long].copy_from_slice(part); at += long; } _ => break } }
    (out.first() == Some(&1)).then(|| [&[22, 3, 1][..], &(out.len() as u16).to_be_bytes(), &out].concat())
}

/// The first packet of a connection, as a browser makes it. For tests.
#[cfg(test)]
pub fn first(hello: &[u8]) -> Vec<u8> {
    let id = [0x83, 0x94, 0xc8, 0xf0, 0x3e, 0x51, 0x57, 0x08]; let [key, iv, hide] = keys(&id, false).unwrap(); let h = &hello[5..]; let (a, b) = h.split_at(40); let two = |n: usize| [0x40 | (n >> 8) as u8, n as u8];
    // The later piece first.
    let mut p = vec![6]; p.extend(two(40)); p.extend(two(b.len())); p.extend(b); p.extend([1, 6, 0]); p.extend(two(40)); p.extend(a); p.resize(1100, 0); let body = turn(&Aes::new(&key).unwrap(), &iv, 7, &p).unwrap();
    let mut o = vec![0xc0, 0, 0, 0, 1, 8]; o.extend(id); o.extend([0, 0]); o.extend(two(1 + body.len() + 16)); let i = o.len(); o.push(7); o.extend(body); o.extend([9; 16]); let mask = Aes::new(&hide).unwrap().block(o[i + 4..i + 20].try_into().unwrap()).unwrap(); o[0] ^= mask[0] & 15; o[i] ^= mask[1]; o
}
#[test]
fn makes_the_keys_of_the_standard() {
    let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>(); let k = keys(&[0x83, 0x94, 0xc8, 0xf0, 0x3e, 0x51, 0x57, 0x08], false).unwrap();
    // RFC 9001, appendix A.1.
    assert_eq!([hex(&k[0]), hex(&k[1]), hex(&k[2])], ["1f369613dd76d5467730efcbe3b1a22d", "fa044b2f42a3fd3b46fb255c", "9f50449e04a0e810283a1e9933adedd2"]);
}
