// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The frame around the pages: the bar of the window, the navigation, the look, what is open, and what is asked for.
use crate::{apps, chart::Kind, detail, disk, kit::*, log, look::{self, PAIRS, RAMPS, THEMES}, map, menu::{self, Act}, packs, pages, scene::*, small, system, text::*, tools, tunnels, vpn, wall, why, BigWindow};
use serde_json::{json, Value};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{collections::{HashMap, HashSet, VecDeque}, time::{Duration, Instant}};
use whoisthere_model::*;

/// Id, name, what it is for. The number of a page is its place here.
pub const ALL: [(&str, &str, &str); 15] = [("traffic", "Traffic", "Who sends and receives, and when"), ("map", "Map", "Where your apps connect to"), ("apps", "Apps", "What each app uses"), ("log", "Log", "Every connection, written down"), ("system", "System", "Processor, memory, cards, drives"), ("firewall", "Firewall", "Block apps, see your own network"), ("vpn", "VPN", "Tor, proxies, WireGuard, OpenVPN"), ("disk", "Disk", "What fills your drives"), ("packets", "Packets", "What goes over the line, to look into"), ("screens", "Screens", "Light and colours of each screen"), ("speed", "Speed test", "How fast your internet is"), ("settings", "Settings", "Updates, AI access, what is kept"), ("theme", "Theme", "Colours, background and graphs"), ("overlay", "Overlay", "A small window with your speeds, there when PcPiper is closed"), ("tunnel", "Tunnels", "Show a program of this PC to the internet")];
/// Places the tour points at that are no page.
const MORE: usize = 100; const BAR: usize = 101; const CORNER: usize = 102; const WELCOME: usize = 103;
/// The tour: where, its sign, and what to say there.
const TOUR: [(usize, &str, &str, &str); 9] = [(WELCOME, "play", "Welcome to PcPiper", "A short look around, so you know where everything is. It takes less than a minute."),
    (BAR, "grip", "Here are the pages", "One sign for each. Hold the dots at its beginning to move this bar to any side of the window."),
    (TRAFFIC, "traffic", "Here is your internet", "What comes in, what goes out, and which app it is. Press a moment in the graph to see what happened then."),
    (MAP, "map", "Here is who your apps talk to", "Every country, live or over a year. \"Hide me\" takes your own place off the map."),
    (2, "apps", "Here are your apps", "What each one takes of processor, memory, disk and internet. The right mouse button offers more."),
    (FIREWALL, "firewall", "Here you stop an app", "Turn its switch off and it has no internet any more. Turn it on again whenever you like."),
    (DISK, "disk", "Here is what fills your disk", "The largest boxes take the most room. Open one to look inside."),
    (MORE, "more", "Here is everything else", "Settings, Theme and Overlay wait here. Press the pin beside a page to keep it in the bar. This tour is here too."),
    (CORNER, "update", "Here updates come", if cfg!(windows) { "When there is something new, a button \"Update\" stands up here until it is installed. You can press it, or just close the window: then it installs by itself." } else { "When there is something new, a button \"Update\" stands up here until you have it. Press it to see what is new." })];
