//! Looks at the computer twice a second, at its processes once, turns counters into rates, and hands them to the history.
use crate::{geo, model::*, moment, now, ovpn, store::*, vpn, win::{lan, net, perf, process, sensors, trace, wall::{self, Wall}}, Res};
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
struct Shared { live: Mutex<Live>, store: Mutex<Store>, gate: Mutex<Gate>, vpn: Mutex<Vpn>, ovpn: Mutex<HashMap<String, ovpn::Ovpn>>, /** The process with the relay, when it last told, and what it moved. */ relay: Mutex<Option<(u32, Instant, Vec<Carried>)>>, looking: AtomicBool, dir: PathBuf, stop: AtomicBool, asked: AtomicI64 }
pub struct Engine { shared: Arc<Shared>, thread: Mutex<Option<JoinHandle<()>>> }

impl Gate {
    fn open(store: &Store) -> Gate {
        let wall = Wall::open().map_err(|e| match e { wall::Refused::NeedsAdmin => "Windows only lets an administrator block apps.".into(), wall::Refused::Other(e) => e });
        let mut g = Gate { wall, errors: HashMap::new(), said: HashMap::new() };
        for a in store.blocked().unwrap_or_default() { g.block(&a.app, &a.path); }
        if store.setting("pause").ok().flatten().as_deref() == Some("true") { if let Ok(w) = &mut g.wall { let _ = w.block_all(true); } }
        g
    }
    fn block(&mut self, app: &str, path: &str) {
        let Ok(w) = &mut self.wall else { return };
        self.errors.remove(app);
        if let Err(e) = w.block(app, path) { self.errors.insert(app.into(), match e { wall::Refused::NeedsAdmin => "Windows refused.".into(), wall::Refused::Other(e) => e }); }
    }
}
fn say(e: wall::Refused) -> String { match e { wall::Refused::NeedsAdmin => "Windows only lets an administrator do this.".into(), wall::Refused::Other(e) => e } }

