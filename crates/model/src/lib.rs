// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What the collector says and what the window may ask.
pub mod packets;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Host {
    /// Percent of the whole processor.
    pub cpu: f64,
    pub cores: Vec<f64>,
    pub ram_used: u64,
    pub ram_total: u64,
    pub commit_used: u64,
    pub commit_limit: u64,
    /// Percent of the busiest part of the busiest graphics card. None: this computer does not tell.
    pub gpu: Option<f64>,
    pub gpu_ram: u64,
    /// Bytes per second, all disks and all real network cards.
    pub read: f64,
    pub write: f64,
    pub rx: f64,
    pub tx: f64,
    pub up_secs: u64,
    /// What the graphics cards say about themselves. Empty when their driver does not tell.
    #[serde(default)]
    pub cards: Vec<Card>,
    /// Disks, and the mainboard where it tells.
    #[serde(default)]
    pub heat: Vec<Heat>,
    /// Real disks. Several volumes can be on one of them.
    #[serde(default)]
    pub disks: Vec<Drive>,
    /// Only where there is one.
    #[serde(default)]
    pub battery: Option<Battery>,
}
/// Percent; watts that go in, or out when below zero; seconds that are left; capacity in milliwatt hours.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Battery { pub level: f64, pub plugged: bool, pub charging: bool, pub watts: f64, pub left: Option<u64>, pub capacity: u64 }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Card { pub name: String, pub load: Option<f64>, pub ram_used: u64, pub ram_total: u64, /** Degrees Celsius. */ pub heat: Option<f64>, pub watts: Option<f64>, /** Percent of its fastest. */ pub fan: Option<f64>, /** Percent of the most it may take, where it does not tell watts. */ #[serde(default)] pub power: Option<f64>, #[serde(default)] pub rpm: Option<f64>, /** Megahertz. */ #[serde(default)] pub clock: Option<f64>, /** A processor for AI (NPU), not for graphics. */ #[serde(default)] pub npu: bool, /** What Windows calls it. */ #[serde(skip)] pub luid: Option<(i32, u32)> }
/// One piece of hardware. Bytes per second; `busy` is the percent of the time it worked.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Drive { pub number: u32, pub name: String, /** "C:" and so on. */ pub letters: Vec<String>, /** Without moving parts. None: it does not say. */ pub solid: Option<bool>, pub read: f64, pub write: f64, pub busy: f64, pub heat: Option<f64> }
/// What a disk writes down about itself. None: it does not say.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Health { pub number: u32, pub name: String, pub solid: Option<bool>, pub heat: Option<f64>, /** Percent of its life that is left, by its own count. */ pub left: Option<f64>, pub hours: Option<u64>, pub starts: Option<u64>, /** Bytes since it is in use. */ pub written: Option<f64>, pub read: Option<f64>, /** Times it lost power without a warning. */ pub cut: Option<u64>, /** Places that went bad and were replaced, those that wait for it, and errors that could not be undone. */ pub moved: Option<u64>, pub waits: Option<u64>, pub errors: Option<u64>, /** The disk itself says that it will fail. */ pub fails: bool }
impl Health {
    /// 0 it does not say, 1 good, 2 keep an eye on it, 3 copy what is on it now. And why.
    pub fn state(&self) -> (u8, &'static str) {
        let some = |v: Option<u64>| v.unwrap_or(0);
        if self.fails { (3, "The disk itself says that it will fail soon. Copy what is on it now.") } else if self.left.is_some_and(|l| l <= 3.0) { (3, "It has written as much as it was made for. Copy what is on it now.") } else if some(self.waits) > 20 || some(self.moved) > 200 { (3, "Many places on it went bad. Copy what is on it now.") }
        else if some(self.waits) > 0 || some(self.moved) > 0 { (2, "Some places on it went bad. Keep a copy of what matters.") } else if some(self.errors) > 0 { (2, "It had errors that it could not undo. Keep a copy of what matters.") } else if self.left.is_some_and(|l| l < 15.0) { (2, "Its life is nearly used up. Keep a copy of what matters.") } else if self.heat.is_some_and(|h| h >= 70.0) { (2, "It is very hot. Give it more air.") }
        else if self.left.is_some() || self.hours.is_some() { (1, "Nothing points to a fault.") } else { (0, "This disk does not tell how it is.") }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Heat { pub name: String, pub heat: f64 }

/// Bytes that the relay in the window moved for an app since it last told.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Carried { pub pid: u32, pub app: String, pub remote: String, pub ip: String, pub port: u16, pub rx: u64, pub tx: u64 }

/// Apps of a profile that may not go around it. Only what is in the own network stays open to them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Guard { pub only: bool, pub apps: Vec<String>, /** Programs that carry the connections out. */ pub free: Vec<String> }
/// Seconds of one app: in front while somebody was there, and only running.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AppTime { pub app: String, pub title: String, pub path: String, pub front: f64, pub back: f64 }
/// The averages of one minute that are not in `Point`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct PartsAt { pub ts: i64, pub all: std::collections::HashMap<String, [f32; 2]>, pub cores: Vec<u8> }
/// Every part of the computer that has a line of its own, by a short name. The number in it is the card or the disk.
pub fn parts(h: &Host) -> Vec<(String, [f64; 2])> {
    let mut l = vec![]; let mut put = |k: String, a: f64, b: f64| l.push((k, [a, b]));
    for (i, c) in h.cards.iter().enumerate() {
        put(format!("load{i}"), c.load.or(h.gpu.filter(|_| h.cards.len() == 1)).unwrap_or(0.0), 0.0); put(format!("vram{i}"), c.ram_used as f64, 0.0);
        if let Some(v) = c.heat { put(format!("heat{i}"), v, 0.0); } if let Some(v) = c.watts.or(c.power) { put(format!("watts{i}"), v, 0.0); } if let Some(v) = c.fan.or(c.rpm) { put(format!("fan{i}"), v, 0.0); }
    }
    for d in &h.disks { put(format!("disk{}", d.number), d.read, d.write); put(format!("busy{}", d.number), d.busy, 0.0); if let Some(v) = d.heat { put(format!("warm{}", d.number), v, 0.0); } }
    let most = |l: &mut dyn Iterator<Item = f64>| l.fold(0.0, f64::max); let (a, b) = (most(&mut h.cards.iter().filter_map(|c| c.heat)), most(&mut h.heat.iter().map(|x| x.heat).chain(h.disks.iter().filter_map(|d| d.heat)))); if a + b > 0.0 { put("heats".into(), a, b); }
    if let Some(b) = &h.battery { put("level".into(), b.level, 0.0); put("charge".into(), b.watts.abs(), 0.0); }
    l
}
/// Somebody looked up a name and got this address.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Asked { pub ts: i64, pub pid: u32, pub title: String, pub name: String }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Why { pub asked: Vec<Asked>, /** The first time this app talked to it, and on how many days. */ pub first: Option<i64>, pub days: i64, pub rx: f64, pub tx: f64, /** Other apps that talked to the same address. */ pub others: Vec<String> }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Packet { pub n: u64, pub ts: f64, pub pid: u32, pub app: String, pub title: String, pub out: bool, pub udp: bool, pub local: u16, pub ip: String, pub port: u16, /** All of it, with its heads. */ pub size: u32, pub says: String, /** The beginning of what it carries. */ pub data: Vec<u8>, /** What stands before that: for the way through the net. */ #[serde(default)] pub head: Vec<u8> }
/// Packets are written to the disk, and stay there for so many minutes.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Recording { pub on: bool, pub minutes: u32, pub error: String, /** So many GB together at most. */ #[serde(default)] pub room: u32, /** Only the beginning of each packet. */ #[serde(default)] pub short: bool }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Packets { pub on: bool, pub error: String, pub list: Vec<Packet> }

/// The place of a program without what changes with each update: `app-1.2.3` and the like.
pub fn same(path: &str) -> String {
    let number = |s: &str| { let s = s.strip_prefix("app-").or(s.strip_prefix('v')).unwrap_or(s); s.contains('.') && s.starts_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') };
    path.to_lowercase().split('\\').map(|s| if number(s) { "*".into() } else { match s.split_once('_') { Some((a, b)) if b.split('_').next().is_some_and(number) => format!("{a}_*"), _ => s.into() } }).collect::<Vec<String>>().join("\\")
}
/// Does a process belong to the app that started it? It does when both lie in the folder of the same app,
/// and the browser inside other apps always does.
pub fn kin(child: &str, parent: &str) -> bool {
    let (c, p) = (same(child), same(parent)); let windows = |s: &str| s.get(1..11) == Some(":\\windows\\");
    if c.is_empty() || p.is_empty() || windows(&p) { return false; }
    if c.ends_with("\\msedgewebview2.exe") { return true; }
    let home = |s: &str| { let mut l: Vec<&str> = s.split('\\').collect(); l.pop(); while l.last().is_some_and(|s| ["*", "bin", "resources", "x64", "application"].contains(s)) { l.pop(); } (l.len() > 2 && !["program files", "program files (x86)", "common files", "local", "locallow", "roaming", "programs", "downloads", "desktop", "documents", "temp", "windowsapps", "tools", "apps"].contains(l.last().unwrap()) && !(l.len() == 3 && l[1] == "users")).then(|| l.join("\\") + "\\") };
    home(&p).is_some_and(|h| c.starts_with(&h)) || home(&c).is_some_and(|h| p.starts_with(&h))
}
#[test]
fn knows_one_app_by_its_folder() {
    assert_eq!(same(r"C:\Users\a\AppData\Local\Discord\app-1.0.9\Discord.exe"), same(r"c:\users\a\appdata\local\discord\app-1.0.12\discord.exe"));
    assert_eq!(same(r"C:\Program Files\WindowsApps\Some.App_2.3.4.0_x64__abc\a.exe"), r"c:\program files\windowsapps\some.app_*\a.exe");
    assert!(kin(r"C:\Program Files\Foo\1.2.3\helper.exe", r"C:\Program Files\Foo\foo.exe") && kin(r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\1.2\msedgewebview2.exe", r"C:\Program Files\Foo\foo.exe"));
    assert!(!kin(r"C:\Program Files\Bar\bar.exe", r"C:\Program Files\Foo\foo.exe") && !kin(r"C:\Program Files\Foo\foo.exe", r"C:\Windows\explorer.exe") && !kin(r"C:\Users\me\Downloads\a.exe", r"C:\Users\me\Downloads\b.exe") && !kin("", ""));
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Volume {
    pub name: String,
    /// What the owner called it, and how it is formatted.
    pub label: String,
    pub format: String,
    pub used: u64,
    pub total: u64,
    /// The disk it is on.
    #[serde(default)]
    pub disk: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    /// Windows' own creation time. With the pid it names one process for good.
    pub created: i64,
    pub name: String,
    /// Which app it belongs to: the program's path, or `svc:` and the service.
    pub app: String,
    pub title: String,
    pub path: String,
    pub cpu: f64,
    /// Memory only this process uses, as in Task Manager.
    pub ram: u64,
    pub gpu: f64,
    pub gpu_ram: u64,
    pub read: f64,
    pub write: f64,
    pub rx: f64,
    pub tx: f64,
    pub threads: u32,
    pub handles: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Conn {
    pub pid: u32,
    pub app: String,
    pub title: String,
    pub udp: bool,
    pub local: String,
    /// Empty for a port that only listens.
    pub remote: String,
    pub remote_port: u16,
    /// The name the address was looked up under, when Windows told us.
    pub host: Option<String>,
    /// Two letters, "LAN" for the own network, or empty.
    pub country: String,
    pub state: String,
    /// Bytes since the collector started.
    pub rx: u64,
    pub tx: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub enum Traffic {
    /// Bytes are counted for each app.
    On,
    /// Windows only lets an administrator count them.
    #[default]
    NeedsAdmin,
    Failed(String),
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub ts: i64,
    pub traffic: Traffic,
    pub host: Host,
    pub volumes: Vec<Volume>,
    pub procs: Vec<Proc>,
    pub conns: Vec<Conn>,
    /// Only while the overlay shows them.
    #[serde(default)]
    pub frames: Vec<Frames>,
    /// Milliseconds to a server near by and back. Only while the overlay shows it.
    #[serde(default)]
    pub ping: Option<f64>,
}
/// Pictures a second, and how many it was in the worst hundredth of the last ten seconds.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Frames { pub pid: u32, pub fps: f64, pub low: f64 }

/// One moment of a chart. Memory is in bytes; the rates are per second.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Point {
    pub ts: f64,
    pub cpu: f64,
    pub cpu_max: f64,
    pub ram: f64,
    pub gpu: f64,
    pub read: f64,
    pub write: f64,
    pub rx: f64,
    pub tx: f64,
    /// Nobody touched the mouse or the keyboard.
    pub idle: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct History {
    pub from: i64,
    pub to: i64,
    /// Seconds between two points. A longer hole means nothing was recorded.
    pub step: i64,
    pub points: Vec<Point>,
}

/// What one app used in a period. Averages over the recorded time; bytes per second.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AppUse {
    pub app: String,
    pub title: String,
    pub path: String,
    pub cpu: f64,
    pub ram: f64,
    pub gpu: f64,
    pub read: f64,
    pub write: f64,
    pub rx: f64,
    pub tx: f64,
}

/// What is known about an address: whose it is, and all of it as the server told it (JSON).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Whose { pub ip: String, pub at: i64, pub owner: String, pub data: String }

/// One address in all of a time, with everything that is known about it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Address {
    /// The app that used it most. The times and the amounts are those of all apps.
    pub top: Talk,
    /// Name and program of each app, the busiest first.
    pub apps: Vec<(String, String)>,
    /// When it was looked up, and what the server told (JSON). Empty: not yet.
    pub at: i64,
    pub data: String,
}

/// One line of the network log: an app and a server it talked to, with the bytes of the period.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Talk {
    pub app: String,
    pub title: String,
    pub path: String,
    /// The server's name, or its address when no name is known.
    pub remote: String,
    pub ip: String,
    pub country: String,
    /// Whose address it is, when the server told us once.
    #[serde(default)] pub owner: String,
    pub port: u16,
    pub udp: bool,
    pub first: i64,
    pub last: i64,
    pub rx: f64,
    pub tx: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct About {
    pub app: String,
    pub title: String,
    pub path: String,
    pub publisher: String,
    pub version: String,
    /// When it was first seen on the network.
    pub first_net: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum EventKind {
    /// An app used the network for the first time.
    FirstNetwork,
    /// The file of a program is not the one it was.
    ProgramChanged,
    /// An app waits for connections from outside.
    PortOpened,
    /// The firewall stopped it. The detail says where it wanted to go.
    Blocked,
    /// Another device answers for the router. The detail says which.
    Router,
    /// There may be a copy of the own Wi-Fi network.
    Wifi,
    /// An app, or the whole computer, used as much data as the person allowed it. The detail says how much and in which time.
    Limit,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Event {
    pub id: i64,
    pub ts: i64,
    pub kind: EventKind,
    pub app: String,
    pub title: String,
    pub path: String,
    pub detail: String,
}

/// The firewall of this program.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct WallState {
    /// Filters can be set. Without administrator rights they can not.
    pub ready: bool,
    pub why: String,
    /// A new app is held back until somebody allows it.
    pub ask: bool,
    /// Nothing at all gets out or in.
    pub paused: bool,
    pub apps: Vec<BlockedApp>,
    #[serde(default)]
    pub limits: Vec<Limit>,
    /// So many names of ads and trackers lead nowhere, since the list came at this time.
    #[serde(default)]
    pub ads: Option<(u32, i64)>,
    /// Domains (`example.com`) and pages (`example.com/news`) that are blocked, and since when.
    #[serde(default)]
    pub sites: Vec<(String, i64)>,
    /// Blocked apps stay blocked when this program is closed.
    #[serde(default)]
    pub lasts: bool,
    /// The names of the profiles, and the one in use. None: there is only one way.
    #[serde(default)]
    pub profiles: Vec<String>,
    #[serde(default)]
    pub profile: String,
}
/// What somebody wrote or copied, as one domain or one page: `https://Example.com/News#top` is `example.com/News`.
pub fn site(text: &str) -> Result<String, String> {
    let t = text.trim(); let low = t.to_ascii_lowercase(); let t = if low.starts_with("https://") { &t[8..] } else if low.starts_with("http://") { &t[7..] } else { t }; if t.contains("://") { return Err("Only websites can be blocked here.".into()); }
    let t = t.split('#').next().unwrap_or(""); let (host, path) = t.split_at(t.find(['/', '?']).unwrap_or(t.len())); let host = host.trim_end_matches('.').to_ascii_lowercase(); let path = path.trim_end_matches('*');
    if host.contains(':') { return Err("Leave out the port, the number behind the colon.".into()); }
    let part = |p: &str| !p.is_empty() && p.len() < 64 && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    if host.len() > 200 || !host.contains('.') || !host.split('.').all(part) || host.parse::<std::net::Ipv4Addr>().is_ok() { return Err("Write a domain such as example.com, or the address of a page.".into()); }
    if path.contains('*') || path.len() > 1000 || path.chars().any(|c| c.is_control() || c.is_whitespace()) { return Err("This address can not be blocked. Copy it from the browser.".into()); }
    if path.is_empty() || path == "/" { return Ok(host); } let mut out = host; if path.starts_with('?') { out.push('/'); }
    for b in path.bytes() { if b.is_ascii() && !b"\"<>".contains(&b) { out.push(b as char); } else { out.push_str(&format!("%{b:02X}")); } } Ok(out)
}
#[cfg(test)]
#[test]
fn a_site_is_a_domain_or_a_page() {
    for (t, s) in [("example.com", "example.com"), (" HTTPS://Www.Example.com/ ", "www.example.com"), ("http://example.com/News/Today#top", "example.com/News/Today"), ("example.com/watch?v=A1", "example.com/watch?v=A1"), ("example.com?q=1", "example.com/?q=1"), ("example.com/*", "example.com"), ("example.com/খবর", "example.com/%E0%A6%96%E0%A6%AC%E0%A6%B0")] { assert_eq!(site(t).as_deref(), Ok(s), "{t}"); }
    for t in ["", "example", "ftp://example.com", "example.com:8080/a", "10.0.0.1", "a b.com", "me@example.com", "-a.com", "example.com/a b", "*.example.com", "example..com", "example.com/a*b"] { assert!(site(t).is_err(), "{t}"); }
}

/// How much an app may send and receive in a day or a month. Without an app it counts for everything.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Limit {
    pub app: String,
    pub bytes: f64,
    pub month: bool,
    /// It is blocked for the rest of the time.
    pub block: bool,
    #[serde(default)]
    pub used: f64,
    /// When it was reached. 0: not yet.
    #[serde(default)]
    pub hit: i64,
    /// It was blocked for that, and is let go when the next time begins.
    #[serde(default)]
    pub closed: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct BlockedApp {
    pub app: String,
    pub title: String,
    pub path: String,
    pub since: i64,
    /// How often it tried since then, and what it wanted last.
    pub tries: i64,
    pub last: Option<i64>,
    pub remote: String,
    /// Why it is not blocked although it should be.
    pub error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub mac: String,
    pub ip: String,
    pub name: String,
    pub first: i64,
    pub last: i64,
    pub router: bool,
    /// It came after this program already knew the network.
    pub new: bool,
    /// The name and the kind the person gave it.
    #[serde(default)] pub own: String,
    /// One of router, phone, computer, tv, printer, storage, camera, speaker, game, home, or nothing.
    #[serde(default)] pub kind: String,
    /// The person chose the kind, it is no guess.
    #[serde(default)] pub sure: bool,
    #[serde(default)] pub told: Told,
}
/// What a device said about itself when it was asked.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Told { pub name: String, pub maker: String, pub model: String, pub about: String, /** Open ports. */ pub doors: Vec<u16>, /** When the ports were looked at. */ pub at: i64 }
/// When a device was in the network, at one address.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Stay { pub mac: String, pub from: i64, pub to: i64, pub ip: String }
/// `watched` is when this program looked at all.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Stays { pub from: i64, pub to: i64, pub watched: Vec<[i64; 2]>, pub all: Vec<Stay> }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Devices { pub looking: bool, pub me: Vec<String>, pub all: Vec<Device>, /** What is wrong with the network now. */ #[serde(default)] pub warns: Vec<String>, /** Copies of the Wi-Fi network are looked for, and why that does not work. */ #[serde(default)] pub wifi: bool, #[serde(default)] pub wifi_error: String }

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct VpnState {
    /// WireGuard is installed.
    pub program: bool,
    pub all: Vec<Wire>,
    pub error: String,
    /// Our address in the tunnel that runs, and when its server last answered, as unix seconds.
    #[serde(default)] pub ip: String,
    #[serde(default)] pub answered: i64,
}
/// One WireGuard file. The keys never leave the collector.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Wire {
    pub id: String,
    pub name: String,
    pub server: String,
    /// True: only the chosen apps use the tunnel. False: all except them.
    pub only: bool,
    pub apps: Vec<String>,
    pub on: bool,
}

/// A program that is being installed. An empty `says` with no error: it is done.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Fitting { pub busy: bool, pub says: String, pub done: u64, pub total: u64, pub error: String }

/// An OpenVPN tunnel that runs, or tries to.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Tunneled { pub id: String, pub percent: u8, pub says: String, /** Ours, inside the tunnel. */ pub ip: String, pub error: String }

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Named { pub app: String, pub title: String, pub path: String }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Request {
    Now,
    /// The last ten minutes, two samples a second. For one app only its traffic. With `after` only what is newer.
    Live { app: Option<String>, #[serde(default)] after: f64 },
    /// Every sample of a short time, as long as it is kept.
    Fine { from: f64, to: f64 },
    History { secs: i64, app: Option<String> },
    /// What each app used between two moments.
    Apps { from: i64, to: i64 },
    /// Who talked to whom between two moments.
    Talks { from: i64, to: i64, app: Option<String> },
    About { app: String },
    Events { limit: u32 },
    /// Small charts: received and sent over the time, for every app, or for every server of the apps.
    Waves { secs: i64, lines: bool, app: Option<String> },
    Wall,
    Block { app: String, on: bool },
    /// Every program that was on the network once, or was added by hand.
    Programs,
    /// Adds a program by its file, also one that never ran.
    Remember { path: String },
    Pause { on: bool },
    /// Hold back apps that were never online before.
    AskFirst { on: bool },
    Devices,
    FindDevices,
    /// When which device was in the network, or only one of them.
    Stays { secs: i64, mac: Option<String> },
    /// What this computer exchanged with an address of the own network.
    With { ip: String, secs: i64 },
    /// The person gives a device a name or a kind. Empty: as it was found.
    NameDevice { mac: String, name: Option<String>, kind: Option<String> },
    /// Asks one device what it is and which doors are open.
    LookAt { mac: String },
    /// The person knows why the router or the Wi-Fi is another one.
    Trust,
    /// Looks for copies of the own Wi-Fi network.
    WatchWifi { on: bool },
    /// Blocked apps stay blocked without this program.
    Lasting { on: bool },
    /// How much data an app may use, or everything together. 0 bytes: as much as it likes.
    Limit { app: String, bytes: f64, month: bool, block: bool },
    /// Turns away ads and trackers for every program.
    Ads { on: bool },
    /// Blocks one domain without its subdomains, or one page of a website.
    Site { name: String, on: bool },
    /// Sets of blocked apps with a name. `what` is use, new (a copy of the one in use) or drop.
    Profile { name: String, what: String },
    Vpn,
    /// The text of a WireGuard file. Empty: forget the profile.
    VpnProfile { id: String, name: String, text: String },
    VpnApps { id: String, only: bool, apps: Vec<String> },
    VpnRun { id: String, on: bool },
    Ovpn,
    /// The text of an OpenVPN file starts a tunnel. Empty: ends it.
    OvpnRun { id: String, text: String, user: String, password: String },
    /// The relay runs in this process and moved this for others.
    Carried { by: u32, list: Vec<Carried>, #[serde(default)] guard: Vec<Guard> },
    /// How long each app was in front of the person, and how long it only ran.
    Times { from: i64, to: i64 },
    /// Cards, disks, heat, battery and cores over a time, by the minute or coarser.
    Parts { from: i64, to: i64 },
    /// Everything known about one address that an app talks to.
    Why { app: String, ip: String },
    /// Every address of a time, each once.
    Addresses { from: i64, to: i64 },
    /// What is kept about these addresses. Nobody is asked.
    Whose { ips: Vec<String> },
    KeepWhose { list: Vec<Whose> },
    /// The packets themselves, of one app or address or of all. They are only read while somebody asks.
    Packets { on: bool, after: u64, app: Option<String>, ip: Option<String> },
    /// Writes packets to the disk, or stops it. Nothing in it: only tells how it stands.
    Record { on: Option<bool>, minutes: Option<u32>, clear: bool },
    /// How much room kept packets may take, in GB, and whether only their beginnings are kept.
    RecordRoom { room: Option<u32>, short: Option<bool> },
    /// These addresses are servers of strangers that this program only tries.
    Tries { ips: Vec<String> },
    /// Installs a program that a VPN needs, or takes it away again. Which file it is and who has to have signed it is fixed.
    Fit { what: String, away: bool },
    /// How far that is.
    Fits,
    /// A speed test of this program goes to these addresses now.
    Tests { ips: Vec<String> },
    /// What every disk writes down about itself.
    Health,
    Setting { key: String },
    Set { key: String, value: String },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Reply {
    Now(Snapshot),
    History(History),
    Apps(Vec<AppUse>),
    Talks(Vec<Talk>),
    About(About),
    Events(Vec<Event>),
    /// App, or app + line break + server -> bytes per second, received and sent, oldest first.
    Waves(std::collections::HashMap<String, Vec<[f32; 2]>>),
    Wall(WallState),
    Programs(Vec<Named>),
    Devices(Devices),
    Stays(Stays),
    Vpn(VpnState),
    Ovpn(Vec<Tunneled>),
    Fits(Fitting),
    Setting(Option<String>),
    Times(Vec<AppTime>),
    Parts(Vec<PartsAt>),
    Why(Why),
    Whose(Vec<Whose>),
    Addresses(Vec<Address>),
    Packets(Packets),
    Record(Recording),
    Health(Vec<Health>),
    Done,
    Error(String),
}
