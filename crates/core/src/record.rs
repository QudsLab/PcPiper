// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Packets on the disk, for as long as the person wants to keep them: a file for each minute in the format every
//! analyser reads (pcap, bare IP packets), and beside it a list of where each packet lies and which app it belongs to.
//! The collector writes and tidies up; the window reads the files itself.
use crate::{geo, model::{packets as tell, Packet}, Res};
use serde::Serialize;
use std::{collections::{HashMap, HashSet}, fs::{self, File}, io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write}, net::IpAddr, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, Instant}};

/// Nothing is kept longer than this, whatever was chosen.
pub const LONGEST_MINUTES: u32 = 366 * DAY;
pub const DAY: u32 = 24 * 60;
/// GB for all files together: without a choice, and the most. When it is full the oldest go before their time.
pub const ROOM: u32 = 2;
pub const MOST_ROOM: u32 = 500;
/// One file holds a minute. Whoever keeps them for longer than a day gets one for each hour, so a year is not half a million files.
const EACH: i64 = 60;
const EACH_LONG: i64 = 3600;
/// A file that grew over this ends before its time.
const FULL: u32 = 64 << 20;
/// So much of the lists is looked through at once: about four million packets, the newest that fit.
pub const LOOK: u64 = 128 << 20;
const LINE: usize = 32;
/// Little endian, times in microseconds, 65535 bytes at most, bare IP packets.
const HEAD: [u8; 24] = [0xd4, 0xc3, 0xb2, 0xa1, 2, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0, 0, 101, 0, 0, 0];
/// So long packets wait in the memory while nobody looks: a few large writes instead of many small ones.
const REST: Duration = Duration::from_secs(20);
/// So much of what nobody can read stays: enough to see what it is. The rest would only fill the disk.
const SEALED_LEFT: usize = 64;
/// How much of a packet is written. The beginning of an encryption is kept whole, because it names the server.
fn worth(p: &Packet, seal: u8, whole: &[u8], short: bool) -> usize { let first = p.data.first().copied().unwrap_or(0); let names = p.port == 53 || p.local == 53; if short && !names && !p.head.is_empty() && (p.udp || first != 22) { return whole.len().min(p.head.len() + SEALED_LEFT); } if seal != tell::SEALED || p.head.is_empty() || (if p.udp { first & 0x80 != 0 } else { first == 22 }) { whole.len() } else { whole.len().min(p.head.len() + SEALED_LEFT) } }
/// Key, name and program of each process.
pub type Who = Arc<Mutex<HashMap<u32, [String; 3]>>>;

/// How long, how much, and whether only the beginnings.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rule { pub minutes: u32, pub room: u32, pub short: bool }
impl Rule { pub fn of(r: &crate::model::Recording) -> Rule { Rule { minutes: r.minutes, room: r.room.clamp(1, MOST_ROOM), short: r.short } } }
pub struct Recorder { dir: PathBuf, rule: Rule, who: Who, file: Option<Now> }
struct Now { from: i64, pcap: BufWriter<File>, list: BufWriter<File>, names: File, at: u32, known: HashSet<u32>, named: HashSet<String>, told: Instant }
impl Recorder {
    /// Into a folder where nothing gets old: for the file of another program.
    fn still(dir: PathBuf) -> Res<Recorder> { fs::create_dir_all(&dir)?; Ok(Recorder { dir, rule: Rule { minutes: 0, room: MOST_ROOM, short: false }, who: Who::default(), file: None }) }
    pub fn new(dir: PathBuf, rule: Rule, who: Who) -> Res<Recorder> { fs::create_dir_all(&dir)?; tidy(&dir, rule, crate::now()); Ok(Recorder { dir, rule, who, file: None }) }
    pub fn keep(&mut self, rule: Rule) { self.rule = rule; tidy(&self.dir, rule, crate::now()); }
    /// `whole` is the packet as it came.
    pub fn put(&mut self, p: &Packet, whole: &[u8]) -> Res<()> {
        let ts = p.ts as i64; let each = if self.rule.minutes > DAY { EACH_LONG } else { EACH };
        if self.file.as_ref().is_none_or(|f| ts >= f.from + each || ts < f.from || f.at > FULL && ts > f.from || f.at > 1 << 30) {
            self.end();
            let make = |end: &str| File::options().append(true).create(true).open(self.dir.join(format!("{ts}.{end}")));
            let (pcap, list, names) = (make("pcap")?, make("idx")?, make("who")?);
            let mut at = pcap.metadata()?.len() as u32;
            let mut pcap = BufWriter::with_capacity(256 * 1024, pcap);
            if at == 0 { pcap.write_all(&HEAD)?; at = 24; }
            self.file = Some(Now { from: ts, pcap, list: BufWriter::new(list), names, at, known: HashSet::new(), named: HashSet::new(), told: Instant::now() });
            if self.rule.minutes > 0 { tidy(&self.dir, self.rule, ts); }
        }
        let f = self.file.as_mut().unwrap();
        let ip: IpAddr = p.ip.parse()?;
        let mut l = [0u8; LINE];
        l[..8].copy_from_slice(&p.ts.to_le_bytes()); l[8..12].copy_from_slice(&p.pid.to_le_bytes()); l[12..16].copy_from_slice(&f.at.to_le_bytes()); l[16..20].copy_from_slice(&p.size.to_le_bytes());
        l[20..24].copy_from_slice(&match ip { IpAddr::V4(a) => a.octets(), IpAddr::V6(_) => short(&p.ip).to_le_bytes() }); if ip.is_ipv6() && f.named.insert(p.ip.clone()) { writeln!(f.names, "{}", serde_json::to_string(&(short(&p.ip), &p.ip))?)?; } l[24..26].copy_from_slice(&p.port.to_le_bytes()); l[26..28].copy_from_slice(&p.local.to_le_bytes()); l[28] = p.out as u8 | (p.udp as u8) << 1 | (ip.is_ipv6() as u8) << 2; let seal = tell::seal(p.port, p.udp, &p.data); l[29] = seal; let all = whole.len(); let whole = &whole[..worth(p, seal, whole, self.rule.short)]; l[30] = tell::flags(p);
        for n in tell::names(p) { if f.named.insert(n.0.clone()) { writeln!(f.names, "{}", serde_json::to_string(&n)?)?; } }
        if p.pid != 0 && !f.known.contains(&p.pid) { if let Some(w) = self.who.lock().unwrap_or_else(|e| e.into_inner()).get(&p.pid) { writeln!(f.names, "{}", serde_json::to_string(&(p.pid, w))?)?; f.known.insert(p.pid); } }
        pcap_head(&mut f.pcap, p.ts, whole.len(), all)?;
        f.pcap.write_all(whole)?;
        f.at += 16 + whole.len() as u32;
        f.list.write_all(&l)?;
        if f.told.elapsed() > REST { f.told = Instant::now(); f.pcap.flush()?; f.list.flush()?; }
        Ok(())
    }
    /// Writes what has waited long enough.
    pub fn rest(&mut self) { if self.file.as_ref().is_some_and(|f| f.told.elapsed() > REST) { self.flush(); } }
    /// What waits in the memory is written now, because somebody looks.
    pub fn flush(&mut self) { if let Some(f) = &mut self.file { f.told = Instant::now(); let _ = f.pcap.flush(); let _ = f.list.flush(); } }
    fn end(&mut self) { self.flush(); self.file = None; }
}
impl Drop for Recorder { fn drop(&mut self) { self.end(); } }
/// `len` bytes follow, of the `all` that went over the line.
fn pcap_head(o: &mut impl Write, ts: f64, len: usize, all: usize) -> std::io::Result<()> { let mut h = [0u8; 16]; h[..4].copy_from_slice(&(ts as u32).to_le_bytes()); h[4..8].copy_from_slice(&((ts.fract() * 1e6) as u32).to_le_bytes()); h[8..12].copy_from_slice(&(len as u32).to_le_bytes()); h[12..].copy_from_slice(&(all.max(len) as u32).to_le_bytes()); o.write_all(&h) }

