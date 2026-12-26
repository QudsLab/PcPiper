//! VPN and proxies. Three things and no more: a profile, a button to connect it, and the apps that take it.
//! Everything that is rarely needed is in the window behind the gear of a profile.
use crate::{kit::*, scene::*, shell::{Answer, Cx, Job}, text::*, wall::{cols, everyone, fits, needs, tile, Some1, TILE}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, hash::{BuildHasher, Hasher}};
use whoisthere_model::{Reply, Request, VpnState};

/// Kind, name, about, logo, usual port.
const WHAT: [(&str, &str, &str, &str, u16); 7] = [
    ("Tor", "Tor", "Through three computers of volunteers. Slower, but nobody sees both you and the server.", "tor.png", 0),
    ("Wire", "WireGuard", "A .conf file from your provider or your own server. Also takes apps that ignore proxies.", "wire.png", 0),
    ("Ovpn", "OpenVPN", "An .ovpn file from your provider, company or own server.", "ovpn.png", 0),
    ("Socks", "SOCKS5", "From a proxy provider, or a program here such as an SSH tunnel.", "socks.svg", 1080),
    ("Socks4", "SOCKS4", "The older kind, without a password. Names are looked up by the proxy.", "socks4.svg", 1080),
    ("Http", "HTTP", "Common in companies and schools.", "http.svg", 8080),
    ("Https", "HTTPS", "An HTTP proxy that you reach with encryption, so nobody nearby reads along.", "https.svg", 443),
];
fn what(kind: &str) -> &'static (&'static str, &'static str, &'static str, &'static str, u16) { WHAT.iter().find(|w| w.0 == kind).unwrap_or(&WHAT[0]) }
/// With fewer exits than this Tor often finds no way.
const FEW: u64 = 5;
const TIGHT: &str = "Windows only lets an administrator start a tunnel.";
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Profile { id: String, name: String, kind: String, host: String, port: u16, user: String, has_password: bool, exit: String, only: bool, apps: HashSet<String>, every: bool, on: bool, percent: f64, says: String, error: String }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Relay { all: Vec<Profile>, system: bool, port: Option<u16>, tor: bool, ovpn: bool, fyre: bool }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Work { says: String, done: f64, total: f64 }
/// A program of others that some profiles need.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Part { id: String, name: String, maker: String, what: String, licence: String, from: String, size: String, changes: String, admin: bool, here: bool, ours: bool, version: String, official: bool, work: Option<Work>, error: String }
impl Profile {
    fn waits(&self) -> bool { self.on && self.error.is_empty() && self.percent < 100.0 }
    fn ready(&self) -> bool { self.on && self.percent >= 100.0 }
    fn tunnel(&self) -> bool { matches!(self.kind.as_str(), "Wire" | "Ovpn") }
    fn face(&self) -> String { let n = what(&self.kind).1; if self.kind == "Tor" { return n.into(); } format!("{n}, {}{}", self.host, if self.port > 0 { format!(":{}", self.port) } else { String::new() }) }
}
/// The window of one profile: new, or behind its gear.
struct Edit { p: Option<Profile>, kind: String, id: String, exit: String, file: Option<(String, String)>, list: bool, sure: bool, more: bool, testing: bool }
#[derive(Clone, PartialEq)]
enum Then { Run(String), Every(String) }
struct Offer { id: &'static str, part: Option<Part>, began: bool, then: Then }
#[derive(Default)]
pub struct Vpn { relay: Option<Relay>, wire: VpnState, exits: HashMap<String, u64>, chosen: String, busy: HashSet<String>, since: HashMap<String, f64>, last: String, edit: Option<Edit>, offer: Option<Offer>, run_next: String, all: Vec<Profile> }
fn number() -> String { format!("{:016x}", std::hash::RandomState::new().build_hasher().finish())[..10].into() }
fn field(name: &str) -> Id { id("vpn field", name) }
/// Does it talk to servers without us? Then it does not follow the proxy setting.
fn around(cx: &Cx, app: &str) -> bool { cx.shot.as_ref().is_some_and(|s| s.conns.iter().any(|c| c.app == app && !c.remote.is_empty() && c.country != "LAN" && !c.remote.starts_with("127.") && !c.remote.starts_with("::1") && !c.remote.starts_with("0.0"))) }

impl Vpn {
    fn ways(&self, cx: &mut Cx, tag: impl Into<String>, v: Value) { cx.job("vpn", tag, Job::Ways(v)); }
    fn gather(&mut self) {
        let Some(r) = &self.relay else { return }; self.all = r.all.clone();
        self.all.extend(self.wire.all.iter().map(|w| Profile { id: w.id.clone(), name: w.name.clone(), kind: "Wire".into(), host: w.server.clone(), only: w.only, apps: w.apps.iter().cloned().collect(), on: w.on, percent: if w.on { 100.0 } else { 0.0 }, error: if !w.on && self.last == w.id { self.wire.error.clone() } else { String::new() }, ..Default::default() }));
        if !self.all.iter().any(|p| p.id == self.chosen) { self.chosen = self.all.iter().find(|p| p.on).or(self.all.first()).map(|p| p.id.clone()).unwrap_or_default(); }
        for p in &self.all { if p.ready() { self.since.remove(&p.id); } }
    }
    fn fresh(&self, cx: &mut Cx) { cx.stale("vpn", "state"); cx.stale("vpn", "wire"); }
    /// Without its program the offer comes instead of an error.
    fn lacks(&self, p: &Profile) -> Option<&'static str> { let r = self.relay.as_ref()?; match p.kind.as_str() { "Tor" if !r.tor => Some("Tor"), "Ovpn" if !r.ovpn => Some("Ovpn"), "Wire" if !self.wire.program => Some("Wire"), _ => None } }
    fn run(&mut self, cx: &mut Cx, p: &Profile, on: bool) {
        self.chosen = p.id.clone(); if on { if let Some(l) = self.lacks(p) { return self.get(cx, l, Then::Run(p.id.clone())); } self.since.insert(p.id.clone(), cx.now); } else { self.since.remove(&p.id); }
        self.busy.insert(p.id.clone()); self.last = p.id.clone(); let tag = format!("run {} {}", p.id, if on && what(&p.kind).4 > 0 { "test" } else { "" }); if p.kind == "Wire" { cx.ask("vpn", tag, Request::VpnRun { id: p.id.clone(), on }); } else { self.ways(cx, tag, json!({ "Run": { "id": p.id, "on": on } })); }
    }
    fn keep(&mut self, cx: &mut Cx, p: &Profile, only: bool, apps: HashSet<String>) {
        for l in self.relay.iter_mut().flat_map(|r| &mut r.all) { if l.id == p.id { l.only = only; l.apps.clone_from(&apps); } } for w in &mut self.wire.all { if w.id == p.id { w.only = only; w.apps = apps.iter().cloned().collect(); } } self.gather();
        if p.kind == "Wire" { cx.ask("vpn", "keep", Request::VpnApps { id: p.id.clone(), only, apps: apps.into_iter().collect() }); } else { self.ways(cx, "keep", json!({ "Apps": { "id": p.id, "only": only, "apps": apps } })); }
    }
    fn get(&mut self, cx: &mut Cx, id: &'static str, then: Then) { self.edit = None; self.offer = Some(Offer { id, part: None, began: false, then }); self.ways(cx, "parts", json!("Parts")); }
    fn change(&mut self, ui: &mut Ui, p: Option<Profile>, kind: &str) {
        let q = p.clone().unwrap_or_default(); ui.put(field("name"), &q.name); ui.put(field("host"), &q.host); ui.put(field("port"), &match if q.port > 0 { q.port } else { what(kind).4 } { 0 => String::new(), p => p.to_string() }); ui.put(field("user"), &q.user); ui.put(field("pass"), "");
        ui.want(if !matches!(kind, "Tor" | "Wire" | "Ovpn") && p.is_none() { field("host") } else { field("name") }); self.edit = Some(Edit { id: p.as_ref().map_or_else(number, |p| p.id.clone()), exit: q.exit.to_uppercase(), p, kind: kind.into(), file: None, list: false, sure: false, more: false, testing: false });
    }

    pub fn got(&mut self, cx: &mut Cx, ui: &mut Ui, tag: &str, a: Answer) {
        let (key, rest) = tag.split_once(' ').unwrap_or((tag, "")); let error = match &a { Answer::Bad(e) => Some(e.clone()), Answer::Reply(Reply::Error(e)) => Some(e.clone()), _ => None };
        match &a { Answer::Json(v) if v["all"].is_array() => { self.relay = serde_json::from_value(v.clone()).ok(); self.gather(); } Answer::Reply(Reply::Vpn(v)) => { self.wire = v.clone(); self.gather(); } _ => {} }
        match key {
            "state" | "wire" => {}
            "exits" => if let Answer::Json(v) = a { self.exits = serde_json::from_value(v).unwrap_or_default(); },
            "run" => { let (id, test) = rest.split_once(' ').unwrap_or((rest, "")); self.busy.remove(id); if let Some(e) = error { self.since.remove(id); cx.say(e); } else if test == "test" { self.ways(cx, format!("try {id}"), json!({ "Test": { "id": id } })); } self.fresh(cx); }
            // Nobody has to press a test: a proxy that does not answer says so by itself.
            "try" => if let Some(e) = error { let n = self.all.iter().find(|p| p.id == rest).map(|p| p.name.clone()).unwrap_or_default(); cx.say(format!("{n} does not work: {e}")); },
            "test" => { if let Some(e) = &mut self.edit { e.testing = false; } let n = self.all.iter().find(|p| p.id == rest).map(|p| p.name.clone()).unwrap_or_default(); match (error, a) { (Some(e), _) => cx.say(e), (_, Answer::Json(v)) => cx.say(format!("{n} works. A connection took {} ms.", v["millis"])), _ => {} } }
            "save" => { let (id, go) = rest.split_once(' ').unwrap_or((rest, "")); if let Some(e) = error { cx.say(e); } else { self.edit = None; self.chosen = id.into(); if go == "go" { self.run_next = id.into(); } } self.fresh(cx); }
            "remove" => { if let Some(e) = error { cx.say(e); } self.chosen.clear(); self.fresh(cx); }
            "renew" => cx.say(error.unwrap_or("New connections take a new way now.".into())),
            "key" => match a { Answer::Json(v) => { let port = self.relay.as_ref().and_then(|r| r.port).unwrap_or(41877); cx.jobs.push((crate::shell::Tag { to: "vpn", what: "copy".into() }, Job::Copy(format!("Address: 127.0.0.1\nPort: {port}\nKind: SOCKS5\nUser: {rest}\nPassword: {}", v["key"].as_str().unwrap_or(""))))); cx.say("Copied. Paste it into the other program."); } _ => if let Some(e) = error { cx.say(e) } },
            "file" => if let (Answer::Json(v), Some(e)) = (a, &mut self.edit) { if let (Some(n), Some(t)) = (v["name"].as_str(), v["text"].as_str()) { if ui.typed(field("name")).is_empty() { ui.put(field("name"), n.rsplit_once('.').map_or(n, |n| n.0)); } e.file = Some((n.into(), t.into())); } } else if let Some(e) = error { cx.say(e); },
            "parts" => {
                if let Some(e) = &error { cx.say(e.clone()); } let Some(o) = &mut self.offer else { return }; if let Answer::Json(v) = a { if let Ok(l) = serde_json::from_value::<Vec<Part>>(v) { o.part = l.into_iter().find(|p| p.id == o.id); } }
                if let Some(p) = &o.part { if p.work.is_some() { o.began = true; } else if o.began { o.began = false; if p.here && p.error.is_empty() { cx.say(format!("{} is here.", p.name)); let then = o.then.clone(); self.offer = None; self.fresh(cx); match then { Then::Run(id) => self.run_next = id, Then::Every(id) => self.ways(cx, "keep", json!({ "Every": { "id": id, "on": true } })) } } } }
            }
            _ => { if let Some(e) = error { cx.say(e); } self.fresh(cx); }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let wait = self.all.iter().any(|p| p.waits()); let pace = if wait { 0.4 } else { 1.5 }; if wait { ui.again(0.2); } cx.every("vpn", "state", pace, || Job::Ways(json!("State"))); cx.every("vpn", "wire", pace, || Job::Ask(Request::Vpn)); cx.every("vpn", "exits", 600.0, || Job::Ways(json!("Exits")));
        if !self.run_next.is_empty() { if let Some(p) = self.all.iter().find(|p| p.id == self.run_next && !p.on).cloned() { if self.lacks(&p).is_none() || self.offer.is_none() { self.run_next.clear(); self.run(cx, &p, true); } } }
        ui.panel(at); if self.relay.is_none() { return; } let t = ui.t; let mut new = None; let list = r(at.x + 1.0, at.y + 1.0, at.w - 2.0, at.h - 2.0);
        ui.flow(id("vpn", 0), list, |ui, p| {
            let top = p.y; let mut p = r(p.x + 17.0, p.y + 14.0, p.w - 36.0, 1e6);
            if self.all.is_empty() {
                let c = p.cut_top(48.0); ui.text(c, "Choose the way your apps take", 17.0, t.ink, B, AL); let n = ((p.w + 12.0) / 262.0).floor().clamp(1.0, 4.0) as usize;
                for (i, w) in WHAT.iter().enumerate() { let c = r(p.x, p.y + (i / n) as f32 * 162.0, p.w, 150.0).col(i % n, n, 12.0); let hit = ui.spot(id("start way", w.0), c, w.1, 10.0, t.bar, t.raise); ui.rect(c, 0, if hit.over { t.hair2 } else { t.hair }, 10.0); ui.art(&format!("logo/{}", w.3), r(c.x + 16.0, c.y + 16.0, 34.0, 34.0)); ui.text(r(c.x + 16.0, c.y + 60.0, c.w - 32.0, 20.0), w.1, 14.0, t.ink, B, AL); ui.para(r(c.x + 16.0, c.y + 82.0, c.w - 32.0, 0.0), w.2, 12.5, t.soft); if hit.click { new = Some((None, w.0.to_string())); } } p.cut_top(WHAT.len().div_ceil(n) as f32 * 162.0); return p.y - top;
            }
            let c = p.cut_top(34.0); ui.word(r(c.x, c.y, 34.0, c.h), "Add", 13.0, t.soft); let mut x = c.x + 36.0; for w in &WHAT { let wide = wide(w.1, 13.0, W) + 44.0; let q = r(x, c.y, wide, 32.0); if ui.spot(id("add way", w.0), q, w.1, 8.0, 0, t.raise).click { new = Some((None, w.0.to_string())); } ui.rect(q, 0, t.hair2, 8.0); ui.art(&format!("logo/{}", w.3), r(q.x + 9.0, q.y + 7.0, 18.0, 18.0)); ui.word(r(q.x + 34.0, q.y, wide - 34.0, q.h), w.1, 13.0, t.ink); x += wide + 6.0; } p.cut_top(14.0);
            let n = ((p.w + 12.0) / 290.0).floor().max(1.0) as usize; let l = self.all.clone(); let n = n.min(l.len().max(3));
            for (i, q) in l.iter().enumerate() { let c = r(p.x, p.y + (i / n) as f32 * 170.0, p.w, 158.0).col(i % n, n, 12.0); if let Some(e) = self.card(ui, cx, c, q) { new = Some(e); } } p.cut_top(l.len().div_ceil(n) as f32 * 170.0 + 6.0); self.apps(ui, cx, &mut p); p.y - top + 14.0
        });
        if let Some((p, kind)) = new { self.change(ui, p, &kind); } if self.offer.is_some() { self.offering(ui, cx); } else if self.edit.is_some() { self.editing(ui, cx); }
    }
    fn card(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, p: &Profile) -> Option<(Option<Profile>, String)> {
        let t = ui.t; let mut out = None; let on = p.id == self.chosen; let busy = self.busy.contains(&p.id); let wait = p.waits() || busy; if ui.spot_on(id("way", &p.id), c, &p.name, 11.0, t.bar, t.raise, on).click { self.chosen = p.id.clone(); } ui.rect(c, 0, if on { t.soft } else { t.hair2 }, 11.0); let c = c.inset(14.0, 12.0);
        ui.art(&format!("logo/{}", what(&p.kind).3), r(c.x, c.y + 1.0, 34.0, 34.0)); let g = r(c.right() - 30.0, c.y, 32.0, 32.0); if ui.spot(id("gear", &p.id), g, &format!("Settings of {}", p.name), 8.0, 0, t.grid).click { out = Some((Some(p.clone()), p.kind.clone())); } ui.sign("gear", g.x + 8.0, g.y + 8.0, 16.0, t.soft); let mut w = c.w - 82.0;
        if p.kind == "Tor" && p.exit.len() == 2 { ui.place(&p.exit.to_uppercase(), c.right() - 62.0, g.mid(), 24.0); w -= 32.0; } ui.text(r(c.x + 46.0, c.y, w, 19.0), &p.name, 14.0, t.ink, B, AL); ui.word(r(c.x + 46.0, c.y + 18.0, w, 18.0), &p.face(), 12.0, t.soft);
        let says = if !p.error.is_empty() { p.error.clone() } else if busy && !p.on { "One moment…".into() } else if p.waits() { format!("{}, {:.0} s", if p.says.is_empty() { "Starting" } else { &p.says }, cx.now - self.since.get(&p.id).unwrap_or(&cx.now)) } else if p.on { "Connected".into() } else { "Off".into() }; let ink = if !p.error.is_empty() { t.bad } else if p.on && !wait { t.kinds[3] } else if wait { t.fresh } else { t.faint };
        ui.dot(c.x + 4.0, c.y + 59.0, 8.0, ink); let hit = ui.hit_as(id("way says", &p.id), r(c.x, c.y + 48.0, c.w, 22.0), 1); if hit.over && says.len() > 36 { ui.tip(&[(says.clone(), 0, false)]); } if hit.click { self.chosen = p.id.clone(); } ui.word(r(c.x + 16.0, c.y + 48.0, c.w - 16.0, 22.0), &says, 13.0, if p.error.is_empty() { t.body } else { t.bad }); if p.on && wait { ui.meter(r(c.x, c.y + 78.0, c.w, 4.0), p.percent / 100.0, t.rx); }
        let ready = !p.tunnel() || cx.counted(); let off = busy || !p.on && !ready; let words = if p.on { if wait { "Stop" } else { "Disconnect" } } else { "Connect" }; if ui.press(id("way go", &p.id), r(c.x, c.low() - 34.0, c.w, 34.0), words, if p.on { "pause" } else { "play" }, if off { How::Off } else if p.on { How::Plain } else { How::Main }) { self.run(cx, p, !p.on); } out
    }
    /// The apps of the chosen one.
    fn apps(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let Some(w) = self.all.iter().find(|p| p.id == self.chosen).cloned() else { return }; let mut bar = p.cut_top(48.0); let mut some = everyone(cx); let there: HashSet<&str> = some.iter().map(|a| a.app.as_str()).collect(); let more: Vec<_> = w.apps.iter().filter(|a| !there.contains(a.as_str())).map(|k| Some1 { app: k.clone(), title: k.rsplit('\\').next().unwrap_or(k).into(), path: k.clone(), idle: true, ..Default::default() }).collect(); some.extend(more);
        let keep = "Select none"; let c = bar.cut_right(Ui::press_width(keep, "")); bar.cut_right(10.0); let q = ui.find_r(id("vpn find", 0), &mut bar, "Find an app", 240.0); let mut some: Vec<Some1> = some.into_iter().filter(|a| fits(a, &q)).collect(); some.sort_by_key(|a| !w.apps.contains(&a.app)); let left = some.iter().any(|a| !w.apps.contains(&a.app));
        if !some.is_empty() && ui.press(id("vpn every", 0), r(c.x, c.mid() - 16.0, c.w, 32.0), if left { "Select all" } else { keep }, "", How::Plain) { let mut n = w.apps.clone(); for a in &some { if left { n.insert(a.app.clone()); } else { n.remove(&a.app); } } self.keep(cx, &w, w.only, n); }
        let words = ["Only chosen apps", "All except chosen"]; let modes = Ui::pick_width(&words); let head = format!("Apps for {}", w.name); let hw = wide(&head, 14.0, B) + 90.0; let c = bar.cut_left((bar.w - modes - 10.0).min(hw).max(60.0)); ui.title(c, &head, &format!("{} chosen", w.apps.len())); bar.cut_left(8.0); if let Some(i) = ui.pick_l("vpn mode", &mut bar, &words, !w.only as usize) { self.keep(cx, &w, i == 0, w.apps.clone()); }
        let n = self.exits.get(&w.exit.to_uppercase()).copied().unwrap_or(0); if w.kind == "Tor" && !w.exit.is_empty() && !self.exits.is_empty() && n < FEW {
            let land = name_of(&w.exit.to_uppercase()).to_string(); let c = p.cut_top(52.0); p.cut_top(12.0); ui.rect(c, t.bar, t.hair2, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); if ui.press_r(id("any land", 0), &mut b, "Use any country", "", How::Main) { self.ways(cx, "keep", json!({ "Save": { "id": w.id, "name": w.name, "kind": "Tor", "host": "", "port": 0, "user": "", "password": null, "exit": "" } })); } ui.word(b, &if n > 0 { format!("Only {n} volunteers let Tor traffic out in {land} now, so this may take minutes or fail.") } else { format!("Nobody lets Tor traffic out in {land} now, so this can not work.") }, 14.0, t.ink);
        } else if w.tunnel() && !cx.counted() { needs(ui, cx, p, TIGHT); } else if w.ready() && w.only && w.apps.is_empty() { let c = p.cut_top(48.0); p.cut_top(12.0); ui.rect(c, t.bar, t.hair2, 9.0); ui.word(c.inset(16.0, 0.0), "Connected, but no app uses it yet. Choose some here.", 14.0, t.ink); }
        if some.is_empty() { ui.none(*p, "No app has this name."); p.cut_top(50.0); return; } let n = cols(p.w); let mut turn = None;
        for (i, a) in some.iter().enumerate() {
            let c = tile(*p, i, n); if !ui.seen(c) { continue; } let on = w.apps.contains(&a.app); let through = on == w.only; let leak = through && w.on && w.kind != "Wire" && !(w.every && w.error.is_empty()) && around(cx, &a.app); if ui.spot_on(id("vpn app", &a.app), c, &a.title, 9.0, if through { t.chosen } else { t.bar }, t.raise, on).click { turn = Some(a.app.clone()); } ui.rect(c, 0, if through { t.hair2 } else { t.hair }, 9.0);
            cx.icon(ui, &a.path, c.x + 14.0, c.mid(), 30.0); ui.word(r(c.x + 56.0, c.y + 11.0, c.w - 96.0, 20.0), &a.title, 14.0, t.ink); ui.word(r(c.x + 56.0, c.y + 32.0, c.w - 96.0, 18.0), if through { if leak { "Some goes around it" } else if w.ready() { "Goes through it" } else { "Will go through it" } } else if a.idle { "Not running" } else { "Normal connection" }, 12.0, if leak { t.fresh } else { t.soft });
            let b = r(c.right() - 32.0, (c.mid() - 9.0).round(), 18.0, 18.0); ui.rect(b, if on { t.ink } else { 0 }, if on { t.ink } else { t.faint }, 5.0); if on { ui.sign("check", b.x + 3.0, b.y + 3.0, 12.0, t.page); }
        }
        p.cut_top(some.len().div_ceil(n) as f32 * (TILE + 10.0)); if let Some(a) = turn { let mut n = w.apps.clone(); if !n.remove(&a) { n.insert(a); } self.keep(cx, &w, w.only, n); }
    }
    /// A window in the middle. True: it was closed from outside.
    fn over(ui: &mut Ui, w: f32, h: f32) -> (R, bool) { ui.still_fields(0); let all = r(0.0, 0.0, ui.size.0, ui.size.1); ui.layer(all); ui.rect(all, if ui.t.dark { 0x8000_0000 } else { 0x3800_0000 }, 0, 0.0); let out = ui.cover(id("asker out", 0), all).click || ui.esc; let c = all.centre(w, h.min(all.h - 20.0)); let c = r(c.x.round(), c.y.round(), c.w, c.h); ui.cover(id("asker", 0), c); ui.panel(c); (c, out) }
    fn editing(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let t = ui.t; let e = self.edit.as_ref().unwrap(); let kind = e.kind.clone(); let w = what(&kind); let expert = e.p.is_some() && kind != "Wire"; let rows = match kind.as_str() { "Tor" | "Wire" => 2, "Socks4" | "Ovpn" => 3, _ => 3 }; let h = 132.0 + rows as f32 * 68.0 + if expert { if e.more { 40.0 + 3.0 * 58.0 } else { 40.0 } } else { 0.0 } + 60.0;
        let (c, out) = Vpn::over(ui, 540.0, h); let mut p = c.inset(24.0, 20.0); let mut e = self.edit.take().unwrap(); let mut close = out && !e.list; if out && e.list { e.list = false; } let head = p.cut_top(40.0); ui.art(&format!("logo/{}", w.3), r(head.x, head.y, 32.0, 32.0)); ui.text(r(head.x + 46.0, head.y, head.w - 46.0, 32.0), &e.p.as_ref().map_or_else(|| format!("New {} profile", w.1), |p| p.name.clone()), 18.0, t.ink, B, AL); let c = p.cut_top(50.0); ui.para(c, w.2, 13.0, t.soft);
        let hint_name = w.1; let mut line = |ui: &mut Ui, l: &[(&str, &str, &str, bool)]| { let c = p.cut_top(68.0); let n = l.len(); for (i, (key, name, hint, secret)) in l.iter().enumerate() { let q = if n == 1 { c } else if *key == "port" { r(c.right() - 120.0, c.y, 120.0, c.h) } else if *key == "host" { r(c.x, c.y, c.w - 134.0, c.h) } else { c.col(i, n, 14.0) }; ui.word(r(q.x, q.y, q.w, 20.0), name, 13.0, t.soft); if !key.is_empty() { ui.field(field(key), r(q.x, q.y + 22.0, q.w, 36.0), hint, *secret); } } r(c.x, c.y + 22.0, c.w, 36.0) };
        let pass = if e.p.as_ref().is_some_and(|p| p.has_password) { "Stays as it is" } else { "" }; line(ui, &[("name", "Name", hint_name, false)]); let mut choose = None;
        match kind.as_str() {
            "Tor" => { choose = Some(line(ui, &[("", "Come out in this country", "", false)])); }
            "Wire" | "Ovpn" => { let c = line(ui, &[("", "File", "", false)]); let b = if kind == "Wire" { "Choose .conf file" } else { "Choose .ovpn file" }; let w = Ui::press_width(b, ""); if ui.press(id("file", 0), r(c.x, c.y, w, c.h), b, "", How::Plain) { cx.job("vpn", "file", Job::File(if kind == "Wire" { vec!["conf"] } else { vec!["ovpn", "conf"] })); } ui.word(r(c.x + w + 14.0, c.y, c.w - w - 14.0, c.h), e.file.as_ref().map_or(if e.p.is_some() { "Stays as it is" } else { "No file yet" }, |f| &f.0), 13.0, t.soft); if kind == "Ovpn" { line(ui, &[("user", "User, if it wants one", "", false), ("pass", "Password", pass, true)]); } }
            k => { line(ui, &[("host", "Address", "proxy.example", false), ("port", "Port", "", false)]); if k == "Socks4" { line(ui, &[("user", "User, if it wants one", "", false)]); } else { line(ui, &[("user", "User, if it wants one", "", false), ("pass", "Password", pass, true)]); } }
        }
        if let (true, Some(q)) = (expert, e.p.clone()) {
            let q = self.all.iter().find(|p| p.id == q.id).cloned().unwrap_or(q); let c = p.cut_top(40.0); let hit = ui.spot(id("experts", 0), r(c.x - 6.0, c.y + 3.0, 130.0, 30.0), "For experts", 7.0, 0, t.raise); ui.sign(if e.more { "down" } else { "right" }, c.x, c.y + 12.0, 12.0, t.soft); ui.word(r(c.x + 20.0, c.y + 3.0, 110.0, 30.0), "For experts", 13.0, t.soft); if hit.click { e.more = !e.more; }
            if e.more { let system = self.relay.as_ref().is_some_and(|r| r.system); let fyre = self.relay.as_ref().is_some_and(|r| r.fyre); for (i, (a, b)) in [("Browsers and ordinary apps", "Through the proxy setting of Windows, for all profiles. Leave it on."), ("Apps that ignore proxies", "With the free program ProxiFyre. Calls and games may stop working."), ("Use Proxifier instead", "Or a similar program. Leave out whoisthere.exe and tor.exe there.")].into_iter().enumerate() {
                let c = p.cut_top(58.0); ui.line(c.x, c.y, c.w); ui.word(r(c.x, c.y + 9.0, c.w - 120.0, 20.0), a, 14.0, t.ink); ui.word(r(c.x, c.y + 29.0, c.w - 60.0, 18.0), b, 12.0, t.soft); match i { 0 => if ui.toggle(id("relay system", 0), c.right(), c.mid(), system, true, a) { self.ways(cx, "keep", json!({ "System": { "on": !system } })); }, 1 => if ui.toggle(id("relay every", 0), c.right(), c.mid(), q.every, true, a) { if !q.every && !fyre { return self.get(cx, "Fyre", Then::Every(q.id)); } self.ways(cx, "keep", json!({ "Every": { "id": q.id, "on": !q.every } })); }, _ => { let w = Ui::press_width("Copy login", ""); if ui.press(id("login", 0), r(c.right() - w, c.mid() - 16.0, w, 32.0), "Copy login", "", How::Plain) { self.ways(cx, format!("key {}", q.id), json!("Key")); } } }
            } }
        }
        // The lowest row
        let mut b = p.cut_low(36.0); let new = e.p.is_none(); let mut save = ui.press_r(id("save way", 0), &mut b, if new { "Save and connect" } else { "Save" }, "", How::Main); if ui.enter && !e.list { save = true; }
        if let Some(q) = &e.p { let now = self.all.iter().find(|p| p.id == q.id).cloned().unwrap_or(q.clone());
            if ui.press_l(id("remove way", 0), &mut b, if e.sure { "Remove it now?" } else { "Remove" }, "", if e.sure { How::Red } else { How::Plain }) { if e.sure { if kind == "Wire" { cx.ask("vpn", "remove", Request::VpnProfile { id: q.id.clone(), name: String::new(), text: String::new() }); } else { self.ways(cx, "remove", json!({ "Remove": { "id": q.id } })); } close = true; } else { e.sure = true; } }
            if kind != "Wire" && (now.percent >= 100.0 || !matches!(kind.as_str(), "Tor" | "Ovpn")) && ui.press_l(id("test way", 0), &mut b, if e.testing { "Testing…" } else { "Test" }, "", if e.testing { How::Off } else { How::Plain }) { e.testing = true; self.ways(cx, format!("test {}", q.id), json!({ "Test": { "id": q.id } })); }
            if kind == "Tor" && now.ready() && ui.press_l(id("renew", 0), &mut b, "New identity", "", How::Plain) { self.ways(cx, "renew", json!({ "Renew": { "id": q.id } })); }
        }
        if let Some(c) = choose { self.countries(ui, c, &mut e); } ui.close();
        if save {
            let get = |k: &str| ui.typed(field(k)); let name = get("name"); let tag = format!("save {} {}", e.id, if new { "go" } else { "" });
            if kind == "Wire" { match &e.file { Some(f) => cx.ask("vpn", tag, Request::VpnProfile { id: e.id.clone(), name, text: f.1.clone() }), None if new => cx.say("Choose a WireGuard file first."), None if e.p.as_ref().is_some_and(|p| p.name != name) => cx.say("Choose the file again to change this profile."), None => close = true } }
            else { let (user, pass) = (get("user"), get("pass")); let password = if !pass.is_empty() { json!(pass) } else if !new && !user.is_empty() { Value::Null } else { json!("") }; let tor = kind == "Tor"; self.ways(cx, tag, json!({ "Save": { "id": e.id, "name": if name.is_empty() && tor { "Tor".into() } else { name }, "kind": kind, "host": get("host"), "port": get("port").trim().parse::<u16>().unwrap_or(w.4), "user": user, "password": password, "exit": if tor { e.exit.clone() } else { String::new() }, "file": e.file.as_ref().map(|f| f.1.clone()) } })); }
        }
        if !close { self.edit = Some(e); }
    }
    /// A list that opens: every country where Tor lets traffic out.
    fn countries(&mut self, ui: &mut Ui, c: R, e: &mut Edit) {
        let t = ui.t; let hit = ui.spot(id("land drop", 0), c, "Country", 8.0, t.bar, t.raise); ui.rect(c, 0, if e.list { t.soft } else { t.hair2 }, 8.0); if e.exit.is_empty() { ui.sign("map", c.x + 13.0, c.mid() - 9.0, 18.0, t.ink); } else { ui.place(&e.exit, c.x + 11.0, c.mid(), 22.0); } ui.word(r(c.x + 44.0, c.y, c.w - 80.0, c.h), if e.exit.is_empty() { "Any country" } else { name_of(&e.exit) }, 14.0, t.ink); ui.sign("down", c.right() - 25.0, c.mid() - 6.0, 12.0, t.soft); if hit.click { e.list = !e.list; } if !e.list { return; }
        let mut l: Vec<(String, u64)> = self.exits.iter().map(|(k, n)| (k.clone(), *n)).collect(); l.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); if !e.exit.is_empty() && !l.iter().any(|x| x.0 == e.exit) { l.insert(0, (e.exit.clone(), 0)); } l.insert(0, (String::new(), 0));
        let h = (l.len() as f32 * 38.0 + 12.0).min(286.0).min(ui.size.1 - c.low() - 14.0); let at = r(c.x, c.low() + 6.0, c.w, h); ui.layer(at); ui.rect(at, t.raise, t.hair2, 10.0); ui.cover(id("land list", 0), at); let mut pick = None;
        ui.scroll(id("land scroll", 0), at.inset(6.0, 6.0), l.len() as f32 * 38.0, |ui, q| for (i, (k, n)) in l.iter().enumerate() { let q = r(q.x, q.y + i as f32 * 38.0, q.w - 8.0, 37.0); if !ui.seen(q) { continue; } let name = if k.is_empty() { "Any country" } else { name_of(k) }; if ui.spot(id("land", k), q, name, 7.0, if *k == e.exit { t.chosen } else { 0 }, t.grid).click { pick = Some(k.clone()); } if k.is_empty() { ui.sign("map", q.x + 10.0, q.mid() - 9.0, 18.0, t.ink); } else { ui.place(k, q.x + 8.0, q.mid(), 22.0); } ui.word(r(q.x + 42.0, q.y, q.w - 200.0, q.h), name, 14.0, t.ink); ui.text(r(q.right() - 160.0, q.y, 150.0, q.h), &if k.is_empty() { "fastest".into() } else if *n == 0 { "no exits now".into() } else if *n < FEW { format!("{n} exits, often fails") } else { format!("{n} exits") }, 12.0, t.soft, W, AR); });
        ui.close(); if let Some(k) = pick { e.exit = k; e.list = false; }
    }
    /// Nothing is fetched before the person has seen what it is and agreed.
    fn offering(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let t = ui.t; let o = self.offer.as_ref().unwrap(); let Some(p) = o.part.clone() else { return }; let id0 = o.id; let know = match id0 { "Fyre" => "Two such programs or a second VPN can get in each other’s way, so turn others off first. Names of websites are still looked up the normal way, and apps that run as administrator may go around it.", "Wire" => "It can not run beside another WireSock tunnel. You also need a .conf file from your provider or your own server.", "Ovpn" => "You also need an .ovpn file from your provider, company or own server.", _ => "" };
        if p.work.is_some() { ui.again(0.2); cx.every("vpn", "parts", 0.3, || Job::Ways(json!("Parts"))); }
        let official = p.official; let (c, mut shut) = Vpn::over(ui, 560.0, if !official { 330.0 } else if know.is_empty() { 374.0 } else { 460.0 }); let mut q = c.inset(24.0, 20.0); let head = q.cut_top(42.0); if id0 == "Fyre" { ui.rect(r(head.x, head.y, 32.0, 32.0), t.raise, 0, 8.0); ui.sign("apps", head.x + 7.0, head.y + 7.0, 18.0, t.ink); } else { ui.art(&format!("logo/{}", what(id0).3), r(head.x, head.y, 32.0, 32.0)); }
        ui.text(r(head.x + 46.0, head.y, head.w - 46.0, 32.0), &if p.here { p.name.clone() } else if official { format!("Get {}?", p.name) } else { format!("{} is not officially supported here", p.name) }, 18.0, t.ink, B, AL); let h = ui.para(q, &p.what, 13.0, t.soft); q.cut_top(h + 10.0);
        let mut row = |ui: &mut Ui, k: &str, v: &str| { ui.word(r(q.x, q.y, 120.0, 20.0), k, 13.0, t.soft); let h = ui.para(r(q.x + 128.0, q.y + 1.0, q.w - 128.0, 0.0), v, 13.0, t.ink); let y = q.y; q.cut_top(h.max(20.0) + 6.0); y }; row(ui, "Made by", &p.maker); let y = row(ui, "Licence", &p.licence); if official { row(ui, "Comes from", &format!("{}, {}", p.from, p.size)); row(ui, "What changes", &p.changes); row(ui, "Administrator", if p.admin { "Needed. Windows asks you itself." } else { "Not needed" }); }
        if ui.link(id("terms", 0), c.right() - 78.0, y, "Read it") { self.ways(cx, "terms", json!({ "Terms": id0 })); } if official && !know.is_empty() { q.cut_top(4.0); let h = ui.para(q, know, 13.0, t.soft); q.cut_top(h + 4.0); }
        let mut b = q.cut_low(36.0); q.cut_low(12.0); let done = p.here && p.work.is_none(); let s = match &p.work { Some(w) => if w.total > 0.0 { format!("{}, {} of {}", w.says, bytes(w.done), bytes(w.total)) } else { w.says.clone() }, None if !p.error.is_empty() => p.error.clone(), None if !official => "Its makers publish no version for this kind of computer, so there is none that could be trusted. The other kinds of profiles still work.".into(), None if done => if p.version.is_empty() { "It is here.".into() } else { format!("It is here, version {}.", p.version) }, None => "It is not part of PcPiper. Press Download, and the official file is fetched, checked, and used.".into() };
        let h = ui.para(q, &s, 13.0, if p.work.is_none() && !p.error.is_empty() { t.bad } else { t.ink }); q.cut_top(h + 8.0); let mut take = false;
        if let Some(w) = &p.work { ui.meter(r(q.x, q.y, q.w, 5.0), if w.total > 0.0 { w.done / w.total } else { 0.0 }, t.rx); shut |= ui.press_r(id("offer on", 0), &mut b, "Go on in the background", "", How::Plain); if w.total > 0.0 && ui.press_l(id("offer stop", 0), &mut b, "Stop", "", How::Plain) { self.ways(cx, "parts", json!("StopTake")); } }
        else if !official { shut |= ui.press_r(id("offer shut", 0), &mut b, "Close", "", How::Main); } else if done { shut |= ui.press_r(id("offer shut", 0), &mut b, "Close", "", How::Main); if p.ours { if ui.press_l(id("offer drop", 0), &mut b, "Remove", "", How::Plain) { self.ways(cx, "parts", json!({ "Drop": id0 })); } take = ui.press_l(id("offer new", 0), &mut b, "Get the newest", "", How::Plain); } }
        else { take = ui.press_r(id("offer take", 0), &mut b, if p.error.is_empty() { "Download" } else { "Try again" }, "", How::Main); shut |= ui.press_r(id("offer not", 0), &mut b, "Not now", "", How::Plain); } ui.close();
        if take { if let Some(o) = &mut self.offer { o.began = true; if let Some(p) = &mut o.part { p.error.clear(); p.work = Some(Work { says: "Starting".into(), ..Default::default() }); } } self.ways(cx, "parts", json!({ "Take": id0 })); } if shut { self.offer = None; }
    }
}
