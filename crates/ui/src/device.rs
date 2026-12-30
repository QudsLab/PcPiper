// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! One device of the own network, and when each was there.
use crate::{kit::*, scene::*, shell::{Answer, Cx, Job}, text::*};
use serde_json::json;
use whoisthere_model::*;

/// The kinds a device can have: how it is kept, its name and its drawing.
pub const KINDS: [(&str, &str, &str); 11] = [("router", "Router", "router"), ("phone", "Phone", "phone"), ("computer", "Computer", "computer"), ("tv", "TV", "screen"), ("printer", "Printer", "printer"), ("storage", "Storage", "drive"), ("camera", "Camera", "camera"), ("speaker", "Speaker", "speaker"), ("game", "Console", "game"), ("home", "Smart home", "bulb"), ("other", "Other", "devices")];
fn kind(d: &Device) -> (&'static str, &'static str, &'static str) { KINDS.into_iter().find(|k| k.0 == d.kind).unwrap_or(("", "Unknown kind", "devices")) }
pub fn sign_of(d: &Device) -> &'static str { kind(d).2 }
pub fn name(d: &Device) -> String { [&d.own, &d.told.name, &d.name, if d.kind == "router" { &d.own } else { &d.told.model }].into_iter().find(|n| !n.is_empty()).cloned().unwrap_or_else(|| match kind(d).0 { "" | "other" => "Without a name".into(), _ => kind(d).1.into() }) }
/// An address that a phone makes up itself has one of these letters in the second place.
pub fn random(mac: &str) -> bool { mac.as_bytes().get(1).is_some_and(|b| b"26AEae".contains(b)) }
/// How long within a time, in seconds.
fn within(l: &[[i64; 2]], from: i64, to: i64) -> i64 { l.iter().map(|s| (s[1].min(to) - s[0].max(from)).max(0)).sum() }
/// The times of one device, joined where only its address changed.
pub fn times(s: &Stays, mac: &str) -> Vec<[i64; 2]> { let mut o: Vec<[i64; 2]> = vec![]; for x in s.all.iter().filter(|x| x.mac == mac) { match o.last_mut() { Some(l) if x.from - l[1] <= 900 => l[1] = l[1].max(x.to), _ => o.push([x.from, x.to]) } } o }
/// A line of time: bright where the device was there, quiet where it was away, and nothing where nobody looked.
pub fn strip(ui: &mut Ui, at: R, from: i64, to: i64, watched: &[[i64; 2]], there: &[[i64; 2]]) {
    let t = ui.t; let long = (to - from).max(1) as f32; let x = |v: i64| at.x + at.w * ((v - from) as f32 / long).clamp(0.0, 1.0); ui.rect(r(at.x, at.mid() - 0.5, at.w, 1.0), t.hair, 0, 0.0);
    for (l, c) in [(watched, thin(t.ink, 0.13)), (there, t.rx)] {
        let mut one: Option<(f32, f32)> = None; let mut out = vec![]; for s in l.iter().filter(|s| s[1] >= from && s[0] <= to) { let (a, b) = (x(s[0]), x(s[1]).max(x(s[0]) + 2.0)); match &mut one { Some(o) if a <= o.1 + 1.0 => o.1 = o.1.max(b), _ => { out.extend(one.take()); one = Some((a, b)); } } } out.extend(one);
        for (a, b) in out { ui.rect(r(a, at.y, (b.min(at.right()) - a).max(1.0), at.h), c, 0, (at.h / 2.0).min(3.0)); }
    }
}
fn midnight(now: f64) -> i64 { let n = now as i64 + zone(); n - n.rem_euclid(86400) - zone() }
fn date(ts: i64) -> String { day(ts as f64).split(',').next().unwrap_or("").into() }
/// What stands behind an open port, for a person.
fn door(p: u16) -> (&'static str, bool) { match p { 21 => ("Files, FTP", false), 22 => ("Remote control, SSH", false), 23 => ("Remote control without encryption", false), 53 => ("Names of websites", false), 80 | 8000 | 8008 | 8080 => ("Web page", true), 443 | 8443 => ("Web page, encrypted", true), 139 | 445 => ("Shared folders", false), 515 | 631 | 9100 => ("Printing", false), 554 => ("Video", false), 1883 => ("Smart home messages", false), 3389 => ("Remote desktop", false), 5000 | 7000 => ("Web page or streaming", true), 5900 => ("Screen sharing", false), 8123 => ("Home Assistant", true), 32400 => ("Plex", true), 62078 => ("iPhone or iPad", false), _ => ("Something", false) } }

/// What is known about one device, over the page.
pub struct Sheet { mac: String, stays: Option<Stays>, talks: Option<Vec<Talk>>, begun: bool, /** How tall it is with everything in it. */ high: f32 }
impl Sheet {
    pub fn new(mac: &str) -> Sheet { Sheet { mac: mac.into(), stays: None, talks: None, begun: false, high: 640.0 } }
    pub fn got(&mut self, what: &str, a: Answer) { match (what, a) { ("one stays", Answer::Reply(Reply::Stays(s))) => self.stays = Some(s), ("one talks", Answer::Reply(Reply::Talks(l))) => self.talks = Some(l), _ => {} } }
    /// True: it is closed.
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, d: &Device) -> bool {
        const LONG: i64 = 30 * 86400; let t = ui.t; let field = id("device name", 0); if !self.begun { self.begun = true; ui.put(field, &d.own); cx.stale("wall", "one stays"); cx.stale("wall", "one talks"); }
        let (m, ip) = (self.mac.clone(), d.ip.clone()); cx.every("wall", "one stays", 20.0, || Job::Ask(Request::Stays { secs: LONG, mac: Some(m) })); cx.every("wall", "one talks", 10.0, || Job::Ask(Request::With { ip, secs: LONG }));
        let (c, mut shut) = crate::vpn::Vpn::over(ui, 1120f32.min(ui.size.0 - 40.0), self.high.min(ui.size.1 - 28.0)); let mut p = c.inset(24.0, 20.0); let mut head = p.cut_top(58.0); let x = head.cut_right(36.0); shut |= ui.spot(id("device close", 0), r(x.x + 2.0, x.y, 34.0, 34.0), "Close", 8.0, 0, t.raise).click; ui.sign("close", x.x + 11.0, x.y + 9.0, 16.0, t.soft);
        ui.rect(r(head.x, head.y, 46.0, 46.0), t.raise, 0, 11.0); ui.sign(sign_of(d), head.x + 11.0, head.y + 11.0, 24.0, t.ink); head.cut_left(60.0); let here = cx.now - (d.last as f64) < 600.0; ui.text(r(head.x, head.y - 1.0, head.w, 26.0), &name(d), 19.0, t.ink, B, AL);
        ui.dot(head.x + 4.0, head.y + 36.0, 7.0, if here { t.good } else { t.faint }); let made = [&d.told.maker, &d.told.model].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" "); ui.word(r(head.x + 14.0, head.y + 26.0, head.w - 14.0, 20.0), &format!("{}{}{}", if here { "In your network now".into() } else { format!("Last seen {}", ago(d.last as f64, cx.now)) }, if made.is_empty() { "" } else { ", " }, made), 13.0, t.soft);
        let none = Stays::default(); let s = self.stays.as_ref().unwrap_or(&none); let mine = times(s, &self.mac); let now = cx.now as i64; let today = midnight(cx.now); let (rx, tx) = self.talks.iter().flatten().fold((0.0, 0.0), |a, x| (a.0 + x.rx, a.1 + x.tx)); let body = r(p.x - 4.0, p.y, p.w + 18.0, p.h + 8.0); let long = p.w; let mut asks = false; let mut high = 0.0; // Side by side where there is room, so nothing has to be scrolled.
        let two = long >= 820.0; let (most, visits) = if two && ui.size.1 < 1000.0 { (5, 4) } else { (12, 8) };
        ui.flow(id("device body", &self.mac), body, |ui, q| {
            let top = q.y; let mut q = r(q.x + 4.0, q.y, long, 1e6);
            let c = q.cut_top(54.0); let mut x = c.x; for (n, v, ink) in [("First seen", date(d.first), 0), ("Here today", lasting(within(&mine, today, now) as f64), 0), ("Last 7 days", lasting(within(&mine, now - 7 * 86400, now) as f64), 0), ("From it to this PC", bytes(rx), t.rx), ("From this PC to it", bytes(tx), t.tx)] { x += ui.figure(x, c.y, n, &v, ink) + 34.0; }
            let gap = 40.0; let half = if two { (long - gap) / 2.0 } else { long }; let mut a = r(q.x, q.y, half, 1e6); let mut b = r(q.x + half + gap, q.y, half, 1e6);
            // ----- when it was there, a line for each day
            let mut q = a; ui.title(q.cut_top(30.0), "Last 7 days", ""); let left = 62.0; if self.stays.is_none() { ui.loads(q.cut_top(150.0), "Reading its history"); } else {
                for i in 0..7 { let from = today - i * 86400; let c = q.cut_top(21.0); ui.word(r(c.x, c.y, left, c.h), &if i == 0 { "Today".into() } else { date(from) }, 12.0, t.soft); let b = r(c.x + left, c.y + 5.0, c.w - left - 74.0, 11.0); strip(ui, b, from, from + 86400, &s.watched, &mine); let n = within(&mine, from, from + 86400); ui.text(r(c.right() - 68.0, c.y, 68.0, c.h), &if n > 86000 { "All day".into() } else { lasting(n as f64) }, 12.0, if n > 0 { t.ink } else { t.faint }, N, AR);
                    let over = ui.hit_as(id("device day", i), r(b.x, c.y, b.w, c.h), 0); if over.over { let at = from + ((ui.mouse.0 - b.x) / b.w * 86400.0) as i64; let say = if at > now { "Not yet" } else if mine.iter().any(|m| m[0] <= at && at <= m[1]) { "It was there" } else if s.watched.iter().any(|m| m[0] <= at && at <= m[1]) { "It was away" } else { "PcPiper did not run" }; ui.tip(&[(minute(at as f64), 0, true), (say.into(), 0, false)]); } }
                let c = q.cut_top(24.0); let w = c.w - left - 74.0; for h in [0, 6, 12, 18, 24] { let x = c.x + left + w * h as f32 / 24.0; ui.text(r(x - 20.0, c.y, 40.0, 16.0), &format!("{h:02}"), 11.0, t.faint, N, AC); }
                if mine.is_empty() { let h = ui.para(q, "Its history begins now. PcPiper writes down when a device comes and goes, as long as PcPiper runs.", 13.0, t.soft); q.cut_top(h + 8.0); }
            } q.cut_top(8.0); if two { a = q; q = b; }
            // ----- what it is
            let c = q.cut_top(56.0); ui.word(r(c.x, c.y, 200.0, 18.0), "Your name for it", 13.0, t.soft); let typed = ui.field(field, r(c.x, c.y + 20.0, 250.0, 34.0), &name(&Device { own: String::new(), ..d.clone() }), false); let changed = typed.trim() != d.own; if changed && (ui.press(id("device save", 0), r(c.x + 260.0, c.y + 21.0, 64.0, 32.0), "Save", "", How::Main) || ui.enter) { cx.ask("wall", "Its name is kept.", Request::NameDevice { mac: d.mac.clone(), name: Some(typed.trim().into()), kind: None }); }
            let c = q.cut_top(26.0); ui.word(c, if d.sure || d.kind.is_empty() { "What it is" } else { "What it is, as far as PcPiper can tell" }, 13.0, t.soft);
            let n = if half > 640.0 { 6 } else { 4 }; let rows = KINDS.len().div_ceil(n); let box_ = q.cut_top(rows as f32 * 40.0 + 6.0); for (i, k) in KINDS.iter().enumerate() { let b = r(box_.x, box_.y + (i / n) as f32 * 40.0, box_.w, 34.0).col(i % n, n, 6.0); let on = d.kind == k.0; if ui.spot_on(id("device kind", i), b, k.1, 8.0, if on { t.lit() } else { t.inner() }, t.raise, on).click { cx.ask("wall", "", Request::NameDevice { mac: d.mac.clone(), name: None, kind: Some(if on && d.sure { "" } else { k.0 }.into()) }); } ui.sign(k.2, b.x + 9.0, b.mid() - 8.0, 16.0, t.ink); ui.word(r(b.x + 32.0, b.y, b.w - 34.0, b.h), k.1, 12.0, t.ink); }
            q.cut_top(6.0); let mut old: Vec<&str> = s.all.iter().filter(|x| x.mac == d.mac && x.ip != d.ip).map(|x| x.ip.as_str()).collect(); old.sort_unstable(); old.dedup(); let mut facts = vec![("Address", d.ip.clone(), true), ("Hardware address", d.mac.clone(), true), ("That address is", if random(&d.mac) { "Made up by the device, to be private" } else { "Built into its network chip" }.into(), false)];
            for (n, v) in [("Says it is called", &d.told.name), ("Known to the router as", &d.name), ("Maker", &d.told.maker), ("Model", &d.told.model), ("About", &d.told.about)] { if !v.is_empty() { facts.push((n, v.clone(), false)); } } if !old.is_empty() { facts.push(("Other addresses it had", old.join(", "), false)); }
            for two in facts.chunks(2) { let c = q.cut_top(44.0); for (i, (n, v, copy)) in two.iter().enumerate() { let c = c.col(i, 2, 14.0); ui.word(r(c.x, c.y, c.w, 18.0), n, 12.0, t.soft); ui.word(r(c.x, c.y + 18.0, c.w - if *copy { 30.0 } else { 0.0 }, 20.0), v, 13.0, t.ink); if *copy { let b = r(c.x + wide_of(v) + 8.0, c.y + 16.0, 24.0, 24.0); if ui.spot(id("device copy", n), b, "Copy", 6.0, 0, t.raise).click { cx.job("", "", Job::Copy(v.clone())); cx.say("Copied."); } ui.sign("copy", b.x + 5.0, b.y + 5.0, 14.0, t.soft); } } }
            // ----- what it offers
            q.cut_top(6.0); let mut c = q.cut_top(40.0); let busy = cx.runs("wall", "looked at"); if ui.press_r(id("device look", 0), &mut c, if busy { "Asking…" } else if d.told.at > 0 { "Ask again" } else { "Ask this device" }, "", if busy { How::Off } else { How::Plain }) { asks = true; } ui.title(c, "What it offers", ""); 
            if d.told.at == 0 { ui.word(q.cut_top(26.0), "See whether it shares folders, prints or has a web page of its own.", 13.0, t.soft); } else if d.told.doors.is_empty() { ui.word(q.cut_top(26.0), &format!("Nothing that PcPiper knows. Asked {}.", ago(d.told.at as f64, cx.now)), 13.0, t.soft); }
            for (i, k) in d.told.doors.iter().enumerate() { let mut c = q.cut_top(36.0); ui.line(c.x, c.y, c.w); let (n, web) = door(*k); if web && ui.press_r(id("device page", i), &mut c, "Open", "", How::Plain) { cx.job("wall", "", Job::Tool(json!({ "browse": format!("http{}://{}:{k}/", if matches!(k, 443 | 8443) { "s" } else { "" }, d.ip) }))); } ui.text(r(c.x, c.y, 60.0, c.h), &k.to_string(), 13.0, t.soft, N, AL); ui.word(r(c.x + 60.0, c.y, c.w - 60.0, c.h), n, 13.0, if *k == 23 { t.bad } else { t.ink }); }
            // ----- which apps here talk with it
            if two { b = q; q = a; } q.cut_top(6.0); ui.title(q.cut_top(32.0), "Apps of this PC that talk with it", &if self.talks.as_ref().is_some_and(|l| l.len() > most) { format!("30 days, the {most} busiest") } else { "30 days".into() }); match &self.talks { None => ui.loads(q.cut_top(60.0), ""), Some(l) if l.is_empty() => ui.word(q.cut_top(26.0), "None so far.", 13.0, t.soft), Some(l) => for (i, x) in l.iter().take(most).enumerate() { let c = q.cut_top(40.0); if ui.spot(id("device app", i), c, &x.title, 7.0, 0, t.raise).click { cx.open = Some(x.app.clone()); shut = true; } cx.icon(ui, &x.path, c.x + 6.0, c.mid(), 24.0); if two { ui.word(r(c.x + 40.0, c.y + 2.0, c.w - 244.0, 19.0), &x.title, 13.0, t.ink); ui.word(r(c.x + 40.0, c.y + 20.0, c.w - 244.0, 16.0), &port(x.port, x.udp), 11.0, t.soft); } else { ui.word(r(c.x + 40.0, c.y, c.w * 0.4, c.h), &x.title, 13.0, t.ink); ui.word(r(c.x + c.w * 0.46, c.y, c.w * 0.24, c.h), &port(x.port, x.udp), 13.0, t.soft); } ui.num(r(c.right() - 200.0, c.y, 92.0, c.h), &bytes(x.rx), 13.0, t.rx); ui.num(r(c.right() - 104.0, c.y, 98.0, c.h), &bytes(x.tx), 13.0, t.tx); } }
            // ----- its last visits
            let last: Vec<_> = mine.iter().rev().take(visits).collect(); if !last.is_empty() { q.cut_top(10.0); ui.title(q.cut_top(32.0), "When it came and went", ""); for m in last { let c = q.cut_top(26.0); let still = here && m[1] >= d.last - 60; ui.text(r(c.x, c.y, c.w - 90.0, c.h), &format!("{}  to  {}", day(m[0] as f64), if still { "now".into() } else { day(m[1] as f64) }), 13.0, t.ink, N, AL); ui.num(r(c.right() - 90.0, c.y, 90.0, c.h), &lasting((m[1] - m[0]) as f64), 13.0, t.soft); } }
            let low = if two { q.y.max(b.y) } else { q.y }; high = low - top + 8.0; high
        }); ui.close(); let high = high + 58.0 + 40.0; if (high - self.high).abs() > 1.0 { self.high = high; ui.again(0.01); }
        if asks { cx.ask("wall", "looked at", Request::LookAt { mac: d.mac.clone() }); } shut
    }
}
fn wide_of(s: &str) -> f32 { wide(s, 13.0, W) }