impl Engine {
    /// `dir` is where the history is kept.
    pub fn start(dir: &Path) -> Res<Engine> {
        std::fs::create_dir_all(dir)?;
        let store = Store::open(&dir.join("whoisthere.db"))?;
        let shared = Arc::new(Shared { live: Mutex::default(), gate: Mutex::new(Gate::open(&store)), store: Mutex::new(store), vpn: Mutex::default(), ovpn: Mutex::default(), relay: Mutex::default(), looking: AtomicBool::new(false), dir: dir.into(), stop: AtomicBool::new(false), asked: AtomicI64::new(now()) });
        let s = Arc::downgrade(&shared);
        std::thread::Builder::new().name("devices".into()).spawn(move || watch_devices(s))?;
        let s = shared.clone();
        let thread = std::thread::Builder::new().name("measure".into()).spawn(move || { let (known, born) = { let db = lock(&s.store); (db.known().unwrap_or_default(), db.born().unwrap_or(0)) }; Watch::new(known, born + LEARN_SECS).run(&s) })?;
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
                for t in &mut l { t.country = t.ip.parse().map_or("", geo::country).into(); }
                Reply::Talks(l)
            }
            Request::About { app } => done(store().about(&app).map(Reply::About)),
            Request::Events { limit } => done(store().events(limit).map(Reply::Events)),
            Request::Waves { secs, lines, app } => if secs <= LIVE_SECS { Reply::Waves(self.recent_waves(secs.max(WAVE), lines, app.as_deref())) } else { done(store().waves(now(), secs.min(366 * 86400), lines, app.as_deref()).map(Reply::Waves)) },
            Request::Wall => done(self.wall().map(Reply::Wall)),
            Request::Block { app, on } => done(self.block(&app, on).map(|_| Reply::Done)),
            Request::Pause { on } => done((|| { lock(&self.shared.gate).wall.as_mut().map_err(|e| e.clone())?.block_all(on).map_err(say)?; store().set("pause", if on { "true" } else { "false" }) })().map(|_| Reply::Done)),
            Request::AskFirst { on } => done((|| { if on { lock(&self.shared.gate).wall.as_ref().map_err(|e| e.clone())?; } store().set("ask", if on { "true" } else { "false" }) })().map(|_| Reply::Done)),
            Request::Devices => done(self.devices().map(Reply::Devices)),
            Request::FindDevices => {
                if !self.shared.looking.swap(true, Relaxed) { let s = Arc::downgrade(&self.shared); std::thread::spawn(move || { lan::ask_all(); note_devices(&s, &mut HashMap::new()); if let Some(s) = s.upgrade() { s.looking.store(false, Relaxed); } }); }
                Reply::Done
            }
            Request::Vpn => done(self.vpn().map(Reply::Vpn)),
            Request::VpnProfile { id, name, text } => done(self.vpn_profile(&id, &name, &text).map(|_| Reply::Done)),
            Request::VpnApps { id, only, apps } => done(self.vpn_apps(&id, only, &apps).map(|_| Reply::Done)),
            Request::VpnRun { id, on } => done(self.vpn_run(&id, on).map(|_| Reply::Done)),
            Request::Ovpn => Reply::Ovpn(lock(&self.shared.ovpn).values_mut().map(|o| o.state()).collect()),
            Request::OvpnRun { id, text, user, password } => done((|| {
                if id.is_empty() || id.len() > 12 || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("This profile has no usable number.".into()); }
                let mut all = lock(&self.shared.ovpn);
                all.remove(&id);
                if !text.is_empty() { all.insert(id.clone(), ovpn::Ovpn::start(&self.shared.dir, &id, &text, &user, &password)?); }
                Ok(Reply::Done)
            })()),
            Request::Carried { by, list } => { let mut r = lock(&self.shared.relay); let mut all = r.take().filter(|r| r.0 == by).map(|r| r.2).unwrap_or_default(); all.extend(list); all.truncate(10_000); *r = Some((by, Instant::now(), all)); Reply::Done }
            Request::Setting { key } if key.starts_with(OWN) => Reply::Error("this setting is not for you".into()),
            Request::Set { key, .. } if key.starts_with(OWN) || ["pause", "ask", "born"].contains(&key.as_str()) => Reply::Error("this setting is not for you".into()),
            Request::Setting { key } => done(store().setting(&key).map(Reply::Setting)),
            Request::Set { key, value } => done(store().set(&key, &value).map(|_| Reply::Done)),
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
        Ok(WallState { ready: g.wall.is_ok(), why: g.wall.as_ref().err().cloned().unwrap_or_default(), ask, paused, apps })
    }
    fn block(&self, app: &str, on: bool) -> Res<()> {
        let path = lock(&self.shared.store).about(app).map_err(|_| "This app is not known yet. Try again in a moment.")?.path;
        if app.starts_with("svc:") || path.is_empty() { return Err("This is a part of Windows and shares its program with others, so it can not be blocked alone.".into()); }
        let mut g = lock(&self.shared.gate);
        if on { g.wall.as_mut().map_err(|e| e.clone())?.block(app, &path).map_err(say)?; } else if let Ok(w) = &mut g.wall { w.free(app); }
        g.errors.remove(app);
        drop(g);
        lock(&self.shared.store).block(app, on)
    }

    fn devices(&self) -> Res<Devices> {
        let (mut all, born) = { let s = lock(&self.shared.store); (s.devices()?, s.born()?) };
        let router = lan::router().map(|r| r.to_string());
        for d in &mut all { d.router = Some(&d.ip) == router.as_ref() && d.last > now() - 86400; d.new = d.first > born + LEARN_SECS && d.first > now() - 86400; }
        Ok(Devices { looking: self.shared.looking.load(Relaxed), me: lan::ours().iter().map(|o| o.0.to_string()).collect(), all })
    }

    /// The profiles, by number and name. The very first version had one without a number.
    fn wires(s: &Store) -> Res<Vec<(String, String)>> {
        Ok(match s.setting("vpn.list")? { Some(l) => serde_json::from_str(&l)?, None => if s.setting("vpn.server")?.is_some() { vec![(String::new(), "WireGuard".into())] } else { vec![] } })
    }
    fn vpn(&self) -> Res<VpnState> {
        let mut v = lock(&self.shared.vpn);
        if let Some(why) = v.tunnel.as_mut().and_then(|t| t.1.ended()) { v.tunnel = None; v.error = why; }
        let s = lock(&self.shared.store);
        let all = Self::wires(&s)?.into_iter().map(|(id, name)| Ok(Wire { server: s.setting(&key(&id, "server"))?.unwrap_or_default(), only: s.setting(&key(&id, "only"))?.as_deref() != Some("false"), apps: s.secret(&key(&id, "apps")).ok().flatten().and_then(|v| serde_json::from_slice(&v).ok()).unwrap_or_default(), on: v.tunnel.as_ref().is_some_and(|t| t.0 == id), id, name })).collect::<Res<_>>()?;
        Ok(VpnState { program: vpn::program().is_some(), all, error: v.error.clone() })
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
            match all.iter_mut().find(|w| w.0 == id) { Some(w) => w.1 = name, None => all.push((id.into(), name)) }
        }
        s.set("vpn.list", &serde_json::to_string(&all)?)
    }
    /// A running tunnel starts again with the new choice.
    fn vpn_apps(&self, id: &str, only: bool, apps: &[String]) -> Res<()> {
        { let s = lock(&self.shared.store); if !Self::wires(&s)?.iter().any(|w| w.0 == id) { return Err("This profile is gone.".into()); } s.set(&key(id, "only"), if only { "true" } else { "false" })?; s.keep_secret(&key(id, "apps"), Some(&serde_json::to_vec(apps)?))?; }
        let on = lock(&self.shared.vpn).tunnel.as_ref().is_some_and(|t| t.0 == id);
        if on { self.vpn_run(id, false)?; self.vpn_run(id, true)?; }
        Ok(())
    }
    /// One tunnel at a time: WireSock can not hold two.
    fn vpn_run(&self, id: &str, on: bool) -> Res<()> {
        let mut v = lock(&self.shared.vpn);
        if !on && v.tunnel.as_ref().is_some_and(|t| t.0 != id) { return Ok(()); }
        *v = Vpn::default();
        if !on { return Ok(()); }
        let config = {
            let s = lock(&self.shared.store);
            let profile = String::from_utf8(s.secret(&secret(id))?.ok_or("Add a WireGuard file first.")?)?;
            let keys: Vec<String> = s.secret(&key(id, "apps"))?.map_or(Ok(vec![]), |v| serde_json::from_slice(&v))?;
            // Only programs this collector has seen itself, by the path it knows.
            let paths: Vec<String> = keys.iter().filter_map(|k| s.about(k).ok()).map(|a| a.path).filter(|p| !p.is_empty()).collect();
            vpn::with_apps(&profile, s.setting(&key(id, "only"))?.as_deref() != Some("false"), &paths)?
        };
        v.tunnel = Some((id.into(), vpn::Tunnel::start(&self.shared.dir, &config)?));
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
fn note_devices(s: &Weak<Shared>, asked: &mut HashMap<String, Instant>) -> Option<()> {
    for n in lan::neighbours() {
        let new = asked.get(&n.mac).is_none_or(|t| t.elapsed().as_secs() > 3600);
        let name = if new { asked.insert(n.mac.clone(), Instant::now()); lan::name(n.ip) } else { String::new() };
        let s = s.upgrade().filter(|s| !s.stop.load(Relaxed))?;
        let r = lock(&s.store).device(&n.mac, &n.ip.to_string(), &name, now());
        if let Err(e) = r { eprintln!("The device was not written: {e}"); }
    }
    Some(())
}
fn watch_devices(s: Weak<Shared>) {
    let (mut asked, mut next) = (HashMap::new(), Instant::now());
    while s.upgrade().is_some_and(|s| !s.stop.load(Relaxed)) {
        if Instant::now() >= next { note_devices(&s, &mut asked); next = Instant::now() + Duration::from_secs(30); }
        std::thread::sleep(Duration::from_millis(250));
    }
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
    /// The process with the relay, and what it moved since the last look.
    relay: Option<(u32, Vec<Carried>)>,
    _listener: Option<trace::Listener>,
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
    /// A new file knows no app yet. What is there in the first minutes is not news.
    quiet_until: i64,
    news: Vec<(EventKind, AppId, String)>,
    who: HashMap<String, AppId>,
    wrote_lines: i64,
    cleaned: i64,
}

impl Watch {
    fn new(known: HashMap<String, Known>, quiet_until: i64) -> Watch {
        let (listener, traffic) = match trace::Listener::start() { Ok(l) => (Some(l), Traffic::On), Err(trace::Refused::NeedsAdmin) => (None, Traffic::NeedsAdmin), Err(trace::Refused::Other(e)) => (None, Traffic::Failed(e)) };
        Watch {
            counters: perf::Counters::new(), pulse: perf::Pulse::new(), beats: vec![], each: vec![], names: HashMap::new(), sensors: sensors::Sensors::start(), relay: None, _listener: listener, traffic, before: HashMap::new(), at: Instant::now(), whose: HashMap::new(), last_whose: HashMap::new(), 
            services: process::services(), asked_services: Instant::now(), volumes: vec![], asked_volumes: None, talks: HashMap::new(), seen: HashSet::new(), windows: [(FINE, Window::default()), (COARSE, Window::default())],
            lines: Lines::new(), fresh: Lines::new(), quiet_until, known, news: vec![], who: HashMap::new(), wrote_lines: now(), cleaned: 0,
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
                self.relay = { let mut r = lock(&s.relay); if r.as_ref().is_some_and(|r| r.1.elapsed().as_secs() > 5) { *r = None; } r.as_mut().map(|r| (r.0, std::mem::take(&mut r.2))) };
                if let Some((snap, secs)) = self.look() {
                    self.stopped(s);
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
                if now() - s.asked.load(Relaxed) > IDLE_AFTER { next += Duration::from_secs(IDLE_TICK as u64 - 1); }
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
            AppId { key: p.name.to_lowercase(), title: match p.name.as_str() { "System" => "Windows kernel".into(), "Registry" => "Windows registry".into(), n => inside.and_then(|l| l.first()).map_or(n.into(), |s| s.1.clone()) }, ..Default::default() }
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
        let mut flows = trace::take();
        // What the relay sends is not its own: it belongs to the apps it did it for.
        let (relay, carried) = self.relay.take().map_or((None, vec![]), |r| (Some(r.0), r.1));
        if let Some(pid) = relay { flows.retain(|f, _| f.pid != pid); }
        let new_host = raw.iter().any(|p| p.name.eq_ignore_ascii_case("svchost.exe") && !self.services.contains_key(&p.pid));
        if self.asked_services.elapsed().as_secs() > if new_host { 5 } else { 60 } { self.services = process::services(); self.asked_services = Instant::now(); }

        let whole = perf::processors() as f64 * secs * 1e7;
        let mut bytes: HashMap<u32, (u64, u64)> = HashMap::new();
        for (f, v) in &flows { let b = bytes.entry(f.pid).or_default(); b.0 += v.0; b.1 += v.1; }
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
            let who = self.last_whose.get(&f.pid).cloned().unwrap_or_else(ended);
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
                if let Some(a) = self.last_whose.get(&c.pid).cloned().filter(|_| !ip_is_near(&ip)) { self.on_network(&a); }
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
        if let Some(t) = p.board { heat.push(Heat { name: "Mainboard".into(), heat: t }); }
        let host = Host { cpu: busy, cores: p.cores, ram_used, ram_total, commit_used, commit_limit, gpu: p.gpu, gpu_ram: p.gpu_ram, read: host.read, write: host.write, rx: host.rx, tx: host.tx, up_secs: perf::up_secs(), cards, heat, disks };
        Some((Snapshot { ts: now(), traffic: self.traffic.clone(), host, volumes: self.volumes.clone(), procs, conns }, secs))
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
        let who = |pid: u32| self.last_whose.get(&pid).cloned().unwrap_or_else(ended);
        let show = |(ip, port): (IpAddr, u16)| std::net::SocketAddr::new(ip, port).to_string();
        let mut out: Vec<Conn> = sockets.iter().filter(|s| s.pid != 0).map(|s| {
            let a = who(s.pid);
            let t = s.remote.and_then(|(ip, port)| self.talks.get(&trace::Flow { pid: s.pid, udp: s.udp, ip, port }));
            Conn { pid: s.pid, app: a.key, title: a.title, udp: s.udp, local: show(s.local), remote: s.remote.map_or(String::new(), |r| r.0.to_string()), remote_port: s.remote.map_or(0, |r| r.1), host: s.remote.and_then(|r| trace::name_of(&r.0)), country: s.remote.map_or("", |r| geo::country(r.0)).into(), state: s.state.into(), rx: t.map_or(0, |t| t.rx), tx: t.map_or(0, |t| t.tx) }
        }).collect();
        for (f, t) in self.talks.iter().filter(|(f, t)| f.udp && t.last.elapsed() < UDP_OPEN && !f.ip.is_unspecified()) {
            let a = who(f.pid);
            out.push(Conn { pid: f.pid, app: a.key, title: a.title, udp: true, local: String::new(), remote: f.ip.to_string(), remote_port: f.port, host: trace::name_of(&f.ip), country: geo::country(f.ip).into(), state: "Active".into(), rx: t.rx, tx: t.tx });
        }
        out
    }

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
            if let Err(e) = lock(&s.store).tried(&key, now(), n, &remote) { eprintln!("The attempt was not written: {e}"); }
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
                if let Err(e) = r { eprintln!("The event was not written: {e}"); }
            }
        }
        if self.windows.iter().any(|(step, w)| w.secs > 0.0 && w.start != s.ts / step * step) || s.ts - self.wrote_lines >= 60 { self.write_down(store, false); }
        let h = &s.host;
        let host = Sum { cpu: h.cpu * secs, ram: h.ram_used as f64 * secs, gpu: h.gpu.unwrap_or(0.0) * secs, read: h.read * secs, write: h.write * secs, rx: h.rx * secs, tx: h.tx * secs };
        let idle = process::idle_secs() >= 300;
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
        let told = |r: Res<()>| if let Err(e) = r { eprintln!("The history was not written: {e}"); };
        for (step, w) in &mut self.windows {
            if w.secs > 0.0 && (all || w.start != t / *step * *step) { told(s.write_use(*step, &std::mem::take(w), &self.who)); }
        }
        if !self.lines.is_empty() { told(s.write_talk(t, &std::mem::take(&mut self.lines), &self.who)); }
        told(s.write_each(&std::mem::take(&mut self.each)));
        self.wrote_lines = t;
        if t - self.cleaned > 3600 { told(s.forget_old(t)); self.cleaned = t; }
    }
}

