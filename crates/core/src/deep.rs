// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Looks deeper into kept packets: puts a conversation together again, finds the files that went over the line without
//! encryption, and measures how long each answer took. Everything is read from the disk, nothing goes anywhere.
use crate::{model::packets as tell, record::{walk, Want}, Res};
use serde::Serialize;
use std::{collections::HashMap, io::{Read, Write}, net::IpAddr, path::Path};

/// So much of one conversation is put together, and so much of all of them when files are looked for.
const MOST_TALK: usize = 16 << 20;
const MOST_ALL: usize = 192 << 20;
/// A hole larger than this is no hole but another conversation.
const HOLE: u32 = 32 << 20;

/// One way of a conversation: the pieces by their place in it.
#[derive(Default)]
struct Way { first: Option<u32>, bits: Vec<(u32, f64, Vec<u8>, u32)> }
impl Way {
    fn put(&mut self, seq: u32, ts: f64, data: &[u8], all: u32) { let first = *self.first.get_or_insert(seq); let at = seq.wrapping_sub(first); if at < HOLE * 4 { self.bits.push((at, ts, data.to_vec(), all)); } else if first.wrapping_sub(seq) < 1 << 20 {
        // It came before the first one that was seen.
        let by = first.wrapping_sub(seq); for b in &mut self.bits { b.0 += by; } self.first = Some(seq); self.bits.push((0, ts, data.to_vec(), all)); } }
    /// In order and without what came twice. What is missing is filled with nothing, and said: (from, to).
    fn whole(&mut self) -> (Vec<u8>, Vec<(usize, usize)>, Vec<(usize, f64)>) {
        self.bits.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.len().cmp(&a.2.len()))); let (mut o, mut gone, mut when, mut late) = (vec![], vec![], vec![], 0.0f64);
        for (at, ts, d, all) in &self.bits {
            let (at, end) = (*at as usize, *at as usize + *all as usize); if end <= o.len() { continue; } if at > o.len() + HOLE as usize { break; }
            if at > o.len() { gone.push((o.len(), at)); o.resize(at, 0); } let skip = o.len() - at; late = late.max(*ts); when.push((o.len(), late)); if d.len() > skip { o.extend_from_slice(&d[skip..]); } if o.len() < end { gone.push((o.len(), end)); o.resize(end, 0); }
        } (o, gone, when)
    }
}
#[derive(Default)]
struct Flow { app: String, title: String, ways: [Way; 2], room: usize }
type Key = (IpAddr, u16, u16, u32);
/// What is behind the heads of a TCP packet: its number, the data, and how long that was before something was cut off.
fn inside(b: &[u8], size: u32) -> Option<(u32, &[u8], u32)> {
    let (at, 6) = tell::top(b)? else { return None }; let head = (*b.get(at + 12)? >> 4) as usize * 4; let seq = u32::from_be_bytes(b.get(at + 4..at + 8)?.try_into().ok()?); let from = at + head;
    // The head says how long the packet is; small ones are filled up on the way.
    let long = if b[0] >> 4 == 4 { u16::from_be_bytes([b[2], b[3]]) as usize } else { u16::from_be_bytes([b[4], b[5]]) as usize + 40 }; let all = if long == 0 { size as usize } else { long }.saturating_sub(from);
    let d = b.get(from..).unwrap_or(&[]); Some((seq, &d[..d.len().min(all)], all as u32))
}
/// All conversations over TCP that fit, put together. `plain`: without those that are encrypted. True: there was more than fits.
fn flows(dir: &Path, w: &Want, most: usize, plain: bool) -> (Vec<(Key, Flow)>, bool) {
    let mut all: HashMap<Key, Flow> = HashMap::new(); let mut turn: HashMap<(IpAddr, u16, u16), u32> = HashMap::new(); let (mut room, mut full) = (most, false);
    walk(dir, w, |l, a, bytes| {
        if full || l.udp || l.port == 0 || plain && l.seal == tell::SEALED { return; } let k = (l.ip, l.port, l.local); let n = turn.entry(k).or_default();
        // The same two ends begin anew.
        if l.flags & 18 == 2 && all.get(&(k.0, k.1, k.2, *n)).is_some_and(|f| f.ways.iter().any(|w| !w.bits.is_empty())) { *n += 1; } let k = (k.0, k.1, k.2, *n);
        if l.flags & 2 != 0 { let b = bytes(); if let Some((seq, ..)) = inside(&b, l.size) { let f = all.entry(k).or_insert_with(|| Flow { app: a[0].clone(), title: a[1].clone(), ..Default::default() }); f.ways[l.out as usize].first.get_or_insert(seq.wrapping_add(1)); } return; }
        if l.size <= 40 { return; } let b = bytes(); let Some((seq, d, long)) = inside(&b, l.size) else { return }; if long == 0 || d.is_empty() && long < 2 { return; }
        let f = all.entry(k).or_insert_with(|| Flow { app: a[0].clone(), title: a[1].clone(), ..Default::default() });
        // What does not speak the language of web pages at its beginning never will. It would only fill the memory.
        if plain && f.room == 0 && !web(d) { return; } if d.len() > room { full = true; return; } room -= d.len(); f.room += d.len(); f.ways[l.out as usize].put(seq, l.ts, d, long);
    });
    let mut l: Vec<_> = all.into_iter().collect(); l.sort_by_key(|f| f.0); (l, full)
}
const ASKS: [&[u8]; 6] = [b"GET ", b"POST ", b"PUT ", b"HEAD ", b"DELETE ", b"PATCH "];
fn web(d: &[u8]) -> bool { d.starts_with(b"HTTP/1.") || ASKS.iter().any(|a| d.starts_with(a)) }

