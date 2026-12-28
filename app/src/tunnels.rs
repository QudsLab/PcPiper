// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Proxies, Tor and OpenVPN, through the relay in this program. Only OpenVPN needs administrator rights: the
//! collector starts it.
//! They are off when the program starts, and the proxy setting of Windows is given back when it ends.
use crate::backend;
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, sync::{Mutex, MutexGuard}, time::{Duration, Instant}};
use whoisthere_core::{free, fyre::{self, Fyre}, model::{Guard, Reply, Request, Tunneled}, ovpn, parts, relay::{dial, Kind, Places, Relay, Route, Trip}, tor::{self, Tor}, win::{fetch, lan, locked_for_me, proxy}, Res};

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
    /// The password with which Proxifier and the like may name a profile.
    Key,
}
#[derive(Serialize)]
pub struct Line { id: String, name: String, kind: Kind, host: String, port: u16, user: String, has_password: bool, exit: String, only: bool, apps: HashSet<String>, every: bool, guard: bool, places: String, on: bool, percent: u8, says: String, error: String }
#[derive(Serialize)]
pub struct State { all: Vec<Line>, system: bool, port: Option<u16>, tor: bool, ovpn: bool, fyre: bool, /** Other programs here that can lead apps to the relay. */ others: Vec<&'static str>, trips: Vec<Trip> }

#[derive(Default)]
struct All { system: bool, profiles: Vec<Profile>, on: HashSet<String>, relay: Option<Relay>, tors: HashMap<String, Tor>, tunnels: HashMap<String, Tunneled>, errors: HashMap<String, String>, before: Option<proxy::Setting>, fyre: Option<Fyre>, fyre_error: String }
static ALL: Mutex<Option<All>> = Mutex::new(None);
fn all() -> MutexGuard<'static, Option<All>> { ALL.lock().unwrap_or_else(|e| e.into_inner()) }

fn setting(key: &str) -> Option<String> { match backend::ask(&Request::Setting { key: key.into() }) { Ok(Reply::Setting(s)) => s, _ => None } }
fn keep(key: &str, value: String) -> Res<()> { match backend::ask(&Request::Set { key: key.into(), value })? { Reply::Error(e) => Err(e.into()), _ => Ok(()) } }
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect() }
fn password(p: &Profile) -> Res<String> { if p.secret.is_empty() { return Ok(String::new()); } Ok(String::from_utf8(locked_for_me(&unhex(&p.secret), false).ok_or("Another person or computer locked this password. Type it again.")?)?) }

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
    own.into_iter().chain([parts::Id::Tor, parts::Id::Ovpn, parts::Id::Wire].into_iter().filter_map(parts::found)).map(|p| p.to_string_lossy().to_lowercase()).chain([fyre::EXE.to_lowercase()]).collect()
}

