// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The network log: who talked to whom, and what happened. Also used for one app.
use crate::{apps::waves_of, kit::*, scene::*, shell::{often, ranges, Answer, Cx, Job, RANGES}, text::*, why::says};
use std::collections::HashMap;
use whoisthere_model::*;

/// An event as a sentence.
pub fn sentence(e: &Event) -> String {
    match e.kind { EventKind::FirstNetwork => format!("{} went online for the first time", e.title), EventKind::ProgramChanged if e.detail.is_empty() => format!("{} was changed", e.title), EventKind::ProgramChanged => format!("{} was changed, now version {}", e.title, e.detail), EventKind::PortOpened => format!("{} opened port {}", e.title, e.detail), EventKind::Blocked => format!("{} was blocked", e.title), EventKind::Router => "Another device answers as your router".into(), EventKind::Wifi => "Your Wi-Fi network may have a copy".into(), EventKind::Limit => format!("{} reached its data limit", e.title) }
}
/// The same under the name of the app.
pub fn about(e: &Event) -> String { match e.kind { EventKind::FirstNetwork => "Went online for the first time".into(), EventKind::ProgramChanged => "The program file is not the one it was".into(), EventKind::PortOpened => format!("Waits for connections from other computers: port {}", e.detail), EventKind::Blocked => format!("Wanted to reach {}", e.detail), EventKind::Router | EventKind::Wifi => format!("{}.", e.detail), EventKind::Limit => format!("Data limit reached: {}", e.detail) } }
/// What it means, for the opened line.
fn meaning(e: &Event) -> &str { match e.kind { EventKind::FirstNetwork => "PcPiper had never seen this app on the network before.", EventKind::ProgramChanged => "Mostly this is an update. If you did not expect one, look at the publisher.", EventKind::PortOpened => "Other computers can knock here, as far as the firewall of this computer lets them.", EventKind::Blocked => "The firewall of PcPiper stopped it.", EventKind::Router | EventKind::Wifi => &e.detail, EventKind::Limit => "You set this limit on the page Firewall or in the details of the app. There it can be raised or taken away." } }

