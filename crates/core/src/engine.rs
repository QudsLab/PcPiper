// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Looks at the computer twice a second, at its processes once, turns counters into rates, and hands them to the history.
use crate::{geo, model::*, moment, near, now, ovpn, parts, record, store::*, tested, vpn, win::{lan, net, wifi, perf, process, sensors, sniff::Sniff, trace, wall::{self, Wall}}, relay::{chosen, family}, Res};
use std::{collections::{HashMap, HashSet, VecDeque}, net::IpAddr, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicI64, Ordering::Relaxed}, Arc, Mutex, MutexGuard, Weak}, thread::JoinHandle, time::{Duration, Instant}};

const LIVE_SECS: i64 = 600;
/// One app that is blocked and tries again and again is one event in this time.
const SAY_BLOCKED: i64 = 3600;
/// Without anybody looking, a slower pace is enough: the counters lose nothing in between.
const LEARN_SECS: i64 = 600;
const IDLE_AFTER: i64 = 15;
const IDLE_TICK: i64 = 5;
/// Between two samples of the whole computer.
const BEAT: Duration = Duration::from_millis(500);
/// A long time is drawn with this many points at most.
const MOST_POINTS: usize = 1200;
/// A longer pause means the computer slept.
const SLEPT: f64 = 60.0;
/// UDP has no connections, so a partner counts as open for this long after the last packet.
const UDP_OPEN: Duration = Duration::from_secs(60);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

#[derive(Default)]
struct Live { /** Up to here the network log is in the database. */ written: i64, now: Snapshot, ring: VecDeque<Point>, talks: VecDeque<(f64, f64, Lines)>, /** What each app used, look by look. */ uses: VecDeque<(f64, f64, Vec<(Arc<str>, [f32; 7])>)>, who: HashMap<String, AppId> }

/// The firewall, or why it can not work, and apps that could not be blocked.
struct Gate { wall: Result<Wall, String>, errors: HashMap<String, String>, said: HashMap<String, i64> }
#[derive(Default)]
struct Vpn { tunnel: Option<(String, vpn::Tunnel)>, error: String }
struct Shared { live: Mutex<Live>, store: Mutex<Store>, gate: Mutex<Gate>, vpn: Mutex<Vpn>, ovpn: Mutex<HashMap<String, ovpn::Ovpn>>, /** The process with the relay, when it last told, and what it moved. */ relay: Mutex<Option<(u32, Instant, Vec<Carried>, Vec<Guard>)>>, /** The packets, and when somebody last wanted them. */ sniff: Mutex<Option<(Sniff, Instant)>>, record: Mutex<Rec>, /** What was used of each limit. Held while limits change. */ used: Mutex<HashMap<String, f64>>, who: record::Who, looking: AtomicBool, near: Mutex<Near>, dir: PathBuf, stop: AtomicBool, asked: AtomicI64 }
/// The router and the Wi-Fi network, and what is wrong with them.
#[derive(Default)]
struct Near { router: near::Router, wifi: String, error: String }
/// Whether packets are written down. `next`: when it is tried and tidied again.
#[derive(Default)]
struct Rec { state: Recording, next: Option<Instant> }
pub struct Engine { shared: Arc<Shared>, thread: Mutex<Option<JoinHandle<()>>> }

impl Gate {
    fn open(store: &Store) -> Gate {
        let wall = Wall::open().map_err(|e| match e { wall::Refused::NeedsAdmin => "Windows only lets an administrator block apps.".into(), wall::Refused::Other(e) => e });
        let mut g = Gate { wall, errors: HashMap::new(), said: HashMap::new() };
        for a in store.blocked().unwrap_or_default() { g.block(&a.app, &a.path); }
        if yes(store, LASTS) { g.last(store); }
        if store.setting("pause").ok().flatten().as_deref() == Some("true") { if let Ok(w) = &mut g.wall { let _ = w.block_all(true); } }
        g
    }
    /// What is blocked now also stays blocked without this program.
    fn last(&mut self, store: &Store) { let l: Vec<String> = store.blocked().unwrap_or_default().into_iter().map(|a| a.path).collect(); if let Ok(w) = &mut self.wall { if let Err(e) = w.last(&l) { crate::note(&format!("The lasting rules were not written: {e:?}")); } } }
    fn block(&mut self, app: &str, path: &str) {
        let Ok(w) = &mut self.wall else { return };
        self.errors.remove(app);
        if let Err(e) = w.block(app, path) { self.errors.insert(app.into(), match e { wall::Refused::NeedsAdmin => "Windows refused.".into(), wall::Refused::Other(e) => e }); }
    }
}
/// Writes packets down when the person wants that, and removes the old ones once an hour, also when it is off.
fn taping(s: &Shared) {
    let dir = s.dir.join("packets"); let mut r = lock(&s.record);
    if r.state.on {
        { let l = lock(&s.live); let mut w = lock(&s.who); w.clear(); w.extend(l.now.procs.iter().map(|p| (p.pid, [p.app.clone(), p.title.clone(), p.path.clone()]))); }
        let mut g = lock(&s.sniff);
        if let Some((n, _)) = &*g { let mut t = lock(&n.tape); if let Some(t) = &mut t.0 { t.rest(); if r.next.is_some() { return; } } else if !t.1.is_empty() { r.state.error = std::mem::take(&mut t.1); r.next = Some(Instant::now() + Duration::from_secs(60)); } }
        if r.next.is_some_and(|n| n > Instant::now()) { return; }
        if g.is_none() { match Sniff::start() { Ok(n) => *g = Some((n, Instant::now())), Err(e) => r.state.error = e.to_string() } }
        if let Some((n, _)) = &*g { let mut t = lock(&n.tape); match &mut t.0 { Some(t) => t.keep(record::Rule::of(&r.state)), None => match record::Recorder::new(dir, record::Rule::of(&r.state), s.who.clone()) { Ok(x) => { t.0 = Some(x); r.state.error.clear(); } Err(e) => r.state.error = e.to_string() } } }
        r.next = Some(Instant::now() + Duration::from_secs(30));
    } else if r.next.is_none_or(|n| n <= Instant::now()) { record::tidy(&dir, record::Rule { minutes: r.state.minutes.max(record::DAY), ..record::Rule::of(&r.state) }, now()); r.next = Some(Instant::now() + Duration::from_secs(3600)); }
}
const LASTS: &str = "wall.lasts";
const ROOMS: &str = "record.room";
const PROFILES: &str = "wall.profiles";
const LIMITS: &str = "wall.limits";
const ADS: &str = "wall.ads";
const SITES: &str = "wall.sites";
const WIFI: &str = "net.wifi";
const WIFI_KNOWN: &str = "net.wifi.known";
fn yes(s: &Store, key: &str) -> bool { s.setting(key).ok().flatten().as_deref() == Some("true") }
/// A set of blocked apps with a name.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
struct Profile { name: String, apps: Vec<String>, ask: bool }
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
struct Profiles { now: usize, all: Vec<Profile> }
impl Profiles {
    fn of(s: &Store) -> Profiles { s.setting(PROFILES).ok().flatten().and_then(|t| serde_json::from_str::<Profiles>(&t).ok()).filter(|p| p.now < p.all.len()).unwrap_or(Profiles { now: 0, all: vec![Profile { name: "Everyday".into(), ..Default::default() }] }) }
    /// Changes the list. Gives back the set that counts from now on, when it is another one. `apps` and `ask` are how it is now.
    fn turn(&mut self, what: &str, name: &str, apps: Vec<String>, ask: bool) -> Result<Option<Profile>, String> {
        let name: String = name.trim().chars().take(16).collect(); let at = self.all.iter().position(|p| p.name.to_lowercase() == name.to_lowercase()); (self.all[self.now].apps, self.all[self.now].ask) = (apps, ask);
        match (what, at) {
            ("new", _) if name.is_empty() => Err("Give the profile a name.".into()), ("new", Some(_)) => Err("There is a profile with this name already.".into()), ("new", None) if self.all.len() >= 5 => Err("There are five profiles already.".into()),
            ("new", None) => { let p = Profile { name, ..self.all[self.now].clone() }; self.all.push(p); self.now = self.all.len() - 1; Ok(None) }
            ("use", Some(i)) => { let other = i != self.now; self.now = i; Ok(other.then(|| self.all[i].clone())) }
            ("drop", Some(_)) if self.all.len() < 2 => Err("The last profile stays.".into()),
            ("drop", Some(i)) => { let own = i == self.now; self.all.remove(i); if own { self.now = 0; } else if i < self.now { self.now -= 1; } Ok(own.then(|| self.all[0].clone())) }
            _ => Err("This profile is gone.".into()),
        }
    }
}
fn say(e: wall::Refused) -> String { match e { wall::Refused::NeedsAdmin => "Windows only lets an administrator do this.".into(), wall::Refused::Other(e) => e } }

