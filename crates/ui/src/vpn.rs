// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! VPN and proxies. Three things and no more: a profile, a button to connect it, and the apps that take it.
//! Everything that is rarely needed is in the window behind the gear of a profile.
use crate::{ready, sorts, kit::*, scene::*, shell::{Answer, Cx, Job}, wall::{cols, everyone, fits, needs, tile, Some1, TILE}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, hash::{BuildHasher, Hasher}};
use whoisthere_model::{Reply, Request, VpnState};

/// Kind, name, about, logo, usual port.
const WHAT: [(&str, &str, &str, &str, u16); 8] = [
    ("Tor", "Tor", "Through three computers of volunteers. Slower, but nobody sees both you and the server.", "tor.png", 0),
    ("Wire", "WireGuard", "A .conf file from your provider or your own server. For the whole computer or single apps.", "wire.png", 0),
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
/// So often a profile gets another free server by itself. After that Tor takes over.
const TRIES: u8 = 2;
/// How high the card of a profile is.
const CARD: f32 = 204.0;
const TIGHT: &str = "Windows only lets an administrator start a tunnel.";
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Profile { id: String, name: String, kind: String, host: String, port: u16, user: String, has_password: bool, exit: String, only: bool, apps: HashSet<String>, every: bool, guard: bool, places: String, on: bool, percent: f64, says: String, error: String, note: String }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Wired { percent: f64, says: String, error: String, note: String }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Relay { all: Vec<Profile>, wires: HashMap<String, Wired>, system: bool, port: Option<u16>, tor: bool, ovpn: bool, fyre: bool }
impl Profile {
    /// Made from the list of free servers, whose servers come and go.
    fn free(&self) -> bool { !self.host.is_empty() && (self.name == "Free server" || self.name.starts_with("Free, ")) }
    /// Nobody uses it yet.
    fn bare(&self) -> bool { self.only && self.apps.is_empty() }
    /// Its server brings nothing. Not when this computer itself is offline.
    fn lost(&self) -> bool { self.error.to_lowercase().contains("no internet c") || self.error.contains("turned off") && !self.error.starts_with("This computer") }
    fn broke(&self) -> bool { !self.error.is_empty() && !self.error.starts_with("This computer") }
    fn waits(&self) -> bool { self.on && self.error.is_empty() && self.percent < 100.0 }
    fn ready(&self) -> bool { self.on && self.percent >= 100.0 }
    fn tunnel(&self) -> bool { matches!(self.kind.as_str(), "Wire" | "Ovpn") }
    fn who(&self) -> String { let n = self.apps.len(); let s = if n == 1 { "" } else { "s" }; match (self.only, n) { (true, _) => format!("{n} app{s}"), (_, 0) => "all apps".into(), _ => format!("all but {n} app{s}") } }
    fn face(&self) -> String { let n = what(&self.kind).1; if self.kind == "Tor" { return n.into(); } format!("{n}, {}{}", self.host, if self.port > 0 { format!(":{}", self.port) } else { String::new() }) }
}
/// The window of one profile: new, or behind its gear.
struct Edit { /** The name of the adapter. */ card: String, p: Option<Profile>, kind: String, id: String, exit: String, file: Option<(String, String)>, list: bool, sure: bool, more: bool, testing: bool }
/// A network card.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Card { name: String, what: String, on: bool }
#[derive(Default)]
pub struct Vpn { cards: Vec<Card>, relay: Option<Relay>, wire: VpnState, exits: HashMap<String, u64>, chosen: String, busy: HashSet<String>, since: HashMap<String, f64>, last: String, edit: Option<Edit>, /** What is known about the programs that profiles need. */ ready: ready::State, /** Waits for its program, and connects when it is here. */ run_next: String, all: Vec<Profile>, /** This one is to be deleted, and waits for the second click. */ bin: String, free: Free, sorted: Sorted, /** One that works is looked for, since then. */ picks: Option<f64>, /** It is looked for on behalf of this profile, whose server is gone. */ into: Option<String>, /** How often a profile was given another server without one that worked. */ moved: HashMap<String, u8>, /** The servers stand below, also beside own profiles. */ free_open: bool, /** Each server by itself, not each country. */ free_each: bool, /** Only this kind. */ free_kind: usize, /** Only what fits this. */ free_find: String, /** Signed in on the website. */ linked: bool, /** Which kind of app is shown. */ tab: usize, /** The window with the apps of the chosen one is open. True: it connects when that is done. */ choice: Option<bool>, /** The window with the kinds of profiles. */ kinds: bool, /** Several are picked, to delete them together. */ many: Option<HashSet<String>>, /** A choice of apps is on its way to be kept. */ keeps: bool, /** These apps go to that new profile. */ gives: Option<(String, bool, HashSet<String>)> }
/// Free servers that work.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Free { now: String, found: u64, done: u64, total: u64, good: Vec<Server>, turn: u64, same: bool, when: i64, error: String }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Server { kind: String, host: String, port: u16, country: String, ms: u32, file: bool, /** It did not work from here a short while ago. */ bad: bool }
/// The list as it is drawn. It can be long, so it is sorted once and not each time.
#[derive(Default)]
struct Sorted { /** What it was made of: the list, the kind and the search. */ of: Option<(u64, usize, String)>, /** Country, how many, and the best one. */ lands: Vec<(String, usize, usize)>, order: Vec<usize>, /** All countries, the quickest first. */ flags: Vec<String>, kinds: Vec<usize> }
/// Before these the kind of a server.
const KINDS: [(&str, &str); 5] = [("", "All"), ("Http", "HTTP"), ("Socks", "SOCKS5"), ("Socks4", "SOCKS4"), ("Ovpn", "OpenVPN")];
/// These mostly connect and then bring nothing, so "All" is without them.
const WEAK: &str = "Ovpn";
/// On the card for those who have no account yet.
const LANDS: [&str; 6] = ["BD", "PK", "TR", "GB", "IR", "PS"];
impl Sorted {
    fn make(&mut self, f: &Free, kind: usize, q: &str) {
        let q = q.trim().to_lowercase(); if self.of.as_ref().is_some_and(|o| (o.0, o.1, o.2.as_str()) == (f.turn, kind, q.as_str())) { return; }
        let l = &f.good; self.kinds = (0..KINDS.len()).filter(|i| *i == 0 || l.iter().any(|s| s.kind == KINDS[*i].0)).collect(); let kind_ = if self.kinds.contains(&kind) { KINDS[kind].0 } else { "" };
        let mut order: Vec<usize> = (0..l.len()).collect(); order.sort_by_key(|i| (l[*i].bad, l[*i].ms)); self.flags.clear(); let mut had = HashSet::new(); for i in order.iter().filter(|i| l[**i].kind != WEAK) { if had.insert(&l[*i].country) { self.flags.push(l[*i].country.clone()); } }
        let fits: HashMap<&str, bool> = l.iter().map(|s| s.country.as_str()).collect::<HashSet<_>>().into_iter().map(|c| (c, name_of(c).to_lowercase().contains(&q))).collect();
        order.retain(|i| { let s = &l[*i]; (if kind_.is_empty() { s.kind != WEAK } else { s.kind == kind_ }) && (q.is_empty() || fits[s.country.as_str()] || s.host.contains(&q)) });
        // The best of a country is the first that needs no other program.
        let mut at: HashMap<&str, usize> = HashMap::new(); let mut lands: Vec<(String, usize, usize)> = vec![];
        for i in &order { let s = &l[*i]; let n = *at.entry(&s.country).or_insert_with(|| { lands.push((s.country.clone(), 0, *i)); lands.len() - 1 }); lands[n].1 += 1; if l[lands[n].2].file && !s.file && !s.bad { lands[n].2 = *i; } }
        lands.sort_by_key(|x| (l[x.2].bad, l[x.2].ms)); (self.lands, self.order, self.of) = (lands, order, Some((f.turn, kind, q)));
    }
}
fn number() -> String { format!("{:016x}", std::hash::RandomState::new().build_hasher().finish())[..10].into() }
fn field(name: &str) -> Id { id("vpn field", name) }
/// Tor Browser brings its own way, and a VPN around it often breaks it.
fn own_way(app: &str) -> bool { let a = app.to_lowercase(); a.contains("\\tor browser\\") || a.contains("/tor browser") }
/// Does it talk to servers without us? Then it does not follow the proxy setting.
fn around(cx: &Cx, app: &str) -> bool { cx.shot.as_ref().is_some_and(|s| s.conns.iter().any(|c| c.app == app && !c.remote.is_empty() && c.country != "LAN" && !c.remote.starts_with("127.") && !c.remote.starts_with("::1") && !c.remote.starts_with("0.0"))) }

/// The red tag of what does not work.
const TAG: f32 = 78.0;
fn red(ui: &mut Ui, x: f32, y: f32) { let c = r(x, y, TAG, 18.0); ui.rect(c, 0xffc42b3a, 0, 5.0); ui.text(c, "Not working", 11.0, 0xffffffff, W, AC); }
impl Vpn {
    fn ways(&self, cx: &mut Cx, tag: impl Into<String>, v: Value) { cx.job("vpn", tag, Job::Ways(v)); }
    fn gather(&mut self) {
        let Some(r) = &self.relay else { return }; self.all = r.all.clone();
        self.all.extend(self.wire.all.iter().map(|w| Profile { id: w.id.clone(), name: w.name.clone(), kind: "Wire".into(), host: w.server.clone(), only: w.only, apps: w.apps.iter().cloned().collect(), on: w.on, ..Default::default() }).map(|p| { let k = r.wires.get(&p.id).cloned().unwrap_or_default(); Profile { percent: if p.on { k.percent } else { 0.0 }, says: k.says, note: k.note, error: if !k.error.is_empty() { k.error } else if !p.on && self.last == p.id { self.wire.error.clone() } else { String::new() }, ..p } }));
        if !self.all.iter().any(|p| p.id == self.chosen) { self.chosen = self.all.iter().find(|p| p.on).or(self.all.first()).map(|p| p.id.clone()).unwrap_or_default(); }
        for p in &self.all { if p.ready() { self.since.remove(&p.id); } }
    }
    fn fresh(&self, cx: &mut Cx) { cx.stale("vpn", "state"); cx.stale("vpn", "wire"); }
    /// Its program is still on its way, or was taken away.
    fn lacks(&self, p: &Profile) -> Option<&'static str> { let r = self.relay.as_ref()?; match p.kind.as_str() { "Tor" if !r.tor => Some("Tor"), "Ovpn" if !r.ovpn => Some("Ovpn"), "Wire" if !self.wire.program => Some("Wire"), _ => None } }
    /// The name of a running profile that has one of these apps too, its number, and that app. No app: both take all.
    fn clash(&self, but: &str, only: bool, apps: &HashSet<String>) -> Option<(&Profile, Option<String>)> {
        self.all.iter().filter(|q| q.on && q.id != but).find_map(|q| { let least = |a: &HashSet<String>, f: &dyn Fn(&String) -> bool| a.iter().filter(|x| f(x)).min().map(|x| Some(x.clone())); match (only, q.only) { (true, true) => least(apps, &|x| q.apps.contains(x)), (true, false) => least(apps, &|x| !q.apps.contains(x)), (false, true) => least(&q.apps, &|x| !apps.contains(x)), _ => Some(None) }.map(|a| (q, a)) })
    }
    fn refuse(&self, cx: &mut Cx, but: &str, only: bool, apps: &HashSet<String>) -> bool {
        let Some((q, app)) = self.clash(but, only, apps) else { return false }; let q = q.name.clone();
        let say = match app { Some(a) => { let a = cx.known.iter().find(|k| k.app == a).map(|k| k.title.clone()).or_else(|| cx.met.iter().find(|k| k.app == a).map(|k| k.title.clone())).unwrap_or_else(|| crate::own_name(&a).into()); format!("{a} already goes through {q}. Turn {q} off first, or take {a} out of one of them.") } None => format!("All apps already go through {q}. Turn it off first.") }; cx.say(say); true
    }
    fn run(&mut self, cx: &mut Cx, p: &Profile, on: bool) {
        if on && p.bare() { (self.chosen, self.choice) = (p.id.clone(), Some(true)); return; } if on && self.refuse(cx, &p.id, p.only, &p.apps) { self.chosen = p.id.clone(); return; }
        self.into = None; self.chosen = p.id.clone(); if on { if let Some(l) = self.lacks(p) { self.run_next = p.id.clone(); return self.get(cx, l); } self.since.insert(p.id.clone(), cx.now); } else { self.since.remove(&p.id); }
        self.busy.insert(p.id.clone()); self.last = p.id.clone(); let tag = format!("run {} {}", p.id, if on && what(&p.kind).4 > 0 && !p.free() { "test" } else { "" }); if p.kind == "Wire" { self.ways(cx, tag, json!({ "Wire": { "id": p.id, "on": on } })); } else { self.ways(cx, tag, json!({ "Run": { "id": p.id, "on": on } })); }
    }
    fn keep(&mut self, cx: &mut Cx, p: &Profile, only: bool, apps: HashSet<String>) {
        if p.on && self.refuse(cx, &p.id, only, &apps) { return; } self.keeps = true;
        for l in self.relay.iter_mut().flat_map(|r| &mut r.all) { if l.id == p.id { l.only = only; l.apps.clone_from(&apps); } } for w in &mut self.wire.all { if w.id == p.id { w.only = only; w.apps = apps.iter().cloned().collect(); } } self.gather();
        if p.kind == "Wire" { self.ways(cx, "keep", json!({ "WireApps": { "id": p.id, "only": only, "apps": apps } })); } else { self.ways(cx, "keep", json!({ "Apps": { "id": p.id, "only": only, "apps": apps } })); }
    }
    /// Fetches a program without asking: whoever presses Connect wants it.
    fn get(&mut self, cx: &mut Cx, id: &'static str) { if let Some(q) = self.ready.rows.iter_mut().find(|q| q.id == id) { q.error = None; } self.ways(cx, "ready", json!({ "Ready": { "Back": id } })); }
    /// What is said while it comes. Some: still on its way.
    fn comes(&self, p: &Profile) -> Option<String> { if self.run_next != p.id { return None; } let l = self.lacks(p)?; let q = self.ready.rows.iter().find(|q| q.id == l); Some(q.and_then(|q| q.work.as_ref()).map_or_else(|| format!("Getting {} first", q.map_or("its program", |q| q.name.as_str())), |w| w.text())) }
    fn change(&mut self, ui: &mut Ui, p: Option<Profile>, kind: &str) {
        let q = p.clone().unwrap_or_default(); ui.put(field("name"), &q.name); ui.put(field("host"), &q.host); ui.put(field("port"), &match if q.port > 0 { q.port } else { what(kind).4 } { 0 => String::new(), p => p.to_string() }); ui.put(field("user"), &q.user); ui.put(field("places"), &q.places); ui.put(field("pass"), "");
        ui.want(if !matches!(kind, "Tor" | "Wire" | "Ovpn" | "Card") && p.is_none() { field("host") } else { field("name") }); self.edit = Some(Edit { card: if kind == "Card" { q.host.clone() } else { String::new() }, id: p.as_ref().map_or_else(number, |p| p.id.clone()), exit: q.exit.to_uppercase(), p, kind: kind.into(), file: None, list: false, sure: false, more: false, testing: false });
    }

    pub fn got(&mut self, cx: &mut Cx, ui: &mut Ui, tag: &str, a: Answer) {
        let (key, rest) = tag.split_once(' ').unwrap_or((tag, "")); let error = match &a { Answer::Bad(e) => Some(e.clone()), Answer::Reply(Reply::Error(e)) => Some(e.clone()), _ => None };
        match &a { Answer::Json(v) if v["all"].is_array() => { self.relay = serde_json::from_value(v.clone()).ok(); self.gather(); } Answer::Reply(Reply::Vpn(v)) => { self.wire = v.clone(); self.gather(); } _ => {} }
        match key {
            "state" | "wire" => {}
            "keep" => { self.keeps = false; if let Some(e) = error { cx.say(e); } self.fresh(cx); }
            "free" => if let Answer::Json(v) = a { let mut f: Free = serde_json::from_value(v).unwrap_or_default(); if f.same { f.good = std::mem::take(&mut self.free.good); } self.free = f; } else if let Some(e) = error { cx.say(e); },
            "account" => if let Answer::Json(v) = a { self.linked = v["linked"] == true; },
            "cards" => if let Answer::Json(v) = a { self.cards = serde_json::from_value(v).unwrap_or_default(); },
            "exits" => if let Answer::Json(v) = a { self.exits = serde_json::from_value(v).unwrap_or_default(); },
            "run" => { let (id, test) = rest.split_once(' ').unwrap_or((rest, "")); self.busy.remove(id); if let Some(e) = error { self.since.remove(id); cx.say(e); } else if test == "test" { self.ways(cx, format!("try {id}"), json!({ "Test": { "id": id } })); } self.fresh(cx); }
            // Nobody has to press a test: a proxy that does not answer says so by itself.
            "try" => if let Some(e) = error { let n = self.all.iter().find(|p| p.id == rest).map(|p| p.name.clone()).unwrap_or_default(); cx.say(format!("{n} does not work: {e}")); },
            "test" => { if let Some(e) = &mut self.edit { e.testing = false; } let n = self.all.iter().find(|p| p.id == rest).map(|p| p.name.clone()).unwrap_or_default(); match (error, a) { (Some(e), _) => cx.say(e), (_, Answer::Json(v)) => cx.say(format!("{n} works. A connection took {} ms.", v["millis"])), _ => {} } }
            // Tried and good: now it becomes a profile and connects.
            "pick" => { self.picks = None; if let Answer::Json(v) = a { if let Ok(s) = serde_json::from_value::<Server>(v) { if rest.is_empty() { self.take(cx, &s, true, None); } else if let Some(p) = self.all.iter().find(|p| p.id == rest && self.into.as_deref() == Some(rest)).cloned() { self.take(cx, &s, !p.on, Some(&p)); } } } else if let Some(e) = error { if !rest.is_empty() { self.moved.insert(rest.into(), TRIES + 1); } let mine = rest.is_empty() || self.into.as_deref() == Some(rest); if !mine { return cx.stale("vpn", "free"); } if e.contains("no internet") { cx.say(e); } else { let p = self.all.iter().find(|p| p.id == rest).cloned(); self.tor(cx, p.as_ref()); } } self.into = None; cx.stale("vpn", "free"); }
            "save" => { let (id, go) = rest.split_once(' ').unwrap_or((rest, "")); if let Some(e) = error { cx.say(e); } else { self.edit = None; self.chosen = id.into(); if self.gives.as_ref().is_some_and(|g| g.0 == id) { let (_, only, apps) = self.gives.take().unwrap(); if let Some(p) = self.all.iter().find(|p| p.id == id).cloned() { self.keep(cx, &p, only, apps); } } if go == "go" { self.run_next = id.into(); } } self.fresh(cx); }
            "remove" => { if let Some(e) = error { cx.say(e); } self.chosen.clear(); self.fresh(cx); }
            "renew" => cx.say(error.unwrap_or("New connections take a new way now.".into())),
            "key" => match a { Answer::Json(v) => { let port = self.relay.as_ref().and_then(|r| r.port).unwrap_or(41877); cx.jobs.push((crate::shell::Tag { to: "vpn", what: "copy".into() }, Job::Copy(format!("Address: 127.0.0.1\nPort: {port}\nKind: SOCKS5\nUser: {rest}\nPassword: {}", v["key"].as_str().unwrap_or(""))))); cx.say("Copied. Paste it into the other program."); } _ => if let Some(e) = error { cx.say(e) } },
            "file" => if let (Answer::Json(v), Some(e)) = (a, &mut self.edit) { if let (Some(n), Some(t)) = (v["name"].as_str(), v["text"].as_str()) { if ui.typed(field("name")).is_empty() { ui.put(field("name"), n.rsplit_once('.').map_or(n, |n| n.0)); } e.file = Some((n.into(), t.into())); } } else if let Some(e) = error { cx.say(e); },
            "ready" => { if let Answer::Json(v) = a { self.ready = serde_json::from_value(v).unwrap_or_default(); } if let Some(e) = error { self.run_next.clear(); cx.say(e); } }
            _ => { if let Some(e) = error { cx.say(e); } self.fresh(cx); }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let wait = self.all.iter().any(|p| p.waits()); let pace = if wait { 0.4 } else { 1.5 }; if wait { ui.again(0.2); } cx.every("vpn", "state", pace, || Job::Ways(json!("State"))); cx.every("vpn", "wire", pace, || Job::Ask(Request::Vpn)); cx.every("vpn", "exits", 600.0, || Job::Ways(json!("Exits")));
        cx.every("vpn", "account", 3.0, || Job::Tool(json!({ "account": null })));
        // Free servers come and go. When one brings nothing any more, its profile gets another one by itself.
        for p in &self.all { if p.ready() && p.error.is_empty() { self.moved.remove(&p.id); } }
        if self.linked && self.picks.is_none() && !self.free.good.is_empty() { if let Some(p) = self.all.iter().find(|p| p.free() && p.lost() && self.moved.get(&p.id).is_none_or(|n| *n <= TRIES)).cloned() { let n = self.moved.entry(p.id.clone()).or_default(); *n += 1; if *n > TRIES { self.tor(cx, Some(&p)); } else { self.other(cx, &p); } } }
        // A new one without apps asks for them as soon as it is here.
        if !self.run_next.is_empty() && !self.keeps { if let Some(p) = self.all.iter().find(|p| p.id == self.run_next && p.bare() && !p.on) { (self.chosen, self.choice) = (p.id.clone(), Some(true)); self.run_next.clear(); } }
        if !self.run_next.is_empty() { if let Some(p) = self.all.iter().find(|p| p.id == self.run_next && !p.on && !p.bare() && !self.keeps && !self.clash(&p.id, p.only, &p.apps).is_some_and(|c| self.busy.contains(&c.0.id))).cloned() { match self.lacks(&p) {
            None => { self.run_next.clear(); self.run(cx, &p, true); }
            Some(l) => { ui.again(0.4); cx.every("vpn", "ready", 0.5, || Job::Ways(json!({ "Ready": "State" }))); match self.ready.rows.iter().find(|q| q.id == l).map(|q| (q.work.is_some(), q.error.clone(), q.name.clone())) {
                Some((false, Some(e), n)) => { self.run_next.clear(); cx.say(format!("{n} did not come: {e}")); }
                None if !self.ready.rows.is_empty() => { self.run_next.clear(); cx.say("Its makers have no version for this kind of computer."); } _ => {} } }
        } } }
        ui.panel(at); if self.relay.is_none() { return ui.loads(at, "Looking for your ways out"); } let t = ui.t; let mut new = None; let list = r(at.x + 1.0, at.y + 1.0, at.w - 2.0, at.h - 2.0);
        ui.flow(id("vpn", 0), list, |ui, p| {
            let top = p.y; let mut p = r(p.x + 17.0, p.y + 14.0, p.w - 36.0, 1e6);
            self.free(ui, cx, &mut p); if self.all.is_empty() { let c = p.cut_top(48.0); ui.text(c, "Or bring your own", 17.0, t.ink, B, AL); if let Some(k) = self.start(ui, &mut p) { new = Some((None, k)); } return p.y - top; }
            // The way to a new one stands first and a new one comes last, so nothing moves when one is added.
            self.several(ui, cx, &mut p); let n = ((p.w + 12.0) / 290.0).floor().max(1.0) as usize; let l = self.all.clone(); let at = |i: usize| r(p.x, p.y + (i / n) as f32 * (CARD + 12.0), p.w, CARD).col(i % n, n, 12.0);
            let c = at(0); let hit = ui.spot(id("new way", 0), c, "Add VPN", 11.0, 0, t.raise); ui.rect(c, 0, if hit.over { t.rx } else { t.hair2 }, 11.0); ui.dot(c.x + c.w / 2.0, c.y + 74.0, 52.0, t.lit()); ui.sign("plus", c.x + c.w / 2.0 - 11.0, c.y + 63.0, 22.0, t.rx); ui.text(r(c.x, c.y + 110.0, c.w, 22.0), "Add VPN", 15.0, t.ink, B, AC); ui.text(r(c.x, c.y + 132.0, c.w, 20.0), "Your own, Tor, WireGuard or a proxy", 12.5, t.soft, W, AC); if hit.click { self.kinds = true; }
            for (i, q) in l.iter().enumerate() { let c = at(i + 1); if ui.seen(c) { if let Some(e) = self.card(ui, cx, c, q) { new = Some(e); } } } p.cut_top((l.len() + 1).div_ceil(n) as f32 * (CARD + 12.0)); p.y - top + 4.0
        });
        if let Some((p, kind)) = new { self.change(ui, p, &kind); } if self.edit.is_some() { self.editing(ui, cx); } else if self.kinds { self.kind_window(ui); } else if self.choice.is_some() { self.app_window(ui, cx); } else if self.free_open { self.free_window(ui, cx); }
    }
    /// Every kind of profile, each with what it is for.
    fn start(&self, ui: &mut Ui, p: &mut R) -> Option<String> {
        let t = ui.t; let n = ((p.w + 12.0) / 262.0).floor().clamp(1.0, 4.0) as usize; let mut new = None;
        for (i, w) in WHAT.iter().enumerate() { let c = r(p.x, p.y + (i / n) as f32 * 152.0, p.w, 140.0).col(i % n, n, 12.0); let hit = ui.spot(id("start way", w.0), c, w.1, 10.0, t.inner(), t.raise); ui.rect(c, 0, if hit.over { t.hair2 } else { t.hair }, 10.0); ui.art(&format!("logo/{}", w.3), r(c.x + 16.0, c.y + 14.0, 34.0, 34.0)); ui.text(r(c.x + 16.0, c.y + 54.0, c.w - 32.0, 20.0), w.1, 14.0, t.ink, B, AL); ui.para(r(c.x + 16.0, c.y + 76.0, c.w - 32.0, 0.0), w.2, 12.5, t.soft); if hit.click { new = Some(w.0.to_string()); } }
        p.cut_top(WHAT.len().div_ceil(n) as f32 * 152.0); new
    }
    /// The upper row of a window: its name, and the cross.
    fn head(ui: &mut Ui, p: &mut R, name: &str) -> bool { let t = ui.t; let c = p.cut_top(34.0); p.cut_top(10.0); let b = r(c.right() - 32.0, c.y, 32.0, 32.0); let hit = ui.spot(id("shut window", 0), b, "Close", 8.0, 0, t.raise); ui.sign("close", b.x + 9.0, b.y + 9.0, 14.0, if hit.over { t.ink } else { t.soft }); ui.text(r(c.x, c.y, c.w - 44.0, 32.0), name, 18.0, t.ink, B, AL); hit.click }
    fn kind_window(&mut self, ui: &mut Ui) {
        let w = (ui.size.0 - 40.0).min(1110.0); let n = ((w - 48.0 + 12.0) / 262.0).floor().clamp(1.0, 4.0); let (c, out) = Vpn::over(ui, w, 40.0 + 44.0 + (8.0 / n).ceil() * 152.0); let mut p = c.inset(24.0, 20.0); let shut = Vpn::head(ui, &mut p, "Add VPN"); let mut new = None; let end = p.h;
        if end < (8.0 / n).ceil() * 152.0 - 14.0 { ui.flow(id("kinds", 0), p, |ui, p| { let mut p = r(p.x, p.y, p.w - 12.0, 1e6); let top = p.y; new = self.start(ui, &mut p); p.y - top }); } else { new = self.start(ui, &mut p); }
        ui.close(); if out || shut || new.is_some() { self.kinds = false; } if let Some(k) = new { self.change(ui, None, &k); }
    }
    fn app_window(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let Some(w) = self.all.iter().find(|p| p.id == self.chosen).cloned() else { self.choice = None; return }; let go = self.choice == Some(true) && !w.on; let t = ui.t;
        let (c, out) = Vpn::over(ui, (ui.size.0 - 40.0).min(1000.0), (ui.size.1 - 60.0).min(760.0)); let mut p = c.inset(24.0, 20.0); let shut = Vpn::head(ui, &mut p, &format!("Which apps use {}?", w.name)); let mut b = p.cut_low(36.0); p.cut_low(14.0);
        let done = if go { ui.press_r(id("apps go", 0), &mut b, "Connect", "play", if w.bare() { How::Off } else { How::Main }) } else { ui.press_r(id("apps done", 0), &mut b, "Done", "", How::Main) };
        ui.word(b, &if w.bare() { "Select at least one, for example your browser. Only what you select goes through it.".to_string() } else if w.only { format!("{} selected. All others keep their normal connection.", w.apps.len()) } else { "Everything on this computer goes through it, except what you select.".into() }, 13.0, if w.bare() { t.ink } else { t.soft });
        ui.flow(id("vpn apps", 0), p, |ui, p| { let top = p.y; let mut p = r(p.x, p.y, p.w - 12.0, 1e6); self.apps(ui, cx, &mut p, &w); p.y - top }); ui.close();
        if go && done && !w.bare() { self.choice = None; self.run_next = w.id; } else if done && !go || out || shut { self.choice = None; }
    }
    fn free_window(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let (c, out) = Vpn::over(ui, (ui.size.0 - 40.0).min(1180.0), ui.size.1 - 60.0); let mut p = c.inset(24.0, 20.0); let shut = Vpn::head(ui, &mut p, "Select VPN");
        let was = self.picks.is_some(); ui.flow(id("vpn free", 0), p, |ui, p| { let top = p.y; let mut p = r(p.x, p.y, p.w - 12.0, 1e6); self.servers(ui, cx, &mut p); p.y - top }); ui.close(); if out || shut || !was && self.picks.is_some() { self.free_open = false; }
    }
    fn card(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, p: &Profile) -> Option<(Option<Profile>, String)> {
        let t = ui.t; let mut out = None; let on = p.ready(); let busy = self.busy.contains(&p.id); let wait = p.waits() || busy; let hit = ui.spot_on(id("way", &p.id), c, &p.name, 11.0, t.inner(), t.inner(), on); let marked = self.many.as_ref().map(|m| m.contains(&p.id)); if hit.click { if let Some(m) = &mut self.many { if !m.remove(&p.id) { m.insert(p.id.clone()); } } else { (self.chosen, self.choice) = (p.id.clone(), Some(false)); } } if hit.right { out = Some((Some(p.clone()), p.kind.clone())); } ui.rect(c, 0, if marked == Some(true) { t.bad } else if on && p.error.is_empty() { t.kinds[3] } else if p.broke() { t.bad } else { t.hair2 }, 11.0); if p.broke() && !self.into.as_ref().is_some_and(|i| *i == p.id) { red(ui, c.x + 14.0, c.y - 9.0); } let c = c.inset(14.0, 12.0);
        ui.art(&format!("logo/{}", what(&p.kind).3), r(c.x, c.y + 1.0, 34.0, 34.0)); let land = if p.exit.len() == 2 { p.exit.to_uppercase() } else if p.free() { self.sorted.flags.iter().find(|x| p.name == format!("Free, {}", name_of(x))).cloned().unwrap_or_default() } else { String::new() }; let left = if land.is_empty() { 0.0 } else { ui.place(&land, c.x + 46.0, c.y + 9.5, 18.0); 25.0 };
        if let Some(m) = marked { let w = c.w - 80.0 - left; ui.text(r(c.x + 46.0 + left, c.y, w, 19.0), &p.name, 14.0, t.ink, B, AL); ui.word(r(c.x + 46.0, c.y + 18.0, c.w - 80.0, 18.0), &p.face(), 12.0, t.soft); let b = r(c.right() - 20.0, c.y + 8.0, 18.0, 18.0); ui.rect(b, if m { t.bad } else { 0 }, if m { t.bad } else { t.faint }, 5.0); if m { ui.sign("check", b.x + 3.0, b.y + 3.0, 12.0, t.main().2); } ui.word(r(c.x, c.y + 48.0, c.w, 22.0), if p.on { "Runs now, and ends when you delete it" } else { "Off" }, 13.0, t.soft); return None; }
        let g = r(c.right() - 30.0, c.y, 32.0, 32.0); if ui.spot(id("gear", &p.id), g, &format!("Settings of {}", p.name), 8.0, 0, t.grid).click { out = Some((Some(p.clone()), p.kind.clone())); } ui.sign("gear", g.x + 8.0, g.y + 8.0, 16.0, t.soft); let w = c.w - 114.0;
        let d = r(g.x - 32.0, g.y, 32.0, 32.0); let sure = self.bin == p.id; let at = ui.spot(id("bin", &p.id), d, &format!("Delete {}", p.name), 8.0, 0, t.grid); if at.click { self.bin = if sure { String::new() } else { p.id.clone() }; } ui.sign("trash", d.x + 8.0, d.y + 8.0, 16.0, if sure || at.over { t.bad } else { t.soft });
        ui.text(r(c.x + 46.0 + left, c.y, w - left, 19.0), &p.name, 14.0, t.ink, B, AL); ui.word(r(c.x + 46.0, c.y + 18.0, w, 18.0), &p.face(), 12.0, t.soft);
        let leaks = p.ready() && p.only && p.kind != "Wire" && !(p.every && p.error.is_empty()) && p.apps.iter().any(|a| around(cx, a)); let looks = self.into.as_ref().is_some_and(|i| *i == p.id); if looks { ui.again(0.5); } let comes = if looks { Some(format!("Trying other servers, {:.0} s", cx.now - self.picks.unwrap_or(cx.now))) } else { self.comes(p) }; let says = if let Some(s) = &comes { s.clone() } else if !p.error.is_empty() { p.error.clone() } else if busy && !p.on { "One moment…".into() } else if p.waits() { format!("{}, {:.0} s", if p.says.is_empty() { "Starting" } else { &p.says }, cx.now - self.since.get(&p.id).unwrap_or(&cx.now)) } else if p.on && leaks { "Connected, but some goes around it".into() } else if p.on { format!("Connected, {}", p.who()) } else if p.bare() { "No app uses it yet".into() } else if let Some((q, _)) = self.clash(&p.id, p.only, &p.apps) { format!("Off, shares an app with {}", q.name) } else { format!("Off, {}", p.who()) }; let bad = comes.is_none() && !p.error.is_empty(); let ink = if comes.is_some() { t.fresh } else if bad { t.bad } else if leaks { t.fresh } else if p.on && !wait { t.kinds[3] } else if wait { t.fresh } else { t.faint };
        ui.dot(c.x + 4.0, c.y + 59.0, 8.0, ink); let hit = ui.hit_as(id("way says", &p.id), r(c.x, c.y + 48.0, c.w, 22.0), 1); if hit.over && says.len() > if bad { 76 } else { 36 } { ui.tip(&[(says.clone(), 0, false)]); } if hit.click { (self.chosen, self.choice) = (p.id.clone(), Some(false)); } if bad { ui.para(r(c.x + 16.0, c.y + 51.0, c.w - 16.0, 0.0), &says, 12.5, t.bad); } else { ui.word(r(c.x + 16.0, c.y + 48.0, c.w - 16.0, 22.0), &says, 13.0, t.body); } if p.on && wait { ui.meter(r(c.x, c.y + 74.0, c.w, 4.0), p.percent / 100.0, t.rx); }
        self.faces(ui, cx, r(c.x, c.y + 90.0, c.w, 34.0), p);
        let ready = !p.tunnel() || cx.counted(); let off = busy || comes.is_some() && !p.on || !p.on && !ready; let words = if p.on { if wait { "Stop" } else { "Disconnect" } } else { "Connect" }; let mut b = r(c.x, c.low() - 34.0, c.w, 34.0);
        // Deleting is two clicks: the sign above, and this button.
        if sure { let q = b.cut_right((b.w - 8.0) / 2.0); b.cut_right(8.0); if ui.press(id("bin yes", &p.id), b, "Delete", "trash", How::Red) { self.bin.clear(); self.delete(cx, p); } if ui.press(id("bin no", &p.id), q, "Keep", "", How::Plain) { self.bin.clear(); } return out; }
        // A free server that brings nothing: the next one is one press away. A profile that somebody made is never changed.
        if bad && p.free() && self.free.good.iter().any(|s| s.host != p.host) { let w = Ui::press_width("Another server", ""); if c.w > w + 130.0 && ui.press(id("way other", &p.id), b.cut_right(w), "Another server", "", if off || self.picks.is_some() { How::Off } else { How::Main }) { self.moved.remove(&p.id); self.other(cx, p); } b.cut_right(8.0); }
        if ui.press(id("way go", &p.id), b, words, if p.on { "pause" } else { "play" }, if off { How::Off } else if p.on { How::Plain } else { How::Main }) { self.run(cx, p, !p.on); } out
    }
    /// The apps inside a card, and the way to choose others.
    fn faces(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, p: &Profile) {
        let t = ui.t; let b = r(c.x, c.y, c.w, c.h); let hit = ui.spot(id("way apps", &p.id), b, &format!("Choose the apps for {}", p.name), 8.0, 0, t.raise); if hit.click { (self.chosen, self.choice) = (p.id.clone(), Some(false)); }
        let plus = r(c.x, c.y, c.h, c.h); let mut x = c.x; let kind = |a: &String| cx.known.iter().find(|k| k.app == *a).map(|k| (k.kind != "browser", k.path.clone())).or_else(|| cx.met.iter().find(|k| k.app == *a).map(|k| (true, k.path.clone()))).unwrap_or((true, a.clone()));
        let mut l: Vec<(bool, String)> = p.apps.iter().map(kind).collect(); l.sort(); if !p.only { let s = if l.is_empty() { "All apps" } else { "All but" }; let w = wide(s, 13.0, W) + 12.0; ui.word(r(x, c.y, w, c.h), s, 13.0, t.body); x += w; }
        let room = ((c.right() - x - 76.0) / 36.0).max(0.0) as usize; let more = l.len().saturating_sub(room); for (_, a) in l.iter().take(room) { cx.icon(ui, a, x, c.mid(), 28.0); x += 36.0; } if more > 0 { let s = format!("+{more}"); ui.word(r(x, c.y, 40.0, c.h), &s, 13.0, t.soft); x += wide(&s, 13.0, W) + 8.0; }
        let q = r(x + 1.0, plus.y + 3.0, 28.0, 28.0); ui.rect(q, 0, if hit.over { t.rx } else { t.hair2 }, 7.0); ui.sign("plus", q.x + 7.0, q.y + 7.0, 14.0, if hit.over { t.rx } else { t.soft }); if p.bare() { ui.word(r(x + 40.0, c.y, c.right() - x - 40.0, c.h), "Select apps", 13.0, t.body); }
    }
    /// Deletes many at once: mark them, and one button.
    fn several(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        if self.all.len() < 2 { self.many = None; } let t = ui.t; let mut c = p.cut_top(34.0); p.cut_top(10.0); let there: HashSet<String> = self.all.iter().map(|p| p.id.clone()).collect();
        if let Some(mut m) = self.many.take() {
            m.retain(|x| there.contains(x)); let n = m.len(); let mut stay = !ui.press_r(id("many stop", 0), &mut c, "Cancel", "", How::Plain);
            if ui.press_r(id("many all", 0), &mut c, if n == there.len() { "Select none" } else { "Select all" }, "", How::Plain) { m = if n == there.len() { HashSet::new() } else { there }; }
            if ui.press_r(id("many go", 0), &mut c, &format!("Delete {n}"), "trash", if n == 0 { How::Off } else { How::Red }) { for q in self.all.clone().iter().filter(|q| m.contains(&q.id)) { self.delete(cx, q); } stay = false; }
            ui.text(c, "Which profiles should go?", 15.0, t.ink, B, AL); if stay { self.many = Some(m); }
        } else { if self.all.len() > 1 && ui.press_r(id("many", 0), &mut c, "Delete several", "trash", How::Plain) { self.many = Some(HashSet::new()); self.bin.clear(); } ui.text(c, "Your profiles", 15.0, t.ink, B, AL); }
    }
    pub fn show_kinds(&mut self) { (self.many, self.kinds, self.choice, self.free_open) = (None, true, None, false); }
    pub fn show_apps(&mut self) { self.many = None; if let Some(p) = self.all.iter().find(|p| p.bare()) { (self.chosen, self.choice) = (p.id.clone(), Some(true)); } }
    pub fn many(&mut self) { self.many = Some(self.all.iter().take(1).map(|p| p.id.clone()).collect()); }
    fn delete(&mut self, cx: &mut Cx, p: &Profile) { if p.kind == "Wire" { cx.ask("vpn", "remove", Request::VpnProfile { id: p.id.clone(), name: String::new(), text: String::new() }); } else { self.ways(cx, "remove", json!({ "Remove": { "id": p.id } })); } }
    /// For the picture: the first profile was asked to go.
    pub fn bin(&mut self) { self.bin = self.all.first().map(|p| p.id.clone()).unwrap_or_default(); }
    pub fn each(&mut self) { (self.many, self.choice, self.kinds) = (None, None, false); (self.free_open, self.free_each) = (true, true); }
    /// Free servers. Whoever is signed in finds the tested ones of the website here at once, country by country. `whole`: there is no profile yet, so this is the first thing on the page.
    fn free(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let small = p.w < 760.0; let run = matches!(self.free.now.as_str(), "lists" | "tests"); let gets = self.free.now == "site" || self.linked && cx.waits("vpn", "free"); let some = self.free.good.iter().any(|s| s.kind != WEAK) || !self.free.good.is_empty() && self.free_kind > 0;
        let turn = self.free.turn; if self.linked { cx.every("vpn", "free", if run || gets { 0.5 } else if some { 30.0 } else { 3.0 }, || Job::Ways(json!({ "Free": { "Since": turn } }))); if run || gets { ui.again(0.5); } }
        let q = if self.free_open && self.free.good.len() > 60 { self.free_find.clone() } else { String::new() }; self.sorted.make(&self.free, self.free_kind, &q);
        // Whoever has no account sees a band with what there is. For the others it is one line.
        let c = p.cut_top(if self.linked { 40.0 } else { 76.0 }); let mut b = if self.linked { c } else { ui.rect(c, t.lit(), t.rx, 12.0); c.inset(20.0, 0.0) }; let y = c.mid();
        if !self.linked { if ui.press_r(id("free sign", 0), &mut b, if small { "Sign in" } else { "Sign in and use them" }, "open", How::Main) { cx.signup = true; } }
        else if run { if ui.press_r(id("free find", 0), &mut b, "Stop", "", How::Plain) { self.ways(cx, "free", json!({ "Free": "Stop" })); } }
        else { if ui.press_r(id("free best", 0), &mut b, if self.picks.is_some() { "Trying" } else if small { "Connect" } else { "Connect the fastest" }, "play", if self.picks.is_some() { How::Off } else { How::Main }) { self.pick(cx, json!({ "any": true })); } if ui.press_r(id("free open", 0), &mut b, "Select VPN", "vpn", How::Plain) { self.free_open = true; } if !small && ui.press_r(id("free add", 0), &mut b, "Add VPN", "plus", How::Plain) { self.kinds = true; } }
        if !self.linked && !small && b.w > 6.0 * 40.0 + 380.0 { let q = b.cut_right(6.0 * 40.0 + 10.0); for (i, l) in LANDS.iter().enumerate() { ui.place(l, q.x + i as f32 * 40.0, y, 32.0); } }
        let f = &self.free; let say = if !self.linked { "Already tested, from many countries. Yours as soon as you sign in, no searching.".into() } else if f.now == "tests" { format!("Trying {} of {}, {} work", f.done, f.total, f.good.len()) } else if run { "Looking through public lists".into() } else if let Some(t) = self.picks { ui.again(0.5); format!("Trying servers until one really works, {:.0} s", cx.now - t) } else if some { let n = f.good.iter().filter(|s| s.kind != WEAK).count(); format!("{n} server{} in {} countr{}, looked up by itself every minute", if n == 1 { "" } else { "s" }, self.sorted.flags.len(), if self.sorted.flags.len() == 1 { "y" } else { "ies" }) } else if gets { if f.found > 0 { format!("Getting your list, {} so far", f.found) } else { "Getting your list".into() } } else if !f.error.is_empty() { f.error.clone() } else { "None in your list now. Connect the fastest also looks in public lists.".into() };
        if self.linked { let h = wide("Free servers", 15.0, B) + 14.0; ui.text(r(b.x, c.y, h, c.h), "Free servers", 15.0, t.ink, B, AL); ui.word(r(b.x + h, c.y + 1.0, b.w - h, c.h), &say, 13.0, t.soft); } else { ui.text(r(b.x, y - 24.0, b.w, 26.0), "Free VPN servers", 18.0, t.ink, B, AL); ui.word(r(b.x, y + 3.0, b.w, 20.0), &say, 13.0, t.body); } if run { ui.meter(r(c.x + 14.0, c.low() - 8.0, c.w - 28.0, 4.0), f.done as f64 / f.total.max(1) as f64, t.rx); } p.cut_top(12.0);
    }
    /// All of them, in a window of their own.
    fn servers(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let long = self.free.good.len() > 60; if self.free.good.is_empty() { let c = p.cut_top(160.0); if self.free.now == "site" || cx.waits("vpn", "free") { ui.loads(c, "Getting your list"); } else { ui.none(c, "None in your list now. It is looked up again every minute."); } return; }
        // Which kind, and whether by country or one by one.
        let kinds = &self.sorted.kinds; let at = kinds.iter().position(|k| *k == self.free_kind).unwrap_or(0); let mut c = p.cut_top(40.0);
        if let Some(i) = ui.pick_l("free kind", &mut c, &kinds.iter().map(|k| KINDS[*k].1).collect::<Vec<_>>(), at) { self.free_kind = kinds[i]; } if let Some(i) = ui.pick_r("free each", &mut c, &["Countries", "Servers"], self.free_each as usize) { self.free_each = i == 1; }
        if long { let w = (c.w - 10.0).min(240.0); self.free_find = ui.find_r(id("free search", 0), &mut c, "Country or address", w); } p.cut_top(8.0);
        if KINDS[kinds[at]].0 == WEAK || KINDS[self.free_kind].0 == WEAK { let c = p.cut_top(44.0); p.cut_top(10.0); ui.rect(c, t.inner(), t.fresh, 9.0); ui.word(c.inset(16.0, 0.0), "These may not work: many connect and then bring no internet. The other kinds are the better choice.", 13.5, t.ink); }
        let good = &self.free.good; let clip = ui.at().0; if self.sorted.order.is_empty() { ui.none(p.cut_top(60.0), "Nothing fits this search."); }
        let (mut pick, mut save, mut over, mut of) = (None::<Server>, None, false, None::<String>);
        if !self.free_each {
            let n = ((p.w + 10.0) / 270.0).floor().max(1.0) as usize;
            for (i, (land, many, best)) in self.sorted.lands.iter().enumerate() { let best = &good[*best];
                let c = r(p.x, p.y + (i / n) as f32 * 80.0, p.w, 70.0).col(i % n, n, 10.0); let name = if land.is_empty() { "Unknown country" } else { name_of(land) }; let hit = ui.spot(id("free land", land), c, &format!("Connect the fastest in {name}"), 10.0, t.inner(), t.raise); ui.rect(c, 0, if hit.over { t.rx } else { t.hair2 }, 10.0);
                // Large the kind it would connect with, the flag no larger than the name beside it.
                ui.art(&format!("logo/{}", what(&best.kind).3), r(c.x + 16.0, c.mid() - 18.0, 36.0, 36.0)); ui.place(land, c.x + 68.0, c.y + 24.5, 18.0); ui.text(r(c.x + 93.0, c.y + 14.0, c.w - 137.0, 21.0), name, 14.5, t.ink, B, AL); ui.word(r(c.x + 68.0, c.y + 36.0, c.w - 112.0, 19.0), &if best.bad { format!("{many} server{}", if *many == 1 { "" } else { "s" }) } else { format!("{many} server{}, {} ms", if *many == 1 { "" } else { "s" }, best.ms) }, 12.5, t.soft); if best.bad { red(ui, c.right() - 44.0 - TAG, c.y + 35.0); } if hit.click { of = Some(land.clone()); } ui.sign("play", c.right() - 34.0, c.mid() - 9.0, 18.0, if hit.over { t.rx } else { t.soft });
            } p.cut_top(self.sorted.lands.len().div_ceil(n) as f32 * 80.0);
        } else {
            // Only the lines on the screen are made, however many there are.
            let n = ((p.w + 8.0) / 300.0).floor().max(1.0) as usize; let line = |y: f32| ((y - p.y) / 62.0).floor().max(0.0) as usize * n; let (from, to) = (line(clip.y), line(clip.low()) + n);
            for (i, s) in self.sorted.order.iter().enumerate().take(to).skip(from).map(|(i, s)| (i, &good[*s])) {
                let c = r(p.x, p.y + (i / n) as f32 * 62.0, p.w, 54.0).col(i % n, n, 8.0); let name = format!("{}:{}", s.host, s.port); let hit = ui.spot(id("free one", (s.kind.as_str(), &name)), c, &format!("Connect {name}"), 9.0, t.inner(), t.raise); if hit.click { pick = Some(s.clone()); } ui.rect(c, 0, if hit.over { t.rx } else if s.bad { t.bad } else { t.hair2 }, 9.0); ui.art(&format!("logo/{}", what(&s.kind).3), r(c.x + 13.0, c.mid() - 14.0, 28.0, 28.0)); ui.place(&s.country, c.x + 54.0, c.y + 17.5, 17.0);
                ui.word(r(c.x + 77.0, c.y + 8.0, c.w - 187.0, 19.0), if s.country.is_empty() { "Unknown country" } else { name_of(&s.country) }, 13.5, t.ink); ui.text(r(c.x + 54.0, c.y + 28.0, c.w - 98.0, 17.0), &format!("{} {name}", what(&s.kind).1), 11.5, t.soft, N, AL); if s.bad { red(ui, c.right() - 46.0 - TAG, c.y + 9.0); } else { ui.num(r(c.right() - 118.0, c.y + 8.0, 74.0, 19.0), &format!("{} ms", s.ms), 12.0, t.soft); }
                let b = r(c.right() - 40.0, c.mid() - 16.0, 32.0, 32.0); let hit = ui.spot(id("free keep", (s.kind.as_str(), &name)), b, "Only save it", 7.0, 0, t.hair2); ui.sign("save", b.x + 8.0, b.y + 8.0, 16.0, if hit.over { t.ink } else { t.soft }); if hit.over { over = true; } if hit.click { (save, pick) = (Some(s.clone()), None); }
            } p.cut_top(self.sorted.order.len().div_ceil(n) as f32 * 62.0);
        }
        if good.iter().any(|s| s.bad) { let h = ui.para(r(p.x + 2.0, p.y + 2.0, p.w - 4.0, 0.0), "Red ones did not work from this computer in the last half hour. PcPiper reports them, and the website checks them and gives you others.", 12.5, t.body); p.cut_top(h + 6.0); }
        let h = ui.para(r(p.x + 2.0, p.y + 2.0, p.w - 4.0, 0.0), "Other people run these servers and can see which sites you open. Good for a blocked page, not for a password on a site without https.", 12.5, t.soft); p.cut_top(h + 14.0);
        if self.picks.is_none() { if let Some(s) = pick { self.pick(cx, json!({ "first": [s.host, s.port], "kind": s.kind, "land": s.country, "any": true })); } else if let Some(land) = of { let kind = Some(KINDS[self.free_kind].0).filter(|k| !k.is_empty()); self.pick(cx, json!({ "land": land, "kind": kind, "any": true })); } }
        if let Some(s) = save { self.take(cx, &s, false, None); cx.say("Saved. Connect it from your profiles whenever you like."); } if over { ui.tip(&[("Only save it, connect later".into(), 0, false)]); }
    }
    /// Many of these servers are gone within minutes or open encrypted pages, so they are tried first and the first good one is taken.
    fn pick(&mut self, cx: &mut Cx, v: Value) { self.picks = Some(cx.now); self.ways(cx, "pick", json!({ "Pick": v })); }
    /// No free server works, and the person wants to be connected: Tor does it, slower but with thousands of volunteers behind it.
    fn tor(&mut self, cx: &mut Cx, from: Option<&Profile>) {
        let from = from.cloned(); if let Some(f) = from.as_ref().filter(|f| f.on) { self.run(cx, f, false); }
        cx.say("No free server works just now, so Tor connects you. It is slower, but it gets through."); if let Some(p) = self.all.iter().find(|p| p.kind == "Tor" && p.exit.is_empty() && from.as_ref().is_none_or(|f| p.bare() || (p.only, &p.apps) == (f.only, &f.apps))).cloned() { if !p.on { if let Some(f) = from.filter(|_| p.bare()) { self.keep(cx, &p, f.only, f.apps); } self.chosen = p.id.clone(); self.run_next = p.id; } return; }
        let id = number(); self.gives = from.map(|f| (id.clone(), f.only, f.apps)); self.ways(cx, format!("save {id} go"), json!({ "Save": { "id": id, "name": "Tor", "kind": "Tor", "host": "", "port": 0, "user": "", "password": "", "exit": "", "file": null } }));
    }
    /// The same profile with another server that works, from the same country if there is one.
    fn other(&mut self, cx: &mut Cx, p: &Profile) {
        let land = Some(p.exit.clone()).filter(|c| c.len() == 2).or_else(|| self.free.good.iter().find(|s| s.host == p.host).map(|s| s.country.clone())).or_else(|| self.sorted.flags.iter().find(|c| p.name == format!("Free, {}", name_of(c))).cloned());
        let not: Vec<String> = self.all.iter().map(|q| q.host.clone()).collect(); (self.picks, self.into) = (Some(cx.now), Some(p.id.clone())); self.ways(cx, format!("pick {}", p.id), json!({ "Pick": { "land": land, "any": true, "not": not } }));
    }
    /// Makes a profile of a found server, and connects it if that is wanted.
    fn take(&mut self, cx: &mut Cx, s: &Server, go: bool, into: Option<&Profile>) { let id = into.map_or_else(number, |p| p.id.clone()); let word = if s.file { "vpn" } else { "" }; let land = if s.country.is_empty() { "Free server".into() } else { format!("Free, {}", name_of(&s.country)) }; let land = into.filter(|p| !p.free()).map_or(land, |p| p.name.clone()); self.ways(cx, format!("save {id} {}", if go { "go" } else { "" }), json!({ "Save": { "id": id, "name": land, "kind": s.kind, "host": s.host, "port": s.port, "user": word, "password": word, "exit": if s.country.len() == 2 { s.country.as_str() } else { "" }, "file": null } })); }
    /// The apps of one profile, browsers first: most people want nothing else.
    fn apps(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, w: &Profile) {
        let t = ui.t; let mut some = everyone(cx); some.retain(|a| !own_way(&a.app)); let there: HashSet<&str> = some.iter().map(|a| a.app.as_str()).collect(); let more: Vec<_> = w.apps.iter().filter(|a| !there.contains(a.as_str())).map(|k| Some1 { app: k.clone(), title: crate::own_name(k).into(), path: k.clone(), idle: true, sort: sorts::ADVANCED, rank: 2, ..Default::default() }).collect(); some.extend(more);
        let mut bar = p.cut_top(40.0); p.cut_top(8.0); let words = ["Only selected apps", "All except selected"]; if let Some(i) = ui.pick_l("vpn mode", &mut bar, &words, !w.only as usize) { self.keep(cx, w, i == 0, w.apps.clone()); } bar.cut_left(10.0); let wide_ = bar.w.min(260.0); let q = ui.find_r(id("vpn find", 0), &mut bar, "Find an app", wide_);
        let n = self.exits.get(&w.exit.to_uppercase()).copied().unwrap_or(0); if w.kind == "Tor" && !w.exit.is_empty() && !self.exits.is_empty() && n < FEW {
            let land = name_of(&w.exit.to_uppercase()).to_string(); let c = p.cut_top(52.0); p.cut_top(12.0); ui.rect(c, t.inner(), t.hair2, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); if ui.press_r(id("any land", 0), &mut b, "Use any country", "", How::Main) { self.ways(cx, "keep", json!({ "Save": { "id": w.id, "name": w.name, "kind": "Tor", "host": "", "port": 0, "user": "", "password": null, "exit": "" } })); } ui.word(b, &if n > 0 { format!("Only {n} volunteers let Tor traffic out in {land} now, so this may take minutes or fail.") } else { format!("Nobody lets Tor traffic out in {land} now, so this can not work.") }, 14.0, t.ink);
        } else if w.tunnel() && !cx.counted() { needs(ui, cx, p, TIGHT); }
        if w.ready() && !w.note.is_empty() { let c = p.cut_top(64.0); p.cut_top(12.0); ui.rect(c, t.inner(), t.fresh, 9.0); let b = c.inset(16.0, 0.0); ui.text(r(b.x, b.y + 11.0, b.w, 20.0), "It works, but apps that ignore proxies go around it", 14.0, t.ink, B, AL); ui.word(r(b.x, b.y + 33.0, b.w, 18.0), &w.note, 12.5, t.soft); }
        // Some apps take no notice of the proxy setting of Windows, and nobody should find that out later.
        let past: Vec<String> = if w.on && w.kind != "Wire" && !w.every { let mut l: Vec<_> = everyone(cx).into_iter().filter(|a| !own_way(&a.app) && w.apps.contains(&a.app) == w.only && around(cx, &a.app)).map(|a| a.title).collect(); l.dedup(); l } else { vec![] };
        if w.guard && w.on || !past.is_empty() {
            let c = p.cut_top(64.0); p.cut_top(12.0); ui.rect(c, t.inner(), if w.guard { t.hair2 } else { t.fresh }, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); let admin = cx.counted();
            if ui.press_r(id("guard", 0), &mut b, if w.guard { "Let them" } else { "Stop that" }, "", if w.guard { How::Plain } else { How::Main }) { if !admin && !w.guard { cx.count(); } else { self.ways(cx, "keep", json!({ "Guard": { "id": w.id, "on": !w.guard } })); } }
            if !w.guard && ui.press_r(id("take too", 0), &mut b, "Take them too", "", How::Plain) { if !self.relay.as_ref().is_some_and(|r| r.fyre) { self.get(cx, "Fyre"); } self.ways(cx, "keep", json!({ "Every": { "id": w.id, "on": true } })); }
            let names = past.iter().take(3).cloned().collect::<Vec<_>>().join(", ") + if past.len() > 3 { " and more" } else { "" }; let (a, z) = if w.guard { ("No chosen app gets around it".to_string(), "Direct connections of these apps are closed. An app that knows no proxy stays offline.".to_string()) } else { (format!("{} app{} around {}: {names}", past.len(), if past.len() == 1 { " goes" } else { "s go" }, w.name), "They ignore the proxy setting of Windows, or were connected before. Starting them again often helps.".into()) }; ui.text(r(b.x, b.y + 11.0, b.w, 20.0), &a, 14.0, t.ink, B, AL); ui.word(r(b.x, b.y + 33.0, b.w, 18.0), &z, 12.5, t.soft);
        }
        let mut turn = None; let every: Vec<Some1> = some.into_iter().filter(|a| fits(a, &q)).collect(); if every.is_empty() { ui.none(p.cut_top(60.0), "No app has this name."); return; }
        if !q.is_empty() { self.tiles(ui, cx, p, w, &every, &mut turn); } else {
            let (first, rest): (Vec<Some1>, Vec<Some1>) = every.into_iter().partition(|a| a.rank == 0);
            if !first.is_empty() { let c = p.cut_top(32.0); ui.title(c, "Browsers", ""); self.tiles(ui, cx, p, w, &first, &mut turn); p.cut_top(8.0); }
            if !rest.is_empty() {
                let mut c = p.cut_top(42.0); p.cut_top(8.0); let h = wide("Other apps", 14.0, B) + 16.0; ui.title(c.cut_left(h), "Other apps", ""); let end = c.cut_right(Ui::press_width("Select none", "")); c.cut_right(10.0); let chosen = rest.iter().filter(|a| w.apps.contains(&a.app)).count(); let tab = sorts::tabs(ui, "vpn kinds", &mut c, &rest, chosen, &mut self.tab);
                let some: Vec<Some1> = rest.into_iter().filter(|a| sorts::fits(a, tab, w.apps.contains(&a.app))).collect(); let left = some.iter().any(|a| !w.apps.contains(&a.app));
                if !some.is_empty() && ui.press(id("vpn every", 0), r(end.x, end.mid() - 16.0, end.w, 32.0), if left { "Select all" } else { "Select none" }, "", How::Plain) { let mut n = w.apps.clone(); for a in &some { if left { n.insert(a.app.clone()); } else { n.remove(&a.app); } } self.keep(cx, w, w.only, n); }
                self.tiles(ui, cx, p, w, &some, &mut turn);
            }
        }
        if let Some(a) = turn { let mut n = w.apps.clone(); if !n.remove(&a) { n.insert(a); } self.keep(cx, w, w.only, n); }
    }
    fn tiles(&self, ui: &mut Ui, cx: &mut Cx, p: &mut R, w: &Profile, some: &[Some1], turn: &mut Option<String>) {
        let t = ui.t; let n = cols(p.w);
        for (i, a) in some.iter().enumerate() {
            let c = tile(*p, i, n); if !ui.seen(c) { continue; } let on = w.apps.contains(&a.app); let through = on == w.only; let taken = if through { None } else { self.all.iter().find(|q| q.on && q.id != w.id && q.apps.contains(&a.app) == q.only) }; let leak = through && w.on && w.kind != "Wire" && !(w.every && w.error.is_empty()) && around(cx, &a.app); let hit = ui.spot_on(id("vpn app", &a.app), c, &a.title, 9.0, if through { t.chosen } else { t.inner() }, t.raise, on); if hit.click { *turn = Some(a.app.clone()); } if hit.right { let m = cx.app_items(&a.app, &a.title, &a.path); cx.menu(ui.mouse, m); } ui.rect(c, 0, if through { t.hair2 } else { t.hair }, 9.0);
            cx.icon(ui, &a.path, c.x + 14.0, c.mid(), 30.0); ui.word(r(c.x + 56.0, c.y + 11.0, c.w - 96.0, 20.0), &a.title, 14.0, t.ink); let said; ui.word(r(c.x + 56.0, c.y + 32.0, c.w - 96.0, 18.0), if through { if leak { "Some goes around it" } else if w.ready() { "Goes through it" } else { "Will go through it" } } else if let Some(q) = taken { said = format!("Goes through {}", q.name); &said } else if a.idle { "Not running" } else { "Normal connection" }, 12.0, if leak { t.fresh } else { t.soft });
            let b = r(c.right() - 32.0, (c.mid() - 9.0).round(), 18.0, 18.0); ui.rect(b, if on { t.main().0 } else { 0 }, if on { t.main().0 } else { t.faint }, 5.0); if on { ui.sign("check", b.x + 3.0, b.y + 3.0, 12.0, t.main().2); }
        }
        p.cut_top(some.len().div_ceil(n) as f32 * (TILE + 10.0));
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
                let c = p.cut_top(58.0); ui.line(c.x, c.y, c.w); ui.word(r(c.x, c.y + 9.0, c.w - 120.0, 20.0), a, 14.0, t.ink); ui.word(r(c.x, c.y + 29.0, c.w - 60.0, 18.0), b, 12.0, t.soft); match i { 0 => if ui.toggle(id("relay system", 0), c.right(), c.mid(), system, true, a) { self.ways(cx, "keep", json!({ "System": { "on": !system } })); }, 1 => if ui.toggle(id("relay every", 0), c.right(), c.mid(), q.every, true, a) { if !q.every && !fyre { self.get(cx, "Fyre"); } self.ways(cx, "keep", json!({ "Every": { "id": q.id, "on": !q.every } })); }, _ => { let w = Ui::press_width("Copy login", ""); if ui.press(id("login", 0), r(c.right() - w, c.mid() - 16.0, w, 32.0), "Copy login", "", How::Plain) { self.ways(cx, format!("key {}", q.id), json!("Key")); } } }
            } }
        }
        // The lowest row
        let mut b = p.cut_low(36.0); let new = e.p.is_none(); let mut save = ui.press_r(id("save way", 0), &mut b, if new { "Save and connect" } else { "Save" }, "", How::Main); let mut go = new; if ui.enter && !e.list { save = true; } if new && ui.press_r(id("only save", 0), &mut b, "Save", "", How::Plain) { save = true; go = false; }
        if let Some(q) = &e.p { let now = self.all.iter().find(|p| p.id == q.id).cloned().unwrap_or(q.clone());
            if ui.press_l(id("remove way", 0), &mut b, if e.sure { "Remove it now?" } else { "Remove" }, "", if e.sure { How::Red } else { How::Plain }) { if e.sure { self.delete(cx, q); close = true; } else { e.sure = true; } }
            if kind != "Wire" && (now.percent >= 100.0 || !matches!(kind.as_str(), "Tor" | "Ovpn")) && ui.press_l(id("test way", 0), &mut b, if e.testing { "Testing…" } else { "Test" }, "", if e.testing { How::Off } else { How::Plain }) { e.testing = true; self.ways(cx, format!("test {}", q.id), json!({ "Test": { "id": q.id } })); }
            if kind == "Tor" && now.ready() && ui.press_l(id("renew", 0), &mut b, "New identity", "", How::Plain) { self.ways(cx, "renew", json!({ "Renew": { "id": q.id } })); }
        }
        if let Some(c) = choose { if kind == "Card" { self.adapters(ui, c, &mut e); } else { self.countries(ui, c, &mut e); } } ui.close();
        if save {
            let get = |k: &str| ui.typed(field(k)); let name = get("name"); let tag = format!("save {} {}", e.id, if go { "go" } else { "" });
            if kind == "Wire" { match &e.file { Some(f) => cx.ask("vpn", tag, Request::VpnProfile { id: e.id.clone(), name, text: f.1.clone() }), None if new => cx.say("Choose a WireGuard file first."), None if e.p.as_ref().is_some_and(|p| p.name != name) => cx.say("Choose the file again to change this profile."), None => close = true } }
            else { let (user, pass) = (get("user"), get("pass")); let password = if !pass.is_empty() { json!(pass) } else if !new && !user.is_empty() { Value::Null } else { json!("") }; let tor = kind == "Tor"; self.ways(cx, tag, json!({ "Save": { "id": e.id, "name": if name.is_empty() && tor { "Tor".into() } else { name }, "kind": kind, "places": if new { Value::Null } else { json!(get("places")) }, "host": if kind == "Card" { e.card.clone() } else { get("host") }, "port": get("port").trim().parse::<u16>().unwrap_or(w.4), "user": user, "password": password, "exit": e.exit.clone(), "file": e.file.as_ref().map(|f| f.1.clone()) } })); }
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
}
#[cfg(test)]
mod list_tests {
    use super::*;
    #[test]
    fn a_long_list_is_sorted_once() {
        let one = |i: usize| Server { kind: ["Http", "Ovpn"][i % 2].into(), host: format!("8.8.{}.{}", i / 250, i % 250), port: 1, country: ["JP", "DE", ""][i % 3].into(), ms: 1000 - (i % 900) as u32, file: i % 2 == 1, bad: false };
        let f = Free { good: (0..100_000).map(one).collect(), turn: 1, ..Default::default() }; let mut s = Sorted::default(); let t = std::time::Instant::now(); s.make(&f, 0, ""); println!("sorted in {:?}", t.elapsed());
        assert_eq!((s.order.len(), s.lands.len(), s.flags.len(), &s.kinds), (50_000, 3, 3, &vec![0, 1, 4])); assert!(s.order.is_sorted_by_key(|i| f.good[*i].ms) && s.lands.iter().all(|l| !f.good[l.2].file) && s.lands.iter().map(|l| l.1).sum::<usize>() == 50_000 && s.order.iter().all(|i| f.good[*i].kind == "Http"));
        let t = std::time::Instant::now(); for _ in 0..1000 { s.make(&f, 0, ""); } assert!(t.elapsed().as_millis() < 50); s.make(&f, 4, "japan"); assert!(s.lands.len() == 1 && s.order.iter().all(|i| f.good[*i].kind == "Ovpn" && f.good[*i].country == "JP")); s.make(&f, 0, "8.8.7.7"); assert!(s.order.iter().all(|i| f.good[*i].host.contains("8.8.7.7")) && !s.order.is_empty()); s.make(&f, 0, "nowhere"); assert!(s.order.is_empty() && s.lands.is_empty());
    }
}