/// The files, oldest first: when each began. Only names that are ours.
fn files(dir: &Path) -> Vec<i64> { let mut l: Vec<i64> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".idx")?.parse().ok()).collect(); l.sort_unstable(); l }
fn drop_one(dir: &Path, from: i64) { for end in ["idx", "pcap", "who"] { let _ = fs::remove_file(dir.join(format!("{from}.{end}"))); } }
/// Removes what is older than wanted, and the oldest when there is too much.
pub fn tidy(dir: &Path, rule: Rule, now: i64) {
    let old = now - rule.minutes.clamp(1, LONGEST_MINUTES) as i64 * 60;
    let mut l = files(dir);
    let ends: Vec<i64> = (0..l.len()).map(|i| end_of(&l, i).min(wrote(dir, l[i]))).collect(); let mut i = 0;
    l.retain(|f| { let gone = ends[i] < old || *f > now + 86400; i += 1; if gone { drop_one(dir, *f); } !gone });
    let mut room = 0;
    for f in l.iter().rev() { room += fs::metadata(dir.join(format!("{f}.pcap"))).map_or(0, |m| m.len()); if room > (rule.room as u64) << 30 { drop_one(dir, *f); } }
}
/// When something was written into a file for the last time.
fn wrote(dir: &Path, f: i64) -> i64 { fs::metadata(dir.join(format!("{f}.idx"))).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(i64::MAX, |d| d.as_secs() as i64 + EACH) }
/// When the last packet of a file can have come: before the next one began, and never later than an hour.
fn end_of(l: &[i64], i: usize) -> i64 { l.get(i + 1).copied().unwrap_or(i64::MAX).min(l[i] + EACH_LONG) }
pub fn clear(dir: &Path) { for f in files(dir) { drop_one(dir, f); } }

/// What is looked for in the files.
#[derive(serde::Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Want { pub from: f64, pub to: f64, pub app: String, pub ip: String, /** 0: any. */ pub port: u16, pub local: u16, /** One of `packets::KINDS`, from 1. */ pub kind: u8, /** 1 nothing inside, 2 readable, 3 encrypted, 4 not clear. */ pub seal: u8, pub text: String, pub most: usize, /** So many bytes of the lists at most, the newest. 0: all. */ pub look: u64 }
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Part { pub key: String, pub name: String, pub more: String, pub n: u64, pub bytes: u64 }
#[derive(Serialize, Clone, Debug, Default)]
pub struct Found { pub list: Vec<Packet>, pub n: u64, pub bytes: u64, /** All that is kept, whatever is looked for. */ pub first: f64, pub last: f64, pub kept: u64, /** Only what came after this was looked through, because there is so much. */ pub since: f64, pub apps: Vec<Part>, pub hosts: Vec<Part>, pub kinds: Vec<Part>, /** Conversations: address, port and own port. */ pub talks: Vec<Part>, /** Packets and bytes with nothing inside, readable, encrypted, not clear. */ pub seals: [[u64; 2]; 4], /** Received and sent. */ pub ways: [u64; 2], pub names: HashMap<String, String>, /** Packets and bytes in each hundredth of the time. */ pub bars: Vec<[u64; 2]> }

