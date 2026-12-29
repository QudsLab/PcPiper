// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Packets: as they come, those that were kept on the disk, and those of a file, to look through without another program.
use crate::{apart, chart, kit::*, scene::*, shell::{Answer, Cx, Job}, text::*};
use serde::Deserialize;
use serde_json::json;
use slint::Image;
use std::{collections::{HashMap, VecDeque}, rc::Rc};
use tiny_skia::*;
use whoisthere_model::{packets as tell, *};

const MOST: usize = 4000;
/// As many lie in the list; the figures beside it are of all.
const SHOWN: usize = 1500;
const ROW: f32 = 30.0;
type Names = HashMap<String, String>;
fn host(cx: &Cx, names: &Names, ip: &str) -> Option<String> { names.get(ip).cloned().or_else(|| cx.name_of_ip(ip)) }

/// Where the columns begin, for a list of this width.
struct Cols { app: f32, way: f32, with: f32, size: f32, says: f32 }
fn cols(w: f32, one: bool) -> Cols { let app = 104.0; let way = if one { app } else { app + if w < 640.0 { 30.0 } else { (w * 0.18).clamp(110.0, 200.0) } }; let with = way + 22.0; let size = if one { with } else { with + (w * 0.27).clamp(150.0, 300.0) }; Cols { app, way, with, size, says: size + 74.0 } }
/// One packet in a list.
fn row(ui: &mut Ui, cx: &mut Cx, names: &Names, c: R, k: &Packet, one: bool, on: bool) -> Touch {
    let t = ui.t; let hit = ui.spot_on(id("packet", (k.n, k.local)), c, &k.says, 6.0, if on { t.lit() } else { 0 }, t.raise, on); let l = cols(c.w, one); let ms = format!("{}.{:03}", second(k.ts), (k.ts.fract() * 1000.0) as u32); ui.text(r(c.x + 8.0, c.y, 100.0, c.h), &ms, 12.0, t.soft, N, AL);
    if !one { let path = cx.path_of(&k.app); cx.icon(ui, &path, c.x + l.app, c.mid(), 18.0); ui.word(r(c.x + l.app + 24.0, c.y, l.way - l.app - 30.0, c.h), if l.way - l.app < 60.0 { "" } else if k.title.is_empty() { "Unknown" } else { &k.title }, 13.0, t.ink); }
    ui.sign(if k.out { "up" } else { "in" }, c.x + l.way, c.mid() - 6.0, 12.0, if k.out { t.tx } else { t.rx });
    if !one { let name = host(cx, names, &k.ip); let s = name.as_deref().unwrap_or(&k.ip); let s = if k.port == 0 { s.to_string() } else { format!("{s}:{}", k.port) }; ui.text(r(c.x + l.with, c.y, l.size - l.with - 8.0, c.h), &s, 12.0, t.body, if name.is_some() { W } else { N }, AL); }
    ui.num(r(c.x + l.size, c.y, 62.0, c.h), &bytes(k.size as f64), 12.0, t.soft); let seal = tell::seal(k.port, k.udp, &k.data); let x = c.x + l.says; if seal == tell::SEALED { ui.sign("lock", x + 4.0, c.mid() - 6.5, 13.0, t.faint); } else if seal == tell::READABLE { ui.sign("file", x + 4.0, c.mid() - 6.5, 13.0, t.fresh); }
    ui.word(r(x + 26.0, c.y, c.right() - x - 30.0, c.h), if k.says.is_empty() { "Only keeps the connection going" } else { &k.says }, 13.0, if seal == tell::EMPTY || k.says.is_empty() { t.faint } else { t.body }); hit
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Said { out: bool, text: String, /** So many bytes behind it are no text. */ rest: u64, /** And so many were not kept. */ gone: u64 }
/// Text, when most of it is text.
fn readable(d: &[u8]) -> Option<String> { let good = d.iter().filter(|b| matches!(b, 9 | 10 | 13 | 32..=126)).count(); (d.len() > 3 && good * 10 >= d.len() * 9).then(|| String::from_utf8_lossy(d).replace('\r', "")) }
/// The open packet: which part of it is shown, and which field was pressed.
#[derive(Default)]
struct View { part: usize, mark: Option<usize>, /** The conversation is still being read. */ wait: bool, /** It lies on the disk, so all of it can be saved. */ kept: bool }
#[derive(PartialEq)]
enum Did { No, Shut, Follow, Save }
/// All of its bytes as numbers and letters. `mark`: these are lit.
fn dump(ui: &mut Ui, key: Id, p: R, b: &[u8], mark: Option<(usize, usize)>) {
    let t = ui.t; let one = wide("0", 12.0, N); let each = if p.w > 48.0 + one * 66.0 + 12.0 { 16 } else { 8 }; let letters = 44.0 + one * (each as f32 * 3.0 + 1.0);
    ui.scroll(key, p, b.len().div_ceil(each) as f32 * 19.0, |ui, p| for (i, l) in b.chunks(each).enumerate() {
        let c = r(p.x, p.y + i as f32 * 19.0, p.w, 19.0); if !ui.seen(c) { continue; } let from = i * each;
        if let Some((a, z)) = mark { let (a, z) = (a.max(from), z.min(from + l.len())); if a < z { let (a, z) = ((a - from) as f32, (z - from) as f32); ui.rect(r(c.x + 44.0 + a * 3.0 * one - 2.0, c.y + 1.0, (z - a) * 3.0 * one - one + 4.0, 17.0), thin(t.rx, 0.35), 0, 3.0); ui.rect(r(c.x + letters + a * one - 1.0, c.y + 1.0, (z - a) * one + 2.0, 17.0), thin(t.rx, 0.35), 0, 3.0); } }
        ui.text(r(c.x, c.y, 44.0, c.h), &format!("{from:04x}"), 12.0, t.faint, N, AL); ui.text(r(c.x + 44.0, c.y, letters - 44.0, c.h), &l.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "), 12.0, t.body, N, AL);
        ui.text(r(c.x + letters, c.y, each as f32 * one + 4.0, c.h), &l.iter().map(|b| if (33..127).contains(b) { *b as char } else { '·' }).collect::<String>(), 12.0, t.soft, N, AL);
    });
}
/// One packet taken apart. A press on a field lights its bytes.
#[allow(clippy::too_many_arguments)]
fn open(ui: &mut Ui, cx: &mut Cx, to: &'static str, c: R, names: &Names, k: &Packet, v: &mut View, said: Option<(&[Said], &[tell::Step])>, gap: Option<f64>) -> Did {
    let t = ui.t; let mut did = Did::No; ui.rect(c, t.inner(), t.hair2, 9.0); let mut p = c.inset(14.0, 10.0); let small = c.h < 260.0; let mut h = p.cut_top(34.0);
    let x = h.cut_right(28.0); if ui.spot(id(to, "packet close"), r(x.x, x.mid() - 14.0, 28.0, 28.0), "Close", 7.0, 0, t.raise).click { did = Did::Shut; } ui.sign("close", x.x + 8.0, x.mid() - 6.0, 12.0, t.soft);
    let narrow = p.w < 620.0; let mut tabs = vec!["Packet", "Bytes"]; if said.is_some() { tabs.extend([if narrow { "Talk" } else { "Conversation" }, "Timeline"]); } let v_part = v.part.min(tabs.len() - 1);
    let path = cx.path_of(&k.app); let name = host(cx, names, &k.ip).unwrap_or(k.ip.clone()); let title = format!("{} {} {name}", if k.title.is_empty() { "Unknown" } else { &k.title }, if k.out { "to" } else { "from" });
    let mut bar = if narrow && !small { p.cut_top(38.0) } else { let w = Ui::pick_width(&tabs) + 160.0; h.cut_right(w.min(h.w * 0.6)) };
    cx.icon(ui, &path, h.x, h.mid(), 20.0); ui.text(r(h.x + 30.0, h.y, h.w - 30.0, h.h), &title, 14.0, t.ink, B, AL); if let Some(i) = ui.pick_l(&format!("{to} packet part"), &mut bar, &tabs, v_part) { v.part = i; }
    let small_press = |ui: &mut Ui, bar: &mut R, key: &str, sign: &str, say: &str| { let c = bar.cut_right(32.0); bar.cut_right(8.0); let c = r(c.x, c.mid() - 16.0, 32.0, 32.0); let hit = ui.spot(id(to, key), c, say, 8.0, 0, t.raise); ui.rect(c, 0, t.hair2, 8.0); ui.sign(sign, c.x + 8.0, c.y + 8.0, 16.0, t.ink); if hit.over { ui.tip(&[(say.into(), 0, false)]); } hit.click };
    if said.is_some() && k.port != 0 && small_press(ui, &mut bar, "follow", "find", "List only this conversation") { did = Did::Follow; } if said.is_some() && !k.udp && k.port != 0 && !v.wait && v.kept && small_press(ui, &mut bar, "save talk", "save", "Save what was said as a file") { did = Did::Save; } p.cut_top(if small { 4.0 } else { 8.0 });
    let all = apart::whole(k); let l = apart::fields(k); let mark = v.mark.and_then(|i| l.get(i)).map(|f| f.at);
    match v_part {
        0 => {
            let low = if p.h > 420.0 { let c = p.cut_low((p.h * 0.36).min(all.len().div_ceil(if p.w > 48.0 + 7.2 * 66.0 + 12.0 { 16 } else { 8 }) as f32 * 19.0 + 14.0)); Some(r(c.x, c.y + 12.0, c.w, c.h - 12.0)) } else { None };
            let h = ui.para(r(p.x, p.y, p.w, 0.0), if k.says.is_empty() { "Only keeps the connection going." } else { &k.says }, 13.5, t.ink); p.cut_top(h + 2.0); let seal = tell::seal(k.port, k.udp, &k.data);
            let mut s = format!("{}, {} with {} inside", tell::SEALS[seal as usize - 1], bytes(k.size as f64), bytes((k.size as f64 - k.head.len() as f64).max(0.0))); if let Some(g) = gap { s += &if g < 1.0 { format!(", {:.1} ms after the one before", g * 1000.0) } else { format!(", {g:.1} s after the one before") }; } let h = ui.para(r(p.x, p.y, p.w, 0.0), &s, 12.5, if seal == tell::READABLE { t.fresh } else { t.soft }); p.cut_top(h + 8.0);
            let two = p.w > 720.0 && low.is_none(); let mut groups: Vec<(&str, Vec<usize>)> = vec![]; for (i, f) in l.iter().enumerate() { match groups.last_mut() { Some(g) if g.0 == f.group => g.1.push(i), _ => groups.push((f.group, vec![i])) } } if groups.is_empty() { return did; }
            let high = |g: &(&str, Vec<usize>)| 28.0 + g.1.len() as f32 * 23.0 + 8.0; let inside = if two { groups.iter().step_by(2).map(high).sum::<f32>().max(groups.iter().skip(1).step_by(2).map(high).sum()) } else { groups.iter().map(high).sum() };
            ui.scroll(id(to, "fields"), p, inside, |ui, p| { let mut y = [p.y; 2]; for (n, g) in groups.iter().enumerate() {
                let c = if two { n % 2 } else { 0 }; let q = r(p.x, y[c], p.w - 12.0, high(g)).col(c, if two { 2 } else { 1 }, 24.0); ui.text(r(q.x, q.y, q.w, 24.0), g.0, 12.5, t.soft, B, AL); ui.line(q.x, q.y + 25.0, q.w); let key = 128.0f32.min(q.w * 0.42);
                for (i, f) in g.1.iter().enumerate() { let e = r(q.x - 6.0, q.y + 28.0 + i as f32 * 23.0, q.w + 12.0, 23.0); let n = *f; let f = &l[n]; let on = v.mark == Some(n); let hit = ui.spot_on(id(to, ("field", n)), e, &f.name, 5.0, if on { thin(t.rx, 0.3) } else { 0 }, t.raise, on); ui.word(r(e.x + 6.0, e.y, key, e.h), &f.name, 13.0, t.soft); ui.text(r(e.x + 12.0 + key, e.y, e.w - key - 16.0, e.h), &f.value, 12.5, t.ink, N, AL); if hit.click { v.mark = if on { None } else { Some(n) }; } if hit.over && wide(&f.value, 12.5, N) > e.w - key - 16.0 { ui.tip(&[(f.value.chars().take(64).collect(), 0, true)]); } }
                y[c] += high(g);
            } });
            if let Some(c) = low { ui.line(c.x, c.y - 7.0, c.w); dump(ui, id(to, "bytes low"), c, &all, mark); }
        }
        1 => dump(ui, id(to, "bytes"), p, &all, mark),
        3 => { let l = said.map_or(&[][..], |s| s.1); if v.wait { ui.loads(p, "Reading the conversation"); return did; } steps(ui, id(to, "steps"), p, k, l, &name); }
        _ => { let l = said.map_or(&[][..], |s| s.0); if v.wait { ui.loads(p, "Reading the conversation"); return did; } if l.is_empty() { ui.none(p, match tell::seal(k.port, k.udp, &k.data) { tell::SEALED => "It is encrypted, so only the two ends can read what they say.", tell::EMPTY => "Nothing that can be read was kept of it.", _ => "It is not text, and not in a language that PcPiper knows." }); } ui.flow(id(to, "said"), p, |ui, p| { let mut y = p.y; for s in l { ui.sign(if s.out { "up" } else { "in" }, p.x, y + 4.0, 12.0, if s.out { t.tx } else { t.rx }); for line in s.text.lines().take(60) { let h = ui.para(r(p.x + 22.0, y, p.w - 40.0, 0.0), &line.chars().take(400).collect::<String>(), 12.5, if s.out { t.ink } else { t.body }); y += h; } let more = match (s.rest, s.gone) { (0, 0) => String::new(), (0, g) => format!("{} of it were not kept", bytes(g as f64)), (n, _) => format!("then {} that are no text", bytes(n as f64)) }; if !more.is_empty() { ui.word(r(p.x + 22.0, y, p.w - 40.0, 20.0), &more, 12.0, t.faint); y += 20.0; } y += 8.0; } y - p.y }); }
    } did
}

/// A conversation as a ladder: this computer on the left, the other side on the right, and each packet a line between them.
fn steps(ui: &mut Ui, key: Id, mut p: R, k: &Packet, l: &[tell::Step], name: &str) {
    const EACH: f32 = 34.0; let t = ui.t; if l.is_empty() { return ui.none(p, "Nothing of it was kept."); } let h = p.cut_top(24.0); let (a, z) = (p.x + 74.0, p.right() - 74.0); let half = (z - a) / 2.0 - 8.0;
    ui.text(r(a - 4.0, h.y, half, h.h), "This computer", 12.5, t.soft, B, AL); ui.text(r(a + 100.0, h.y, z - a - 96.0, h.h), name, 12.5, t.soft, B, AR); let first = l[0].ts;
    ui.scroll(key, p, l.len() as f32 * EACH + 6.0, |ui, q| for (i, s) in l.iter().enumerate() {
        let c = r(q.x, q.y + i as f32 * EACH, q.w - 10.0, EACH); if !ui.seen(c) { continue; } let ink = if s.out { t.tx } else { t.rx }; let on = (s.ts - k.ts).abs() < 1e-6 && s.out == k.out; if on { ui.rect(c, t.lit(), 0, 5.0); } ui.rect(r(a, c.y, 1.0, EACH), t.hair2, 0, 0.0); ui.rect(r(z, c.y, 1.0, EACH), t.hair2, 0, 0.0);
        let after = (s.ts - first) * 1000.0; let say = if after < 1000.0 { format!("{after:.1} ms") } else { format!("{:.2} s", after / 1000.0) }; ui.num(r(c.x, c.y + 13.0, 66.0, 18.0), &say, 11.0, t.faint); if s.size > 0 { ui.num(r(z + 6.0, c.y + 13.0, c.right() - z - 8.0, 18.0), &bytes(s.size as f64), 11.0, t.faint); }
        ui.text(r(a + 8.0, c.y + 3.0, z - a - 16.0, 19.0), &s.does, 12.5, if s.size > 0 || !matches!(s.does.as_str(), "Got it") { t.ink } else { t.faint }, W, AC); ui.rect(r(a + 4.0, c.y + 24.0, z - a - 7.0, 1.5), thin(ink, if s.size > 0 { 1.0 } else { 0.5 }), 0, 0.0); ui.dot(if s.out { z } else { a + 0.5 }, c.y + 24.75, 7.0, ink);
        // A long silence is said, because that is mostly what one looks for.
        if let Some(b) = i.checked_sub(1).map(|b| l[b].ts) { if s.ts - b > 1.0 { ui.rect(r(a - 2.5, c.y, 6.0, 2.0), t.bad, 0, 1.0); ui.rect(r(z - 2.5, c.y, 6.0, 2.0), t.bad, 0, 1.0); } }
    });
}
/// What came last, for as long as somebody looks.
#[derive(Default)]
pub struct Packs { l: VecDeque<Packet>, last: u64, error: String, still: bool, names: Names, /** The one that is open. It stays, also when the list has gone on without it. */ on: Option<Packet>, view: View }
impl Packs {
    pub fn got(&mut self, a: Answer) {
        match a { Answer::Reply(Reply::Packets(p)) => { self.error = p.error; if let Some(n) = p.list.last() { self.last = n.n; } if !self.still { for k in &p.list { for (a, n) in tell::names(k) { if self.names.len() < 5000 { self.names.insert(a, n); } } } self.l.extend(p.list); while self.l.len() > MOST { self.l.pop_front(); } } } Answer::Bad(e) => self.error = e, _ => {} }
    }
    fn ask(&self, ui: &mut Ui, cx: &mut Cx, to: &'static str, app: Option<String>, ip: Option<String>) { let after = self.last; cx.every(to, "packets", 0.5, || Job::Ask(Request::Packets { on: true, after, app, ip })); ui.again(0.5); }
    /// A small list by itself, newest first: the packets of one app with one address.
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, to: &'static str, at: R, only: (String, String)) {
        self.ask(ui, cx, to, Some(only.0).filter(|s| !s.is_empty()), Some(only.1).filter(|s| !s.is_empty())); let mut at = at;
        if !self.error.is_empty() { let mut p = at; crate::wall::needs(ui, cx, &mut p, &self.error); at = p; }
        let low = self.on.clone(); let on = low.as_ref().map(|p| p.n); let foot = if low.is_some() { at.cut_low(196.0) } else { R::default() };
        if self.l.is_empty() && low.is_none() { ui.none(at, if self.error.is_empty() { "Nothing goes over the line now. Packets appear here as they come." } else { "" }); return; }
        let mut pick = None; let l = &self.l; let names = &self.names; ui.scroll(id(to, "packets"), at, l.len() as f32 * ROW, |ui, p| for (i, k) in l.iter().rev().enumerate() { let c = r(p.x, p.y + i as f32 * ROW, p.w - 12.0, ROW); if !ui.seen(c) { continue; } let hit = row(ui, cx, names, c, k, true, on == Some(k.n)); if hit.click { pick = Some(k.clone()); } if hit.right { let m = cx.packet_items(k); cx.menu(ui.mouse, m); } });
        if let Some(k) = pick { self.view.mark = None; self.on = if on == Some(k.n) { None } else { Some(k) }; }
        if let Some(k) = low { if open(ui, cx, to, r(foot.x, foot.y + 8.0, foot.w, foot.h - 8.0), &self.names, &k, &mut self.view, None, None) == Did::Shut { self.on = None; } }
    }
    /// The figures of what is in the memory, made like those of the disk.
    fn found(&self, w: &Want, q: &tell::Query) -> Found {
        let last = self.l.back().map_or(0.0, |p| p.ts); let mut o = Found { first: last - 60.0, last, kept: self.l.iter().map(|p| p.size as u64).sum(), bars: vec![[0; 2]; 120], names: self.names.clone(), ..Default::default() };
        let (mut apps, mut hosts, mut kinds, mut talks) = (HashMap::<&str, Part>::new(), HashMap::<&str, Part>::new(), HashMap::<u8, Part>::new(), HashMap::<String, Part>::new()); let no = String::new();
        for p in &self.l {
            let (kind, seal) = (tell::kind(p.port, p.udp), tell::seal(p.port, p.udp, &p.data)); let name = self.names.get(&p.ip).unwrap_or(&no);
            if !w.app.is_empty() && p.app != w.app || !w.ip.is_empty() && p.ip != w.ip || w.kind > 0 && kind != w.kind || w.seal > 0 && seal != w.seal || w.talk.as_ref().is_some_and(|t| (&t.0, t.1, t.2) != (&p.ip, p.port, p.local)) { continue; }
            if !q.fits(&tell::Look { app: &p.title, ip: &p.ip, name, port: p.port, local: p.local, udp: p.udp, out: p.out, size: p.size, flags: tell::flags(p), seal }, |s| p.says.to_lowercase().contains(s) || p.data.windows(s.len().max(1)).any(|w| w.eq_ignore_ascii_case(s.as_bytes()))) { continue; }
            let size = p.size as u64; o.n += 1; o.bytes += size; o.ways[p.out as usize] += size; let s = &mut o.seals[seal as usize - 1]; s[0] += 1; s[1] += size; if p.ts > o.first { let b = &mut o.bars[(((p.ts - o.first) * 2.0) as usize).min(119)]; b[0] += 1; b[1] += size; }
            let e = apps.entry(&p.app).or_insert_with(|| Part { key: p.app.clone(), name: p.title.clone(), ..Default::default() }); e.n += 1; e.bytes += size; let e = hosts.entry(&p.ip).or_insert_with(|| Part { key: p.ip.clone(), name: name.clone(), ..Default::default() }); e.n += 1; e.bytes += size;
            let e = kinds.entry(kind).or_insert_with(|| Part { key: kind.to_string(), name: tell::KINDS[kind as usize - 1].into(), ..Default::default() }); e.n += 1; e.bytes += size; if p.port != 0 { let e = talks.entry(format!("{}|{}|{}", p.ip, p.port, p.local)).or_insert_with_key(|k| Part { key: k.clone(), name: p.title.clone(), ..Default::default() }); e.n += 1; e.bytes += size; }
            o.list.push(p.clone());
        }
        let n = o.list.len(); if n > SHOWN { o.list.drain(..n - SHOWN); } let sorted = |mut l: Vec<Part>| { l.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.key.cmp(&b.key))); l.truncate(60); l };
        (o.apps, o.hosts, o.kinds, o.talks) = (sorted(apps.into_values().collect()), sorted(hosts.into_values().collect()), sorted(kinds.into_values().collect()), sorted(talks.into_values().collect())); o
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Part { key: String, name: String, more: String, n: u64, bytes: u64 }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Found { list: Vec<Packet>, n: u64, bytes: u64, first: f64, last: f64, kept: u64, since: f64, apps: Vec<Part>, hosts: Vec<Part>, kinds: Vec<Part>, talks: Vec<Part>, seals: [[u64; 2]; 4], ways: [u64; 2], names: Names, bars: Vec<[u64; 2]> }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Trouble { what: String, about: String, grade: u8, n: u64, at: Vec<Spot> }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Spot { ts: f64, app: String, ip: String, port: u16, local: u16, say: String }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Item { key: String, ts: f64, app: String, title: String, host: String, name: String, kind: String, size: u64, whole: bool, ip: String, port: u16, local: u16 }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Files { list: Vec<Item>, more: bool }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Wait { what: String, about: String, n: u64, middle: f64, slow: f64, steps: [u64; 6], at: Vec<Late> }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Late { ts: f64, ms: f64, app: String, title: String, ip: String, port: u16, local: u16, say: String }
#[derive(Clone)]
enum Dug { Files(Files), Waits(Vec<Wait>), Bad(String) }
/// What was found by looking deeper, and for which choice.
#[derive(Default)]
struct Dig { /** One is on its way: for this choice. */ out: Option<String>, got: Option<(String, Rc<Dug>)> }
const DIGS: [[&str; 2]; 2] = [["files", "files file"], ["waits", "waits file"]];
fn ms(v: f64) -> String { if v < 10.0 { format!("{v:.1} ms") } else if v < 1000.0 { format!("{v:.0} ms") } else { format!("{:.1} s", v / 1000.0) } }
const KEEP: [(u32, &str); 5] = [(30, "30 min"), (1440, "24 hours"), (10080, "Week"), (43200, "Month"), (525600, "Year")];
/// How long packets stay: to choose from.
pub fn keeps() -> [&'static str; 5] { KEEP.map(|k| k.1) }
pub fn keep_at(m: u32) -> usize { KEEP.iter().position(|k| k.0 == m).unwrap_or(9) }
pub fn keep_of(i: usize) -> u32 { KEEP[i].0 }

/// What is chosen: everything else is left out.
#[derive(Clone, Debug, Default, PartialEq)]
struct Want { app: String, ip: String, kind: u8, seal: u8, /** Address, port and own port of one conversation. */ talk: Option<(String, u16, u16)>, /** The part of the time that is looked at. */ span: Option<(f64, f64)> }
impl Want {
    fn json(&self, q: &str, most: usize) -> serde_json::Value { let (from, to) = self.span.unwrap_or((0.0, 0.0)); let (ip, port, local) = self.talk.clone().unwrap_or((self.ip.clone(), 0, 0)); json!({ "from": from, "to": to, "app": self.app, "ip": ip, "port": port, "local": local, "kind": self.kind, "seal": self.seal, "text": q, "most": most }) }
}
/// Live, kept, of a file.
const LIVE: usize = 0; const KEPT: usize = 1; const FILE: usize = 2;
const FINDS: [&str; 3] = ["", "find", "find file"];

/// The page.
#[derive(Default)]
pub struct Packets { /** They should stay for less time, but then older ones go. */ fewer: Option<u32>, live: Packs, part: usize, pub state: Recording, known: bool, found: [Option<Rc<Found>>; 3], bad: String, want: Want, /** The lists beside it as they were before one of them was chosen, so another one can be chosen at once. */ before: [Vec<Part>; 4], pull: Option<(f32, f32)>, on: [Option<Packet>; 3], view: View, side: usize, whole: Option<Packet>, said: Option<Vec<Said>>, asked: [String; 3], /** What the question on its way is about, and what the numbers on the page are about. */ sent: [String; 3], has: [String; 3], /** Since when the page waits for others. */ since: Option<f64>, stamp: u64, saving: bool, file: Option<(String, u64, u64)>, opening: bool, check: [Option<Result<Vec<Trouble>, String>>; 3], checking: bool, /** One of the troubles is unfolded. */ seen: Option<usize>, help: bool, /** All together, files, answer times. */ tab: usize, digs: [[Dig; 2]; 2], steps: Vec<tell::Step>, /** To be put into the search. */ look: Option<String> }
impl Packets {
    /// For pictures: the kept ones, and only the last seconds of them.
    pub fn show(&mut self, last: Option<f64>) { self.part = KEPT; self.want.span = last.zip(self.found[KEPT].as_ref()).map(|(s, f)| (f.last - s, f.last)); }
    /// Only those of an app, or of its talk with one address.
    pub fn only(&mut self, app: String, ip: String) { self.want = Want { app, ip, ..Default::default() }; self.before = Default::default(); self.part = usize::from(self.state.on); }
    /// What the menu of a packet or of the saving asks for.
    pub fn does(&mut self, cx: &mut Cx, what: &'static str, s: String) {
        match what { "app" => { self.want.app = s; self.before[0].clear(); } "ip" => { self.want.ip = s; self.before[1].clear(); } "look" => self.look = Some(s), _ => { self.saving = true; let q = serde_json::from_str::<serde_json::Value>(&s).unwrap_or_default(); cx.job("packs", what, Job::Tool(json!({ "packets": q }))); } }
    }
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        if let Some((d, side)) = DIGS.iter().enumerate().find_map(|(d, w)| w.iter().position(|w| *w == what).map(|s| (d, s))) {
            let g = &mut self.digs[d][side]; let Some(key) = g.out.take() else { return }; let v = match a { Answer::Json(v) if d == 0 => serde_json::from_value(v).map(Dug::Files).unwrap_or_else(|e| Dug::Bad(e.to_string())), Answer::Json(v) => serde_json::from_value(v).map(Dug::Waits).unwrap_or_else(|e| Dug::Bad(e.to_string())), Answer::Bad(e) => Dug::Bad(e), _ => return }; g.got = Some((key, Rc::new(v))); return;
        }
        match (what, a) {
            ("saved", Answer::Json(v)) => { self.saving = false; if let Some(n) = v["size"].as_f64() { cx.say(if v["cut"] == true { format!("Only the first {} were saved, there is more than that.", bytes(n)) } else { format!("{} saved.", bytes(n)) }); } } ("saved", Answer::Bad(e)) => { self.saving = false; cx.say(e); }
            ("packets", a) => self.live.got(a), ("record", Answer::Reply(Reply::Record(s))) => { if !self.known && s.on { self.part = KEPT; } self.known = true; self.state = s; }
            ("find", Answer::Json(v)) => { self.bad.clear(); self.has[KEPT] = self.sent[KEPT].clone(); self.found[KEPT] = serde_json::from_value(v).ok().map(Rc::new); } ("find file", Answer::Json(v)) => { self.bad.clear(); self.has[FILE] = self.sent[FILE].clone(); self.found[FILE] = serde_json::from_value(v).ok().map(Rc::new); } ("find" | "find file", Answer::Bad(e)) => { let i = if what == "find" { KEPT } else { FILE }; self.has[i] = self.sent[i].clone(); self.bad = e; }
            ("whole", Answer::Bad(e)) => { self.said = Some(vec![]); self.steps.clear(); cx.say(e); }
            ("whole", Answer::Json(v)) => { self.whole = serde_json::from_value(v["packet"].clone()).ok(); self.said = Some(serde_json::from_value(v["said"].clone()).unwrap_or_default()); self.steps = serde_json::from_value(v["steps"].clone()).unwrap_or_default(); }
            ("check" | "check file", a) => { self.checking = false; self.check[if what == "check" { KEPT } else { FILE }] = match a { Answer::Json(v) => Some(serde_json::from_value(v).map_err(|e| e.to_string())), Answer::Bad(e) => Some(Err(e)), _ => None }; }
            ("open", Answer::Json(v)) => { self.opening = false; if let Some(n) = v["name"].as_str() { self.bad.clear(); self.side = 1; self.file = Some((n.into(), v["n"].as_u64().unwrap_or(0), v["other"].as_u64().unwrap_or(0))); (self.found[FILE], self.on[FILE], self.check[FILE], self.want, self.before) = Default::default(); self.asked[FILE].clear(); cx.stale("packs", "find file"); } } ("open", Answer::Bad(e)) => { self.opening = false; self.file = None; self.found[FILE] = None; cx.say(e); }
            ("pcap", Answer::Json(v)) => { self.saving = false; if let Some(n) = v["n"].as_u64() { cx.say(format!("{} packets saved.", count(n))); } } ("csv", Answer::Json(v)) => { self.saving = false; if let Some(n) = v["n"].as_u64() { cx.say(format!("{} packets saved as a table.", count(n))); } } ("pcap" | "csv", Answer::Bad(e)) => { self.saving = false; cx.say(e); }
            _ => {}
        }
    }
    fn keep(&mut self, cx: &mut Cx, to: u32) { self.state.minutes = to; cx.ask("packs", "record", Request::Record { on: None, minutes: Some(to), clear: false }); cx.stale("tips", "advice"); self.asked[KEPT].clear(); self.has[KEPT].clear(); }
    fn open_file(&mut self, cx: &mut Cx) { self.opening = true; cx.job("packs", "open", Job::Tool(json!({ "packets": { "open": true } }))); }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        ui.panel(at); let t = ui.t; let mut p = at.inset(17.0, 0.0); let mut bar = p.cut_top(56.0); cx.every("packs", "record", 2.0, || Job::Ask(Request::Record { on: None, minutes: None, clear: false })); let part = self.part;
        if let Some(i) = ui.pick_l("packs what", &mut bar, &["Live", "Kept", "File"], part) { self.part = i; self.pull = None; }
        if part == FILE { if ui.press_r(id("packs open", 0), &mut bar, if self.opening { "Opening…" } else { "Open a file" }, "folder", if self.opening { How::Off } else { How::Main }) { self.open_file(cx); } }
        else { let on = self.state.on; if ui.press_r(id("packs record", 0), &mut bar, if on { "Stop keeping" } else { "Keep packets" }, if on { "pause" } else { "record" }, if on { How::Red } else { How::Main }) { if !cx.counted() && !on { cx.count(); } else { self.state.on = !on; cx.ask("packs", "record", Request::Record { on: Some(!on), minutes: None, clear: false }); if !on { self.part = KEPT; } } } }
        let find = id("pack find", 0);
        if part == LIVE { let s = self.live.still; if ui.press_r(id("packs still", 0), &mut bar, if s { "Resume" } else { "Pause" }, if s { "play" } else { "pause" }, if s { How::Red } else { How::Plain }) { self.live.still = !s; } if ui.press_r(id("packs clear", 0), &mut bar, "Clear", "", How::Plain) { self.live.l.clear(); self.stamp = 0; } }
        else { let some = self.found[part].as_ref().is_some_and(|f| f.n > 0); if ui.press_r(id("packs pcap", 0), &mut bar, if self.saving { "Saving…" } else { "Save" }, "save", if some && !self.saving { How::Plain } else { How::Off }) { use crate::menu::{item, Act}; let w = self.want.json(&ui.typed(find).trim().to_lowercase(), 1); let q = |k: &str| json!({ k: w, "file": part == FILE }).to_string(); cx.menu(ui.mouse, vec![item("packets", "Packets as pcap, for any analyser", Act::Pack("pcap", q("pcap"))), item("log", "List as a table (CSV)", Act::Pack("csv", q("csv")))]); } }
        if let Some(s) = self.look.take() { let was = ui.typed(find); let was = was.trim(); ui.put(find, &if was.is_empty() { s } else { was.split(" or ").map(|w| format!("{} {s}", w.trim())).collect::<Vec<_>>().join(" or ") }); ui.again(0.008); }
        let q = bar.cut_right(32.0); if ui.spot_on(id("packs help", 0), r(q.x, q.mid() - 16.0, 32.0, 32.0), "What can be looked for", 8.0, if self.help { t.lit() } else { 0 }, t.raise, self.help).click { self.help = !self.help; } ui.sign("why", q.x + 8.0, q.mid() - 8.0, 16.0, t.soft); bar.cut_right(6.0); let w = bar.w.min(420.0); let q = ui.find_r(find, &mut bar, "chrome, port:443, size>1000, not dns", w);
        ui.rect(r(at.x + 1.0, p.y - 1.0, at.w - 2.0, 1.0), t.hair2, 0, 0.0);
        if self.help { const HELP: [(&str, &str); 8] = [("chrome", "an app, a server or a text inside"), ("app:chrome", "only the app"), ("server:example.com", "only the server or its address"), ("port:443", "a port on either side"), ("size>1000", "larger ones, also size<100"), ("tcp udp dns http tls ping", "the protocol"), ("in out readable encrypted", "the way, and what is inside"), ("not dns, a or b", "leave out, one or the other")]; let n = if p.w > 1100.0 { 4 } else { 2 }; let c = p.cut_top(8.0 + (8 / n) as f32 * 42.0); for (i, (a, b)) in HELP.iter().enumerate() { let e = r(c.x, c.y + 8.0 + (i / n) as f32 * 42.0, c.w, 38.0).col(i % n, n, 14.0); if ui.spot(id("packs example", i), r(e.x - 6.0, e.y, e.w, 38.0), a, 6.0, 0, t.raise).click { ui.put(find, ["chrome", "app:chrome", "server:example.com", "port:443", "size>1000", "dns", "encrypted", "not dns"][i]); } ui.text(r(e.x, e.y + 1.0, e.w, 18.0), a, 12.5, t.ink, N, AL); ui.word(r(e.x, e.y + 18.0, e.w, 18.0), b, 12.0, t.soft); } ui.line(p.x, p.y, p.w); }

        // Where the numbers come from.
        match part {
            LIVE => { self.live.ask(ui, cx, "packs", None, None); if !self.live.error.is_empty() { p.cut_top(8.0); let e = self.live.error.clone(); crate::wall::needs(ui, cx, &mut p, &e); } let stamp = id("", (self.live.l.back().map(|p| p.n), self.live.l.len(), format!("{:?}{q}", self.want))); if stamp != self.stamp || self.found[LIVE].is_none() { self.stamp = stamp; self.found[LIVE] = Some(Rc::new(self.live.found(&self.want, &tell::query(&q)))); } }
            _ if part == KEPT || self.file.is_some() => { let want = self.want.json(&q, SHOWN); let key = want.to_string(); if key != self.asked[part] { self.asked[part] = key.clone(); self.check[part] = None; cx.stale("packs", FINDS[part]); } let secs = if part == KEPT && self.state.on && self.want.span.is_none() { 4.0 } else { 60.0 }; let sent = &mut self.sent[part]; cx.every("packs", FINDS[part], secs, || { *sent = key; Job::Tool(json!({ "packets": { "find": want, "file": part == FILE } })) }); if self.state.on { ui.again(1.0); } }
            _ => {}
        }
        // Another time or choice: what stands there belongs to the one before, until the new one is read.
        let late = part != LIVE && self.found[part].is_some() && self.has[part] != self.asked[part]; if !late { self.since = None; } let since = *self.since.get_or_insert(cx.now); let late = late && { ui.again(0.1); cx.now - since > 0.2 };
        let f = self.found[part].clone().unwrap_or_default(); self.about(ui, cx, &mut p, part, &f, late);
        if part == KEPT && self.found[KEPT].is_none() && self.bad.is_empty() { return ui.loads(p, "Reading the packets"); }
        if part != LIVE && f.kept == 0 { return self.nothing(ui, cx, p, part); }
        self.time(ui, &mut p, part, &f); p.cut_top(8.0); p.cut_low(12.0);

        let low = self.on[part].clone(); let beside = p.w > 980.0; let left = p.cut_left((p.w * 0.2).clamp(247.0, 300.0)); p.cut_left(16.0);
        let pane = if beside { let c = p.cut_right((p.w * 0.42).clamp(350.0, 640.0)); p.cut_right(16.0); Some(c) } else if low.is_some() { let c = p.cut_low((p.h * 0.52).min(330.0)); Some(r(c.x, c.y + 10.0, c.w, c.h - 10.0)) } else { None };
        self.parts(ui, cx, left, &f); if late { let mut c = p; c.cut_top(38.0); ui.loads(c, "Reading the packets of this choice"); } self.list(ui, cx, p, part, &f, late, low.as_ref().map(|k| (k.n, k.local)), !q.is_empty());
        let Some(pane) = pane else { return }; let Some(k) = low else { return self.whole_view(ui, cx, pane, part, &f) };
        let gap = f.list.iter().rev().find(|p| p.ts < k.ts && (&p.ip, p.port, p.local) == (&k.ip, k.port, k.local)).map(|p| k.ts - p.ts);
        let (full, said) = if part == LIVE { let mut l: Vec<Said> = vec![]; for p in self.live.l.iter().filter(|p| (&p.ip, p.port, p.local) == (&k.ip, k.port, k.local)) { if let Some(s) = readable(&p.data) { match l.last_mut() { Some(x) if x.out == p.out => x.text += &s, _ => l.push(Said { out: p.out, text: s, ..Default::default() }) } } } (k.clone(), l) } else { (self.whole.clone().filter(|w| w.ts == k.ts).unwrap_or(k.clone()), self.said.clone().unwrap_or_default()) };
        let ladder: Vec<tell::Step> = if part == LIVE { self.live.l.iter().filter(|p| (&p.ip, p.port, p.local) == (&k.ip, k.port, k.local)).map(tell::step).collect() } else { self.steps.clone() };
        (self.view.wait, self.view.kept) = (part != LIVE && self.said.is_none(), part != LIVE); match open(ui, cx, "packs", pane, &f.names, &full, &mut self.view, Some((&said, &ladder)), gap) { Did::Save => { self.saving = true; cx.job("packs", "saved", Job::Tool(json!({ "packets": { "file": part == FILE, "talk": { "from": k.ts, "to": k.ts, "ip": k.ip, "port": k.port, "local": k.local } } }))); } Did::Shut => self.on[part] = None, Did::Follow => self.want.talk = Some((k.ip.clone(), k.port, k.local)), Did::No => {} }
    }
    /// How much there is, and how long it stays.
    fn about(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, part: usize, f: &Found, late: bool) {
        let t = ui.t; let mut c = p.cut_top(44.0);
        if part == KEPT {
            if f.n + f.kept > 0 && ui.press_r(id("packs forget", 0), &mut c, "Delete all", "", How::Plain) { cx.ask("packs", "record", Request::Record { on: None, minutes: None, clear: true }); self.found[KEPT] = None; self.on[KEPT] = None; self.check[KEPT] = None; self.asked[KEPT].clear(); cx.stale("packs", "find"); }
            if let Some(i) = ui.pick_r("packs minutes", &mut c, &keeps(), self.fewer.map_or(keep_at(self.state.minutes), |m| keep_at(m))) { let to = keep_of(i); if to < self.state.minutes && f.kept > 0 { self.fewer = Some(to); } else { self.fewer = None; self.keep(cx, to); } }
            if let Some(to) = self.fewer { if ui.press_r(id("packs less no", 0), &mut c, "Cancel", "", How::Plain) { self.fewer = None; } if ui.press_r(id("packs less", 0), &mut c, "Delete older ones", "", How::Red) { self.fewer = None; self.keep(cx, to); } return; } let w = wide("They stay for", 13.0, W); let k = c.cut_right(w + 6.0); ui.word(k, "They stay for", 13.0, t.soft);
        }
        if part == FILE { if let Some((_, _, other)) = &self.file { if ui.press_r(id("packs shut", 0), &mut c, "Close file", "", How::Plain) { cx.job("packs", "close", Job::Tool(json!({ "packets": { "close": true } }))); (self.file, self.found[FILE], self.on[FILE], self.check[FILE]) = Default::default(); return; } if *other > 0 { let s = format!("{} others are not IPv4 and are left out", count(*other)); let w = wide(&s, 13.0, W) + 8.0; let k = c.cut_right(w); ui.word(k, &s, 13.0, t.soft); } } }
        let bad = if part == KEPT && !self.state.error.is_empty() { self.state.error.clone() } else if part != LIVE { self.bad.clone() } else { String::new() };
        let mut say = if f.n > 0 { format!("{} packets, {}", count(f.n), bytes(f.bytes as f64)) } else { String::new() }; if part == LIVE && f.n > 0 { let n: u64 = f.bars.iter().rev().take(10).map(|b| b[0]).sum(); say += &format!(", {} in a second now", count(n / 5)); } if part == FILE { if let Some(x) = &self.file { say = format!("{}: {say}", x.0); } } if f.n as usize > f.list.len() { say += &format!(". The list shows the last {}", count(f.list.len() as u64)); }
        if f.since > 0.0 { say += &format!(". There is more: this is what came after {}. Draw over another part of the time to see it", second(f.since)); }
        if late { ui.waits(c.x + 9.0, c.mid(), 16.0); return ui.word(r(c.x + 26.0, c.y, c.w - 26.0, c.h), "Reading the packets of this choice", 13.0, t.soft); }
        ui.word(c, if bad.is_empty() { &say } else { &bad }, 13.0, if bad.is_empty() { t.soft } else { t.bad });
    }
    fn nothing(&mut self, ui: &mut Ui, cx: &mut Cx, mut p: R, part: usize) {
        let t = ui.t; if part == KEPT && self.state.on || part == FILE && (self.opening || self.file.is_some() && self.found[FILE].is_none() && self.bad.is_empty()) { ui.loads(p, if part == KEPT { "Waiting for the first packets" } else if self.file.is_none() { "Choose a file, then it is read" } else { "Reading the file" }); return; }
        let c = p.cut_top(230.0).centre(p.w.min(600.0), 200.0); ui.sign(if part == KEPT { "packets" } else { "folder" }, c.x + c.w / 2.0 - 16.0, c.y, 32.0, t.soft);
        let l = if part == KEPT { ["Keep packets writes them to this computer, so you can look at them later", "or save them as a pcap file. They hold what was sent without encryption,", "stay in the folder of PcPiper, and the old ones are deleted by themselves."] } else { ["Open what Wireshark, tcpdump or a router recorded: pcap and pcapng files.", "PcPiper sorts, searches and checks it like its own packets.", "The file itself is not changed, and nothing of it is sent anywhere."] };
        for (i, s) in l.into_iter().enumerate() { ui.text(r(c.x, c.y + 50.0 + i as f32 * 21.0, c.w, 21.0), s, 14.0, t.soft, W, AC); } if part == FILE { let w = Ui::press_width("Open a file", "folder"); if ui.press(id("packs open here", 0), r((c.x + (c.w - w) / 2.0).round(), c.y + 132.0, w, 36.0), "Open a file", "folder", How::Plain) { self.open_file(cx); } }
    }
    /// When: a part of it can be drawn with the pointer.
    fn time(&mut self, ui: &mut Ui, p: &mut R, part: usize, f: &Found) {
        let t = ui.t; let c = p.cut_top(if p.h > 620.0 { 60.0 } else { 44.0 }); p.cut_top(3.0); let (a, b) = self.want.span.filter(|_| part != LIVE).map_or((f.first, f.last), |s| (s.0.max(f.first), s.1.min(f.last))); let hit = ui.hit_as(id("packs time", part), c, if part == LIVE { 0 } else { 3 }); let top = f.bars.iter().map(|b| b[1]).max().unwrap_or(0).max(1) as f64; let stamp = id("", (f.bars.iter().map(|b| b[1]).collect::<Vec<_>>(), c.w as i32, c.h as i32, t.rx, t.grid));
        let pic = ui.kept(id("packs bars", part), stamp, |k| bars(&f.bars, top, (c.w, c.h), k, t.rx, t.grid)); ui.picture(c, pic, true, 0); let when = |x: f32| a + (b - a) * ((x - c.x) / c.w).clamp(0.0, 1.0) as f64;
        if part != LIVE {
            if hit.held { let (x, y) = (ui.from.0, ui.mouse.0); self.pull = Some((x.min(y).max(c.x), x.max(y).min(c.right()))); } else if let Some((x, y)) = self.pull.take() { if y - x > 5.0 { self.want.span = Some((when(x), when(y))); ui.again(0.008); } }
            if let Some((x, y)) = self.pull { ui.rect(r(x, c.y, y - x, c.h), thin(t.ink, 0.12), t.soft, 3.0); } if hit.twice { self.want.span = None; }
        }
        if hit.over { let i = ((ui.mouse.0 - c.x) / c.w * f.bars.len() as f32) as usize; let v = f.bars.get(i).copied().unwrap_or_default(); let mut l = vec![(second(when(ui.mouse.0)), 0, true), (format!("{} packets, {}", count(v[0]), bytes(v[1] as f64)), 0, false)]; if part != LIVE { l.push(("Draw over a part to look only at it".into(), 0, false)); } ui.tip(&l); }
        let h = p.cut_top(18.0); if f.last > 0.0 { ui.text(h, &second(a), 11.0, t.faint, N, AL); ui.num(h, &second(b), 11.0, t.faint); }
    }
    /// Who, with whom, how, and each conversation. What is chosen is red, and a press lets it go again.
    fn parts(&mut self, ui: &mut Ui, cx: &mut Cx, mut l: R, f: &Found) {
        let t = ui.t; let chosen = [!self.want.app.is_empty(), !self.want.ip.is_empty(), self.want.kind > 0, self.want.talk.is_some()]; let mut c = l.cut_top(34.0); let tabs = ["Apps", "Servers", "Kinds", "Talks"]; let (x, y) = (c.x, c.mid() - 17.0); if let Some(i) = ui.pick_l("packs side", &mut c, &tabs, self.side) { self.side = i; } l.cut_top(8.0);
        // A red dot on each list in which something is chosen.
        let mut at = x + 3.0; for (i, s) in tabs.iter().enumerate() { let w = (wide(s, 13.0, W) + 22.0).ceil(); if chosen[i] { ui.dot(at + w - 5.0, y + 7.0, 7.0, t.bad); } at += w + 1.0; }
        let side = self.side; let now = [&f.apps, &f.hosts, &f.kinds, &f.talks][side]; let list = if chosen[side] && !self.before[side].is_empty() { self.before[side].clone() } else { now.clone() }; let most = list.iter().map(|x| x.bytes).max().unwrap_or(1).max(1) as f64; let mut pick = None; let talk = self.want.talk.as_ref().map(|t| format!("{}|{}|{}", t.0, t.1, t.2)); if list.is_empty() { ui.none(l, "Nothing yet."); }
        ui.scroll(id("packs parts", side), l, list.len() as f32 * 44.0, |ui, q| for (i, x) in list.iter().enumerate() {
            let c = r(q.x, q.y + i as f32 * 44.0, q.w - 10.0, 42.0); if !ui.seen(c) { continue; } let on = match side { 0 => self.want.app == x.key && !x.key.is_empty(), 1 => self.want.ip == x.key, 2 => self.want.kind.to_string() == x.key, _ => talk.as_deref() == Some(&x.key) };
            let mut s = x.key.split('|'); let ip = s.next().unwrap_or("").to_string(); let port = s.next().unwrap_or("").to_string(); let own = s.next().unwrap_or("").to_string(); let server = |cx: &Cx| f.names.get(&ip).cloned().or_else(|| cx.name_of_ip(&ip)).unwrap_or(ip.clone());
            let name = match side { 1 => if x.name.is_empty() { server(cx) } else { x.name.clone() }, 3 => format!("{}:{port}", server(cx)), _ => if x.name.is_empty() { "Unknown".into() } else { x.name.clone() } };
            let hit = ui.spot_on(id("packs part", (side, &x.key)), c, &name, 7.0, if on { thin(t.bad, 0.24) } else { 0 }, if on { thin(t.bad, 0.34) } else { t.raise }, on); if on { ui.rect(c, 0, t.bad, 7.0); } let left = 38.0; let land = if x.more.len() == 2 { x.more.clone() } else { cx.shot.as_ref().and_then(|s| s.conns.iter().find(|c| c.remote == ip)).map_or(String::new(), |c| c.country.clone()) };
            match side { 0 => { let path = if x.more.is_empty() { cx.path_of(&x.key) } else { x.more.clone() }; cx.icon(ui, &path, c.x + 8.0, c.y + 17.0, 20.0); } 1 | 3 => ui.place(&land, c.x + 7.0, c.y + 17.0, 22.0), _ => { let i = x.key.parse::<usize>().unwrap_or(5); ui.sign(["packets", "lock", "lock", "browser", "find", "packets", "speed", "key", "file", "folder", "clock", "router", "screen"][i.min(12)], c.x + 10.0, c.y + 9.0, 16.0, t.soft); } }
            let end = if on { ui.sign("close", c.right() - 18.0, c.y + 12.0, 10.0, t.ink); 24.0 } else { 6.0 }; ui.word(r(c.x + left, c.y + 5.0, c.w - left - 66.0 - end, 24.0), &name, 13.5, t.ink); ui.num(r(c.right() - 68.0 - end, c.y + 5.0, 68.0, 24.0), &bytes(x.bytes as f64), 12.0, t.soft); ui.meter(r(c.x + left, c.y + 34.0, c.w - left - 6.0, 3.0), x.bytes as f64 / most, if on { t.bad } else { t.rx });
            if hit.over { let mut l = vec![(name.clone(), 0, false), (format!("{} packets, {}", count(x.n), bytes(x.bytes as f64)), 0, false)]; if side == 3 { l.push((format!("{}, own port {own}", x.name), 0, false)); } if (side == 1 || side == 3) && name != ip { l.push((ip.clone(), 0, true)); } if on { l.push(("Press to show all again".into(), 0, false)); } ui.tip(&l); }
            if hit.click { pick = Some(if on { String::new() } else { x.key.clone() }); } if hit.right { let m = match side { 0 => cx.app_items(&x.key, &x.name, &x.more), 1 | 3 => cx.path_like(&ip, &name), _ => vec![] }; cx.menu(ui.mouse, m); }
        });
        if let Some(k) = pick { self.before[side] = if k.is_empty() { vec![] } else { list }; match side { 0 => self.want.app = k, 1 => self.want.ip = k, 2 => self.want.kind = k.parse().unwrap_or(0), _ => { let mut s = k.split('|'); self.want.talk = (|| Some((s.next()?.to_string(), s.next()?.parse().ok()?, s.next()?.parse().ok()?)))(); } } }
    }
    /// The packets, and right above them in red what keeps others out.
    #[allow(clippy::too_many_arguments)]
    fn list(&mut self, ui: &mut Ui, cx: &mut Cx, mut p: R, part: usize, f: &Found, late: bool, on: Option<(u64, u16)>, looking: bool) {
        let t = ui.t; let mut c = p.cut_top(34.0); let seals = ["All", "Readable", "Encrypted"]; let now = match self.want.seal { tell::READABLE => 1, tell::SEALED => 2, _ => 0 }; if let Some(i) = ui.pick_l("packs seal", &mut c, &seals, now) { self.want.seal = [0, tell::READABLE, tell::SEALED][i]; } p.cut_top(4.0);
        let name = |cx: &Cx| self.before[0].iter().chain(&f.apps).find(|a| a.key == self.want.app).map(|a| a.name.clone()).or_else(|| cx.shot.as_ref().and_then(|s| s.procs.iter().find(|p| p.app == self.want.app)).map(|p| p.title.clone())).unwrap_or(self.want.app.clone());
        let mut l: Vec<(usize, String)> = vec![]; if !self.want.app.is_empty() { l.push((0, name(cx))); } if !self.want.ip.is_empty() { l.push((1, host(cx, &f.names, &self.want.ip).unwrap_or(self.want.ip.clone()))); } if self.want.kind > 0 { l.push((2, tell::KINDS[self.want.kind as usize - 1].into())); } if let Some(x) = &self.want.talk { l.push((3, format!("{}:{}", host(cx, &f.names, &x.0).unwrap_or(x.0.clone()), x.1))); } if self.want.seal > 0 { l.push((4, tell::SEALS[self.want.seal as usize - 1].into())); } if let Some((a, b)) = self.want.span { l.push((5, format!("{} to {}", second(a), second(b)))); } if looking { let s = ui.typed(id("pack find", 0)); l.push((6, format!("“{}”", s.trim()))); }
        if !l.is_empty() {
            // Beside the choice when they have room there, else in rows below it.
            let room = p.w - 8.0; let width = |s: &str| (wide(s, 13.0, W) + 40.0).min(room); let all = l.iter().map(|x| width(&x.1) + 6.0).sum::<f32>(); let mut x; let mut y; if all < c.w { x = c.x; y = c.y + 3.0; } else { x = p.x; y = p.y; p.cut_top(34.0); } let mut gone = None;
            for (k, s) in &l { let w = width(s); if x + w > p.right() && x > p.x { x = p.x; y += 34.0; p.cut_top(34.0); } let q = r(x, y, w, 28.0); let hit = ui.spot(id("packs chip", k), q, &format!("Show all again, not only {s}"), 14.0, 0xffc42b3a, 0xffd5394a); ui.text(r(q.x + 12.0, q.y, w - 34.0, q.h), s, 13.0, 0xffffffff, W, AL); ui.sign("close", q.right() - 20.0, q.y + 9.0, 10.0, 0xffffffff); if hit.click { gone = Some(*k); } x += w + 6.0; }
            match gone { Some(0) => { self.want.app.clear(); self.before[0].clear(); } Some(1) => { self.want.ip.clear(); self.before[1].clear(); } Some(2) => { self.want.kind = 0; self.before[2].clear(); } Some(3) => { self.want.talk = None; self.before[3].clear(); } Some(4) => self.want.seal = 0, Some(5) => self.want.span = None, Some(_) => ui.put(id("pack find", 0), ""), None => {} }
        }
        if late { return; }
        let h = p.cut_top(24.0); let k = cols(p.w, false); for (x, w, s) in [(8.0, 90.0, "Time"), (k.app + if k.way - k.app > 60.0 { 24.0 } else { 0.0 }, k.way - k.app, "App"), (k.with, 120.0, "With"), (k.says + 26.0, 120.0, "What it says")] { ui.word(r(h.x + x, h.y, w, h.h), s, 12.0, t.faint); } ui.text(r(h.x + k.size, h.y, 62.0, h.h), "Size", 12.0, t.faint, W, AR); ui.line(p.x, p.y, p.w - 4.0);
        if f.list.is_empty() { if self.found[part].is_none() || part == LIVE && l.is_empty() && self.live.error.is_empty() { ui.loads(p, if part == LIVE { "Listening. Packets appear here as they come" } else { "Reading the packets" }); } else { ui.none(p, if l.is_empty() { "Nothing goes over the line now. Packets appear here as they come." } else { "No packet fits this choice." }); } }
        let mut pick = None; ui.scroll(id("packs list", part), r(p.x - 4.0, p.y, p.w + 8.0, p.h), f.list.len() as f32 * ROW, |ui, q| for (i, k) in f.list.iter().rev().enumerate() { let c = r(q.x + 4.0, q.y + i as f32 * ROW, q.w - 16.0, ROW); if !ui.seen(c) { continue; } let hit = row(ui, cx, &f.names, c, k, false, on == Some((k.n, k.local))); if hit.click { pick = Some(k.clone()); } if hit.right { use crate::menu::{item, Act}; let name = host(cx, &f.names, &k.ip).unwrap_or(k.ip.clone()); let mut m = vec![]; if !k.title.is_empty() { m.push(item("find", format!("Only {}", k.title), Act::Pack("app", k.app.clone()))); } m.push(item("find", format!("Only {name}"), Act::Pack("ip", k.ip.clone()))); if !k.title.is_empty() { m.push(item("blocked", format!("Leave out {}", k.title), Act::Pack("look", format!("not app:\"{}\"", k.title.to_lowercase().replace('"', ""))))); } m.push(item("blocked", format!("Leave out {name}"), Act::Pack("look", format!("not ip:{}", k.ip)))); let mut l = cx.packet_items(k); if let Some(i) = l.first_mut() { i.apart = true; } m.extend(l); cx.menu(ui.mouse, m); } });
        // The arrows go through the list, also while a packet is open.
        if pick.is_none() { if let (Some(on), true) = (on, matches!(ui.keys.as_str(), "\u{f700}" | "\u{f701}")) { if let Some(i) = f.list.iter().position(|k| (k.n, k.local) == on) { let to = if ui.keys == "\u{f700}" { i + 1 } else { i.wrapping_sub(1) }; pick = f.list.get(to).cloned(); if pick.is_some() { let y = (f.list.len() - 1 - to) as f32 * ROW; ui.scroll_to(id("packs list", part), y - p.h / 2.0); } } } }
        if let Some(k) = pick { self.view.mark = None; if on == Some((k.n, k.local)) { self.on[part] = None; } else { self.whole = None; self.said = None; if part != LIVE { cx.job("packs", "whole", Job::Tool(json!({ "packets": { "file": part == FILE, "whole": { "from": k.ts - 0.0005, "to": k.ts + 0.0005, "ip": k.ip, "port": k.port, "local": k.local, "most": 1 } } }))); } self.on[part] = Some(k); } }
    }
    /// All of them together, for as long as none is open: how much could be read by others, and what went wrong.
    fn whole_view(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, part: usize, f: &Found) {
        let t = ui.t; ui.rect(c, t.inner(), t.hair2, 9.0); let mut p = c.inset(16.0, 12.0);
        if part != LIVE { let mut h = p.cut_top(34.0); if let Some(i) = ui.pick_l("packs deep", &mut h, &["Overview", "Files", "Answer times"], self.tab) { self.tab = i; self.seen = None; } p.cut_top(8.0); if self.tab > 0 { return self.dig(ui, cx, p, part, f); } }
        ui.text(p.cut_top(24.0), "All of them together", 15.0, t.ink, B, AL); ui.word(p.cut_top(22.0), "Press a packet to take it apart here.", 13.0, t.soft); p.cut_top(8.0);
        let ink = [t.faint, t.fresh, if t.dark { 0xff4cc38a } else { 0xff1c8a56 }, t.soft]; let all = f.seals.iter().map(|s| s[1]).sum::<u64>().max(1) as f32; let b = p.cut_top(10.0); let mut x = b.x; ui.rect(b, t.grid, 0, 3.0); for i in [2, 1, 3, 0] { let w = b.w * f.seals[i][1] as f32 / all; if w > 1.0 { ui.rect(r(x, b.y, (w - 1.5).max(1.0), b.h), ink[i], 0, 2.0); } x += w; } p.cut_top(8.0);
        for i in [2usize, 1, 3, 0] { if f.seals[i][0] == 0 { continue; } let q = p.cut_top(27.0); let key = i as u8 + 1; let on = self.want.seal == key; let hit = ui.spot_on(id("packs share", i), r(q.x - 6.0, q.y, q.w + 12.0, q.h), tell::SEALS[i], 6.0, if on { thin(t.bad, 0.24) } else { 0 }, t.raise, on); ui.dot(q.x + 4.0, q.mid(), 8.0, ink[i]); ui.word(r(q.x + 18.0, q.y, 160.0, q.h), tell::SEALS[i], 13.0, t.body); ui.num(q, &format!("{} · {}", count(f.seals[i][0]), bytes(f.seals[i][1] as f64)), 12.5, t.soft); if hit.click { self.want.seal = if on { 0 } else { key }; } }
        p.cut_top(6.0); let q = p.cut_top(42.0); for (i, (n, v)) in [("Received", bytes(f.ways[0] as f64)), ("Sent", bytes(f.ways[1] as f64)), ("Average size", bytes(f.bytes as f64 / f.n.max(1) as f64))].into_iter().enumerate() { let q = q.col(i, 3, 10.0); ui.word(r(q.x, q.y, q.w, 18.0), n, 12.0, t.soft); ui.text(r(q.x, q.y + 18.0, q.w, 20.0), &v, 14.0, [t.rx, t.tx, t.ink][i], N, AL); }
        p.cut_top(8.0); ui.line(p.x, p.y, p.w); let mut h = p.cut_top(46.0);
        if part != LIVE { if ui.press_r(id("packs check", 0), &mut h, if self.checking { "Checking…" } else { "Check" }, "find", if self.checking { How::Off } else { How::Plain }) { self.checking = true; self.seen = None; let w = self.want.json(&ui.typed(id("pack find", 0)).trim().to_lowercase(), 1); cx.job("packs", if part == KEPT { "check" } else { "check file" }, Job::Tool(json!({ "packets": { "check": w, "file": part == FILE } }))); } } ui.text(h, "What went wrong", 14.0, t.ink, B, AL);
        let Some(l) = self.check[part].clone() else { if self.checking { ui.loads(p, "Looking through the packets"); } else { ui.para(r(p.x, p.y, p.w, 0.0), if part == LIVE { "Keep packets for a while, then PcPiper can look for what was lost, broken off, slow, or sent so that others can read it." } else { "Looks for what was lost, broken off, slow or not answered, and for what others could read." }, 13.0, t.soft); } return };
        let l = match l { Ok(l) => l, Err(e) => { ui.para(r(p.x, p.y, p.w, 0.0), &e, 13.0, t.bad); return; } }; if l.is_empty() { ui.sign("check", p.x, p.y + 3.0, 15.0, ink[2]); ui.word(r(p.x + 24.0, p.y, p.w - 24.0, 22.0), "Nothing. These packets look well.", 13.5, t.ink); return; }
        let mut follow = None; ui.flow(id("packs troubles", part), r(p.x - 6.0, p.y, p.w + 14.0, p.h), |ui, q| { let q = r(q.x + 6.0, q.y, p.w - 4.0, 0.0); let mut y = q.y; for (i, x) in l.iter().enumerate() {
            let c = r(q.x - 6.0, y, q.w + 8.0, 32.0); let on = self.seen == Some(i); if ui.spot_on(id("packs trouble", i), c, &x.what, 6.0, if on { t.lit() } else { 0 }, t.raise, on).click { self.seen = if on { None } else { Some(i) }; } ui.dot(q.x + 4.0, c.mid(), 8.0, [t.soft, t.fresh, t.bad][x.grade.min(2) as usize]); ui.word(r(q.x + 18.0, c.y, q.w - 90.0, c.h), &x.what, 13.5, t.ink); ui.num(r(q.right() - 80.0, c.y, 76.0, c.h), &count(x.n), 13.0, t.soft); y += 34.0;
            if on { let h = ui.para(r(q.x + 18.0, y, q.w - 24.0, 0.0), &x.about, 12.5, t.soft); y += h + 6.0; for (j, s) in x.at.iter().enumerate() { let c = r(q.x + 12.0, y, q.w - 14.0, 26.0); if ui.spot(id("packs spot", (i, j)), c, "Show this conversation", 5.0, 0, t.raise).click { follow = Some((s.ip.clone(), s.port, s.local)); } let name = host(cx, &f.names, &s.ip).unwrap_or(s.ip.clone()); ui.text(r(c.x + 6.0, c.y, 66.0, c.h), &second(s.ts), 12.0, t.faint, N, AL); ui.word(r(c.x + 76.0, c.y, c.w * 0.5 - 40.0, c.h), &format!("{} · {name}", if s.app.is_empty() { "Unknown" } else { &s.app }), 12.5, t.body); ui.text(r(c.x + c.w * 0.5 + 42.0, c.y, c.w * 0.5 - 48.0, c.h), &s.say, 12.5, t.soft, W, AR); y += 26.0; } y += 8.0; }
        } y - q.y }); if follow.is_some() { self.want.talk = follow; }
    }
}
impl Packets {
    /// Files that went over the line, or how long each answer took: read when somebody looks, and again for another choice.
    fn dig(&mut self, ui: &mut Ui, cx: &mut Cx, mut p: R, part: usize, f: &Found) {
        let t = ui.t; let (d, side) = (self.tab - 1, usize::from(part == FILE)); let key = format!("{}{}", self.asked[part], self.file.as_ref().map_or("", |f| &f.0)); let what = DIGS[d][side]; let w = self.want.json(&ui.typed(id("pack find", 0)).trim().to_lowercase(), 1);
        let g = &mut self.digs[d][side]; let fresh = g.got.as_ref().is_some_and(|g| g.0 == key); if !fresh && g.out.is_none() { g.out = Some(key); cx.job("packs", what, Job::Tool(json!({ "packets": { (["files", "waits"][d]): w.clone(), "file": part == FILE } }))); }
        let Some(got) = g.got.clone().filter(|_| fresh).map(|g| g.1) else { return ui.loads(p, if d == 0 { "Looking for files" } else { "Measuring the answers" }) }; let mut follow = None;
        let mut h = p.cut_top(34.0); if ui.press_r(id("packs again", d), &mut h, "Look again", "", How::Plain) { self.digs[d][side].got = None; }
        match &*got {
            Dug::Bad(e) => { ui.para(r(p.x, p.y, p.w, 0.0), e, 13.0, t.bad); }
            Dug::Files(l) => {
                ui.text(h, &if l.list.len() == 1 { "1 file".to_string() } else { format!("{} files", count(l.list.len() as u64)) }, 14.0, t.ink, B, AL); let y = ui.para(r(p.x, p.y, p.w, 0.0), if l.list.is_empty() { "No page, picture or download went over the line without encryption. That is how it should be." } else { "Pages, pictures and downloads that came without encryption. Press one to see its conversation, or save it." }, 12.5, t.soft); p.cut_top(y + 8.0); if l.more { let y = ui.para(r(p.x, p.y, p.w, 0.0), "There is more. Draw over a part of the time to look there.", 12.5, t.fresh); p.cut_top(y + 6.0); }
                ui.scroll(id("packs files", side), r(p.x - 6.0, p.y, p.w + 14.0, p.h), l.list.len() as f32 * 50.0, |ui, q| for (i, x) in l.list.iter().enumerate() {
                    let c = r(q.x, q.y + i as f32 * 50.0, q.w - 10.0, 48.0); if !ui.seen(c) { continue; } let hit = ui.spot(id("packs file", &x.key), c, &x.name, 7.0, 0, t.raise); let path = cx.path_of(&x.app); cx.icon(ui, &path, c.x + 8.0, c.mid(), 20.0);
                    let b = r(c.right() - 40.0, c.mid() - 16.0, 32.0, 32.0); if ui.spot(id("packs take", &x.key), b, "Save this file", 7.0, 0, t.chosen).click { self.saving = true; cx.job("packs", "saved", Job::Tool(json!({ "packets": { "take": w.clone(), "key": x.key, "file": part == FILE } }))); } else if hit.click { follow = Some((x.ip.clone(), x.port, x.local)); } ui.sign("save", b.x + 8.0, b.y + 8.0, 16.0, t.soft);
                    ui.word(r(c.x + 38.0, c.y + 5.0, c.w - 160.0, 20.0), &x.name, 13.5, t.ink); ui.word(r(c.x + 38.0, c.y + 25.0, c.w - 90.0, 18.0), &format!("{}{}", x.host, if x.whole { "" } else { ", a part is missing" }), 12.0, if x.whole { t.soft } else { t.fresh }); ui.num(r(c.right() - 122.0, c.y + 5.0, 74.0, 20.0), &bytes(x.size as f64), 12.0, t.soft);
                    if hit.over { ui.tip(&[(x.name.clone(), 0, false), (format!("{}, {}", if x.kind.is_empty() { "Unknown kind" } else { &x.kind }, second(x.ts)), 0, true), (if x.title.is_empty() { "Unknown".into() } else { x.title.clone() }, 0, false)]); }
                });
            }
            Dug::Waits(l) => {
                ui.text(h, "How fast others answer", 14.0, t.ink, B, AL); if l.is_empty() { ui.para(r(p.x, p.y, p.w, 0.0), "No connection was opened in this part of the time, so there is nothing to measure.", 13.0, t.soft); return; }
                ui.flow(id("packs waits", side), r(p.x - 6.0, p.y, p.w + 14.0, p.h), |ui, q| { let q = r(q.x + 6.0, q.y, p.w - 4.0, 0.0); let mut y = q.y + 4.0; for (i, x) in l.iter().enumerate() {
                    let on = self.seen == Some(i); let c = r(q.x - 6.0, y, q.w + 8.0, 104.0); let hit = ui.spot_on(id("packs wait", i), c, &x.what, 8.0, if on { t.lit() } else { 0 }, t.raise, on); if hit.click { self.seen = if on { None } else { Some(i) }; }
                    let ink = |v: f64| if v <= 100.0 { t.ink } else if v <= 300.0 { t.fresh } else { t.bad }; ui.text(r(q.x + 4.0, c.y + 6.0, q.w - 150.0, 20.0), &x.what, 13.5, t.ink, B, AL); ui.word(r(q.x + 4.0, c.y + 25.0, q.w - 150.0, 18.0), &x.about, 12.0, t.soft); ui.text(r(q.right() - 146.0, c.y + 5.0, 140.0, 22.0), &ms(x.middle), 16.0, ink(x.middle), N, AR); ui.text(r(q.right() - 146.0, c.y + 26.0, 140.0, 18.0), &format!("half of {} are faster", count(x.n)), 11.5, t.faint, W, AR);
                    let g = r(q.x + 4.0, c.y + 50.0, q.w - 10.0, 26.0); let top = x.steps.iter().max().copied().unwrap_or(1).max(1) as f32; for (j, n) in x.steps.iter().enumerate() { let b = g.col(j, 6, 4.0); let v = if *n > 0 { ((*n as f32 / top).sqrt() * b.h).max(2.0) } else { 1.0 }; ui.rect(r(b.x, b.low() - v, b.w, v), if *n == 0 { t.grid } else if j < 3 { t.rx } else if j == 3 { t.fresh } else { t.bad }, 0, if v > 4.0 { 2.0 } else { 0.0 }); ui.text(r(b.x - 4.0, b.low() + 3.0, b.w + 8.0, 16.0), ["10 ms", "30", "100", "300", "1 s", "more"][j], 11.0, t.faint, N, AC); } y += 108.0;
                    if on { ui.word(r(q.x + 6.0, y, q.w - 10.0, 22.0), &format!("One in twenty takes longer than {}. The slowest:", ms(x.slow)), 12.5, t.soft); y += 24.0; for (j, s) in x.at.iter().enumerate() { let c = r(q.x, y, q.w - 2.0, 26.0); if ui.spot(id("packs late", (i, j)), c, "Show this conversation", 5.0, 0, t.raise).click { follow = Some((s.ip.clone(), s.port, s.local)); } let name = if s.say.is_empty() { host(cx, &f.names, &s.ip).unwrap_or(s.ip.clone()) } else { s.say.clone() }; ui.text(r(c.x + 6.0, c.y, 66.0, c.h), &second(s.ts), 12.0, t.faint, N, AL); ui.word(r(c.x + 76.0, c.y, c.w - 154.0, c.h), &format!("{} · {name}", if s.title.is_empty() { "Unknown" } else { &s.title }), 12.5, t.body); ui.num(r(c.right() - 76.0, c.y, 70.0, c.h), &ms(s.ms), 12.0, ink(s.ms)); y += 26.0; } y += 8.0; }
                } y - q.y });
            }
        }
        if follow.is_some() { self.want.talk = follow; self.tab = 0; }
    }
}
fn bars(l: &[[u64; 2]], top: f64, size: (f32, f32), k: f32, c: u32, grid: u32) -> Image {
    let (w, h) = (((size.0 * k) as u32).max(1), ((size.1 * k) as u32).max(1)); let mut m = Pixmap::new(w, h).unwrap(); chart::flat(&mut m, 0.0, h as f32 - 1.0, w as f32, 1.0, grid & 0xff_ffff, 255); if l.is_empty() { return chart::image(&m); }
    // The root of it, so a few small packets are seen beside a large download.
    let each = w as f32 / l.len() as f32; for (i, b) in l.iter().enumerate() { if b[1] > 0 { let q = ((b[1] as f64 / top).sqrt() as f32 * (h as f32 - 3.0)).round().max(2.0); chart::flat(&mut m, (i as f32 * each).round(), h as f32 - 1.0 - q, (each * 0.7).round().max(1.0), q, c & 0xff_ffff, 255); } } chart::image(&m)
}
impl Cx {
    /// The name an address was asked for, as far as it is open now.
    pub fn name_of_ip(&self, ip: &str) -> Option<String> { self.shot.as_ref()?.conns.iter().find(|c| c.remote == ip).and_then(|c| c.host.clone()).filter(|h| h != ip) }
    fn path_like(&self, ip: &str, name: &str) -> Vec<crate::menu::Item> { use crate::menu::{item, Act}; let mut l = vec![item("copy", "Copy address", Act::Copy(ip.into()))]; if name != ip { l.push(item("copy", "Copy server", Act::Copy(name.into()))); } l }
    fn packet_items(&self, k: &Packet) -> Vec<crate::menu::Item> {
        use crate::menu::{item, Act}; let path = self.path_of(&k.app); let talk = Talk { app: k.app.clone(), title: k.title.clone(), path: path.clone(), remote: self.name_of_ip(&k.ip).unwrap_or(k.ip.clone()), ip: k.ip.clone(), country: self.shot.as_ref().and_then(|s| s.conns.iter().find(|c| c.remote == k.ip)).map_or(String::new(), |c| c.country.clone()), port: k.port, udp: k.udp, ..Default::default() };
        let mut l = vec![item("copy", "Copy its content as text", Act::Copy(String::from_utf8_lossy(&k.data).into_owned())), item("copy", "Copy its bytes", Act::Copy(k.data.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")))]; let mut m = self.talk_items(&talk); if let Some(i) = m.first_mut() { i.apart = true; } l.extend(m); l
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorts_what_is_in_the_memory() {
        let p = |n: u64, app: &str, ip: &str, port: u16, data: &[u8]| Packet { n, ts: 100.0 + n as f64, app: app.into(), title: app.into(), ip: ip.into(), port, local: 5000 + n as u16 % 2, size: 100, data: data.to_vec(), ..Default::default() }; let mut l = Packs::default();
        l.got(Answer::Reply(Reply::Packets(whoisthere_model::Packets { on: true, error: String::new(), list: vec![Packet { says: "Says hello to b.example, encrypted from here on".into(), ..p(1, "a", "1.1.1.1", 443, &[22, 3, 1, 0, 9, 1]) }, p(2, "b", "2.2.2.2", 80, b"GET / HTTP/1.1"), p(3, "a", "1.1.1.1", 443, b"")] })));
        let of = |w: Want, q: &str| l.found(&w, &tell::query(q)); let f = of(Want::default(), ""); assert_eq!((f.n, f.apps.len(), f.apps[0].name.as_str(), f.hosts[0].name.as_str(), f.kinds.len(), f.talks.len(), f.bars.iter().map(|b| b[0]).sum::<u64>()), (3, 2, "a", "b.example", 2, 2, 3)); assert_eq!(f.seals.map(|s| s[0]), [1, 1, 1, 0]);
        assert_eq!([of(Want { app: "a".into(), ..Default::default() }, "").n, of(Want { seal: 2, ..Default::default() }, "").n, of(Want::default(), "b.example").n, of(Want::default(), "GET").n, of(Want::default(), "get").n, of(Want { talk: Some(("1.1.1.1".into(), 443, 5001)), ..Default::default() }, "").n, of(Want { kind: 3, ..Default::default() }, "not port:80").n], [2, 1, 2, 1, 1, 2, 0]);
    }
}