enum Line<'a> { Talk(&'a Talk), Event(&'a Event) }
fn key(t: &Talk) -> String { format!("{}\n{}\n{}\n{}\n{}", t.app, t.remote, t.ip, t.port, t.udp) }
/// Lines under each other, newest first, with the hour beside them.
#[derive(Default)]
pub struct Diary { pub talks: Vec<Talk>, pub events: Vec<Event>, pub span: i64, shown: usize, opened: Option<String>, waves: HashMap<String, Vec<[f64; 2]>>, /** This event has to be found and marked. */ seek: Option<i64>, marked: Option<i64>, /** Addresses on the screen whose owner is not known. */ blank: Vec<String> }
impl Diary {
    pub fn got_waves(&mut self, a: Answer) { if let Answer::Reply(Reply::Waves(m)) = a { self.waves = waves_of(m); } }
    /// Draws it and tells how high it is. `only`: events alone.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, to: &'static str, p: R, q: &str, one: bool, only: bool, list: Option<(Id, R)>) -> f32 {
        let t = ui.t; let counted = cx.counted(); let long = self.span > 86400; self.shown = self.shown.max(300);
        let mut all: Vec<(i64, Line)> = if only { vec![] } else { self.talks.iter().filter(|t| q.is_empty() || [t.title.as_str(), &t.remote, &t.ip, &t.owner, name_of(&t.country), &port(t.port, t.udp)].iter().any(|x| x.to_lowercase().contains(q))).map(|t| (t.last, Line::Talk(t))).collect() };
        all.extend(self.events.iter().filter(|e| q.is_empty() || sentence(e).to_lowercase().contains(q)).map(|e| (e.ts, Line::Event(e)))); all.sort_by_key(|a| -a.0);
        if all.is_empty() && cx.waits(to, "talks") { ui.loads(r(p.x, p.y, p.w, 240.0), "Reading the history"); return 240.0; }
        if all.is_empty() { ui.none(p, if !q.is_empty() { "Nothing fits this search." } else if only { "Nothing special in this time. An app that goes online for the first time, a changed program and an opened port will stand here." } else { "Nothing in this time." }); return 90.0; }
        if let Some(i) = self.seek.and_then(|s| all.iter().position(|a| matches!(a.1, Line::Event(e) if e.id == s))) { self.shown = self.shown.max(i + 100); }
        if let Some(o) = self.opened.as_ref().filter(|o| !o.starts_with('e')).map(|o| o.split('\n').next().unwrap_or("").to_string()) { let secs = self.span; cx.every(to, "waves", if secs <= 300 { 2.0 } else { 15.0 }, || Job::Ask(Request::Waves { secs, lines: true, app: Some(o) })); }
        let (hour, time) = (if long { 118.0 } else { 62.0 }, if long { 58.0 } else { 78.0 }); let (kind, amount) = (if one { 96.0 } else { 118.0 }, 86.0); let left = p.x + 18.0 + hour; let right = p.right() - 20.0; let who = if one { 0.0 } else { ((right - left) * 0.2).clamp(150.0, 280.0) }; let land = if one { 134.0 } else { 140.0 };
        let (mut y, mut last, mut open, mut go) = (p.y, String::new(), None, None); let total = all.len(); self.blank.clear();
        for (ts, l) in all.into_iter().take(self.shown) {
            let ts = ts as f64; let k = match &l { Line::Talk(t) => key(t), Line::Event(e) => format!("e{}", e.id) }; let on = self.opened.as_ref() == Some(&k); let h = 40.0 + if !on { 0.0 } else if matches!(l, Line::Talk(_)) { 72.0 } else { 46.0 }; let c = r(p.x, y, p.w, h); y += h;
            let o = if long { day((ts / 3600.0).floor() * 3600.0) } else { minute((ts / 3600.0).floor() * 3600.0) }; let first = o != last; if first { last.clone_from(&o); }
            if let Line::Event(e) = &l { if self.seek == Some(e.id) { if let Some((id, at)) = list { ui.scroll_to(id, c.y - p.y - at.h * 0.35); } self.seek = None; self.marked = Some(e.id); ui.again(0.008); } }
            if !ui.seen(c) { continue; } let row = r(left - 8.0, c.y, right - left + 16.0, 40.0); let mid = row.mid();
            if on { ui.rect(r(row.x, c.y, row.w, h - 2.0), t.inner(), t.hair, 8.0); } else { ui.line(left, c.low() - 1.0, right - left); }
            if first { ui.text(r(p.x + 18.0, c.y, hour - 8.0, 40.0), &o, 13.0, t.ink, N, AL); } ui.text(r(left, c.y, time, 40.0), &if long { minute(ts) } else { second(ts) }, 13.0, t.soft, N, AL); let mut x = left + time + 10.0;
            match l {
                Line::Event(e) => {
                    let mark = self.marked == Some(e.id); if mark { ui.rect(r(row.x, c.y + 1.0, row.w, h - 3.0), thin(t.fresh, 0.14), t.fresh, 8.0); }
                    let hit = ui.spot(id("log line", &k), row, &sentence(e), 8.0, 0, thin(t.ink, 0.05)); let bad = matches!(e.kind, EventKind::Blocked | EventKind::Limit); let net = matches!(e.kind, EventKind::Router | EventKind::Wifi); let ink = if bad || net { t.bad } else { t.fresh };
                    ui.sign(match e.kind { EventKind::FirstNetwork => "firstnetwork", EventKind::ProgramChanged => "programchanged", EventKind::PortOpened => "portopened", EventKind::Blocked => "blocked", EventKind::Router => "router", EventKind::Wifi => "wifi", EventKind::Limit => "speed" }, x + 2.0, mid - 9.0, 18.0, ink);
                    let far = if bad { right - 260.0 } else { right }; ui.text(r(x + 32.0, c.y, far - x - 40.0, 40.0), &sentence(e), 14.0, t.ink, B, AL); if bad { ui.num(r(far, c.y, 260.0, 40.0), &e.detail, 13.0, t.soft); }
                    if on { let m = meaning(e); ui.word(r(x + 32.0, c.y + 38.0, right - x - 160.0, 30.0), m, 13.0, t.soft); if !one && !net && ui.link(id("log app", &k), x + 40.0 + wide(m, 13.0, W), c.y + 43.0, "Open app") { go = Some(e.app.clone()); } }
                    if hit.right && !net { let m = cx.app_items(&e.app, &e.title, &e.path); cx.menu(ui.mouse, m); } if hit.click { open = Some(k); }
                }
                Line::Talk(a) => {
                    // On the open net: the own network has no owner to ask for.
                    if a.owner.is_empty() && !a.ip.is_empty() && a.country.len() == 2 && !self.blank.contains(&a.ip) { self.blank.push(a.ip.clone()); }
                    let hit = ui.spot(id("log line", &k), row, &a.remote, 8.0, 0, thin(t.ink, 0.05)); if !one { cx.icon(ui, &a.path, x, mid, 22.0); ui.word(r(x + 32.0, c.y, who - 38.0, 40.0), &a.title, 14.0, t.ink); x += who; }
                    let name = if a.remote == "others" { "Other servers" } else { &a.remote }; let end = right - 2.0 * amount - kind - land - 24.0; ui.word(r(x, c.y, end - x - 14.0, 40.0), name, 14.0, if one { t.ink } else { t.body }); let from = x + wide(name, 14.0, W) + 12.0; if !a.owner.is_empty() && end - from > 80.0 { ui.word(r(from, c.y, end - from - 14.0, 40.0), &a.owner, 12.5, t.faint); } ui.place(&a.country, end, mid, 22.0); ui.word(r(end + 30.0, c.y, land - 32.0, 40.0), name_of(&a.country), 13.0, t.soft); ui.word(r(end + land + 4.0, c.y, kind, 40.0), &port(a.port, a.udp), 13.0, t.soft);
                    let none = !counted && a.rx + a.tx == 0.0; if none { ui.num(r(right - 2.0 * amount, c.y, 2.0 * amount, 40.0), "Not counted", 13.0, t.faint); } else { ui.num(r(right - 2.0 * amount, c.y, amount - 4.0, 40.0), &bytes(a.rx), 13.0, t.rx); ui.num(r(right - amount, c.y, amount, 40.0), &bytes(a.tx), 13.0, t.tx); }
                    if on {
                        let f = |v: i64| if long { day(v as f64) } else { second(v as f64) }; let mut facts = vec![]; if !a.ip.is_empty() { facts.push(format!("Address {}", a.ip)); } if a.port > 0 { facts.push(format!("Port {}", a.port)); } facts.push(format!("First {}", f(a.first))); facts.push(format!("Last {}", f(a.last))); let facts = facts.join("   ");
                        let w = ((right - left) * 0.36).max(200.0); let none = vec![[0.0; 2]; 40]; let small = ui.small; ui.wave(id("log wave", &k), r(left + 2.0, c.y + 44.0, w, 52.0), self.waves.get(&format!("{}\n{}", a.app, a.remote)).unwrap_or(&none), small);
                        ui.word(r(left + w + 24.0, c.y + 44.0, right - left - w - 24.0, 22.0), &facts, 13.0, t.soft); if !one && ui.link(id("log app", &k), left + w + 24.0, c.y + 72.0, "Open app") { go = Some(a.app.clone()); } if !a.ip.is_empty() && ui.link(id("log why", &k), left + w + if one { 24.0 } else { 100.0 }, c.y + 72.0, "Why this connection?") { cx.why = Some((*a).clone()); }
                    }
                    if hit.right { let m = cx.talk_items(a); cx.menu(ui.mouse, m); } if hit.click { open = Some(k); }
                }
            }
        }
        if total > self.shown { if ui.press(id(to, "more rows"), r(p.x + p.w / 2.0 - 60.0, y + 10.0, 120.0, 32.0), "Show more", "", How::Plain) { self.shown += 300; } y += 52.0; }
        if let Some(o) = open { self.marked = None; self.opened = if self.opened.as_ref() == Some(&o) { None } else { Some(o) }; cx.stale(to, "waves"); } if go.is_some() { cx.open = go; } y - p.y + 12.0
    }
}

