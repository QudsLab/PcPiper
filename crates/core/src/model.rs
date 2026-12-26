//! What the collector says and what the window may ask.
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
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Card { pub name: String, pub load: Option<f64>, pub ram_used: u64, pub ram_total: u64, /** Degrees Celsius. */ pub heat: Option<f64>, pub watts: Option<f64>, /** Percent of its fastest. */ pub fan: Option<f64>, /** Percent of the most it may take, where it does not tell watts. */ #[serde(default)] pub power: Option<f64>, #[serde(default)] pub rpm: Option<f64>, /** What Windows calls it. */ #[serde(skip)] pub luid: Option<(i32, u32)> }
/// One piece of hardware. Bytes per second; `busy` is the percent of the time it worked.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Drive { pub number: u32, pub name: String, /** "C:" and so on. */ pub letters: Vec<String>, /** Without moving parts. None: it does not say. */ pub solid: Option<bool>, pub read: f64, pub write: f64, pub busy: f64, pub heat: Option<f64> }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Heat { pub name: String, pub heat: f64 }

/// Bytes that the relay in the window moved for an app since it last told.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Carried { pub pid: u32, pub app: String, pub remote: String, pub ip: String, pub port: u16, pub rx: u64, pub tx: u64 }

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
}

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
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Devices { pub looking: bool, pub me: Vec<String>, pub all: Vec<Device> }

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct VpnState {
    /// WireSock is installed.
    pub program: bool,
    pub all: Vec<Wire>,
    pub error: String,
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

/// An OpenVPN tunnel that runs, or tries to.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Tunneled { pub id: String, pub percent: u8, pub says: String, /** Ours, inside the tunnel. */ pub ip: String, pub error: String }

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
    Pause { on: bool },
    /// Hold back apps that were never online before.
    AskFirst { on: bool },
    Devices,
    FindDevices,
    Vpn,
    /// The text of a WireGuard file. Empty: forget the profile.
    VpnProfile { id: String, name: String, text: String },
    VpnApps { id: String, only: bool, apps: Vec<String> },
    VpnRun { id: String, on: bool },
    Ovpn,
    /// The text of an OpenVPN file starts a tunnel. Empty: ends it.
    OvpnRun { id: String, text: String, user: String, password: String },
    /// The relay runs in this process and moved this for others.
    Carried { by: u32, list: Vec<Carried> },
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
    Devices(Devices),
    Vpn(VpnState),
    Ovpn(Vec<Tunneled>),
    Setting(Option<String>),
    Done,
    Error(String),
}