/// An address of IPv6 is too long for the list. A number stands there, and the file with the names says which it is.
fn short(ip: &str) -> u32 { ip.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) }
pub(crate) struct Line { pub ts: f64, pid: u32, at: u32, pub size: u32, /** Its address is only a number so far. */ six: bool, pub ip: IpAddr, pub port: u16, pub local: u16, pub out: bool, pub udp: bool, pub seal: u8, pub flags: u8 }
fn line(l: &[u8]) -> Line { let n = |i: usize| u32::from_le_bytes([l[i], l[i + 1], l[i + 2], l[i + 3]]); let s = |i: usize| u16::from_le_bytes([l[i], l[i + 1]]); Line { ts: f64::from_le_bytes(l[..8].try_into().unwrap()), pid: n(8), at: n(12), size: n(16), six: l[28] & 4 != 0, ip: [l[20], l[21], l[22], l[23]].into(), port: s(24), local: s(26), out: l[28] & 1 != 0, udp: l[28] & 2 != 0, seal: l[29], flags: l[30] } }
/// The names of addresses that the packets themselves told, and the files they stand in.
fn names(dir: &Path, l: &[i64]) -> HashMap<String, String> { l.iter().flat_map(|f| fs::read_to_string(dir.join(format!("{f}.who"))).unwrap_or_default().lines().filter_map(|l| serde_json::from_str::<(String, String)>(l).ok()).collect::<Vec<_>>()).collect() }
/// The files that are looked through, oldest first, and whether older ones were left out.
fn chosen(dir: &Path, w: &Want) -> (Vec<i64>, bool) {
    let all = files(dir); let mut l: Vec<i64> = all.iter().enumerate().filter(|(i, f)| !(w.to > 0.0 && **f as f64 > w.to || ((end_of(&all, *i) + 5) as f64) < w.from)).map(|x| *x.1).collect();
    if w.look == 0 { return (l, false); } let mut room = 0; let n = l.iter().rev().take_while(|f| { room += fs::metadata(dir.join(format!("{f}.idx"))).map_or(0, |m| m.len()); room <= w.look }).count().max(1); let cut = l.len().saturating_sub(n); l.drain(..cut); (l, cut > 0)
}
/// Goes through all that fits. `each` gets the line, the app, and a way to the bytes.
pub(crate) fn walk(dir: &Path, w: &Want, mut each: impl FnMut(&Line, &[String; 3], &mut dyn FnMut() -> Vec<u8>)) {
    let want = tell::query(&w.text); let names = if want.is_empty() { HashMap::new() } else { names(dir, &chosen(dir, w).0) }; let nobody: [String; 3] = ["".into(), "Unknown".into(), "".into()];
    let ip: Option<IpAddr> = w.ip.parse().ok(); if !w.ip.is_empty() && ip.is_none() { return; }
    for f in chosen(dir, w).0 {
        let Ok(list) = fs::read(dir.join(format!("{f}.idx"))) else { continue };
        let told = fs::read_to_string(dir.join(format!("{f}.who"))).unwrap_or_default(); let who: HashMap<u32, [String; 3]> = told.lines().filter_map(|l| serde_json::from_str(l).ok()).collect(); let long: HashMap<u32, IpAddr> = told.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let Ok(pcap) = File::open(dir.join(format!("{f}.pcap"))) else { continue }; let (mut pcap, mut at) = (BufReader::with_capacity(128 * 1024, pcap), 0i64);
        for l in list.chunks_exact(LINE) {
            let mut l = line(l); if l.six { if let Some(a) = long.get(&match l.ip { IpAddr::V4(a) => u32::from_le_bytes(a.octets()), _ => 0 }) { l.ip = *a; } else { continue; } } let a = who.get(&l.pid).unwrap_or(&nobody);
            if l.ts < w.from || w.to > 0.0 && l.ts > w.to || !w.app.is_empty() && a[0] != w.app || ip.is_some_and(|i| i != l.ip) || w.port > 0 && w.port != l.port || w.local > 0 && w.local != l.local || w.kind > 0 && w.kind != tell::kind(l.port, l.udp) { continue; }
            let mut had: Option<Vec<u8>> = None;
            let mut bytes = || had.get_or_insert_with(|| { let mut h = [0u8; 16]; let mut o = vec![]; if pcap.seek_relative(l.at as i64 - at).and_then(|_| { at = l.at as i64; pcap.read_exact(&mut h) }).is_ok() { let n = u32::from_le_bytes([h[8], h[9], h[10], h[11]]) as u64; let _ = (&mut pcap).take(n.min(65535)).read_to_end(&mut o); at += 16 + o.len() as i64; } else { at = pcap.stream_position().unwrap_or(0) as i64; } o }).clone();
            // Written by an older version, which did not note it.
            if l.seal == 0 { let b = bytes(); if let Some(p) = crate::win::sniff::foreign(&b, l.ts) { l.seal = tell::seal(l.port, l.udp, &p.data); l.flags = tell::flags(&p); } }
            if w.seal > 0 && w.seal != l.seal { continue; }
            if !want.is_empty() { let ip = l.ip.to_string(); if !want.fits(&tell::Look { app: &a[1], ip: &ip, name: names.get(&ip).map_or("", |n| n), port: l.port, local: l.local, udp: l.udp, out: l.out, size: l.size, flags: l.flags, seal: l.seal }, |t| holds(&bytes(), t.as_bytes())) { continue; } }
            each(&l, a, &mut bytes);
        }
    }
}
fn holds(all: &[u8], text: &[u8]) -> bool { !text.is_empty() && all.windows(text.len()).any(|w| w.eq_ignore_ascii_case(text)) }
/// `read` turns the bytes of a packet into words, its heads and what it carries.
pub fn find(dir: &Path, w: &Want, read: impl Fn(&[u8]) -> Option<(String, Vec<u8>, Vec<u8>)>) -> Found {
    let all = files(dir); let mut o = Found::default(); let most = w.most.clamp(1, 5000);
    if all.is_empty() { return o; }
    let end = |f: i64| fs::read(dir.join(format!("{f}.idx"))).ok().and_then(|l| l.chunks_exact(LINE).next_back().map(|l| line(l).ts)).unwrap_or(f as f64);
    (o.first, o.last) = (all[0] as f64, end(all[all.len() - 1])); o.kept = all.iter().map(|f| fs::metadata(dir.join(format!("{f}.pcap"))).map_or(0, |m| m.len())).sum();
    let (from, to) = (if w.from > 0.0 { w.from.max(o.first) } else { o.first }, if w.to > 0.0 { w.to.min(o.last) } else { o.last }); let step = ((to - from) / 100.0).max(0.001);
    o.bars = vec![[0; 2]; 100];
    let (mut apps, mut hosts, mut kinds) = (HashMap::<String, Part>::new(), HashMap::<IpAddr, [u64; 2]>::new(), [[0u64; 2]; 12]); let mut talks = HashMap::<(IpAddr, u16, u16, bool), (u64, u64, String)>::new(); let (seen, cut) = chosen(dir, w); o.names = names(dir, &seen); if cut { o.since = seen[0] as f64; } let mut last = std::collections::VecDeque::<Packet>::new();
    walk(dir, w, |l, a, bytes| {
        o.n += 1; let size = l.size as u64; o.bytes += size;
        let e = apps.entry(a[0].clone()).or_insert_with(|| Part { key: a[0].clone(), name: a[1].clone(), more: a[2].clone(), ..Default::default() }); e.n += 1; e.bytes += size;
        let h = hosts.entry(l.ip).or_default(); h[0] += 1; h[1] += size; let k = &mut kinds[tell::kind(l.port, l.udp) as usize - 1]; k[0] += 1; k[1] += size; let s = &mut o.seals[(l.seal.clamp(1, 4) - 1) as usize]; s[0] += 1; s[1] += size; o.ways[l.out as usize] += size;
        if l.port != 0 { let t = talks.entry((l.ip, l.port, l.local, l.udp)).or_insert_with(|| (0, 0, a[1].clone())); t.0 += 1; t.1 += size; }
        let b = &mut o.bars[(((l.ts - from) / step).max(0.0) as usize).min(99)]; b[0] += 1; b[1] += size;
        if last.len() >= most { last.pop_front(); }
        let _ = bytes;
        last.push_back(Packet { n: (l.at as u64) << 32 | (l.ts as i64 as u64 & 0xffff_ffff), ts: l.ts, pid: l.pid, app: a[0].clone(), title: a[1].clone(), out: l.out, udp: l.udp, local: l.local, ip: l.ip.to_string(), port: l.port, size: l.size, ..Default::default() });
    });
    // Only what is shown is read.
    let mut open: Option<(i64, File)> = None;
    for p in &mut last {
        let at = p.n >> 32; let Some(f) = all.iter().rev().find(|f| **f as f64 <= p.ts) else { continue };
        if open.as_ref().is_none_or(|o| o.0 != *f) { open = File::open(dir.join(format!("{f}.pcap"))).ok().map(|x| (*f, x)); }
        let Some((_, x)) = &mut open else { continue };
        let (mut h, mut b) = ([0u8; 16], vec![]);
        if x.seek(SeekFrom::Start(at)).and_then(|_| x.read_exact(&mut h)).is_err() { continue; }
        let _ = x.take(u32::from_le_bytes([h[8], h[9], h[10], h[11]]).min(65535) as u64).read_to_end(&mut b);
        if let Some((says, head, data)) = read(&b) { (p.says, p.head, p.data) = (says, head, data); }
    }
    o.list = last.into();
    let sorted = |mut l: Vec<Part>| { l.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.key.cmp(&b.key))); l.truncate(60); l };
    o.apps = sorted(apps.into_values().collect());
    o.hosts = sorted(hosts.into_iter().map(|(ip, v)| Part { key: ip.to_string(), name: o.names.get(&ip.to_string()).cloned().unwrap_or_default(), more: geo::country(ip).into(), n: v[0], bytes: v[1] }).collect());
    o.kinds = sorted(kinds.iter().enumerate().filter(|k| k.1[0] > 0).map(|(i, v)| Part { key: (i + 1).to_string(), name: tell::KINDS[i].into(), n: v[0], bytes: v[1], ..Default::default() }).collect());
    o.talks = sorted(talks.into_iter().map(|((ip, port, local, _), v)| Part { key: format!("{ip}|{port}|{local}"), name: v.2, more: geo::country(ip).into(), n: v.0, bytes: v.1 }).collect());
    let seen: HashSet<&String> = o.list.iter().map(|p| &p.ip).chain(o.hosts.iter().map(|h| &h.key)).collect(); let keep: HashMap<String, String> = o.names.iter().filter(|n| seen.contains(n.0) || o.talks.iter().any(|t| t.key.starts_with(&format!("{}|", n.0)))).map(|(a, b)| (a.clone(), b.clone())).collect(); o.names = keep;
    o
}

