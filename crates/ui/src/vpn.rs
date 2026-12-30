// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! VPN and proxies. Three things and no more: a profile, a button to connect it, and the apps that take it.
//! Everything that is rarely needed is in the window behind the gear of a profile.
use crate::{sorts, kit::*, scene::*, shell::{Answer, Cx, Job}, text::*, wall::{cols, everyone, fits, needs, tile, Some1, TILE}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, hash::{BuildHasher, Hasher}};
use whoisthere_model::{Reply, Request, VpnState};

/// Kind, name, about, logo, usual port.
const WHAT: [(&str, &str, &str, &str, u16); 8] = [
    ("Tor", "Tor", "Through three computers of volunteers. Slower, but nobody sees both you and the server.", "tor.png", 0),
    ("Wire", "WireGuard", "A .conf file from your provider or your own server. Also takes apps that ignore proxies.", "wire.png", 0),
    ("Ovpn", "OpenVPN", "An .ovpn file from your provider, company or own server.", "ovpn.png", 0),
    ("Card", "VPN on this PC", "A VPN that its own program has connected. Only the apps you choose take it.", "card.svg", 0),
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
struct Profile { id: String, name: String, kind: String, host: String, port: u16, user: String, has_password: bool, exit: String, only: bool, apps: HashSet<String>, every: bool, guard: bool, places: String, on: bool, percent: f64, says: String, error: String }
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
struct Edit { /** The name of the adapter. */ card: String, p: Option<Profile>, kind: String, id: String, exit: String, file: Option<(String, String)>, list: bool, sure: bool, more: bool, testing: bool }
/// A network card.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Card { name: String, what: String, on: bool }
#[derive(Clone, PartialEq)]
enum Then { Run(String), Every(String), /** Asked for in the installer. */ Next }
struct Offer { id: &'static str, part: Option<Part>, began: bool, then: Then }
#[derive(Default)]
pub struct Vpn { cards: Vec<Card>, relay: Option<Relay>, wire: VpnState, exits: HashMap<String, u64>, chosen: String, busy: HashSet<String>, since: HashMap<String, f64>, last: String, edit: Option<Edit>, offer: Option<Offer>, run_next: String, all: Vec<Profile>, free: Free, /** The servers stand below, also beside own profiles. */ free_open: bool, /** Each server by itself, not each country. */ free_each: bool, /** Only this kind. */ free_kind: usize, /** Signed in on the website. */ linked: bool, /** Helpers that were asked for in the installer, and when to look for the next one. */ wanted: Vec<&'static str>, later: f64, /** Which kind of app is shown. */ tab: usize }
/// Free servers that work.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Free { now: String, found: u64, done: u64, total: u64, good: Vec<Server>, when: i64, error: String }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Server { kind: String, host: String, port: u16, country: String, ms: u32, config: Option<String> }
/// The first that needs no other program, else the first.
fn quickest(l: &[Server]) -> Option<Server> { l.iter().filter(|s| s.config.is_none()).min_by_key(|s| s.ms).or(l.iter().min_by_key(|s| s.ms)).cloned() }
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
    /// What was chosen in the installer is fetched one after another. What is still to do is written down, so closing the window loses nothing.
    pub fn bring(&mut self, l: &Value) { self.wanted = l.as_array().map(|l| ["Tor", "Ovpn", "Wire"].into_iter().filter(|k| l.iter().any(|x| x == k)).collect()).unwrap_or_default(); }
    fn next(&mut self, cx: &mut Cx) { if !self.wanted.is_empty() { self.wanted.remove(0); } cx.save("wanted", &json!(self.wanted)); }
    fn change(&mut self, ui: &mut Ui, p: Option<Profile>, kind: &str) {
        let q = p.clone().unwrap_or_default(); ui.put(field("name"), &q.name); ui.put(field("host"), &q.host); ui.put(field("port"), &match if q.port > 0 { q.port } else { what(kind).4 } { 0 => String::new(), p => p.to_string() }); ui.put(field("user"), &q.user); ui.put(field("places"), &q.places); ui.put(field("pass"), "");
        ui.want(if !matches!(kind, "Tor" | "Wire" | "Ovpn" | "Card") && p.is_none() { field("host") } else { field("name") }); self.edit = Some(Edit { card: if kind == "Card" { q.host.clone() } else { String::new() }, id: p.as_ref().map_or_else(number, |p| p.id.clone()), exit: q.exit.to_uppercase(), p, kind: kind.into(), file: None, list: false, sure: false, more: false, testing: false });
    }

    pub fn got(&mut self, cx: &mut Cx, ui: &mut Ui, tag: &str, a: Answer) {
        let (key, rest) = tag.split_once(' ').unwrap_or((tag, "")); let error = match &a { Answer::Bad(e) => Some(e.clone()), Answer::Reply(Reply::Error(e)) => Some(e.clone()), _ => None };
        match &a { Answer::Json(v) if v["all"].is_array() => { self.relay = serde_json::from_value(v.clone()).ok(); self.gather(); } Answer::Reply(Reply::Vpn(v)) => { self.wire = v.clone(); self.gather(); } _ => {} }
        match key {
            "state" | "wire" => {}
            "free" => if let Answer::Json(v) = a { self.free = serde_json::from_value(v).unwrap_or_default(); } else if let Some(e) = error { cx.say(e); },
            "account" => if let Answer::Json(v) = a { self.linked = v["linked"] == true; },
            "cards" => if let Answer::Json(v) = a { self.cards = serde_json::from_value(v).unwrap_or_default(); },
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
                if let Some(e) = &error { cx.say(e.clone()); } let Some(o) = &mut self.offer else { return }; if let Answer::Json(v) = a { if let Ok(l) = serde_json::from_value::<Vec<Part>>(v) {
                    if matches!(o.then, Then::Next) && o.part.is_none() {
                        // Another one is still on its way, or this one is here already.
                        if l.iter().any(|p| p.work.is_some() && p.id != o.id) { self.offer = None; self.later = cx.now + 2.0; return; } if l.iter().any(|p| p.id == o.id && p.here && p.work.is_none()) { self.offer = None; return self.next(cx); }
                        // What is free and open was agreed to in the installer. WireSock has terms of its own, so its sheet waits for the person.
                        let go = o.id != "Wire" && l.iter().any(|p| p.id == o.id && p.official && p.work.is_none()); let id = o.id; self.next(cx); if go { self.ways(cx, "parts", json!({ "Take": id })); } let Some(o) = &mut self.offer else { return }; if go { o.began = true; } o.part = l.into_iter().find(|p| p.id == o.id); if let (true, Some(p)) = (go, &mut o.part) { p.error.clear(); p.work = Some(Work { says: "Starting".into(), ..Default::default() }); } return;
                    } o.part = l.into_iter().find(|p| p.id == o.id); } }
                if let Some(p) = &o.part { if p.work.is_some() { o.began = true; } else if o.began { o.began = false; if p.here && p.error.is_empty() { cx.say(format!("{} is here.", p.name)); let then = o.then.clone(); self.offer = None; self.fresh(cx); match then { Then::Run(id) => self.run_next = id, Then::Every(id) => self.ways(cx, "keep", json!({ "Every": { "id": id, "on": true } })), Then::Next => {} } } } }
            }
            _ => { if let Some(e) = error { cx.say(e); } self.fresh(cx); }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let wait = self.all.iter().any(|p| p.waits()); let pace = if wait { 0.4 } else { 1.5 }; if wait { ui.again(0.2); } cx.every("vpn", "state", pace, || Job::Ways(json!("State"))); cx.every("vpn", "wire", pace, || Job::Ask(Request::Vpn)); cx.every("vpn", "exits", 600.0, || Job::Ways(json!("Exits")));
        cx.every("vpn", "account", 3.0, || Job::Tool(json!({ "account": null }))); if let Some(id) = self.wanted.first().copied().filter(|_| self.offer.is_none() && self.edit.is_none() && self.relay.is_some() && cx.now > self.later) { self.get(cx, id, Then::Next); }
        if !self.run_next.is_empty() { if let Some(p) = self.all.iter().find(|p| p.id == self.run_next && !p.on).cloned() { if self.lacks(&p).is_none() || self.offer.is_none() { self.run_next.clear(); self.run(cx, &p, true); } } }
        ui.panel(at); if self.relay.is_none() { return ui.loads(at, "Looking for your ways out"); } let t = ui.t; let mut new = None; let list = r(at.x + 1.0, at.y + 1.0, at.w - 2.0, at.h - 2.0);
        ui.flow(id("vpn", 0), list, |ui, p| {
            let top = p.y; let mut p = r(p.x + 17.0, p.y + 14.0, p.w - 36.0, 1e6);
            if self.all.is_empty() {
                self.free(ui, cx, &mut p, true); let c = p.cut_top(48.0); ui.text(c, "Or bring your own", 17.0, t.ink, B, AL); let n = ((p.w + 12.0) / 262.0).floor().clamp(1.0, 4.0) as usize;
                for (i, w) in WHAT.iter().enumerate() { let c = r(p.x, p.y + (i / n) as f32 * 162.0, p.w, 150.0).col(i % n, n, 12.0); let hit = ui.spot(id("start way", w.0), c, w.1, 10.0, t.inner(), t.raise); ui.rect(c, 0, if hit.over { t.hair2 } else { t.hair }, 10.0); ui.art(&format!("logo/{}", w.3), r(c.x + 16.0, c.y + 16.0, 34.0, 34.0)); ui.text(r(c.x + 16.0, c.y + 60.0, c.w - 32.0, 20.0), w.1, 14.0, t.ink, B, AL); ui.para(r(c.x + 16.0, c.y + 82.0, c.w - 32.0, 0.0), w.2, 12.5, t.soft); if hit.click { new = Some((None, w.0.to_string())); } } p.cut_top(WHAT.len().div_ceil(n) as f32 * 162.0); return p.y - top;
            }
            let c = p.cut_top(34.0); ui.word(r(c.x, c.y, 34.0, c.h), "Add", 13.0, t.soft); let mut x = c.x + 36.0; for w in &WHAT { let wide = wide(w.1, 13.0, W) + 44.0; let q = r(x, c.y, wide, 32.0); if ui.spot(id("add way", w.0), q, w.1, 8.0, 0, t.raise).click { new = Some((None, w.0.to_string())); } ui.rect(q, 0, t.hair2, 8.0); ui.art(&format!("logo/{}", w.3), r(q.x + 9.0, q.y + 7.0, 18.0, 18.0)); ui.word(r(q.x + 34.0, q.y, wide - 34.0, q.h), w.1, 13.0, t.ink); x += wide + 6.0; } p.cut_top(14.0);
            let n = ((p.w + 12.0) / 290.0).floor().max(1.0) as usize; let l = self.all.clone(); let n = n.min(l.len().max(3));
            for (i, q) in l.iter().enumerate() { let c = r(p.x, p.y + (i / n) as f32 * 170.0, p.w, 158.0).col(i % n, n, 12.0); if let Some(e) = self.card(ui, cx, c, q) { new = Some(e); } } p.cut_top(l.len().div_ceil(n) as f32 * 170.0); self.free(ui, cx, &mut p, false); self.apps(ui, cx, &mut p); p.y - top + 14.0
        });
        if let Some((p, kind)) = new { self.change(ui, p, &kind); } if self.offer.is_some() { self.offering(ui, cx); } else if self.edit.is_some() { self.editing(ui, cx); }
    }
    fn card(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, p: &Profile) -> Option<(Option<Profile>, String)> {
        let t = ui.t; let mut out = None; let on = p.id == self.chosen; let busy = self.busy.contains(&p.id); let wait = p.waits() || busy; let hit = ui.spot_on(id("way", &p.id), c, &p.name, 11.0, t.inner(), t.raise, on); if hit.click { self.chosen = p.id.clone(); } if hit.right { out = Some((Some(p.clone()), p.kind.clone())); } ui.rect(c, 0, if on { t.soft } else { t.hair2 }, 11.0); let c = c.inset(14.0, 12.0);
        ui.art(&format!("logo/{}", what(&p.kind).3), r(c.x, c.y + 1.0, 34.0, 34.0)); let g = r(c.right() - 30.0, c.y, 32.0, 32.0); if ui.spot(id("gear", &p.id), g, &format!("Settings of {}", p.name), 8.0, 0, t.grid).click { out = Some((Some(p.clone()), p.kind.clone())); } ui.sign("gear", g.x + 8.0, g.y + 8.0, 16.0, t.soft); let mut w = c.w - 82.0;
        if p.kind == "Tor" && p.exit.len() == 2 { ui.place(&p.exit.to_uppercase(), c.right() - 62.0, g.mid(), 24.0); w -= 32.0; } ui.text(r(c.x + 46.0, c.y, w, 19.0), &p.name, 14.0, t.ink, B, AL); ui.word(r(c.x + 46.0, c.y + 18.0, w, 18.0), &p.face(), 12.0, t.soft);
        let says = if !p.error.is_empty() { p.error.clone() } else if busy && !p.on { "One moment…".into() } else if p.waits() { format!("{}, {:.0} s", if p.says.is_empty() { "Starting" } else { &p.says }, cx.now - self.since.get(&p.id).unwrap_or(&cx.now)) } else if p.on { "Connected".into() } else { "Off".into() }; let ink = if !p.error.is_empty() { t.bad } else if p.on && !wait { t.kinds[3] } else if wait { t.fresh } else { t.faint };
        ui.dot(c.x + 4.0, c.y + 59.0, 8.0, ink); let hit = ui.hit_as(id("way says", &p.id), r(c.x, c.y + 48.0, c.w, 22.0), 1); if hit.over && says.len() > 36 { ui.tip(&[(says.clone(), 0, false)]); } if hit.click { self.chosen = p.id.clone(); } ui.word(r(c.x + 16.0, c.y + 48.0, c.w - 16.0, 22.0), &says, 13.0, if p.error.is_empty() { t.body } else { t.bad }); if p.on && wait { ui.meter(r(c.x, c.y + 78.0, c.w, 4.0), p.percent / 100.0, t.rx); }
        let ready = !p.tunnel() || cx.counted(); let off = busy || !p.on && !ready; let words = if p.on { if wait { "Stop" } else { "Disconnect" } } else { "Connect" }; if ui.press(id("way go", &p.id), r(c.x, c.low() - 34.0, c.w, 34.0), words, if p.on { "pause" } else { "play" }, if off { How::Off } else if p.on { How::Plain } else { How::Main }) { self.run(cx, p, !p.on); } out
    }
    pub fn each(&mut self) { (self.free_open, self.free_each) = (true, true); }
    /// Free servers. Whoever is signed in finds the tested ones of the website here at once, country by country. `whole`: there is no profile yet, so this is the first thing on the page.
    fn free(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, whole: bool) {
        const KINDS: [(&str, &str); 5] = [("", "All"), ("Ovpn", "OpenVPN"), ("Socks", "SOCKS5"), ("Socks4", "SOCKS4"), ("Http", "HTTP")];
        let t = ui.t; let small = p.w < 760.0; let run = matches!(self.free.now.as_str(), "lists" | "tests"); let gets = self.free.now == "site" || self.linked && cx.waits("vpn", "free"); let some = !self.free.good.is_empty(); let open = self.linked && (whole || self.free_open);
        if self.linked { cx.every("vpn", "free", if run || gets { 0.5 } else if some { 30.0 } else { 3.0 }, || Job::Ways(json!({ "Free": "State" }))); if run || gets { ui.again(0.5); } }
        let mut lands: Vec<(String, Vec<Server>)> = vec![]; { let mut l = self.free.good.clone(); l.sort_by_key(|s| s.ms); for s in l { match lands.iter_mut().find(|x| x.0 == s.country) { Some(x) => x.1.push(s), None => lands.push((s.country.clone(), vec![s])) } } }
        // The band that nobody overlooks: what it is, and one button.
        let c = p.cut_top(if whole { 112.0 } else { 84.0 }); ui.rect(c, t.lit(), t.rx, 12.0); let mut b = c.inset(20.0, 0.0); let y = c.mid(); ui.dot(b.x + 26.0, y, 52.0, t.fill()); ui.sign("vpn", b.x + 13.0, y - 13.0, 26.0, t.on_fill()); b.cut_left(70.0);
        if !self.linked { if ui.press_r(id("free sign", 0), &mut b, if small { "Sign in" } else { "Sign in and use them" }, "open", How::Main) { cx.signup = true; } }
        else if run { if ui.press_r(id("free find", 0), &mut b, "Stop", "", How::Plain) { self.ways(cx, "free", json!({ "Free": "Stop" })); } }
        else if some { if ui.press_r(id("free best", 0), &mut b, if small { "Connect" } else { "Connect the fastest" }, "play", How::Main) { if let Some(s) = quickest(&self.free.good) { self.take(cx, &s, true); } } if !whole && ui.press_r(id("free open", 0), &mut b, if self.free_open { "Hide" } else { "Show all" }, "", How::Plain) { self.free_open = !self.free_open; } }
        else if !gets && ui.press_r(id("free find", 1), &mut b, "Search public lists", "", How::Main) { self.free_open = true; self.ways(cx, "free", json!({ "Free": "Find" })); }
        // Large flags of where they stand, or the kinds that are waiting.
        if !small { let l: Vec<String> = if self.linked { lands.iter().filter(|x| x.0.len() == 2).map(|x| x.0.clone()).take(6).collect() } else { vec![] }; let wide = if self.linked { l.len() as f32 * 44.0 } else { 176.0 }; if b.w > wide + 380.0 { let q = b.cut_right(wide + 14.0); for (i, l) in l.iter().enumerate() { ui.place(l, q.x + i as f32 * 44.0, y, 36.0); } if !self.linked { for (i, k) in ["Ovpn", "Socks", "Socks4", "Http"].iter().enumerate() { ui.art(&format!("logo/{}", what(k).3), r(q.x + i as f32 * 44.0, y - 17.0, 34.0, 34.0)); } } } }
        let f = &self.free; let say = if !self.linked { "Already tested, from many countries. Yours as soon as you sign in, no searching.".into() } else if f.now == "tests" { format!("Trying {} of {}, {} work", f.done, f.total, f.good.len()) } else if run { "Looking through public lists".into() } else if some { format!("{} server{} in {} countr{}, ready to connect", f.good.len(), if f.good.len() == 1 { "" } else { "s" }, lands.len(), if lands.len() == 1 { "y" } else { "ies" }) } else if gets { "Getting your list".into() } else if !f.error.is_empty() { f.error.clone() } else { "None of them works now. Try again in a few minutes.".into() };
        ui.text(r(b.x, y - 25.0, b.w, 28.0), "Free VPN servers", 21.0, t.ink, B, AL); ui.word(r(b.x, y + 5.0, b.w, 20.0), &say, 13.5, t.body); if run { ui.meter(r(c.x + 14.0, c.low() - 8.0, c.w - 28.0, 4.0), f.done as f64 / f.total.max(1) as f64, t.rx); } p.cut_top(12.0);
        if !open { return; } if !some { if gets { let c = p.cut_top(120.0); ui.loads(c, "Getting your list"); p.cut_top(8.0); } return; }
        // Which kind, and whether by country or one by one.
        let kinds: Vec<_> = KINDS.iter().enumerate().filter(|(i, k)| *i == 0 || f.good.iter().any(|s| s.kind == k.0)).collect(); let at = kinds.iter().position(|k| k.0 == self.free_kind).unwrap_or(0); let kind = kinds[at].1.0; let mut c = p.cut_top(40.0);
        if let Some(i) = ui.pick_l("free kind", &mut c, &kinds.iter().map(|k| k.1.1).collect::<Vec<_>>(), at) { self.free_kind = kinds[i].0; } if let Some(i) = ui.pick_r("free each", &mut c, &["Countries", "Servers"], self.free_each as usize) { self.free_each = i == 1; }
        if !run && c.w > 150.0 && ui.press_r(id("free find", 2), &mut c, "Look again", "", How::Plain) { self.ways(cx, "free", json!({ "Free": "Find" })); } p.cut_top(8.0);
        for l in &mut lands { l.1.retain(|s| kind.is_empty() || s.kind == kind); } lands.retain(|l| !l.1.is_empty()); lands.sort_by_key(|l| quickest(&l.1).map(|s| s.ms)); let (mut pick, mut save, mut over) = (None, None, false);
        if !self.free_each {
            let n = ((p.w + 10.0) / 270.0).floor().max(1.0) as usize;
            for (i, (land, l)) in lands.iter().enumerate() {
                let c = r(p.x, p.y + (i / n) as f32 * 80.0, p.w, 70.0).col(i % n, n, 10.0); let name = if land.is_empty() { "Unknown country" } else { name_of(land) }; let hit = ui.spot(id("free land", land), c, &format!("Connect the fastest in {name}"), 10.0, t.inner(), t.raise); ui.rect(c, 0, if hit.over { t.rx } else { t.hair2 }, 10.0); let best = quickest(l).unwrap_or_else(|| l[0].clone());
                // Large the kind it would connect with, the flag no larger than the name beside it.
                ui.art(&format!("logo/{}", what(&best.kind).3), r(c.x + 16.0, c.mid() - 18.0, 36.0, 36.0)); ui.place(land, c.x + 68.0, c.y + 24.5, 18.0); ui.text(r(c.x + 93.0, c.y + 14.0, c.w - 137.0, 21.0), name, 14.5, t.ink, B, AL); ui.word(r(c.x + 68.0, c.y + 36.0, c.w - 112.0, 19.0), &format!("{} server{}, {} ms", l.len(), if l.len() == 1 { "" } else { "s" }, best.ms), 12.5, t.soft); if hit.click { pick = Some(best); } ui.sign("play", c.right() - 34.0, c.mid() - 9.0, 18.0, if hit.over { t.rx } else { t.soft });
            } p.cut_top(lands.len().div_ceil(n) as f32 * 80.0);
        } else {
            let mut good: Vec<Server> = lands.into_iter().flat_map(|l| l.1).collect(); good.sort_by_key(|s| s.ms); let n = ((p.w + 8.0) / 270.0).floor().max(1.0) as usize;
            for (i, s) in good.iter().enumerate() {
                let c = r(p.x, p.y + (i / n) as f32 * 62.0, p.w, 54.0).col(i % n, n, 8.0); let name = format!("{}:{}", s.host, s.port); let hit = ui.spot(id("free one", (s.kind.as_str(), &name)), c, &format!("Connect {name}"), 9.0, t.inner(), t.raise); if hit.click { pick = Some(s.clone()); } ui.rect(c, 0, if hit.over { t.rx } else { t.hair2 }, 9.0); ui.art(&format!("logo/{}", what(&s.kind).3), r(c.x + 13.0, c.mid() - 14.0, 28.0, 28.0)); ui.place(&s.country, c.x + 54.0, c.y + 17.5, 17.0);
                ui.word(r(c.x + 77.0, c.y + 8.0, c.w - 187.0, 19.0), if s.country.is_empty() { "Unknown country" } else { name_of(&s.country) }, 13.5, t.ink); ui.text(r(c.x + 54.0, c.y + 28.0, c.w - 98.0, 17.0), &format!("{} {name}", what(&s.kind).1), 11.5, t.soft, N, AL); ui.num(r(c.right() - 108.0, c.y + 8.0, 64.0, 19.0), &format!("{} ms", s.ms), 12.0, t.soft);
                let b = r(c.right() - 40.0, c.mid() - 16.0, 32.0, 32.0); let hit = ui.spot(id("free keep", (s.kind.as_str(), &name)), b, "Only save it", 7.0, 0, t.hair2); ui.sign("save", b.x + 8.0, b.y + 8.0, 16.0, if hit.over { t.ink } else { t.soft }); if hit.over { over = true; } if hit.click { (save, pick) = (Some(s.clone()), None); }
            } p.cut_top(good.len().div_ceil(n) as f32 * 62.0);
        }
        let h = ui.para(r(p.x + 2.0, p.y + 2.0, p.w - 4.0, 0.0), "Other people run these servers and can see which sites you open. Good for a blocked page, not for a password on a site without https.", 12.5, t.soft); p.cut_top(h + 14.0);
        if let Some(s) = pick { self.take(cx, &s, true); } if let Some(s) = save { self.take(cx, &s, false); cx.say("Saved. Connect it from your profiles whenever you like."); } if over { ui.tip(&[("Only save it, connect later".into(), 0, false)]); }
    }
    /// Makes a profile of a found server, and connects it if that is wanted.
    fn take(&mut self, cx: &mut Cx, s: &Server, go: bool) { let id = number(); let land = if s.country.is_empty() { "Free server".into() } else { format!("Free, {}", name_of(&s.country)) }; self.ways(cx, format!("save {id} {}", if go { "go" } else { "" }), json!({ "Save": { "id": id, "name": land, "kind": s.kind, "host": s.host, "port": s.port, "user": "", "password": "", "exit": "", "file": s.config } })); }
    /// The apps of the chosen one.
    fn apps(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let Some(w) = self.all.iter().find(|p| p.id == self.chosen).cloned() else { return }; let mut bar = p.cut_top(48.0); let mut some = everyone(cx); let there: HashSet<&str> = some.iter().map(|a| a.app.as_str()).collect(); let more: Vec<_> = w.apps.iter().filter(|a| !there.contains(a.as_str())).map(|k| Some1 { app: k.clone(), title: crate::own_name(k).into(), path: k.clone(), idle: true, sort: sorts::ADVANCED, ..Default::default() }).collect(); some.extend(more);
        let keep = "Select none"; let c = bar.cut_right(Ui::press_width(keep, "")); bar.cut_right(10.0); let q = ui.find_r(id("vpn find", 0), &mut bar, "Find an app", 240.0); let every: Vec<Some1> = some.into_iter().filter(|a| fits(a, &q)).collect(); let chosen = every.iter().filter(|a| w.apps.contains(&a.app)).count(); let mut row = if q.is_empty() { let c = p.cut_top(42.0); p.cut_top(8.0); c } else { R::default() }; let tab = if q.is_empty() { sorts::tabs(ui, "vpn kinds", &mut row, &every, chosen, &mut self.tab) } else { sorts::ALL };
        let some: Vec<Some1> = every.into_iter().filter(|a| sorts::fits(a, tab, w.apps.contains(&a.app))).collect(); let left = some.iter().any(|a| !w.apps.contains(&a.app));
        if !some.is_empty() && ui.press(id("vpn every", 0), r(c.x, c.mid() - 16.0, c.w, 32.0), if left { "Select all" } else { keep }, "", How::Plain) { let mut n = w.apps.clone(); for a in &some { if left { n.insert(a.app.clone()); } else { n.remove(&a.app); } } self.keep(cx, &w, w.only, n); }
        let words = ["Only chosen apps", "All except chosen"]; let modes = Ui::pick_width(&words); let head = format!("Apps for {}", w.name); let hw = wide(&head, 14.0, B) + 90.0; let c = bar.cut_left((bar.w - modes - 10.0).min(hw).max(60.0)); ui.title(c, &head, &format!("{} chosen", w.apps.len())); bar.cut_left(8.0); if let Some(i) = ui.pick_l("vpn mode", &mut bar, &words, !w.only as usize) { self.keep(cx, &w, i == 0, w.apps.clone()); }
        let n = self.exits.get(&w.exit.to_uppercase()).copied().unwrap_or(0); if w.kind == "Tor" && !w.exit.is_empty() && !self.exits.is_empty() && n < FEW {
            let land = name_of(&w.exit.to_uppercase()).to_string(); let c = p.cut_top(52.0); p.cut_top(12.0); ui.rect(c, t.inner(), t.hair2, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); if ui.press_r(id("any land", 0), &mut b, "Use any country", "", How::Main) { self.ways(cx, "keep", json!({ "Save": { "id": w.id, "name": w.name, "kind": "Tor", "host": "", "port": 0, "user": "", "password": null, "exit": "" } })); } ui.word(b, &if n > 0 { format!("Only {n} volunteers let Tor traffic out in {land} now, so this may take minutes or fail.") } else { format!("Nobody lets Tor traffic out in {land} now, so this can not work.") }, 14.0, t.ink);
        } else if w.tunnel() && !cx.counted() { needs(ui, cx, p, TIGHT); } else if w.ready() && w.only && w.apps.is_empty() { let c = p.cut_top(48.0); p.cut_top(12.0); ui.rect(c, t.inner(), t.hair2, 9.0); ui.word(c.inset(16.0, 0.0), "Connected, but no app uses it yet. Choose some here.", 14.0, t.ink); }
        // Some apps take no notice of the proxy setting of Windows, and nobody should find that out later.
        let past: Vec<String> = if w.on && w.kind != "Wire" && !w.every { let mut l: Vec<_> = everyone(cx).into_iter().filter(|a| w.apps.contains(&a.app) == w.only && around(cx, &a.app)).map(|a| a.title).collect(); l.dedup(); l } else { vec![] };
        if w.guard && w.on || !past.is_empty() {
            let c = p.cut_top(64.0); p.cut_top(12.0); ui.rect(c, t.inner(), if w.guard { t.hair2 } else { t.fresh }, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); let admin = cx.counted();
            if ui.press_r(id("guard", 0), &mut b, if w.guard { "Let them" } else { "Stop that" }, "", if w.guard { How::Plain } else { How::Main }) { if !admin && !w.guard { cx.count(); } else { self.ways(cx, "keep", json!({ "Guard": { "id": w.id, "on": !w.guard } })); } }
            if !w.guard && ui.press_r(id("take too", 0), &mut b, "Take them too", "", How::Plain) { if self.relay.as_ref().is_some_and(|r| r.fyre) { self.ways(cx, "keep", json!({ "Every": { "id": w.id, "on": true } })); } else { self.get(cx, "Fyre", Then::Every(w.id.clone())); } }
            let names = past.iter().take(3).cloned().collect::<Vec<_>>().join(", ") + if past.len() > 3 { " and more" } else { "" }; let (a, z) = if w.guard { ("No chosen app gets around it".to_string(), "Direct connections of these apps are closed. An app that knows no proxy stays offline.".to_string()) } else { (format!("{} app{} around {}: {names}", past.len(), if past.len() == 1 { " goes" } else { "s go" }, w.name), "They ignore the proxy setting of Windows, or were connected before. Starting them again often helps.".into()) }; ui.text(r(b.x, b.y + 11.0, b.w, 20.0), &a, 14.0, t.ink, B, AL); ui.word(r(b.x, b.y + 33.0, b.w, 18.0), &z, 12.5, t.soft);
        }
        if some.is_empty() { ui.none(*p, "No app has this name."); p.cut_top(50.0); return; } let n = cols(p.w); let mut turn = None;
        for (i, a) in some.iter().enumerate() {
            let c = tile(*p, i, n); if !ui.seen(c) { continue; } let on = w.apps.contains(&a.app); let through = on == w.only; let leak = through && w.on && w.kind != "Wire" && !(w.every && w.error.is_empty()) && around(cx, &a.app); let hit = ui.spot_on(id("vpn app", &a.app), c, &a.title, 9.0, if through { t.chosen } else { t.inner() }, t.raise, on); if hit.click { turn = Some(a.app.clone()); } if hit.right { let m = cx.app_items(&a.app, &a.title, &a.path); cx.menu(ui.mouse, m); } ui.rect(c, 0, if through { t.hair2 } else { t.hair }, 9.0);
            cx.icon(ui, &a.path, c.x + 14.0, c.mid(), 30.0); ui.word(r(c.x + 56.0, c.y + 11.0, c.w - 96.0, 20.0), &a.title, 14.0, t.ink); ui.word(r(c.x + 56.0, c.y + 32.0, c.w - 96.0, 18.0), if through { if leak { "Some goes around it" } else if w.ready() { "Goes through it" } else { "Will go through it" } } else if a.idle { "Not running" } else { "Normal connection" }, 12.0, if leak { t.fresh } else { t.soft });
            let b = r(c.right() - 32.0, (c.mid() - 9.0).round(), 18.0, 18.0); ui.rect(b, if on { t.main().0 } else { 0 }, if on { t.main().0 } else { t.faint }, 5.0); if on { ui.sign("check", b.x + 3.0, b.y + 3.0, 12.0, t.main().2); }
        }
        p.cut_top(some.len().div_ceil(n) as f32 * (TILE + 10.0)); if let Some(a) = turn { let mut n = w.apps.clone(); if !n.remove(&a) { n.insert(a); } self.keep(cx, &w, w.only, n); }
    }
    /// A window in the middle. True: it was closed from outside.
    pub fn over(ui: &mut Ui, w: f32, h: f32) -> (R, bool) { ui.still_fields(0); let all = r(0.0, 0.0, ui.size.0, ui.size.1); ui.layer(all); ui.veil(); let out = ui.cover(id("asker out", 0), all).click || ui.esc; let c = all.centre(w, h.min(all.h - 20.0)); let c = r(c.x.round(), c.y.round(), c.w, c.h); ui.cover(id("asker", 0), c); ui.sheet(c); (c, out) }
    fn editing(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let t = ui.t; let e = self.edit.as_ref().unwrap(); let kind = e.kind.clone(); let w = what(&kind); let expert = e.p.is_some() && kind != "Wire"; let rows = match kind.as_str() { "Tor" | "Wire" | "Card" => 2, "Socks4" | "Ovpn" => 3, _ => 3 }; let h = 132.0 + rows as f32 * 68.0 + if expert { if e.more { 40.0 + 4.0 * 58.0 } else { 40.0 } } else { 0.0 } + 60.0;
        let (c, out) = Vpn::over(ui, 540.0, h); let mut p = c.inset(24.0, 20.0); let mut e = self.edit.take().unwrap(); let mut close = out && !e.list; if out && e.list { e.list = false; } let head = p.cut_top(40.0); ui.art(&format!("logo/{}", w.3), r(head.x, head.y, 32.0, 32.0)); ui.text(r(head.x + 46.0, head.y, head.w - 46.0, 32.0), &e.p.as_ref().map_or_else(|| if kind == "Card" { "Use a VPN on this PC".into() } else { format!("New {} profile", w.1) }, |p| p.name.clone()), 18.0, t.ink, B, AL); let c = p.cut_top(50.0); ui.para(c, w.2, 13.0, t.soft);
        let hint_name = w.1; let mut line = |ui: &mut Ui, l: &[(&str, &str, &str, bool)]| { let c = p.cut_top(68.0); let n = l.len(); for (i, (key, name, hint, secret)) in l.iter().enumerate() { let q = if n == 1 { c } else if *key == "port" { r(c.right() - 120.0, c.y, 120.0, c.h) } else if *key == "host" { r(c.x, c.y, c.w - 134.0, c.h) } else { c.col(i, n, 14.0) }; ui.word(r(q.x, q.y, q.w, 20.0), name, 13.0, t.soft); if !key.is_empty() { ui.field(field(key), r(q.x, q.y + 22.0, q.w, 36.0), hint, *secret); } } r(c.x, c.y + 22.0, c.w, 36.0) };
        let pass = if e.p.as_ref().is_some_and(|p| p.has_password) { "Stays as it is" } else { "" }; line(ui, &[("name", "Name", hint_name, false)]); let mut choose = None;
        match kind.as_str() {
            "Tor" => { choose = Some(line(ui, &[("", "Come out in this country", "", false)])); }
            "Card" => { choose = Some(line(ui, &[("", "Its adapter", "", false)])); cx.every("vpn", "cards", 2.0, || Job::Ways(json!("Cards"))); }
            "Wire" | "Ovpn" => { let c = line(ui, &[("", "File", "", false)]); let b = if kind == "Wire" { "Choose .conf file" } else { "Choose .ovpn file" }; let w = Ui::press_width(b, ""); if ui.press(id("file", 0), r(c.x, c.y, w, c.h), b, "", How::Plain) { cx.job("vpn", "file", Job::File(if kind == "Wire" { vec!["conf"] } else { vec!["ovpn", "conf"] })); } ui.word(r(c.x + w + 14.0, c.y, c.w - w - 14.0, c.h), e.file.as_ref().map_or(if e.p.is_some() { "Stays as it is" } else { "No file yet" }, |f| &f.0), 13.0, t.soft); if kind == "Ovpn" { line(ui, &[("user", "User, if it wants one", "", false), ("pass", "Password", pass, true)]); } }
            k => { line(ui, &[("host", "Address", "proxy.example", false), ("port", "Port", "", false)]); if k == "Socks4" { line(ui, &[("user", "User, if it wants one", "", false)]); } else { line(ui, &[("user", "User, if it wants one", "", false), ("pass", "Password", pass, true)]); } }
        }
        if let (true, Some(q)) = (expert, e.p.clone()) {
            let q = self.all.iter().find(|p| p.id == q.id).cloned().unwrap_or(q); let c = p.cut_top(40.0); let hit = ui.spot(id("experts", 0), r(c.x - 6.0, c.y + 3.0, 130.0, 30.0), "For experts", 7.0, 0, t.raise); ui.sign(if e.more { "down" } else { "right" }, c.x, c.y + 12.0, 12.0, t.soft); ui.word(r(c.x + 20.0, c.y + 3.0, 110.0, 30.0), "For experts", 13.0, t.soft); if hit.click { e.more = !e.more; }
            if e.more { let c = p.cut_top(58.0); ui.line(c.x, c.y, c.w); ui.word(r(c.x, c.y + 9.0, c.w - 250.0, 20.0), "Only for these servers", 14.0, t.ink); ui.word(r(c.x, c.y + 29.0, c.w - 250.0, 18.0), "Empty means all. A minus leaves one out.", 12.0, t.soft); ui.field(field("places"), r(c.right() - 240.0, c.y + 11.0, 240.0, 36.0), "10.0.0.0/8, example.com", false); let system = self.relay.as_ref().is_some_and(|r| r.system); let fyre = self.relay.as_ref().is_some_and(|r| r.fyre); for (i, (a, b)) in [("Browsers and ordinary apps", "Through the proxy setting of Windows, for all profiles. Leave it on."), ("Apps that ignore proxies", "With the free program ProxiFyre. Calls and games may stop working."), ("Use Proxifier instead", "Or a similar program. Leave out PcPiper.exe and tor.exe there.")].into_iter().enumerate() {
                let c = p.cut_top(58.0); ui.line(c.x, c.y, c.w); ui.word(r(c.x, c.y + 9.0, c.w - 120.0, 20.0), a, 14.0, t.ink); ui.word(r(c.x, c.y + 29.0, c.w - 60.0, 18.0), b, 12.0, t.soft); match i { 0 => if ui.toggle(id("relay system", 0), c.right(), c.mid(), system, true, a) { self.ways(cx, "keep", json!({ "System": { "on": !system } })); }, 1 => if ui.toggle(id("relay every", 0), c.right(), c.mid(), q.every, true, a) { if !q.every && !fyre { return self.get(cx, "Fyre", Then::Every(q.id)); } self.ways(cx, "keep", json!({ "Every": { "id": q.id, "on": !q.every } })); }, _ => { let w = Ui::press_width("Copy login", ""); if ui.press(id("login", 0), r(c.right() - w, c.mid() - 16.0, w, 32.0), "Copy login", "", How::Plain) { self.ways(cx, format!("key {}", q.id), json!("Key")); } } }
            } }
        }
        // The lowest row
        let mut b = p.cut_low(36.0); let new = e.p.is_none(); let mut save = ui.press_r(id("save way", 0), &mut b, if new { "Save and connect" } else { "Save" }, "", How::Main); let mut go = new; if ui.enter && !e.list { save = true; } if new && ui.press_r(id("only save", 0), &mut b, "Save", "", How::Plain) { save = true; go = false; }
        if let Some(q) = &e.p { let now = self.all.iter().find(|p| p.id == q.id).cloned().unwrap_or(q.clone());
            if ui.press_l(id("remove way", 0), &mut b, if e.sure { "Remove it now?" } else { "Remove" }, "", if e.sure { How::Red } else { How::Plain }) { if e.sure { if kind == "Wire" { cx.ask("vpn", "remove", Request::VpnProfile { id: q.id.clone(), name: String::new(), text: String::new() }); } else { self.ways(cx, "remove", json!({ "Remove": { "id": q.id } })); } close = true; } else { e.sure = true; } }
            if kind != "Wire" && (now.percent >= 100.0 || !matches!(kind.as_str(), "Tor" | "Ovpn")) && ui.press_l(id("test way", 0), &mut b, if e.testing { "Testing…" } else { "Test" }, "", if e.testing { How::Off } else { How::Plain }) { e.testing = true; self.ways(cx, format!("test {}", q.id), json!({ "Test": { "id": q.id } })); }
            if kind == "Tor" && now.ready() && ui.press_l(id("renew", 0), &mut b, "New identity", "", How::Plain) { self.ways(cx, "renew", json!({ "Renew": { "id": q.id } })); }
        }
        if let Some(c) = choose { if kind == "Card" { self.adapters(ui, c, &mut e); } else { self.countries(ui, c, &mut e); } } ui.close();
        if save {
            let get = |k: &str| ui.typed(field(k)); let name = get("name"); let tag = format!("save {} {}", e.id, if go { "go" } else { "" });
            if kind == "Wire" { match &e.file { Some(f) => cx.ask("vpn", tag, Request::VpnProfile { id: e.id.clone(), name, text: f.1.clone() }), None if new => cx.say("Choose a WireGuard file first."), None if e.p.as_ref().is_some_and(|p| p.name != name) => cx.say("Choose the file again to change this profile."), None => close = true } }
            else { let (user, pass) = (get("user"), get("pass")); let password = if !pass.is_empty() { json!(pass) } else if !new && !user.is_empty() { Value::Null } else { json!("") }; let tor = kind == "Tor"; self.ways(cx, tag, json!({ "Save": { "id": e.id, "name": if name.is_empty() && tor { "Tor".into() } else { name }, "kind": kind, "places": if new { Value::Null } else { json!(get("places")) }, "host": if kind == "Card" { e.card.clone() } else { get("host") }, "port": get("port").trim().parse::<u16>().unwrap_or(w.4), "user": user, "password": password, "exit": if tor { e.exit.clone() } else { String::new() }, "file": e.file.as_ref().map(|f| f.1.clone()) } })); }
        }
        if !close { self.edit = Some(e); }
    }
    /// The same for the adapters of this computer, those that are connected first.
    fn adapters(&mut self, ui: &mut Ui, c: R, e: &mut Edit) {
        let t = ui.t; let hit = ui.spot(id("card drop", 0), c, "Adapter", 8.0, t.inner(), t.raise); ui.rect(c, 0, if e.list { t.soft } else { t.hair2 }, 8.0); ui.word(r(c.x + 14.0, c.y, c.w - 50.0, c.h), if e.card.is_empty() { "Choose one" } else { &e.card }, 14.0, if e.card.is_empty() { t.soft } else { t.ink }); ui.sign("down", c.right() - 25.0, c.mid() - 6.0, 12.0, t.soft); if hit.click { e.list = !e.list; } if !e.list { return; }
        let mut l = self.cards.clone(); l.sort_by_key(|x| (!x.on, x.name.to_lowercase())); let h = (l.len().max(1) as f32 * 46.0 + 12.0).min(286.0).min(ui.size.1 - c.low() - 14.0); let at = r(c.x, c.low() + 6.0, c.w, h); ui.layer(at); ui.rect(at, t.raise, t.hair2, 10.0); ui.cover(id("card list", 0), at); let mut pick = None; if l.is_empty() { ui.word(at.inset(16.0, 0.0), "No adapter was found.", 13.0, t.soft); }
        ui.scroll(id("card scroll", 0), at.inset(6.0, 6.0), l.len() as f32 * 46.0, |ui, q| for (i, x) in l.iter().enumerate() { let q = r(q.x, q.y + i as f32 * 46.0, q.w - 8.0, 45.0); if !ui.seen(q) { continue; } if ui.spot(id("card", &x.name), q, &x.name, 7.0, if x.name == e.card { t.chosen } else { 0 }, t.grid).click { pick = Some(x.name.clone()); } let w = q.w - 130.0; ui.word(r(q.x + 10.0, q.y + 4.0, w, 20.0), &x.name, 14.0, t.ink); ui.word(r(q.x + 10.0, q.y + 23.0, w, 18.0), &x.what, 12.0, t.soft); ui.text(r(q.right() - 120.0, q.y, 110.0, q.h), if x.on { "connected" } else { "off now" }, 12.0, if x.on { t.rx } else { t.soft }, W, AR); });
        ui.close(); if let Some(k) = pick { e.card = k; e.list = false; }
    }
    /// A list that opens: every country where Tor lets traffic out.
    fn countries(&mut self, ui: &mut Ui, c: R, e: &mut Edit) {
        let t = ui.t; let hit = ui.spot(id("land drop", 0), c, "Country", 8.0, t.inner(), t.raise); ui.rect(c, 0, if e.list { t.soft } else { t.hair2 }, 8.0); if e.exit.is_empty() { ui.sign("map", c.x + 13.0, c.mid() - 9.0, 18.0, t.ink); } else { ui.place(&e.exit, c.x + 11.0, c.mid(), 22.0); } ui.word(r(c.x + 44.0, c.y, c.w - 80.0, c.h), if e.exit.is_empty() { "Any country" } else { name_of(&e.exit) }, 14.0, t.ink); ui.sign("down", c.right() - 25.0, c.mid() - 6.0, 12.0, t.soft); if hit.click { e.list = !e.list; } if !e.list { return; }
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
        ui.text(r(head.x + 46.0, head.y, head.w - 46.0, 32.0), &if p.here { p.name.clone() } else if official { if p.work.is_some() { format!("Getting {}", p.name) } else { format!("Get {}?", p.name) } } else { format!("{} is not officially supported here", p.name) }, 18.0, t.ink, B, AL); let h = ui.para(q, &p.what, 13.0, t.soft); q.cut_top(h + 10.0);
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