const TRAFFIC: usize = 0; pub const MAP: usize = 1; pub const LOG: usize = 3; pub const SYSTEM: usize = 4; pub const DISK: usize = 7; pub const PACKETS: usize = 8; pub const FIREWALL: usize = 5; pub const SETTINGS: usize = 11; pub const THEME: usize = 12; pub const OVERLAY: usize = 13; pub const TUNNELS: usize = 14;
/// How long the part with the rights may take to start.
const PATIENCE: Duration = Duration::from_secs(6);
/// The order in the bar as long as nobody changed it, and how many of them stand there.
/// Pages that this system can fill. The others are not shown at all.
pub const fn there(page: usize) -> bool { cfg!(windows) || !(matches!(page, 5 | 6 | 9) || page == PACKETS && !cfg!(target_os = "linux")) }
/// Those that few people need every day wait under More, until somebody pins them.
fn bar_first() -> Vec<usize> { order().into_iter().filter(|p| !SELDOM.contains(p)).collect() }
const SELDOM: [usize; 3] = [SETTINGS, THEME, OVERLAY];
fn order() -> Vec<usize> { ORDER.into_iter().filter(|p| there(*p)).collect() }
const ORDER: [usize; 15] = [0, 1, 2, 3, 8, 4, 5, 6, TUNNELS, 7, 9, 10, 12, 13, 11];
pub const RANGES: [(i64, &str); 6] = [(300, "5 min"), (10800, "3 hours"), (86400, "24 hours"), (604800, "Week"), (2592000, "Month"), (31536000, "Year")];
/// When the first numbers were written down. 0: not known.
pub static BEGAN: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
/// How much of `secs` before `end` is shown: not the months before anything was written down.
pub fn kept(secs: i64, end: f64) -> i64 { let began = BEGAN.load(std::sync::atomic::Ordering::Relaxed); if secs <= 600 || began <= 0 { secs } else { secs.min((end as i64 - began).max(3600)) } }
pub fn ranges() -> [&'static str; 6] { RANGES.map(|r| r.1) }
/// How often something of this length is asked for again.
pub fn often(secs: i64) -> f64 { if secs <= 600 { 1.0 } else if secs <= 10800 { 10.0 } else if secs <= 2592000 { 30.0 } else { 300.0 } }

/// Work for the system under us. It is done elsewhere and the answer comes back with the same words.
#[derive(Clone, Debug)]
pub enum Job { Ask(Request), Ways(Value), Disk(Value), End(u32, i64), Closer(u32, i64), Count, Icon(String), Here, /** Lets the person choose a file with one of these endings. */ File(Vec<&'static str>), /** Lets the person choose a program, which is remembered. */ Program, Copy(String), /** A file or folder, in the program of the system for files. */ Show(String), /** AI access. */ Ai(Value), /** Screens, the speed test, kept packets and the account: the name of the tool and what it shall do. */ Tool(Value), /** Whose address it is: what is kept, or what our server says. True: the person pressed for it. */ Owner(String, bool), /** Name and content of a table to keep. */ Csv(String, String) }
pub enum Answer { Reply(Reply), Json(Value), Icon(Option<SharedPixelBuffer<Rgba8Pixel>>), Bad(String) }
#[derive(Clone, Debug, PartialEq)]
pub struct Tag { pub to: &'static str, pub what: String }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Win { Drag, Small, /** It is opened unless it is there. */ ShowSmall, Minimize, Maximize, Close, /** The look is another one. */ Look }

#[derive(Clone, Debug, PartialEq)]
pub struct Look { pub dark: String, pub light: String, pub is_dark: bool, pub pair: String, /** "height" or nothing: what the colours of a line follow. */ pub line: String, /** Thinner lines, or thicker. */ pub thick: String, /** What the ground of the window looks like, in a dark theme and in a light one. */ pub grounds: [String; 2], /** How much of it the glass lets through. */ pub glass: String, /** Colours of their own for some kinds of graphs. */ pub own: std::collections::BTreeMap<String, String>, pub small: Kind, pub graph: Kind, /** The logo jumps, and what shines goes round. */ pub moves: bool }
impl Look {
    pub fn read(v: &Value) -> Look {
        let s = |k: &str, or: &str| v[k].as_str().filter(|s| !s.is_empty()).unwrap_or(or).to_string();
        Look { dark: s("dark", "ash"), light: s("light", "paper"), is_dark: v["isDark"].as_bool().unwrap_or(true), pair: s("pair", "liquid"), line: s("line", ""), thick: s("thick", ""), grounds: [s("ground", "terraces"), s("groundLight", &s("ground", "terraces"))], glass: s("glass", ""), own: v["own"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect(), small: Kind::of(&s("small", "bars")), graph: Kind::of(&s("graph", "line")), moves: v["moves"].as_bool().unwrap_or(true) }
    }
    pub fn ground(&self) -> &str { &self.grounds[usize::from(!self.is_dark)] }
    pub fn set_ground(&mut self, to: String) { self.grounds[usize::from(!self.is_dark)] = to; }
    /// How lines are drawn, in words.
    pub fn fx(&self) -> String { format!("{} {}", self.line, self.thick) }
    /// The same for everything on the ground of the window: over a picture the words are stronger.
    pub fn worn_fx(&self) -> String { if crate::texture::is_picture(self.ground()) { format!("{} picture", self.fx()) } else { self.fx() } }
    /// The colours of one kind of graph.
    pub fn pair_of(&self, part: usize) -> &str { self.own.get(crate::look::PARTS[part].0).unwrap_or(&self.pair) }
    /// As it was before anybody changed it. Dark stays dark, and the pictures stay where they are.
    pub fn reset(&self) -> Look { Look { is_dark: self.is_dark, ..Look::read(&Value::Null) } }
    pub fn theme(&self) -> &str { if self.is_dark { &self.dark } else { &self.light } }
    /// The same for a computer with little to spare: no pattern behind the glass, and nothing moves on its own.
    pub fn light(&self) -> Look { let mut l = Look { moves: false, ..self.clone() }; if !l.ground().starts_with(crate::texture::PLAIN) { l.set_ground(crate::texture::PLAIN.into()); } l }
    pub fn json(&self) -> Value { json!({ "dark": self.dark, "light": self.light, "isDark": self.is_dark, "pair": self.pair, "line": self.line, "thick": self.thick, "ground": self.grounds[0], "groundLight": self.grounds[1], "glass": self.glass, "own": self.own, "small": kind_name(self.small), "graph": kind_name(self.graph), "moves": self.moves }) }
}
fn kind_name(k: Kind) -> &'static str { match k { Kind::Bars => "bars", Kind::Dots => "dots", Kind::Line => "line" } }
const KINDS: [Kind; 3] = [Kind::Line, Kind::Bars, Kind::Dots];

/// The last minute of each app, process and part; the collector keeps this only for whole apps.
#[derive(Default)]
pub struct Past { pub cores: VecDeque<Vec<f64>>, pub apps: HashMap<String, VecDeque<[f64; 6]>>, pub procs: HashMap<(u32, i64), VecDeque<[f64; 5]>>, pub heat: HashMap<String, VecDeque<[f64; 2]>>, /** An hour, once a second, of what the collector does not keep. */ pub long: HashMap<String, VecDeque<(f64, [f32; 2])>>, /** The same for each core, in percent. */ pub carpet: VecDeque<(f64, Vec<u8>)>, /** From before the window was opened, coarser. */ pub old: Vec<PartsAt>, /** The traffic the page Traffic heard of last. */ pub before: Vec<crate::graph::Point> }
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
    /// One of the long ones, `rx` and `tx` in it. What was before the window was opened comes from the collector.
    pub fn line(&self, key: &str, (a, b): (f64, f64)) -> Vec<Point> {
        let point = |ts: f64, v: [f32; 2]| Point { ts, rx: v[0] as f64, tx: v[1] as f64, ..Default::default() }; let live = self.long.get(key); let born = live.and_then(|l| l.front()).map_or(f64::MAX, |p| p.0); let far = self.each() * 1.5;
        let mut out: Vec<Point> = self.old.iter().map(|p| (p.ts as f64, p)).filter(|(ts, _)| *ts < born && *ts >= a - far && *ts <= b + far).filter_map(|(ts, p)| p.all.get(key).map(|v| point(ts, *v))).collect();
        if let Some(l) = live { let from = l.partition_point(|p| p.0 < a - 3.0); let gap = ((b - a) / 1200.0).floor().max(1.0) as usize; out.extend(l.iter().enumerate().skip(from).take_while(|p| p.1.0 <= b + 3.0).filter(|(i, _)| i % gap == 0 || i + 1 == l.len()).map(|(_, (ts, v))| point(*ts, *v))); } out
    }
    /// So far apart are the old ones.
    pub fn each(&self) -> f64 { self.old.windows(2).map(|w| (w[1].ts - w[0].ts) as f64).fold(f64::MAX, f64::min).clamp(1.0, 86400.0) }
    fn keep(&mut self, ts: f64, key: String, a: f64, b: f64) { let l = self.long.entry(key).or_default(); l.push_back((ts, [a as f32, b as f32])); if l.len() > 3600 { l.pop_front(); } }
    fn write(&mut self, s: &Snapshot) {
        let (h, ts) = (&s.host, s.ts as f64); self.carpet.push_back((ts, h.cores.iter().map(|c| c.clamp(0.0, 100.0) as u8).collect())); if self.carpet.len() > 3600 { self.carpet.pop_front(); }
        self.keep(ts, "cpu".into(), h.cpu, 0.0); self.keep(ts, "ram".into(), h.ram_used as f64, 0.0); self.keep(ts, "gpu".into(), h.gpu.unwrap_or(0.0), h.gpu_ram as f64); self.keep(ts, "net".into(), h.rx, h.tx);
        for (k, v) in parts(h) { self.keep(ts, k, v[0], v[1]); }
    }
    fn remember(&mut self, s: &Snapshot) {
        self.write(s);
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

enum Bubble { Say, App(String), Stranger(String), /** The own network. */ Net }
/// So many days back every sample is there.
pub static FINE_DAYS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(2);
/// Few cores or little memory: here PcPiper saves on its own. The program finds out when it starts.
pub static WEAK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
pub fn is_weak(memory: u64, threads: usize) -> bool { memory < 9 << 30 || threads <= 4 }
#[test]
fn small_computers_save() { const G: u64 = 1 << 30; assert!(is_weak(8 * G, 16) && is_weak(32 * G, 4) && !is_weak(16 * G, 8)); let l = Look::read(&Value::Null).light(); assert!(!l.moves && l.ground() == crate::texture::PLAIN); }

struct Toast { text: String, small: String, path: String, until: f64, kind: Bubble }
/// What every page may use and change.
pub struct Cx {
    pub shot: Option<Snapshot>, pub past: Past, pub look: Look, pub here: (String, String, String), pub now: f64,
    pub jobs: Vec<(Tag, Job)>, pub wins: Vec<Win>, pub open: Option<String>, /** Asked why this was. */ pub why: Option<Talk>, pub go: Option<usize>, /** To sign in on the website. */ pub signup: bool, /** To the usage map: of the processor, memory, graphics, its memory, disk or network. */ pub fields: Option<usize>, /** What the right button offers now. */ pub menu: Option<menu::Menu>, /** Apps that may not use the network. */ pub blocked: HashSet<String>, /** The own place on the map. None: as Windows says, empty: hidden. */ pub home: Option<String>, /** The clock that was chosen, in seconds, and that of Windows. */ pub zone: Option<i64>, zone_of: i64, pub paused: bool, /** Performance mode: "auto", "on" or "off". */ pub saving: String, /** Installed programs. */ pub known: Vec<Known>, /** Those that were seen on the network or added by hand. */ pub met: Vec<Named>,
    flight: HashSet<String>, /** What was answered at least once. */ answered: HashSet<String>, asked: HashMap<String, f64>, icons: HashMap<String, Option<Image>>, toasts: Vec<Toast>,
}
#[derive(serde::Deserialize, Clone, Debug)]
pub struct Known { pub app: String, pub title: String, pub path: String, pub kind: String }
impl Cx {
    pub fn home(&self) -> &str { self.home.as_deref().unwrap_or(&self.here.1) }
    pub fn set_home(&mut self, to: Option<String>) { self.save("home", &json!(to)); self.home = to; }
    pub fn set_zone(&mut self, to: Option<i64>) { self.save("zone", &json!(to)); self.zone = to; set_zone(to.unwrap_or(self.zone_of)); }
    /// Whether it saves now: less to see, and less work for the computer.
    pub fn light(&self) -> bool { match self.saving.as_str() { "on" => true, "off" => false, _ => WEAK.get().copied().unwrap_or(false) } }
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
    /// Nothing is known about it yet: the answer is still on its way.
    pub fn waits(&self, to: &str, what: &str) -> bool { !self.answered.contains(&format!("{to} {what}")) }
    /// An answer is on its way.
    pub fn runs(&self, to: &str, what: &str) -> bool { self.flight.contains(&format!("{to} {what}")) }
    /// The next time it is asked at once.
    pub fn stale(&mut self, to: &str, what: &str) { self.asked.remove(&format!("{to} {what}")); }
    pub fn save(&mut self, key: &str, v: &Value) { self.ask("", key, Request::Set { key: key.into(), value: v.to_string() }); }
    pub fn count(&mut self) { self.say(format!("Waiting for {}…", crate::OS)); self.job("shell", "count", Job::Count); }
    /// The picture of a program. Those without one get a plain sign: a window, or the parts of Windows.
    pub fn icon(&mut self, ui: &mut Ui, path: &str, x: f32, mid: f32, size: f32) {
        let t = ui.t; let y = (mid - size / 2.0).round();
        // A speed test has no program of its own.
        if path == "speed test" { ui.rect(r(x, y, size, size), t.raise, 0, (size * 0.24).round()); let s = (size * 0.62).round(); ui.sign("speed", x + (size - s) / 2.0, y + (size - s) / 2.0, s, t.rx); return; }
        if !path.is_empty() && !self.icons.contains_key(path) { self.icons.insert(path.into(), None); self.job("icon", path, Job::Icon(path.into())); }
        if let Some(Some(i)) = self.icons.get(path) { let p = ui.kept(id("icon", path), 1, |_| i.clone()); ui.picture(r(x, y, size, size), p, false, 0); return; }
        ui.rect(r(x, y, size, size), t.raise, 0, (size * 0.24).round()); let s = (size * 0.62).round();
        ui.sign(if path.is_empty() || path.to_lowercase().get(1..11) == Some(":\\windows\\") { "windows" } else { "program" }, x + (size - s) / 2.0, y + (size - s) / 2.0, s, t.ink);
    }
    pub fn path_of(&self, app: &str) -> String { self.shot.as_ref().and_then(|s| s.procs.iter().find(|p| p.app == app)).map(|p| p.path.clone()).unwrap_or_default() }
}

/// Theme, words on it, size of a point, name, glass, and for which size of the window.
type Ground = (u32, u32, i32, String, String, (i32, i32));
#[derive(PartialEq, Clone, Copy)]
enum Over { No, More, Find, Update, Report, Account }
pub struct Shell { /** The first look around: which step, and since when. */ guide: Option<(usize, f64)>, /** The small window takes over when this one is closed or lies in the taskbar. */ pub overlay: bool, /** What is drawn to another place in it. */ hold: small::Hold, /** The recorder that is ready. */ recorder: Value, /** The pointer is over the profile. */ /** Where the profile ends. */ pill: f32, near: bool,
    pub cx: Cx, ui: Ui, page: usize, over: Over, side: usize, at: f32, order: Vec<usize>, pinned: Vec<usize>, /** Where the signs of the pages stand, what is under More and the corner: the tour points there. */ spots: HashMap<usize, R>, mini: Vec<String>, mini_graph: Value, find_at: usize, held_row: Option<usize>,
    events: Vec<Event>, seen: Option<i64>, wall: WallState, started: bool, /** A picture is chosen just now. */ picking: bool, /** What the ground was made of. */ ground: Ground, /** The next one, which is being made. */ making: Option<(Ground, std::sync::mpsc::Receiver<crate::texture::Made>)>, /** The look that is on the screen: another one waits until its ground is ready. */ shown: Look, /** When all of it has to be drawn again, not only the logo. */ whole_at: f64, /** Which grounds are offered: patterns, pictures or colours. */ offers: Option<usize>, /** Which graph gets colours, and which of the two. */ part: usize, own_side: usize, /** What was typed as a colour. */ hexes: HashMap<&'static str, String>, /** Asked once more until then: to reset the look, to delete a picture. */ sure: (i64, f64), /** The window has had another size since then: a picture of one's own is fitted when it rests. */ resized: Option<((i32, i32), f64)>,
    apps: apps::Apps, log: log::Log, system: system::System, map: map::Map, firewall: wall::Wall, vpn: vpn::Vpn, tunnels: tunnels::Tunnels, disk: disk::Disk, tools: tools::Tools, speed: crate::speed::Speed, /** The page was still changing when the picture behind a sheet was made, so it is made again after this moment. */ murky: Option<f64>, /** Since when the numbers come without the rights. */ lacks: Option<Instant>, sheet: Option<detail::Detail>, why: Option<why::Because>, packets: packs::Packets, ai: pages::Ai, account: pages::Account, general: pages::General, update: pages::Update, report: crate::report::Report, tips: crate::tips::Tips, ready: crate::ready::Ready, /** The daily word has a switch of its own already. */ hello_said: bool, /** The page behind the question for administrator rights: page, size, theme, picture. */ behind: Option<((usize, i32, i32, u32), Image)>, /** Goes on without them until the window is closed. */ without: bool, /** Asked for an app that is not open any more. */ late: HashSet<String>, /** What stands at the right end of the top. */ taken: f32, /** How wide the glass in both upper corners is. */ glass: f32, /** What comes is on the screen as it will be, so its picture can be taken. */ bare: bool, /** An answer came since it was drawn. */ news: bool, /** How high the looks were, at the width they had. */ looks_tall: [f32; 7], /** How much of it grows with the window. */ looks_bend: [f32; 7],
}
impl Shell {
    pub fn new(w: &BigWindow, zone: i64) -> Shell {
        set_zone(zone);
        let cx = Cx { shot: None, past: Past::default(), look: Look::read(&Value::Null), here: Default::default(), now: 0.0, jobs: vec![], wins: vec![], open: None, why: None, go: None, signup: false, fields: None, menu: None, blocked: HashSet::new(), home: None, zone: None, zone_of: zone, paused: false, saving: "auto".into(), known: vec![], met: vec![], flight: HashSet::new(), answered: HashSet::new(), asked: HashMap::new(), icons: HashMap::new(), toasts: vec![] };
        Shell { cx, ui: Ui::new(w), page: 0, over: Over::No, guide: None, overlay: true, hold: Default::default(), recorder: Value::Null, pill: 0.0, near: false, side: 0, at: 0.5, order: order(), pinned: bar_first(), spots: HashMap::new(), mini: ["speed", "line", "cpu", "ram", "gpu", "vram", "heat", "disks"].map(String::from).into(), mini_graph: json!({ "kind": "bars", "pair": "", "span": 60, "tall": 30 }), find_at: 0, held_row: None,
            events: vec![], seen: None, wall: WallState::default(), started: false, ground: Default::default(), making: None, shown: Look::read(&Value::Null), whole_at: 0.0, offers: None, part: 0, own_side: 0, hexes: HashMap::new(), sure: (0, 0.0), resized: None, picking: false, apps: Default::default(), log: Default::default(), system: Default::default(), map: Default::default(), firewall: Default::default(), vpn: Default::default(), tunnels: Default::default(), murky: None, disk: crate::disk::Disk::new(), tools: Default::default(), speed: Default::default(), lacks: None, sheet: None, why: None, packets: Default::default(), ai: Default::default(), account: Default::default(), general: Default::default(), update: Default::default(), report: Default::default(), tips: Default::default(), ready: Default::default(), hello_said: false, behind: None, without: false, late: HashSet::new(), taken: 288.0, glass: 202.0, bare: false, news: false, looks_tall: [0.0; 7], looks_bend: [0.0; 7] }
    }
    pub fn start(&mut self) { for k in ["look", "nav5", "bar", "mini", "minigraph", "seen", "kinds", "background", "startup", "mapView", "mapPaint", "home", "zone", "speedAt", "speedUnit", "speedAuto", "reports", "hello", "saving", "keepDays", "sampleSecs", "sampleDays", "asks", "overlay", "autoUpdate"] { self.cx.ask("shell", k, Request::Setting { key: k.into() }); } self.cx.job("shell", "here", Job::Here); self.cx.job("shell", "known", Job::Disk(json!("Programs"))); }
    /// A page before all others is still to be answered. Both are asked for at once, so nothing flashes up between them.
    fn begins(&mut self) -> bool { let (name, vpn) = (self.tips.asks(&mut self.cx), self.ready.asks(&mut self.cx)); name || vpn }
    pub fn page(&self) -> usize { self.page }
    /// Something was still on its way when it was drawn last. For tests.
    pub fn loads(&self) -> bool { self.ui.loading.1 == self.cx.now }
    pub fn look(&self) -> &Look { &self.cx.look }
    pub fn set_look(&mut self, l: Look) { self.cx.look = l; self.ui.forget(); }
    pub fn snapshot(&mut self, s: Snapshot) {
        self.lacks = missing(self.lacks, s.traffic == Traffic::On);
        if self.cx.shot.as_ref().is_none_or(|o| o.ts != s.ts) { self.cx.past.remember(&s); } self.cx.shot = Some(s); }
    /// The window is closed while the small one stays: what a drive holds takes much memory, so it goes. It comes back from its file.
    pub fn closed(&mut self) { if self.page == DISK { self.disk.leave(&mut self.cx); } }
    /// For pictures: what lies over a page, or its other half.
    /// Everything about the account, below its button.
    pub fn profile(&mut self) { self.over = Over::Account; }
    pub fn show(&mut self, what: &str) { if let Some(p) = what.strip_prefix("page").and_then(|n| n.parse().ok()) { return self.turn(p); } match what { "addresses" => { self.turn(LOG); self.log.show_addresses(); } "why" => { self.turn(TRAFFIC); self.cx.why = self.cx.shot.as_ref().and_then(|s| s.conns.iter().find(|c| c.country.len() == 2).map(|c| Talk { app: c.app.clone(), title: c.app.rsplit('\\').next().unwrap_or("").into(), ip: c.remote.clone(), remote: c.host.clone().unwrap_or(c.remote.clone()), country: c.country.clone(), port: 443, ..Default::default() })); } "device" => { self.turn(5); self.firewall.show_one(); } "past" => { self.turn(5); self.firewall.show_past(); } "sites" => { self.turn(5); self.firewall.show_sites(); } "own" => { self.turn(TUNNELS); self.tunnels.show_own(); } "fields" => { self.turn(2); self.apps.fields(0); } "traffic" => self.turn(TRAFFIC), "settings" => self.turn(SETTINGS), "kept" => { self.turn(PACKETS); self.packets.show(None); } "late" => self.packets.show(Some(600.0)), "servers" => { self.turn(ALL.iter().position(|p| p.0 == "vpn").unwrap_or(0)); self.vpn.each(); } "bin" => { self.turn(ALL.iter().position(|p| p.0 == "vpn").unwrap_or(0)); self.vpn.bin(); } "many" => { self.turn(ALL.iter().position(|p| p.0 == "vpn").unwrap_or(0)); self.vpn.many(); } "choice" => { self.turn(ALL.iter().position(|p| p.0 == "vpn").unwrap_or(0)); self.vpn.show_apps(); } "kinds" => { self.turn(ALL.iter().position(|p| p.0 == "vpn").unwrap_or(0)); self.vpn.show_kinds(); } "signup" => { self.account.begin(&mut self.cx); self.over = Over::Account; } "update" => self.over = Over::Update, "looks" | "theme" => self.turn(THEME), "guide" => self.guide = Some((0, 0.0)), g if g.starts_with("tour") => self.guide = Some((g[4..].parse().unwrap_or(0), 0.0)), "more" => self.over = Over::More, "overlay" => self.cx.wins.push(Win::ShowSmall), "report" => self.over = Over::Report, "lines" => { self.map.setting("mapView", "lines"); self.turn(MAP); } "hidden" => { self.map.setting("mapView", "map"); self.turn(MAP); self.cx.set_home(Some(String::new())); } "app" => { self.turn(2); let a = self.cx.shot.as_ref().and_then(|s| s.procs.iter().max_by(|a, b| a.rx.total_cmp(&b.rx)).map(|p| p.app.clone())); self.cx.open = a; } _ => {} } }
    pub fn turn(&mut self, page: usize) { if !there(page) { return; } if page != self.page { if self.page == DISK { self.disk.leave(&mut self.cx); } self.page = page; } self.sheet = None; self.why = None; self.over = Over::No; self.cx.menu = None; }
    /// From the graph to the line in the log that tells more.
    pub fn show_event(&mut self, event: i64) { self.turn(LOG); self.log.show(event); self.cx.stale("log", "events"); }
    /// What can be done with a line of the lists under the graph.
    pub fn row_menu(&mut self, column: i32, key: &str, at: (f32, f32)) {
        let cx = &mut self.cx; let l = match column {
            0 => { let title = cx.shot.as_ref().and_then(|s| s.procs.iter().find(|p| p.app == key)).map_or(crate::own_name(key).to_string(), |p| p.title.clone()); let path = cx.path_of(key); let path = if path.is_empty() && (key.contains(":\\") || cfg!(unix) && key.starts_with('/')) { key.to_string() } else { path }; cx.app_items(key, &title, &path) }
            1 => { let c = cx.shot.as_ref().and_then(|s| s.conns.iter().find(|c| c.remote == key || c.host.as_deref() == Some(key))); let mut l = vec![]; if let Some(c) = c { if there(PACKETS) { l.push(menu::item("packets", "See its packets", Act::Packets(String::new(), c.remote.clone()))); }  l.push(menu::item("why", "Why this connection?", Act::Why(Talk { app: c.app.clone(), title: c.title.clone(), path: cx.path_of(&c.app), remote: c.host.clone().unwrap_or(c.remote.clone()), ip: c.remote.clone(), country: c.country.clone(), port: c.remote_port, udp: c.udp, ..Default::default() }))); if c.country.len() == 2 { l.push(menu::item("map", "See the country on the map", Act::Land(c.country.clone()))); } if c.remote != key { l.push(menu::item("copy", "Copy address", Act::Copy(c.remote.clone()))); } } l.push(menu::item("copy", "Copy server", Act::Copy(key.into()))); l }
            3 if key.len() == 2 => vec![menu::item("map", "See it on the map", Act::Land(key.into())), menu::item("copy", "Copy name", Act::Copy(name_of(key).into()))], _ => vec![],
        }; cx.menu(at, l);
    }
    fn does(&mut self, a: Act) {
        let cx = &mut self.cx; match a {
            Act::Open(a) => cx.open = Some(a), Act::Why(t) => cx.why = Some(t), Act::Copy(s) => { cx.job("", "", Job::Copy(s)); cx.say("Copied."); } Act::Show(p) => menu::quiet(cx, Job::Show(p)),
            Act::Block(app, title, on) => { cx.ask("shell", "allow", Request::Block { app: app.clone(), on }); cx.say(if on { format!("{title} may not use the network any more.") } else { format!("{title} may use the network again.") }); if on { cx.blocked.insert(app); } else { cx.blocked.remove(&app); } cx.stale("shell", "wall"); cx.stale("wall", "state"); }
            Act::End(pid, since, name) => cx.job("sheet", format!("{name} was ended."), Job::End(pid, since)), Act::Land(c) => { self.turn(MAP); self.map.choose(Some(c)); } Act::Packets(app, ip) => { self.turn(PACKETS); self.packets.only(app, ip); } Act::Pack(what, s) => self.packets.does(cx, what, s), Act::Work(to, what, job) => cx.job(to, what, job), Act::Page(i) => self.turn(i), Act::Home(h) => cx.set_home(h),
        }
    }
    pub fn jobs(&mut self) -> Vec<(Tag, Job)> { std::mem::take(&mut self.cx.jobs) }
    pub fn wins(&mut self) -> Vec<Win> { std::mem::take(&mut self.cx.wins) }

    // ---------- pointer and keys
    pub fn point(&mut self, what: i32, x: f32, y: f32) -> bool { self.ui.point(what, x, y) }
    pub fn wheel(&mut self, x: f32, y: f32, by: f32) -> bool { if self.ui.wheel(x, y, by) { return true; } if self.page == SYSTEM && self.sheet.is_none() && self.over == Over::No && self.system.zoom(&mut self.cx, by, (x, y)) { return true; } if self.page == MAP && self.sheet.is_none() && self.over == Over::No { self.map.zoom(if by > 0.0 { 1.25 } else { 0.8 }, x, y); return true; } false }
    pub fn act(&mut self, key: i32) { self.ui.act(key); }
    pub fn edited(&mut self, i: i32, text: &str) { self.ui.edited(i, text); self.find_at = 0; }
    pub fn entered(&mut self) { self.ui.enter(); }
    pub fn key(&mut self, k: &str, ctrl: bool, shift: bool) -> bool {
        if ctrl && !self.begins() { match k { "k" => { self.over = if self.over == Over::Find { Over::No } else { let f = id("finder", 0); self.ui.put(f, ""); self.ui.want(f); Over::Find }; return true; } k => { if let Some(p) = k.parse::<usize>().ok().filter(|n| *n > 0).and_then(|n| self.bar().get(n - 1).copied()) { self.turn(p); return true; } return false; } } }
        self.ui.key(k, shift)
    }
    fn bar(&self) -> Vec<usize> { self.order.iter().copied().filter(|p| self.pinned.contains(p) || *p == self.page).collect() }

    // ---------- answers
    pub fn answer(&mut self, tag: Tag, a: Answer) {
        self.news = true; let key = format!("{} {}", tag.to, tag.what); self.cx.flight.remove(&key); if self.late.remove(&key) { self.cx.asked.remove(&key); return; } self.cx.answered.insert(key);
        let (cx, what) = (&mut self.cx, tag.what.as_str());
        if let Answer::Reply(Reply::Error(e)) = &a { return cx.say(e.clone()); }
        match tag.to {
            "icon" => { if let Answer::Icon(Some(b)) = a { cx.icons.insert(tag.what, Some(Image::from_rgba8(b))); } }
            "apps" => self.apps.got(what, a), "log" => self.log.got(what, a), "system" => self.system.got(cx, what, a), "map" => self.map.got(what, a), "wall" => self.firewall.got(cx, what, a),
            "ready" => self.ready.got(cx, a), "tools" => self.tools.got(cx, what, a), "tunnel" => self.tunnels.got(cx, &mut self.ui, what, a), "speed" => self.speed.got(cx, a), "packs" => self.packets.got(cx, what, a), "ai" => self.ai.got(cx, a), "account" => self.account.got(cx, a), "general" => self.general.got(a), "update" => self.update.got(cx, what, a), "report" => self.report.got(cx, what, a), "tips" => self.tips.got(cx, &mut self.ui, what, a), "vpn" => self.vpn.got(cx, &mut self.ui, what, a), "disk" => self.disk.got(cx, &mut self.ui, what, a), "sheet" => if let Some(s) = &mut self.sheet { s.got(cx, what, a) }, "why" => if let Some(s) = &mut self.why { s.got(what, a) },
            "shell" => match (what, a) {
                // A new picture is used at once, as much of it as of the one before.
                ("ground", Answer::Json(v)) => { self.picking = false; cx.stale("shell", "grounds"); if let Some(n) = v["n"].as_i64() { let g = cx.look.ground(); let much = if g.starts_with(crate::texture::OWN) { g.split(' ').nth(2) } else { None }.unwrap_or("half").to_string(); cx.look.set_ground(format!("{}{n} {much}", crate::texture::OWN)); let l = cx.look.json(); cx.save("look", &l); } }
                ("ground", Answer::Bad(e)) | ("grounds", Answer::Bad(e)) => { self.picking = false; cx.say(e); }
                ("count", Answer::Bad(e)) => cx.say(e), ("count", _) => { cx.say("PcPiper sees everything now."); }
                ("allow", Answer::Bad(e)) | ("open", Answer::Bad(e)) => cx.say(e), ("open", _) => { cx.paused = false; cx.say("The network is open again."); }
                ("here", Answer::Json(v)) => cx.here = ["computer", "country", "data"].map(|k| v[k].as_str().unwrap_or("").to_string()).into(),
                ("recorder", Answer::Json(v)) => if v.is_object() { self.recorder = v; },
                ("known", Answer::Json(v)) => cx.known = serde_json::from_value(v).unwrap_or_default(),
                ("met", Answer::Reply(Reply::Programs(l))) => cx.met = l,
                ("events", Answer::Reply(Reply::Events(l))) => self.news(l),
                ("wall", Answer::Reply(Reply::Wall(w))) => { cx.paused = w.paused; cx.blocked = w.apps.iter().map(|a| a.app.clone()).collect(); self.wall = w; }
                (key, Answer::Reply(Reply::Setting(v))) => { let v = v.and_then(|v| serde_json::from_str::<Value>(&v).ok()).unwrap_or(Value::Null); self.setting(key, v); }
                _ => {}
            },
            _ => if let Answer::Bad(e) = a { if !what.is_empty() && tag.to.is_empty() { cx.say(e) } },
        }
    }
    fn setting(&mut self, key: &str, v: Value) {
        let page = |s: &Value| ALL.iter().enumerate().position(|(i, a)| there(i) && a.0 == match s.as_str().unwrap_or("") { "tools" | "loads" => "screens", "ai" | "account" => "settings", s => s });
        match key {
            "look" if v.is_object() => self.cx.look = Look::read(&v),
            "nav5" if v.is_object() => { self.side = ["top", "bottom", "left", "right"].iter().position(|s| Some(*s) == v["side"].as_str()).unwrap_or(0); self.at = v["at"].as_f64().unwrap_or(0.5) as f32; }
            "bar" if v.is_object() => {
                let l = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(page).collect::<Vec<_>>()).unwrap_or_default();
                let once = |l: Vec<usize>| { let mut o: Vec<usize> = vec![]; for p in l { if !o.contains(&p) { o.push(p); } } o };
                self.order = once(l("order")); self.pinned = once(l("pinned"));
                // Pages that are newer than what was saved: packets stand beside the log, tunnels beside the VPN, the others at the end.
                for p in order() { if !self.order.contains(&p) { if p == PACKETS || p == TUNNELS { let by = if p == PACKETS { LOG } else { 6 }; let i = self.order.iter().position(|o| *o == by).map_or(self.order.len(), |i| i + 1); self.order.insert(i, p); self.pinned.push(p); } else if p == THEME || p == OVERLAY { let i = self.order.iter().position(|o| *o == SETTINGS).unwrap_or(self.order.len()); self.order.insert(i, p); } else { self.order.push(p); } } }
                // Who never unpinned anything gets the shorter bar once.
                if v["short"] != true && order().iter().all(|p| self.pinned.contains(p) || SELDOM.contains(p)) { self.pinned.retain(|p| !SELDOM.contains(p)); }
                if let Some(p) = self.bar().first() { if !self.started { self.page = *p; } } self.started = true;
            }
            "asks" => if v == true { self.guide = Some((0, 0.0)); }, "overlay" => self.overlay = v != json!(false),
            "mini" => if let Some(a) = v.as_array() { self.mini = a.iter().filter_map(|s| s.as_str().map(String::from)).collect(); },
            "minigraph" if v.is_object() => for (k, x) in v.as_object().unwrap() { self.mini_graph[k] = x.clone(); },
            "kinds" => if let Some(o) = v.as_object() { self.ui.kinds = o.iter().filter_map(|(k, v)| Some((k.clone(), Kind::of(v.as_str()?)))).collect(); },
            "background" => self.general.stays[0] = v != json!(false), "startup" => self.general.stays[1] = v != json!(false),
            "autoUpdate" => self.update.off = v == json!(false),
            "home" => self.cx.home = v.as_str().map(String::from),
            "zone" => { self.cx.zone = v.as_i64(); if let Some(z) = self.cx.zone { set_zone(z); } }
            // Before the two were apart, one answer counted for both.
            "reports" => { self.report.auto = v != false; if !self.hello_said { self.tips.hello = v != false; } } "hello" => if let Some(on) = v.as_bool() { self.hello_said = true; self.tips.hello = on; }, "keepDays" => self.general.keeps = v.as_i64().unwrap_or(0), "sampleSecs" => self.general.secs = v.as_i64().unwrap_or(0), "sampleDays" => { self.general.days = v.as_i64().unwrap_or(2); FINE_DAYS.store(self.general.days.max(1), std::sync::atomic::Ordering::Relaxed); } "saving" => self.cx.saving = v.as_str().unwrap_or("auto").into(),
            "speedAt" | "speedUnit" | "speedAuto" => self.speed.setting(key, &v),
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
                let net = matches!(e.kind, EventKind::Router | EventKind::Wifi | EventKind::Limit); let (text, small) = if net { (log::sentence(e), log::about(e)) } else if stranger { (format!("{} wants to go online", e.title), "It is new and waits for you".into()) } else { (e.title.clone(), log::about(e)) };
                self.cx.toasts.push(Toast { text, small, path: e.path.clone(), until: self.cx.now + if net { 60.0 } else if stranger { 1e9 } else { 8.0 }, kind: if net { Bubble::Net } else if stranger { Bubble::Stranger(e.app.clone()) } else { Bubble::App(e.app.clone()) } });
            }
        }
        self.events = l;
    }

    // ---------- drawing
    /// For which size of the window the ground is made. Only a picture of one's own cares.
    fn fitted(&mut self, w: &BigWindow) -> (i32, i32) {
        use slint::ComponentHandle; if self.cx.light() || !self.cx.look.ground().starts_with(crate::texture::OWN) { return (0, 0); } let s = w.window().size(); let now = (s.width as i32, s.height as i32); let was = self.ground.5; if was == now || was == (0, 0) { self.resized = None; return now; }
        let since = match self.resized { Some((size, at)) if size == now => at, _ => { self.resized = Some((now, self.cx.now)); self.cx.now } }; if self.cx.now - since > 0.2 { self.resized = None; now } else { self.ui.again(0.1); was }
    }
    /// Whether the window is the one in use.
    pub fn front(&mut self, on: bool) { self.ui.front = on; }
    /// The look that is on the screen now.
    pub fn shown(&self) -> &Look { &self.shown }
    pub fn before(&mut self, l: Vec<crate::graph::Point>) { self.cx.past.before = l; }
    fn worn(&self) -> Look { if self.cx.light() { self.cx.look.light() } else { self.cx.look.clone() } }
    /// The shortest time between two pictures, when nobody touches anything.
    pub fn rest(&self) -> f64 { if self.cx.light() { 0.1 } else { 0.004 } }
    /// The ground of the window belongs to its colours. Making it takes a moment, so it is made aside, and until then everything stays as it was.
    fn dress(&mut self, w: &BigWindow) {
        use slint::ComponentHandle; let l = &self.worn(); let tones = Tones::of(l.theme(), &l.pair, &l.worn_fx()); let k = w.window().scale_factor(); let known = self.cx.answered.contains("shell look");
        // What was chosen is not known in the first moment, so there is only the plain colour.
        let name = if known { l.ground().to_string() } else { crate::texture::PLAIN.into() }; let glass = l.glass.clone(); let want: Ground = (tones.page, tones.ink, (k * 100.0) as i32, name, glass, self.fitted(w));
        if want != self.ground {
            let s = w.window().size().to_logical(k); let make = { let (want, size) = (want.clone(), (s.width, s.height)); move || crate::texture::make(&tones, &want.3, k, size, &want.4) };
            if self.ground.0 == 0 || want.3.starts_with(crate::texture::PLAIN) { let m = make(); self.making = None; self.lay(w, want, m); }
            else {
                if self.making.as_ref().is_none_or(|m| m.0 != want) { let (tell, done) = std::sync::mpsc::channel(); std::thread::spawn(move || { let _ = tell.send(make()); }); self.making = Some((want.clone(), done)); }
                match self.making.as_ref().map(|m| m.1.try_recv()) { Some(Ok(m)) => { self.making = None; self.lay(w, want, m); } Some(Err(std::sync::mpsc::TryRecvError::Empty)) => { self.ui.again(0.012); return; } _ => self.making = None }
            }
        }
        let l = &self.worn(); self.shown = l.clone(); self.ui.t = tones; self.ui.own = std::array::from_fn(|i| if l.pair_of(i) == l.pair { look::Colours::default() } else { look::colours(l.theme(), l.pair_of(i), &l.fx()).1 });
        (self.ui.graph, self.ui.small, self.ui.moves) = (l.graph, l.small, l.moves);
    }
    fn lay(&mut self, w: &BigWindow, want: Ground, m: crate::texture::Made) {
        use slint::ComponentHandle; let (tw, th) = m.size; let (a, b) = crate::texture::lay(m); w.set_ground(a); w.set_ground_w(tw); w.set_ground_h(th); let l = w.global::<crate::Look>(); l.set_frost(b); l.set_frost_w(tw); l.set_frost_h(th); l.set_edge(slint::Color::from_argb_encoded(thin(want.1, 0.15))); l.set_n(l.get_n() + 1); self.ground = want; self.ui.laid += 1; self.behind = None;
    }
    /// Draws everything that is not the Traffic page. Gives back when it wants to be called again. `woken`: something happened, so it is not only its time.
    pub fn frame(&mut self, w: &BigWindow, clock: f64, woken: bool) -> Duration {
        if !woken && clock < self.whole_at - 0.002 { if let Some(next) = self.ui.roam_on(clock) { return Duration::from_secs_f64(next.min(self.whole_at - clock).clamp(0.004, 1.0)); } }
        self.cx.now = clock; let soon = std::mem::replace(&mut self.ui.soon, 9.0); self.dress(w); let making = self.ui.soon; self.ui.soon = soon;
        for _ in 0..4 {
            self.ui.begin(w, clock); let areas = self.draw(w);
            // What belongs to no app, such as a warning about the router, has no page.
            if let Some(k) = self.cx.open.take().filter(|k| !k.is_empty()) { self.sheet = Some(detail::Detail::new(&k)); self.late = self.cx.flight.iter().filter(|f| f.starts_with("sheet ")).cloned().collect(); self.cx.asked.retain(|k, _| !k.starts_with("sheet ")); self.cx.answered.retain(|k| !k.starts_with("sheet ")); }
            if let Some(k) = self.cx.why.take() { self.why = Some(why::Because::new(k)); self.late.extend(self.cx.flight.iter().filter(|f| f.starts_with("why ")).cloned()); self.cx.asked.retain(|k, _| !k.starts_with("why ")); self.cx.answered.retain(|k| !k.starts_with("why ")); }
            if let Some(what) = self.cx.fields.take() { self.apps.fields(what); self.cx.go = Some(2); }
            if let Some(p) = self.cx.go.take() { self.turn(p); } if std::mem::take(&mut self.cx.signup) { self.show("signup"); }
            let fresh = self.see_through(w); let more = self.ui.end(w, areas) || fresh; if self.shut() { if self.shadow(w) { continue; } } else { self.behind = None; } if !more { break; }
        }
        // What comes is drawn once as it will be. When its picture is taken, see `caught`, only the pictures move.
        let news = std::mem::take(&mut self.news); let waits = self.cx.flight.iter().any(|f| f.starts_with("icon ")); self.bare = self.ui.fade_ready(waits) || news && self.ui.fade_again();
        if self.bare { self.ui.fades.bare = true; self.ui.begin(w, clock); let areas = self.draw(w); self.ui.end(w, areas); self.ui.fades.bare = false; }
        let room = self.room(); w.set_covered(!self.bare && self.ui.fades.covers.is_some_and(|c| c.y < room.y + 2.0 && c.h > room.h - 4.0));
        if std::mem::take(&mut self.ui.rekind) { let v: serde_json::Map<String, Value> = self.ui.kinds.iter().map(|(k, v)| (k.clone(), json!(kind_name(*v)))).collect(); self.cx.save("kinds", &Value::Object(v)); }
        w.set_page(if self.begins() { -1 } else { self.page as i32 }); let next = self.ui.soon.min(making).clamp(0.008, 1.0); self.whole_at = clock + next;
        Duration::from_secs_f64(self.ui.roam_on(clock).map_or(next, |r| r.min(next)).max(self.rest()))
    }
    /// The window shows what comes: takes its picture, and lies the old one over it before anybody sees it. None: nothing was waited for.
    pub fn caught(&mut self, w: &BigWindow, clock: f64) -> Option<Duration> { if !std::mem::take(&mut self.bare) { return None; } self.ui.fade_catch(w); Some(self.frame(w, clock, true)) }
    /// Another time on the page Traffic: the old one stays until the numbers are there. The choice itself lies above it.
    pub fn fade_time(&mut self, w: &BigWindow, clock: f64) { let c = self.room(); if self.ui.moves && !self.shut() { let _ = w; self.ui.fade(crate::fade::key("page"), r(c.x, c.y + 56.0, c.w, c.h - 56.0), false, 0.5, true, clock); } }
    /// One thing takes the place of another right now. For tests.
    pub fn riding(&self) -> bool { self.ui.riding() && !self.bare }
    pub fn bares(&self) -> bool { self.bare }
    pub fn moving(&self) -> bool { self.ui.fades.covers.is_some() }
    pub fn fade_news(&mut self) { self.ui.fade_news(); }
    /// When the first sheet opens, the window still shows the page without it: that picture is what shines through. True: there is a new one.
    fn see_through(&mut self, w: &BigWindow) -> bool {
        use slint::ComponentHandle; if self.ui.sheets == 0 || self.cx.light() { self.ui.back = None; return false; } let key = self.ui.back_key(); let had = self.ui.back.as_ref().map(|b| b.key); if had == Some(key) { if self.murky.is_some_and(|t| self.cx.now > t) && self.cx.now - self.ui.loading.1 > 0.4 { self.ui.laid += 1; let done = self.see_through(w); self.murky = None; return done; } if self.murky.is_some() { self.ui.again(0.2); } return false; }
        // Other colours reach the page of the graph a little later.
        self.murky = (had.is_some() || self.cx.now - self.ui.loading.1 < 0.4).then_some(self.cx.now + 0.3);
        // Another size or theme: the page is drawn once without what lies over it. Sheets that belong to a page wait until they are opened again.
        let hidden = had.is_some().then(|| (std::mem::replace(&mut self.over, Over::No), self.sheet.take(), self.why.take())); if let Some((over, sheet, why)) = &hidden { if *over == Over::No && sheet.is_none() && why.is_none() || self.ui.busy() { let (o, s, y) = hidden.unwrap(); (self.over, self.sheet, self.why) = (o, s, y); return false; } self.ui.fades.bare = true; self.ui.begin(w, self.cx.now); let areas = self.draw(w); self.ui.end(w, areas); self.ui.fades.bare = false; }
        let b = w.window().take_snapshot().ok().map(|b| crate::texture::Back::of(&b, self.ui.scale, key)); if let Some((o, s, y)) = hidden { (self.over, self.sheet, self.why) = (o, s, y); } self.ui.back = b; self.ui.back.is_some()
    }
    /// The place that is left for the page.
    fn room(&self) -> R { let (w, h) = self.ui.size; let (l, t, e, b) = match self.side { 0 => (14.0, 74.0, 14.0, 14.0), 1 => (14.0, 52.0, 14.0, 73.0), 2 => (75.0, 52.0, 14.0, 14.0), _ => (14.0, 52.0, 75.0, 14.0) }; r(l, t, w - l - e, h - t - b) }
    /// Which sheet lies over the page, as a number.
    fn lies(&self, page_asks: bool) -> u64 { let over = match self.over { Over::No | Over::Find => 0, Over::More => 1, Over::Update => 2, Over::Report => 3, Over::Account => 4 }; over + if self.why.is_some() { 16 } else if self.sheet.is_some() { 8 } else { 0 } + if page_asks { 32 } else { 0 } }
    fn draw(&mut self, w: &BigWindow) -> Vec<R> {
        let (ww, wh) = self.ui.size; let whole = r(0.0, 0.0, ww, wh); let room = self.room();
        w.set_room_x(room.x); w.set_room_y(room.y); w.set_room_w(room.w); w.set_room_h(room.h);
        self.cx.every("shell", "events", 5.0, || Job::Ask(Request::Events { limit: 100 })); self.cx.every("shell", "met", 60.0, || Job::Ask(Request::Programs)); self.cx.every("shell", "wall", 5.0, || Job::Ask(Request::Wall));
        // Before everything else, once: the name, then what a VPN needs. Only the window itself can be moved and closed.
        if self.begins() {
            let name = self.tips.asks(&mut self.cx);
            (self.sheet, self.why, self.over, self.cx.menu) = (None, None, Over::No, None);
            let title = id("title", 0); let (ui, cx) = (&mut self.ui, &mut self.cx); ui.cover(id("ground", 0), whole); ui.cover(title, r(0.0, 0.0, ww, 48.0)); if ui.began(title) { cx.wins.push(Win::Drag); ui.let_go(); } if ui.hit_as(title, r(0.0, 0.0, 0.0, 0.0), 0).twice { cx.wins.push(Win::Maximize); }
            ui.layer(whole); for (i, (sign, say, win)) in [("close", "Close", Win::Close), ("max", "Maximize", Win::Maximize), ("min", "Minimize", Win::Minimize)].into_iter().enumerate() { if corner(ui, ww - 40.0 * (i + 1) as f32, sign, say) { cx.wins.push(win); } }
            if name { self.tips.first(ui, cx); } else { self.ready.first(ui, cx); } ui.close(); return vec![whole];
        }
        let ui = &mut self.ui;
        let begun = ui.part();
        { let key = crate::fade::key("window"); let face = self.lies(self.ui.face(key) & 32 != 0); if self.ui.rides(begun, key, face) { return vec![whole]; } } let (ui, cx) = (&mut self.ui, &mut self.cx);
        let floats = self.sheet.is_some() || self.why.is_some() || self.over != Over::No || cx.menu.is_some();
        let title = id("title", 0);
        ui.cover(id("ground", 0), whole); let begun_page = ui.part(); let rides = ui.rides(begun_page, crate::fade::key("page"), self.page as u64);
        ui.cover(title, r(0.0, 0.0, ww, if self.side == 0 { 74.0 } else { 48.0 }));
        // A page about one thing has the colours of its graphs.
        let was = match self.page { MAP | LOG | 5 | 6 | TUNNELS | PACKETS | 10 => ui.dye(look::NET), DISK => ui.dye(look::DISK), _ => ui.t };
        if !rides { match self.page {
            // The first look at the computer takes a moment.
            0 | 2 | 4 | 7 if cx.shot.is_none() => { ui.panel(room); if self.lacks.is_none() { ui.loads(room, "Looking at this computer"); } }
            1 => self.map.draw(ui, cx, room), 2 => self.apps.draw(ui, cx, room), 3 => self.log.draw(ui, cx, room), 4 => self.system.draw(ui, cx, room), 5 => self.firewall.draw(ui, cx, room), 6 => self.vpn.draw(ui, cx, room), TUNNELS => self.tunnels.draw(ui, cx, room), 7 => { if ui.esc && !floats { self.disk.back(); } self.disk.draw(ui, cx, room); }, 8 => self.packets.draw(ui, cx, room), 9 => self.tools.draw(ui, cx, room), 10 => self.speed.draw(ui, cx, room), 11 | THEME | OVERLAY => self.settings(room), _ => {}
        } }
        self.ui.t = was; let shut = self.shut(); let asked = self.ui.veiled; if shut { self.ui.fade_stop(); }
        // Where things are set nothing else changes, so there only the page itself comes and goes.
        if !asked && !rides { self.ui.part_end(begun_page, crate::fade::key("page"), room, self.page as u64, true, !shut, !matches!(self.page, SETTINGS | THEME | OVERLAY | 9)); }
        let (ui, cx) = (&mut self.ui, &mut self.cx);
        if self.page == LOG { let top = self.events.first().map(|e| e.id); if top.is_some() && self.seen != top && self.seen.is_some() { self.seen = top; cx.save("seen", &json!(top)); } }
        if ui.began(title) { cx.wins.push(Win::Drag); ui.let_go(); } if ui.hit_as(title, r(0.0, 0.0, 0.0, 0.0), 0).twice { cx.wins.push(Win::Maximize); }
        if shut { self.gate(room); } let ui = &mut self.ui;
        // Behind a question everything is soft, the bars too: they are in the picture of it.
        let finds = self.over == Over::Find; let asks = !finds && (self.why.is_some() || self.sheet.is_some()); let page_asks = ui.veiled;
        ui.layer(whole); let nav = if finds || asks || page_asks { R::default() } else { self.top(whole); let n = self.nav(); self.person(); n }; let (ui, cx) = (&mut self.ui, &mut self.cx);
        if asks {
            let wide = if self.why.is_some() { 720.0 } else { 860f32 }.min(ww - 80.0); let at = r(ww - 14.0 - wide, 14.0, wide, wh - 28.0); let menu = cx.menu.is_some();
            ui.still_fields(0); ui.veil(); let out = ui.cover(id("out of sheet", 0), whole).click; ui.cover(id("sheet", 0), at); ui.sheet(at);
            if let Some(s) = &mut self.why { if (s.draw(ui, cx, at) || out || ui.esc) && !menu { self.why = None; } } else if let Some(s) = &mut self.sheet { if (s.draw(ui, cx, at) || out || ui.esc) && !menu { self.sheet = None; } }
        }
        if finds { self.ui.veil(); }
        if self.over != Over::No { self.ui.still_fields(0); if self.ui.cover(id("out", 0), whole).click || self.ui.esc { self.over = Over::No; } }
        match self.over { Over::More => self.more_panel(nav), Over::Find => self.finder(), Over::Update => self.update_panel(), Over::Report => self.report_panel(nav), Over::Account => self.account_panel(), Over::No => {} }
        if self.cx.menu.is_some() { if let Some(a) = menu::draw(&mut self.ui, &mut self.cx) { self.does(a); } }
        let mut areas = if floats || shut || self.page != TRAFFIC || self.over != Over::No { vec![whole] } else { vec![r(0.0, 0.0, ww, if self.side == 0 { 74.0 } else { 48.0 }), nav] };
        if self.guide.is_some() && !floats && !page_asks { let c = self.lead(); areas.push(c); }
        // The small cards wait for each other, and for whatever lies over the page.
        else if !floats && !shut && !page_asks && self.lacks.is_none() { let low = if self.side == 1 { nav.y } else { wh }; let right = if self.side == 3 { 62.0 } else { 0.0 }; if self.tips.opened() { areas.push(whole); if self.ui.cover(id("name out", 0), whole).click || self.ui.esc { self.tips.close(); } } if let Some(c) = self.tips.draw(&mut self.ui, &mut self.cx, right, low) { areas.push(c); } }
        self.bubbles(&mut areas); self.ui.close();
        // The search is there at once: somebody types already.
        let face = self.lies(page_asks);
        self.ui.part_end(begun, crate::fade::key("window"), whole, face, false, !shut, face != 0); areas
    }
    /// After the first installation, once, and again from More: it points at the places themselves, one after another. Nothing goes on by itself,
    /// so everybody reads as fast as they like.
    fn lead(&mut self) -> R {
        let (step, since) = self.guide.unwrap_or_default(); let steps: Vec<_> = TOUR.iter().filter(|s| s.0 >= MORE || there(s.0)).collect(); let last = step + 1 >= steps.len(); let Some((place, sign, title, about)) = steps.get(step).map(|s| **s) else { self.guide = None; return R::default() };
        let (ww, wh) = self.ui.size; let whole = r(0.0, 0.0, ww, wh);
        if since == 0.0 { if step == 0 { self.cx.save("asks", &json!(false)); } self.guide = Some((step, self.cx.now)); let page = if place < MORE { place } else { TRAFFIC }; if page != self.page { self.turn(page); self.ui.again(0.008); return whole; } }
        let spot = match place { WELCOME => None, CORNER => Some(r(ww - self.taken + 2.0, 1.0, self.taken - 3.0, 43.0)), p => self.spots.get(&p).or(self.spots.get(&BAR)).copied() }; let name = self.tips.name.trim().to_string();
        let ui = &mut self.ui; let t = ui.t; let side = if place == CORNER { 0 } else { self.side }; ui.still_fields(0); ui.layer(whole);
        // The buttons of the window itself always work.
        ui.cover(id("tour", 0), r(0.0, 0.0, ww - 290.0, 48.0)); ui.cover(id("tour", 1), r(0.0, 48.0, ww, wh - 48.0));
        let to = spot.unwrap_or(whole.centre(0.0, 0.0)); let mut go = |k: usize, v: f32| (ui.eased(id("tour at", k), v / 100.0) * 100.0).round(); let h = r(go(0, to.x), go(1, to.y), go(2, to.w), go(3, to.h));
        let dark = thin(0xff000000, if place < MORE { 0.3 } else { 0.55 }); for b in [r(0.0, 0.0, ww, h.y), r(0.0, h.low(), ww, wh - h.low()), r(0.0, h.y, h.x, h.h), r(h.right(), h.y, ww - h.right(), h.h)] { if b.w > 0.0 && b.h > 0.0 { ui.rect(b, dark, 0, 0.0); } }
        let w = 400f32.min(ww - 32.0); let key = id("tour high", step); let high = ui.tall(key, 190.0); let mid = (h.x + h.w / 2.0, h.y + h.h / 2.0); let far = 16.0;
        let at = if spot.is_none() { whole.centre(w, high) } else { match side { 0 => r(mid.0 - w / 2.0, h.low() + far, w, high), 1 => r(mid.0 - w / 2.0, h.y - far - high, w, high), 2 => r(h.right() + far, mid.1 - high / 2.0, w, high), _ => r(h.x - far - w, mid.1 - high / 2.0, w, high) } };
        let at = r(at.x.clamp(14.0, (ww - w - 14.0).max(14.0)).round(), at.y.clamp(14.0, (wh - high - 14.0).max(14.0)).round(), w, high);
        if spot.is_some() { ui.rect(h, 0, t.rx, 9.0); ui.rect(match side { 0 => r(mid.0.round(), h.low(), 1.0, far), 1 => r(mid.0.round(), h.y - far, 1.0, far), 2 => r(h.right(), mid.1.round(), far, 1.0), _ => r(h.x - far, mid.1.round(), far, 1.0) }, t.rx, 0, 0.0); }
        ui.rect(at, t.panel | 0xff000000, t.hair2, 12.0); let mut p = at.inset(22.0, 18.0); p.h = 1e6;
        let c = p.cut_top(30.0); ui.sign(sign, c.x, c.y + 4.0, 20.0, t.rx); let title = if place == WELCOME && !name.is_empty() { format!("Welcome, {name}") } else { title.to_string() }; ui.text(r(c.x + 32.0, c.y, c.w - 80.0, 28.0), &title, 18.0, t.ink, B, AL); ui.num(r(c.right() - 50.0, c.y, 50.0, 28.0), &format!("{} / {}", step + 1, steps.len()), 12.0, t.faint);
        p.cut_top(6.0); let used = ui.para(p, about, 14.0, t.soft); p.cut_top(used + 18.0);
        let mut c = p.cut_top(36.0); let next = ui.press_r(id("tour next", 0), &mut c, if place == WELCOME { "Show me" } else if last { "Done" } else { "Next" }, "", How::Main); let back = step > 0 && ui.press_r(id("tour back", 0), &mut c, "Back", "", How::Plain); let skip = !last && ui.press(id("tour skip", 0), r(c.x, c.y, Ui::press_width("Skip", ""), 32.0), "Skip", "", How::Plain);
        ui.set_tall(key, (p.y - at.y + 14.0).ceil()); let (end, enter) = (ui.esc, ui.enter); ui.close();
        if end || skip || last && (next || enter) { self.guide = None; self.turn(self.order.first().copied().unwrap_or(TRAFFIC)); self.ui.again(0.008); } else if next || enter { self.guide = Some((step + 1, 0.0)); self.ui.again(0.008); } else if back { self.guide = Some((step - 1, 0.0)); self.ui.again(0.008); } whole
    }
    fn top(&mut self, whole: R) {
        let t = self.ui.t; let (ui, cx) = (&mut self.ui, &mut self.cx);
        // On a picture of one's own the corners get glass as well, or nobody finds the buttons there. Both are as wide as the wider one needs.
        let glass = crate::texture::is_picture(&self.ground.3); if glass { ui.panel(r(-14.0, -14.0, self.glass + 14.0, 60.0)); ui.panel(r(whole.w - self.glass, -14.0, self.glass + 14.0, 60.0)); }
        let left = if glass { ((self.glass - 176.0) / 2.0).max(6.0) } else { 6.0 }; let wide_logo = ui.roam(left, 2.0, 37.0); let words = 8.0 + wide_logo + wide("PcPiper", 13.0, W); ui.word(r(left + 2.0 + wide_logo, 12.0, 90.0, 20.0), "PcPiper", 13.0, t.ink);
        let mut x = whole.w;
        for (sign, say) in [("close", "Close"), ("max", "Maximize"), ("min", "Minimize")] { x -= 40.0; if corner(ui, x, sign, say) { cx.wins.push(match sign { "close" => Win::Close, "max" => Win::Maximize, _ => Win::Minimize }); } }
        // As long as a new version waits, only that stands here. The profile and the light are in the settings until it is done.
        let waits = self.update.there().is_some(); if waits { x -= 4.0; self.pill = x; } else {
        x -= 36.0; let at = r(x, 0.0, 36.0, 44.0); let say = if cx.look.is_dark { "Change to light" } else { "Change to dark" }; let hit = ui.spot(id("corner", "light"), at, say, 0.0, 0, t.raise); ui.sign(if cx.look.is_dark { "sun" } else { "moon" }, x + 10.0, 14.0, 16.0, if hit.over { t.ink } else { t.soft });
        if hit.over && self.over == Over::No { ui.tip(&[(say.into(), 0, false)]); } if hit.click { cx.look.is_dark = !cx.look.is_dark; cx.save("look", &cx.look.json()); cx.wins.push(Win::Look); }
        self.pill = x; if self.account.button(cx, &self.tips.name).is_some() { x -= 38.0; }
        }
        self.glass = (whole.w - x + 8.0).max(words + 18.0); if glass { x = whole.w - self.glass - 4.0; }
        // Nobody can switch this one off: old versions have old mistakes.
        self.update.every(ui, cx); let bare = whole.w < 620.0;
        if let Some(new) = self.update.there() {
            let phase = self.update.phase().to_string(); let bad = self.update.v["security"] == true; let say = if phase.is_empty() { if bad { "Security update".to_string() } else { "Update".into() } } else if phase == "swap" || self.update.v["part"].as_f64().unwrap_or(0.0) >= 0.98 { "Installing".into() } else { format!("Update {}", percent(self.update.v["part"].as_f64().unwrap_or(0.0) * 100.0)) }; let w = if bare { 36.0 } else { wide(&say, 13.0, B).ceil() + 42.0 }; x -= w + 6.0; let at = r(x, 7.0, w, 30.0);
            let beat = (cx.now * 2.2).sin() as f32 * 0.5 + 0.5; ui.again(0.05); let hit = ui.spot(id("update", 1), at, &format!("Update to PcPiper {new}"), 15.0, if bad { t.bad } else { t.fill() }, if bad { t.bad } else { t.fill_over() }); ui.rect(at.inset(-1.5 - 2.0 * beat, -1.5 - 2.0 * beat), 0, thin(if bad { t.bad } else { t.rx }, 0.7 * (1.0 - beat)), 18.0); ui.sign("update", at.x + if bare { 10.0 } else { 12.0 }, 14.0, 16.0, if bad { 0xffffffff } else { t.on_fill() }); if !bare { ui.text(r(at.x + 33.0, at.y, w, at.h), &say, 13.0, if bad { 0xffffffff } else { t.on_fill() }, B, AL); }
            if hit.over && self.over == Over::No { ui.tip(&[(format!("PcPiper {new} is here. Your history stays."), 0, false)]); }
            if hit.click { self.over = if self.over == Over::Update { Over::No } else { Over::Update }; }
        }
        if self.over == Over::No && self.guide.is_none() && !self.tips.opened() && cx.menu.is_none() && self.update.news() { self.over = Over::Update; }
        self.taken = whole.w - x + 8.0;
        // As long as the rights are missing it is offered on every page. Windows asks once, and they stay.
        if cfg!(windows) && away(self.lacks) && cx.shot.is_some() && !cx.counted() {
            let wait = cx.flight.contains("shell count"); let say = if wait { "Waiting for Windows…" } else { "Give administrator access" }; let short = whole.w < 1150.0; let w = if short { 40.0 } else { Ui::press_width(say, "shield") }; let at = r(x - w - 12.0, 7.0, w, 32.0); x -= w + 12.0; self.taken += w + 12.0;
            let hit = if short { let hit = ui.spot(id("rights", 0), at, say, 8.0, if wait { t.raise } else { t.main().0 }, if wait { t.raise } else { t.main().1 }); if wait { ui.waits(at.x + 20.0, at.mid(), 18.0); } else { ui.sign("shield", at.x + 12.0, at.y + 8.0, 16.0, t.main().2); } hit.click && !wait } else { ui.press(id("rights", 0), at, say, "shield", if wait { How::Off } else { How::Main }) };
            if hit { cx.count(); } if at.has(ui.mouse) && !wait && self.over == Over::No { ui.tip(&[(if short { "Give administrator access. Windows asks once, after that".into() } else { String::from("Windows asks once. After that") } + "  PcPiper keeps the access.", 0, false), ("Without it, traffic of each app, blocking and packets are missing.".into(), 0, false)]); }
        }
        if cx.paused { let wide = Ui::press_width("Start traffic again", "play"); if ui.press(id("unpause", 0), r(x - wide - 12.0, 7.0, wide, 32.0), "Start traffic again", "play", How::Red) { cx.ask("shell", "open", Request::Pause { on: false }); cx.stale("shell", "wall"); } self.taken += wide + 12.0; }
    }
    /// Drawn after the bar: widened, it may lie on the end of it.
    fn person(&mut self) {
        let (ui, cx) = (&mut self.ui, &mut self.cx); let t = ui.t; let x = self.pill;
        if self.update.there().is_some() { let _ = self.account.button(cx, ""); self.near = false; return; }
        // First the offer of an account, then the profile. Everything about it is below this button and not in the settings.
        if let Some(say) = self.account.button(cx, &self.tips.name) {
            let say = say.as_str(); let linked = self.account.linked(); let on = self.over == Over::Account; let key = id("sign up", 0);
            // Only its sign, until the pointer comes near.
            let wide = Ui::press_width(say, "account") - 30.0; let open = ui.eased(id("sign up wide", 0), if on || self.near { 1.0 } else { 0.0 }); let w = (30.0 + wide * open).round(); let at = r(x - w - 8.0, 7.0, w, 30.0);
            let hit = ui.spot_on(key, at, say, 15.0, if on { t.chosen } else { t.lit() }, t.chosen, on); if self.near != hit.over { self.near = hit.over; ui.again(0.01); } if open > 0.0 { ui.rect(at, thin(t.raise, open), 0, 15.0); } ui.rect(at, 0, t.hair2, 15.0); ui.sign("account", at.x + 7.0, 14.0, 16.0, t.ink); if !linked { ui.dot(at.x + 25.0, 10.0, 6.0, t.rx); } if open > 0.75 { ui.text(r(at.x + 31.0, at.y, w - 32.0, at.h), say, 13.0, thin(t.ink, (open - 0.75) * 4.0), B, AL); }
            if hit.over && !linked && self.over == Over::No { ui.tip(&[("Free, and takes a minute.".into(), 0, false)]); } if hit.click { if !on && !linked { self.account.begin(cx); } self.over = if on { Over::No } else { Over::Account }; }
        } else if self.over == Over::Account && self.account.linked() { self.over = Over::No; cx.say("You are signed in."); }
    }
    /// Floats over the page, on any side of the window.
    fn nav(&mut self) -> R {
        let mut bar = self.bar(); let t = self.ui.t; let (ww, wh) = self.ui.size; let grip = id("grip", 0);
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
        let full: f32 = bar.iter().map(|p| 41.5 + word(*p)).sum::<f32>() + 119.0; let limits = if self.side == 0 { (if crate::texture::is_picture(&self.ground.3) { self.glass + 6.0 } else { 138.0 }, ww - self.taken) } else { (12.0, ww - 12.0) }; let tight = full > limits.1 - limits.0;
        // The name of a page opens while the one before closes, and what marks it goes along.
        let open: HashMap<usize, f32> = bar.iter().map(|p| (*p, ui.eased(id("tab open", *p), if !up && (!tight || *p == self.page) { 1.0 } else { 0.0 }))).collect();
        let width = |p: usize| 37.0 + (4.5 + word(p)).ceil() * if up { 0.0 } else { open[&p] };
        // In a very narrow window the last ones wait under More, so the buttons beside the bar stay free.
        if !up && tight { while bar.len() > 3 && bar.iter().map(|p| width(*p) + 2.0).sum::<f32>() + 109.0 > limits.1 - limits.0 { let i = bar.iter().rposition(|p| *p != self.page).unwrap_or(0); bar.remove(i); } }
        let long: f32 = if up { bar.len() as f32 * 39.0 + 111.0 } else { bar.iter().map(|p| width(*p) + 2.0).sum::<f32>() + 109.0 };
        let at = match self.side {
            0 => { let free = limits.1 - limits.0 - long; r(if free < 0.0 { limits.0 } else { (self.at * ww - long / 2.0).clamp(limits.0, limits.0 + free) }, 12.0, long, 47.0) }
            1 => r((self.at * ww - long / 2.0).clamp(12.0, (ww - long - 12.0).max(12.0)), wh - 59.0, long, 47.0),
            s => r(if s == 2 { 12.0 } else { ww - 59.0 }, (self.at * wh - long / 2.0).clamp(54.0, (wh - long - 12.0).max(54.0)), 47.0, long),
        };
        let at = r(at.x.round(), at.y.round(), at.w.round(), at.h);
        ui.panel(at); if ui.holds(grip) { ui.rect(at, 0, t.soft, 12.0); } ui.cover(id("nav", 0), at);
        let mut p = if up { at.inset(5.0, 6.0) } else { at.inset(6.0, 6.0) };
        let g = if up { p.cut_top(22.0) } else { p.cut_left(22.0) }; let hit = ui.hit_as(grip, g, 2); let c = g.centre(16.0, 16.0); ui.sign("grip", c.x, c.y, 16.0, if hit.over { t.ink } else { t.faint }); if hit.twice { (self.side, self.at) = (0, 0.5); self.held_row = Some(99); }
        self.spots.clear(); let mut go = None; let mut tip = None; let mut lit = p; for i in bar.iter().copied() { if up { let c = lit.cut_top(37.0); lit.cut_top(2.0); if i == self.page { lit = c; break; } } else { let c = lit.cut_left(width(i)); lit.cut_left(2.0); if i == self.page { lit = c; break; } } }
        let along = ui.eased(id("tab lit", self.side), if up { lit.y } else { lit.x } / 100.0) * 100.0; if bar.contains(&self.page) { ui.rect(if up { r(lit.x, along, lit.w, lit.h) } else { r(along, lit.y, lit.w, lit.h) }, t.lit(), 0, 8.0); }
        for i in bar.iter().copied() {
            let on = i == self.page; let c = if up { let c = p.cut_top(37.0); p.cut_top(2.0); c } else { let c = p.cut_left(width(i)); p.cut_left(2.0); c };
            self.spots.insert(i, c); let hit = ui.spot_on(id("tab", i), c, ALL[i].1, 8.0, 0, if on { 0 } else { t.chosen }, on); let ink = if on || hit.over { t.ink } else { t.soft }; let words = !up && open[&i] > 0.4;
            ui.sign(ALL[i].0, c.x + 10.0 + if up { 0.0 } else { open[&i] }, (c.mid() - 8.0).round(), 16.0, if on { t.rx } else { ink }); if words { ui.text(r(c.x + 33.0, c.y, word(i) + 9.0, c.h), ALL[i].1, 14.0, thin(ink, (open[&i] - 0.4) / 0.6), if on { B } else { W }, AL); } else if hit.over { tip = Some(ALL[i].1); }
            if i == LOG && fresh > 0 && !on { let s = if fresh > 99 { "99+".into() } else { fresh.to_string() }; let w = wide(&s, 10.0, N) + 9.0; let b = r(c.right() - w + 2.0, c.y - 3.0, w, 15.0); ui.rect(b, t.fresh, 0, 7.5); ui.text(b, &s, 10.0, t.page, N, AC); }
            if hit.click { go = Some(i); }
        }
        self.spots.insert(BAR, at); self.report.every(&mut self.cx);
        let c = if up { let c = p.cut_top(37.0); p.cut_top(2.0); c } else { let c = p.cut_left(37.0); p.cut_left(2.0); c }; let hit = ui.spot(id("tab report", 0), c, "Report a problem", 8.0, if self.over == Over::Report { t.chosen } else { 0 }, t.chosen); ui.sign("report", c.x + (c.w - 16.0) / 2.0, (c.mid() - 8.0).round(), 16.0, if hit.over { t.ink } else { t.soft });
        // Calm: there is something to send, and nobody has to.
        if self.report.new > 0 { ui.dot(c.right() - 8.0, c.y + 8.0, 7.0, t.good); } if hit.over { tip = Some("Report a problem"); }
        if hit.click { self.over = if self.over == Over::Report { Over::No } else { self.report.open(); Over::Report }; }
        let c = if up { p.cut_top(37.0) } else { p.cut_left(37.0) }; self.spots.insert(MORE, c); let hit = ui.spot(id("tab more", 0), c, "More", 8.0, if self.over == Over::More { t.chosen } else { 0 }, t.chosen); ui.sign("more", c.x + (c.w - 16.0) / 2.0, (c.mid() - 8.0).round(), 16.0, if hit.over { t.ink } else { t.soft });
        if hit.over && self.over == Over::No { tip = Some("Order, search and more"); } if let Some(s) = tip { ui.tip(&[(s.into(), 0, false)]); }
        if hit.click { self.over = if self.over == Over::More { Over::No } else { Over::More }; } if let Some(i) = go { self.turn(i); } at
    }
    /// Beside the button in the bar.
    fn report_panel(&mut self, nav: R) {
        let ui = &mut self.ui; let key = id("report high", 0); let (ww, wh) = ui.size; let h = ui.tall(key, 430.0).min(wh - 16.0); let w = 420.0;
        let (x, y) = match self.side { 0 => (nav.right() - w, nav.low() + 8.0), 1 => (nav.right() - w, nav.y - h - 8.0), 2 => (nav.right() + 8.0, nav.low() - h), _ => (nav.x - w - 8.0, nav.low() - h) }; let at = r(x.clamp(8.0, ww - w - 8.0), y.clamp(8.0, (wh - h - 8.0).max(8.0)), w, h);
        ui.layer(at); ui.sheet(at); ui.cover(id("report", 0), at); let (h, end) = self.report.sheet(ui, &mut self.cx, at); ui.set_tall(key, h.ceil()); ui.close(); if end { self.over = Over::No; }
    }
    fn more_panel(&mut self, nav: R) {
        let (ui, cx) = (&mut self.ui, &mut self.cx); let t = ui.t; let (ww, wh) = ui.size; let n = self.order.len() as f32; let each = ((wh - nav.low().min(80.0) - 166.0) / n).min(38.0).floor(); let h = n * each + 150.0;
        let at = match self.side { 0 => r(nav.right() - 350.0, nav.low() + 8.0, 350.0, h), 1 => r(nav.right() - 350.0, nav.y - h - 8.0, 350.0, h), 2 => r(nav.right() + 8.0, nav.low() - h, 350.0, h), _ => r(nav.x - 358.0, nav.low() - h, 350.0, h) };
        let at = r(at.x.clamp(8.0, ww - 358.0), at.y.clamp(8.0, (wh - h - 8.0).max(8.0)), at.w, at.h.min(wh - 16.0));
        ui.layer(at); ui.sheet(at); ui.cover(id("more", 0), at); let first = self.order.iter().find(|p| self.pinned.contains(p)).copied();
        let (mut go, mut keep) = (None, false); let mut p = at.inset(8.0, 8.0);
        for (k, i) in self.order.clone().into_iter().enumerate() {
            let c = p.cut_top(each); let grip = id("order", i); let is = self.pinned.contains(&i);
            if ui.holds(grip) { let to = (((ui.mouse.1 - at.y - 8.0) / each).floor().max(0.0) as usize).min(self.order.len() - 1); if to != k { self.order.remove(k); self.order.insert(to, i); keep = true; } ui.rect(c, t.raise, t.hair2, 8.0); }
            let hit = ui.spot(id("more go", i), r(c.x + 30.0, c.y, c.w - 74.0, c.h), ALL[i].1, 8.0, 0, t.raise); if hit.click { go = Some(i); }
            let g = ui.hit_as(grip, r(c.x, c.y, 30.0, c.h), 2); ui.sign("grip", c.x + 8.0, c.mid() - 8.0, 16.0, if g.over { t.ink } else { t.faint });
            let ink = if is { t.ink } else { t.soft }; ui.sign(ALL[i].0, c.x + 42.0, c.mid() - 9.0, 18.0, ink); ui.text(r(c.x + 74.0, c.y, 120.0, c.h), ALL[i].1, 14.0, ink, B, AL); if Some(i) == first { ui.text(r(c.right() - 160.0, c.y, 110.0, c.h), "Opens first", 12.0, t.faint, W, AR); } if hit.over { ui.tip(&[(ALL[i].2.into(), 0, false)]); }
            let b = r(c.right() - 40.0, c.mid() - 15.0, 34.0, 30.0); if ui.spot_on(id("pin", i), b, "Keep it in the bar", 7.0, if is { t.lit() } else { 0 }, t.chosen, is).click { if is { if self.pinned.len() > 1 { self.pinned.retain(|p| *p != i); } } else { self.pinned.push(i); } keep = true; } ui.sign("pin", b.x + 9.0, b.y + 7.0, 16.0, if is { t.ink } else { t.faint });
        }
        let c = p.cut_top(46.0); ui.line(c.x + 8.0, c.y + 3.0, c.w - 16.0); let b = r(c.x, c.y + 8.0, c.w, 38.0); let find = ui.spot(id("search", 0), b, "Search everything", 8.0, 0, t.raise).click; ui.sign("find", b.x + 12.0, b.mid() - 8.0, 16.0, t.soft); ui.word(r(b.x + 42.0, b.y, 200.0, b.h), "Search everything", 14.0, t.ink); ui.num(r(b.right() - 80.0, b.y, 68.0, b.h), "Ctrl K", 12.0, t.soft);
        let b = p.cut_top(38.0); let tour = ui.spot(id("tour again", 0), b, "Show me around", 8.0, 0, t.raise).click; ui.sign("play", b.x + 12.0, b.mid() - 8.0, 16.0, t.soft); ui.word(r(b.x + 42.0, b.y, 200.0, b.h), "Show me around", 14.0, t.ink);
        let c = p.cut_top(42.0); ui.word(r(c.x + 12.0, c.y + 4.0, c.w - 20.0, 18.0), "Your history never leaves this computer.", 12.0, t.faint); ui.word(r(c.x + 12.0, c.y + 21.0, c.w - 20.0, 18.0), "It lies in a folder of its own.", 12.0, t.faint);
        ui.close(); if keep { let l = |v: &[usize]| v.iter().map(|p| ALL[*p].0).collect::<Vec<_>>(); cx.save("bar", &json!({ "order": l(&self.order), "pinned": l(&self.pinned), "short": true })); }
        if let Some(i) = go { self.turn(i); } if tour { self.over = Over::No; self.guide = Some((0, 0.0)); } if find { self.key("k", true, false); }
    }
    /// Pages that say little without administrator rights. The part that has them may still be starting, so the question comes only when it stays away:
    /// one that goes by itself before it can be read helps nobody.
    fn shut(&self) -> bool { cfg!(windows) && away(self.lacks) && matches!(self.page, 0 | 1 | 3 | 5 | 6 | PACKETS) && !self.without && self.cx.shot.is_some() && !self.cx.counted() }
    /// Takes the picture of the page and makes it soft. True: it is a new one.
    fn shadow(&mut self, w: &BigWindow) -> bool {
        let (ww, wh) = self.ui.size; let key = (self.page, ww as i32, wh as i32, self.ui.t.page); if self.behind.as_ref().is_some_and(|b| b.0 == key) { return false; }
        if self.behind.take().is_some() { return true; } let room = self.room(); use slint::ComponentHandle; w.set_page(if self.begins() { -1 } else { self.page as i32 }); let Ok(b) = w.window().take_snapshot() else { self.behind = Some((key, Image::default())); return true; }; self.behind = Some((key, soften(&b, [room.x, room.y, room.w, room.h].map(|v| v / ww * b.width() as f32), self.ui.t.panel))); true
    }
    fn gate(&mut self, room: R) {
        let Some((key, pic)) = self.behind.clone() else { return }; let (ui, cx) = (&mut self.ui, &mut self.cx); let t = ui.t; ui.still_fields(0); ui.layer(room); ui.cover(id("gate", 0), room); let p = ui.kept(id("gate picture", 0), id("", key), |_| pic); ui.rect(room, t.panel, 0, 12.0); ui.picture(room.inset(1.0, 1.0), p, false, 0); ui.rect(room, 0, t.hair2, 12.0);
        let c = room.centre(500.0f32.min(room.w - 30.0), 272.0); ui.sheet(c); let mut p = c.inset(28.0, 24.0); ui.sign("shield", p.x, p.y, 26.0, t.ink); p.cut_top(40.0); let h = p.cut_top(30.0); ui.text(h, "This page needs administrator access", 19.0, t.ink, B, AL); p.cut_top(4.0);
        let h = ui.para(r(p.x, p.y, p.w, 0.0), match self.page { 5 => "Windows lets only an administrator block an app.", 6 => "Windows lets only an administrator start a tunnel, and close connections that go around it.", PACKETS => "Windows shows packets only to an administrator.", _ => "Windows tells only an administrator which app sends and receives how much, and which names it asked for." }, 14.0, t.soft); p.cut_top(h + 6.0); ui.word(p.cut_top(22.0), "Windows asks for it once, not at every start.", 14.0, t.soft); p.cut_top(16.0);
        let b = p.cut_top(40.0); if ui.press(id("gate yes", 0), r(b.x, b.y, 220.0, 38.0), "Allow as administrator", "", How::Main) { cx.count(); }
        let say = "Continue without administrator access"; let w = wide(say, 11.0, W) + 2.0; let b = r(p.x, p.y + 12.0, w, 16.0); let hit = ui.hit(id("gate no", 0), b); ui.word(b, say, 11.0, if hit.over { t.soft } else { t.faint }); ui.rect(r(b.x, b.low() - 1.0, w - 2.0, 1.0), t.hair2, 0, 0.0); if hit.click { self.without = true; } ui.close();
    }
    /// Everything that can be set, with the look beside it.
    fn settings(&mut self, at: R) {
        // Each card is as high as it needs, and they stand in columns, so no place is left empty.
        let n = if at.w > 1560.0 && self.page != OVERLAY { 3 } else if at.w > 880.0 { 2 } else { 1 }; let gap = 12.0; let w = ((at.w - gap * (n as f32 - 1.0)) / n as f32).floor(); let all = id("settings", self.page); let tall = id("settings high", self.page);
        let inside = self.ui.tall(tall, at.h); let p = self.ui.open_list(all, r(at.x, at.y, at.w + 11.0, at.h), inside); let mut low = [p.y; 3];
        let cards: &[(&str, [usize; 3])] = if self.page == THEME { &[("look", [0, 0, 0]), ("lines", [0, 1, 1]), ("graphs", [0, 1, 2])] } else if self.page == OVERLAY { &[("preview", [0, 0, 0]), ("small", [0, 0, 0]), ("shown", [0, 1, 1])] } else if self.update.there().is_some() { &[("own", [0, 0, 0]), ("general", [0, 0, 0]), ("storage", [0, 1, 1]), ("update", [0, 0, 0]), ("place", [0, 1, 1]), ("ai", [0, 1, 2]), ("asks", [0, 0, 2]), ("ready", [0, 0, 2])] } else { &[("general", [0, 0, 0]), ("storage", [0, 1, 1]), ("update", [0, 0, 0]), ("place", [0, 1, 1]), ("ai", [0, 1, 2]), ("asks", [0, 0, 2]), ("ready", [0, 0, 2])] };
        // The cards about the look reach down to the lower edge together: what is to be seen in them grows with the window.
        let part_of = |card: &str| ["", "look", "small", "lines", "shown", "graphs", "preview"].iter().position(|n| *n == card); let of = |c: usize| cards.iter().filter(move |x| x.1[n - 1] == c).filter_map(|x| part_of(x.0)).collect::<Vec<_>>();
        let full = |me: &Shell, c: usize| of(c).iter().map(|q| me.looks_high(*q) + 8.0 + gap).sum::<f32>() - gap; let deep = (0..n).map(|c| full(self, c)).fold(at.h - 1.0, f32::max);
        for (card, col) in cards {
            let card = *card; let c = col[n - 1]; let (x, y) = (p.x + c as f32 * (w + gap), low[c]);
            let h = if let Some(part) = part_of(card) {
                // A picture takes most of what is left; without one they share it.
                let l = of(c); let more = if n == 1 { 0.0 } else { deep - full(self, c) }; let share = if l.contains(&6) { more * if part == 6 { 0.75 } else { 0.25 } } else { more / l.len() as f32 };
                let h = self.looks_high(part) + 8.0 + share; self.ui.panel(r(x, y, w, h)); self.looks(r(x + 4.0, y + 4.0, w - 8.0, h - 8.0), part, share); h } else {
                let (ui, cx) = (&mut self.ui, &mut self.cx); let (general, ai, update, over) = (&mut self.general, &mut self.ai, &mut self.update, &mut self.over); let (report, tips) = (&mut self.report, &mut self.tips); let account = &mut self.account; let ready = &mut self.ready;
                pages::card(ui, card, x, y, w, |ui, p| match card { "own" => if pages::own(ui, cx, p, account, &tips.name) { *over = Over::Account; }, "general" => general.draw(ui, cx, p, report, tips), "place" => general.place(ui, cx, p), "storage" => general.storage(ui, cx, p), "ai" => ai.draw(ui, cx, p), "ready" => ready.card(ui, cx, p), "update" => if update.card(ui, cx, p) { *over = Over::Update; }, _ => general.asks(ui, cx, p) })
            };
            low[c] += h + gap;
        }
        self.ui.set_tall(tall, low.iter().fold(0.0, |a: f32, b| a.max(*b)) - p.y - gap); self.ui.shut_list();
    }
    /// Below the button for a new version.
    fn update_panel(&mut self) {
        let ui = &mut self.ui; let key = id("update high", 0); let h = ui.tall(key, 260.0); let w = 480f32.min(ui.size.0 - 28.0); let at = r(ui.size.0 - w - 14.0, 50.0, w, h); ui.layer(at); ui.sheet(at); ui.cover(id("update", 0), at); let h = self.update.sheet(ui, &mut self.cx, at); ui.set_tall(key, h.ceil()); ui.close();
    }
    /// Below the button to sign up: the account, the name, and what comes with both.
    fn account_panel(&mut self) {
        let ui = &mut self.ui; let key = id("account high", 0); let h = ui.tall(key, 330.0).min(ui.size.1 - 64.0); let at = r(ui.size.0 - 474.0, 50.0, 460.0, h); ui.layer(at); ui.sheet(at); ui.cover(id("account", 0), at); let mut p = at.inset(22.0, 17.0); p.h = 1e6; self.account.draw(ui, &mut self.cx, &mut p, &mut self.tips); ui.set_tall(key, (p.y - at.y + 16.0).ceil()); ui.close(); if self.tips.opened() { self.over = Over::No; }
    }
    fn looks_high(&self, part: usize) -> f32 { if self.looks_tall[part] > 0.0 { self.looks_tall[part] } else { 560.0 } }
    /// `part`: 1 the theme and the ground, 2 how the overlay looks, 3 the colours of graphs, 4 what the overlay shows, 5 how graphs are drawn, 6 how the overlay looks now.
    /// The theme, the colours, how graphs are drawn, and what the small window shows.
    fn looks(&mut self, room: R, part: usize, more: f32) {
        let front = self.recorder["front"][0].as_u64().map(|p| (p as u32, self.recorder["front"][1] == true));
        const MINI: [(&str, &str, &str); 18] = [("speed", "Speeds", "speed"), ("line", "Traffic chart", "traffic"), ("fps", "FPS", "screen"), ("low", "1% low", "screen"), ("ping", "Ping", "wifi"), ("cpu", "Processor", "system"), ("ram", "Memory", "ram"), ("gpu", "Graphics", "gpu"), ("vram", "Video memory", "chip"), ("clock", "Graphics MHz", "gpu"), ("heat", "Graphics heat", "heat"), ("power", "Graphics power", "power"), ("fan", "Graphics fan", "wheel"), ("disks", "Disk heat", "heat"), ("io", "Disk speed", "disk"), ("time", "Time", "clock"), ("app", "Busiest app", "apps"), ("rec", "Record button", "record")];
        let now = |cx: &Cx| cx.shot.as_ref().map(|s| { let counted = cx.counted(); let l = together(s); let b = l.iter().map(|a| (a, if counted { a.rx + a.tx } else { a.v[0] })).max_by(|a, b| a.1.total_cmp(&b.1)); small::numbers(s, b.map_or(Default::default(), |(a, v)| (a.title.clone(), if counted { rate(v) } else { percent(v) })), front) }).unwrap_or_default();
        const NAMES: [&str; 12] = ["Ash", "Coal", "Black", "Cocoa", "Moss", "Plum", "Paper", "Sand", "Mint", "Rose", "Cloud", "Lilac"];
        // `more` is spread over all that is asked for with `g`: it grows with the window.
        let bends = self.looks_bend[part]; let z = if bends > 0.0 { 1.0 + more / bends } else { 1.0 }; let bend = std::cell::Cell::new(0.0f32); let g = |h: f32| { bend.set(bend.get() + h); h * z };
        let inside = self.looks_high(part) + more; let (ui, cx) = (&mut self.ui, &mut self.cx); let t = ui.t; let line = self.mini.iter().any(|m| m == "line");
        let ramped = RAMPS.iter().any(|q| q.name == cx.look.pair || cx.look.own.values().any(|v| v == q.name));
        let (mut look, mut own, mut mini, was) = (cx.look.clone(), self.mini_graph.clone(), None, cx.look.clone());
        // Whoever chooses a theme or colours for all wants to see them: what was chosen for a part before gives way.
        let (mut dressed, mut coloured) = (false, false);
        let tall;
        let p = r(room.x, room.y, room.w, inside);
        {
            let top = p.y; let mut p = p.inset(18.0, 14.0); p.h = 1e6; let head = |ui: &mut Ui, p: &mut R, s: &str| { let c = p.cut_top(30.0); ui.text(c, s, 14.0, t.ink, B, AL); };
            let choose = |ui: &mut Ui, p: &mut R, name: &str, o: &[&str], v: Option<usize>| { let mut c = p.cut_top(44.0); ui.word(c, name, 14.0, t.ink); ui.pick_r(name, &mut r(c.x, c.y, c.w + 0.0, c.h).clone(), o, v.unwrap_or(9)).inspect(|_| { c.cut_top(0.0); }) };
            let at = |k: Kind| KINDS.iter().position(|x| *x == k); const O: [&str; 3] = ["Line", "Bars", "Dots"];
            if part == 1 {
            { let c = p.cut_top(34.0); ui.text(r(c.x, c.y, 200.0, 28.0), "Theme", 14.0, t.ink, B, AL); let sure = self.sure.0 == -1 && self.sure.1 > cx.now; let say = if sure { "Really reset?" } else { "Reset" }; let w = Ui::press_width(say, ""); if ui.press(id("reset look", 0), r(c.right() - w, c.y - 2.0, w, 30.0), say, "", if sure { How::Red } else { How::Plain }) { if sure { self.sure = (0, 0.0); look = look.reset(); own["pair"] = json!(""); own["kind"] = json!("bars"); ui.kinds.clear(); ui.rekind = true; self.offers = None; } else { self.sure = (-1, cx.now + 4.0); } } if sure { ui.again(4.0); } } let high = 74.0 * z;
            for (group, name) in [(true, "Dark"), (false, "Light")] { ui.word(p.cut_top(24.0), name, 12.5, t.soft); let c = p.cut_top(g(74.0) + 2.0);
            for (i, th) in THEMES.iter().enumerate().filter(|x| x.1.1 == group) {
                let b = r(c.x, c.y, c.w, high - 4.0).col(i % 6, 6, 6.0); let on = look.theme() == th.0; let dark = th.1; let [page, panel, .., edge] = [th.2[0], th.2[1], th.2[2], th.2[5]]; let (_, pair) = crate::look::colours(th.0, &look.pair, "");
                if ui.spot_on(id("theme", i), b, NAMES[i], 9.0, if on { t.lit() } else { 0 }, t.raise, on).click { dressed = true; look.is_dark = dark; if dark { look.dark = th.0.into(); } else { look.light = th.0.into(); } }
                let s = r(b.x + 4.0, b.y + 4.0, b.w - 8.0, high - 32.0); ui.rect(s, 0xff00_0000 | page, if on { t.ink } else { 0xff00_0000 | edge }, 6.0); let q = s.inset(5.0, 5.0); ui.rect(q, 0xff00_0000 | panel, 0xff00_0000 | edge, 4.0);
                for (k, h) in [11.0, 18.0, 8.0, 22.0, 14.0].into_iter().enumerate() { let h = h * (q.h - 8.0) / 24.0; let w = (q.w - 7.0) / 5.0; ui.rect(r(q.x + 4.5 + k as f32 * w, q.low() - 4.0 - h, w - 2.0, h), 0xff00_0000 | if k < 3 { pair.rx } else { pair.tx }, 0, 1.0); }
                ui.text(r(b.x, b.low() - 23.0, b.w, 20.0), NAMES[i], 12.0, if on { t.ink } else { t.soft }, W, AC);
            }
            }
            // One colour is enough for a theme of one's own; the others follow from it.
            { let mine = look::own_theme(look.theme()); let mut c = p.cut_top(42.0); ui.text(r(c.x, c.y, 80.0, c.h), "Custom", 12.5, if mine.is_some() { t.ink } else { t.soft }, W, AL); let mut new = typed(ui, &mut self.hexes, "theme", c.cut_right(112.0).inset(0.0, 5.0), mine);
              new = swatches(ui, &mut p, "theme colour", mine, look.is_dark, true, g(108.0) / 4.0).or(new); if let Some(v) = new { dressed = true; let name = format!("#{v:06x}"); look.is_dark = look::is_dark(&name); if look.is_dark { look.dark = name; } else { look.light = name; } } }
            if dressed && look.ground().starts_with(crate::texture::PLAIN) { look.set_ground(crate::texture::PLAIN.into()); self.hexes.remove("ground"); ui.put(id("hex", "ground"), ""); }
            {
                use crate::texture::{self, GLASS, GROUNDS, OWN, PLAIN, SHOWS}; let ground = look.ground().to_string(); let now = if ground.starts_with(OWN) { 1 } else if ground.starts_with(PLAIN) { 2 } else { 0 }; let shows = self.offers.unwrap_or(now);
                let mut c = p.cut_top(44.0); ui.text(r(c.x, c.y, c.w, 36.0), "Background", 14.0, t.ink, B, AL); if let Some(i) = ui.pick_r("grounds", &mut r(c.x, c.y, c.w, 36.0), &["Pattern", "Picture", "Plain"], shows) { self.offers = Some(i); } if cx.light() { ui.word(r(c.x + 92.0, c.y, 80.0, 36.0), "resting", 12.5, t.soft); if r(c.x, c.y, 170.0, 36.0).has(ui.mouse) { ui.tip(&[("Performance mode shows a plain one. It is in the settings.".into(), 0, false)]); } } c.cut_top(0.0);
                match shows {
                    0 => { let c = p.cut_top(g(GROUNDS.len().div_ceil(4) as f32 * 60.0) + 4.0); let high = 60.0 * z; for (i, (g, name)) in GROUNDS.iter().enumerate() {
                        let b = r(c.x, c.y + (i / 4) as f32 * high, c.w, high - 4.0).col(i % 4, 4, 8.0); let on = ground == *g; if ui.spot_on(id("ground", i), b, name, 9.0, if on { t.lit() } else { 0 }, t.raise, on).click { look.set_ground((*g).into()); }
                        let at = r(b.x + 4.0, b.y + 4.0, b.w - 8.0, high - 30.0); let pic = ui.kept(id("ground look", i), id("", (t.page, t.ink, at.w as i32, at.h as i32)), |k| texture::sample(&t, g, at.w, at.h, k)); ui.picture(at, pic, true, 0); ui.rect(at, 0, if on { t.soft } else { t.hair2 }, 0.0);
                        ui.text(r(b.x, b.low() - 21.0, b.w, 19.0), name, 12.0, if on { t.ink } else { t.soft }, W, AC);
                    } }
                    // The pictures that were taken in, all of them, until they are deleted.
                    1 => {
                        cx.every("shell", "grounds", 1e9, || Job::Tool(json!({ "ground": "list" }))); let l = texture::small(); let rows = (l.len() + 1).div_ceil(4); let c = p.cut_top(g(rows as f32 * 66.0) + 2.0); let high = 66.0 * z.min(2.2); let waits = cx.waits("shell", "grounds");
                        for i in 0..=l.len() {
                            let b = r(c.x, c.y + (i / 4) as f32 * high, c.w, high - 8.0).col(i % 4, 4, 8.0);
                            let Some(n) = l.get(i).copied() else { let hit = ui.spot(id("own ground", 0), b, "Add a picture", 9.0, 0, t.raise); ui.rect(b, 0, t.hair2, 9.0); if self.picking || waits { ui.waits(b.x + b.w / 2.0, b.mid(), 20.0); } else { ui.sign("plus", b.x + b.w / 2.0 - 8.0, b.mid() - 18.0, 16.0, t.ink); ui.text(r(b.x, b.mid() + 3.0, b.w, 19.0), "Add", 12.0, t.soft, W, AC); } if hit.click && !self.picking { self.picking = true; ui.again(0.0); cx.job("shell", "ground", Job::Tool(json!({ "ground": "choose" }))); } continue };
                            let on = texture::number(&ground) == Some(n); let hit = ui.spot_on(id("own picture", n), b, &format!("Picture {}", i + 1), 9.0, if on { t.lit() } else { 0 }, t.raise, on); let pic = ui.kept(id("own small", n), 1, |_| texture::small_of(n)); let at = b.inset(4.0, 4.0); ui.picture(at, pic, false, 0); ui.rect(at, 0, if on { t.ink } else { t.hair2 }, 0.0);
                            let sure = self.sure.0 == n && self.sure.1 > cx.now; if sure { let q = r(at.x, at.mid() - 14.0, at.w, 28.0); if ui.press(id("own away yes", n), q.inset(4.0, 0.0), "Delete", "", How::Red) { self.sure = (0, 0.0); texture::drop_small(n); cx.job("shell", "ground", Job::Tool(json!({ "ground": { "drop": n } }))); for g in &mut look.grounds { if texture::number(g) == Some(n) { *g = "terraces".into(); } } } ui.again(1.0); continue; }
                            if on || b.has(ui.mouse) { let x = r(at.right() - 21.0, at.y + 3.0, 18.0, 18.0); if ui.spot(id("own away", n), x, "Delete this picture", 9.0, 0xcc00_0000, 0xffc4_2b3a).click { self.sure = (n, cx.now + 4.0); } ui.sign("close", x.x + 4.0, x.y + 4.0, 10.0, 0xffff_ffff); }
                            if hit.click { let much = if now == 1 { SHOWS.iter().find(|s| ground.ends_with(s.0)) } else { None }.map_or("half", |s| s.0); look.set_ground(format!("{OWN}{n} {much}")); }
                        }
                        if now == 1 { let mut c = p.cut_top(44.0); ui.word(c, "How much of it shows", 14.0, t.ink); let at = SHOWS.iter().position(|s| ground.ends_with(s.0)).unwrap_or(1); if let Some(i) = ui.pick_r("own much", &mut c, &SHOWS.map(|s| s.1), at) { look.set_ground(format!("{OWN}{} {}", texture::number(&ground).unwrap_or(0), SHOWS[i].0)); } }
                    }
                    _ => {
                        let chosen = ground.strip_prefix(PLAIN).and_then(crate::look::hex); let mut c = p.cut_top(44.0); let b = c.cut_left(164.0); let b = r(b.x, b.y + 4.0, 154.0, 32.0); let on = ground.trim() == PLAIN; if ui.spot_on(id("plain", 0), b, "The colour of the theme", 8.0, if on { t.lit() } else { 0 }, t.raise, on).click { look.set_ground(PLAIN.into()); } ui.rect(b, 0, if on { t.soft } else { t.hair2 }, 8.0); ui.rect(r(b.x + 8.0, b.y + 8.0, 16.0, 16.0), 0xff00_0000 | look::tones(look.theme())[0], t.hair2, 4.0); ui.text(r(b.x + 32.0, b.y, b.w, b.h), "As the theme", 13.0, t.ink, W, AL);
                        if let Some(v) = typed(ui, &mut self.hexes, "ground", r(c.right() - 120.0, c.y + 3.0, 120.0, 34.0), chosen) { look.set_ground(format!("{PLAIN} #{v:06x}")); }
                        if let Some(v) = swatches(ui, &mut p, "ground colour", chosen, look.is_dark, true, g(108.0) / 4.0) { look.set_ground(format!("{PLAIN} #{v:06x}")); }
                        if chosen.is_some_and(|c| texture::fitted(&t, &format!("{PLAIN} #{c:06x}")) != c) { ui.word(p.cut_top(22.0), if look.is_dark { "It is shown darker, so words stay easy to read." } else { "It is shown lighter, so words stay easy to read." }, 12.5, t.soft); }
                    }
                }
                let mut c = p.cut_top(44.0); ui.word(c, "Panels", 14.0, t.ink); if let Some(i) = ui.pick_r("glass", &mut c, &GLASS.map(|g| g.1), GLASS.iter().position(|g| g.0 == look.glass).unwrap_or(1)) { look.glass = GLASS[i].0.into(); } p.cut_top(6.0);
            }
            } if part == 3 {
            head(ui, &mut p, "Colours, received and sent"); if let Some(v) = palette(ui, &mut p, "pair", &look.pair, look.is_dark, false) { look.pair = v; coloured = true; }
            if let Some(v) = look::own_pair(&look.pair) { if let Some(v) = two(ui, &mut p, &mut self.hexes, &mut self.own_side, "own", v, look.is_dark) { look.pair = v; coloured = true; } }
            let across = 4; let high = 70.0 * z; let c = p.cut_top(g(RAMPS.len().div_ceil(across) as f32 * 70.0) + 2.0);
            for (i, q) in RAMPS.iter().enumerate() {
                let b = r(c.x, c.y + (i / across) as f32 * high, c.w, high - 6.0).col(i % across, across, 8.0); let on = look.pair == q.name; let name = format!("{}{}", q.name[..1].to_uppercase(), &q.name[1..]);
                if ui.spot_on(id("ramp", i), b, &name, 9.0, if on { t.lit() } else { 0 }, t.raise, on).click { look.pair = q.name.into(); coloured = true; } if on { ui.rect(b, 0, t.soft, 9.0); }
                let theme = look.theme().to_string(); let line = look.line.clone(); let at = r(b.x + 7.0, b.y + 5.0, b.w - 14.0, high - 33.0);
                let pic = ui.kept(id("ramp line", i), id("", (&theme, &line, at.w as i32, at.h as i32)), |k| { let v: Vec<[f64; 2]> = (0..=70).map(|n| { let x = n as f64 / 70.0 * std::f64::consts::TAU; [1.2 - (x * 1.5).cos() * 0.75 + (x * 0.5).sin() * 0.35, 0.55 + (x * 1.5 - 0.6).cos() * 0.35] }).collect(); let mut c = look::colours(&theme, q.name, &line).1; c.line = look::colours(&theme, q.name, "").0[1]; crate::chart::wave(&v, (at.w, at.h), k, Kind::Line, c) });
                ui.picture(at, pic, true, 0); ui.text(r(b.x, b.low() - 21.0, b.w, 19.0), &name, 12.0, if on { t.ink } else { t.soft }, W, AC);
            }
            if coloured { look.own.clear(); }
            // Each kind of graph may have colours of its own.
            {
                head(ui, &mut p, "Colours of one kind of graph"); let high = 62.0; let c = p.cut_top(high);
                for (i, (key, name, sign)) in look::PARTS.iter().enumerate() {
                    let b = r(c.x, c.y, c.w, high - 8.0).col(i, 6, 6.0); let big = 18.0; let top = b.mid() - (big + 18.0) / 2.0; let on = self.part == i; if ui.spot_on(id("part", i), b, name, 9.0, if on { t.lit() } else { 0 }, t.raise, on).click { self.part = i; } ui.rect(b, 0, if on { t.soft } else { t.hair }, 9.0); ui.sign(sign, b.x + (b.w - big) / 2.0, top, big, t.ink);
                    let q = look::colours(look.theme(), look.pair_of(i), "").1; if look.own.contains_key(*key) { ui.rect(r(b.x + b.w / 2.0 - 13.0, top + big + 10.0, 12.0, 8.0), 0xff00_0000 | q.rx, 0, 3.0); ui.rect(r(b.x + b.w / 2.0 + 1.0, top + big + 10.0, 12.0, 8.0), 0xff00_0000 | q.tx, 0, 3.0); } else { ui.rect(r(b.x + b.w / 2.0 - 4.0, top + big + 12.0, 8.0, 3.0), t.hair2, 0, 1.5); }
                }
                let (key, name, _) = look::PARTS[self.part]; let mine = look.own.get(key).cloned().unwrap_or_default(); let c = p.cut_top(26.0); ui.word(c, name, 13.0, t.soft);
                if let Some(v) = palette(ui, &mut p, "part", &mine, look.is_dark, true) { if v.is_empty() { look.own.remove(key); } else { look.own.insert(key.into(), v); } } p.cut_top(8.0);
            }
            } if part == 5 { head(ui, &mut p, "Graphs");
            let wave = |n: usize, far: f64| -> Vec<[f64; 2]> { (0..n).map(|i| { let x = i as f64 / n as f64 * std::f64::consts::TAU + far; [1.5 + (x * 1.7).sin() * 0.7 + (x * 4.3).sin() * 0.4 + (x * 9.1).cos() * 0.16, 0.7 + (x * 1.2 + 1.0).cos() * 0.3 + (x * 5.0).sin() * 0.17] }).collect() };
            if let Some(i) = choose(ui, &mut p, "Large graph", &O, at(look.graph)) { look.graph = KINDS[i]; }
            { let c = p.cut_top(g(110.0) + 8.0); let c = r(c.x, c.y + 2.0, c.w, c.h - 12.0); ui.rect(c, t.inner(), t.hair, 9.0); ui.wave(id("large example", 0), c.inset(8.0, 8.0), &wave(if look.graph == Kind::Line { 120 } else { 60 }, 0.0), look.graph); }
            if let Some(i) = choose(ui, &mut p, "Small charts", &O, at(look.small)) { look.small = KINDS[i]; }
            { let c = p.cut_top(g(56.0) + 8.0); let c = r(c.x, c.y + 2.0, c.w, c.h - 12.0); for i in 0..3 { let b = c.col(i, 3, 8.0); ui.rect(b, t.inner(), t.hair, 9.0); ui.text(r(b.x + 10.0, b.y + 5.0, b.w - 20.0, 18.0), look::PARTS[i].1, 12.0, t.soft, W, AL); let q = r(b.x + 8.0, b.y + 24.0, b.w - 16.0, b.h - 30.0); if q.h > 6.0 { let v: Vec<[f64; 2]> = wave(if look.small == Kind::Line { 110 } else { 30 }, i as f64 * 2.3).into_iter().map(|v| if i == 0 { v } else { [v[0], 0.0] }).collect(); let c = look::colours(look.theme(), look.pair_of(i), &look.line).1; let kind = look.small; let pic = ui.kept(id("small example", i), id("", (look.theme(), look.pair_of(i), &look.line, kind as u8, q.w as i32, q.h as i32)), |k| crate::chart::wave(&v, (q.w, q.h), k, kind, c)); ui.picture(q, pic, true, 0); } } }
            if ramped { if let Some(i) = choose(ui, &mut p, "Line colours change with", &["Height", "Time"], Some(usize::from(look.line != "height"))) { look.line = ["height", ""][i].into(); } }
            if let Some(i) = choose(ui, &mut p, "Lines", &["Thin", "Normal", "Thick"], Some(match look.thick.as_str() { "thin" => 0, "thick" => 2, _ => 1 })) { look.thick = ["thin", "", "thick"][i].into(); }
            if let Some(i) = choose(ui, &mut p, "Motion", &["On", "Off"], Some(usize::from(!look.moves))) { look.moves = i == 0; }
            } if part == 2 {
            let c = p.cut_top(44.0); ui.word(c, "Comes when PcPiper is closed or minimized", 14.0, t.ink); if ui.toggle(id("overlay too", 0), c.right(), c.mid(), self.overlay, true, "Overlay") { self.overlay = !self.overlay; cx.save("overlay", &json!(self.overlay)); }
            if small::GLASS {
                let back = own["back"].as_str().unwrap_or("frost").to_string(); if let Some(i) = choose(ui, &mut p, "Its background", &small::BACKS.map(|b| b.1), small::BACKS.iter().position(|b| b.0 == back)) { own["back"] = json!(small::BACKS[i].0); }
                if back != "solid" { let much = own["much"].as_f64().unwrap_or(small::MUCH as f64 * 100.0).clamp(small::LEAST as f64 * 100.0, 100.0); let mut c = p.cut_top(44.0); ui.word(c, "Opacity", 14.0, t.ink); let n = c.cut_right(48.0); ui.num(n, &percent(much), 13.0, t.ink); if let Some(v) = ui.slide(id("overlay much", 0), c.cut_right(190.0), (much / 100.0 - small::LEAST as f64) / (1.0 - small::LEAST as f64), true, "Opacity") { own["much"] = json!(((v * (1.0 - small::LEAST as f64) + small::LEAST as f64) * 100.0).round()); } }
            }
            if small::there("rec") {
                let rec = &self.recorder; let on = rec["on"] == true; let ready = rec["name"].is_string(); let mut c = p.cut_top(54.0); if ui.press_r(id("record go", 0), &mut c, if on { "Stop recording" } else { "Record" }, "record", if !ready || rec["busy"] == true { How::Off } else if on { How::Red } else { How::Plain }) { cx.job("shell", "recorder", Job::Tool(json!({ "recorder": "go" }))); }
                if ready && ui.press_r(id("record folder", 0), &mut c, "Films", "folder", How::Plain) { menu::quiet(cx, Job::Tool(json!({ "recorder": "folder" }))); } ui.word(r(c.x, c.y + 7.0, c.w, 20.0), "Record the screen", 14.0, t.ink);
                let error = rec["error"].as_str().filter(|e| !e.is_empty()); let say = match (error, rec["name"].as_str()) { (Some(e), _) => e.to_string(), (_, Some(n)) => format!("With {n}, by {}", rec["keys"].as_str().unwrap_or("")), _ if rec.is_null() => String::new(), _ => "Turn on the overlay of NVIDIA or AMD, or captures in Windows".into() }; ui.word(r(c.x, c.y + 28.0, c.w, 18.0), &say, 12.5, if error.is_some() { t.fresh } else { t.soft });
            }
            { let chosen = own["colour"].as_str().and_then(look::hex); let mut c = p.cut_top(44.0); ui.word(c, "Its colour", 14.0, t.ink); if let Some(v) = typed(ui, &mut self.hexes, "overlay", c.cut_right(112.0).inset(0.0, 5.0), chosen) { own["colour"] = json!(format!("#{v:06x}")); } c.cut_right(10.0); if ui.press_r(id("overlay theme", 0), &mut c, "As the theme", "", if chosen.is_none() { How::Off } else { How::Plain }) { own["colour"] = json!(""); } if let Some(v) = swatches(ui, &mut p, "overlay colour", chosen, look.is_dark, true, g(108.0) / 4.0) { own["colour"] = json!(format!("#{v:06x}")); } }
            } let view = |cx: &Cx, look: &Look, own: &Value| {
                let d = small::Choice::default(); let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from); let to = cx.past.long.get("net").and_then(|l| l.back()).map_or(0.0, |p| p.0); let span = own["span"].as_f64().unwrap_or(d.span); let live = cx.past.long.get("net"); let born = live.and_then(|l| l.front()).map_or(to, |p| p.0);
            // What was before the window was opened is known from the page Traffic.
            let traffic: Vec<_> = cx.past.before.iter().filter(|p| p.ts < born && p.ts > to - span).map(|p| (p.ts, p.rx, p.tx)).chain(live.into_iter().flatten().filter(|p| p.0 > to - span).map(|p| (p.0, p.1[0] as f64, p.1[1] as f64))).collect();
            let choice = small::Choice { theme: look.theme().into(), pair: text(&own["pair"]).unwrap_or_else(|| look.pair_of(0).into()), under: text(&own["under"]).unwrap_or_default(), fx: format!("{} {}", own["line"].as_str().unwrap_or(&look.line), own["thick"].as_str().unwrap_or(&look.thick)), kind: Kind::of(own["kind"].as_str().unwrap_or("bars")), span, tall: own["tall"].as_f64().map_or(d.tall, |v| v as f32), shown: self.mini.clone(), wide: own["wide"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default(), back: text(&own["back"]).unwrap_or(d.back), much: own["much"].as_f64().map_or(d.much, |v| v as f32 / 100.0), colour: own["colour"].as_str().and_then(look::hex) }; (traffic, to, choice)
            }; if part == 4 { head(ui, &mut p, "What it shows"); let says = small::says(&small::Numbers { all: true, ..now(cx) });
            let across = if p.w > 700.0 { 4 } else { 3 }; let l: Vec<_> = MINI.into_iter().filter(|m| small::there(m.0)).collect(); let c = p.cut_top(g(l.len().div_ceil(across) as f32 * 58.0) + 6.0); let high = 58.0 * z.min(1.5);
            for (i, (k, name, sign)) in l.into_iter().enumerate() {
                let b = r(c.x, c.y + (i / across) as f32 * high, c.w, high - 6.0).col(i % across, across, 6.0); let on = self.mini.iter().any(|m| m == k); let hit = ui.spot_on(id("mini", k), b, name, 9.0, if on { t.lit() } else { 0 }, t.raise, on); ui.rect(b, 0, if on { t.soft } else { t.hair }, 9.0);
                // What is new stands at the end, all others stay where they were put.
                if hit.click { let mut l = self.mini.clone(); if on { l.retain(|m| m != k); } else { l.push(k.into()); } mini = Some(l); }
                let say = match k { "line" => O[at(Kind::of(own["kind"].as_str().unwrap_or("bars"))).unwrap_or(1)], "rec" => self.recorder["name"].as_str().unwrap_or("No recorder"), _ => says.get(k).map_or("", |s| s.as_str()) };
                ui.sign(sign, b.x + 12.0, b.mid() - 10.0, 20.0, if on { t.rx } else { t.soft }); let q = r(b.x + 42.0, b.mid() - 19.0, b.w - 48.0, 19.0); ui.text(q, name, 14.0, if on { t.ink } else { t.body }, W, AL); ui.text(r(q.x, b.mid() + 1.0, q.w, 18.0), say, 12.5, t.soft, if ["line", "rec", "app"].contains(&k) { W } else { N }, AL);
            }
            if self.mini.iter().any(|m| ["fps", "low"].contains(&m.as_str())) && !cx.counted() { let c = p.cut_top(26.0); ui.word(c, "The FPS need administrator access.", 13.0, t.soft); }
            // The three ways are drawn with the real traffic. Whoever chooses one wants to see it, so the chart comes with it.
            head(ui, &mut p, "Its graph"); let (traffic, to, choice) = view(cx, &look, &own); let c = p.cut_top(g(84.0) + 6.0); let c = r(c.x, c.y, c.w, c.h - 6.0); let kind = at(Kind::of(own["kind"].as_str().unwrap_or("bars")));
            for (i, k) in KINDS.into_iter().enumerate() {
                let b = c.col(i, 3, 8.0); let on = line && kind == Some(i); if ui.spot_on(id("overlay kind", i), b, O[i], 9.0, if on { t.lit() } else { 0 }, t.raise, on).click { own["kind"] = json!(kind_name(k)); if !line { let mut l = self.mini.clone(); l.push("line".into()); mini = Some(l); } } ui.rect(b, 0, if on { t.soft } else { t.hair }, 9.0);
                small::sample(ui, r(b.x + 10.0, b.y + 8.0, b.w - 20.0, b.h - 36.0), &traffic, to, &choice, k); ui.text(r(b.x, b.low() - 25.0, b.w, 20.0), O[i], 13.0, if on { t.ink } else { t.soft }, W, AC);
            }
            {
                // Two beside each other where there is room.
                let two = p.w > 700.0; let l = if ramped || RAMPS.iter().any(|q| own["pair"] == q.name) { 5 } else { 4 }; let c = p.cut_top(if two { (l as f32 / 2.0).ceil() } else { l as f32 } * 44.0); let mut i = 0;
                let mut ask = |ui: &mut Ui, name: &str, o: &[&str], v: usize| { let mut q = if two { r(c.x, c.y + (i / 2) as f32 * 44.0, c.w, 44.0).col(i % 2, 2, 24.0) } else { r(c.x, c.y + i as f32 * 44.0, c.w, 44.0) }; i += 1; ui.word(q, name, 14.0, t.ink); ui.pick_r(&format!("overlay {name}"), &mut q, o, v) }; let near = |l: &[i64], v: i64| l.iter().position(|x| *x == v).unwrap_or(0); let said = |k: &str, or: &str| own[k].as_str().unwrap_or(or).to_string(); let (thick, turn, under) = (said("thick", &look.thick), said("line", &look.line), said("under", ""));
                let new = [ask(ui, "Shows the last", &["1 min", "5 min", "10 min"], near(&[60, 300, 600], own["span"].as_i64().unwrap_or(60))).map(|i| ("span", json!([60, 300, 600][i]))), ask(ui, "Height", &["Low", "Middle", "High"], near(&[30, 48, 76], own["tall"].as_i64().unwrap_or(30))).map(|i| ("tall", json!([30, 48, 76][i]))),
                    ask(ui, "Below values", &["Bar", "Dots", "Nothing"], ["", "dots", "none"].iter().position(|u| *u == under).unwrap_or(0)).map(|i| ("under", json!(["", "dots", "none"][i]))), ask(ui, "Lines", &["Thin", "Normal", "Thick"], match thick.as_str() { "thin" => 0, "thick" => 2, _ => 1 }).map(|i| ("thick", json!(["thin", "normal", "thick"][i]))),
                    if l == 5 { ask(ui, "Colours change with", &["Height", "Time"], usize::from(turn != "height")).map(|i| ("line", json!(["height", "time"][i]))) } else { None }];
                for (k, v) in new.into_iter().flatten() { own[k] = v; }
            }
            head(ui, &mut p, "Its colours"); let pair = own["pair"].as_str().unwrap_or("").to_string(); if let Some(v) = palette(ui, &mut p, "mini", &pair, look.is_dark, true) { own["pair"] = json!(v); } if let Some(v) = look::own_pair(&pair) { if let Some(v) = two(ui, &mut p, &mut self.hexes, &mut self.own_side, "overlay own", v, look.is_dark) { own["pair"] = json!(v); } } } if part == 6 {
            let mut c = p.cut_top(44.0); cx.every("shell", "recorder", if self.recorder["busy"] == true || self.recorder["on"] == true { 0.7 } else { 5.0 }, || Job::Tool(json!({ "recorder": null }))); if ui.press_r(id("small window", 0), &mut c, "Show or hide it now", "", How::Plain) { cx.wins.push(Win::Small); } ui.text(r(c.x, c.y + 4.0, c.w, 20.0), "Overlay", 14.0, t.ink, B, AL); ui.word(r(c.x, c.y + 23.0, c.w, 18.0), "Drag its parts to where you want them", 12.5, t.soft);
            let c = p.cut_top(g(230.0) + 6.0); let c = r(c.x, c.y + 6.0, c.w, c.h - 6.0); let (traffic, to, choice) = view(cx, &look, &own);
            let n = small::Numbers { all: true, rec: (self.recorder["on"] == true).then_some(0.0), ..now(cx) }; if let Some((shown, wide)) = small::preview(ui, c, &n, &traffic, to, &choice, &mut self.hold) { if shown != self.mini { mini = Some(shown); } own["wide"] = json!(wide); } }
            tall = (p.y - top + 12.0 - bend.get() * (z - 1.0)).round();
        }
        if (self.looks_tall[part] - tall).abs() > 1.0 || self.looks_bend[part] != bend.get() { (self.looks_tall[part], self.looks_bend[part]) = (tall, bend.get()); ui.again(0.01); }
        if look != was { cx.look = look; cx.save("look", &cx.look.json()); cx.wins.push(Win::Look); }
        if own != self.mini_graph { cx.save("minigraph", &own); self.mini_graph = own; } if let Some(m) = mini { if m.len() > self.mini.len() { cx.wins.push(Win::ShowSmall); } cx.save("mini", &json!(m)); self.mini = m; }
    }
    /// Every section, app and country by its name.
    fn finder(&mut self) {
        enum To { Page(usize), App(String), Land(String) }
        let (ui, cx) = (&mut self.ui, &mut self.cx); let t = ui.t; let at = r((ui.size.0 - 560.0) / 2.0, 90.0, 560.0, 9.0 * 42.0 + 72.0);
        ui.layer(at); ui.sheet(at); ui.cover(id("find box", 0), at); let q = ui.field(id("finder", 0), r(at.x + 12.0, at.y + 12.0, at.w - 24.0, 40.0), "Section, app or country", false).trim().to_lowercase();
        let mut all: Vec<(String, &str, String, To)> = ALL.iter().enumerate().filter(|(i, _)| there(*i)).map(|(i, a)| (a.1.to_string(), "Section", String::new(), To::Page(i))).collect();
        if let Some(s) = &cx.shot { let mut l = together(s); l.sort_by_key(|a| a.title.to_lowercase()); all.extend(l.into_iter().map(|a| (a.title, "App", a.path, To::App(a.app)))); let lands: std::collections::BTreeSet<_> = s.conns.iter().map(|c| c.country.clone()).filter(|c| c.len() == 2).collect(); all.extend(lands.into_iter().map(|c| (name_of(&c).to_string(), "Country", String::new(), To::Land(c)))); }
        let mut l: Vec<_> = all.into_iter().filter(|a| a.0.to_lowercase().contains(&q)).collect(); l.sort_by_key(|a| !a.0.to_lowercase().starts_with(&q)); l.truncate(9);
        if ui.keys == "\u{f701}" { self.find_at += 1; } if ui.keys == "\u{f700}" { self.find_at = self.find_at.saturating_sub(1); } self.find_at = self.find_at.min(l.len().saturating_sub(1));
        if l.is_empty() { ui.none(r(at.x + 14.0, at.y + 60.0, at.w - 28.0, 40.0), "Nothing has this name."); }
        let enter = ui.enter; let mut to = None;
        for (i, (name, what, path, go)) in l.into_iter().enumerate() {
            let c = r(at.x + 8.0, at.y + 62.0 + i as f32 * 42.0, at.w - 16.0, 40.0); let on = i == self.find_at; let hit = ui.spot(id("found", (&name, what)), c, &name, 8.0, if on { t.lit() } else { 0 }, t.raise);
            match &go { To::Page(p) => ui.sign(ALL[*p].0, c.x + 12.0, c.mid() - 9.0, 18.0, t.ink), To::App(_) => cx.icon(ui, &path, c.x + 10.0, c.mid(), 22.0), To::Land(l) => ui.place(l, c.x + 9.0, c.mid(), 24.0) }
            ui.word(r(c.x + 44.0, c.y, c.w - 130.0, c.h), &name, 14.0, t.ink); ui.text(r(c.right() - 92.0, c.y, 80.0, c.h), what, 13.0, t.soft, W, AR); if hit.click || enter && on { to = Some(go); }
        }
        ui.close(); if let Some(to) = to { self.over = Over::No; match to { To::Page(p) => self.turn(p), To::App(a) => self.cx.open = Some(a), To::Land(c) => { self.turn(MAP); self.map.choose(Some(c)); } } }
    }
    fn bubbles(&mut self, areas: &mut Vec<R>) {
        let t = self.ui.t; let (ui, cx) = (&mut self.ui, &mut self.cx); cx.toasts.retain(|b| b.until > cx.now); let mut y = ui.size.1 - if self.side == 1 { 74.0 } else { 16.0 }; let full = areas.len() == 1; let (mut drop, mut net) = (None, false);
        let toasts = std::mem::take(&mut cx.toasts);
        for (i, b) in toasts.iter().enumerate().rev().take(5) {
            let ask = matches!(b.kind, Bubble::Stranger(_)); let plain = b.small.is_empty(); let w = (wide(&b.text, 14.0, B).max(wide(&b.small, 13.0, W)) + if plain { 34.0 } else { 76.0 } + if ask { 210.0 } else { 0.0 }).min(620.0); let h = if plain { 42.0 } else { 58.0 };
            y -= h + 8.0; let at = r(((ui.size.0 - w) / 2.0).round(), y, w, h); ui.layer(at); ui.rect(at, t.raise, t.hair2, 10.0); if !full { areas.push(at); }
            let hit = ui.spot(id("toast", &b.text), at, &b.text, 10.0, 0, 0);
            if plain { ui.word(at.inset(17.0, 0.0), &b.text, 14.0, t.ink); } else { if matches!(b.kind, Bubble::Net) { ui.sign("router", at.x + 19.0, at.mid() - 11.0, 22.0, t.bad); } else { cx.icon(ui, &b.path, at.x + 16.0, at.mid(), 28.0); } let w = at.w - 70.0 - if ask { 210.0 } else { 0.0 }; ui.text(r(at.x + 58.0, at.y + 9.0, w, 20.0), &b.text, 14.0, t.ink, B, AL); ui.word(r(at.x + 58.0, at.y + 30.0, w, 18.0), &b.small, 13.0, t.soft); }
            if let Bubble::Stranger(app) = &b.kind { let mut bar = r(at.x, at.y, at.w - 12.0, at.h); if ui.press_r(id("keep", app), &mut bar, "Keep blocked", "", How::Plain) { drop = Some(i); } if ui.press_r(id("allow", app), &mut bar, "Allow", "", How::Main) { cx.ask("shell", "allow", Request::Block { app: app.clone(), on: false }); drop = Some(i); } }
            else if hit.click { if let Bubble::App(a) = &b.kind { cx.open = Some(a.clone()); } if matches!(b.kind, Bubble::Net) { cx.go = Some(5); net = true; } drop = Some(i); }
            ui.close();
        }
        cx.toasts.splice(0..0, toasts); if let Some(i) = drop { cx.toasts.remove(i); } if net { self.firewall.show_net(); }
    }
}
/// One of the three buttons of the window. Under the pointer its lines come together. True: pressed.
fn corner(ui: &mut Ui, x: f32, sign: &str, say: &str) -> bool {
    let t = ui.t; let shut = sign == "close"; let hit = ui.spot(id("corner", say), r(x, 0.0, 40.0, 44.0), say, 0.0, 0, if shut { 0xffc42b3a } else { t.raise });
    ui.sign(match (sign, hit.over) { ("close", false) => "win-close", ("close", _) => "win-close-on", ("max", false) => "win-max", ("max", _) => "win-max-on", (_, false) => "win-min", _ => "win-min-on" }, x + 11.0, 13.0, 18.0, if hit.over && shut { 0xffffffff } else if hit.over { t.ink } else { t.soft }); hit.click
}
/// The colours of something smaller: the same as everywhere, a pair, or chrome. Empty: the same.
fn palette(ui: &mut Ui, p: &mut R, key: &str, chosen: &str, dark: bool, all: bool) -> Option<String> {
    // Small tiles in one even grid. `all`: also "Same" and those of many colours.
    let t = ui.t; let mut out = None; let n = 1 + PAIRS.len() + if all { 1 + RAMPS.len() } else { 0 }; let cols = ((p.w + 6.0) / 64.0).floor().clamp(7.0, 14.0) as usize; const H: f32 = 34.0; let c = p.cut_top(n.div_ceil(cols) as f32 * (H + 6.0) + 6.0); let mut i = 0;
    let mut tile = |ui: &mut Ui, name: &str, on: bool| { let b = r(c.x, c.y + (i / cols) as f32 * (H + 6.0), c.w, H).col(i % cols, cols, 6.0); i += 1; let hit = ui.spot_on(id(key, ("colours", name)), b, name, 8.0, if on { t.lit() } else { 0 }, t.raise, on).click; ui.rect(b, 0, if on { t.ink } else { t.hair2 }, 8.0); (b, hit) };
    if all { let (b, hit) = tile(ui, "Same as everywhere", chosen.is_empty()); if hit { out = Some(String::new()); } ui.text(b, "Same", 12.5, t.ink, W, AC); }
    for q in &PAIRS { let (b, hit) = tile(ui, q.0, chosen == q.0); if hit { out = Some(q.0.into()); } let s = b.inset(4.0, 4.0); for (k, v) in (if dark { q.1 } else { q.2 }).into_iter().enumerate() { ui.rect(s.col(k, 2, 2.0), 0xff00_0000 | v, 0, 4.0); } }
    if all { for q in &RAMPS { let (b, hit) = tile(ui, q.name, chosen == q.name); if hit { out = Some(q.name.into()); } let s = b.inset(4.0, 4.0); for (k, v) in (if dark { q.dark } else { q.light }).iter().flat_map(|l| l.iter().skip(1).take(3)).enumerate() { ui.rect(s.col(k, 6, 0.0), 0xff00_0000 | v, 0, 0.0); } } }
    { let on = look::own_pair(chosen).is_some(); let (b, hit) = tile(ui, "Your own colours", on); if hit && !on { let c = look::colours(if dark { "ash" } else { "paper" }, chosen, "").1; out = Some(format!("#{:06x} #{:06x}", c.rx, c.tx)); } ui.text(b, "Own", 12.5, t.ink, W, AC); } out
}
/// Colours to choose from: the rainbow in a few steps of light, and greys. `deep`: for a ground, on which words have to be read.
fn swatches(ui: &mut Ui, p: &mut R, key: &str, chosen: Option<u32>, dark: bool, deep: bool, high: f32) -> Option<u32> {
    const MANY: usize = 12; let t = ui.t; let mut out = None; let rows: [(f32, f32); 3] = match (deep, dark) { (true, true) => [(0.45, 0.07), (0.42, 0.11), (0.38, 0.16)], (true, false) => [(0.7, 0.95), (0.65, 0.91), (0.6, 0.86)], (false, true) => [(0.9, 0.72), (0.85, 0.6), (0.75, 0.48)], (false, false) => [(0.85, 0.5), (0.85, 0.4), (0.8, 0.3)] };
    let c = p.cut_top(4.0 * high + 8.0);
    for (j, i) in (0..4).flat_map(|j| (0..MANY).map(move |i| (j, i))) {
        let v = if j == 3 { let l = i as f32 / (MANY - 1) as f32; look::hsl(0.0, 0.0, match (deep, dark) { (true, true) => l * 0.2, (true, false) => 0.82 + l * 0.18, _ => 0.2 + l * 0.75 }) } else { look::hsl(i as f32 / MANY as f32, rows[j].0, rows[j].1) };
        let b = r(c.x, c.y + j as f32 * high, c.w, high - 4.0).col(i, MANY, 4.0); let on = chosen == Some(v); if ui.spot_on(id(key, (j, i)), b, &format!("#{v:06x}"), 6.0, 0xff00_0000 | v, 0xff00_0000 | v, on).click { out = Some(v); } ui.rect(b, 0, if on { t.ink } else { t.hair2 }, 6.0); if on { ui.sign("check", b.x + b.w / 2.0 - 6.0, b.mid() - 6.0, 12.0, if look::contrast(v, 0xffffff) > 4.0 { 0xffff_ffff } else { 0xff00_0000 }); }
    } out
}
/// Any colour, by its number. It counts as soon as it is whole.
fn typed(ui: &mut Ui, was: &mut HashMap<&'static str, String>, key: &'static str, at: R, now: Option<u32>) -> Option<u32> {
    let f = id("hex", key); let text = ui.field(f, at, "#1a2b3c", false); let w = was.entry(key).or_default(); if *w != text { *w = text.clone(); if let Some(v) = look::hex(&text).filter(|v| Some(*v) != now) { return Some(v); } }
    // Chosen in another way: the number follows, but not while somebody writes.
    if let Some(v) = now { let s = format!("#{v:06x}"); if look::hex(&text).is_some_and(|h| h != v) || text.is_empty() && w.is_empty() && !was.contains_key("writes") { was.insert(key, s.clone()); ui.put(f, &s); } } None
}
/// Two colours of one's own: which of them is meant, all colours, and its number.
fn two(ui: &mut Ui, p: &mut R, hexes: &mut HashMap<&'static str, String>, side: &mut usize, key: &'static str, now: [u32; 2], dark: bool) -> Option<String> {
    let mut c = p.cut_top(44.0); let mut v = now; if let Some(i) = ui.pick_l(key, &mut c, &["Received", "Sent"], *side) { *side = i; } if let Some(x) = typed(ui, hexes, ["own rx", "own tx"][*side], r(c.right() - 120.0, c.y + 5.0, 120.0, 34.0), Some(now[*side])) { v[*side] = x; }
    if let Some(x) = swatches(ui, p, "own colour", Some(now[*side]), dark, false, 27.0) { v[*side] = x; } (v != now).then(|| format!("#{:06x} #{:06x}", v[0], v[1]))
}
/// A part of a picture, small, blurred and tinted. It is drawn large again, so it takes next to no memory.
fn soften(b: &SharedPixelBuffer<Rgba8Pixel>, [x, y, w, h]: [f32; 4], tint: u32) -> Image {
    const STEP: usize = 4; let (bw, bh) = (b.width() as usize, b.height() as usize); let (x, y) = (x.max(0.0) as usize, y.max(0.0) as usize); let (cw, ch) = (((w as usize).min(bw.saturating_sub(x)) / STEP).max(1), ((h as usize).min(bh.saturating_sub(y)) / STEP).max(1)); let from = b.as_slice(); let mut l = vec![[0f32; 3]; cw * ch];
    for (i, o) in l.iter_mut().enumerate() { let (cx, cy) = (x + i % cw * STEP, y + i / cw * STEP); let mut n = 0.0; for py in (cy..(cy + STEP).min(bh)).step_by(2) { for px in (cx..(cx + STEP).min(bw)).step_by(2) { let p = from[py * bw + px]; o[0] += p.r as f32; o[1] += p.g as f32; o[2] += p.b as f32; n += 1.0; } } for v in o { *v /= f32::max(n, 1.0); } }
    for _ in 0..3 { for (dx, dy) in [(1i32, 0i32), (0, 1)] { let was = l.clone(); for (i, o) in l.iter_mut().enumerate() { let (px, py) = ((i % cw) as i32, (i / cw) as i32); let mut s = [0f32; 3]; for k in -5..=5 { let q = was[(py + dy * k).clamp(0, ch as i32 - 1) as usize * cw + (px + dx * k).clamp(0, cw as i32 - 1) as usize]; for (s, q) in s.iter_mut().zip(q) { *s += q; } } *o = s.map(|v| v / 11.0); } } }
    let t = [16, 8, 0].map(|s| (tint >> s & 255) as f32); let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(cw as u32, ch as u32); for (o, v) in out.make_mut_slice().iter_mut().zip(l) { let f = |i: usize| (v[i] * 0.62 + t[i] * 0.38) as u8; *o = Rgba8Pixel::new(f(0), f(1), f(2), 255); } Image::from_rgba8(out)
}

/// Since when the rights are missing, and whether that is long enough to ask for them.
fn missing(was: Option<Instant>, on: bool) -> Option<Instant> { if on { None } else { was.or(Some(Instant::now())) } }
fn away(since: Option<Instant>) -> bool { since.is_some_and(|t| t.elapsed() >= PATIENCE) }

#[test]
fn seldom_pages_wait_under_more_and_the_tour_leads_there() {
    let bar = bar_first(); assert!(bar.contains(&TRAFFIC) && SELDOM.iter().all(|p| !bar.contains(p) && order().contains(p)));
    assert!(TOUR.iter().all(|s| s.0 >= MORE || s.0 < ALL.len())); assert_eq!(TOUR[0].0, WELCOME); assert!(TOUR.iter().any(|s| s.0 == MORE) && TOUR.iter().any(|s| s.0 == CORNER));
}
#[test]
fn asks_for_rights_only_when_they_stay_away() {
    let a = missing(None, false); assert!(!away(a)); // it may still be starting
    assert!(missing(a, true).is_none()); let old = Some(Instant::now() - PATIENCE); assert!(away(missing(old, false)) && !away(missing(old, true)));
}
