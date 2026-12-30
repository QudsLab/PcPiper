// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Every address this computer talked to, each once, with all that is known about it. The server is asked about one
//! address after the other, and only about those on the screen, here and in the other lists of the log.
use crate::{kit::*, scene::*, shell::{often, Answer, Cx, Job}, text::*, why::{flags, kind, says}};
use serde_json::{json, Value};
use std::collections::HashMap;
use whoisthere_model::*;

/// Between two questions, and before the same one goes again, in seconds.
const PACE: f64 = 1.0;
const AGAIN: f64 = 600.0;
/// The server is done with an address some seconds after its first answer.
pub(crate) const REST: f64 = 20.0;
/// What is kept as older than this is asked for again: a month has gone by, or the server was not done yet.
const OLD: i64 = 30 * 86400;
const HEADS: [&str; 7] = ["Address", "Place", "Owner", "Kind", "Apps", "Received", "Sent"];
struct Row { a: Address, v: Value, hay: String }
impl Row {
    fn new(a: Address) -> Row {
        let v: Value = serde_json::from_str(&a.data).unwrap_or_default(); let mut w = vec![a.top.ip.clone(), a.top.remote.clone(), a.top.country.clone(), name_of(&a.top.country).into(), kind(&v).unwrap_or("").into(), flags(&v)]; w.extend(["owner", "network", "city", "region", "host"].iter().filter_map(|k| says(&v, k))); w.extend(v["asn"].as_u64().map(|n| format!("AS{n}"))); w.extend(a.apps.iter().map(|p| p.0.clone())); Row { hay: w.join("\n").to_lowercase(), a, v }
    }
    fn known(&self) -> bool { ["owner", "network", "asn"].iter().any(|k| !self.v[*k].is_null()) }
    /// On the open net. The own network and unknown places have no owner to ask for.
    fn open(&self) -> bool { self.a.top.country.len() == 2 }
    fn owner(&self) -> String { says(&self.v, "owner").or(says(&self.v, "network")).unwrap_or_default() }
}
#[derive(Default)]
pub struct Addresses { rows: Vec<Row>, order: Vec<usize>, /** What the order was made for. */ made: Option<(String, usize)>, sort: usize, shown: usize, /** When it was asked, and how often. */ tried: HashMap<String, (f64, u32)>, last: f64, asks: Option<String>, /** The person did not turn this on. */ off: bool, bad: String }
impl Addresses {
    pub fn clear(&mut self) { self.rows.clear(); self.made = None; self.shown = 0; }
    pub fn got(&mut self, what: &str, a: Answer) {
        if let Answer::Reply(Reply::Addresses(l)) = a { self.rows = l.into_iter().map(Row::new).collect(); self.made = None; return; }
        if what == "addresses on" { self.off = false; self.tried.clear(); return; } let Some(ip) = what.strip_prefix("owner ") else { return }; self.asks = None;
        match a {
            Answer::Json(v) => { self.bad.clear(); if v["on"] != true { self.off = true; return; } if v["data"].is_object() { if let Some(r) = self.rows.iter_mut().find(|r| r.a.top.ip == ip) { let mut a = r.a.clone(); a.data = v["data"].to_string(); a.at = v["at"].as_i64().unwrap_or(0); if v["half"] == true { a.at -= OLD; } *r = Row::new(a); } } }
            // It can not answer now: not the next one at once.
            Answer::Bad(e) => { self.bad = e; self.tried.remove(ip); self.last += 60.0; } _ => {}
        }
    }
    /// One question at a time, and only about what is seen.
    pub fn wants(&mut self, ui: &mut Ui, cx: &mut Cx, ip: String) {
        if self.off || self.asks.is_some() { return; } let now = cx.now; if now - self.last < PACE { ui.again(0.3); return; }
        self.last = now; let n = self.tried.get(&ip).map_or(0, |t| t.1); self.tried.insert(ip.clone(), (now, n + 1)); self.asks = Some(ip.clone()); let what = format!("owner {ip}"); cx.job("log", &what, Job::Owner(ip, false));
    }
    /// The first of these that was not asked about just now.
    pub fn first(&self, l: &[String], now: f64) -> Option<String> { l.iter().find(|ip| self.tried.get(*ip).is_none_or(|t| now - t.0 > AGAIN)).cloned() }
    fn sorted(&mut self, q: &str) {
        let key = (q.to_string(), self.sort); if self.made.as_ref() == Some(&key) { return; } let l = &self.rows; let mut o: Vec<usize> = (0..l.len()).filter(|i| q.is_empty() || l[*i].hay.contains(q)).collect();
        // What is empty stands last.
        let words = |a: String, b: String| a.is_empty().cmp(&b.is_empty()).then(a.to_lowercase().cmp(&b.to_lowercase()));
        o.sort_by(|a, b| { let (a, b) = (&l[*a], &l[*b]); match self.sort { 0 => a.a.top.ip.parse::<std::net::IpAddr>().ok().cmp(&b.a.top.ip.parse().ok()), 1 => words(name_of(&a.a.top.country).into(), name_of(&b.a.top.country).into()), 2 => words(a.owner(), b.owner()), 3 => words(kind(&a.v).unwrap_or("").into(), kind(&b.v).unwrap_or("").into()), 4 => b.a.apps.len().cmp(&a.a.apps.len()), 6 => b.a.top.tx.total_cmp(&a.a.top.tx), _ => b.a.top.rx.total_cmp(&a.a.top.rx) } });
        self.order = o; self.made = Some(key);
    }
    /// `at`: below the bar of the log. `secs`: how far back.
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, secs: i64, q: &str) {
        let t = ui.t; let to = cx.now.ceil() as i64; cx.every("log", "addresses", often(secs).max(10.0), || Job::Ask(Request::Addresses { from: to - secs, to })); self.sorted(q); if self.shown == 0 { self.shown = 300; self.sort = if self.sort == 0 { 5 } else { self.sort }; self.sorted(q); }
        let mut c = r(at.x + 18.0, at.y, at.w - 38.0, 34.0); let narrow = at.w < 1000.0; let wide_ = c.w; let part = if narrow { [0.27, 0.19, 0.27, 0.0, 0.07, 0.1, 0.1] } else { [0.21, 0.15, 0.22, 0.17, 0.09, 0.08, 0.08] }; let mut cols = [R::default(); 7]; let mut x = c.x; for (i, w) in part.iter().enumerate() { cols[i] = r(x, 0.0, wide_ * w, 0.0); x += wide_ * w; }
        for (i, name) in HEADS.iter().enumerate().filter(|(i, _)| part[*i] > 0.0) { let b = r(cols[i].x, c.y, cols[i].w - 8.0, c.h); let on = self.sort == i; let hit = ui.spot(id("address head", i), b, &format!("Sort by {name}"), 6.0, 0, 0); let ink = if on || hit.over { t.ink } else { t.soft }; if i > 4 { ui.text(r(b.x, b.y, cols[i].w, b.h), name, 12.5, ink, W, AR); } else { ui.word(b, name, 12.5, ink); } if hit.click { self.sort = i; self.made = None; self.sorted(q); } }
        c.cut_top(34.0); ui.line(at.x, at.y + 34.0, at.w); let foot = 38.0; let list = r(at.x, at.y + 35.0, at.w, at.h - 35.0 - foot); let (mut next, mut why, mut more, mut menu) = (None, None, false, None); let (now, asks) = (cx.now, self.asks.clone()); let shown = self.shown;
        let (rows, order, tried, off) = (&self.rows, &self.order, &self.tried, self.off); let waits = cx.waits("log", "addresses");
        ui.flow(id("address list", 0), list, |ui, p| {
            if order.is_empty() { if waits { ui.loads(r(p.x, p.y, p.w, 240.0), "Reading the history"); return 240.0; } ui.none(p, if q.is_empty() { "No address in this time." } else { "Nothing fits this search." }); return 90.0; } let mut y = p.y;
            for i in order.iter().take(shown) {
                let row = r(p.x, y, p.w, 54.0); y += 54.0; if !ui.seen(row) { continue; } let w = &rows[*i]; let k = &w.a.top; let hit = ui.spot(id("address", &k.ip), r(row.x + 8.0, row.y, row.w - 16.0, 53.0), &k.ip, 8.0, 0, thin(t.ink, 0.05)); ui.line(row.x + 18.0, row.low() - 1.0, row.w - 36.0);
                if hit.click { why = Some(k.clone()); } if hit.right { menu = Some(k.clone()); }
                let two = |ui: &mut Ui, b: R, left: f32, a: &str, s: &str, ink: u32| { let b = r(b.x + left, row.y, b.w - left - 12.0, 54.0); if s.is_empty() { ui.word(b, a, 13.5, ink); } else { ui.word(r(b.x, b.y + 8.0, b.w, 20.0), a, 13.5, ink); ui.word(r(b.x, b.y + 28.0, b.w, 18.0), s, 12.0, t.soft); } };
                two(ui, cols[0], 0.0, &k.ip, if k.remote == k.ip { "" } else { &k.remote }, t.ink);
                let city = [says(&w.v, "city"), says(&w.v, "region")].into_iter().flatten().collect::<Vec<_>>(); let city = if city.len() == 2 && city[0] == city[1] { city[0].clone() } else { city.join(", ") }; ui.place(&k.country, cols[1].x, row.mid(), 22.0); two(ui, cols[1], 32.0, name_of(&k.country), &city, t.body);
                if w.known() { let net = [w.v["asn"].as_u64().map(|n| format!("AS{n}")), says(&w.v, "network").filter(|n| *n != w.owner())].into_iter().flatten().collect::<Vec<_>>().join(", "); two(ui, cols[2], 0.0, &w.owner(), &net, t.body); }
                else if !w.open() { two(ui, cols[2], 0.0, "Your own network", "", t.faint); }
                else { let busy = asks.as_deref() == Some(k.ip.as_str()); two(ui, cols[2], 0.0, if busy { "Looking it up" } else if off { "" } else { "Not known yet" }, "", t.faint); if next.is_none() && !busy && tried.get(&k.ip).is_none_or(|t| now - t.0 > AGAIN) { next = Some(k.ip.clone()); } }
                if w.known() && w.a.at as f64 <= now - OLD as f64 && next.is_none() && asks.is_none() && tried.get(&k.ip).is_none_or(|t| now - t.0 > if t.1 < 2 { REST } else { AGAIN }) { next = Some(k.ip.clone()); }
                if !narrow { let known = flags(&w.v); two(ui, cols[3], 0.0, kind(&w.v).unwrap_or(""), &known, if known.contains("abuse") { t.bad } else { t.body }); }
                for (n, a) in w.a.apps.iter().take(if narrow { 2 } else { 3 }).enumerate() { cx.icon(ui, &a.1, cols[4].x + n as f32 * 24.0, row.mid(), 20.0); } if w.a.apps.len() > 3 && !narrow { ui.word(r(cols[4].x + 76.0, row.y, 36.0, 54.0), &format!("+{}", w.a.apps.len() - 3), 12.0, t.soft); }
                ui.num(r(cols[5].x, row.y, cols[5].w, 54.0), &bytes(k.rx), 13.0, t.rx); ui.num(r(cols[6].x, row.y, cols[6].w, 54.0), &bytes(k.tx), 13.0, t.tx);
                if hit.over { let l = w.a.apps.iter().take(8).map(|a| a.0.clone()).collect::<Vec<_>>().join(", "); ui.tip(&[(format!("Last {}, first {}", ago(k.last as f64, now), day(k.first as f64)), 0, false), (l, 0, false)]); }
            }
            if order.len() > shown { more = ui.press(id("address more", 0), r(p.x + p.w / 2.0 - 60.0, y + 10.0, 120.0, 32.0), "Show more", "", How::Plain); y += 52.0; } y - p.y + 8.0
        });
        if more { self.shown += 300; } if why.is_some() { cx.why = why; } if let Some(k) = menu { let m = cx.talk_items(&k); cx.menu(ui.mouse, m); }
        if let Some(ip) = next { self.wants(ui, cx, ip); }
        let f = r(at.x + 18.0, at.low() - foot, at.w - 36.0, foot); ui.line(at.x, f.y, at.w); let known = self.rows.iter().filter(|r| r.known()).count(); let mut x = f.x;
        if self.off { let w = Ui::press_width("See who they are", ""); if ui.press(id("address on", 0), r(x, f.y + 5.0, w, 28.0), "See who they are", "", How::Main) { cx.job("log", "addresses on", Job::Tool(json!({ "guest": { "all": true } }))); } x += w + 14.0; }
        let say = format!("{} addresses{}, {known} with an owner{}", self.rows.len(), if q.is_empty() { String::new() } else { format!(", {} fit the search", self.order.len()) }, if self.bad.is_empty() { String::new() } else { format!(". {}", self.bad) }); ui.word(r(x, f.y, f.right() - x, f.h), &say, 12.5, t.soft);
    }
}
#[test]
fn finds_and_sorts_addresses() {
    let one = |ip: &str, land: &str, data: &str, rx: f64| Address { top: Talk { ip: ip.into(), remote: ip.into(), country: land.into(), rx, ..Default::default() }, apps: vec![("Chrome".into(), String::new())], at: 1, data: data.into() };
    let mut l = Addresses::default(); l.got("addresses", Answer::Reply(Reply::Addresses(vec![one("9.9.9.9", "CH", r#"{"owner":"Quad9","asn":19281}"#, 9.0), one("8.8.8.8", "US", r#"{"country":"US"}"#, 5.0), one("192.168.0.2", "LAN", "", 1.0)])));
    assert_eq!(l.rows.iter().map(|r| (r.known(), r.open())).collect::<Vec<_>>(), [(true, true), (false, true), (false, false)]); l.sort = 5; l.sorted("as19281"); assert_eq!(l.order, [0]); l.sorted("chrome"); assert_eq!(l.order, [0, 1, 2]); l.sort = 0; l.sorted(""); assert_eq!(l.order, [1, 0, 2]); l.sort = 2; l.sorted(""); assert_eq!(l.order[0], 0);
    l.got("owner 8.8.8.8", Answer::Json(json!({ "on": true, "at": 5, "data": { "owner": "Google" } }))); assert!(l.rows[1].known() && l.rows[1].hay.contains("google")); l.got("owner 9.9.9.9", Answer::Json(json!({ "on": false }))); assert!(l.off);
    // The server has more to come: it counts as old, so it is asked for again.
    l.got("owner 8.8.8.8", Answer::Json(json!({ "on": true, "half": true, "at": OLD + 5, "data": { "owner": "Google" } }))); assert_eq!(l.rows[1].a.at, 5);
}