impl All {
    fn load() -> All { All { system: setting("relay.system").as_deref() != Some("false"), profiles: setting("relay.profiles").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(), ..Default::default() } }
    /// What the collector should hold back. Where ProxiFyre leads an app here, nothing may stand in its way.
    fn guards(&self) -> Vec<Guard> { self.profiles.iter().filter(|p| p.guard && !p.every && self.on.contains(&p.id)).map(|p| Guard { only: p.only, apps: p.apps.iter().cloned().collect(), free: carriers() }).collect() }
    fn save(&self) -> Res<()> { keep("relay.profiles", serde_json::to_string(&self.profiles)?) }
    fn find(&mut self, id: &str) -> Res<&mut Profile> { self.profiles.iter_mut().find(|p| p.id == id).ok_or_else(|| "This profile is gone.".into()) }
    fn route(&self, p: &Profile) -> Res<Route> {
        let (host, port) = match p.kind {
            Kind::Tor => ("127.0.0.1".into(), self.tors.get(&p.id).map_or(1, |t| t.socks)), // after a crash nothing answers there, and nothing goes straight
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
        let rules: Vec<fyre::Rule> = self.profiles.iter().filter(|p| self.on.contains(&p.id)).map(|p| fyre::Rule { id: &p.id, every: p.every, only: p.only, apps: &p.apps }).collect();
        let want = match key() { Ok(k) => fyre::settings(&rules, port, &k, &carriers()), Err(e) => { self.fyre_error = e.to_string(); return; } };
        if self.fyre.as_ref().is_some_and(|f| f.with == want) { return; }
        self.fyre = None;
        self.fyre_error.clear();
        if want.is_empty() { return; }
        match Fyre::start(want) { Ok(f) => self.fyre = Some(f), Err(e) => self.fyre_error = e.to_string() }
    }
    /// Only if it is still ours: the person may have set another one meanwhile.
    fn give_back(&mut self) { if let Some(old) = self.before.take() { if proxy::read().is_some_and(|n| n.ours()) { let _ = proxy::write(&old); } } }
    fn run(&mut self, id: &str, on: bool) -> Res<()> {
        self.errors.remove(id);
        let p = self.find(id)?.clone();
        if on {
            if p.kind == Kind::Tor && !self.tors.contains_key(id) { let t = Tor::start(&backend::data_dir().join("tor").join(id), &p.exit)?; self.tors.insert(id.into(), t); }
            if p.kind == Kind::Ovpn { tunnel(&p, true)?; }
            self.on.insert(id.into());
        } else { self.on.remove(id); if p.kind == Kind::Ovpn { self.tunnels.remove(id); let _ = tunnel(&p, false); } }
        let r = self.apply();
        if r.is_err() && on { self.on.remove(id); let _ = self.apply(); }
        r
    }
    fn state(&mut self) -> State {
        if self.profiles.iter().any(|p| p.kind == Kind::Ovpn && self.on.contains(&p.id)) {
            let new = tunnels();
            let moved = new.values().any(|t| self.tunnels.get(&t.id).is_none_or(|o| o.ip != t.ip));
            self.tunnels = new;
            if moved { let _ = self.apply(); }
        }
        let mut tors: HashMap<String, Result<(u8, String), String>> = self.tors.iter_mut().map(|(k, t)| (k.clone(), t.state())).collect();
        if let Some(why) = self.fyre.as_mut().and_then(|f| f.ended()) { self.fyre = None; self.fyre_error = why; }
        for (id, s) in &tors { if let Err(e) = s { self.errors.insert(id.clone(), e.clone()); self.tors.remove(id); } } // the route stays, so its apps do not go straight without a word
        let all = self.profiles.iter().map(|p| { let on = self.on.contains(&p.id); let (percent, says) = match tors.remove(&p.id) { Some(Ok(s)) => s, _ if p.kind == Kind::Ovpn => self.tunnels.get(&p.id).filter(|_| on).map_or((0, String::new()), |t| (t.percent, t.says.clone())), _ => (if on && p.kind != Kind::Tor { 100 } else { 0 }, String::new()) }; Line { id: p.id.clone(), name: p.name.clone(), kind: p.kind, host: p.host.clone(), port: p.port, user: p.user.clone(), has_password: !p.secret.is_empty(), exit: p.exit.clone(), only: p.only, apps: p.apps.clone(), every: p.every, guard: p.guard, places: p.places.clone(), on, percent, says, error: self.errors.get(&p.id).cloned().or_else(|| self.tunnels.get(&p.id).filter(|_| on).map(|t| t.error.clone())).filter(|e| !e.is_empty()).or_else(|| (on && p.kind == Kind::Card && lan::card_ip(&p.host).is_none()).then(|| format!("{} is not connected. Start its program first.", p.host))).or_else(|| (on && p.every).then(|| self.fyre_error.clone())).unwrap_or_default() } }).collect();
        State { all, system: self.system, port: self.relay.as_ref().map(|r| r.port()), tor: tor::program().is_some(), ovpn: ovpn::program().is_some(), fyre: fyre::program().is_some(), others: fyre::others(), trips: self.relay.as_ref().map(|r| r.trips()).unwrap_or_default() }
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
        let r = { let mut g = all(); let a = g.get_or_insert_with(All::load); let p = a.find(&id)?.clone(); a.route(&p).map_err(|e| if p.kind == Kind::Tor { "Turn Tor on first.".into() } else { e })? };
        let t = Instant::now();
        dial(Some(&r), "test", "example.com", 443)?;
        return Ok(serde_json::json!({ "millis": t.elapsed().as_millis() as u64 }));
    }
    if let Do::Exits = d { return Ok(serde_json::to_value(tor::exits(&backend::data_dir().join("tor")))?); }
    match d {
        Do::Cards => return Ok(serde_json::json!(lan::cards().into_iter().map(|(name, what, ip)| serde_json::json!({ "name": name, "what": what, "on": ip.is_some() })).collect::<Vec<_>>())),
        Do::Free(d) => return Ok(serde_json::to_value(free::answer(d))?),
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
        Do::State | Do::Cards | Do::Exits | Do::Test { .. } | Do::Parts | Do::Take(_) | Do::StopTake | Do::Drop(_) | Do::Terms(_) | Do::Key | Do::Free(_) => {}
        Do::Every { id, on } => { a.find(&id)?.every = on; a.save()?; if a.on.contains(&id) { a.apply()?; } }
        Do::Guard { id, on } => { a.find(&id)?.guard = on; a.save()?; }
        Do::Save { id, name, kind, host, port, user, password, exit, file, places } => {
            let mut host = host.trim().to_string();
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
            let p = Profile { id: id.clone(), name, kind, host, port, user, secret, exit, only: old.as_ref().is_none_or(|o| o.only), every: old.as_ref().is_some_and(|o| o.every), guard: old.as_ref().is_some_and(|o| o.guard), places, apps: old.map_or_else(HashSet::new, |o| o.apps) };
            match a.profiles.iter_mut().find(|p| p.id == id) { Some(o) => *o = p, None => a.profiles.push(p) }
            a.save()?;
            if a.on.contains(&id) { a.tors.remove(&id); a.run(&id, true)?; }
        }
        Do::Apps { id, only, apps } => { let p = a.find(&id)?; (p.only, p.apps) = (only, apps); a.save()?; if a.on.contains(&id) { a.apply()?; } }
        Do::Remove { id } => { a.run(&id, false)?; a.profiles.retain(|p| p.id != id); a.save()?; let _ = keep(&file_key(&id), String::new()); let _ = std::fs::remove_dir_all(backend::data_dir().join("tor").join(&id)); }
        Do::Run { id, on } => a.run(&id, on)?,
        Do::System { on } => { a.system = on; keep("relay.system", on.to_string())?; a.apply()?; }
        Do::Renew { id } => a.tors.get(&id).ok_or("Tor does not run.")?.renew()?,
    }
    Ok(serde_json::to_value(a.state())?)
}

/// Some profile leads apps somewhere just now.
#[allow(dead_code)]
pub fn busy() -> bool { all().as_ref().is_some_and(|a| !a.on.is_empty()) }
/// After a crash the setting of Windows may still lead to a relay that is gone.
pub fn tidy() {
    if !proxy::read().is_some_and(|n| n.ours()) { return; }
    let old = setting("relay.before").and_then(|s| serde_json::from_str::<proxy::Setting>(&s).ok()).filter(|s| !s.ours()).unwrap_or_else(proxy::without);
    let _ = proxy::write(&old);
}
pub fn close() { if let Some(mut a) = all().take() { a.fyre = None; a.give_back(); for p in a.profiles.iter().filter(|p| p.kind == Kind::Ovpn && a.on.contains(&p.id)) { let _ = tunnel(p, false); } } }