/// Every device over a time, a line for each.
pub fn history(ui: &mut Ui, all: &[&Device], s: &Stays, p: &mut R, now: f64) -> Option<String> {
    let t = ui.t; let mut out = None; let left = 210f32.min(p.w * 0.32); let right = 76.0; let w = p.w - left - right; let long = s.to - s.from;
    let c = p.cut_top(24.0); let step = match long { 0..=90_000 => 4 * 3600, 90_001..=700_000 => 86400, _ => 5 * 86400 }; let mut at = midnight(now) - 40 * 86400; while at <= s.to { if at >= s.from { let x = c.x + left + w * ((at - s.from) as f32 / long as f32); if x < c.x + left + w - 20.0 { ui.text(r(x - 40.0, c.y, 80.0, 16.0), &if step < 86400 { minute(at as f64) } else { date(at) }, 11.0, t.faint, N, AC); ui.rect(r(x, c.y + 18.0, 1.0, all.len() as f32 * 40.0 + 6.0), t.hair, 0, 0.0); } } at += step; }
    for d in all { let c = p.cut_top(40.0); if !ui.seen(c) { continue; } let key = id("history of", &d.mac); let hit = ui.spot(key, c, &name(d), 8.0, 0, thin(t.raise, 0.6)); if hit.click { out = Some(d.mac.clone()); } let mine = times(s, &d.mac); ui.sign(sign_of(d), c.x + 8.0, c.mid() - 9.0, 18.0, t.ink); ui.word(r(c.x + 36.0, c.y, left - 46.0, c.h), &name(d), 13.0, t.ink);
        let b = r(c.x + left, c.mid() - 7.0, w, 14.0); strip(ui, b, s.from, s.to, &s.watched, &mine); let n = within(&mine, s.from, s.to); ui.num(r(c.right() - right, c.y, right - 6.0, c.h), &lasting(n as f64), 12.0, if n > 0 { t.ink } else { t.faint });
        if hit.over && b.has((ui.mouse.0, b.mid())) { let at = s.from + ((ui.mouse.0 - b.x) / b.w * long as f32) as i64; let say = match mine.iter().find(|m| m[0] <= at && at <= m[1]) { Some(m) => format!("There from {} to {}", day(m[0] as f64), if m[1] as f64 > now - 600.0 { "now".into() } else { day(m[1] as f64) }), None if s.watched.iter().any(|m| m[0] <= at && at <= m[1]) => "Away".into(), None => "PcPiper did not run".into() }; ui.tip(&[(day(at as f64), 0, true), (say, 0, false)]); } }
    out
}

#[test]
fn adds_up_the_times() {
    let s = |mac: &str, from, to, ip: &str| Stay { mac: mac.into(), from, to, ip: ip.into() }; let l = Stays { from: 0, to: 10000, watched: vec![], all: vec![s("A", 100, 500, "1"), s("B", 0, 9, "2"), s("A", 530, 700, "3"), s("A", 5000, 6000, "3")] };
    let t = times(&l, "A"); assert_eq!(t, [[100, 700], [5000, 6000]]); assert_eq!((within(&t, 0, 10000), within(&t, 600, 5500), within(&t, 7000, 9000)), (1600, 600, 0));
    let d = |own: &str, found: &str, kind: &str| name(&Device { own: own.into(), name: found.into(), kind: kind.into(), ..Default::default() }); assert_eq!([d("Mine", "x", ""), d("", "x", "tv"), d("", "", "tv"), d("", "", "")], ["Mine", "x", "TV", "Without a name"]); assert!(random("A2:00") && !random("00:00"));
}