impl Engine {
    /// `dir` is where the history is kept.
    pub fn start(dir: &Path) -> Res<Engine> {
        std::fs::create_dir_all(dir)?;
        let mut store = Store::open(&dir.join("whoisthere.db"))?; if let Err(e) = store.sort_out() { crate::note(&format!("The old speed tests were not sorted out: {e}")); }
        crate::beat::wants(&store.setting("mini").ok().flatten().unwrap_or_default());
        let was: Option<(bool, u32)> = store.setting("record").ok().flatten().and_then(|s| serde_json::from_str(&s).ok());
        let (room, short): (u32, bool) = store.setting(ROOMS).ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or((record::ROOM, false)); let (on, minutes) = was.unwrap_or((false, 30));
        let rec = Rec { state: Recording { on, minutes, room, short, ..Default::default() }, next: None };
        let shared = Arc::new(Shared { live: Mutex::default(), gate: Mutex::new(Gate::open(&store)), store: Mutex::new(store), vpn: Mutex::default(), ovpn: Mutex::default(), relay: Mutex::default(), sniff: Mutex::default(), record: Mutex::new(rec), used: Mutex::default(), who: Default::default(), looking: AtomicBool::new(false), near: Mutex::default(), dir: dir.into(), stop: AtomicBool::new(false), asked: AtomicI64::new(now()) });
        if crate::win::process::me().1 { std::thread::spawn(vpn::sweep); }
        let s = Arc::downgrade(&shared);
        std::thread::Builder::new().name("devices".into()).spawn(move || watch_devices(s))?;
        let s = shared.clone();
        let thread = std::thread::Builder::new().name("measure".into()).spawn(move || { let (known, born) = { let db = lock(&s.store); (db.known().unwrap_or_default(), db.born().unwrap_or(0)) }; 
            // A mistake in one look must not end the counting. It begins again, after a rest that grows.
            let mut rest = 1;
            loop {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Watch::new(known.clone(), born + LEARN_SECS).run(&s))).is_ok() || s.stop.load(Relaxed) { return; }
                crate::note("The counting broke off and begins again."); std::thread::sleep(Duration::from_secs(rest)); rest = (rest * 2).min(300);
            } })?;
        Ok(Engine { shared, thread: Mutex::new(Some(thread)) })
    }
    pub fn answer(&self, q: Request) -> Reply {
        self.shared.asked.store(now(), Relaxed);
        let done = |r: Res<Reply>| r.unwrap_or_else(|e| Reply::Error(e.to_string()));
        let store = || lock(&self.shared.store);
        match q {
            Request::Now => Reply::Now(lock(&self.shared.live).now.clone()),
            Request::Live { app, after } => {
                let (l, to) = (lock(&self.shared.live), now());
                let points = match app {
                    None => l.ring.iter().filter(|p| p.ts > after).cloned().collect(),
                    Some(a) => l.talks.iter().filter(|t| t.0 > after).map(|(ts, secs, t)| { let (rx, tx) = t.iter().filter(|(k, _)| k.app == a).fold((0.0, 0.0), |s, (_, v)| (s.0 + v.0, s.1 + v.1)); Point { ts: *ts, rx: rx / secs, tx: tx / secs, ..Default::default() } }).collect(),
                };
                Reply::History(History { from: to - LIVE_SECS, to, step: IDLE_TICK, points })
            }
            Request::Fine { from, to } => done(self.fine(from, to.min(from + 86400.0)).map(|points| Reply::History(History { from: from as i64, to: to as i64, step: (((to - from) / MOST_POINTS as f64) as i64).max(2), points }))),
            Request::History { secs, app } => done(store().history(now(), secs.clamp(60, 366 * 86400), app.as_deref()).map(Reply::History)),
            Request::Apps { from, to } => match self.recent_apps(from, to) { Some(l) => Reply::Apps(l), None => done(store().apps(now(), from, to).map(Reply::Apps)) },
            Request::Talks { from, to, app } => {
                let mut l = if from >= now() - LIVE_SECS { self.recent(from, to, app.as_deref()) } else { match store().talks(now(), from, to, app.as_deref()) { Ok(l) => self.with_last_minute(l, from, to, app.as_deref()), Err(e) => return Reply::Error(e.to_string()) } };
                for t in &mut l { t.country = geo::of(&t.ip).into(); if geo::is_land(&t.ip) { t.ip.clear(); } } let _ = store().owners(&mut l);
                Reply::Talks(l)
            }
            Request::About { app } => done(store().about(&app).map(Reply::About)),
            Request::Events { limit } => done(store().events(limit).map(Reply::Events)),
            Request::Waves { secs, lines, app } => if secs <= LIVE_SECS { Reply::Waves(self.recent_waves(secs.max(WAVE), lines, app.as_deref())) } else { done(store().waves(now(), secs.min(366 * 86400), lines, app.as_deref()).map(Reply::Waves)) },
            Request::Wall => done(self.wall().map(Reply::Wall)),
            Request::Programs => done(store().programs().map(|l| Reply::Programs(l.into_iter().filter(|a| Path::new(&a.path).is_file()).collect()))),
            Request::Remember { path } => done(self.remember(&path, true).map(|a| Reply::Programs(vec![a]))),
            // What a person decides counts, whatever a limit had done before.
            Request::Block { app, on } => { by_hand(&self.shared, &app); done(self.block(&app, on).map(|_| Reply::Done)) }
            Request::Limit { app, bytes, month, block } => done(self.limit(app, bytes, month, block).map(|_| Reply::Done)),
            Request::Ads { on } => done((|| { lock(&self.shared.gate).wall.as_ref().map_err(|e| e.clone())?; ads(&self.shared, on)?; Ok(Reply::Done) })()),
            Request::Site { name, on } => done(self.site(&name, on).map(|_| Reply::Done)),
            Request::Pause { on } => done((|| { by_hand(&self.shared, ""); lock(&self.shared.gate).wall.as_mut().map_err(|e| e.clone())?.block_all(on).map_err(say)?; store().set("pause", if on { "true" } else { "false" }) })().map(|_| Reply::Done)),
            Request::AskFirst { on } => done((|| { if on { lock(&self.shared.gate).wall.as_ref().map_err(|e| e.clone())?; } store().set("ask", if on { "true" } else { "false" }) })().map(|_| Reply::Done)),
            Request::Devices => done(self.devices().map(Reply::Devices)),
            Request::FindDevices => {
                if !self.shared.looking.swap(true, Relaxed) { let s = Arc::downgrade(&self.shared); std::thread::spawn(move || { lan::ask_all(); note_devices(&s, &mut HashMap::new(), true); meet_all(&s); if let Some(s) = s.upgrade() { s.looking.store(false, Relaxed); } }); }
                Reply::Done
            }
            Request::Stays { secs, mac } => { let to = now(); done(store().stayed(to - secs.clamp(3600, 366 * 86400), to, mac.as_deref()).map(Reply::Stays)) }
            Request::With { ip, secs } => done(store().talked(&ip, now() - secs).map(Reply::Talks)),
            Request::NameDevice { mac, name, kind } => { let short = |s: String| s.trim().chars().take(40).collect::<String>(); done(store().name_device(&mac, name.map(short).as_deref(), kind.as_deref(), None).map(|_| Reply::Done)) }
            Request::LookAt { mac } => done(self.look_at(&mac).map(|_| Reply::Done)),
            Request::Trust => { let mut n = lock(&self.shared.near); n.router.trust(); n.wifi.clear(); Reply::Done }
            Request::WatchWifi { on } => done((|| { store().set(WIFI, if on { "true" } else { "false" })?; let mut n = lock(&self.shared.near); n.wifi.clear(); n.error.clear(); Ok(Reply::Done) })()),
            Request::Lasting { on } => done((|| { let s = store(); let l: Vec<String> = if on { s.blocked()?.into_iter().map(|a| a.path).collect() } else { vec![] }; lock(&self.shared.gate).wall.as_mut().map_err(|e| e.clone())?.last(&l).map_err(say)?; s.set(LASTS, if on { "true" } else { "false" })?; Ok(Reply::Done) })()),
            Request::Profile { name, what } => done(self.profile(&what, &name).map(|_| Reply::Done)),
            Request::Fit { what, away } => done((|| { let w = serde_json::from_value(serde_json::Value::String(what))?; if away { parts::unfit(w)?; } else { parts::fit(w)?; } Ok(Reply::Done) })()),
            Request::Fits => Reply::Fits(parts::fitting()),
            Request::Vpn => done(self.vpn().map(Reply::Vpn)),
            Request::VpnProfile { id, name, text } => done(self.vpn_profile(&id, &name, &text).map(|_| Reply::Done)),
            Request::VpnApps { id, only, apps } => done(self.vpn_apps(&id, only, &apps).map(|_| Reply::Done)),
            Request::VpnRun { id, on } => done(self.vpn_run(&id, on).map(|_| Reply::Done)),
            Request::Ovpn => Reply::Ovpn(lock(&self.shared.ovpn).values_mut().map(|o| o.state()).collect()),
            Request::OvpnRun { id, text, user, password } => done((|| {
                if id.is_empty() || id.len() > 12 || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("This profile has no usable number.".into()); }
                let mut all = lock(&self.shared.ovpn);
                all.remove(&id);
                #[cfg(windows)] if all.is_empty() { lan::forget_old_ways(); }
                if !text.is_empty() { all.insert(id.clone(), ovpn::Ovpn::start(&self.shared.dir, &id, &text, &user, &password)?); }
                Ok(Reply::Done)
            })()),
            Request::Carried { by, list, guard } => { let mut r = lock(&self.shared.relay); let mut all = r.take().filter(|r| r.0 == by).map(|r| r.2).unwrap_or_default(); all.extend(list); all.truncate(10_000); *r = Some((by, Instant::now(), all, guard)); Reply::Done }
            Request::Parts { from, to } => done(store().parts(from, to).map(Reply::Parts)),
            Request::Times { from, to } => done(store().times(from, to).map(Reply::Times)),
            Request::Why { app, ip } => done((|| {
                let mut w = store().met(&app, &ip)?;
                if let Ok(ip) = ip.parse::<IpAddr>() {
                    let l = lock(&self.shared.live);
                    w.asked = trace::asked(&ip).into_iter().rev().map(|(ts, pid, name)| Asked { ts, pid, title: l.now.procs.iter().find(|p| p.pid == pid).map_or(String::new(), |p| p.title.clone()), name }).collect();
                }
                Ok(Reply::Why(w))
            })()),
            Request::Addresses { from, to } => done(store().addresses(now(), from, to).map(|mut l| { for a in &mut l { a.top.country = geo::of(&a.top.ip).into(); } Reply::Addresses(l) })),
            Request::Whose { ips } => done(store().whose(&ips).map(Reply::Whose)),
            Request::KeepWhose { list } => done(store().keep_whose(&list).map(|_| Reply::Done)),
            Request::Packets { on, after, app, ip } => {
                let mut s = lock(&self.shared.sniff);
                if !on { *s = None; return Reply::Packets(Packets::default()); }
                if s.is_none() { match Sniff::start() { Ok(n) => *s = Some((n, Instant::now())), Err(e) => return Reply::Packets(Packets { error: e.to_string(), ..Default::default() }) } }
                let s = s.as_mut().unwrap();
                s.1 = Instant::now();
                let l = lock(&self.shared.live);
                let who: HashMap<u32, &Proc> = l.now.procs.iter().map(|p| (p.pid, p)).collect();
                let mut list = s.0.since(after, 400, |p| ip.as_ref().is_none_or(|i| *i == p.ip) && app.as_ref().is_none_or(|a| who.get(&p.pid).is_some_and(|w| w.app == *a)));
                for p in &mut list { if let Some(w) = who.get(&p.pid) { (p.app, p.title) = (w.app.clone(), w.title.clone()); } }
                Reply::Packets(Packets { on: true, error: String::new(), list })
            }
            Request::RecordRoom { room, short } => {
                let mut r = lock(&self.shared.record); if let Some(n) = room { r.state.room = n.clamp(1, record::MOST_ROOM); } if let Some(s) = short { r.state.short = s; } r.next = None; let state = r.state.clone(); drop(r);
                let _ = store().set(ROOMS, &serde_json::to_string(&(state.room, state.short)).unwrap_or_default()); taping(&self.shared); Reply::Record(state)
            }
            Request::Record { on, minutes, clear } => {
                let mut r = lock(&self.shared.record);
                if let Some(m) = minutes { r.state.minutes = m.clamp(5, record::LONGEST_MINUTES); }
                if let Some(on) = on { r.state.on = on; r.state.error.clear(); }
                if on.is_some() || minutes.is_some() { let _ = store().set("record", &serde_json::to_string(&(r.state.on, r.state.minutes)).unwrap_or_default()); r.next = None; }
                if on == Some(false) || clear { if let Some((s, _)) = &*lock(&self.shared.sniff) { lock(&s.tape).0 = None; } r.next = None; }
                if clear { record::clear(&self.shared.dir.join("packets")); }
                let state = r.state.clone(); drop(r);
                if let Some((s, _)) = &*lock(&self.shared.sniff) { if let Some(t) = &mut lock(&s.tape).0 { t.flush(); } }
                taping(&self.shared);
                let r = lock(&self.shared.record);
                Reply::Record(if state.on { r.state.clone() } else { state })
            }
            Request::Health => Reply::Health(crate::win::sensors::health()),
            Request::Tests { ips } => { tested::at(ips.iter().take(200).filter_map(|i| i.parse().ok())); Reply::Done }
            Request::Tries { ips } => { trace::call(ips.iter().take(2000).filter_map(|i| i.parse().ok()), "Free servers"); Reply::Done }
            Request::Setting { key } if key.starts_with(OWN) => Reply::Error("this setting is not for you".into()),
            Request::Set { key, .. } if key.starts_with(OWN) || ["pause", "ask", "born", "record", ROOMS, LASTS, PROFILES, LIMITS, ADS, SITES, WIFI, WIFI_KNOWN].contains(&key.as_str()) => Reply::Error("this setting is not for you".into()),
            Request::Setting { key } => done(store().setting(&key).map(Reply::Setting)),
            Request::Set { key, value } => { if key == "mini" { crate::beat::wants(&value); } done(store().set(&key, &value).map(|_| Reply::Done)) }
        }
    }
    /// The samples as they were. What is not in the database yet is still in memory.
    fn fine(&self, from: f64, to: f64) -> Res<Vec<Point>> {
        let mut l = lock(&self.shared.store).each(from, to)?;
        let last = l.last().map_or(0.0, |p| p.ts + 0.01);
        l.extend(lock(&self.shared.live).ring.iter().filter(|p| p.ts > last && p.ts >= from && p.ts <= to).cloned());
        let n = l.len().div_ceil(MOST_POINTS).max(1);
        if n == 1 { return Ok(l); }
        Ok(l.chunks(n).map(|c| { let avg = |f: fn(&Point) -> f64| c.iter().map(f).sum::<f64>() / c.len() as f64; Point { ts: c[0].ts, cpu: avg(|p| p.cpu), cpu_max: c.iter().map(|p| p.cpu).fold(0.0, f64::max), ram: avg(|p| p.ram), gpu: avg(|p| p.gpu), read: avg(|p| p.read), write: avg(|p| p.write), rx: avg(|p| p.rx), tx: avg(|p| p.tx), idle: c[0].idle } }).collect())
    }
    /// None: too long ago for the memory.
    fn recent_apps(&self, from: i64, to: i64) -> Option<Vec<AppUse>> {
        let l = lock(&self.shared.live);
        if l.uses.front()?.0 > from as f64 + 5.0 { return None; }
        let (mut time, mut sum) = (0.0, HashMap::<&str, [f64; 7]>::new());
        for (_, secs, all) in l.uses.iter().filter(|u| u.0 >= from as f64 && u.0 <= to as f64 + 1.0) {
            time += secs;
            for (k, v) in all { let s = sum.entry(k).or_default(); for i in 0..7 { s[i] += v[i] as f64 * secs; } }
        }
        Some(sum.into_iter().map(|(k, v)| { let (w, [cpu, ram, gpu, read, write, rx, tx]) = (l.who.get(k).cloned().unwrap_or_default(), v.map(|v| v / f64::max(time, 1e-3))); AppUse { app: k.into(), title: w.title, path: w.path, cpu, ram, gpu, read, write, rx, tx } }).collect())
    }
    fn recent_waves(&self, secs: i64, lines: bool, app: Option<&str>) -> HashMap<String, Vec<[f32; 2]>> {
        let (l, from, wide) = (lock(&self.shared.live), now() - secs, secs as f64 / WAVE as f64);
        let mut out: HashMap<String, Vec<[f32; 2]>> = HashMap::new();
        for (ts, _, t) in l.talks.iter().filter(|t| t.0 > from as f64) {
            let i = (((ts - from as f64) / wide) as usize).min(WAVE as usize - 1);
            for (k, v) in t.iter().filter(|(k, v)| v.0 + v.1 > 0.0 && app.is_none_or(|a| a == k.app)) {
                let w = &mut out.entry(if lines { format!("{}\n{}", k.app, k.remote) } else { k.app.clone() }).or_insert_with(|| vec![[0.0; 2]; WAVE as usize])[i];
                *w = [w[0] + (v.0 / wide) as f32, w[1] + (v.1 / wide) as f32];
            }
        }
        out
    }

    fn wall(&self) -> Res<WallState> {
        let (mut apps, paused, ask) = { let s = lock(&self.shared.store); (s.blocked()?, s.setting("pause")?.as_deref() == Some("true"), s.setting("ask")?.as_deref() == Some("true")) };
        let g = lock(&self.shared.gate);
        for a in &mut apps { a.error = g.errors.get(&a.app).cloned().unwrap_or_default(); }
        let (lasts, p, mut limits, ads, sites) = { let s = lock(&self.shared.store); (yes(&s, LASTS), Profiles::of(&s), limits(&s), s.setting(ADS)?.and_then(|t| serde_json::from_str(&t).ok()), sites(&s)) }; { let used = lock(&self.shared.used); for l in &mut limits { l.used = used.get(&l.app).copied().unwrap_or(0.0); } }
        Ok(WallState { limits, ads, sites, lasts, profile: p.all[p.now].name.clone(), profiles: p.all.into_iter().map(|p| p.name).collect(), ready: g.wall.is_ok(), why: g.wall.as_ref().err().cloned().unwrap_or_default(), ask, paused, apps })
    }
    /// One domain, or one page of it. Domains lead nowhere for every program; browsers have a list of their own, for pages and for those that ask elsewhere for names.
    fn site(&self, name: &str, on: bool) -> Res<()> {
        let g = lock(&self.shared.gate); g.wall.as_ref().map_err(|e| e.clone())?; let name = whoisthere_model::site(name)?; let old = sites(&lock(&self.shared.store)); let mut new = old.clone(); new.retain(|s| s.0 != name);
        if on { if !name.contains('/') && crate::hosts::needed(&name) { return Err("Windows itself needs this domain, so it stays open.".into()); } if new.len() >= 500 { return Err("There is room for 500. Allow one first.".into()); } new.insert(0, old.iter().find(|s| s.0 == name).cloned().unwrap_or((name, now()))); }
        // Both or none.
        let put = |l: &[(String, i64)]| -> Result<(), String> { let l: Vec<&str> = l.iter().map(|s| s.0.as_str()).collect(); crate::win::pages::put(&l)?; crate::hosts::mine(&l.iter().copied().filter(|s| !s.contains('/')).collect::<Vec<_>>()) };
        if let Err(e) = put(&new) { let _ = put(&old); return Err(e.into()); } lock(&self.shared.store).set(SITES, &serde_json::to_string(&new)?)
    }
    fn remember(&self, path: &str, by_hand: bool) -> Res<Named> {
        let path = program_file(path)?; let n = process::named(&path);
        let title = if n.title.is_empty() { Path::new(&path).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned()) } else { n.title };
        let a = Named { app: path.to_lowercase(), title, path };
        lock(&self.shared.store).add_app(&a, by_hand)?; Ok(a)
    }
    fn block(&self, app: &str, on: bool) -> Res<()> {
        // One that never ran is remembered now: its name is the path of its program.
        let known = lock(&self.shared.store).about(app).ok(); let (app, path) = match known { Some(a) => (a.app, a.path), None => { let a = self.remember(app, false)?; (a.app, a.path) } }; let app = app.as_str();
        if app.starts_with("svc:") || path.is_empty() { return Err("This is a part of Windows and shares its program with others, so it can not be blocked alone.".into()); }
        shut(&self.shared, app, &path, on)
    }
    fn limit(&self, app: String, bytes: f64, month: bool, block: bool) -> Res<()> {
        if app.starts_with("svc:") && block { return Err("This is a part of Windows, so it can not be blocked alone.".into()); }
        { let _one = lock(&self.shared.used); let s = lock(&self.shared.store); let mut l = limits(&s); let was = l.iter().position(|x| x.app == app).map(|i| l.remove(i)); if bytes >= 1.0 { l.push(Limit { app: app.clone(), bytes, month, block, ..Default::default() }); } if l.len() > 200 { return Err("There are too many limits.".into()); } keep_limits(&s, &l)?; drop(s); if was.is_some_and(|w| w.closed) { fence(&self.shared, &app, false)?; } }
        watch_limits(&self.shared)
    }

    fn profile(&self, what: &str, name: &str) -> Res<()> {
        lock(&self.shared.gate).wall.as_ref().map_err(|e| e.clone())?;
        let (mut p, had, ask) = { let s = lock(&self.shared.store); (Profiles::of(&s), s.blocked()?.into_iter().map(|a| a.app).collect::<Vec<_>>(), yes(&s, "ask")) };
        let to = p.turn(what, name, had.clone(), ask)?; lock(&self.shared.store).set(PROFILES, &serde_json::to_string(&p)?)?; let Some(to) = to else { return Ok(()) };
        // First what gets closed, then what gets open. One that does not work does not hold up the others.
        let mut bad = None; for a in to.apps.iter().filter(|a| !had.contains(a)) { bad = self.block(a, true).err().or(bad); } for a in had.iter().filter(|a| !to.apps.contains(a)) { bad = self.block(a, false).err().or(bad); }
        lock(&self.shared.store).set("ask", if to.ask { "true" } else { "false" })?; bad.map_or(Ok(()), Err)
    }

    fn devices(&self) -> Res<Devices> {
        let (mut all, born) = { let s = lock(&self.shared.store); (s.devices()?, s.born()?) };
        let router = lan::router().map(|r| r.to_string());
        for d in &mut all { d.router = Some(&d.ip) == router.as_ref() && d.last > now() - 86400; d.new = d.first > born + LEARN_SECS && d.first > now() - 86400; if !d.sure { d.kind = crate::meet::kind(d).into(); } }
        let wifi = yes(&lock(&self.shared.store), WIFI); let n = lock(&self.shared.near);
        Ok(Devices { warns: [&n.router.bad, &n.wifi].into_iter().filter(|w| !w.is_empty()).cloned().collect(), wifi, wifi_error: n.error.clone(), looking: self.shared.looking.load(Relaxed), me: lan::ours().iter().map(|o| o.0.to_string()).collect(), all })
    }

    /// Takes about two seconds, and only one device is asked.
    fn look_at(&self, mac: &str) -> Res<()> {
        let d = lock(&self.shared.store).devices()?.into_iter().find(|d| d.mac == mac).ok_or("This device is not known any more.")?; let ip: std::net::Ipv4Addr = d.ip.parse()?;
        if !ip.is_private() { return Err("Only devices of your own network are asked.".into()); } if !lan::ask(&[ip]).iter().any(|n| n.mac == mac) { return Err("It does not answer now. It may be off, asleep or away.".into()); }
        let mut t = d.told; t.doors = crate::meet::doors(ip); t.at = now(); if t.name.is_empty() { t.name = crate::meet::windows_name(ip).unwrap_or_default(); } lock(&self.shared.store).name_device(mac, None, None, Some(&t))
    }

    /// The profiles, by number and name. The very first version had one without a number.
    fn wires(s: &Store) -> Res<Vec<(String, String)>> {
        Ok(match s.setting("vpn.list")? { Some(l) => serde_json::from_str(&l)?, None => if s.setting("vpn.server")?.is_some() { vec![(String::new(), "WireGuard".into())] } else { vec![] } })
    }
    fn vpn(&self) -> Res<VpnState> {
        let mut v = lock(&self.shared.vpn);
        if let Some(why) = v.tunnel.as_mut().and_then(|t| t.1.ended()) { v.tunnel = None; v.error = why; }
        let s = lock(&self.shared.store);
        let all = Self::wires(&s)?.into_iter().map(|(id, name)| Ok(Wire { server: s.setting(&key(&id, "server"))?.unwrap_or_default(), only: s.setting(&key(&id, "only"))?.as_deref() == Some("true"), apps: s.secret(&key(&id, "apps")).ok().flatten().and_then(|v| serde_json::from_slice(&v).ok()).unwrap_or_default(), on: v.tunnel.as_ref().is_some_and(|t| t.0 == id), id, name })).collect::<Res<_>>()?;
        let (ip, answered) = v.tunnel.as_mut().map(|t| (t.1.ip.clone(), t.1.answered())).unwrap_or_default();
        Ok(VpnState { program: vpn::program().is_some(), all, error: v.error.clone(), ip, answered })
    }
    fn vpn_profile(&self, id: &str, name: &str, text: &str) -> Res<()> {
        if id.len() > 12 || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("This profile has no usable number.".into()); }
        { let mut v = lock(&self.shared.vpn); if v.tunnel.as_ref().is_some_and(|t| t.0 == id) { *v = Vpn::default(); } v.error.clear(); }
        let s = lock(&self.shared.store);
        let mut all = Self::wires(&s)?;
        let secret = secret(id);
        if text.is_empty() {
            s.keep_secret(&secret, None)?; s.keep_secret(&key(id, "apps"), None)?; s.unset(&key(id, "server"))?; s.unset(&key(id, "only"))?;
            all.retain(|w| w.0 != id);
        } else {
            let (profile, server) = vpn::clean(text)?;
            s.keep_secret(&secret, Some(profile.as_bytes()))?;
            s.set(&key(id, "server"), &server)?;
            let name: String = name.trim().chars().take(60).collect();
            let name = if name.is_empty() { server } else { name };
            match all.iter_mut().find(|w| w.0 == id) { Some(w) => w.1 = name, None => { s.set(&key(id, "only"), "true")?; all.push((id.into(), name)) } }
        }
        s.set("vpn.list", &serde_json::to_string(&all)?)
    }
    /// A running tunnel starts again with the new choice.
    fn vpn_apps(&self, id: &str, only: bool, apps: &[String]) -> Res<()> {
        { let s = lock(&self.shared.store); if !Self::wires(&s)?.iter().any(|w| w.0 == id) { return Err("This profile is gone.".into()); } s.set(&key(id, "only"), if only { "true" } else { "false" })?; s.keep_secret(&key(id, "apps"), Some(&serde_json::to_vec(apps)?))?; }
        let on = lock(&self.shared.vpn).tunnel.as_ref().is_some_and(|t| t.0 == id);
        if on { self.vpn_run(id, true)?; }
        Ok(())
    }
    /// One tunnel at a time. One that runs like this already goes on.
    fn vpn_run(&self, id: &str, on: bool) -> Res<()> {
        let mut v = lock(&self.shared.vpn);
        if !on && v.tunnel.as_ref().is_some_and(|t| t.0 != id) { return Ok(()); }
        if !on { *v = Vpn::default(); return Ok(()); }
        let (profile, whole) = {
            let s = lock(&self.shared.store);
            let profile = String::from_utf8(s.secret(&secret(id))?.ok_or("Add a WireGuard file first.")?)?;
            let keys: Vec<String> = s.secret(&key(id, "apps"))?.map_or(Ok(vec![]), |v| serde_json::from_slice(&v))?;
            // For chosen apps the relay leads them into it.
            (profile, s.setting(&key(id, "only"))?.as_deref() != Some("true") && keys.is_empty())
        };
        let with = vpn::config(&profile, whole)?.0;
        if v.tunnel.as_ref().is_some_and(|t| t.0 == id && t.1.with == with) { return Ok(()); }
        *v = Vpn::default();
        v.tunnel = Some((id.into(), vpn::Tunnel::start(&profile, whole)?));
        Ok(())
    }

    /// The database gets the log once a minute. What came after that is added here.
    fn with_last_minute(&self, mut l: Vec<Talk>, from: i64, to: i64, app: Option<&str>) -> Vec<Talk> {
        let written = lock(&self.shared.live).written;
        for t in self.recent(from.max(written + 1), to, app) {
            match l.iter_mut().find(|o| (&o.app, &o.remote, &o.ip, o.port, o.udp) == (&t.app, &t.remote, &t.ip, t.port, t.udp)) {
                Some(o) => (o.last, o.rx, o.tx) = (t.last, o.rx + t.rx, o.tx + t.tx),
                None => l.push(t),
            }
        }
        l
    }
    /// The last minutes are in memory, to the second.
    fn recent(&self, from: i64, to: i64, app: Option<&str>) -> Vec<Talk> {
        let l = lock(&self.shared.live);
        let mut sum: HashMap<&Line, Talk> = HashMap::new();
        for (ts, _, t) in l.talks.iter().filter(|t| t.0 >= from as f64 && t.0 <= to as f64 + 1.0) {
            for (k, v) in t.iter().filter(|(k, _)| app.is_none_or(|a| a == k.app)) {
                let e = sum.entry(k).or_insert_with(|| { let w = l.who.get(&k.app).cloned().unwrap_or_default(); Talk { app: k.app.clone(), title: w.title, path: w.path, remote: k.remote.clone(), ip: k.ip.clone(), port: k.port, udp: k.udp, first: *ts as i64, ..Default::default() } });
                (e.last, e.rx, e.tx) = (*ts as i64, e.rx + v.0, e.tx + v.1);
            }
        }
        let mut out: Vec<Talk> = sum.into_values().collect();
        out.sort_by(|a, b| (b.rx + b.tx).total_cmp(&(a.rx + a.tx)).then_with(|| (&a.app, &a.remote).cmp(&(&b.app, &b.remote))));
        out
    }
    /// Writes down what is not yet in the history and ends the measuring.
    /// The window has closed: the tunnels it started end with it.
    pub fn alone(&self) { lock(&self.shared.vpn).tunnel = None; lock(&self.shared.ovpn).clear(); }
    pub fn stop(&self) {
        self.shared.stop.store(true, Relaxed);
        if let Some(t) = lock(&self.thread).take() { let _ = t.join(); }
        lock(&self.shared.vpn).tunnel = None;
        lock(&self.shared.ovpn).clear();
    }
}
impl Drop for Engine { fn drop(&mut self) { self.stop(); } }