pub struct Log { range: usize, part: usize, all: Vec<Event>, table: Diary, seek: Option<i64>, clear: bool, addresses: crate::addresses::Addresses, /** How far back the addresses go: at first as far as there is anything. */ far: usize }
impl Default for Log { fn default() -> Log { Log { addresses: Default::default(), far: RANGES.len() - 1, range: 2, part: 0, all: vec![], table: Diary::default(), seek: None, clear: false } } }
impl Log {
    pub fn got(&mut self, what: &str, a: Answer) {
        match (what, a) {
            ("talks", Answer::Reply(Reply::Talks(l))) => self.table.talks = l,
            ("events", Answer::Reply(Reply::Events(l))) => { self.all = l; self.find(); }
            ("waves", a) => self.table.got_waves(a),
            (w, a) => {
                if let (Some(ip), Answer::Json(v)) = (w.strip_prefix("owner "), &a) { if let Some(o) = says(&v["data"], "owner").or(says(&v["data"], "network")) { for t in self.table.talks.iter_mut().filter(|t| t.ip == ip) { t.owner.clone_from(&o); } } } self.addresses.got(w, a);
            }
        }
    }
    /// Leads to one event, however old it is, and marks it.
    pub fn show(&mut self, event: i64) { self.seek = Some(event); self.clear = true; self.part = 0; self.find(); }
    /// All addresses, each once.
    pub fn show_addresses(&mut self) { self.part = 2; }
    fn find(&mut self) { if let Some(e) = self.seek.and_then(|s| self.all.iter().find(|e| e.id == s)) { let old = age(e.ts); if old > RANGES[self.range].0 { self.range = (0..RANGES.len()).find(|i| RANGES[*i].0 >= old).unwrap_or(RANGES.len() - 1); } self.table.seek = self.seek.take(); self.table.opened = Some(format!("e{}", e.id)); } }
    fn draw_addresses(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let secs = crate::shell::kept(RANGES[self.far].0, cx.now); let mut bar = r(at.x + 18.0, at.y + 10.0, at.w - 36.0, 44.0); if let Some(i) = ui.pick_l("log what", &mut bar, &["Everything", "Events only", "Addresses"], self.part) { self.part = i; }
        if let Some(i) = ui.pick_r("address range", &mut bar, &ranges(), self.far) { self.far = i; self.addresses.clear(); cx.stale("log", "addresses"); } let q = ui.find_r(id("address find", 0), &mut bar, "Address, name, country, owner or app", 300.0); self.addresses.draw(ui, cx, r(at.x + 1.0, at.y + 62.0, at.w - 2.0, at.h - 63.0), secs, &q);
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        ui.panel(at); if self.part == 2 { return self.draw_addresses(ui, cx, at); } let secs = crate::shell::kept(RANGES[self.range].0, cx.now); let to = cx.now.ceil() as i64; let pace = if secs == 300 { 2.0 } else { often(secs) };
        cx.every("log", "talks", pace, || Job::Ask(Request::Talks { from: to - secs, to, app: None })); cx.every("log", "events", 3.0, || Job::Ask(Request::Events { limit: 500 }));
        let find = id("log find", 0); if std::mem::take(&mut self.clear) { ui.put(find, ""); }
        let mut bar = r(at.x + 18.0, at.y + 10.0, at.w - 36.0, 44.0); if let Some(i) = ui.pick_l("log what", &mut bar, &["Everything", "Events only", "Addresses"], self.part) { self.part = i; }
        if let Some(i) = ui.pick_r("log range", &mut bar, &ranges(), self.range) { self.range = i; self.table.talks.clear(); cx.stale("log", "talks"); } let q = ui.find_r(find, &mut bar, "App, server, address or country", 280.0);
        self.table.span = secs; self.table.events = self.all.iter().filter(|e| e.ts >= to - secs).cloned().collect();
        let list = r(at.x + 1.0, at.y + 62.0, at.w - 2.0, at.h - 63.0); let t = ui.t; ui.rect(r(list.x, list.y - 1.0, list.w, 1.0), t.hair2, 0, 0.0); let key = id("log list", 0); let (only, table) = (self.part == 1, &mut self.table);
        ui.flow(key, list, |ui, p| table.draw(ui, cx, "log", p, &q, false, only, Some((key, list)))); if let Some(ip) = self.addresses.first(&self.table.blank, cx.now) { self.addresses.wants(ui, cx, ip); }
    }
}
fn age(ts: i64) -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) - ts + 5 }
#[test]
fn leads_to_an_old_event() {
    let mut l = Log { range: 0, ..Default::default() }; let now = age(0) - 5; l.show(7); assert!(l.seek.is_some());
    l.got("events", Answer::Reply(Reply::Events(vec![Event { id: 7, ts: now - 90000, kind: EventKind::Blocked, app: "a".into(), title: "A".into(), path: String::new(), detail: "x".into() }])));
    assert_eq!((l.range, l.table.seek, l.seek), (3, Some(7), None));
}