/// A piece of a conversation, as the two ends saw it.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Bit { pub ts: f64, pub out: bool, #[serde(skip)] pub data: Vec<u8>, /** So many bytes of it were not kept. */ pub gone: usize }
/// One conversation, in order, without what was sent twice. True: this is only its beginning.
pub fn talk(dir: &Path, w: &Want) -> (Vec<Bit>, bool) { read_talk(dir, w, MOST_TALK) }
fn read_talk(dir: &Path, w: &Want, most: usize) -> (Vec<Bit>, bool) {
    let mut o: Vec<Bit> = vec![]; let (l, cut) = flows(dir, w, most, false);
    for (_, mut f) in l {
        let mut bits: Vec<Bit> = vec![]; for (side, way) in f.ways.iter_mut().enumerate() { let (all, gone, when) = way.whole(); for (i, (at, ts)) in when.iter().enumerate() { let end = when.get(i + 1).map_or(all.len(), |n| n.0); let lost: usize = gone.iter().map(|g| g.1.min(end).saturating_sub(g.0.max(*at))).sum(); let cut = gone.iter().find(|g| g.0 >= *at && g.0 < end).map_or(end, |g| g.0); bits.push(Bit { ts: *ts, out: side == 1, data: all[*at..cut].to_vec(), gone: lost }); } }
        bits.sort_by(|a, b| a.ts.total_cmp(&b.ts)); for b in bits { match o.last_mut() { Some(l) if l.out == b.out && l.gone == 0 => { l.data.extend_from_slice(&b.data); l.gone = b.gone; } _ => o.push(b) } }
    } o.sort_by(|a, b| a.ts.total_cmp(&b.ts)); (o, cut)
}
/// Both ways of it one after the other, as bare bytes. True: there was more than fits.
pub fn save_talk(dir: &Path, w: &Want, to: &Path) -> Res<(u64, bool)> { let (l, cut) = read_talk(dir, w, MOST_ALL); let mut f = std::io::BufWriter::new(std::fs::File::create(to)?); let mut n = 0; for b in l { f.write_all(&b.data)?; n += b.data.len() as u64; } f.flush()?; Ok((n, cut)) }