/// Settings that only this side changes.
const OWN: &str = "vpn.";
fn key(id: &str, what: &str) -> String { if id.is_empty() { format!("vpn.{what}") } else { format!("vpn.{id}.{what}") } }
fn secret(id: &str) -> String { if id.is_empty() { "vpn".into() } else { format!("vpn.{id}") } }

/// Writes down who is in the network. New ones are asked for their name, known ones once an hour.
/// Asking takes seconds, so nothing is held meanwhile: the file must be free as soon as the engine ends.
/// Those that the system only remembers are asked whether they are still there, now and then: one small question for each.
fn note_devices(s: &Weak<Shared>, asked: &mut HashMap<String, Instant>, ask: bool) -> Option<()> {
    let mut here: Vec<_> = lan::neighbours(); let maybe: Vec<_> = here.iter().filter(|n| !n.sure).map(|n| n.ip).collect(); here.retain(|n| n.sure);
    if ask {
        let ours: Vec<u32> = lan::ours().iter().map(|o| u32::from(o.0) >> 8).collect(); let known = lock(&s.upgrade()?.store).devices().unwrap_or_default();
        let mut l: Vec<std::net::Ipv4Addr> = known.iter().filter(|d| d.last > now() - 7 * 86400).filter_map(|d| d.ip.parse().ok()).filter(|i: &std::net::Ipv4Addr| ours.contains(&(u32::from(*i) >> 8))).chain(maybe).filter(|i| !here.iter().any(|n| n.ip == *i)).collect(); l.sort_unstable(); l.dedup(); l.truncate(128);
        here.extend(lan::ask(&l));
    }
    { let s = s.upgrade()?; let r = lock(&s.store).stays("", "", now()); if let Err(e) = r { crate::note(&format!("The time was not written: {e}")); } }
    for n in here {
        let new = asked.get(&n.mac).is_none_or(|t| t.elapsed().as_secs() > 3600);
        let name = if new { asked.insert(n.mac.clone(), Instant::now()); lan::name(n.ip) } else { String::new() };
        let s = s.upgrade().filter(|s| !s.stop.load(Relaxed))?;
        let r = { let db = lock(&s.store); db.device(&n.mac, &n.ip.to_string(), &name, now()).and_then(|_| db.stays(&n.mac, &n.ip.to_string(), now())) };
        if let Err(e) = r { crate::note(&format!("The device was not written: {e}")); }
    }
    Some(())
}
/// After the person asked who is there: what the devices say about themselves.
fn meet_all(s: &Weak<Shared>) -> Option<()> {
    let ours: Vec<_> = lan::ours().into_iter().map(|o| o.0).collect(); let said = crate::meet::call(&ours); let all = lock(&s.upgrade()?.store).devices().ok()?; let here: Vec<_> = all.into_iter().filter(|d| d.last > now() - 300).collect();
    let names: Vec<_> = std::thread::scope(|s| here.iter().take(100).map(|d| s.spawn(|| if d.name.is_empty() && d.told.name.is_empty() { d.ip.parse().ok().and_then(crate::meet::windows_name) } else { None })).collect::<Vec<_>>().into_iter().map(|t| t.join().ok().flatten()).collect());
    let s = s.upgrade()?; for (d, name) in here.iter().zip(names.into_iter().chain(std::iter::repeat(None))) {
        let mut t = d.told.clone(); if let Some(x) = d.ip.parse().ok().and_then(|i: std::net::Ipv4Addr| said.get(&i)) { (t.name, t.maker, t.model, t.about) = (x.name.clone(), x.maker.clone(), x.model.clone(), x.about.clone()); } else if let Some(n) = name { t.name = n; }
        if t != d.told { if let Err(e) = lock(&s.store).name_device(&d.mac, None, None, Some(&t)) { crate::note(&format!("What a device said was not written: {e}")); } }
    } Some(())
}
fn watch_devices(s: Weak<Shared>) {
    let (mut round, mut waits) = (0u32, None::<std::sync::mpsc::Receiver<HashMap<String, Instant>>>);
    let (mut asked, mut next, mut look, mut air) = (HashMap::new(), Instant::now(), Instant::now(), Instant::now()); let (mut full, mut list) = (Instant::now() + Duration::from_secs(5), Instant::now() + Duration::from_secs(120));
    while s.upgrade().is_some_and(|s| !s.stop.load(Relaxed)) {
        if Instant::now() >= next { // Every third minute also those that may have left. The other watches do not wait for them.
            if round % 6 == 0 { let (s, mut a) = (s.clone(), std::mem::take(&mut asked)); round += 1; next = Instant::now() + Duration::from_secs(30); let (tell, back) = std::sync::mpsc::channel(); std::thread::spawn(move || { note_devices(&s, &mut a, true); let _ = tell.send(a); }); waits = Some(back); }
            else if let Some(b) = &waits { match b.try_recv() { Ok(a) => { asked = a; waits = None; } Err(std::sync::mpsc::TryRecvError::Disconnected) => waits = None, _ => {} } next = Instant::now() + Duration::from_secs(1); }
            else { note_devices(&s, &mut asked, false); round += 1; next = Instant::now() + Duration::from_secs(30); } }
        if Instant::now() >= look { look = Instant::now() + Duration::from_secs(5); if watch_router(&s).is_none() { return; } }
        if Instant::now() >= full { full = Instant::now() + Duration::from_secs(30); let Some(s) = s.upgrade() else { return }; if let Err(e) = watch_limits(&s) { crate::note(&format!("The limits were not looked at: {e}")); } }
        if Instant::now() >= list { list = Instant::now() + Duration::from_secs(3600); let s = s.clone(); std::thread::spawn(move || { if let Some(s) = s.upgrade() { renew_ads(&s); } }); }
        if Instant::now() >= air { air = Instant::now() + Duration::from_secs(30); if watch_wifi(&s).is_none() { return; } }
        std::thread::sleep(Duration::from_millis(250));
    }
}
/// Blocks an app or lets it go, now and in the list.
fn shut(s: &Shared, app: &str, path: &str, on: bool) -> Res<()> {
    let mut g = lock(&s.gate); if on { g.wall.as_mut().map_err(|e| e.clone())?.block(app, path).map_err(say)?; } else if let Ok(w) = &mut g.wall { w.free(app); } g.errors.remove(app); drop(g);
    let db = lock(&s.store); db.block(app, on)?; if yes(&db, LASTS) { lock(&s.gate).last(&db); } Ok(())
}
fn limits(s: &Store) -> Vec<Limit> { s.setting(LIMITS).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn keep_limits(s: &Store, l: &[Limit]) -> Res<()> { s.set(LIMITS, &serde_json::to_string(l)?) }
/// An app, or without one everything.
fn fence(s: &Shared, app: &str, on: bool) -> Res<()> {
    if app.is_empty() { lock(&s.gate).wall.as_mut().map_err(|e| e.clone())?.block_all(on).map_err(say)?; return lock(&s.store).set("pause", if on { "true" } else { "false" }); }
    let path = lock(&s.store).about(app)?.path; shut(s, app, &path, on)
}
/// The person decided about this app: its limit does not change that any more, until the next day or month.
fn by_hand(s: &Shared, app: &str) { let _one = lock(&s.used); let db = lock(&s.store); let mut l = limits(&db); if let Some(x) = l.iter_mut().find(|x| x.app == app && x.closed) { x.closed = false; let _ = keep_limits(&db, &l); } }
/// What happens to a limit: a new time has begun, or it is reached.
#[derive(Debug, PartialEq)]
enum Turn { Same, New, Full }
fn turn(l: &Limit, used: f64, began: i64) -> Turn { if l.hit != 0 && l.hit < began { Turn::New } else if l.hit == 0 && used >= l.bytes { Turn::Full } else { Turn::Same } }
fn watch_limits(s: &Shared) -> Res<()> {
    let mut used = lock(&s.used); let mut all = limits(&lock(&s.store)); used.retain(|a, _| all.iter().any(|l| l.app == *a)); if all.is_empty() { return Ok(()); } let mut changed = false;
    for l in &mut all {
        let (began, n) = { let db = lock(&s.store); let b = db.began(l.month)?; (b, db.used(&l.app, b)?) }; used.insert(l.app.clone(), n);
        if turn(l, n, began) == Turn::New { if std::mem::take(&mut l.closed) { if let Err(e) = fence(s, &l.app, false) { crate::note(&format!("The limit was not lifted: {e}")); } } l.hit = 0; changed = true; }
        if turn(l, n, began) != Turn::Full { continue; } l.hit = now(); changed = true;
        // One that is blocked already was blocked by the person, and stays so afterwards.
        let was = { let db = lock(&s.store); if l.app.is_empty() { yes(&db, "pause") } else { db.blocked()?.iter().any(|a| a.app == l.app) } }; if l.block && !was { match fence(s, &l.app, true) { Ok(_) => l.closed = true, Err(e) => crate::note(&format!("The limit could not block: {e}")) } }
        let who = if l.app.is_empty() { AppId { key: "svc:computer".into(), title: "This computer".into(), ..Default::default() } } else { let a = lock(&s.store).about(&l.app)?; AppId { key: a.app, title: a.title, path: a.path, ..Default::default() } };
        let gb = l.bytes / (1u64 << 30) as f64; let _ = lock(&s.store).event(now(), &EventKind::Limit, &who, &format!("{} GB {}{}", (gb * 10.0).round() / 10.0, if l.month { "this month" } else { "today" }, if l.closed { ", blocked until the next" } else { "" }));
    }
    if changed { keep_limits(&lock(&s.store), &all)?; } Ok(())
}
fn ads(s: &Shared, on: bool) -> Res<()> { if on { let n = crate::hosts::on()?; lock(&s.store).set(ADS, &serde_json::to_string(&(n as u32, now()))?) } else { crate::hosts::off()?; lock(&s.store).unset(ADS) } }
fn sites(s: &crate::store::Store) -> Vec<(String, i64)> { s.setting(SITES).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
/// New names come once a week, while it is on.
fn renew_ads(s: &Shared) { let old = lock(&s.store).setting(ADS).ok().flatten().and_then(|t| serde_json::from_str::<(u32, i64)>(&t).ok()).is_some_and(|a| now() - a.1 > 7 * 86400); if old && lock(&s.gate).wall.is_ok() { if let Err(e) = ads(s, true) { crate::note(&format!("The list of ads was not renewed: {e}")); } } }
/// Such an event belongs to no app.
fn network() -> AppId { AppId { key: "svc:network".into(), title: "Your network".into(), ..Default::default() } }
fn watch_router(s: &Weak<Shared>) -> Option<()> {
    let ours: Vec<_> = lan::ours().into_iter().map(|o| o.0).collect(); let (router, all) = (lan::router(), lan::neighbours()); let s = s.upgrade()?;
    let new = lock(&s.near).router.step(&ours, router, &all, Instant::now()); if let Some(w) = new { let _ = lock(&s.store).event(now(), &EventKind::Router, &network(), &w); } Some(())
}
/// Only when it was switched on, because Windows may ask the person about it.
fn watch_wifi(s: &Weak<Shared>) -> Option<()> {
    if !yes(&lock(&s.upgrade()?.store), WIFI) { return Some(()); }
    let r = wifi::air(); let s = s.upgrade()?; let (own, near) = match r { Ok(r) => { lock(&s.near).error.clear(); r } Err(e) => { lock(&s.near).error = e; return Some(()); } }; let Some(own) = own else { return Some(()) };
    let mut db = lock(&s.store); let mut known = db.setting(WIFI_KNOWN).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(); let (warn, learned) = near::twin(&own, &near, &mut known); if learned { let _ = db.set(WIFI_KNOWN, &serde_json::to_string(&known).unwrap_or_default()); }
    if let Some(w) = warn { let mut n = lock(&s.near); if n.wifi != w { n.wifi = w.clone(); drop(n); let _ = db.event(now(), &EventKind::Wifi, &network(), &w); } } Some(())
}
#[test]
fn a_limit_is_reached_once() {
    let mut l = Limit { bytes: 100.0, ..Default::default() }; assert_eq!((turn(&l, 99.0, 50), turn(&l, 100.0, 50)), (Turn::Same, Turn::Full)); l.hit = 60; assert_eq!((turn(&l, 500.0, 50), turn(&l, 0.0, 70)), (Turn::Same, Turn::New));
    let s = Store::open(Path::new(":memory:")).unwrap(); let (d, m) = (s.began(false).unwrap(), s.began(true).unwrap()); let t = now(); assert!(m <= d && d <= t && t - d <= 90_000 && t - m <= 32 * 86400, "{m} {d} {t}"); assert_eq!(s.used("", d).unwrap() + s.used("x", d).unwrap(), 0.0);
}
#[test]
fn changes_the_profile() {
    let mut p = Profiles { now: 0, all: vec![Profile { name: "Everyday".into(), ..Default::default() }] }; let l = |a: &[&str]| a.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    assert_eq!(p.turn("new", "Cafe", l(&["a"]), false), Ok(None)); assert!(p.turn("new", "cafe", l(&["a", "b"]), true).is_err() && p.turn("new", "  ", l(&["a", "b"]), true).is_err()); let t = p.turn("use", "Everyday", l(&["a", "b"]), true).unwrap().unwrap(); assert_eq!((t.apps, t.ask), (l(&["a"]), false));
    assert_eq!(p.turn("use", "everyday", l(&["a"]), false), Ok(None)); assert_eq!(p.turn("use", "Cafe", l(&[]), false).unwrap().unwrap().apps, l(&["a", "b"])); assert_eq!(p.turn("drop", "Cafe", l(&["a"]), true).unwrap().unwrap().apps, l(&[])); assert!(p.turn("drop", "Everyday", l(&[]), false).is_err() && p.turn("use", "x", l(&[]), false).is_err());
}

struct Before { created: i64, cpu: i64, read: u64, write: u64 }
struct Partner { rx: u64, tx: u64, last: Instant }

struct Watch {
    counters: perf::Counters,
    pulse: perf::Pulse,
    /// Since the last look.
    beats: Vec<perf::Beat>,
    /// Samples that are not written down yet.
    each: Vec<Point>,
    names: HashMap<String, Arc<str>>,
    sensors: sensors::Sensors,
    /// This program, and when a speed test of it moved something last.
    me: String, tested: Option<Instant>,
    /// The process with the relay, and what it moved since the last look.
    relay: Option<(u32, Vec<Carried>)>,
    listener: Option<trace::Listener>, heard: Instant,
    traffic: Traffic,
    before: HashMap<u32, Before>,
    at: Instant,
    /// (pid, created) -> the app
    whose: HashMap<(u32, i64), AppId>,
    /// The last app under a pid, for bytes that arrive just after it ended.
    last_whose: HashMap<u32, AppId>,
    services: HashMap<u32, Vec<(String, String)>>,
    asked_services: Instant,
    volumes: Vec<Volume>,
    asked_volumes: Option<Instant>,
    talks: HashMap<trace::Flow, Partner>,
    seen: HashSet<(u32, IpAddr, u16)>,
    windows: [(i64, Window); 2],
    lines: Lines,
    /// Those of the last look only.
    fresh: Lines,
    known: HashMap<String, Known>,
    /// Seconds in front and only running, not written down yet.
    times: HashMap<String, (f64, f64)>, /** Of this minute: how many looks, the parts added up, the cores. */ parts: (f64, HashMap<String, [f64; 3]>, Vec<f64>),
    /// A new file knows no app yet. What is there in the first minutes is not news.
    quiet_until: i64,
    news: Vec<(EventKind, AppId, String)>,
    who: HashMap<String, AppId>,
    wrote_lines: i64,
    cleaned: i64,
}

fn listen() -> (Option<trace::Listener>, Traffic) { match trace::Listener::start() { Ok(l) => (Some(l), Traffic::On), Err(trace::Refused::NeedsAdmin) => (None, Traffic::NeedsAdmin), Err(trace::Refused::Other(e)) => (None, Traffic::Failed(e)) } }
/// The file of a program on this computer, written as Windows itself does when it runs.
#[cfg(unix)]
fn program_file(path: &str) -> Res<String> {
    use std::os::unix::fs::PermissionsExt; let real = std::fs::canonicalize(path).map_err(|_| "The program is not there any more.")?;
    if !path.starts_with('/') || !real.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) { return Err("This is not a program on this computer.".into()); } Ok(real.to_string_lossy().into())
}
#[cfg(windows)]
fn program_file(path: &str) -> Res<String> {
    let real = std::fs::canonicalize(path).map_err(|_| "The program is not there any more.")?;
    let p = real.to_string_lossy(); let p = p.strip_prefix(r"\\?\").unwrap_or(&p);
    if p.get(1..3) != Some(":\\") || !real.is_file() || !real.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) { return Err("This is not a program on this computer. Choose a file that ends with .exe".into()); }
    Ok(p.into())
}
impl Watch {
    /// Without the stream every app would seem to send nothing, so it is started again.
    fn hear(&mut self) {
        let lost = self.listener.as_ref().map_or(matches!(self.traffic, Traffic::Failed(_)), |l| l.is_over());
        if lost && self.heard.elapsed().as_secs() >= 5 { self.heard = Instant::now(); self.listener = None; (self.listener, self.traffic) = listen(); }
    }
    fn new(known: HashMap<String, Known>, quiet_until: i64) -> Watch {
        let (listener, traffic) = listen();
        Watch {
            counters: perf::Counters::new(), pulse: perf::Pulse::new(), beats: vec![], each: vec![], names: HashMap::new(), sensors: sensors::Sensors::start(), me: std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), tested: None, relay: None, listener, heard: Instant::now(), traffic, before: HashMap::new(), at: Instant::now(), whose: HashMap::new(), last_whose: HashMap::new(),
            services: process::services(), asked_services: Instant::now(), volumes: vec![], asked_volumes: None, talks: HashMap::new(), seen: HashSet::new(), windows: [(FINE, Window::default()), (COARSE, Window::default())],
            lines: Lines::new(), fresh: Lines::new(), quiet_until, known, times: HashMap::new(), parts: Default::default(), news: vec![], who: HashMap::new(), wrote_lines: now(), cleaned: 0,
        }
    }

    fn run(mut self, s: &Shared) {
        self.look(); // the first look only remembers the counters
        let (mut next, mut beat) = (Instant::now() + BEAT, Instant::now() + BEAT);
        while !s.stop.load(Relaxed) {
            if Instant::now() >= beat {
                beat = (beat + BEAT).max(Instant::now() + BEAT / 2);
                let b = self.pulse.beat();
                if b.secs < SLEPT {
                    let mut l = lock(&s.live);
                    let p = Point { ts: (moment() * 100.0).round() / 100.0, cpu: b.cpu, cpu_max: b.cpu, ram: perf::memory().0 as f64, gpu: l.now.host.gpu.unwrap_or(0.0), read: b.read, write: b.write, rx: b.rx, tx: b.tx, idle: process::idle_secs() >= 300 };
                    self.each.push(p.clone());
                    while l.ring.front().is_some_and(|o| o.ts < p.ts - LIVE_SECS as f64) { l.ring.pop_front(); }
                    l.ring.push_back(p);
                    self.beats.push(b);
                }
            }
            if Instant::now() >= next {
                next = Instant::now() + Duration::from_secs(1);
                { let mut p = lock(&s.sniff); if p.as_ref().is_some_and(|p| p.1.elapsed().as_secs() > 6 && lock(&p.0.tape).0.is_none()) { *p = None; } }
                taping(s); self.hear();
                let mut guards = vec![];
                self.relay = { let mut r = lock(&s.relay); if r.as_ref().is_some_and(|r| r.1.elapsed().as_secs() > 5) { *r = None; } if let Some(r) = r.as_ref() { guards = r.3.clone(); } r.as_mut().map(|r| (r.0, std::mem::take(&mut r.2))) };
                if let Some((snap, secs)) = self.look() {
                    self.stopped(s);
                    guard(s, &snap, &guards);
                    let new = self.strangers();
                    self.remember(&snap, secs, &s.store);
                    if !new.is_empty() { hold(s, &new); }
                    let mut l = lock(&s.live);
                    l.written = self.wrote_lines;
                    let (at, old) = (moment(), moment() - LIVE_SECS as f64);
                    l.talks.push_back((at, secs, std::mem::take(&mut self.fresh)));
                    while l.talks.front().is_some_and(|t| t.0 < old) { l.talks.pop_front(); }
                    l.uses.push_back((at, secs, self.uses(&snap)));
                    while l.uses.front().is_some_and(|t| t.0 < old) { l.uses.pop_front(); }
                    if l.who.len() != self.who.len() { l.who = self.who.clone(); }
                    l.now = snap;
                }
                if guards.is_empty() && now() - s.asked.load(Relaxed) > IDLE_AFTER { next += Duration::from_secs(IDLE_TICK as u64 - 1); }
            }
            // Somebody who opens the window does not wait for a slow look.
            if now() - s.asked.load(Relaxed) <= 1 { next = next.min(self.at + Duration::from_secs(1)); }
            std::thread::sleep(next.min(beat).saturating_duration_since(Instant::now()));
        }
        self.write_down(&s.store, true);
    }

    /// What each app uses, without those that do next to nothing: this is kept for every look.
    fn uses(&mut self, s: &Snapshot) -> Vec<(Arc<str>, [f32; 7])> {
        let mut m: HashMap<&str, [f64; 7]> = HashMap::new();
        for p in &s.procs { let v = m.entry(&p.app).or_default(); for (v, n) in v.iter_mut().zip([p.cpu, p.ram as f64, p.gpu, p.read, p.write, p.rx, p.tx]) { *v += n; } }
        m.into_iter().filter(|(_, v)| v[0] >= 0.05 || v[1] >= 50e6 || v[2] >= 0.05 || v[3] + v[4] >= 1000.0 || v[5] + v[6] >= 1.0).map(|(k, v)| (match self.names.get(k) { Some(n) => n.clone(), None => { let n: Arc<str> = k.into(); self.names.insert(k.into(), n.clone()); n } }, v.map(|v| v as f32))).collect()
    }
    fn app_of(&mut self, p: &process::Raw) -> AppId {
        if let Some(a) = self.whose.get(&(p.pid, p.created)) { return a.clone(); }
        let path = process::path(p.pid);
        let inside = self.services.get(&p.pid);
        let a = if p.name.eq_ignore_ascii_case("svchost.exe") {
            // Dozens of processes with one program: the service is what matters.
            let Some(list) = inside else { return AppId { key: "svchost.exe".into(), title: "Windows service".into(), path, ..Default::default() } }; // asked again next time
            let join = |f: fn(&(String, String)) -> &str| { let mut v: Vec<_> = list.iter().map(f).collect(); v.dedup(); v.join(", ") };
            AppId { key: format!("svc:{}", join(|s| &s.0)), title: join(|s| &s.1), path, ..Default::default() }
        } else if path.is_empty() || p.pid == 4 {
            AppId { key: p.name.to_lowercase(), title: match p.name.as_str() { "System" => "Windows kernel".into(), "Registry" => "Windows registry".into(), "kernel" if cfg!(unix) => "Linux kernel".into(), n => inside.and_then(|l| l.first()).map_or(n.into(), |s| s.1.clone()) }, ..Default::default() }
        } else {
            let n = process::named(&path);
            AppId { key: path.to_lowercase(), title: if n.title.is_empty() { p.name.trim_end_matches(".exe").into() } else { n.title }, path, publisher: n.publisher, version: n.version }
        };
        self.whose.insert((p.pid, p.created), a.clone());
        self.check_file(&a);
        a
    }

    /// Has the program's file changed since it was last seen?
    fn check_file(&mut self, a: &AppId) {
        if a.path.is_empty() || a.key.starts_with("svc:") { return; }
        let Ok(m) = std::fs::metadata(&a.path) else { return };
        let time = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let stamp = format!("{}:{time}", m.len());
        let k = self.known.entry(a.key.clone()).or_default();
        if k.stamp == stamp { return; }
        let changed = !k.stamp.is_empty();
        k.stamp = stamp;
        // Only for apps that use the network: the others change with every update of Windows.
        self.news.push((EventKind::ProgramChanged, a.clone(), if changed && k.first_net.is_some() { a.version.clone() } else { String::from("-") }));
    }

    /// None for the first look and after sleep, when there is nothing to compare with.
    fn look(&mut self) -> Option<(Snapshot, f64)> {
        let raw = process::list();
        let secs = self.at.elapsed().as_secs_f64();
        self.at = Instant::now();
        let p = self.counters.read();
        if let Some(l) = &self.listener { l.frames(crate::beat::FRAMES.load(Relaxed)); } let mut flows = trace::take();
        // What the relay sends is not its own: it belongs to the apps it did it for.
        let (relay, carried) = self.relay.take().map_or((None, vec![]), |r| (Some(r.0), r.1));
        if let Some(pid) = relay { flows.retain(|f, _| f.pid != pid); }
        let new_host = raw.iter().any(|p| p.name.eq_ignore_ascii_case("svchost.exe") && !self.services.contains_key(&p.pid));
        if self.asked_services.elapsed().as_secs() > if new_host { 5 } else { 60 } { self.services = process::services(); self.asked_services = Instant::now(); }

        let whole = perf::processors() as f64 * secs * 1e7;
        let mut bytes: HashMap<u32, (u64, u64)> = HashMap::new();
        let mut test = (0, 0); let own: HashSet<trace::Flow> = flows.keys().filter(|f| self.is_test(f.pid, &f.ip)).cloned().collect();
        for (f, v) in &flows { let b = if own.contains(f) { &mut test } else { bytes.entry(f.pid).or_default() }; b.0 += v.0; b.1 += v.1; }
        if test.0 + test.1 > 0 { self.tested = Some(Instant::now()); }
        for c in &carried { let b = bytes.entry(c.pid).or_default(); b.0 += c.rx; b.1 += c.tx; }
        let (mut procs, mut before, mut idle) = (vec![], HashMap::new(), None);
        for r in &raw {
            let old = self.before.get(&r.pid).filter(|b| b.created == r.created);
            let share = old.map_or(0.0, |b| ((r.cpu - b.cpu) as f64 / whole * 100.0).clamp(0.0, 100.0));
            let rate = |new: u64, old: Option<u64>| old.map_or(0.0, |o| new.saturating_sub(o) as f64 / secs);
            let (read, write) = (rate(r.read, old.map(|b| b.read)), rate(r.write, old.map(|b| b.write)));
            before.insert(r.pid, Before { created: r.created, cpu: r.cpu, read: r.read, write: r.write });
            if r.pid == 0 { idle = Some(share); continue; }
            let a = self.app_of(r);
            let (gpu, gpu_ram) = p.gpu_of.get(&r.pid).copied().unwrap_or_default();
            let (rx, tx) = bytes.remove(&r.pid).unwrap_or_default();
            procs.push(Proc { pid: r.pid, parent: r.parent, created: r.created, name: r.name.clone(), app: a.key.clone(), title: a.title.clone(), path: a.path.clone(), cpu: share, ram: r.ram, gpu, gpu_ram, read, write, rx: rx as f64 / secs, tx: tx as f64 / secs, threads: r.threads, handles: r.handles });
            self.last_whose.insert(r.pid, a);
        }
        let first = self.before.is_empty();
        self.before = before;
        self.whose.retain(|k, _| self.before.get(&k.0).is_some_and(|b| b.created == k.1));

        // Who talked to whom.
        let t = Instant::now();
        for (f, v) in &flows {
            let k = self.talks.entry(f.clone()).or_insert(Partner { rx: 0, tx: 0, last: t });
            (k.rx, k.tx, k.last) = (k.rx + v.0, k.tx + v.1, t);
            let who = if own.contains(f) { tested::app() } else { self.last_whose.get(&f.pid).cloned().unwrap_or_else(ended) };
            let others = f.port == 0 && f.ip.is_unspecified();
            let line = Line { app: who.key.clone(), remote: trace::name_of(&f.ip).unwrap_or_else(|| if others { "others".into() } else { f.ip.to_string() }), ip: if others { String::new() } else { f.ip.to_string() }, port: server_port(f.port), udp: f.udp };
            for all in [&mut self.lines, &mut self.fresh] { let s = all.entry(line.clone()).or_default(); (s.0, s.1) = (s.0 + v.0 as f64, s.1 + v.1 as f64); }
            if !ip_is_near(&f.ip) { self.on_network(&who); }
            self.who.entry(who.key.clone()).or_insert(who);
        }
        for c in &carried {
            let Some(who) = self.last_whose.get(&c.pid).filter(|a| a.key == c.app).cloned() else { continue };
            let line = Line { app: who.key.clone(), remote: c.remote.clone(), ip: c.ip.clone(), port: server_port(c.port), udp: false };
            for all in [&mut self.lines, &mut self.fresh] { let s = all.entry(line.clone()).or_default(); (s.0, s.1) = (s.0 + c.rx as f64, s.1 + c.tx as f64); }
            self.on_network(&who);
            self.who.entry(who.key.clone()).or_insert(who);
        }
        let conns = self.connections();
        // Without the event stream there are no bytes, but the partners are still worth remembering.
        let mut seen = HashSet::new();
        for c in conns.iter().filter(|c| !c.udp && !c.remote.is_empty() && c.state == "Connected") {
            let Ok(ip) = c.remote.parse::<IpAddr>() else { continue };
            if ip.is_loopback() || Some(c.pid) == relay { continue; }
            if !self.seen.contains(&(c.pid, ip, c.remote_port)) {
                let line = Line { app: c.app.clone(), remote: c.host.clone().unwrap_or(c.remote.clone()), ip: c.remote.clone(), port: server_port(c.remote_port), udp: false };
                self.lines.entry(line.clone()).or_default();
                self.fresh.entry(line).or_default();
                if let Some(a) = if c.app == tested::KEY { Some(tested::app()) } else { self.last_whose.get(&c.pid).cloned() }.filter(|_| !ip_is_near(&ip)) { self.on_network(&a); }
            }
            seen.insert((c.pid, ip, c.remote_port));
        }
        self.seen = seen;
        for c in conns.iter().filter(|c| !c.udp && c.remote.is_empty()) {
            let Ok(at) = c.local.parse::<std::net::SocketAddr>() else { continue };
            // High numbers are given out by Windows and differ each time.
            if at.ip().is_loopback() || at.port() >= 49152 { continue; }
            let k = self.known.entry(c.app.clone()).or_default();
            if k.ports.contains(&at.port()) { continue; }
            k.ports.push(at.port());
            if let Some(a) = self.last_whose.get(&c.pid) { self.news.push((EventKind::PortOpened, a.clone(), at.port().to_string())); }
        }
        for q in &procs { if !self.who.contains_key(&q.app) { self.who.insert(q.app.clone(), self.last_whose.get(&q.pid).cloned().unwrap_or_default()); } }
        if self.last_whose.len() > 20_000 { self.last_whose.retain(|p, _| self.before.contains_key(p)); }

        // It stays in the lists for a moment, so it does not come and go.
        if self.tested.is_some_and(|t| t.elapsed().as_secs() < 20) { let a = tested::app(); procs.push(Proc { name: a.title.clone(), app: a.key.clone(), title: a.title.clone(), path: a.path.clone(), rx: test.0 as f64 / secs, tx: test.1 as f64 / secs, ..Default::default() }); self.who.entry(a.key.clone()).or_insert(a); }

        // Bytes of processes that have already gone still count for their app.
        for (pid, (rx, tx)) in bytes {
            let a = self.last_whose.get(&pid).cloned().unwrap_or_else(ended);
            procs.push(Proc { pid, name: "(ended)".into(), app: a.key, title: a.title, path: a.path, rx: rx as f64 / secs, tx: tx as f64 / secs, ..Default::default() });
        }
        if first || !(0.2..SLEPT).contains(&secs) { return None; }
        if self.asked_volumes.is_none_or(|t| t.elapsed().as_secs() >= 10) { self.volumes = perf::volumes(); self.asked_volumes = Some(Instant::now()); }
        let (host, disks) = self.beaten();
        let (ram_used, ram_total, commit_used, commit_limit) = perf::memory();
        // Windows books the time of a sleeping core late, so the idle time can be too much for a moment.
        let busy = procs.iter().map(|p| p.cpu).sum::<f64>().max(100.0 - idle.unwrap_or(100.0)).min(100.0);
        let sensed = self.sensors.now();
        let mut heat: Vec<Heat> = sensed.disks.iter().filter_map(|d| Some(Heat { name: d.name.clone(), heat: d.heat? })).collect();
        let disks = disks.into_iter().map(|(n, read, write, busy)| { let d = sensed.disks.iter().find(|d| d.number == n).cloned().unwrap_or(Drive { name: format!("Disk {n}"), ..Default::default() }); Drive { number: n, letters: self.volumes.iter().filter(|v| v.disk == Some(n)).map(|v| v.name.clone()).collect(), read, write, busy, ..d } }).collect();
        let mut cards = sensed.cards;
        for c in &mut cards { if let Some((load, ram)) = c.luid.and_then(|l| p.cards.get(&l)) { c.load.get_or_insert(*load); if c.ram_used == 0 { c.ram_used = *ram; } } }
        if let Some(t) = p.board { heat.push(Heat { name: if cfg!(windows) { "Mainboard" } else { "Processor" }.into(), heat: t }); }
        let host = Host { cpu: busy, cores: p.cores, ram_used, ram_total, commit_used, commit_limit, gpu: p.gpu, gpu_ram: p.gpu_ram, read: host.read, write: host.write, rx: host.rx, tx: host.tx, up_secs: perf::up_secs(), cards, heat, disks, battery: perf::battery() };
        Some((Snapshot { ts: now(), traffic: self.traffic.clone(), host, volumes: self.volumes.clone(), procs, conns, frames: crate::beat::frames(), ping: crate::beat::way() }, secs))
    }

    /// The average of the beats since the last look.
    fn beaten(&mut self) -> (perf::Beat, Vec<(u32, f64, f64, f64)>) {
        let (l, mut o) = (std::mem::take(&mut self.beats), perf::Beat::default());
        let all = l.iter().map(|b| b.secs).sum::<f64>().max(1e-3);
        for b in &l {
            let k = b.secs / all;
            for (o, v) in [(&mut o.cpu, b.cpu), (&mut o.read, b.read), (&mut o.write, b.write), (&mut o.rx, b.rx), (&mut o.tx, b.tx)] { *o += v * k; }
            for d in &b.disks { let e = match o.disks.iter().position(|e| e.0 == d.0) { Some(i) => &mut o.disks[i], None => { o.disks.push((d.0, 0.0, 0.0, 0.0)); o.disks.last_mut().unwrap() } }; e.1 += d.1 * k; e.2 += d.2 * k; e.3 += d.3 * k; }
        }
        let d = std::mem::take(&mut o.disks);
        (o, d)
    }

    fn connections(&mut self) -> Vec<Conn> {
        self.talks.retain(|_, t| t.last.elapsed().as_secs() < 3600);
        let sockets = net::sockets();
        let who = |pid: u32, to: Option<IpAddr>| if to.is_some_and(|ip| self.is_test(pid, &ip)) { tested::app() } else { self.last_whose.get(&pid).cloned().unwrap_or_else(ended) };
        let show = |(ip, port): (IpAddr, u16)| std::net::SocketAddr::new(ip, port).to_string();
        let mut out: Vec<Conn> = sockets.iter().filter(|s| s.pid != 0).map(|s| {
            let a = who(s.pid, s.remote.map(|r| r.0));
            let t = s.remote.and_then(|(ip, port)| self.talks.get(&trace::Flow { pid: s.pid, udp: s.udp, ip, port }));
            Conn { pid: s.pid, app: a.key, title: a.title, udp: s.udp, local: show(s.local), remote: s.remote.map_or(String::new(), |r| r.0.to_string()), remote_port: s.remote.map_or(0, |r| r.1), host: s.remote.and_then(|r| trace::name_of(&r.0)), country: s.remote.map_or("", |r| geo::country(r.0)).into(), state: s.state.into(), rx: t.map_or(0, |t| t.rx), tx: t.map_or(0, |t| t.tx) }
        }).collect();
        for (f, t) in self.talks.iter().filter(|(f, t)| f.udp && t.last.elapsed() < UDP_OPEN && !f.ip.is_unspecified()) {
            let a = who(f.pid, Some(f.ip));
            out.push(Conn { pid: f.pid, app: a.key, title: a.title, udp: true, local: String::new(), remote: f.ip.to_string(), remote_port: f.port, host: trace::name_of(&f.ip), country: geo::country(f.ip).into(), state: "Active".into(), rx: t.rx, tx: t.tx });
        }
        out
    }

    /// A speed test, and not something PcPiper needs for itself.
    fn is_test(&self, pid: u32, ip: &IpAddr) -> bool { self.last_whose.get(&pid).is_some_and(|a| a.path.eq_ignore_ascii_case(&self.me)) && tested::is(ip, trace::name_of(ip).as_deref()) }
    fn on_network(&mut self, a: &AppId) {
        let k = self.known.entry(a.key.clone()).or_default();
        if k.first_net.is_none() { k.first_net = Some(now()); self.news.push((EventKind::FirstNetwork, a.clone(), String::new())); }
    }

    /// Apps that went online for the first time just now and may be held back.
    fn strangers(&self) -> Vec<AppId> {
        if now() < self.quiet_until { return vec![]; }
        self.news.iter().filter(|(k, a, _)| *k == EventKind::FirstNetwork && may_hold(a)).map(|(_, a, _)| a.clone()).collect()
    }

    /// What the firewall stopped since the last look.
    fn stopped(&mut self, s: &Shared) {
        let mut g = lock(&s.gate);
        let Ok(w) = &g.wall else { return };
        let mut tries: HashMap<String, (i64, String)> = HashMap::new();
        for t in w.stopped() {
            // Windows says it without the drive.
            let Some(key) = self.who.keys().find(|k| !t.path.is_empty() && k.get(2..) == Some(&t.path)) else { continue };
            let e = tries.entry(key.clone()).or_default();
            *e = (e.0 + 1, trace::name_of(&t.ip).unwrap_or_else(|| t.ip.to_string()));
        }
        for (key, (n, remote)) in tries {
            if let Err(e) = lock(&s.store).tried(&key, now(), n, &remote) { crate::note(&format!("The attempt was not written: {e}")); }
            if g.said.get(&key).is_some_and(|t| now() - t < SAY_BLOCKED) { continue; }
            g.said.insert(key.clone(), now());
            if let Some(a) = self.who.get(&key) { self.news.push((EventKind::Blocked, a.clone(), remote)); }
        }
    }

    fn remember(&mut self, s: &Snapshot, secs: f64, store: &Mutex<Store>) {
        if !self.news.is_empty() {
            let mut db = lock(store);
            for (kind, a, detail) in std::mem::take(&mut self.news) {
                let r = self.known.get(&a.key).map_or(Ok(()), |k| db.remember(&a, k)).and_then(|_| if detail == "-" || (s.ts < self.quiet_until && kind != EventKind::Blocked) { Ok(()) } else { db.event(s.ts, &kind, &a, &detail) });
                if let Err(e) = r { crate::note(&format!("The event was not written: {e}")); }
            }
        }
        if self.windows.iter().any(|(step, w)| w.secs > 0.0 && w.start != s.ts / step * step) || s.ts - self.wrote_lines >= 60 { self.write_down(store, false); }
        let h = &s.host;
        let host = Sum { cpu: h.cpu * secs, ram: h.ram_used as f64 * secs, gpu: h.gpu.unwrap_or(0.0) * secs, read: h.read * secs, write: h.write * secs, rx: h.rx * secs, tx: h.tx * secs };
        self.parts.0 += 1.0; for (k, v) in parts(h) { let o = self.parts.1.entry(k).or_default(); o[0] += v[0]; o[1] += v[1]; o[2] += 1.0; } self.parts.2.resize(h.cores.len(), 0.0); for (o, c) in self.parts.2.iter_mut().zip(&h.cores) { *o += c; }
        let idle = process::idle_secs() >= 300;
        let front = if idle { None } else { process::front().and_then(|p| self.last_whose.get(&p)).map(|a| a.key.clone()) };
        let mut here = HashSet::new();
        for p in &s.procs {
            if p.pid == 0 || p.app == "?" || !here.insert(p.app.as_str()) { continue; }
            let is = front.as_deref() == Some(&p.app);
            // Parts of Windows always run: that says nothing.
            if !is && !own_program(&p.app, &p.path) { continue; }
            let t = self.times.entry(p.app.clone()).or_default();
            if is { t.0 += secs } else { t.1 += secs }
        }
        for (step, w) in &mut self.windows {
            w.start = s.ts / *step * *step;
            w.secs += secs;
            w.cpu_max = w.cpu_max.max(h.cpu);
            if idle { w.idle += secs; }
            w.host.add(&host);
            for p in &s.procs {
                let one = Sum { cpu: p.cpu * secs, ram: p.ram as f64 * secs, gpu: p.gpu * secs, read: p.read * secs, write: p.write * secs, rx: p.rx * secs, tx: p.tx * secs };
                match w.apps.get_mut(&p.app) { Some(a) => a.add(&one), None => { w.apps.insert(p.app.clone(), one); } }
            }
        }
    }

    /// Puts the finished periods in the history, or everything at the end.
    fn write_down(&mut self, store: &Mutex<Store>, all: bool) {
        let (t, mut s) = (now(), lock(store));
        let told = |r: Res<()>| if let Err(e) = r { crate::note(&format!("The history was not written: {e}")); };
        for (step, w) in &mut self.windows {
            if w.secs > 0.0 && (all || w.start != t / *step * *step) { told(s.write_use(*step, &std::mem::take(w), &self.who)); }
        }
        if !self.times.is_empty() { told(s.write_time(t, &std::mem::take(&mut self.times), &self.who)); }
        if !self.lines.is_empty() { told(s.write_talk(t, &std::mem::take(&mut self.lines), &self.who)); }
        let (n, all, cores) = std::mem::take(&mut self.parts); if n > 0.0 { told(s.write_parts(&PartsAt { ts: self.wrote_lines / 60 * 60, all: all.into_iter().map(|(k, v)| (k, [(v[0] / v[2]) as f32, (v[1] / v[2]) as f32])).collect(), cores: cores.iter().map(|c| (c / n).clamp(0.0, 100.0) as u8).collect() })); }
        told(s.write_each(&std::mem::take(&mut self.each)));
        self.wrote_lines = t;
        if t - self.cleaned > 3600 { told(s.forget_old(t)); self.cleaned = t; }
    }
}