/// Windows itself and this program are never held back: without them the computer has no names, updates or clock.
fn may_hold(a: &AppId) -> bool {
    let path = a.path.to_lowercase();
    let own = std::env::current_exe().is_ok_and(|p| p.to_string_lossy().to_lowercase() == path);
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase() + "\\";
    !path.is_empty() && !own && !a.key.starts_with("svc:") && !path.starts_with(&windows)
}
/// Blocks new apps, if that is wanted. Their first packets are out by then: they are only noticed because of them.
fn hold(s: &Shared, new: &[AppId]) {
    if lock(&s.store).setting("ask").ok().flatten().as_deref() != Some("true") { return; }
    for a in new {
        { let mut g = lock(&s.gate); if g.wall.is_err() { return; } g.block(&a.key, &a.path); }
        if let Err(e) = lock(&s.store).block(&a.key, true) { eprintln!("The block was not written: {e}"); }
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
        let t = Instant::now();
        for _ in 0..5 { w.look(); }
        println!("one look: {:?}", t.elapsed() / 5);
        assert!(t.elapsed() < Duration::from_secs(2));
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
    /// Works a processor and a disk, and looks for it in the answer.
    #[test]
    fn sees_work() {
        let dir = std::env::temp_dir().join(format!("whoisthere-test-{}", std::process::id()));
        let e = Engine::start(&dir).unwrap();
        let until = Instant::now() + Duration::from_secs(4);
        let block = vec![7u8; 1 << 20];
        std::thread::spawn(move || while Instant::now() < until + Duration::from_secs(1) { std::hint::spin_loop() }); // one core, all the time
        while Instant::now() < until { std::fs::write(dir.join("work"), &block).unwrap(); }
        let Reply::Now(s) = e.answer(Request::Now) else { panic!() };
        let me = s.procs.iter().find(|p| p.pid == std::process::id()).unwrap();
        let one_core = 100.0 / perf::processors() as f64;
        assert!(me.cpu > one_core * 0.7 && me.cpu < one_core * 3.0 && me.write > 1e6, "{me:?}");
        assert!(s.host.cpu >= me.cpu * 0.5 && s.host.cpu <= 100.0 && s.host.ram_used > 0 && !s.conns.is_empty());
        let sum: f64 = s.procs.iter().map(|p| p.cpu).sum();
        assert!((sum - s.host.cpu).abs() < 10.0, "processes {sum}, computer {}", s.host.cpu);
        let key = me.app.clone();
        e.stop();
        let Reply::Apps(all) = e.answer(Request::Apps { from: now() - 3600, to: now() }) else { panic!() };
        assert!(all.iter().find(|a| a.app == key).unwrap().write > 1e6);
        let Reply::History(h) = e.answer(Request::Fine { from: moment() - 60.0, to: moment() }) else { panic!() };
        assert!(h.points.len() >= 6 && h.points.iter().any(|p| p.write > 1e6) && h.points.windows(2).all(|w| w[1].ts > w[0].ts), "{:?}", h.points);
        assert!(s.host.disks.iter().any(|d| d.write > 1e5), "{:?}", s.host.disks);
        let Reply::History(h) = e.answer(Request::History { secs: 3600, app: Some(key) }) else { panic!() };
        assert!(h.points.last().unwrap().cpu > 0.0);
        drop(e);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
