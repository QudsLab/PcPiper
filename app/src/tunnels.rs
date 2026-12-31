// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Proxies, Tor and OpenVPN, through the relay in this program. Only OpenVPN needs administrator rights: the
//! collector starts it.
//! They are off when the program starts, and the proxy setting of Windows is given back when it ends.
#[path = "ready.rs"]
mod ready;
use crate::backend;
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, sync::{Mutex, MutexGuard}, time::{Duration, Instant}};
use whoisthere_core::{geo, free, fyre::{self, Fyre}, model::{Guard, Reply, Request, Tunneled}, ovpn, parts, relay::{self, dial, reaches, Kind, Places, Relay, Route, Trip}, tor::{self, Tor}, win::{fetch, lan, locked_for_me, proxy}, Res};

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Profile {
    id: String, name: String, kind: Kind,
    #[serde(default)] host: String,
    #[serde(default)] port: u16,
    #[serde(default)] user: String,
    /// As Windows locked it for this person, in hexadecimal.
    #[serde(default)] secret: String,
    /// Tor: the country where it comes out.
    #[serde(default)] exit: String,
    only: bool, apps: HashSet<String>,
    /// Also apps that ignore the proxy setting of Windows, with ProxiFyre.
    #[serde(default)] every: bool,
    /// Its apps may not reach the internet around it.
    #[serde(default)] guard: bool,
    /// Only for these servers, as the person wrote them.
    #[serde(default)] places: String,
}
#[derive(Deserialize, Debug)]
pub enum Do {
    State,
    /// A password of null keeps the one that is there.
    Save { id: String, name: String, kind: Kind, host: String, port: u16, user: String, password: Option<String>, exit: String, /** The text of an OpenVPN file. */ #[serde(default)] file: Option<String>, /** Nothing keeps what is there. */ #[serde(default)] places: Option<String> },
    Apps { id: String, only: bool, apps: HashSet<String> },
    Every { id: String, on: bool },
    Remove { id: String },
    Run { id: String, on: bool },
    /// The same for a WireGuard profile, which the collector keeps.
    Wire { id: String, on: bool },
    WireApps { id: String, only: bool, apps: Vec<String> },
    /// The programs that all of this needs, and the page that brings them.
    Ready(ready::Do),
    /// Whether the proxy setting of Windows leads here.
    System { on: bool },
    /// Opens one connection through a running or stopped profile and says how long it took.
    Test { id: String },
    Renew { id: String },
    /// How many ways out Tor has in each country.
    Exits,
    /// The network cards that are there: VPN programs have one each.
    Cards,
    /// Programs of others that some profiles need, and what is known about them.
    Parts,
    /// Fetches one, after the person agreed.
    Take(parts::Id),
    StopTake,
    /// Its apps may not go around it, or may again.
    Guard { id: String, on: bool },
    Drop(parts::Id),
    /// Opens the terms or the page of a part in the browser.
    Terms(parts::Id),
    /// Free servers from public lists.
    Free(free::Do),
    /** The first free server that works now. */ Pick { #[serde(default)] land: Option<String>, #[serde(default)] any: bool, #[serde(default)] kind: Option<Kind>, #[serde(default)] not: Vec<String>, #[serde(default)] first: Option<(String, u16)> },
    /// The password with which Proxifier and the like may name a profile.
    Key,
}
#[derive(Serialize)]
pub struct Line { id: String, name: String, kind: Kind, host: String, port: u16, user: String, has_password: bool, exit: String, only: bool, apps: HashSet<String>, every: bool, guard: bool, places: String, on: bool, percent: u8, says: String, error: String, /** It works, but something about it should be known. */ note: String }
/// How a WireGuard tunnel does.
#[derive(Serialize, Default)]
pub struct WireLine { percent: u8, says: String, error: String, note: String }
#[derive(Serialize)]
pub struct State { all: Vec<Line>, wires: HashMap<String, WireLine>, system: bool, port: Option<u16>, tor: bool, ovpn: bool, fyre: bool, /** Other programs here that can lead apps to the relay. */ others: Vec<&'static str>, trips: Vec<Trip> }

/// Whether the internet really comes through a way, and not only whether the way is there.
struct Health { /** It refuses ordinary sites. */ picky: bool, good: bool, ever: bool, fails: u32, since: Instant, next: Instant }
impl Health { fn new() -> Health { let t = Instant::now(); Health { picky: false, good: false, ever: false, fails: 0, since: t, next: t } } }
/// The WireGuard tunnel that runs.
#[derive(Clone)]
struct Lead { id: String, name: String, ip: String, /** Windows sends everything through it. */ whole: bool, only: bool, apps: HashSet<String> }
/// So long an OpenVPN server may take to let us in.
const PATIENCE: Duration = Duration::from_secs(60);
const NOTHING: &str = "Connected, but no internet comes through it now.";

#[derive(Default)]
struct All { /** OpenVPN tunnels that were not up yet, and since when. */ tries: HashMap<String, Instant>, wire: Option<Lead>, health: HashMap<String, Health>, /** The checks run. */ looks: bool, system: bool, profiles: Vec<Profile>, on: HashSet<String>, relay: Option<Relay>, tors: HashMap<String, Tor>, tunnels: HashMap<String, Tunneled>, errors: HashMap<String, String>, before: Option<proxy::Setting>, fyre: Option<Fyre>, fyre_error: String, /** It was wanted and is not here yet. */ fyre_lacks: bool }
static ALL: Mutex<Option<All>> = Mutex::new(None);
fn all() -> MutexGuard<'static, Option<All>> { ALL.lock().unwrap_or_else(|e| e.into_inner()) }

fn setting(key: &str) -> Option<String> { match backend::ask(&Request::Setting { key: key.into() }) { Ok(Reply::Setting(s)) => s, _ => None } }
fn keep(key: &str, value: String) -> Res<()> { match backend::ask(&Request::Set { key: key.into(), value })? { Reply::Error(e) => Err(e.into()), _ => Ok(()) } }
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect() }
fn password(p: &Profile) -> Res<String> { if p.secret.is_empty() { return Ok(String::new()); } Ok(String::from_utf8(locked_for_me(&unhex(&p.secret), false).ok_or("Another person or computer locked this password. Type it again.")?)?) }

/// What the collector says about the WireGuard tunnel.
fn wire() -> Option<Lead> { match backend::ask(&Request::Vpn) { Ok(Reply::Vpn(v)) => { let ip = v.ip; v.all.into_iter().find(|w| w.on).map(|w| Lead { whole: !w.only && w.apps.is_empty(), id: w.id, name: w.name, ip, only: w.only, apps: w.apps.into_iter().collect() }) } _ => None } }
/// Another VPN on this computer, which often stands in the way.
fn other(ours: &[String]) -> Option<String> {
    const MARKS: [&str; 10] = ["wireguard tunnel", "wintun", "wiresock", "tap-windows", "data channel offload", "nordlynx", "tailscale", "vpn", "warp", "fortinet"];
    lan::cards().into_iter().find(|(name, what, ip)| { let w = what.to_lowercase(); name != whoisthere_core::vpn::CARD && MARKS.iter().any(|m| w.contains(m)) && ip.is_some_and(|i| !ours.contains(&i.to_string())) }).map(|c| c.0)
}

/// What the collector says about the OpenVPN tunnels.
fn tunnels() -> HashMap<String, Tunneled> { match backend::ask(&Request::Ovpn) { Ok(Reply::Ovpn(l)) => l.into_iter().map(|t| (t.id.clone(), t)).collect(), _ => HashMap::new() } }
fn file_key(id: &str) -> String { format!("relay.file.{id}") }
fn tunnel(p: &Profile, on: bool) -> Res<()> {
    let text = if on { String::from_utf8(setting(&file_key(&p.id)).filter(|s| !s.is_empty()).and_then(|s| locked_for_me(&unhex(&s), false)).ok_or("Choose the OpenVPN file again.")?)? } else { String::new() };
    match backend::ask(&Request::OvpnRun { id: p.id.clone(), text, user: p.user.clone(), password: if on { password(p)? } else { String::new() } })? { Reply::Error(e) => Err(e.into()), _ => Ok(()) }
}

/// Made once and kept, so what the person typed into Proxifier stays right.
fn key() -> Res<String> {
    if let Some(k) = setting("relay.key").and_then(|s| locked_for_me(&unhex(&s), false)).and_then(|b| String::from_utf8(b).ok()) { return Ok(k); }
    let k = hex(&fetch::random::<12>().ok_or("Windows gave no random number.")?);
    keep("relay.key", hex(&locked_for_me(k.as_bytes(), true).ok_or("Windows could not lock the password.")?))?;
    Ok(k)
}
/// Programs that carry the connections out: led back here they would go round in circles.
fn carriers() -> Vec<String> {
    let own = std::env::current_exe().ok();
    own.into_iter().chain([parts::Id::Tor, parts::Id::Ovpn, parts::Id::Wire].into_iter().filter_map(parts::found)).map(|p| p.to_string_lossy().to_lowercase()).chain([fyre::EXE.to_lowercase()]).chain(tor::browsers().into_iter().flat_map(|t| { let own = t.ancestors().nth(3).map(|d| d.join("firefox.exe")); own.into_iter().chain([t]).collect::<Vec<_>>() }).map(|p| p.to_string_lossy().to_lowercase())).collect()
}

/// Which apps take a way: only these, or all but these.
type Who<'a> = (bool, &'a HashSet<String>);
const CHOOSE: &str = "Select at least one app for it first.";
/// An app that takes both ways. Some without a name: all apps do.
fn both(a: Who, b: Who) -> Option<Option<String>> {
    let first = |l: &HashSet<String>, out: &HashSet<String>, not: bool| { let mut l: Vec<&String> = l.iter().filter(|x| relay::chosen(out, std::slice::from_ref(*x)) != not).collect(); l.sort(); l.first().map(|x| Some(x.to_string())) };
    match (a.0, b.0) { (true, true) => first(a.1, b.1, false), (true, false) => first(a.1, b.1, true), (false, true) => first(b.1, a.1, true), (false, false) => Some(None) }
}
/// Tor Browser brings its own way. A second one around it is slower, stands out, and often breaks it.
fn tor_browser(path: &str) -> bool { let p = path.to_lowercase(); p.contains("\\tor browser\\") || p.contains("/tor browser") }
/// Every profile also takes apps that ignore proxies.
fn ease(p: &mut Profile) { p.every = true; }
/// Where a free server stands, also when its list did not say so.
fn land(p: &Profile) -> String { if p.exit.is_empty() && p.kind != Kind::Tor && p.name.starts_with("Free") { if let Ok(ip) = p.host.parse() { return geo::country(ip).into(); } } p.exit.clone() }
fn wire_route(w: &Lead) -> Res<Route> { Ok(Route { id: w.id.clone(), kind: Kind::Wire, host: w.ip.clone(), port: 0, user: String::new(), password: String::new(), only: w.only, apps: w.apps.clone(), places: Places::read("")? }) }
impl All {
    fn load() -> All {
        let mut a = All { system: setting("relay.system").as_deref() != Some("false"), profiles: setting("relay.profiles").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(), ..Default::default() };
        // Once: also apps that ignore the proxy setting.
        if setting("relay.eased").is_none() { for p in &mut a.profiles { ease(p); } if a.save().is_ok() { let _ = keep("relay.eased", "true".into()); } } else if setting("relay.picks").is_none() { for p in a.profiles.iter_mut().filter(|p| p.apps.is_empty()) { p.only = true; } let _ = a.save(); } // an unreleased version had set these to all apps
        let _ = keep("relay.picks", "true".into()); for p in &mut a.profiles { p.apps.retain(|x| !tor_browser(x)); }
        a
    }
    /// What the collector should hold back. Where ProxiFyre leads an app here, nothing may stand in its way.
    fn guards(&self) -> Vec<Guard> { self.profiles.iter().filter(|p| p.guard && !p.every && self.on.contains(&p.id)).map(|p| Guard { only: p.only, apps: p.apps.iter().cloned().collect(), free: carriers() }).collect() }
    fn save(&self) -> Res<()> { keep("relay.profiles", serde_json::to_string(&self.profiles)?) }
    fn find(&mut self, id: &str) -> Res<&mut Profile> { self.profiles.iter_mut().find(|p| p.id == id).ok_or_else(|| "This profile is gone.".into()) }
    fn route(&self, p: &Profile) -> Res<Route> {
        let (host, port) = match p.kind {
            Kind::Tor => ("127.0.0.1".into(), self.tors.get(&p.id).map_or(1, |t| t.socks)), // after a crash nothing answers there, and nothing goes straight
            Kind::Wire => return Err("WireGuard profiles are kept elsewhere.".into()),
            Kind::Ovpn => (self.tunnels.get(&p.id).map_or(String::new(), |t| t.ip.clone()), 0),
            _ => (p.host.clone(), p.port),
        };
        Ok(Route { id: p.id.clone(), kind: p.kind, host, port, user: p.user.clone(), password: password(p)?, only: p.only, apps: p.apps.clone(), places: Places::read(&p.places)? })
    }
    /// Brings the relay, Tor and the setting of Windows in line with what is switched on.
    fn apply(&mut self) -> Res<()> {
        self.tors.retain(|id, _| self.on.contains(id));
        let mut routes = vec![];
        for p in &self.profiles { if self.on.contains(&p.id) { routes.push(self.route(p)?); } }
        // Chosen apps go into WireGuard from here; for everything Windows does it alone.
        if let Some(w) = self.wire.as_ref().filter(|w| !w.whole) { routes.push(wire_route(w)?); }
        if routes.is_empty() { self.fyre = None; self.fyre_error.clear(); self.give_back(); self.relay = None; return Ok(()); }
        if self.relay.is_none() { let r = Relay::start()?; r.key(key()?); self.relay = Some(r); std::thread::spawn(tell); }
        let relay = self.relay.as_ref().unwrap();
        relay.routes(routes);
        let port = relay.port();
        self.lead(port);
        if !self.system { self.give_back(); return Ok(()); }
        if self.before.is_none() {
            let now = proxy::read().ok_or("Windows did not say which proxy it uses.")?;
            let old = if now.ours() { proxy::without() } else { now };
            keep("relay.before", serde_json::to_string(&old)?)?; // for the next start, if this program is killed
            self.before = Some(old);
        }
        Ok(proxy::write(&proxy::with_script(self.before.as_ref().unwrap(), port))?)
    }
    /// Starts, changes or ends ProxiFyre. Its trouble is told, but does not stop the rest.
    fn lead(&mut self, port: u16) {
        let mut rules: Vec<fyre::Rule> = self.profiles.iter().filter(|p| self.on.contains(&p.id)).map(|p| fyre::Rule { id: &p.id, every: p.every, only: p.only, apps: &p.apps }).collect();
        if let Some(w) = self.wire.as_ref().filter(|w| !w.whole) { rules.push(fyre::Rule { id: &w.id, every: true, only: w.only, apps: &w.apps }); }
        let want = match key() { Ok(k) => fyre::settings(&rules, port, &k, &carriers()), Err(e) => { self.fyre_error = e.to_string(); return; } };
        if self.fyre.as_ref().is_some_and(|f| f.with == want) { return; }
        self.fyre = None;
        self.fyre_error.clear(); self.fyre_lacks = false;
        if want.is_empty() { return; }
        if fyre::program().is_none() || !fyre::runtime() { self.fyre_lacks = true; self.fyre_error = "ProxiFyre is not here yet. It is taken into use as soon as it comes.".into(); return; }
        match Fyre::start(want) { Ok(f) => self.fyre = Some(f), Err(e) => self.fyre_error = e.to_string() }
    }
    /// Only if it is still ours: the person may have set another one meanwhile.
    fn give_back(&mut self) { if let Some(old) = self.before.take() { if proxy::read().is_some_and(|n| n.ours()) { let _ = proxy::write(&old); } } }
    fn run(&mut self, id: &str, on: bool) -> Res<()> {
        self.errors.remove(id); self.health.remove(id);
        let p = self.find(id)?.clone();
        if on {
            // An app can only go one way.
            if p.only && p.apps.is_empty() { return Err(CHOOSE.into()); } self.free_for(id, (p.only, &p.apps))?;
            if p.kind == Kind::Tor && !self.tors.contains_key(id) { let t = Tor::start(&backend::data_dir().join("tor").join(id), &p.exit)?; self.tors.insert(id.into(), t); }
            if p.kind == Kind::Ovpn { tunnel(&p, true)?; self.tries.insert(id.into(), Instant::now()); }
            self.on.insert(id.into()); self.look();
        } else { self.on.remove(id); if p.kind == Kind::Ovpn { self.tunnels.remove(id); let _ = tunnel(&p, false); } }
        let r = self.apply();
        if r.is_err() && on { self.on.remove(id); let _ = self.apply(); }
        r
    }
    fn tunnel_news(&mut self) {
        let new = tunnels();
        let moved = new.values().any(|t| self.tunnels.get(&t.id).is_none_or(|o| o.ip != t.ip));
        self.tunnels = new;
        if moved { let _ = self.apply(); }
        // One that never came up is turned off, or its apps would stay offline and no other profile could have them. One that was up stays:
        // nobody should be led around it without a word.
        self.tries.retain(|id, _| self.on.contains(id) && self.tunnels.get(id).is_none_or(|t| t.percent < 100));
        let lost: Vec<(String, String)> = self.tries.iter().filter_map(|(id, since)| { let t = self.tunnels.get(id); if let Some(e) = t.map(|t| &t.error).filter(|e| !e.is_empty()) { return Some((id.clone(), format!("{} It was turned off.", e.trim_end_matches('.').to_string() + "."))); } (since.elapsed() > PATIENCE).then(|| (id.clone(), if t.is_some_and(|t| t.says.contains("full")) { "The server is full, so it was turned off.".into() } else { "The server did not let us in, so it was turned off.".into() })) }).collect();
        for (id, why) in lost { if let Some(p) = self.profiles.iter().find(|p| p.id == id && p.name.starts_with("Free")) { free::lost(&p.host, p.port, "login"); } let _ = self.run(&id, false); self.errors.insert(id, why); }
    }
    /// No other way that runs may have one of these apps. None is ended for it: its other apps would go on without it, and nobody would notice.
    fn free_for(&self, id: &str, who: Who) -> Res<()> {
        let l = self.profiles.iter().filter(|p| self.on.contains(&p.id)).map(|p| (&p.id, &p.name, (p.only, &p.apps))).chain(self.wire.iter().map(|w| (&w.id, &w.name, (w.only, &w.apps))));
        if let Some((name, app)) = l.filter(|x| x.0 != id).find_map(|x| both(who, x.2).map(|a| (x.1, a))) {
            return Err(match app { Some(a) => { let a = a.rsplit(['\\', '/']).next().unwrap_or(&a).to_string(); format!("{a} already goes through {name}. Turn {name} off first, or take {a} out of one of them.") } None => format!("All apps already go through {name}. Turn it off first.") }.into());
        }
        Ok(())
    }
    /// As long as something runs, it is checked whether the internet comes through it.
    fn look(&mut self) { if !std::mem::replace(&mut self.looks, true) { std::thread::spawn(looks); } }
    /// What a way that is up says about the internet behind it: percent, words, trouble.
    fn behind(&self, id: &str) -> (u8, String, String) { match self.health.get(id) { Some(h) if h.good => (100, String::new(), String::new()), Some(h) if h.ever && h.fails > 1 => (100, String::new(), NOTHING.into()), Some(h) if h.ever => (100, String::new(), String::new()), _ => (95, "Checking the internet".into(), String::new()) } }
    /// Why apps that take no notice of the proxy setting do not come along.
    fn past(&self) -> String { if !self.fyre_error.is_empty() { self.fyre_error.clone() } else { String::new() } }
    /// WireGuard may have ended, or have another address now.
    fn heard(&mut self) {
        let Some(old) = self.wire.clone() else { return }; let new = wire().filter(|w| w.id == old.id);
        if new.as_ref().is_none_or(|n| n.ip != old.ip || n.only != old.only || n.apps != old.apps) { if new.is_none() { self.health.remove(&old.id); self.errors.insert(old.id, "WireGuard stopped. Connect it again.".into()); } self.wire = new; let _ = self.apply(); }
    }
    /// Those that are up, so that something can be asked through them. One that is only for some servers may have no internet at all.
    fn up(&mut self) -> Vec<(String, Option<Route>)> {
        let mut l = vec![]; for p in &self.profiles { if !self.on.contains(&p.id) || !p.places.trim().is_empty() { continue; } let up = match p.kind { Kind::Tor => true, Kind::Ovpn => self.tunnels.get(&p.id).is_some_and(|t| t.percent >= 100 && !t.ip.is_empty()), _ => true }; if up { if let Ok(r) = self.route(p) { l.push((p.id.clone(), Some(r))); } } }
        l.retain(|(id, _)| self.tors.get_mut(id).is_none_or(|t| t.state().is_ok_and(|s| s.0 >= 100)));
        if let Some(w) = &self.wire { l.push((w.id.clone(), if w.whole { None } else { wire_route(w).ok() })); } l
    }
    fn state(&mut self) -> State {
        self.heard(); if self.fyre_lacks && fyre::program().is_some() && fyre::runtime() { let _ = self.apply(); }
        if self.profiles.iter().any(|p| p.kind == Kind::Ovpn && self.on.contains(&p.id)) { self.tunnel_news(); }
        let mut tors: HashMap<String, Result<(u8, String), String>> = self.tors.iter_mut().map(|(k, t)| (k.clone(), t.state())).collect();
        if let Some(why) = self.fyre.as_mut().and_then(|f| f.ended()) { self.fyre = None; self.fyre_error = why; }
        for (id, s) in &tors { if let Err(e) = s { self.errors.insert(id.clone(), e.clone()); self.tors.remove(id); } } // the route stays, so its apps do not go straight without a word
        let all = self.profiles.iter().map(|p| { let on = self.on.contains(&p.id); let (mut percent, mut says) = match tors.remove(&p.id) { Some(Ok(s)) => s, _ if p.kind == Kind::Ovpn => self.tunnels.get(&p.id).filter(|_| on).map_or((0, String::new()), |t| (t.percent, t.says.clone())), _ => (if on && p.kind != Kind::Tor { 100 } else { 0 }, String::new()) }; let mut dry = String::new(); if on && percent >= 100 && p.places.trim().is_empty() { (percent, says, dry) = self.behind(&p.id); } Line { id: p.id.clone(), name: p.name.clone(), kind: p.kind, host: p.host.clone(), port: p.port, user: p.user.clone(), has_password: !p.secret.is_empty(), exit: land(p), only: p.only, apps: p.apps.clone(), every: p.every, guard: p.guard, places: p.places.clone(), on, percent, says, error: self.errors.get(&p.id).cloned().or_else(|| self.tunnels.get(&p.id).filter(|_| on).map(|t| t.error.clone())).filter(|e| !e.is_empty()).or_else(|| (on && p.kind == Kind::Card && lan::card_ip(&p.host).is_none()).then(|| format!("{} is not connected. Start its program first.", p.host))).or_else(|| Some(dry).filter(|d| !d.is_empty())).unwrap_or_default(), note: if on && p.every { self.past() } else { String::new() } } }).collect();
        let mut wires: HashMap<String, WireLine> = self.errors.iter().filter(|e| !self.profiles.iter().any(|p| p.id == *e.0)).map(|(id, e)| (id.clone(), WireLine { error: e.clone(), ..Default::default() })).collect();
        if let Some(w) = &self.wire { let (percent, says, error) = self.behind(&w.id); wires.insert(w.id.clone(), WireLine { percent, says, error, note: if w.whole { String::new() } else { self.past() } }); }
        State { all, wires, system: self.system, port: self.relay.as_ref().map(|r| r.port()), tor: tor::program().is_some(), ovpn: ovpn::program().is_some(), fyre: fyre::program().is_some(), others: fyre::others(), trips: self.relay.as_ref().map(|r| r.trips()).unwrap_or_default() }
    }
}

/// Asks for a page through each way that is up: at once, then every half minute, and every few seconds while nothing comes. A way that never
/// brought anything is turned off again, or this computer would stay offline while everything looks fine. One that worked before stays: whoever
/// hides behind it would not want to be led around it without a word.
fn looks() {
    loop {
        let (due, whole) = { let mut g = all(); let Some(a) = g.as_mut() else { return }; if a.on.is_empty() && a.wire.is_none() { a.looks = false; return; }
            if a.profiles.iter().any(|p| p.kind == Kind::Ovpn && a.on.contains(&p.id)) { a.tunnel_news(); }
            let now = Instant::now(); let up = a.up(); if let Some(r) = &a.relay { for (id, h) in &mut a.health { if h.good && r.stuck(id) && h.next > now && h.next - now < Duration::from_secs(25) { h.next = now; } } } a.health.retain(|id, _| up.iter().any(|u| u.0 == *id)); for u in &up { a.health.entry(u.0.clone()).or_insert_with(Health::new); } (up.into_iter().filter(|u| a.health[&u.0].next <= now).collect::<Vec<_>>(), a.wire.as_ref().is_some_and(|w| w.whole)) };
        let r: Vec<(String, Option<Instant>, Result<(), String>)> = std::thread::scope(|s| { let l: Vec<_> = due.iter().map(|(id, route)| { let since = all().as_ref().and_then(|a| a.health.get(id).map(|h| h.since)); (id.clone(), since, s.spawn(move || reaches(route.as_ref()))) }).collect(); l.into_iter().map(|(id, t, h)| (id, t, h.join().unwrap_or(Err("The check broke off.".into())))).collect() });
        for (id, since, r) in r {
            let mut g = all(); let Some(a) = g.as_mut() else { return }; let Some(h) = a.health.get_mut(&id).filter(|h| Some(h.since) == since) else { continue }; let now = Instant::now();
            // The page of the check may come while everything else is lost.
            let r = if r.is_ok() && a.relay.as_ref().is_some_and(|r| r.stuck(&id)) { Err(NOTHING.to_string()) } else { r }; match r { Ok(()) => { (h.good, h.ever, h.fails) = (true, true, 0); h.next = now + Duration::from_secs(30); continue; } Err(ref e) => { h.good = false; h.fails += 1; h.picky = e.contains("only opens"); h.next = now + Duration::from_secs(4); } }
            // One that worked and brings nothing any more is marked and reported once, when it is a free one.
            // Tor may need a few circuits until one works.
            let (gone, why) = (h.ever && h.fails == 2, if h.picky { "some_sites" } else { "no_internet" }); if gone { if let Some(p) = a.profiles.iter().find(|p| p.id == id && p.name.starts_with("Free")) { free::lost(&p.host, p.port, why); } } let Some(h) = a.health.get(&id) else { continue };
            let slow = a.profiles.iter().any(|p| p.id == id && p.kind == Kind::Tor); if h.ever || h.fails < 2 || h.since.elapsed() < Duration::from_secs(if slow { 60 } else { 15 }) { continue; }
            if let Some(p) = a.profiles.iter().find(|p| p.id == id && p.name.starts_with("Free")) { free::lost(&p.host, p.port, why); }
            let picky = h.picky; let ours: Vec<String> = a.tunnels.values().map(|t| t.ip.clone()).chain(a.wire.iter().map(|w| w.ip.clone())).collect();
            if a.wire.as_ref().is_some_and(|w| w.id == id) { a.wire = None; a.health.remove(&id); let _ = backend::ask(&Request::VpnRun { id: id.clone(), on: false }); let _ = a.apply(); } else { let _ = a.run(&id, false); }
            // Is it this way, or the internet of this computer? Under a tunnel that takes everything it can not be told.
            a.errors.insert(id.clone(), "No internet came through it, so it was turned off.".into()); drop(g); let offline = !whole && reaches(None).is_err(); let other = other(&ours);
            if let Some(a) = all().as_mut() { if let Some(e) = a.errors.get_mut(&id) { *e = if picky { "This server only opens some sites, so it was turned off. Try another server.".into() } else if offline { "This computer has no internet just now, so it was turned off.".into() } else if let Some(o) = other { format!("No internet came through it, so it was turned off. Another VPN, {o}, may stand in its way.") } else { "No internet came through it, so it was turned off. Try another server.".into() }; } }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
/// Once a second the collector hears which app moved what, as long as the relay runs.
fn tell() {
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let Some((list, guard)) = all().as_ref().and_then(|a| a.relay.as_ref().map(|r| (r.carried(), a.guards()))) else { return };
        let _ = backend::ask(&Request::Carried { by: std::process::id(), list, guard });
    }
}

pub fn answer(d: Do) -> Res<serde_json::Value> {
    // A test takes seconds; the lock is not held meanwhile.
    if let Do::Test { id } = d {
        let (r, some) = { let mut g = all(); let a = g.get_or_insert_with(All::load); let p = a.find(&id)?.clone(); (a.route(&p).map_err(|e| if p.kind == Kind::Tor { "Turn Tor on first.".into() } else { e })?, !p.places.trim().is_empty()) };
        let t = Instant::now();
        // The same that makes a profile "Connected". One that is only for some servers may have no internet.
        if some { dial(Some(&r), "test", "example.com", 443)?; } else { reaches(Some(&r))?; }
        return Ok(serde_json::json!({ "millis": t.elapsed().as_millis() as u64 }));
    }
    if let Do::Ready(d) = d { return ready::answer(d, |id| all().as_ref().is_some_and(|a| match id { parts::Id::Wire => a.wire.is_some(), parts::Id::Tor => !a.tors.is_empty(), parts::Id::Fyre => a.fyre.is_some(), _ => a.profiles.iter().any(|p| p.kind == Kind::Ovpn && a.on.contains(&p.id)) })); }
    // Windows takes seconds to make the tunnel; nobody else waits for it.
    if let Do::Wire { id, on } = d {
        if on { if let Reply::Vpn(v) = backend::ask(&Request::Vpn)? { if let Some(w) = v.all.into_iter().find(|w| w.id == id) { let apps: HashSet<String> = w.apps.into_iter().collect(); if w.only && apps.is_empty() { return Err(CHOOSE.into()); } let mut g = all(); let a = g.get_or_insert_with(All::load); let was = a.wire.take(); let r = a.free_for(&id, (w.only, &apps)); a.wire = was; r?; } } }
        { let mut g = all(); let a = g.get_or_insert_with(All::load); a.errors.remove(&id); if let Some(w) = a.wire.take() { a.health.remove(&w.id); } a.health.remove(&id); let _ = a.apply(); }
        if let Reply::Error(e) = backend::ask(&Request::VpnRun { id: id.clone(), on })? { return Err(e.into()); }
        let new = wire(); let mut g = all(); let a = g.get_or_insert_with(All::load); a.wire = new; if on { a.look(); }
        a.apply()?; return Ok(serde_json::to_value(a.state())?);
    }
    if let Do::WireApps { id, only, mut apps } = d {
        apps.retain(|x| !tor_browser(x)); let runs = { let mut g = all(); let a = g.get_or_insert_with(All::load); let runs = a.wire.as_ref().is_some_and(|w| w.id == id); if runs { a.free_for(&id, (only, &apps.iter().cloned().collect()))?; } runs };
        if runs && only && apps.is_empty() { answer(Do::Wire { id: id.clone(), on: false })?; } // nobody uses it any more
        // Then the tunnel is made anew.
        { let mut g = all(); let a = g.get_or_insert_with(All::load); if a.wire.as_ref().is_some_and(|w| w.id == id && w.whole != (!only && apps.is_empty())) { a.wire = None; } }
        let was = all().as_ref().is_some_and(|a| a.health.contains_key(&id));
        if let Reply::Error(e) = backend::ask(&Request::VpnApps { id: id.clone(), only, apps })? { return Err(e.into()); }
        let new = wire(); let mut g = all(); let a = g.get_or_insert_with(All::load); if was || a.wire.is_some() { a.health.remove(&id); a.wire = new; a.look(); a.apply()?; }
        return Ok(serde_json::to_value(a.state())?);
    }
    if let Do::Exits = d { return Ok(serde_json::to_value(tor::exits(&backend::data_dir().join("tor")))?); }
    match d {
        Do::Cards => return Ok(serde_json::json!(lan::cards().into_iter().map(|(name, what, ip)| serde_json::json!({ "name": name, "what": what, "on": ip.is_some() })).collect::<Vec<_>>())),
        Do::Free(d) => return Ok(serde_json::to_value(free::answer(d))?),
        Do::Pick { land, any, kind, not, first } => return Ok(serde_json::to_value(free::pick(land.as_deref(), any, kind, &not, first.as_ref().map(|o| (o.0.as_str(), o.1)))?)?),
        Do::Parts => return Ok(serde_json::to_value(parts::list())?),
        Do::Take(id) => { parts::take(id)?; return Ok(serde_json::to_value(parts::list())?); }
        Do::StopTake => { parts::stop(); return Ok(serde_json::to_value(parts::list())?); }
        Do::Drop(id) => { parts::remove(id)?; return Ok(serde_json::to_value(parts::list())?); }
        Do::Terms(id) => { if let Some(p) = parts::ALL.iter().find(|p| p.id == id) { backend::browse(p.terms)?; } return Ok(serde_json::Value::Null); }
        Do::Key => return Ok(serde_json::json!({ "key": key()? })),
        _ => {}
    }
    let mut g = all();
    let a = g.get_or_insert_with(All::load);
    match d {
        Do::State | Do::Wire { .. } | Do::WireApps { .. } | Do::Ready(_) | Do::Cards | Do::Exits | Do::Test { .. } | Do::Parts | Do::Take(_) | Do::StopTake | Do::Drop(_) | Do::Terms(_) | Do::Key | Do::Free(_) | Do::Pick { .. } => {}
        Do::Every { id, on } => { a.find(&id)?.every = on; a.save()?; if a.on.contains(&id) { a.apply()?; } }
        Do::Guard { id, on } => { a.find(&id)?.guard = on; a.save()?; }
        Do::Save { id, name, kind, host, port, user, password, exit, file, places } => {
            let mut host = host.trim().to_string();
            // One of the list: its file is here already.
            let file = file.or_else(|| (kind == Kind::Ovpn && !a.profiles.iter().any(|p| p.id == id && p.kind == kind && p.host == host)).then(|| free::file(&host, port)).flatten());
            if id.is_empty() || id.len() > 12 || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("This profile has no usable number.".into()); }
            if kind == Kind::Ovpn {
                match file {
                    Some(f) => { if f.len() > 28_000 { return Err("This file is too large for an OpenVPN file.".into()); } host = ovpn::clean(&f)?.1; keep(&file_key(&id), hex(&locked_for_me(f.as_bytes(), true).ok_or("Windows could not lock the file.")?))?; }
                    None => host = a.profiles.iter().find(|p| p.id == id).ok_or("Choose an OpenVPN file first.")?.host.clone(),
                }
            }
            if kind == Kind::Card && host.is_empty() { return Err("Choose the adapter of your VPN.".into()); }
            if !matches!(kind, Kind::Tor | Kind::Ovpn | Kind::Card) && (host.is_empty() || port == 0 || host.contains(|c: char| c.is_whitespace() || c == '/')) { return Err("The proxy needs an address and a port, for example proxy.example and 1080.".into()); }
            if !tor::land(&exit) { return Err("The country has two letters, for example DE.".into()); }
            let name = if name.trim().is_empty() { if kind == Kind::Tor { "Tor".into() } else { host.clone() } } else { name.trim().chars().take(60).collect() };
            let old = a.profiles.iter().find(|p| p.id == id).cloned();
            let places = places.or(old.as_ref().map(|o| o.places.clone())).unwrap_or_default().trim().to_string(); Places::read(&places)?;
            let secret = match password { None => old.as_ref().map_or(String::new(), |o| o.secret.clone()), Some(p) if p.is_empty() => String::new(), Some(p) => hex(&locked_for_me(p.as_bytes(), true).ok_or("Windows could not lock the password.")?) };
            let p = Profile { id: id.clone(), name, kind, host, port, user, secret, exit, only: old.as_ref().is_none_or(|o| o.only), every: old.as_ref().is_none_or(|o| o.every), guard: old.as_ref().is_some_and(|o| o.guard), places, apps: old.map_or_else(HashSet::new, |o| o.apps) };
            // Another server in the same profile: the tunnel to the one before ends first.
            let was = a.on.contains(&id); if was && a.profiles.iter().any(|o| o.id == id && o.kind == Kind::Ovpn && (o.kind != p.kind || o.host != p.host)) { a.run(&id, false)?; }
            match a.profiles.iter_mut().find(|p| p.id == id) { Some(o) => *o = p, None => a.profiles.push(p) }
            a.save()?;
            if was { a.tors.remove(&id); a.run(&id, true)?; }
        }
        Do::Apps { id, only, mut apps } => {
            apps.retain(|x| !tor_browser(x)); let on = a.on.contains(&id); if on { a.free_for(&id, (only, &apps))?; }
            let none = only && apps.is_empty(); let p = a.find(&id)?; (p.only, p.apps) = (only, apps); a.save()?; if on { if none { a.run(&id, false)?; } else { a.apply()?; } } // without an app nobody uses it any more
        }
        Do::Remove { id } => { a.run(&id, false)?; a.profiles.retain(|p| p.id != id); a.save()?; let _ = keep(&file_key(&id), String::new()); let _ = std::fs::remove_dir_all(backend::data_dir().join("tor").join(&id)); }
        Do::Run { id, on } => a.run(&id, on)?,
        Do::System { on } => { a.system = on; keep("relay.system", on.to_string())?; a.apply()?; }
        Do::Renew { id } => a.tors.get(&id).ok_or("Tor does not run.")?.renew()?,
    }
    Ok(serde_json::to_value(a.state())?)
}

/// Some profile leads apps somewhere just now.
#[allow(dead_code)]
pub fn busy() -> bool { all().as_ref().is_some_and(|a| !a.on.is_empty() || a.wire.is_some()) }
/// After a crash the setting of Windows may still lead to a relay that is gone.
pub fn tidy() {
    if !proxy::read().is_some_and(|n| n.ours()) { return; }
    let old = setting("relay.before").and_then(|s| serde_json::from_str::<proxy::Setting>(&s).ok()).filter(|s| !s.ours()).unwrap_or_else(proxy::without);
    let _ = proxy::write(&old);
}
pub fn close() { if let Some(mut a) = all().take() { a.fyre = None; a.give_back(); if let Some(w) = a.wire.take() { let _ = backend::ask(&Request::VpnRun { id: w.id, on: false }); } for p in a.profiles.iter().filter(|p| p.kind == Kind::Ovpn && a.on.contains(&p.id)) { let _ = tunnel(p, false); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_app_has_one_way() {
        let l = |l: &[&str]| l.iter().map(|a| a.to_string()).collect::<HashSet<_>>(); let (a, b, ab, none) = (l(&["c:\\a.exe"]), l(&["c:\\b.exe"]), l(&["c:\\a.exe", "c:\\b.exe"]), l(&[])); let yes = Some(Some("c:\\a.exe".to_string()));
        assert_eq!((both((true, &a), (true, &b)), both((true, &a), (true, &ab)), both((true, &none), (true, &ab))), (None, yes.clone(), None));
        assert_eq!((both((true, &a), (false, &none)), both((false, &b), (true, &a)), both((true, &a), (false, &ab)), both((false, &a), (false, &b))), (yes.clone(), yes, None, Some(None)));
        assert!(tor_browser("C:\\Users\\x\\Desktop\\Tor Browser\\Browser\\firefox.exe") && !tor_browser("c:\\program files\\mozilla firefox\\firefox.exe"));
    }
    /// A server that takes connections and brings nothing is said to be broken and turned off; one that works is connected. The proxy setting of Windows is left alone.
    #[test]
    #[ignore = "asks the internet"]
    fn connected_means_internet() {
        assert!(std::env::var_os("PCPIPER_DATA").is_some(), "only in a folder of its own");
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let port = l.local_addr().unwrap().port(); std::thread::spawn(move || for c in l.incoming().flatten() { drop(c); });
        let before = proxy::read(); answer(Do::System { on: false }).unwrap();
        let save = |id: &str, kind, host: &str, port| { answer(Do::Save { id: id.into(), name: String::new(), kind, host: host.into(), port, user: String::new(), password: None, exit: String::new(), file: None, places: None }).unwrap(); };
        let line = |id: &str| { let v = answer(Do::State).unwrap(); v["all"].as_array().unwrap().iter().find(|l| l["id"] == id).unwrap().clone() };
        save("dead", Kind::Socks, "127.0.0.1", port); let pick = |id: &str, apps: &[&str]| answer(Do::Apps { id: id.into(), only: true, apps: apps.iter().map(|a| a.to_string()).collect() }).unwrap();
        assert!(answer(Do::Run { id: "dead".into(), on: true }).unwrap_err().to_string().contains("Select at least one app")); pick("dead", &[r"c:\a\one.exe"]); let v = answer(Do::Run { id: "dead".into(), on: true }).unwrap(); let l = &v["all"][0]; assert_eq!((&l["only"], &l["every"], l["percent"].as_u64()), (&true.into(), &true.into(), Some(95)), "{l}");
        let t = Instant::now(); while line("dead")["on"] == true { assert!(line("dead")["percent"].as_u64() < Some(100) && t.elapsed().as_secs() < 60); std::thread::sleep(Duration::from_millis(300)); }
        std::thread::sleep(Duration::from_secs(2)); println!("after {:?}: {}", t.elapsed(), line("dead")["error"]); assert!(line("dead")["error"].as_str().unwrap().contains("turned off"));
        let cards: Vec<_> = lan::cards().into_iter().filter(|c| c.2.is_some()).collect(); let mut good = 0; for (i, c) in cards.iter().enumerate() { let id = format!("card{i}"); save(&id, Kind::Card, &c.0, 0); pick(&id, &[r"c:\a\one.exe"]); if i > 0 { let e = answer(Do::Run { id: id.clone(), on: true }).unwrap_err().to_string(); assert!(e.contains("one.exe already goes through"), "{e}"); answer(Do::Run { id: format!("card{}", i - 1), on: false }).unwrap(); } answer(Do::Run { id: id.clone(), on: true }).unwrap(); let t = Instant::now(); while line(&id)["percent"] == 95 && t.elapsed().as_secs() < 5 { std::thread::sleep(Duration::from_millis(200)); } good += (line(&id)["percent"] == 100) as u8; }
        assert!(good > 0); close(); assert_eq!(format!("{before:?}"), format!("{:?}", proxy::read()));
    }
    /// As a person does it: there is no proxy in the list, one press, and the internet has to come through. Three times.
    /// PCPIPER_DATA=<empty folder> cargo test -p pcpiper-native -- --ignored --nocapture one_press_is_enough
    #[test]
    #[ignore = "asks strangers' servers in the internet"]
    fn one_press_is_enough() {
        assert!(std::env::var_os("PCPIPER_DATA").is_some()); answer(Do::System { on: false }).unwrap(); let (mut had, mut good) = (vec![], 0);
        for n in 0..3 {
            let t = Instant::now(); let v = match answer(Do::Pick { land: None, any: true, kind: None, not: had.clone(), first: None }) { Ok(v) => v, Err(e) => { println!("none after {:?}: {e}", t.elapsed()); continue; } }; let found = t.elapsed();
            let (host, id) = (v["host"].as_str().unwrap().to_string(), format!("p{n}")); had.push(host.clone());
            answer(Do::Save { id: id.clone(), name: "Free server".into(), kind: serde_json::from_value(v["kind"].clone()).unwrap(), host, port: v["port"].as_u64().unwrap() as u16, user: String::new(), password: None, exit: String::new(), file: None, places: None }).unwrap(); answer(Do::Apps { id: id.clone(), only: false, apps: HashSet::new() }).unwrap(); answer(Do::Run { id: id.clone(), on: true }).unwrap();
            let line = || answer(Do::State).unwrap()["all"].as_array().unwrap().iter().find(|l| l["id"] == id.as_str()).unwrap().clone(); while line()["percent"] == 95 && t.elapsed().as_secs() < 90 { std::thread::sleep(Duration::from_millis(200)); }
            let l = line(); println!("{} {} found after {found:?}, {}% after {:?} {}", v["kind"], v["country"], l["percent"], t.elapsed(), l["error"]); good += (l["percent"] == 100) as u8;
            // What the only selected app sees, and what another one sees.
            let port = answer(Do::State).unwrap()["port"].to_string(); let curl = r"C:\Windows\System32\curl.exe"; for app in [curl.to_lowercase(), r"c:\a\one.exe".into()] { answer(Do::Apps { id: id.clone(), only: true, apps: HashSet::from([app.clone()]) }).unwrap(); let o = std::process::Command::new(curl).args(["-s", "-m", "20", "-x", &format!("http://127.0.0.1:{port}"), "https://www.cloudflare.com/cdn-cgi/trace"]).output().unwrap(); println!("{app} selected, curl is seen in {:?}", String::from_utf8_lossy(&o.stdout).lines().find(|l| l.starts_with("loc="))); } answer(Do::Run { id, on: false }).unwrap();
        }
        close(); assert!(good >= 2, "{good} of 3");
    }
    /// Only asks this computer, where nothing answers, so no tunnel comes up.
    /// PCPIPER_DATA=<empty folder> PCPIPER_CA=<a certificate> cargo test -p pcpiper-native -- --ignored --nocapture a_lost_tunnel_ends
    #[test]
    #[ignore = "needs OpenVPN"]
    fn a_lost_tunnel_ends() {
        assert!(std::env::var_os("PCPIPER_DATA").is_some()); answer(Do::System { on: false }).unwrap(); let ca = std::fs::read_to_string(std::env::var("PCPIPER_CA").unwrap()).unwrap(); let app = || HashSet::from([r"c:\a\one.exe".to_string()]);
        for id in ["lost", "next"] { answer(Do::Save { id: id.into(), name: "Free server".into(), kind: Kind::Ovpn, host: String::new(), port: 0, user: "vpn".into(), password: Some("vpn".into()), exit: String::new(), file: Some(format!("client\ndev tun\nproto tcp\nremote 127.0.0.1 9\n<ca>\n{ca}\n</ca>\n")), places: None }).unwrap(); answer(Do::Apps { id: id.into(), only: true, apps: app() }).unwrap(); }
        let line = || answer(Do::State).unwrap()["all"][0].clone(); let t = Instant::now(); answer(Do::Run { id: "lost".into(), on: true }).unwrap(); assert!(answer(Do::Run { id: "next".into(), on: true }).is_err());
        while line()["on"] == true { assert!(t.elapsed().as_secs() < 80); std::thread::sleep(Duration::from_millis(500)); } let l = line(); println!("off after {:?}: {}", t.elapsed(), l["error"]); assert!(l["error"].as_str().unwrap().contains("turned off"));
        answer(Do::Run { id: "next".into(), on: true }).unwrap(); answer(Do::Run { id: "next".into(), on: false }).unwrap(); close();
    }
    #[test]
    #[ignore = "asks the Tor network"]
    fn tor_brings_the_internet() {
        assert!(std::env::var_os("PCPIPER_DATA").is_some()); answer(Do::System { on: false }).unwrap(); let t = Instant::now();
        answer(Do::Save { id: "tor".into(), name: "Tor".into(), kind: Kind::Tor, host: String::new(), port: 0, user: String::new(), password: None, exit: String::new(), file: None, places: None }).unwrap(); answer(Do::Apps { id: "tor".into(), only: false, apps: HashSet::new() }).unwrap(); answer(Do::Run { id: "tor".into(), on: true }).unwrap();
        let line = || answer(Do::State).unwrap()["all"][0].clone(); while line()["percent"].as_u64() < Some(100) && line()["on"] == true && t.elapsed().as_secs() < 100 { std::thread::sleep(Duration::from_millis(500)); }
        let l = line(); println!("Tor: {}% after {:?} {} {}", l["percent"], t.elapsed(), l["says"], l["error"]); let ok = l["percent"] == 100; close(); assert!(ok);
    }
}