/// Not a part of Windows.
fn own_program(key: &str, path: &str) -> bool {
    static WINDOWS: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase() + "\\");
    !path.is_empty() && !key.starts_with("svc:") && !path.to_lowercase().starts_with(WINDOWS.as_str())
}
/// Windows itself and this program are never held back: without them the computer has no names, updates or clock.
fn may_hold(a: &AppId) -> bool { own_program(&a.key, &a.path) && !std::env::current_exe().is_ok_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&a.path)) }
/// The programs that may not get out by themselves now, with the helpers of the chosen apps.
fn held(s: &Snapshot, guards: &[Guard]) -> HashSet<String> {
    if guards.is_empty() { return HashSet::new(); }
    let by: HashMap<u32, &Proc> = s.procs.iter().map(|p| (p.pid, p)).collect();
    s.procs.iter().filter(|p| may_hold(&AppId { key: p.app.clone(), path: p.path.clone(), ..Default::default() })).filter(|p| {
        let mut at: &Proc = p;
        let all = family(p.path.to_lowercase(), |_| { at = *by.get(&at.parent).filter(|u| u.created <= at.created)?; Some(at.path.to_lowercase()).filter(|p| !p.is_empty()) });
        guards.iter().any(|g| chosen(&g.apps, &all) == g.only && !chosen(&g.free, &all[..1]))
    }).map(|p| p.path.clone()).collect()
}
fn guard(s: &Shared, snap: &Snapshot, guards: &[Guard]) {
    let mut g = lock(&s.gate);
    let Ok(w) = &mut g.wall else { return };
    if guards.is_empty() && w.guarded() == 0 { return; }
    if let Err(wall::Refused::Other(e)) = w.guard(&held(snap, guards)) { crate::note(&format!("An app could not be held back: {e}")); }
}
/// Blocks new apps, if that is wanted. Their first packets are out by then: they are only noticed because of them.
fn hold(s: &Shared, new: &[AppId]) {
    if lock(&s.store).setting("ask").ok().flatten().as_deref() != Some("true") { return; }
    for a in new {
        { let mut g = lock(&s.gate); if g.wall.is_err() { return; } g.block(&a.key, &a.path); }
        if let Err(e) = lock(&s.store).block(&a.key, true) { crate::note(&format!("The block was not written: {e}")); }
    }
}
fn ended() -> AppId { AppId { key: "?".into(), title: "Ended before it was seen".into(), ..Default::default() } }
fn ip_is_near(ip: &IpAddr) -> bool { geo::country(*ip) == "LAN" }
/// When somebody connects to us, their port is a random number: as separate servers these would never end.
fn server_port(p: u16) -> u16 { if p >= 49152 { 0 } else { p } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_look_is_quick() {
        let mut w = Watch::new(HashMap::new(), 0);
        w.look();
        std::thread::sleep(Duration::from_millis(500));
        // The quickest counts: the other tests run at the same time and take their share.
        let best = (0..5).map(|_| { let t = Instant::now(); w.look(); t.elapsed() }).min().unwrap();
        println!("one look: {best:?}");
        assert!(best < Duration::from_millis(400));
    }
    /// Any program can be added, and only programs.
    #[test]
    fn knows_a_program_from_a_file() {
        let me = std::env::current_exe().unwrap(); let p = program_file(&me.to_string_lossy()).unwrap(); assert!(if cfg!(unix) { p.starts_with('/') } else { p.ends_with(".exe") && !p.starts_with(r"\") });
        assert!(program_file("Cargo.toml").is_err() && program_file(r"C:\nowhere\x.exe").is_err() && program_file(if cfg!(unix) { "/usr" } else { r"C:\Windows" }).is_err());
    }
    /// Two WireGuard files beside each other; one goes, the other stays. No tunnel is started.
    #[test]
    fn keeps_several_profiles() {
        let dir = std::env::temp_dir().join(format!("whoisthere-wires-{}", std::process::id()));
        let e = Engine::start(&dir).unwrap();
        let file = |s: &str| format!("[Interface]\nPrivateKey = a=\nAddress = 10.0.0.2/32\n[Peer]\nPublicKey = b=\nAllowedIPs = 0.0.0.0/0\nEndpoint = {s}:51820\n");
        let ok = |r: Reply| assert!(matches!(r, Reply::Done), "{r:?}");
        let all = || { let Reply::Vpn(v) = e.answer(Request::Vpn) else { panic!() }; v.all };
        for (id, name) in [("a1", "Home"), ("b2", "")] { ok(e.answer(Request::VpnProfile { id: id.into(), name: name.into(), text: file(id) })); }
        ok(e.answer(Request::VpnApps { id: "a1".into(), only: false, apps: vec!["c:\\x.exe".into()] }));
        let l = all();
        assert_eq!((l.len(), l[0].name.as_str(), l[0].only, l[0].apps.len(), l[1].name.as_str(), l[1].only), (2, "Home", false, 1, "b2:51820", true));
        ok(e.answer(Request::VpnProfile { id: "a1".into(), name: String::new(), text: String::new() }));
        assert_eq!(all().iter().map(|w| w.id.as_str()).collect::<Vec<_>>(), ["b2"]);
        assert!(matches!(e.answer(Request::VpnProfile { id: "../x".into(), name: String::new(), text: file("x") }), Reply::Error(_)));
        assert!(matches!(e.answer(Request::Setting { key: "vpn.b2.server".into() }), Reply::Error(_)));
        drop(e);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn holds_only_strangers() {
        let app = |key: &str, path: &str| AppId { key: key.into(), path: path.into(), ..Default::default() };
        assert!(may_hold(&app("c:\\games\\new.exe", "C:\\Games\\new.exe")));
        assert!(!may_hold(&app("svc:Dnscache", "C:\\Windows\\System32\\svchost.exe")) && !may_hold(&app("System", "")));
        assert!(!may_hold(&app("c:\\windows\\explorer.exe", "C:\\Windows\\explorer.exe")));
        let own = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        assert!(!may_hold(&app(&own.to_lowercase(), &own)));
    }
    #[test]
    fn holds_an_app_and_its_helpers() {
        let p = |pid, parent, path: &str| Proc { pid, parent, created: pid as i64, app: path.to_lowercase(), path: path.into(), ..Default::default() };
        let s = Snapshot { procs: vec![p(1, 0, r"C:\Windows\explorer.exe"), p(2, 1, r"C:\Program Files\Foo\foo.exe"), p(3, 2, r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\1.2.3\msedgewebview2.exe"), p(4, 1, r"C:\Bar\bar.exe"), p(5, 2, r"C:\Tor\tor.exe")], ..Default::default() };
        let foo = vec![r"c:\program files\foo\foo.exe".to_string()];
        let names = |only, free: &[&str]| { let mut v: Vec<String> = held(&s, &[Guard { only, apps: foo.clone(), free: free.iter().map(|f| f.to_string()).collect() }]).into_iter().map(|p| p.rsplit('\\').next().unwrap().to_string()).collect(); v.sort(); v };
        assert_eq!(names(true, &[]), ["foo.exe", "msedgewebview2.exe"]);
        assert_eq!(names(false, &[r"c:\tor\tor.exe"]), ["bar.exe"]);
        assert!(held(&s, &[]).is_empty());
    }
    /// Works a processor and a disk, and looks for it in the answer.
    #[test]
    fn sees_work() {
        // On Linux the usual place for such files is often in memory.
        let dir = if cfg!(unix) { std::env::current_dir().unwrap() } else { std::env::temp_dir() }.join(format!("whoisthere-test-{}", std::process::id()));
        let e = Engine::start(&dir).unwrap();
        let (begun, block) = (Instant::now(), vec![7u8; 1 << 20]); let ends = Arc::new(AtomicBool::new(false)); let end = ends.clone();
        std::thread::spawn(move || while !end.load(Relaxed) { std::hint::spin_loop() }); // one core, all the time
        // Looks again and again, as the window does. On a busy computer the first looks come late, so it has more time than it needs.
        let (mut wrote, mut why) = (0.0, String::new()); let one_core = 100.0 / perf::processors() as f64;
        let (s, me) = loop {
            // Windows writes later when it likes, unless it is told to do it now. With a rest between, so the engine has the disk too.
            for _ in 0..8 { wrote += block.len() as f64; use std::io::Write; let mut f = std::fs::File::create(dir.join("work")).unwrap(); f.write_all(&block).unwrap(); f.sync_all().unwrap(); std::thread::sleep(Duration::from_millis(40)); }
            assert!(begun.elapsed().as_secs() < 25, "{why}"); let Reply::Now(s) = e.answer(Request::Now) else { panic!() }; if begun.elapsed().as_secs() < 8 { continue; }
            let Some(me) = s.procs.iter().find(|p| p.pid == std::process::id()).cloned() else { why = "this program is not there".into(); continue }; let sum: f64 = s.procs.iter().map(|p| p.cpu).sum();
            // The other tests run in this program too, so it may be more than the one core. When others fill the computer it gets less.
            let least = if s.host.cpu > 90.0 { 0.1 } else { 0.5 };
            if me.cpu > one_core * least && me.cpu <= 100.0 && s.host.cpu >= me.cpu * 0.5 && s.host.cpu <= 100.0 && s.host.ram_used > 0 && !s.conns.is_empty() && (sum - s.host.cpu).abs() < 10.0 { break (s, me); }
            why = format!("processes {sum}, computer {}, {me:?}", s.host.cpu);
        };
        ends.store(true, Relaxed);
        // Disks differ a lot, so what is seen is compared with what was really written in a second.
        let real = wrote / begun.elapsed().as_secs_f64();
        let key = me.app.clone();
        e.stop();
        let Reply::Apps(all) = e.answer(Request::Apps { from: now() - 3600, to: now() }) else { panic!() };
        let kept = all.iter().find(|a| a.app == key).unwrap().write; assert!(kept > real * 0.4, "{kept} of {real}");
        let Reply::History(h) = e.answer(Request::Fine { from: moment() - 60.0, to: moment() }) else { panic!() };
        assert!(h.points.len() >= 4 && h.points.iter().any(|p| p.write > real * 0.4) && h.points.windows(2).all(|w| w[1].ts > w[0].ts), "{:?}", h.points);
        // A slow disk may stand still for just this look; the history above has the writing in any case.
        assert!(me.write == 0.0 || s.host.disks.iter().any(|d| d.write > real * 0.05), "{real} {:?}", s.host.disks);
        let Reply::History(h) = e.answer(Request::History { secs: 3600, app: Some(key) }) else { panic!() };
        assert!(h.points.last().unwrap().cpu > 0.0);
        drop(e);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