/// Something in the packets that a person may want to know, with a few conversations where it happened.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Trouble { pub what: String, pub about: String, /** 0 good to know, 1 may be slow, 2 look at it. */ pub grade: u8, pub n: u64, pub at: Vec<Spot> }
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Spot { pub ts: f64, pub app: String, pub ip: String, pub port: u16, pub local: u16, pub say: String }
/// Goes through all that fits and looks for what went wrong: what was sent twice, broken off, not answered, or could be read.
pub fn check(dir: &Path, w: &Want, read: impl Fn(&[u8]) -> Option<(String, Vec<u8>, Vec<u8>)>) -> Vec<Trouble> {
    const NAMES: [(&str, &str, u8); 8] = [("Sent again", "These packets got lost or came too late, so they were sent once more. Many of them make a line slow.", 1), ("Broken off", "One side ended the connection at once instead of closing it.", 1), ("Nobody answered", "A connection was asked for and nothing came back.", 2), ("Slow to answer", "The first answer took longer than 300 ms.", 1),
        ("The receiver was full", "One side could not take more for a moment, because its program was busy.", 1), ("Names without an address", "A name server was asked and knew nothing.", 1), ("Web pages without encryption", "Everybody on the way can read them.", 2), ("A password that could be read", "It went out without encryption. Change it, and do not use this site for it.", 2)];
    #[derive(Default)] struct Flow { next: [Option<u32>; 2], asked: f64, answered: bool, again: u64 }
    let mut l: Vec<Trouble> = NAMES.iter().map(|n| Trouble { what: n.0.into(), about: n.1.into(), grade: n.2, ..Default::default() }).collect(); let mut flows = HashMap::<(IpAddr, u16, u16), (Flow, String)>::new(); let mut end = 0.0;
    let add = |t: &mut Trouble, ts: f64, app: &str, k: (IpAddr, u16, u16), say: String| { t.n += 1; if t.at.len() < 60 && !t.at.iter().any(|s| s.port == k.1 && s.local == k.2 && s.say == say) { t.at.push(Spot { ts, app: app.into(), ip: k.0.to_string(), port: k.1, local: k.2, say }); } };
    walk(dir, w, |p, a, bytes| {
        end = p.ts; let k = (p.ip, p.port, p.local);
        if p.udp { if p.port == 53 && !p.out { if let Some((s, ..)) = read(&bytes()) { if let Some(n) = s.strip_prefix("Answer for ").and_then(|s| s.strip_suffix(": no address")) { add(&mut l[5], p.ts, &a[1], k, n.into()); } } } return; }
        if p.port == 0 { return; } let b = bytes(); let (f, _) = flows.entry(k).or_insert_with(|| (Flow::default(), a[1].clone())); let side = p.out as usize;
        if p.flags & 4 != 0 { add(&mut l[1], p.ts, &a[1], k, if p.out { "by this computer" } else { "by the server" }.into()); f.answered = true; return; }
        let four = |i: usize| b.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])); let at = tell::top(&b).map_or(0, |t| t.0); let head = (b.get(at + 12).copied().unwrap_or(0) >> 4) as usize * 4; let seq = four(at + 4); let len = (p.size as usize).max(b.len()).saturating_sub(at + head) as u32;
        if p.flags & 2 != 0 { if p.out { *f = Flow { asked: p.ts, ..Default::default() }; } else if f.asked > 0.0 { let ms = (p.ts - f.asked) * 1000.0; f.answered = true; if ms > 300.0 { add(&mut l[3], p.ts, &a[1], k, format!("{ms:.0} ms")); } } f.next[side] = Some(seq.wrapping_add(1)); return; }
        if !p.out { f.answered = true; }
        if len > 0 {
            let next = seq.wrapping_add(len); let old = f.next[side];
            // One byte that was there before only asks whether the other side is still alive.
            if old.is_some_and(|o| (next.wrapping_sub(o) as i32) <= 0) && len > 1 { f.again += 1; l[0].n += 1; if f.again == 3 { l[0].n -= 1; add(&mut l[0], p.ts, &a[1], k, if p.out { "sent" } else { "received" }.into()); } } else { f.next[side] = Some(next); }
            if p.port == 80 && p.out && b.len() > at + head { let d = &b[at + head..]; if let Some((s, ..)) = read(&b).filter(|s| s.0.ends_with(", not encrypted")) { add(&mut l[6], p.ts, &a[1], k, s.trim_end_matches(", not encrypted").into()); } if ["authorization: basic", "password=", "passwd=", "pwd="].iter().any(|t| holds(d, t.as_bytes())) { add(&mut l[7], p.ts, &a[1], k, "sent".into()); } }
        }
        if p.flags & 16 != 0 && b.get(at + 14..at + 16) == Some(&[0, 0]) { add(&mut l[4], p.ts, &a[1], k, if p.out { "this computer" } else { "the server" }.into()); }
    });
    for (k, (f, app)) in &flows { if f.asked > 0.0 && !f.answered && end - f.asked > 3.0 { add(&mut l[2], f.asked, app, *k, "no answer".into()); } }
    l.retain(|t| t.n > 0); l.sort_by_key(|t| std::cmp::Reverse(t.grade)); l
}
/// Takes in a file of Wireshark and others, pcap or pcapng, so it can be looked through like our own. How many came in,
/// and how many of them can not be shown here.
pub fn open(from: &Path, dir: &Path, read: impl Fn(&[u8], f64) -> Option<Packet>) -> Res<(u64, u64)> {
    let bad = || "This is not a file with packets.".to_string(); clear(dir); let mut f = BufReader::with_capacity(1 << 20, File::open(from)?); let mut r = Recorder::still(dir.into())?; let (mut n, mut other) = (0, 0);
    let mut put = |link: u32, ts: f64, b: &[u8]| -> Res<()> {
        // What lies before the packet of the internet depends on where it was recorded.
        let mut at = match link { 1 => 14, 0 | 108 => 4, 113 => 16, 276 => 20, 12 | 14 | 101 | 228 => 0, _ => usize::MAX }; if link == 1 { while b.get(at - 2..at) == Some(&[0x81, 0]) { at += 4; } }
        match b.get(at..).filter(|b| b.len() >= 20 && matches!(b[0] >> 4, 4 | 6)).and_then(|b| Some((b, read(b, ts)?))) { Some((b, p)) => { r.put(&p, &b[..b.len().min(65535)])?; n += 1; } None => other += 1 } Ok(())
    };
    let mut h = [0u8; 4]; f.read_exact(&mut h).map_err(|_| bad())?;
    if h == [0x0a, 0x0d, 0x0d, 0x0a] {
        f.seek(SeekFrom::Start(0))?; let mut big = false; let mut links: Vec<(u32, f64)> = vec![]; let mut head = [0u8; 8];
        while f.read_exact(&mut head).is_ok() {
            let start = head[..4] == [0x0a, 0x0d, 0x0d, 0x0a]; if start { let b = f.fill_buf_some(4)?; big = b == [0x1a, 0x2b, 0x3c, 0x4d]; links.clear(); }
            let num = |b: &[u8]| { let b = [b[0], b[1], b[2], b[3]]; if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) } }; let half = |b: &[u8]| { let b = [b[0], b[1]]; if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) } };
            let len = num(&head[4..8]) as usize; if !(12..=16 << 20).contains(&len) || !len.is_multiple_of(4) { return Err(bad().into()); } let mut b = vec![0u8; len - 8]; if f.read_exact(&mut b).is_err() { break; }
            match num(&head[..4]) {
                1 if b.len() >= 12 => { let mut unit = 1e-6; let mut at = 8; while at + 4 <= b.len() - 4 { let (k, l) = (half(&b[at..]), half(&b[at + 2..]) as usize); if k == 0 { break; } if k == 9 && l == 1 { if let Some(v) = b.get(at + 4) { unit = if v & 128 != 0 { 0.5f64.powi((v & 127) as i32) } else { 0.1f64.powi(*v as i32) }; } } at += 4 + l.div_ceil(4) * 4; } links.push((half(&b) as u32, unit)); }
                6 if b.len() >= 24 => { let Some((link, unit)) = links.get(num(&b) as usize).copied() else { continue }; let ts = ((num(&b[4..]) as u64) << 32 | num(&b[8..]) as u64) as f64 * unit; let n = num(&b[12..]) as usize; if let Some(b) = b.get(20..20 + n) { put(link, ts, b)?; } }
                _ => {}
            }
        }
    } else {
        let (big, unit) = match h { [0xd4, 0xc3, 0xb2, 0xa1] => (false, 1e-6), [0xa1, 0xb2, 0xc3, 0xd4] => (true, 1e-6), [0x4d, 0x3c, 0xb2, 0xa1] => (false, 1e-9), [0xa1, 0xb2, 0x3c, 0x4d] => (true, 1e-9), _ => return Err(bad().into()) };
        let num = |b: &[u8]| { let b = [b[0], b[1], b[2], b[3]]; if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) } }; let mut rest = [0u8; 20]; f.read_exact(&mut rest).map_err(|_| bad())?; let link = num(&rest[16..]) & 0xffff; let mut h = [0u8; 16];
        while f.read_exact(&mut h).is_ok() { let len = num(&h[8..]) as usize; if len > 1 << 20 { return Err(bad().into()); } let mut b = vec![0u8; len]; if f.read_exact(&mut b).is_err() { break; } put(link, num(&h) as f64 + num(&h[4..]) as f64 * unit, &b)?; }
    }
    if n + other == 0 { return Err("There is no packet in this file.".into()); } if n == 0 { clear(dir); return Err("Nothing in this file can be shown here: it has no packets of the internet.".into()); } Ok((n, other))
}
/// Looks at what comes next without taking it.
trait Peek { fn fill_buf_some(&mut self, n: usize) -> Res<Vec<u8>>; }
impl Peek for BufReader<File> { fn fill_buf_some(&mut self, n: usize) -> Res<Vec<u8>> { let mut b = vec![0u8; n]; self.read_exact(&mut b)?; self.seek_relative(-(n as i64))?; Ok(b) } }
/// Everything that fits, as one pcap file. Gives back how many.
pub fn export(dir: &Path, w: &Want, to: &Path) -> Res<u64> {
    let mut o = BufWriter::new(File::create(to)?); o.write_all(&HEAD)?; let (mut n, mut bad) = (0, None);
    walk(dir, w, |l, _, bytes| { if bad.is_some() { return; } let b = bytes(); if b.is_empty() { return; } match pcap_head(&mut o, l.ts, b.len(), l.size as usize).and_then(|_| o.write_all(&b)) { Ok(()) => n += 1, Err(e) => bad = Some(e) } });
    if let Some(e) = bad { return Err(e.into()); } o.flush()?; Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rule(minutes: u32) -> Rule { Rule { minutes, room: ROOM, short: false } }
    #[test]
    fn a_year_is_few_files_and_the_newest_are_looked_through() {
        let dir = std::env::temp_dir().join(format!("year{}", std::process::id())); let _ = fs::remove_dir_all(&dir); let now = crate::now(); let year = Rule { minutes: LONGEST_MINUTES, room: ROOM, short: true };
        let mut r = Recorder::new(dir.clone(), year, Who::default()).unwrap(); let start = now as f64 - 300.0 * 86400.0;
        // Forty minutes in one file, then a day later the next.
        for i in 0..40 { r.put(&packet(start + i as f64 * 60.0, 1, "8.8.8.8", 443), b"x").unwrap(); } r.put(&packet(start + 90000.0, 1, "1.1.1.1", 443), b"y").unwrap(); r.flush(); let read = |b: &[u8]| Some((String::new(), vec![], b.to_vec()));
        assert_eq!(files(&dir).len(), 2); let f = find(&dir, &Want { most: 99, ..Default::default() }, read); assert_eq!((f.n, f.since), (41, 0.0));
        assert_eq!(find(&dir, &Want { most: 99, from: start + 2340.0, to: start + 4000.0, ..Default::default() }, read).n, 1, "the end of a long file");
        let f = find(&dir, &Want { most: 99, look: 64, ..Default::default() }, read); assert_eq!((f.n, f.since > start + 80000.0, f.first < start + 1.0), (1, true, true));
        // What is wanted for a shorter time goes, and the long file only when all of it is too old.
        tidy(&dir, rule(300 * DAY - 20), now); assert_eq!(files(&dir).len(), 2); tidy(&dir, rule(299 * DAY + 60), now); assert_eq!(files(&dir).len(), 1); fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn keeps_only_beginnings_when_it_should_stay_small() {
        let b = raw(false, 24, (5000, 80), 100, 9, &[b"GET / HTTP/1.1\r\n".as_slice(), &[b'a'; 1300]].concat()); let p = crate::win::sniff::foreign(&b, 1.0).unwrap(); let seal = tell::seal(p.port, p.udp, &p.data);
        assert_eq!((worth(&p, seal, &b, false), worth(&p, seal, &b, true)), (b.len(), p.head.len() + SEALED_LEFT)); let b = raw(false, 24, (5000, 443), 100, 9, &[&[22u8, 3, 1, 5, 20][..], &[7; 900]].concat()); let p = crate::win::sniff::foreign(&b, 1.0).unwrap(); assert_eq!(worth(&p, tell::SEALED, &b, true), b.len(), "the name of the server");
    }
    fn packet(ts: f64, pid: u32, ip: &str, port: u16) -> Packet { Packet { ts, pid, ip: ip.into(), port, local: 5000, size: 5, out: true, udp: port == 53, ..Default::default() } }
    #[test]
    fn writes_finds_and_forgets() {
        let dir = std::env::temp_dir().join(format!("record{}", std::process::id())); let _ = fs::remove_dir_all(&dir); let now = crate::now();
        let who: Who = Arc::new(Mutex::new([(7, ["a.exe".into(), "App".into(), "c:\\a.exe".into()])].into()));
        let mut r = Recorder::new(dir.clone(), rule(30), who).unwrap(); let t = now as f64 - 200.0;
        r.put(&packet(t, 7, "8.8.8.8", 53), b"one..").unwrap(); r.put(&packet(t + 1.5, 9, "1.1.1.1", 443), b"two!!").unwrap(); r.put(&packet(t + 100.0, 7, "8.8.8.8", 443), b"Three").unwrap(); r.flush();
        let read = |b: &[u8]| Some((String::from_utf8_lossy(b).into_owned(), vec![], b.to_vec()));
        let f = find(&dir, &Want { most: 10, ..Default::default() }, read); assert_eq!((f.n, f.bytes, f.list.len(), f.apps.len(), f.hosts.len(), f.kinds.len()), (3, 15, 3, 2, 2, 2)); assert_eq!(f.list.iter().map(|p| (p.title.as_str(), p.says.as_str())).collect::<Vec<_>>(), [("App", "one.."), ("Unknown", "two!!"), ("App", "Three")]); assert_eq!(f.bars.iter().map(|b| b[0]).sum::<u64>(), 3);
        assert_eq!(find(&dir, &Want { most: 1, app: "a.exe".into(), ..Default::default() }, read).list[0].says, "Three"); assert_eq!(find(&dir, &Want { most: 9, text: "thr".into(), ..Default::default() }, read).n, 1); assert_eq!(find(&dir, &Want { most: 9, ip: "8.8.8.8".into(), kind: 4, ..Default::default() }, read).n, 1);
        let out = dir.join("out.pcap"); assert_eq!(export(&dir, &Want { app: "a.exe".into(), ..Default::default() }, &out).unwrap(), 2); let b = fs::read(&out).unwrap(); assert_eq!((b.len(), &b[..4], &b[40..45]), (24 + 2 * 21, &HEAD[..4], &b"one.."[..]));
        drop(r); tidy(&dir, rule(1), now); assert_eq!(files(&dir).len(), 1, "the older of two files is gone"); tidy(&dir, rule(30), now + 2 * 86400); assert!(files(&dir).is_empty()); assert!(out.exists(), "only our own files go"); fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn keeps_ipv6_beside_ipv4() {
        let dir = std::env::temp_dir().join(format!("six{}", std::process::id())); let _ = fs::remove_dir_all(&dir); let mut r = Recorder::new(dir.clone(), rule(30), Who::default()).unwrap(); let t = crate::now() as f64 - 20.0;
        for (i, ip) in ["8.8.8.8", "2606:4700::1111", "2606:4700::1111", "fe80::1"].iter().enumerate() { r.put(&packet(t + i as f64, 0, ip, 443), b"x").unwrap(); } r.flush(); let read = |b: &[u8]| Some((String::new(), vec![], b.to_vec()));
        let f = find(&dir, &Want { most: 9, ..Default::default() }, read); assert_eq!(f.list.iter().map(|p| p.ip.as_str()).collect::<Vec<_>>(), ["8.8.8.8", "2606:4700::1111", "2606:4700::1111", "fe80::1"]); assert_eq!((f.hosts.len(), find(&dir, &Want { most: 9, ip: "2606:4700::1111".into(), ..Default::default() }, read).n, find(&dir, &Want { most: 9, text: "ipv6".into(), ..Default::default() }, read).n), (3, 2, 3)); drop(r); fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn keeps_only_the_beginning_of_what_nobody_can_read() {
        let dir = std::env::temp_dir().join(format!("sealed{}", std::process::id())); let _ = fs::remove_dir_all(&dir); let mut r = Recorder::new(dir.clone(), rule(30), Who::default()).unwrap(); let t = crate::now() as f64 - 9.0; let long = |first: &[u8]| [first, &[7u8; 1300]].concat();
        for (i, (port, d)) in [(443, long(&[23, 3, 3, 5, 20])), (443, long(&[22, 3, 1, 5, 20])), (80, long(b"GET / HTTP/1.1\r\n")), (443, long(&[23, 3, 3, 5, 20]))].iter().enumerate() { let b = raw(false, 24, (5000, *port), 100 + i as u32 * 1305, 9, d); let p = crate::win::sniff::foreign(&b, t + i as f64).unwrap(); r.put(&p, &b).unwrap(); } r.flush();
        let f = find(&dir, &Want { most: 9, ..Default::default() }, crate::win::sniff::read); assert_eq!(f.list.iter().map(|p| (p.size, p.data.len())).collect::<Vec<_>>(), [(1345, 64), (1345, 1305), (1356, 1316), (1345, 64)]); assert!(f.kept < 3200);
        assert!(check(&dir, &Want::default(), crate::win::sniff::read).iter().all(|t| t.what != "Sent again"));
        let out = dir.join("o.pcap"); export(&dir, &Want::default(), &out).unwrap(); let b = fs::read(&out).unwrap(); assert_eq!((&b[32..36], &b[36..40]), (&104u32.to_le_bytes()[..], &1345u32.to_le_bytes()[..])); drop(r);
        // Such a cut file, also from another program, still knows the real sizes.
        let to = dir.join("again"); open(&out, &to, crate::win::sniff::foreign).unwrap(); assert_eq!(find(&to, &Want { most: 9, ..Default::default() }, crate::win::sniff::read).list[0].size, 1345); fs::remove_dir_all(dir).unwrap();
    }
    /// A packet as it goes over the line: from this side or to it.
    fn raw(out: bool, flags: u8, ports: (u16, u16), seq: u32, window: u16, data: &[u8]) -> Vec<u8> {
        let (a, b) = ([192, 168, 0, 5], [1, 2, 3, 4]); let (from, to, p) = if out { (a, b, ports) } else { (b, a, (ports.1, ports.0)) }; let len = (40 + data.len()) as u16;
        [&[0x45, 0][..], &len.to_be_bytes(), &[0; 4], &[64, 6, 0, 0], &from, &to, &p.0.to_be_bytes(), &p.1.to_be_bytes(), &seq.to_be_bytes(), &[0; 4], &[0x50, flags], &window.to_be_bytes(), &[0; 4], data].concat()
    }
    #[test]
    fn opens_files_of_others_and_finds_trouble() {
        use crate::win::sniff; let home = std::env::temp_dir().join(format!("opened{}", std::process::id())); let _ = fs::remove_dir_all(&home); fs::create_dir_all(&home).unwrap(); let t = 1_700_000_000.0;
        let l: Vec<(f64, Vec<u8>)> = vec![(0.0, raw(true, 2, (5000, 80), 100, 9, b"")), (0.5, raw(false, 18, (5000, 80), 700, 9, b"")), (0.6, raw(true, 24, (5000, 80), 101, 9, b"POST /in HTTP/1.1\r\nHost: a.example\r\n\r\npassword=x")), (0.7, raw(false, 24, (5000, 80), 701, 9, b"abcd")), (0.8, raw(false, 24, (5000, 80), 701, 9, b"abcd")), (0.85, raw(false, 24, (5000, 80), 701, 9, b"abcd")), (0.9, raw(false, 24, (5000, 80), 701, 9, b"abcd")), (1.0, raw(true, 16, (5000, 80), 160, 0, b"")), (1.1, raw(false, 4, (5000, 80), 705, 0, b"")), (1.2, raw(true, 2, (5001, 443), 1, 9, b"")), (70.0, raw(true, 24, (5002, 443), 1, 9, &[23, 3, 3, 0, 1, 7]))];
        // As Ethernet in a pcap, and bare in a pcapng, whose clock counts in millionths.
        let mut a = HEAD.to_vec(); a[20] = 1; for (at, b) in &l { let b = [&[0u8; 12][..], &[8, 0], b].concat(); pcap_head(&mut a, t + at, b.len(), 0).unwrap(); a.extend(b); } let b = [&[0u8; 12][..], &[0x86, 0xdd], &[0x60; 50]].concat(); pcap_head(&mut a, t, b.len(), 0).unwrap(); a.extend(b);
        let block = |k: u32, b: &[u8]| { let mut b = b.to_vec(); while !b.len().is_multiple_of(4) { b.push(0); } let n = (b.len() as u32 + 12).to_le_bytes(); [&k.to_le_bytes()[..], &n, &b, &n].concat() };
        let mut g = [block(0x0a0d0d0a, &[0x4d, 0x3c, 0x2b, 0x1a, 1, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255]), block(1, &[101, 0, 0, 0, 0, 0, 0, 0, 9, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0, 0])].concat(); for (at, b) in &l { let ts = ((t + at) * 1e6) as u64; let n = (b.len() as u32).to_le_bytes(); g.extend(block(6, &[&[0; 4][..], &((ts >> 32) as u32).to_le_bytes(), &(ts as u32).to_le_bytes(), &n, &n, b].concat())); }
        for (i, (file, other)) in [(a, 1), (g, 0)].into_iter().enumerate() {
            let (from, dir) = (home.join("x.cap"), home.join(format!("in{i}"))); fs::write(&from, &file).unwrap(); assert_eq!(open(&from, &dir, sniff::foreign).unwrap(), (11, other)); let any = Want { most: 50, ..Default::default() };
            let f = find(&dir, &any, sniff::read); assert!((f.list[0].ts - t).abs() < 1e-4); assert_eq!((f.n, f.list.len(), f.list[0].out, f.talks.len(), f.seals[2][0], f.seals[0][0]), (11, 11, true, 3, 1, 5)); assert_eq!(find(&dir, &Want { seal: 3, ..any.clone() }, sniff::read).n, 1); assert_eq!(find(&dir, &Want { text: "rst or size>80".into(), ..any.clone() }, sniff::read).n, 2);
            let c = check(&dir, &any, sniff::read); let n = |w: &str| c.iter().find(|t| t.what == w).map_or(0, |t| t.n); assert_eq!((n("Sent again"), n("Broken off"), n("Nobody answered"), n("Slow to answer"), n("The receiver was full"), n("Web pages without encryption"), n("A password that could be read")), (3, 1, 1, 1, 1, 1, 1), "{c:?}");
            for cut in [3, 10, 30, 70, 200] { fs::write(&from, &file[..cut.min(file.len())]).unwrap(); let _ = open(&from, &dir, sniff::foreign); }
        }
        fs::remove_dir_all(home).unwrap();
    }
}
