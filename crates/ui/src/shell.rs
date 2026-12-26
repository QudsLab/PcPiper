//! The frame around the pages: the bar of the window, the navigation, the look, what is open, and what is asked for.
use crate::{apps, chart::Kind, detail, disk, kit::*, log, look::{self, PAIRS, RAMPS, THEMES}, map, scene::*, system, text::*, vpn, wall, BigWindow};
use serde_json::{json, Value};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{collections::{HashMap, HashSet, VecDeque}, time::Duration};
use whoisthere_model::*;

/// Id, name, what it is for. The number of a page is its place here.
pub const ALL: [(&str, &str, &str); 8] = [("traffic", "Traffic", "Who sends and receives, and when"), ("map", "Map", "Where your apps connect to"), ("apps", "Apps", "What each app uses"), ("log", "Log", "Every connection, written down"), ("system", "System", "Processor, memory, cards, drives"), ("firewall", "Firewall", "Block apps, and see your own network"), ("vpn", "VPN", "Tor, proxies, WireGuard and OpenVPN"), ("disk", "Disk space", "What fills your drives")];
const TRAFFIC: usize = 0; pub const MAP: usize = 1; pub const LOG: usize = 3; pub const DISK: usize = 7;
pub const RANGES: [(i64, &str); 5] = [(300, "5 min"), (10800, "3 hours"), (86400, "24 hours"), (604800, "Week"), (2592000, "Month")];
pub fn ranges() -> [&'static str; 5] { RANGES.map(|r| r.1) }
/// How often something of this length is asked for again.
pub fn often(secs: i64) -> f64 { if secs <= 600 { 1.0 } else if secs <= 10800 { 10.0 } else { 30.0 } }

/// Work for the system under us. It is done elsewhere and the answer comes back with the same words.
#[derive(Clone, Debug)]
pub enum Job { Ask(Request), Ways(Value), Disk(Value), End(u32, i64), Closer(u32, i64), Count, Icon(String), Here, /** Lets the person choose a file with one of these endings. */ File(Vec<&'static str>), Copy(String) }
pub enum Answer { Reply(Reply), Json(Value), Icon(Option<SharedPixelBuffer<Rgba8Pixel>>), Bad(String) }
#[derive(Clone, Debug, PartialEq)]
pub struct Tag { pub to: &'static str, pub what: String }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Win { Drag, Small, Minimize, Maximize, Close, Full(bool), /** The look is another one. */ Look }

#[derive(Clone, Debug, PartialEq)]
pub struct Look { pub dark: String, pub light: String, pub is_dark: bool, pub pair: String, /** "height" or nothing: what the colours of a line follow. */ pub line: String, pub small: Kind, pub graph: Kind }
impl Look {
    pub fn read(v: &Value) -> Look {
        let s = |k: &str, or: &str| v[k].as_str().filter(|s| !s.is_empty()).unwrap_or(or).to_string();
        Look { dark: s("dark", "ash"), light: s("light", "paper"), is_dark: v["isDark"].as_bool().unwrap_or(true), pair: s("pair", "liquid"), line: s("line", ""), small: Kind::of(&s("small", "bars")), graph: Kind::of(&s("graph", "line")) }
    }
    pub fn theme(&self) -> &str { if self.is_dark { &self.dark } else { &self.light } }
    fn json(&self) -> Value { json!({ "dark": self.dark, "light": self.light, "isDark": self.is_dark, "pair": self.pair, "line": self.line, "small": kind_name(self.small), "graph": kind_name(self.graph) }) }
}
fn kind_name(k: Kind) -> &'static str { match k { Kind::Bars => "bars", Kind::Dots => "dots", Kind::Line => "line" } }
const KINDS: [Kind; 3] = [Kind::Line, Kind::Bars, Kind::Dots];

/// The last minute of each app, process and part; the collector keeps this only for whole apps.
#[derive(Default)]
pub struct Past { pub cores: VecDeque<Vec<f64>>, pub apps: HashMap<String, VecDeque<[f64; 6]>>, pub procs: HashMap<(u32, i64), VecDeque<[f64; 5]>>, pub heat: HashMap<String, VecDeque<[f64; 2]>> }
/// The processes of an app, added up.
#[derive(Clone, Debug, Default)]
pub struct Sum { pub app: String, pub title: String, pub path: String, pub n: usize, pub v: [f64; 6], pub rx: f64, pub tx: f64 }
pub fn together(s: &Snapshot) -> Vec<Sum> {
    let (mut all, mut at) = (Vec::<Sum>::new(), HashMap::new());
    for p in &s.procs {
        let i = *at.entry(&p.app).or_insert_with(|| { all.push(Sum { app: p.app.clone(), title: p.title.clone(), path: p.path.clone(), ..Default::default() }); all.len() - 1 });
        let a = &mut all[i]; a.n += 1; a.rx += p.rx; a.tx += p.tx;
        for (o, v) in a.v.iter_mut().zip([p.cpu, p.ram as f64, p.gpu, p.gpu_ram as f64, p.read + p.write, p.rx + p.tx]) { *o += v; }
    }
    all
}
fn add<K: std::hash::Hash + Eq, T>(m: &mut HashMap<K, VecDeque<T>>, k: K, v: T) { let l = m.entry(k).or_default(); l.push_back(v); if l.len() > 60 { l.pop_front(); } }
impl Past {
    fn remember(&mut self, s: &Snapshot) {
        let sums = together(s); let here: HashSet<&str> = sums.iter().map(|a| a.app.as_str()).collect(); self.apps.retain(|k, _| here.contains(k.as_str()));
        for a in &sums { add(&mut self.apps, a.app.clone(), a.v); }
        for c in &s.host.cards { if let Some(h) = c.heat { add(&mut self.heat, c.name.clone(), [h, 0.0]); } if let Some(w) = c.watts { add(&mut self.heat, format!("{} W", c.name), [w, 0.0]); } }
        for h in &s.host.heat { add(&mut self.heat, h.name.clone(), [h.heat, 0.0]); }
        for d in &s.host.disks { add(&mut self.heat, format!("disk{}", d.number), [d.read, d.write]); }
        self.cores.push_back(s.host.cores.clone()); if self.cores.len() > 60 { self.cores.pop_front(); }
        let now: HashSet<_> = s.procs.iter().map(|p| (p.pid, p.created)).collect(); self.procs.retain(|k, _| now.contains(k));
        for p in &s.procs { add(&mut self.procs, (p.pid, p.created), [p.cpu, p.ram as f64, p.rx, p.tx, p.read + p.write]); }
    }
}

enum Bubble { Say, App(String), Stranger(String) }
struct Toast { text: String, small: String, path: String, until: f64, kind: Bubble }
/// What every page may use and change.
pub struct Cx {
    pub shot: Option<Snapshot>, pub past: Past, pub look: Look, pub here: (String, String, String), pub now: f64,
    pub jobs: Vec<(Tag, Job)>, pub wins: Vec<Win>, pub open: Option<String>, pub go: Option<usize>, pub paused: bool, pub known: Vec<Known>,
    flight: HashSet<String>, asked: HashMap<String, f64>, icons: HashMap<String, Option<Image>>, toasts: Vec<Toast>,
}
#[derive(serde::Deserialize, Clone, Debug)]
pub struct Known { pub app: String, pub title: String, pub path: String, pub kind: String }
impl Cx {
    pub fn counted(&self) -> bool { self.shot.as_ref().is_some_and(|s| s.traffic == Traffic::On) }
    pub fn say(&mut self, text: impl Into<String>) { let text = text.into(); self.toasts.retain(|t| t.text != text); self.toasts.push(Toast { text, small: String::new(), path: String::new(), until: self.now + 7.0, kind: Bubble::Say }); }
    pub fn job(&mut self, to: &'static str, what: impl Into<String>, job: Job) { let what = what.into(); self.flight.insert(format!("{to} {what}")); self.jobs.push((Tag { to, what }, job)); }
    pub fn ask(&mut self, to: &'static str, what: impl Into<String>, q: Request) { self.job(to, what, Job::Ask(q)); }
    /// Asks now and again every so often, never twice at the same time.
    pub fn every(&mut self, to: &'static str, what: &str, secs: f64, job: impl FnOnce() -> Job) {
        let key = format!("{to} {what}");
        if self.flight.contains(&key) || self.asked.get(&key).is_some_and(|t| self.now - t < secs) { return; }
        self.asked.insert(key, self.now); self.job(to, what, job());
    }
    /// The next time it is asked at once.
    pub fn stale(&mut self, to: &str, what: &str) { self.asked.remove(&format!("{to} {what}")); }
    pub fn save(&mut self, key: &str, v: &Value) { self.ask("", key, Request::Set { key: key.into(), value: v.to_string() }); }
    pub fn count(&mut self) { self.say("Waiting for Windows…"); self.job("shell", "count", Job::Count); }
    /// The picture of a program. Those without one get a plain sign: a window, or the parts of Windows.
    pub fn icon(&mut self, ui: &mut Ui, path: &str, x: f32, mid: f32, size: f32) {
        let t = ui.t; let y = (mid - size / 2.0).round();
        if !path.is_empty() && !self.icons.contains_key(path) { self.icons.insert(path.into(), None); self.job("icon", path, Job::Icon(path.into())); }
        if let Some(Some(i)) = self.icons.get(path) { let p = ui.kept(id("icon", path), 1, |_| i.clone()); ui.picture(r(x, y, size, size), p, false, 0); return; }
        ui.rect(r(x, y, size, size), t.raise, 0, (size * 0.24).round()); let s = (size * 0.62).round();
        ui.sign(if path.is_empty() || path.to_lowercase().get(1..11) == Some(":\\windows\\") { "windows" } else { "program" }, x + (size - s) / 2.0, y + (size - s) / 2.0, s, t.ink);
    }
    pub fn path_of(&self, app: &str) -> String { self.shot.as_ref().and_then(|s| s.procs.iter().find(|p| p.app == app)).map(|p| p.path.clone()).unwrap_or_default() }
}

#[derive(PartialEq, Clone, Copy)]
enum Over { No, Look, More, Find }
pub struct Shell {
    pub cx: Cx, ui: Ui, page: usize, over: Over, side: usize, at: f32, order: Vec<usize>, pinned: Vec<usize>, mini: Vec<String>, mini_graph: Value, find_at: usize, held_row: Option<usize>,
    events: Vec<Event>, seen: Option<i64>, wall: WallState, started: bool, full: bool,
    apps: apps::Apps, log: log::Log, system: system::System, map: map::Map, firewall: wall::Wall, vpn: vpn::Vpn, disk: disk::Disk, sheet: Option<detail::Detail>, /** Asked for an app that is not open any more. */ late: HashSet<String>,
}
impl Shell {
    pub fn new(w: &BigWindow, zone: i64) -> Shell {
        set_zone(zone);
        let cx = Cx { shot: None, past: Past::default(), look: Look::read(&Value::Null), here: Default::default(), now: 0.0, jobs: vec![], wins: vec![], open: None, go: None, paused: false, known: vec![], flight: HashSet::new(), asked: HashMap::new(), icons: HashMap::new(), toasts: vec![] };
        Shell { cx, ui: Ui::new(w), page: 0, over: Over::No, side: 0, at: 0.5, order: (0..8).collect(), pinned: (0..8).collect(), mini: ["speed", "line", "cpu", "ram", "gpu", "vram", "heat", "disks"].map(String::from).into(), mini_graph: json!({ "kind": "bars", "pair": "", "span": 60, "tall": 30 }), find_at: 0, held_row: None,
            events: vec![], seen: None, wall: WallState::default(), started: false, full: false, apps: Default::default(), log: Default::default(), system: Default::default(), map: Default::default(), firewall: Default::default(), vpn: Default::default(), disk: crate::disk::Disk::new(), sheet: None, late: HashSet::new() }
    }
    pub fn start(&mut self) { for k in ["look", "nav5", "bar", "mini", "minigraph", "seen", "mapView", "mapPaint"] { self.cx.ask("shell", k, Request::Setting { key: k.into() }); } self.cx.job("shell", "here", Job::Here); self.cx.job("shell", "known", Job::Disk(json!("Programs"))); }
    pub fn page(&self) -> usize { self.page }
    pub fn look(&self) -> &Look { &self.cx.look }
    pub fn set_look(&mut self, l: Look) { self.cx.look = l; self.ui.forget(); }
    pub fn snapshot(&mut self, s: Snapshot) { if self.cx.shot.as_ref().is_none_or(|o| o.ts != s.ts) { self.cx.past.remember(&s); } self.cx.shot = Some(s); }
    /// The window is closed while the small one stays: what a drive holds takes much memory, so it goes. It comes back from its file.
    pub fn closed(&mut self) { if self.page == DISK { self.disk.leave(&mut self.cx); } }
    pub fn turn(&mut self, page: usize) { if page != self.page { if self.page == DISK { self.disk.leave(&mut self.cx); } self.page = page; } self.sheet = None; self.over = Over::No; }
    /// From the graph to the line in the log that tells more.
    pub fn show_event(&mut self, event: i64) { self.turn(LOG); self.log.show(event); self.cx.stale("log", "events"); }
    pub fn jobs(&mut self) -> Vec<(Tag, Job)> { std::mem::take(&mut self.cx.jobs) }
    pub fn wins(&mut self) -> Vec<Win> { std::mem::take(&mut self.cx.wins) }

    // ---------- pointer and keys
    pub fn point(&mut self, what: i32, x: f32, y: f32) -> bool { self.ui.point(what, x, y) }
    pub fn wheel(&mut self, x: f32, y: f32, by: f32) -> bool { if self.ui.wheel(x, y, by) { return true; } if self.page == MAP && self.sheet.is_none() && self.over == Over::No { self.map.zoom(if by > 0.0 { 1.25 } else { 0.8 }, x, y); return true; } false }
    pub fn act(&mut self, key: i32) { self.ui.act(key); }
    pub fn edited(&mut self, i: i32, text: &str) { self.ui.edited(i, text); self.find_at = 0; }
    pub fn entered(&mut self) { self.ui.enter(); }
    pub fn key(&mut self, k: &str, ctrl: bool, shift: bool) -> bool {
        if ctrl { match k { "k" => { self.over = if self.over == Over::Find { Over::No } else { let f = id("finder", 0); self.ui.put(f, ""); self.ui.want(f); Over::Find }; return true; } k => { if let Some(p) = k.parse::<usize>().ok().filter(|n| *n > 0).and_then(|n| self.bar().get(n - 1).copied()) { self.turn(p); return true; } return false; } } }
        self.ui.key(k, shift)
    }
    fn bar(&self) -> Vec<usize> { self.order.iter().copied().filter(|p| self.pinned.contains(p) || *p == self.page).collect() }

    // ---------- answers
    pub fn answer(&mut self, tag: Tag, a: Answer) {
        let key = format!("{} {}", tag.to, tag.what); self.cx.flight.remove(&key); if self.late.remove(&key) { self.cx.asked.remove(&key); return; }
        let (cx, what) = (&mut self.cx, tag.what.as_str());
        if let Answer::Reply(Reply::Error(e)) = &a { return cx.say(e.clone()); }
        match tag.to {
            "icon" => { if let Answer::Icon(Some(b)) = a { cx.icons.insert(tag.what, Some(Image::from_rgba8(b))); } }
            "apps" => self.apps.got(what, a), "log" => self.log.got(what, a), "system" => self.system.got(cx, what, a), "map" => self.map.got(what, a), "wall" => self.firewall.got(cx, what, a),
            "vpn" => self.vpn.got(cx, &mut self.ui, what, a), "disk" => self.disk.got(cx, &mut self.ui, what, a), "sheet" => if let Some(s) = &mut self.sheet { s.got(cx, what, a) },
            "shell" => match (what, a) {
                ("count", Answer::Bad(e)) => cx.say(e), ("count", _) => cx.say("Traffic is now counted for each app."),
                ("allow", Answer::Bad(e)) | ("open", Answer::Bad(e)) => cx.say(e), ("open", _) => { cx.paused = false; cx.say("The network is open again."); }
                ("here", Answer::Json(v)) => cx.here = ["computer", "country", "data"].map(|k| v[k].as_str().unwrap_or("").to_string()).into(),
                ("known", Answer::Json(v)) => cx.known = serde_json::from_value(v).unwrap_or_default(),
                ("events", Answer::Reply(Reply::Events(l))) => self.news(l),
                ("wall", Answer::Reply(Reply::Wall(w))) => { cx.paused = w.paused; self.wall = w; }
                (key, Answer::Reply(Reply::Setting(v))) => { let v = v.and_then(|v| serde_json::from_str::<Value>(&v).ok()).unwrap_or(Value::Null); self.setting(key, v); }
                _ => {}
            },
            _ => if let Answer::Bad(e) = a { if !what.is_empty() && tag.to.is_empty() { cx.say(e) } },
        }
    }
    fn setting(&mut self, key: &str, v: Value) {
        let page = |s: &Value| ALL.iter().position(|a| Some(a.0) == s.as_str());
        match key {
            "look" if v.is_object() => self.cx.look = Look::read(&v),
            "nav5" if v.is_object() => { self.side = ["top", "bottom", "left", "right"].iter().position(|s| Some(*s) == v["side"].as_str()).unwrap_or(0); self.at = v["at"].as_f64().unwrap_or(0.5) as f32; }
            "bar" if v.is_object() => {
                let l = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(page).collect::<Vec<_>>()).unwrap_or_default();
                self.order = l("order"); for p in 0..8 { if !self.order.contains(&p) { self.order.push(p); } } self.pinned = l("pinned");
                if let Some(p) = self.bar().first() { if !self.started { self.page = *p; } } self.started = true;
            }
            "mini" => if let Some(a) = v.as_array() { self.mini = a.iter().filter_map(|s| s.as_str().map(String::from)).collect(); },
            "minigraph" if v.is_object() => for (k, x) in v.as_object().unwrap() { self.mini_graph[k] = x.clone(); },
            "seen" => self.seen = Some(v.as_i64().unwrap_or(-1)),
            "mapView" | "mapPaint" => self.map.setting(key, v.as_str().unwrap_or("")),
            _ => {}
        }
    }
    /// New events: a number at the log, and a word about the newest.
    fn news(&mut self, l: Vec<Event>) {
        let was = self.events.first().map(|e| e.id); let first = self.events.is_empty();
        if self.seen == Some(-1) { self.seen = l.first().map(|e| e.id); }
        if !first {
            let held: HashSet<&str> = if self.wall.ready && self.wall.ask { self.wall.apps.iter().map(|a| a.app.as_str()).collect() } else { HashSet::new() };
            for e in l.iter().filter(|e| Some(e.id) > was).take(3) {
                let stranger = e.kind == EventKind::FirstNetwork && held.contains(e.app.as_str());
                let (text, small) = if stranger { (format!("{} wants to go online", e.title), "It is new and waits for you".into()) } else { (e.title.clone(), log::about(e)) };
                self.cx.toasts.push(Toast { text, small, path: e.path.clone(), until: self.cx.now + if stranger { 1e9 } else { 8.0 }, kind: if stranger { Bubble::Stranger(e.app.clone()) } else { Bubble::App(e.app.clone()) } });
            }
        }
        self.events = l;
    }

    // ---------- drawing
    /// Draws everything that is not the Traffic page. Gives back when it wants to be called again.
    pub fn frame(&mut self, w: &BigWindow, clock: f64) -> Duration {
        self.cx.now = clock;
        (self.ui.graph, self.ui.small) = (self.cx.look.graph, self.cx.look.small); let tones = Tones::of(self.cx.look.theme(), &self.cx.look.pair, &self.cx.look.line); if tones != self.ui.t { self.ui.t = tones; }
        for _ in 0..4 {
            self.ui.begin(w, clock); let areas = self.draw(w);
            if let Some(k) = self.cx.open.take() { self.sheet = Some(detail::Detail::new(&k)); self.late = self.cx.flight.iter().filter(|f| f.starts_with("sheet ")).cloned().collect(); self.cx.asked.retain(|k, _| !k.starts_with("sheet ")); }
            if let Some(p) = self.cx.go.take() { self.turn(p); }
            if !self.ui.end(w, areas) { break; }
        }
        w.set_page(self.page as i32);
        Duration::from_secs_f64(self.ui.soon.clamp(0.008, 1.0))
    }
    /// The place that is left for the page.
    fn room(&self) -> R { let (w, h) = self.ui.size; let (l, t, e, b) = match self.side { 0 => (14.0, 74.0, 14.0, 14.0), 1 => (14.0, 52.0, 14.0, 73.0), 2 => (75.0, 52.0, 14.0, 14.0), _ => (14.0, 52.0, 75.0, 14.0) }; r(l, t, w - l - e, h - t - b) }
    fn draw(&mut self, w: &BigWindow) -> Vec<R> {
        let (ww, wh) = self.ui.size; let whole = r(0.0, 0.0, ww, wh); let room = self.room();
        w.set_room_x(room.x); w.set_room_y(room.y); w.set_room_w(room.w); w.set_room_h(room.h);
        self.cx.every("shell", "events", 5.0, || Job::Ask(Request::Events { limit: 100 })); self.cx.every("shell", "wall", 5.0, || Job::Ask(Request::Wall));
        let alone = self.page == DISK && self.disk.alone(); if alone != self.full { self.full = alone; self.cx.wins.push(Win::Full(alone)); }
        let (ui, cx) = (&mut self.ui, &mut self.cx);
        let floats = self.sheet.is_some() || self.over != Over::No;
        let title = id("title", 0);
        ui.cover(id("ground", 0), whole);
        if !alone { ui.cover(title, r(0.0, 0.0, ww, if self.side == 0 { 74.0 } else { 48.0 })); }
        match self.page {
            1 => self.map.draw(ui, cx, room), 2 => self.apps.draw(ui, cx, room), 3 => self.log.draw(ui, cx, room), 4 => self.system.draw(ui, cx, room), 5 => self.firewall.draw(ui, cx, room), 6 => self.vpn.draw(ui, cx, room), 7 => self.disk.draw(ui, cx, if alone { whole.inset(10.0, 10.0) } else { room }), _ => {}
        }
        if self.page == LOG { let top = self.events.first().map(|e| e.id); if top.is_some() && self.seen != top && self.seen.is_some() { self.seen = top; cx.save("seen", &json!(top)); } }
        if alone { return vec![whole]; }
        if ui.began(title) { cx.wins.push(Win::Drag); ui.let_go(); } if ui.hit_as(title, r(0.0, 0.0, 0.0, 0.0), 0).twice { cx.wins.push(Win::Maximize); }
        if let Some(s) = &mut self.sheet {
            ui.still_fields(0); ui.layer(whole);
            let wide = 860f32.min(room.w - 40.0); let at = r(room.right() - wide, room.y, wide, room.h);
            let out = ui.cover(id("out of sheet", 0), whole).click; ui.cover(id("sheet", 0), at); ui.panel(at);
            let shut = s.draw(ui, cx, at); ui.close(); if (out || shut || ui.esc) && self.over == Over::No { self.sheet = None; }
        }
        ui.layer(whole);
        self.top(whole); let nav = self.nav();
        if self.over != Over::No { self.ui.still_fields(0); if self.ui.cover(id("out", 0), whole).click || self.ui.esc { self.over = Over::No; } }
        match self.over { Over::Look => self.look_panel(), Over::More => self.more_panel(nav), Over::Find => self.finder(), Over::No => {} }
        let mut areas = if floats || self.page != TRAFFIC || self.over != Over::No { vec![whole] } else { vec![r(0.0, 0.0, ww, if self.side == 0 { 74.0 } else { 48.0 }), nav] };
        self.bubbles(&mut areas); self.ui.close(); areas
    }
    fn top(&mut self, whole: R) {
        let t = self.ui.t; let (ui, cx) = (&mut self.ui, &mut self.cx);
        ui.sign("logo-p", 18.0, 10.0, 23.0, t.ink); ui.sign("logo-dots", 18.0, 10.0, 23.0, 0); ui.word(r(50.0, 12.0, 90.0, 20.0), "PcPiper", 13.0, t.ink);
        let mut x = whole.w;
        for (sign, say) in [("close", "Close"), ("max", "Maximize"), ("min", "Minimize"), ("small", "Small window on top of others"), (if cx.look.is_dark { "sun" } else { "moon" }, if cx.look.is_dark { "Change to light" } else { "Change to dark" }), ("look", "Look and small window")] {
            x -= 40.0; let at = r(x, 0.0, 40.0, 44.0); let shut = sign == "close";
            let hit = ui.spot(id("corner", say), at, say, 0.0, 0, if shut { 0xffc42b3a } else { t.raise }); ui.sign(sign, x + 12.0, 14.0, 16.0, if hit.over && shut { 0xffffffff } else if hit.over { t.ink } else { t.soft });
            if hit.over && !matches!(sign, "close" | "min" | "max") && self.over == Over::No { ui.tip(&[(say.into(), 0, false)]); }
            if hit.click { match sign {
                "close" => cx.wins.push(Win::Close), "max" => cx.wins.push(Win::Maximize), "min" => cx.wins.push(Win::Minimize), "small" => cx.wins.push(Win::Small),
                "look" => self.over = if self.over == Over::Look { Over::No } else { Over::Look },
                _ => { cx.look.is_dark = !cx.look.is_dark; cx.save("look", &cx.look.json()); cx.wins.push(Win::Look); }
            } }
        }
        if cx.paused { let wide = Ui::press_width("Start traffic again", "play"); if ui.press(id("unpause", 0), r(x - wide - 12.0, 7.0, wide, 32.0), "Start traffic again", "play", How::Red) { cx.ask("shell", "open", Request::Pause { on: false }); cx.stale("shell", "wall"); } }
    }
    /// Floats over the page, on any side of the window.
    fn nav(&mut self) -> R {
        let bar = self.bar(); let t = self.ui.t; let (ww, wh) = self.ui.size; let grip = id("grip", 0);
        if self.ui.holds(grip) {
            let (mx, my) = self.ui.mouse; let (fx, fy) = self.ui.from;
            if (mx - fx).hypot(my - fy) > 6.0 {
                let near = [my, wh - my, mx * 0.8, (ww - mx) * 0.8]; self.side = (0..4).min_by(|a, b| near[*a].total_cmp(&near[*b])).unwrap();
                let at = if self.side < 2 { mx / ww } else { my / wh }; self.at = if (at - 0.5).abs() < 0.06 { 0.5 } else { at.clamp(0.0, 1.0) }; self.held_row = Some(99);
            }
        } else if self.held_row == Some(99) { self.held_row = None; let v = json!({ "side": (["top", "bottom", "left", "right"][self.side]), "at": self.at }); self.cx.save("nav5", &v); }
        let ui = &mut self.ui; let up = self.side > 1;
        let fresh = self.seen.map_or(0, |s| self.events.iter().filter(|e| e.id > s).count());
        let word = |p: usize| wide(ALL[p].1, 14.0, if p == self.page { B } else { W });
        let full: f32 = bar.iter().map(|p| 50.0 + word(*p)).sum::<f32>() + 80.0; let limits = if self.side == 0 { (150.0, ww - if self.cx.paused { 430.0 } else { 250.0 }) } else { (12.0, ww - 12.0) }; let tight = full > limits.1 - limits.0;
        let width = |p: usize| if up || tight && p != self.page { 37.0 } else { (50.0 + word(p)).ceil() };
        let long: f32 = if up { bar.len() as f32 * 39.0 + 72.0 } else { bar.iter().map(|p| width(*p) + 2.0).sum::<f32>() + 70.0 };
        let at = match self.side {
            0 => { let free = limits.1 - limits.0 - long; r(if free < 0.0 { limits.0 } else { (self.at * ww - long / 2.0).clamp(limits.0, limits.0 + free) }, 12.0, long, 47.0) }
            1 => r((self.at * ww - long / 2.0).clamp(12.0, (ww - long - 12.0).max(12.0)), wh - 59.0, long, 47.0),
            s => r(if s == 2 { 12.0 } else { ww - 59.0 }, (self.at * wh - long / 2.0).clamp(54.0, (wh - long - 12.0).max(54.0)), 47.0, long),
        };
        let at = r(at.x.round(), at.y.round(), at.w.round(), at.h);
        ui.rect(at, t.panel, if ui.holds(grip) { t.soft } else { t.hair2 }, 12.0); ui.cover(id("nav", 0), at);
        let mut p = if up { at.inset(5.0, 6.0) } else { at.inset(6.0, 6.0) };
        let g = if up { p.cut_top(22.0) } else { p.cut_left(22.0) }; let hit = ui.hit_as(grip, g, 2); let c = g.centre(16.0, 16.0); ui.sign("grip", c.x, c.y, 16.0, if hit.over { t.ink } else { t.faint }); if hit.twice { (self.side, self.at) = (0, 0.5); self.held_row = Some(99); }
        let mut go = None; let mut tip = None;
        for i in bar.iter().copied() {
            let on = i == self.page; let c = if up { let c = p.cut_top(37.0); p.cut_top(2.0); c } else { let c = p.cut_left(width(i)); p.cut_left(2.0); c };
            let hit = ui.spot_on(id("tab", i), c, ALL[i].1, 8.0, if on { t.chosen } else { 0 }, t.chosen, on); let ink = if on || hit.over { t.ink } else { t.soft }; let words = c.w > 40.0;
            ui.sign(ALL[i].0, c.x + if words { 13.0 } else { 10.0 }, (c.mid() - 8.0).round(), 16.0, ink); if words { ui.text(r(c.x + 37.0, c.y, c.w - 38.0, c.h), ALL[i].1, 14.0, ink, if on { B } else { W }, AL); } else if hit.over { tip = Some(ALL[i].1); }
            if i == LOG && fresh > 0 && !on { let s = if fresh > 99 { "99+".into() } else { fresh.to_string() }; let w = wide(&s, 10.0, N) + 9.0; let b = r(c.right() - w + 2.0, c.y - 3.0, w, 15.0); ui.rect(b, t.fresh, 0, 7.5); ui.text(b, &s, 10.0, t.page, N, AC); }
            if hit.click { go = Some(i); }
        }
        let c = if up { p.cut_top(37.0) } else { p.cut_left(37.0) }; let hit = ui.spot(id("tab more", 0), c, "More", 8.0, if self.over == Over::More { t.chosen } else { 0 }, t.chosen); ui.sign("more", c.x + (c.w - 16.0) / 2.0, (c.mid() - 8.0).round(), 16.0, if hit.over { t.ink } else { t.soft });
        if hit.over && self.over == Over::No { tip = Some("Order, search and more"); } if let Some(s) = tip { ui.tip(&[(s.into(), 0, false)]); }
        if hit.click { self.over = if self.over == Over::More { Over::No } else { Over::More }; } if let Some(i) = go { self.turn(i); } at
    }
    fn more_panel(&mut self, nav: R) {
        let (ui, cx) = (&mut self.ui, &mut self.cx); let t = ui.t; let h = 8.0 * 52.0 + 70.0; let (ww, wh) = ui.size;
        let at = match self.side { 0 => r(nav.right() - 350.0, nav.low() + 8.0, 350.0, h), 1 => r(nav.right() - 350.0, nav.y - h - 8.0, 350.0, h), 2 => r(nav.right() + 8.0, nav.low() - h, 350.0, h), _ => r(nav.x - 358.0, nav.low() - h, 350.0, h) };
        let at = r(at.x.clamp(8.0, ww - 358.0), at.y.clamp(8.0, (wh - h - 8.0).max(8.0)), at.w, at.h.min(wh - 16.0));
        ui.layer(at); ui.panel(at); ui.cover(id("more", 0), at); let first = self.order.iter().find(|p| self.pinned.contains(p)).copied();
        let (mut go, mut keep) = (None, false); let mut p = at.inset(8.0, 8.0);
        for (k, i) in self.order.clone().into_iter().enumerate() {
            let c = p.cut_top(52.0); let grip = id("order", i); let is = self.pinned.contains(&i);
            if ui.holds(grip) { let to = (((ui.mouse.1 - at.y - 8.0) / 52.0).floor().max(0.0) as usize).min(7); if to != k { self.order.remove(k); self.order.insert(to, i); keep = true; } ui.rect(c, t.raise, t.hair2, 8.0); }
            let hit = ui.spot(id("more go", i), r(c.x + 30.0, c.y, c.w - 74.0, c.h), ALL[i].1, 8.0, 0, t.raise); if hit.click { go = Some(i); }
            let g = ui.hit_as(grip, r(c.x, c.y, 30.0, c.h), 2); ui.sign("grip", c.x + 8.0, c.mid() - 8.0, 16.0, if g.over { t.ink } else { t.faint });
            let ink = if is { t.ink } else { t.soft }; ui.sign(ALL[i].0, c.x + 42.0, c.mid() - 9.0, 18.0, ink); ui.text(r(c.x + 74.0, c.y + 7.0, 200.0, 19.0), ALL[i].1, 14.0, ink, B, AL); ui.word(r(c.x + 74.0, c.y + 26.0, 210.0, 18.0), if Some(i) == first { "Opens when the program starts" } else { ALL[i].2 }, 12.0, t.soft);
            let b = r(c.right() - 40.0, c.mid() - 16.0, 34.0, 32.0); if ui.spot_on(id("pin", i), b, "Keep it in the bar", 7.0, if is { t.chosen } else { 0 }, t.chosen, is).click { if is { if self.pinned.len() > 1 { self.pinned.retain(|p| *p != i); } } else { self.pinned.push(i); } keep = true; } ui.sign("pin", b.x + 9.0, b.y + 8.0, 16.0, if is { t.ink } else { t.faint });
        }
        let c = p.cut_top(46.0); ui.line(c.x + 8.0, c.y + 3.0, c.w - 16.0); let b = r(c.x, c.y + 8.0, c.w, 38.0); let find = ui.spot(id("search", 0), b, "Search everything", 8.0, 0, t.raise).click; ui.sign("find", b.x + 12.0, b.mid() - 8.0, 16.0, t.soft); ui.word(r(b.x + 42.0, b.y, 200.0, b.h), "Search everything", 14.0, t.ink); ui.num(r(b.right() - 80.0, b.y, 68.0, b.h), "Ctrl K", 12.0, t.soft);
        ui.close(); if keep { let l = |v: &[usize]| v.iter().map(|p| ALL[*p].0).collect::<Vec<_>>(); cx.save("bar", &json!({ "order": l(&self.order), "pinned": l(&self.pinned) })); }
        if let Some(i) = go { self.turn(i); } if find { self.key("k", true, false); }
    }
    /// The theme, the colours, how graphs are drawn, and what the small window shows.
    fn look_panel(&mut self) {
        const MINI: [(&str, &str); 11] = [("speed", "Speeds"), ("line", "Traffic chart"), ("cpu", "Processor"), ("ram", "Memory"), ("gpu", "Graphics"), ("vram", "Graphics memory"), ("heat", "Graphics temperature"), ("disks", "Disk temperature"), ("power", "Graphics power"), ("io", "Disk speed"), ("app", "Busiest app")];
        const NAMES: [&str; 12] = ["Ash", "Coal", "Black", "Cocoa", "Moss", "Plum", "Paper", "Sand", "Mint", "Rose", "Cloud", "Lilac"];
        let (ui, cx) = (&mut self.ui, &mut self.cx); let t = ui.t; let (ww, wh) = ui.size; let line = self.mini.iter().any(|m| m == "line");
        let ramped = RAMPS.iter().any(|q| q.name == cx.look.pair);
        let inside = if line { 972.0 } else { 838.0 } + if ramped { 44.0 } else { 0.0 }; let at = r(ww - 414.0, 50.0, 400.0, f32::min(inside + 4.0, wh - 64.0));
        ui.layer(at); ui.panel(at); ui.cover(id("looks", 0), at);
        let (mut look, mut own, mut mini, was) = (cx.look.clone(), self.mini_graph.clone(), None, cx.look.clone());
        ui.scroll(id("looks scroll", 0), at.inset(1.0, 1.0), inside, |ui, p| {
            let mut p = p.inset(18.0, 14.0); let head = |ui: &mut Ui, p: &mut R, s: &str| { let c = p.cut_top(30.0); ui.text(c, s, 14.0, t.ink, B, AL); };
            head(ui, &mut p, "Theme"); let c = p.cut_top(152.0);
            for (i, th) in THEMES.iter().enumerate() {
                let b = r(c.x, c.y + (i / 6) as f32 * 74.0, c.w, 70.0).col(i % 6, 6, 6.0); let on = look.theme() == th.0; let dark = th.1; let [page, panel, .., edge] = [th.2[0], th.2[1], th.2[2], th.2[5]]; let (_, pair) = crate::look::colours(th.0, &look.pair, "");
                if ui.spot_on(id("theme", i), b, NAMES[i], 9.0, if on { t.chosen } else { 0 }, t.raise, on).click { look.is_dark = dark; if dark { look.dark = th.0.into(); } else { look.light = th.0.into(); } }
                let s = r(b.x + 4.0, b.y + 4.0, b.w - 8.0, 42.0); ui.rect(s, 0xff00_0000 | page, if on { t.ink } else { 0xff00_0000 | edge }, 6.0); let q = s.inset(5.0, 5.0); ui.rect(q, 0xff00_0000 | panel, 0xff00_0000 | edge, 4.0);
                for (k, h) in [11.0, 18.0, 8.0, 22.0, 14.0].into_iter().enumerate() { let w = (q.w - 7.0) / 5.0; ui.rect(r(q.x + 4.5 + k as f32 * w, q.low() - 4.0 - h, w - 2.0, h), 0xff00_0000 | if k < 3 { pair.rx } else { pair.tx }, 0, 1.0); }
                ui.text(r(b.x, b.y + 47.0, b.w, 20.0), NAMES[i], 12.0, if on { t.ink } else { t.soft }, W, AC);
            }
            let pairs = |ui: &mut Ui, x: f32, y: f32, chosen: &str, dark: bool, key: &str| { let mut out = None; for (i, q) in PAIRS.iter().enumerate() { let c = r(x + i as f32 * 42.0, y, 36.0, 28.0); let on = chosen == q.0; let [a, b] = if dark { q.1 } else { q.2 }; if ui.spot_on(id(key, i), c, q.0, 8.0, if on { t.chosen } else { 0 }, t.raise, on).click { out = Some(q.0); } ui.rect(r(c.x + 7.0, c.y + 7.0, 11.0, 14.0), 0xff00_0000 | a, 0, 3.0); ui.rect(r(c.x + 19.0, c.y + 7.0, 11.0, 14.0), 0xff00_0000 | b, 0, 3.0); if on { ui.rect(c, 0, t.soft, 8.0); } } out };
            head(ui, &mut p, "Colours, received and sent"); let c = p.cut_top(38.0); if let Some(v) = pairs(ui, c.x, c.y, &look.pair, look.is_dark, "pair") { look.pair = v.into(); }
            let c = p.cut_top(142.0);
            for (i, q) in RAMPS.iter().enumerate() {
                let b = r(c.x, c.y + (i / 4) as f32 * 70.0, c.w, 64.0).col(i % 4, 4, 8.0); let on = look.pair == q.name; let name = format!("{}{}", q.name[..1].to_uppercase(), &q.name[1..]);
                if ui.spot_on(id("ramp", i), b, &name, 9.0, if on { t.chosen } else { 0 }, t.raise, on).click { look.pair = q.name.into(); } if on { ui.rect(b, 0, t.soft, 9.0); }
                let theme = look.theme().to_string(); let line = look.line.clone(); let at = r(b.x + 7.0, b.y + 5.0, b.w - 14.0, 37.0);
                let pic = ui.kept(id("ramp line", i), id("", (&theme, &line)), |k| { let v: Vec<[f64; 2]> = (0..=70).map(|n| { let x = n as f64 / 70.0 * std::f64::consts::TAU; [1.2 - (x * 1.5).cos() * 0.75 + (x * 0.5).sin() * 0.35, 0.55 + (x * 1.5 - 0.6).cos() * 0.35] }).collect(); let mut c = look::colours(&theme, q.name, &line).1; c.line = look::colours(&theme, q.name, "").0[1]; crate::chart::wave(&v, (at.w, at.h), k, Kind::Line, c) });
                ui.picture(at, pic, true, 0); ui.text(r(b.x, b.y + 43.0, b.w, 19.0), &name, 12.0, if on { t.ink } else { t.soft }, W, AC);
            }
            let choose = |ui: &mut Ui, p: &mut R, name: &str, o: &[&str], v: Option<usize>| { let mut c = p.cut_top(44.0); ui.word(c, name, 14.0, t.ink); ui.pick_r(name, &mut r(c.x, c.y, c.w + 0.0, c.h).clone(), o, v.unwrap_or(9)).inspect(|_| { c.cut_top(0.0); }) };
            let at = |k: Kind| KINDS.iter().position(|x| *x == k); const O: [&str; 3] = ["Line", "Bars", "Dots"];
            if let Some(i) = choose(ui, &mut p, "Large graph", &O, at(look.graph)) { look.graph = KINDS[i]; } if let Some(i) = choose(ui, &mut p, "Small charts", &O, at(look.small)) { look.small = KINDS[i]; }
            if ramped { if let Some(i) = choose(ui, &mut p, "Line colours change with", &["Height", "Time"], Some(usize::from(look.line != "height"))) { look.line = ["height", ""][i].into(); } }
            let l = p.cut_top(13.0); ui.line(l.x, l.y + 6.0, l.w);
            let mut c = p.cut_top(44.0); ui.text(c, "Small window", 14.0, t.ink, B, AL); if ui.press_r(id("small window", 0), &mut c, "Show or hide it", "", How::Plain) { cx.wins.push(Win::Small); }
            let (mut x, mut y) = (p.x, p.y + 6.0);
            for (k, name) in MINI { let w = wide(name, 13.0, W) + 24.0; if x + w > p.right() + 1.0 { x = p.x; y += 36.0; } let on = self.mini.iter().any(|m| m == k); let c = r(x, y, w, 30.0); if !on { ui.rect(c, 0, t.hair2, 15.0); } if ui.spot_on(id("mini", k), c, name, 15.0, if on { t.ink } else { 0 }, if on { t.body } else { t.raise }, on).click { mini = Some(MINI.iter().map(|m| m.0).filter(|m| if *m == k { !on } else { self.mini.iter().any(|x| x == m) }).map(String::from).collect::<Vec<_>>()); } ui.text(c, name, 13.0, if on { t.page } else { t.soft }, W, AC); x += w + 6.0; }
            p.cut_top(4.0 * 36.0 + 14.0);
            if line {
                if let Some(i) = choose(ui, &mut p, "Its graph", &O, at(Kind::of(own["kind"].as_str().unwrap_or("bars")))) { own["kind"] = json!(kind_name(KINDS[i])); }
                let span = own["span"].as_i64().unwrap_or(60); if let Some(i) = choose(ui, &mut p, "Shows the last", &["1 min", "5 min", "10 min"], [60, 300, 600].iter().position(|v| *v == span)) { own["span"] = json!([60, 300, 600][i]); }
                let tall = own["tall"].as_i64().unwrap_or(30); if let Some(i) = choose(ui, &mut p, "Height", &["Low", "Middle", "High"], [30, 48, 76].iter().position(|v| *v == tall)) { own["tall"] = json!([30, 48, 76][i]); }
            }
            head(ui, &mut p, "Its colours"); let c = p.cut_top(34.0); let pair = own["pair"].as_str().unwrap_or("").to_string(); let on = pair.is_empty(); let b = r(c.x, c.y, 62.0, 28.0); if ui.spot_on(id("same pair", 0), b, "Same as here", 8.0, if on { t.chosen } else { 0 }, t.raise, on).click { own["pair"] = json!(""); } ui.rect(b, 0, if on { t.soft } else { t.hair2 }, 8.0); ui.text(b, "Same", 13.0, t.ink, W, AC);
            if let Some(v) = pairs(ui, c.x + 70.0, c.y, &pair, look.is_dark, "own pair") { own["pair"] = json!(v); }
            let c = p.cut_top(34.0);
            for (i, q) in RAMPS.iter().enumerate() {
                let b = r(c.x + i as f32 * 42.0, c.y, 36.0, 28.0); let on = pair == q.name; if ui.spot_on(id("own ramp", i), b, q.name, 8.0, if on { t.chosen } else { 0 }, t.raise, on).click { own["pair"] = json!(q.name); }
                for (k, l) in (if look.is_dark { q.dark } else { q.light }).iter().enumerate() { for (j, c) in l.iter().skip(1).take(3).enumerate() { ui.rect(r(b.x + 7.0 + 12.0 * k as f32, b.y + 17.0 - 5.0 * j as f32, 10.0, 5.0), 0xff00_0000 | c, 0, 0.0); } } if on { ui.rect(b, 0, t.soft, 8.0); }
            }
        });
        ui.close();
        if look != was { cx.look = look; cx.save("look", &cx.look.json()); cx.wins.push(Win::Look); }
        if own != self.mini_graph { cx.save("minigraph", &own); self.mini_graph = own; } if let Some(m) = mini { cx.save("mini", &json!(m)); self.mini = m; }
    }
    /// Every section, app and country by its name.
    fn finder(&mut self) {
        enum To { Page(usize), App(String), Land(String) }
        let (ui, cx) = (&mut self.ui, &mut self.cx); let t = ui.t; let at = r((ui.size.0 - 560.0) / 2.0, 90.0, 560.0, 9.0 * 42.0 + 72.0);
        ui.layer(at); ui.panel(at); ui.cover(id("find box", 0), at); let q = ui.field(id("finder", 0), r(at.x + 12.0, at.y + 12.0, at.w - 24.0, 40.0), "Section, app or country", false).trim().to_lowercase();
        let mut all: Vec<(String, &str, String, To)> = ALL.iter().enumerate().map(|(i, a)| (a.1.to_string(), "Section", String::new(), To::Page(i))).collect();
        if let Some(s) = &cx.shot { let mut l = together(s); l.sort_by_key(|a| a.title.to_lowercase()); all.extend(l.into_iter().map(|a| (a.title, "App", a.path, To::App(a.app)))); let lands: std::collections::BTreeSet<_> = s.conns.iter().map(|c| c.country.clone()).filter(|c| c.len() == 2).collect(); all.extend(lands.into_iter().map(|c| (name_of(&c).to_string(), "Country", String::new(), To::Land(c)))); }
        let mut l: Vec<_> = all.into_iter().filter(|a| a.0.to_lowercase().contains(&q)).collect(); l.sort_by_key(|a| !a.0.to_lowercase().starts_with(&q)); l.truncate(9);
        if ui.keys == "\u{f701}" { self.find_at += 1; } if ui.keys == "\u{f700}" { self.find_at = self.find_at.saturating_sub(1); } self.find_at = self.find_at.min(l.len().saturating_sub(1));
        if l.is_empty() { ui.none(r(at.x + 14.0, at.y + 60.0, at.w - 28.0, 40.0), "Nothing has this name."); }
        let enter = ui.enter; let mut to = None;
        for (i, (name, what, path, go)) in l.into_iter().enumerate() {
            let c = r(at.x + 8.0, at.y + 62.0 + i as f32 * 42.0, at.w - 16.0, 40.0); let on = i == self.find_at; let hit = ui.spot(id("found", (&name, what)), c, &name, 8.0, if on { t.chosen } else { 0 }, t.raise);
            match &go { To::Page(p) => ui.sign(ALL[*p].0, c.x + 12.0, c.mid() - 9.0, 18.0, t.ink), To::App(_) => cx.icon(ui, &path, c.x + 10.0, c.mid(), 22.0), To::Land(l) => ui.place(l, c.x + 9.0, c.mid(), 24.0) }
            ui.word(r(c.x + 44.0, c.y, c.w - 130.0, c.h), &name, 14.0, t.ink); ui.text(r(c.right() - 92.0, c.y, 80.0, c.h), what, 13.0, t.soft, W, AR); if hit.click || enter && on { to = Some(go); }
        }
        ui.close(); if let Some(to) = to { self.over = Over::No; match to { To::Page(p) => self.turn(p), To::App(a) => self.cx.open = Some(a), To::Land(c) => { self.turn(MAP); self.map.choose(Some(c)); } } }
    }
    fn bubbles(&mut self, areas: &mut Vec<R>) {
        let t = self.ui.t; let (ui, cx) = (&mut self.ui, &mut self.cx); cx.toasts.retain(|b| b.until > cx.now); let mut y = ui.size.1 - if self.side == 1 { 74.0 } else { 16.0 }; let full = areas.len() == 1; let mut drop = None;
        let toasts = std::mem::take(&mut cx.toasts);
        for (i, b) in toasts.iter().enumerate().rev().take(5) {
            let ask = matches!(b.kind, Bubble::Stranger(_)); let plain = b.small.is_empty(); let w = (wide(&b.text, 14.0, B).max(wide(&b.small, 13.0, W)) + if plain { 34.0 } else { 76.0 } + if ask { 210.0 } else { 0.0 }).min(620.0); let h = if plain { 42.0 } else { 58.0 };
            y -= h + 8.0; let at = r(((ui.size.0 - w) / 2.0).round(), y, w, h); ui.layer(at); ui.rect(at, t.raise, t.hair2, 10.0); if !full { areas.push(at); }
            let hit = ui.spot(id("toast", &b.text), at, &b.text, 10.0, 0, 0);
            if plain { ui.word(at.inset(17.0, 0.0), &b.text, 14.0, t.ink); } else { cx.icon(ui, &b.path, at.x + 16.0, at.mid(), 28.0); let w = at.w - 70.0 - if ask { 210.0 } else { 0.0 }; ui.text(r(at.x + 58.0, at.y + 9.0, w, 20.0), &b.text, 14.0, t.ink, B, AL); ui.word(r(at.x + 58.0, at.y + 30.0, w, 18.0), &b.small, 13.0, t.soft); }
            if let Bubble::Stranger(app) = &b.kind { let mut bar = r(at.x, at.y, at.w - 12.0, at.h); if ui.press_r(id("keep", app), &mut bar, "Keep blocked", "", How::Plain) { drop = Some(i); } if ui.press_r(id("allow", app), &mut bar, "Allow", "", How::Main) { cx.ask("shell", "allow", Request::Block { app: app.clone(), on: false }); drop = Some(i); } }
            else if hit.click { if let Bubble::App(a) = &b.kind { cx.open = Some(a.clone()); } drop = Some(i); }
            ui.close();
        }
        cx.toasts.splice(0..0, toasts); if let Some(i) = drop { cx.toasts.remove(i); }
    }
}