/// Something that went over the line without encryption, so it can be taken out again.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Item { pub key: String, pub ts: f64, pub app: String, pub title: String, pub host: String, pub name: String, pub kind: String, pub size: u64, /** None of it is missing. */ pub whole: bool, pub ip: String, pub port: u16, pub local: u16 }
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Files { pub list: Vec<Item>, /** There were more conversations than fit into the memory. */ pub more: bool }
struct Head { first: String, more: HashMap<String, String>, body: usize }
fn head(d: &[u8], at: usize) -> Option<Head> {
    let rest = d.get(at..)?; let n = rest[..rest.len().min(64 << 10)].windows(4).position(|w| w == b"\r\n\r\n")?; let t = String::from_utf8_lossy(&rest[..n]).into_owned(); let mut l = t.split("\r\n"); let first = l.next()?.to_string();
    Some(Head { first, more: l.filter_map(|l| l.split_once(':')).map(|(a, b)| (a.trim().to_lowercase(), b.trim().to_string())).collect(), body: at + n + 4 })
}
/// Where what follows a head ends, and the bytes of it. None: it goes on until the connection ends.
fn body(d: &[u8], h: &Head) -> (Vec<u8>, usize, bool) {
    if h.more.get("transfer-encoding").is_some_and(|t| t.to_lowercase().contains("chunked")) {
        let (mut o, mut at) = (vec![], h.body); loop { let Some(e) = d.get(at..).and_then(|r| r[..r.len().min(64)].windows(2).position(|w| w == b"\r\n")) else { return (o, d.len(), false) }; let Some(n) = std::str::from_utf8(&d[at..at + e]).ok().and_then(|s| usize::from_str_radix(s.split(';').next()?.trim(), 16).ok()) else { return (o, d.len(), false) };
            at += e + 2; if n == 0 { return (o, (at + 2).min(d.len()), true); } let end = at.saturating_add(n); let Some(b) = d.get(at..end) else { o.extend_from_slice(&d[at.min(d.len())..]); return (o, d.len(), false) }; o.extend_from_slice(b); at = end + 2; }
    }
    match h.more.get("content-length").and_then(|n| n.parse::<usize>().ok()) { Some(n) => { let end = h.body.saturating_add(n); (d[h.body.min(d.len())..end.min(d.len())].to_vec(), end.min(d.len()), end <= d.len()) } None => (d[h.body.min(d.len())..].to_vec(), d.len(), true) }
}
/// A name that can not lead out of a folder.
fn name_of(path: &str, kind: &str) -> String {
    let last = path.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or(""); let mut n: String = last.chars().map(|c| if c.is_alphanumeric() || "._- ".contains(c) { c } else { '_' }).take(80).collect(); n = n.trim_matches([' ', '.']).to_string(); if n.is_empty() { n = "page".into(); }
    let end = n.rsplit_once('.').map_or("", |x| x.1); if (1..=5).contains(&end.len()) { return n; }
    let k = kind.split(';').next().unwrap_or("").trim().to_lowercase(); let end = match k.as_str() { "text/html" => "html", "application/json" => "json", "text/css" => "css", "text/javascript" | "application/javascript" => "js", "text/plain" => "txt", "text/xml" | "application/xml" => "xml", "image/png" => "png", "image/jpeg" => "jpg", "image/gif" => "gif", "image/webp" => "webp", "image/svg+xml" => "svg", "application/pdf" => "pdf", "application/zip" => "zip", _ => "bin" }; format!("{n}.{end}")
}
/// Files in web traffic without encryption. `take`: this one is given back too, with its bytes.
pub fn files(dir: &Path, w: &Want, take: Option<&str>) -> (Files, Option<(String, Vec<u8>)>) {
    let (l, more) = flows(dir, w, MOST_ALL, true); let mut o = Files { list: vec![], more }; let mut got = None;
    for (k, mut f) in l {
        let ways = [f.ways[0].whole(), f.ways[1].whole()]; f.ways = Default::default();
        // Mostly the other side answers. When this computer is the server, it is the other way around.
        let side = if ways[0].0.starts_with(b"HTTP/1.") { 0 } else if ways[1].0.starts_with(b"HTTP/1.") { 1 } else { continue }; let (d, gone, when) = &ways[side]; let q = &ways[1 - side].0;
        let mut asked = vec![]; let mut at = 0; while let Some(h) = head(q, at).filter(|h| ASKS.iter().any(|a| h.first.as_bytes().starts_with(a))) { at = if h.more.contains_key("content-length") || h.more.contains_key("transfer-encoding") { body(q, &h).1 } else { h.body }; asked.push(h); }
        let (mut at, mut n) = (0, 0); while let Some(h) = head(d, at).filter(|h| h.first.starts_with("HTTP/1.")) {
            let code: u16 = h.first.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0); let ask = asked.get(n); if (100..200).contains(&code) { at = h.body; continue; } n += 1; if matches!(code, 204 | 304) || ask.is_some_and(|a| a.first.starts_with("HEAD ")) { at = h.body; continue; }
            let from = at; let (mut b, end, done) = body(d, &h); at = end; if b.is_empty() { if end <= from { break; } continue; }
            let lost = gone.iter().any(|g| g.0 < end && g.1 > from); let kind = h.more.get("content-type").cloned().unwrap_or_default(); let mut name = name_of(ask.and_then(|a| a.first.split(' ').nth(1)).unwrap_or(""), &kind);
            if !lost { match h.more.get("content-encoding").map(|s| s.to_lowercase()).as_deref() { Some("gzip" | "x-gzip") => { let mut u = vec![]; if flate2::read::GzDecoder::new(&b[..]).take(MOST_ALL as u64).read_to_end(&mut u).is_ok() { b = u; } else { name += ".gz"; } } Some("deflate") => { let mut u = vec![]; if flate2::read::ZlibDecoder::new(&b[..]).take(MOST_ALL as u64).read_to_end(&mut u).is_ok() { b = u; } } Some(e @ ("br" | "zstd")) => name += &format!(".{e}"), _ => {} } }
            let key = format!("{}-{}-{}-{}-{from}", k.0, k.1, k.2, k.3); if take == Some(&key) { got = Some((name.clone(), b.clone())); }
            o.list.push(Item { key, ts: when.iter().rev().find(|w| w.0 <= from).map_or(0.0, |w| w.1), app: f.app.clone(), title: f.title.clone(), host: ask.and_then(|a| a.more.get("host").cloned()).unwrap_or_else(|| k.0.to_string()), name, kind: kind.split(';').next().unwrap_or("").trim().into(), size: b.len() as u64, whole: done && !lost, ip: k.0.to_string(), port: k.1, local: k.2 });
        }
    }
    o.list.sort_by(|a, b| b.ts.total_cmp(&a.ts)); o.list.truncate(2000); (o, got)
}

/// How long the other side took for one kind of answer.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Wait { pub what: String, pub about: String, pub n: u64, /** Half of them were faster than this, in milliseconds. */ pub middle: f64, /** All but one in twenty. */ pub slow: f64, /** Up to 10, 30, 100, 300, 1000 ms, and longer. */ pub steps: [u64; 6], /** The slowest ones. */ pub at: Vec<Late> }
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Late { pub ts: f64, pub ms: f64, pub app: String, pub title: String, pub ip: String, pub port: u16, pub local: u16, pub say: String }
pub fn waits(dir: &Path, w: &Want, read: impl Fn(&[u8]) -> Option<(String, Vec<u8>, Vec<u8>)>) -> Vec<Wait> {
    const KINDS: [(&str, &str); 4] = [("Finding the address", "From the question for a name to its answer"), ("Connecting", "Until the server took the connection"), ("Encryption", "Until both sides agreed on it"), ("First answer", "From the request for a page to its first byte")];
    #[derive(Default)] struct State { asked: f64, hello: f64, page: Option<(f64, String)>, tls: bool }
    let mut all: [Vec<Late>; 4] = Default::default(); let mut names: HashMap<(IpAddr, u16, u16), f64> = HashMap::new(); let mut state: HashMap<(IpAddr, u16, u16), State> = HashMap::new();
    walk(dir, w, |l, a, bytes| {
        let mut add = |i: usize, from: f64, say: String| { let ms = (l.ts - from) * 1000.0; if (0.0..120_000.0).contains(&ms) { all[i].push(Late { ts: from, ms, app: a[0].clone(), title: a[1].clone(), ip: l.ip.to_string(), port: l.port, local: l.local, say }); } };
        if l.udp { if l.port != 53 { return; } let b = bytes(); let Some((at, 17)) = tell::top(&b) else { return }; let Some(d) = b.get(at + 8..at + 12) else { return }; let k = (l.ip, l.local, u16::from_be_bytes([d[0], d[1]]));
            if l.out { names.entry(k).or_insert(l.ts); } else if let Some(t) = names.remove(&k) { let s = read(&b).map_or(String::new(), |r| r.0); let s = s.strip_prefix("Answer for ").map(|s| s.split(':').next().unwrap_or(s)).or_else(|| s.split_once(" is at ").map(|s| s.0)).unwrap_or("").to_string(); add(0, t, s); } return; }
        if l.port == 0 { return; } let k = (l.ip, l.port, l.local);
        if l.flags & 2 != 0 { if l.out { let s = state.entry(k).or_default(); if s.asked == 0.0 || l.ts - s.asked > 30.0 { *s = State { asked: l.ts, ..Default::default() }; } } else if let Some(s) = state.get_mut(&k).filter(|s| s.asked > 0.0) { add(1, s.asked, String::new()); s.asked = 0.0; } return; }
        if l.size <= 40 { return; } let sealed = l.seal == tell::SEALED; let s = state.entry(k).or_default(); if sealed && s.tls { return; } let b = bytes(); let Some((_, d, _)) = inside(&b, l.size) else { return }; if d.is_empty() { return; }
        if d.len() > 5 && d[0] == 22 && d[1] == 3 { if l.out && d[5] == 1 { s.hello = l.ts; } else if !l.out && d[5] == 2 && s.hello > 0.0 { add(2, s.hello, String::new()); s.hello = 0.0; s.tls = true; } return; }
        if l.out { if ASKS.iter().any(|a| d.starts_with(a)) { let line = String::from_utf8_lossy(&d[..d.len().min(200)]).lines().next().unwrap_or("").rsplit_once(' ').map_or(String::new(), |x| x.0.to_string()); s.page = Some((l.ts, line)); } } else if d.starts_with(b"HTTP/1.") { if let Some((t, say)) = s.page.take() { add(3, t, say); } }
    });
    all.into_iter().zip(KINDS).filter(|x| !x.0.is_empty()).map(|(mut l, (what, about))| { l.sort_by(|a, b| b.ms.total_cmp(&a.ms)); let n = l.len(); let mut steps = [0; 6]; for x in &l { steps[[10.0, 30.0, 100.0, 300.0, 1000.0].iter().position(|m| x.ms <= *m).unwrap_or(5)] += 1; } let (middle, slow) = (l[n / 2].ms, l[n / 20].ms); l.truncate(60); Wait { what: what.into(), about: about.into(), n: n as u64, middle, slow, steps, at: l } }).collect()
}
/// The list as a table for other programs: one line for each packet.
pub fn table(dir: &Path, w: &Want, to: &Path, read: impl Fn(&[u8]) -> Option<(String, Vec<u8>, Vec<u8>)>) -> Res<u64> {
    let mut o = std::io::BufWriter::new(std::fs::File::create(to)?); let (mut n, mut bad) = (0, None); o.write_all("\u{feff}time,app,direction,protocol,address,port,own port,bytes,content,says\r\n".as_bytes())?;
    // A table must not take a text for something to reckon.
    let text = |s: &str| { let s: String = s.chars().filter(|c| !c.is_control()).collect(); let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s }; format!("\"{}\"", s.replace('"', "\"\"")) };
    walk(dir, w, |l, a, bytes| { if bad.is_some() { return; } let says = read(&bytes()).map_or(String::new(), |r| r.0); let kind = tell::KINDS[tell::kind(l.port, l.udp) as usize - 1]; let seal = tell::SEALS[l.seal.clamp(1, 4) as usize - 1];
        match write!(o, "{:.6},{},{},{kind},{},{},{},{},{seal},{}\r\n", l.ts, text(&a[1]), if l.out { "out" } else { "in" }, l.ip, l.port, l.local, l.size, text(&says)) { Ok(()) => n += 1, Err(e) => bad = Some(e) } });
    if let Some(e) = bad { return Err(e.into()); } o.flush()?; Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Packet;
    use crate::record::{Recorder, Rule, Who, ROOM};
    /// A packet as it goes over the line.
    fn tcp(out: bool, local: u16, seq: u32, flags: u8, d: &[u8]) -> Vec<u8> {
        let (a, b) = ([192, 168, 0, 5], [8, 8, 8, 8]); let ((s, t), (sp, tp)) = if out { ((a, b), (local, 80)) } else { ((b, a), (80, local)) }; let mut p = vec![0x45, 0]; p.extend(((40 + d.len()) as u16).to_be_bytes()); p.extend([0, 0, 0, 0, 64, 6, 0, 0]); p.extend(s); p.extend(t); p.extend(sp.to_be_bytes()); p.extend(tp.to_be_bytes()); p.extend(seq.to_be_bytes()); p.extend([0; 4]); p.extend([0x50, flags, 1, 0, 0, 0, 0, 0]); p.extend(d); p
    }
    fn folder(name: &str, l: &[(f64, bool, u16, u32, u8, &[u8])]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("deep-{name}{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); let now = crate::now() as f64 - 60.0; let mut r = Recorder::new(dir.clone(), Rule { minutes: 60, room: ROOM, short: false }, Who::default()).unwrap();
        for (ts, out, local, seq, flags, d) in l { let b = tcp(*out, *local, *seq, *flags, d); r.put(&Packet { ts: now + ts, out: *out, local: *local, ip: "8.8.8.8".into(), port: 80, size: b.len() as u32, head: b[..40].to_vec(), data: d.to_vec(), ..Default::default() }, &b).unwrap(); } drop(r); dir
    }
    fn any() -> Want { Want { most: 100, ..Default::default() } }
    #[test]
    fn puts_a_conversation_together() {
        // Out of order, one twice, one that overlaps, and numbers that go around their end.
        let z = u32::MAX - 3; let dir = folder("talk", &[(0.0, true, 5000, 99, 2, b""), (0.1, false, 5000, z.wrapping_sub(1), 18, b""), (0.2, true, 5000, 100, 24, b"GET /a HTTP/1.1\r\n\r\n"), (0.3, false, 5000, z.wrapping_add(6), 24, b"world"), (0.4, false, 5000, z, 24, b"hello "), (0.5, false, 5000, z, 24, b"hello "), (0.6, false, 5000, z.wrapping_add(4), 24, b"o worlds"), (0.7, true, 5000, 119, 24, b"bye")]);
        let (l, cut) = talk(&dir, &any()); assert!(!cut); let s: Vec<(bool, String)> = l.iter().map(|b| (b.out, String::from_utf8_lossy(&b.data).into_owned())).collect(); assert_eq!(s, [(true, "GET /a HTTP/1.1\r\n\r\n".to_string()), (false, "hello worlds".into()), (true, "bye".into())]); assert!(l.iter().all(|b| b.gone == 0));
        let to = dir.join("x.bin"); assert_eq!(save_talk(&dir, &any(), &to).unwrap(), (34, false)); std::fs::remove_dir_all(dir).unwrap();
        let dir = folder("hole", &[(0.0, false, 5000, 10, 24, b"abc"), (0.1, false, 5000, 20, 24, b"xyz")]); let l = talk(&dir, &any()).0; assert_eq!(l.iter().map(|b| b.gone).sum::<usize>(), 7, "{l:?}"); std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn finds_the_files() {
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast()); z.write_all(b"<html>small</html>").unwrap(); let z = z.finish().unwrap(); let zip = [format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=x\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\n\r\n", z.len()).into_bytes(), z].concat(); let three = [&zip[..], b"HTTP/1.1 304 Not Modified\r\n\r\n", b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n\x89PNG\r\n3;x=1\r\nabc\r\n0\r\n\r\n"].concat(); let (a, b) = three.split_at(50);
        let dir = folder("files", &[(0.0, true, 5000, 1, 24, b"GET / HTTP/1.1\r\nHost: site.example\r\n\r\nGET /old HTTP/1.1\r\n\r\nGET /../..%2fpic?x=1 HTTP/1.1\r\nHost: site.example\r\n\r\n"), (0.1, false, 5000, 51, 24, b), (0.2, false, 5000, 1, 24, a), (0.3, false, 5001, 1, 24, b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc"), (0.4, false, 5002, 1, 24, b"\x01\x02nothing of the web")]);
        let (f, _) = files(&dir, &any(), None); let l: Vec<_> = f.list.iter().map(|i| (i.name.as_str(), i.size, i.whole, i.host.as_str())).collect(); assert_eq!(l.len(), 3, "{l:?}"); assert!(l.contains(&("page.html", 18, true, "site.example")) && l.contains(&(".._2fpic.png".trim_start_matches('.'), 7, true, "site.example")) && l.contains(&("page.bin", 3, false, "8.8.8.8")), "{l:?}");
        let key = f.list.iter().find(|i| i.name == "page.html").unwrap().key.clone(); assert_eq!(files(&dir, &any(), Some(&key)).1.unwrap(), ("page.html".to_string(), b"<html>small</html>".to_vec())); assert!(files(&dir, &any(), Some("x")).1.is_none()); std::fs::remove_dir_all(dir).unwrap();
        for (p, k, n) in [("/a/b.tar.gz?x", "", "b.tar.gz"), ("/..", "text/plain", "page.txt"), ("/C:\\con", "", "C__con.bin"), ("", "", "page.bin")] { assert_eq!(name_of(p, k), n); }
    }
    #[test]
    fn measures_the_waits() {
        let dir = folder("waits", &[(0.0, true, 5000, 1, 2, b""), (0.04, false, 5000, 1, 18, b""), (0.1, true, 5000, 2, 24, b"GET /slow HTTP/1.1\r\n\r\n"), (0.9, false, 5000, 2, 24, b"HTTP/1.1 200 OK\r\n\r\n"), (1.0, true, 5001, 1, 24, &[22, 3, 1, 0, 9, 1, 0]), (1.2, false, 5001, 1, 24, &[22, 3, 3, 0, 9, 2, 0])]);
        let l = waits(&dir, &any(), |_| None); let l: Vec<_> = l.iter().map(|w| (w.what.as_str(), w.n, w.middle.round(), w.at[0].say.as_str())).collect(); assert_eq!(l, [("Connecting", 1, 40.0, ""), ("Encryption", 1, 200.0, ""), ("First answer", 1, 800.0, "GET /slow")]);
        let to = dir.join("t.csv"); assert_eq!(table(&dir, &any(), &to, |_| Some(("=1+1 \"x\"\n".into(), vec![], vec![]))).unwrap(), 6); let t = std::fs::read_to_string(to).unwrap(); assert!(t.lines().count() == 7 && t.contains("\"'=1+1 \"\"x\"\"\""), "{t}"); std::fs::remove_dir_all(dir).unwrap();
    }
}
