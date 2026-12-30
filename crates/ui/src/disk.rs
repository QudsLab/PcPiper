// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What fills a drive: every folder and file as a tree, the same as a map, and what can be cleaned away.
use crate::{chart, graph, SEP, kit::*, scene::*, shell::{Answer, Cx, Job}, system::hardware, text::*};
use serde::Deserialize;
use whoisthere_model::{Health, Reply, Request};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tiny_skia::*;

const KINDS: [&str; 7] = ["Everything else", "Video", "Pictures", "Programs and code", "Archives and disk images", "Sound", "Data and documents"];
const HEADS: [(&str, &str, f32); 6] = [("name", "Name", 0.0), ("size", "Share", 150.0), ("size", "Size", 84.0), ("files", "Files", 78.0), ("dirs", "Folders", 72.0), ("at", "Changed", 130.0)];
const ROW: f32 = 30.0;
/// The ink on the colours of the map.
pub const ON: u32 = 0xff0a0a0a;
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct Row { i: Option<u32>, n: String, s: f64, f: u64, d: u64, at: u32, t: usize }
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct Piece { i: Option<u32>, n: String, s: f64, f: u64, t: usize, m: u64, k: Vec<Piece> }
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct Progress { root: String, done: bool, files: u64, bytes: f64, closed: u64, millis: f64, when: f64 }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Look { path: Vec<(u32, String)>, tree: Piece, kinds: [f64; 7], endings: Vec<(String, f64, u64, usize)>, largest: Vec<(u32, String, String, f64, usize)> }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Junk { id: String, name: String, about: String, on: bool, bytes: f64, files: u64, path: String, running: String }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Found { all: Vec<Junk>, looking: Vec<String>, places: usize, done: bool }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Cleaned { bytes: f64, files: u64, left: u64 }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Cleaning { at: String, by: HashMap<String, Cleaned>, all: Cleaned, done: bool }
/// What was found by its name.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Hit { i: Option<u32>, up: u32, n: String, path: String, s: f64, t: usize }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Hunted { done: bool, folders: f64, of: f64, all: u64, hits: Vec<Hit> }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Hits { words: String, n: u64, hits: Vec<Hit>, small: Option<Hunted> }
/// Files that are there more than once.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Group { size: f64, name: String, kind: usize, at: Vec<(u32, String, String)> }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Twins { root: String, done: bool, read: f64, of: f64, extra: f64, groups: Vec<Group> }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Program { name: String, folder: String, picture: String }

/// Known files and folders in plain words, and the program they belong to. The path is in small letters.
fn known(p: &str) -> Option<(&'static str, &'static str)> {
    let own = p.rsplit('\\').next().unwrap_or(p); let deep = p.matches('\\').count(); let wsl = r"C:\Windows\System32\wsl.exe"; let end = own.rsplit_once('.').map_or("", |e| e.1);
    Some(match own {
        "ext4.vhdx" => ("Linux disk (WSL)", wsl), _ if p.contains("\\docker") && end == "vhdx" => ("Docker: images, containers and volumes", "docker"), _ if own.starts_with("wsl-crash") => ("Crash dumps of Linux (WSL)", wsl),
        "pagefile.sys" if deep == 1 => ("Memory that Windows moved to the drive", ""), "hiberfil.sys" if deep == 1 => ("Memory kept while the computer hibernates", ""), "swapfile.sys" if deep == 1 => ("Memory of Store apps", ""), "$recycle.bin" if deep == 1 => ("Recycle Bin", ""), "system volume information" if deep == 1 => ("Restore points of Windows", ""),
        "windows" if deep == 1 => ("Windows itself", ""), "winsxs" if p.ends_with("\\windows\\winsxs") => ("Parts Windows needs for updates", ""), "installer" if p.ends_with("\\windows\\installer") => ("Needed to repair and remove programs", ""), "softwaredistribution" if p.ends_with("\\windows\\softwaredistribution") => ("Windows updates", ""),
        "node_modules" => ("Packages of a Node.js project", ""), ".pnpm-store" => ("Packages kept by pnpm", ""), ".cargo" => ("Rust packages", ""), ".rustup" => ("Rust compilers", ""), ".gradle" => ("Android and Java build files", ""), ".nuget" => (".NET packages", ""), ".git" => ("Git history", ""), ".vscode" => ("Extensions", "visual studio code"), "steamlibrary" | "steamapps" => ("Steam games", "steam"),
        _ => match end { "vhd" | "vhdx" | "vmdk" | "vdi" | "qcow2" => ("Disk of a virtual machine", ""), "iso" => ("Disc image", ""), "dmp" => ("Crash dump", ""), "gguf" | "safetensors" => ("AI model", ""), _ => return None },
    })
}
/// The name of a program without its version and the words that say nothing.
fn plain(n: &str) -> String {
    let mut s = String::new(); let mut deep = 0; for c in n.to_lowercase().chars() { match c { '(' => { deep += 1; s.push(' '); } ')' => deep = 0, _ if deep == 0 => s.push(c), _ => {} } }
    s.split(|c: char| !c.is_ascii_alphanumeric() && c != '.').filter(|w| { let v = w.trim_start_matches('v'); !w.is_empty() && !(v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_digit() || c == '.')) && !["microsoft", "desktop", "app", "client", "version", "x64", "x86", "64", "bit"].contains(w) }).flat_map(|w| w.chars().filter(|c| *c != '.')).collect()
}
#[derive(Clone, Default, Debug, PartialEq)]
struct Told { pic: String, app: String, note: String }
/// Which picture an ending or the name of a folder has.
pub fn kind_of(name: &str, folder: bool) -> String {
    type Two = (HashMap<&'static str, &'static str>, HashMap<&'static str, &'static str>); static ALL: std::sync::OnceLock<Two> = std::sync::OnceLock::new();
    let (ext, fold) = ALL.get_or_init(|| { let mut two: Two = Default::default(); let mut second = false; for l in include_str!("../assets/files.txt").lines() { match l.split_once('\t') { None => second = true, Some((k, v)) => { if second { two.1.insert(k, v); } else { two.0.insert(k, v); } } } } two });
    let n = name.to_lowercase(); let p = if folder { fold.get(n.as_str()).unwrap_or(&"folder") } else { ext.get(n.rsplit('.').next().unwrap_or("")).or_else(|| ext.get(n.as_str())).unwrap_or(&"file") }; format!("f/{p}.svg")
}

/// Fills a rectangle with pieces that are as square as possible. Largest first.
pub fn lay(l: &[f64], at: R) -> Vec<R> {
    let (mut x, mut y, mut w, mut t) = (at.x as f64, at.y as f64, at.w as f64, at.h as f64); let mut whole: f64 = l.iter().sum(); let mut out = vec![];
    while out.len() < l.len() && w > 0.5 && t > 0.5 {
        let from = out.len(); let side = w.min(t); let k = w * t / whole; let (mut row, mut sum, mut worst) = (vec![], 0.0, f64::INFINITY);
        while from + row.len() < l.len() { let n = l[from + row.len()] * k; let s = sum + n; let bad = (side * side * n.max(*row.first().unwrap_or(&n)) / (s * s)).max(s * s / (side * side * n)); if bad > worst { break; } worst = bad; row.push(n); sum = s; }
        let thick = sum / side; let mut p = 0.0; for (i, n) in row.iter().enumerate() { let long = n / thick; out.push(if w <= t { r((x + p) as f32, y as f32, long as f32, thick as f32) } else { r(x as f32, (y + p) as f32, thick as f32, long as f32) }); p += long; whole -= l[from + i]; }
        if w <= t { y += thick; t -= thick; } else { x += thick; w -= thick; }
    }
    out
}
#[test]
fn the_map_is_full() {
    let l = [6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0]; let b = lay(&l, r(0.0, 0.0, 600.0, 400.0)); assert_eq!(b.len(), 7); for (b, n) in b.iter().zip(l) { assert!((b.w * b.h - (n * 10000.0) as f32).abs() < 5.0 && b.right() < 600.1 && b.low() < 400.1); }
    assert_eq!((plain("Microsoft Visual Studio Code (User)"), plain("Python 3.12.1 (64-bit)"), plain("7-Zip 24.08 (x64)")), ("visualstudiocode".into(), "python".into(), "zip".into()));
    assert_eq!((kind_of("a.MP4", false).as_str(), kind_of(".git", true).as_str(), kind_of("nothing", true).as_str()), ("f/video.svg", "f/folder-git.svg", "f/folder.svg")); assert_eq!(known("d:\\x\\docker_data.vhdx"), Some(("Docker: images, containers and volumes", "docker")));
}
/// What the right button offers for a file or folder. A file can also be written over before it is deleted, so no tool brings it back.
fn items(cx: &Cx, path: &str, folder: bool) -> Vec<crate::menu::Item> { use crate::menu::{item, Act}; let mut l = cx.path_items(path, folder); if !folder { l.push(item("close", "Overwrite and delete for good", Act::Work("disk", "shred".into(), Job::Tool(json!({ "shred": path })))).sure().apart()); } l }

struct Node { i: u32, total: usize, rows: Vec<Row> }
/// A piece of the map as it is drawn: the way to its folder, and its own path.
/// Large enough for the name of a folder above what is in it.
fn titled(at: R) -> bool { at.w > 62.0 && at.h > 50.0 }
/// The way to a folder and its path, which all that lies in it have together.
type Place = std::rc::Rc<(Vec<(u32, String)>, String)>;
struct Tile { at: R, up: Place, i: Option<u32>, s: f64, f: u64, t: u8, m: u64, name: Box<str>, open: bool }
impl Tile {
    fn path(&self) -> String { if self.name.is_empty() { self.up.1.clone() } else { join(&self.up.1, &self.name) } }
    fn way(&self) -> Vec<(u32, String)> { let mut w = self.up.0.clone(); if let Some(i) = self.i { w.push((i, self.name.to_string())); } w }
    fn file(&self) -> Option<&str> { (self.i.is_none() && self.m == 0).then_some(&*self.name) }
}
struct Wipe { l: Vec<Junk>, now: Cleaning, files: u64 }
#[derive(Default)]
pub struct Disk {
    ready: bool, drive: String, open: HashSet<String>, sel: String, marked: String, seek: Option<String>, nodes: HashMap<String, Node>, order: usize, turned: bool, round: u32, shown: Option<Progress>, fresh: Option<Progress>, saved: HashMap<String, f64>, whole: Option<Look>, look: Option<Look>, version: u64, wait: HashSet<String>, grew: f64, paces: HashMap<String, f64>,
    apps: Vec<Program>, by_name: HashMap<String, usize>, by_folder: Vec<(String, usize)>, told: HashMap<(String, bool), Told>, tab: usize, junk: Option<Found>, chosen: HashSet<String>, had: HashSet<String>, sure: bool, wipe: Option<Wipe>, tiles: (u64, Vec<Tile>), full: bool, bench: Value, healths: Vec<Health>,
    words: String, /** Small files are looked for too. */ deep: bool, hits: Option<Hits>, twins: Option<Twins>, more: bool, how: (usize, bool),
}
/// A name below a folder. The top of a drive ends with its sign already on some systems.
fn join(dir: &str, name: &str) -> String { if dir.ends_with(SEP) { format!("{dir}{name}") } else { format!("{dir}{SEP}{name}") } }
/// The folder that something is in.
fn above(path: &str) -> String { path.rsplit_once(SEP).map_or(String::new(), |p| if p.0.is_empty() { SEP.to_string() } else { p.0.into() }) }
fn way_path(l: &[(u32, String)]) -> String { let mut o = l.first().map_or(String::new(), |p| if p.1.is_empty() { SEP.to_string() } else { p.1.clone() }); for p in l.iter().skip(1) { o = join(&o, &p.1); } o }
impl Disk {
    /// Escape: the map gives the page back to the lists.
    pub fn back(&mut self) { self.full = false; }
    fn ask(&mut self, cx: &mut Cx, what: impl Into<String>, v: Value) { let what = what.into(); if self.wait.insert(what.clone()) { cx.job("disk", what, Job::Disk(v)); } }
    fn root(&self) -> String { self.shown.as_ref().or(self.fresh.as_ref()).map(|p| p.root.clone()).unwrap_or_default() }
    /// The largest first.
    pub fn new() -> Disk { Disk { order: 2, how: (1, false), ..Default::default() } }
    pub fn leave(&mut self, cx: &mut Cx) { cx.job("disk", "left", Job::Disk(json!("Leave"))); self.ready = false; self.full = false; self.nodes.clear(); self.whole = None; self.look = None; self.shown = None; self.fresh = None; self.tiles = Default::default(); self.version += 1; self.wait.clear(); self.sure = false; self.hits = None; self.deep = false; self.twins = None; }
    fn list(&mut self, cx: &mut Cx, path: &str, i: u32, from: usize) { self.ask(cx, format!("list {} {from} {i} {path}", self.round), json!({ "List": { "i": i, "order": HEADS[self.order].0, "turned": self.turned, "from": from } })); }
    /// Looks up the open folders again: a new scan gives them other numbers.
    fn arrive(&mut self, cx: &mut Cx) {
        let root = self.root(); if root.is_empty() { return; } if self.sel.is_empty() || !self.sel.starts_with(&root) { self.sel = root.clone(); } self.open.insert(root.clone()); self.round += 1;
        for p in self.open.clone() { if p == root { self.list(cx, &p, 0, 0); } else { self.find(cx, "find", &p); } } if !self.open.contains(&self.sel) { let s = self.sel.clone(); self.find(cx, "find", &s); }
        self.ask(cx, "whole", json!({ "Look": 0 })); if self.sel != root { let s = self.sel.clone(); self.find(cx, "seen", &s); } else { self.look = None; self.version += 1; }
    }
    fn find(&mut self, cx: &mut Cx, what: &str, path: &str) { let root = self.root(); let l: Vec<&str> = path.strip_prefix(root.as_str()).unwrap_or(path).split(SEP).filter(|n| !n.is_empty()).collect(); self.ask(cx, format!("{what} {} {path}", self.round), json!({ "Find": l })); }
    fn choose(&mut self, cx: &mut Cx, d: &str) { if d != self.drive { self.open.clear(); self.sel.clear(); } self.drive = d.into(); self.nodes.clear(); self.look = None; self.whole = None; self.marked.clear(); self.version += 1; self.ask(cx, "open", json!({ "Open": d })); }
    fn scan(&mut self, cx: &mut Cx) { if !self.drive.is_empty() { let d = self.drive.clone(); self.ask(cx, "start", json!({ "Start": d })); } }
    /// Goes to a folder: opens the way, and marks one of its files.
    fn reveal(&mut self, cx: &mut Cx, way: &[(u32, String)], file: Option<&str>) {
        for n in 1..=way.len() { let p = way_path(&way[..n]); if !self.nodes.contains_key(&p) { self.list(cx, &p, way[n - 1].0, 0); } self.open.insert(p); }
        self.sel = way_path(way); self.marked = file.map_or(String::new(), |f| join(&self.sel, f)); self.seek = Some(if file.is_some() { self.marked.clone() } else { self.sel.clone() }); let i = way.last().map_or(0, |w| w.0); self.see(cx, i);
    }
    fn see(&mut self, cx: &mut Cx, i: u32) { if i == 0 { self.look = None; self.version += 1; } else { let p = self.sel.clone(); self.ask(cx, format!("look {p}"), json!({ "Look": i })); } }
    fn stand(&mut self, v: &Value) { self.shown = serde_json::from_value(v["shown"].clone()).unwrap_or_default(); self.fresh = serde_json::from_value(v["fresh"].clone()).unwrap_or_default(); }

    pub fn got(&mut self, cx: &mut Cx, _: &mut Ui, what: &str, a: Answer) {
        match (what, &a) { ("health", Answer::Reply(Reply::Health(l))) => { self.healths = l.clone(); return; } ("bench", Answer::Json(v)) => { self.bench = v.clone(); return; } ("bench", Answer::Bad(e)) => { cx.say(e.clone()); return; } ("health" | "bench", _) => return, _ => {} }
        let waited = self.wait.remove(what); let (key, rest) = what.split_once(' ').unwrap_or((what, ""));
        let v = match a { Answer::Json(v) => v, Answer::Bad(e) => { if matches!(key, "start" | "show" | "open" | "table" | "same") { cx.say(e); } if key == "find" { self.open.remove(rest.split_once(' ').map_or("", |r| r.1)); } return; } _ => return }; if !waited { return; }
        match key {
            "apps" => {
                self.apps = serde_json::from_value(v).unwrap_or_default(); self.by_name.clear(); self.by_folder.clear();
                for (i, a) in self.apps.iter().enumerate().filter(|a| !a.1.picture.is_empty()) { let k = plain(&a.name); if k.len() > 2 { self.by_name.entry(k).or_insert(i); } if a.folder.len() > 4 { self.by_folder.push((a.folder.trim_end_matches(SEP).to_lowercase(), i)); } }
                self.by_folder.sort_by_key(|f| std::cmp::Reverse(f.0.len())); self.told.clear(); self.version += 1;
            }
            "saved" => { self.saved = v.as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?.to_string(), p[1].as_f64()?))).collect(); if self.drive.is_empty() && self.fresh.is_none() { let names: Vec<String> = cx.shot.as_ref().map(|s| s.volumes.iter().map(|v| v.name.clone()).collect()).unwrap_or_default(); let d = names.iter().find(|n| self.saved.contains_key(*n)).or(names.first()).cloned().unwrap_or("C:".into()); self.choose(cx, &d); } }
            // The page was opened: a scan may still be running.
            "begin" => { self.stand(&v); if let Some(f) = &self.fresh { self.drive = f.root.clone(); } if !self.drive.is_empty() { let d = self.drive.clone(); self.choose(cx, &d); } self.ask(cx, "saved", json!("Saved")); }
            "open" | "start" => { self.stand(&v); self.arrive(cx); }
            "state" => { let was = self.fresh.is_some(); self.stand(&v); if was && self.fresh.is_none() { self.arrive(cx); self.ask(cx, "saved", json!("Saved")); } else if self.shown.is_none() && cx.now - self.grew > 1.5 { self.grew = cx.now; self.arrive(cx); } }
            "find" | "seen" => {
                let Some((round, path)) = rest.split_once(' ') else { return }; if round != self.round.to_string() { return; } let path = path.to_string();
                match v.as_u64() { Some(i) if key == "find" => self.list(cx, &path, i as u32, 0), Some(i) => if path == self.sel { self.see(cx, i as u32) }, None => { self.open.remove(&path); self.nodes.remove(&path); if self.sel == path { self.sel = self.root(); self.look = None; self.version += 1; } } }
            }
            "list" => {
                let mut p = rest.splitn(4, ' '); let (Some(round), Some(from), Some(i), Some(path)) = (p.next(), p.next(), p.next(), p.next()) else { return }; if round != self.round.to_string() { return; }
                let total = v[0].as_u64().unwrap_or(0) as usize; let rows: Vec<Row> = serde_json::from_value(v[1].clone()).unwrap_or_default(); if from == "0" { self.nodes.insert(path.into(), Node { i: i.parse().unwrap_or(0), total, rows }); } else if let Some(n) = self.nodes.get_mut(path) { if rows.is_empty() { n.total = n.rows.len(); } else if n.rows.len().to_string() == from { n.rows.extend(rows); } }
            }
            "search" => { let h: Hits = serde_json::from_value(v).unwrap_or_default(); if h.words == self.words { self.hits = Some(h); } }
            "same" => self.twins = serde_json::from_value(v).unwrap_or_default(),
            "table" => if let Some(p) = v["path"].as_str() { cx.say(format!("Saved as {p}")); },
            "shred" => cx.say(format!("{} is gone for good. Scan again to see the new sizes.", v["name"].as_str().unwrap_or("It"))),
            "whole" => { self.whole = serde_json::from_value(v).ok(); self.version += 1; }
            "look" => if rest == self.sel { self.look = serde_json::from_value(v).ok(); self.version += 1; },
            "way" => if let Ok(l) = serde_json::from_value::<Look>(v) { self.reveal(cx, &l.path, Some(rest).filter(|r| !r.is_empty())); },
            "junk" => { let f: Found = serde_json::from_value(v).unwrap_or_default(); for j in &f.all { if self.had.insert(j.id.clone()) && j.on { self.chosen.insert(j.id.clone()); } } self.junk = Some(f); }
            "clean" | "cleaning" => if let Ok(Some(c)) = serde_json::from_value::<Option<Cleaning>>(v) {
                // It went on while the page was closed: only the numbers are known.
                if self.wipe.is_none() && !c.done { self.tab = 2; self.wipe = Some(Wipe { l: c.by.keys().map(|k| Junk { id: k.clone(), name: k.clone(), ..Default::default() }).collect(), now: Cleaning::default(), files: 0 }); }
                if let Some(w) = &mut self.wipe { let was = w.now.done; w.now = c; if w.now.done && !was { cx.say(format!("{} freed.", bytes(w.now.all.bytes))); if self.shown.is_some() && w.now.all.files > 0 { self.scan(cx); } } }
            },
            _ => {}
        }
    }
    /// Its program and what it is, as far as that is known.
    fn about(&mut self, path: &str, folder: bool) -> Told {
        if let Some(t) = self.told.get(&(path.to_string(), folder)) { return t.clone(); } let p = path.to_lowercase(); let known = known(&p); let own = p.rsplit(SEP).next().unwrap_or(""); let mut out = Told { note: known.map_or("", |k| k.0).into(), ..Default::default() }; let mut take = None;
        match known { Some((_, app)) if app.contains(':') => out.pic = app.into(), Some((_, app)) => take = self.by_name.get(&plain(app)).copied(), None => {
            let at: Vec<_> = self.by_folder.iter().filter(|(f, _)| p == *f || !folder && p.starts_with(f.as_str()) && p.as_bytes().get(f.len()) == Some(&(SEP as u8))).collect(); let same = plain(own); take = at.iter().find(|a| plain(&self.apps[a.1].name) == same).or(at.first()).map(|a| a.1);
            if take.is_none() && folder && p.contains(SEP) { let up = p.rsplit(SEP).nth(1).unwrap_or(""); take = self.by_name.get(&same).or_else(|| self.by_name.get(&plain(&format!("{up} {own}")))).copied(); } if take.is_none() && !folder && own.ends_with(".exe") { out.pic = path.into(); }
        } }
        if let Some(a) = take.map(|i| &self.apps[i]) { out.pic = a.picture.clone(); out.app = a.name.clone(); } if self.told.len() > 20000 { self.told.clear(); } self.told.insert((path.into(), folder), out.clone()); out
    }
    fn picture(&self, ui: &mut Ui, cx: &mut Cx, a: &Told, name: &str, folder: bool, x: f32, mid: f32, size: f32) { if a.pic.is_empty() { ui.art(&kind_of(name, folder), r(x, (mid - size / 2.0).round(), size, size)); } else { cx.icon(ui, &a.pic, x, mid, size); } }

    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        if !self.ready && cx.shot.is_some() { self.ready = true; if self.apps.is_empty() { self.ask(cx, "apps", json!("Apps")); } self.ask(cx, "begin", json!("State")); self.ask(cx, "cleaning", json!("Cleaning")); }
        if self.hits.as_ref().and_then(|h| h.small.as_ref()).is_some_and(|h| !h.done) { let w = self.words.clone(); self.pace(cx, "search", json!({ "Search": { "words": w, "small": true } }), 0.3); ui.again(0.1); } if self.twins.as_ref().is_some_and(|t| !t.done) { self.pace(cx, "same", json!({ "Same": null }), 0.4); ui.again(0.1); }
        if self.fresh.is_some() { self.pace(cx, "state", json!("State"), 0.3); }
        if self.tab == 2 && self.wipe.is_none() && self.junk.as_ref().is_some_and(|j| !j.done) { self.pace(cx, "junk", json!({ "Junk": { "fresh": false } }), 0.2); } if self.wipe.as_ref().is_some_and(|w| !w.now.done) { self.pace(cx, "cleaning", json!("Cleaning"), 0.2); }
        if self.fresh.is_some() || self.wipe.as_ref().is_some_and(|w| !w.now.done) || self.tab == 2 && self.junk.as_ref().is_some_and(|j| !j.done) { ui.again(0.1); }
        if self.full { return self.map(ui, cx, at); }
        let mut at = at; let c = at.cut_top(94.0); at.cut_top(14.0); self.drives(ui, cx, c); let low = at.cut_low((at.h * 0.37).max(200.0)); at.cut_low(14.0); let side = at.cut_right(348.0); at.cut_right(14.0);
        self.tree(ui, cx, at); self.side(ui, cx, side); self.map(ui, cx, low);
    }
    /// Asks again when the last question is that old.
    fn pace(&mut self, cx: &mut Cx, what: &str, v: Value, secs: f64) { let last = self.paces.entry(what.into()).or_default(); if cx.now - *last >= secs && !self.wait.contains(what) { *last = cx.now; self.ask(cx, what, v); } }

    /// Volumes on the same disk stand in one frame, with the speed they share.
    fn drives(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; let Some(s) = cx.shot.clone() else { return }; let l = hardware(&s); let n: usize = l.iter().map(|d| d.1.len()).sum(); if n == 0 { return; } let one = (at.w - 10.0 * (l.len() as f32 - 1.0)) / n as f32; let mut x = at.x; let mut pick = None;
        for (d, vols) in &l {
            let c = r(x, at.y, one * vols.len() as f32, at.h); x += c.w + 10.0; ui.panel(c); let mut h = r(c.x + 12.0, c.y + 6.0, c.w - 24.0, 20.0); let (rd, wr) = d.map_or((0.0, 0.0), |d| (d.read, d.write));
            if h.w > 230.0 { for (v, ink) in [(wr, t.tx), (rd, t.rx)] { let s = rate(v); let w = wide(&s, 11.0, N) + 6.0; let q = h.cut_right(w); ui.num(q, &s, 11.0, t.soft); let q = h.cut_right(14.0); ui.dot(q.x + 8.0, q.mid(), 6.0, ink); h.cut_right(6.0); } } ui.word(h, d.map_or("Drive", |d| &d.name), 12.0, t.soft);
            for (i, v) in vols.iter().enumerate() {
                let q = r(c.x + 5.0, c.y + 28.0, c.w - 10.0, 61.0).col(i, vols.len(), 4.0); let on = v.name == self.drive; if ui.spot_on(id("drive", &v.name), q, &format!("Drive {}", v.name), 8.0, if on { t.lit() } else { 0 }, t.raise, on).click { pick = Some(v.name.clone()); } let q = q.inset(9.0, 5.0);
                let name = crate::own_name(&v.name); let long = (wide(name, 14.0, B) + 6.0).max(27.0); ui.text(r(q.x, q.y, (long - 1.0).min(q.w), 19.0), name, 14.0, t.ink, B, AL); if q.w > long + 24.0 { ui.word(r(q.x + long, q.y, q.w - long, 19.0), if v.label.is_empty() { "Local disk" } else { &v.label }, 13.0, t.soft); } let full = v.used as f64 / v.total.max(1) as f64; ui.meter(r(q.x, q.y + 24.0, q.w, 5.0), full, if full > 0.92 { t.bad } else { t.rx });
                let root = self.root(); let when = if self.fresh.is_some() && root == v.name { "Scanning…".into() } else { let w = if root == v.name { self.shown.as_ref().map(|s| s.when) } else { None }.or(self.saved.get(&v.name).copied()); w.map_or(String::new(), |w| ago(w, cx.now)) }; let free = format!("{} free", bytes((v.total - v.used) as f64)); let w = wide(&free, 11.0, N);
                ui.text(r(q.x, q.y + 34.0, q.w, 17.0), &free, 11.0, t.soft, N, AL); if q.w > w + 90.0 { ui.text(r(q.right() - 86.0, q.y + 34.0, 86.0, 17.0), &when, 11.0, t.faint, W, AR); }
            }
        }
        if let Some(d) = pick { self.choose(cx, &d); }
    }
    fn tree(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; ui.panel(at); let mut p = at.inset(1.0, 1.0); let mut bar = p.cut_top(48.0).inset(13.0, 0.0); let root = self.root(); let has = !root.is_empty() && self.nodes.contains_key(&root); let busy = self.fresh.is_some();
        if (has || busy) && ui.press_l(id("scan", 0), &mut bar, if busy { "Scanning…" } else { "Scan again" }, "", if busy { How::Off } else { How::Main }) { self.scan(cx); }
        if has && ui.press_r(id("explorer", 0), &mut bar, if cfg!(windows) { "Open in Explorer" } else { "Open folder" }, "", How::Plain) { let i = self.nodes.get(&self.sel).map_or(0, |n| n.i); self.ask(cx, "show", json!({ "Show": [i, null] })); }
        if has { if ui.press_r(id("table", 0), &mut bar, "Export", "", How::Plain) { let (i, name) = (self.nodes.get(&self.sel).map_or(0, |n| n.i), self.sel.replace(SEP, " ")); use crate::menu::{item, Act}; let job = |excel: bool| Act::Work("disk", "table".into(), Job::Disk(json!({ "Table": i, "name": name, "excel": excel }))); cx.menu(ui.mouse, vec![item("apps", "For Excel (.xlsx)", job(true)), item("log", "As a text table (.csv)", job(false))]); }
            let w = ui.find_r(id("find file", 0), &mut bar, "Find a file or folder", 210.0); if w != self.words { self.words = w.clone(); self.deep = false; if w.is_empty() { self.hits = None; } } let small = self.hits.as_ref().is_some_and(|h| h.words == w && h.small.is_some() == self.deep); if !w.is_empty() && !small { self.pace(cx, "search", json!({ "Search": { "words": w, "small": self.deep } }), 0.15); ui.again(0.05); } }
        if let Some(p) = self.fresh.as_ref().or(self.shown.as_ref()) { let s = if busy { format!("{}, {} files", bytes(p.bytes), count(p.files)) } else { format!("{} files, scanned {} in {:.1} s{}", count(p.files), day(p.when), p.millis / 1000.0, if p.closed > 0 { format!(", {} folders closed to you", count(p.closed)) } else { String::new() }) }; ui.word(bar, &s, 13.0, t.soft); }
        if let Some(f) = &self.fresh { let used = cx.shot.as_ref().and_then(|s| s.volumes.iter().find(|v| v.name == f.root)).map_or(1.0, |v| v.used as f64); let c = p.cut_top(4.0); ui.meter(c.inset(14.0, 0.0), f.bytes / used.max(1.0), t.rx); }
        if !has {
            let c = p.centre(p.w.min(460.0), 110.0); if busy { ui.loads(p, "Reading the first folders"); return; } if cx.waits("disk", "saved") { ui.loads(p, "Looking for the last scan"); return; } ui.sign("disk", c.x + c.w / 2.0 - 13.0, c.y - 20.0, 26.0, t.soft); { ui.text(r(c.x, c.y + 16.0, c.w, 22.0), "See what fills this drive. The result is kept,", 14.0, t.soft, W, AC); ui.text(r(c.x, c.y + 36.0, c.w, 22.0), "so it is there at once next time.", 14.0, t.soft, W, AC); let s = format!("Scan {}", self.drive); let w = Ui::press_width(&s, ""); if !self.drive.is_empty() && ui.press(id("scan", 1), r(c.x + (c.w - w) / 2.0, c.y + 70.0, w, 34.0), &s, "", How::Main) { self.scan(cx); } } return;
        }
        if !self.words.is_empty() { return self.results(ui, cx, p); }
        // The columns that fit
        let some = if p.w > 860.0 { 6 } else if p.w > 700.0 { 5 } else { 3 }; let name = p.w - 28.0 - HEADS[1..some].iter().map(|h| h.2 + 12.0).sum::<f32>(); let mut xs = [0.0; 6]; let mut x = p.x + 12.0 + name; for (i, h) in HEADS.iter().enumerate().take(some).skip(1) { x += 12.0; xs[i] = x; x += h.2; }
        let head = p.cut_top(32.0); for (i, h) in HEADS.iter().enumerate().take(some) { let c = if i == 0 { r(head.x + 14.0, head.y, 200.0, head.h) } else { r(xs[i], head.y, h.2, head.h) }; let on = i != 1 && self.order == i; let hit = ui.spot(id("disk head", i), c, h.1, 5.0, 0, 0); let up = self.turned != (i == 0); ui.text(c, &if on { format!("{} {}", h.1, if up { "↑" } else { "↓" }) } else { h.1.into() }, 13.0, if on || hit.over { t.ink } else { t.soft }, W, if i < 2 { AL } else { AR }); if hit.click { let i = if i == 1 { 2 } else { i }; self.turned = self.order == i && !self.turned; self.order = i; self.arrive(cx); } }
        ui.rect(r(p.x, p.y - 1.0, p.w, 1.0), t.hair2, 0, 0.0);
        // Every open folder with what is in it, one under the other
        enum L { Row(String, Row, usize, f64), More(String, usize, usize) } let all = self.whole.as_ref().map_or(1.0, |w| w.tree.s).max(1.0); let top = &self.nodes[&root]; let mut flat = vec![L::Row(root.clone(), Row { i: Some(0), n: root.clone(), s: all, f: self.whole.as_ref().map_or(0, |w| w.tree.f), d: top.rows.iter().map(|x| x.d + x.i.is_some() as u64).sum(), at: top.rows.iter().map(|x| x.at).max().unwrap_or(0), t: 0 }, 0, all)];
        fn walk(d: &Disk, p: &str, size: f64, deep: usize, out: &mut Vec<L>) { let n = &d.nodes[p]; for x in &n.rows { let q = join(p, &x.n); let open = x.i.is_some() && d.open.contains(&q) && d.nodes.contains_key(&q); out.push(L::Row(q.clone(), x.clone(), deep, size.max(1.0))); if open && deep < 60 { walk(d, &q, x.s, deep + 1, out); } } if n.rows.len() < n.total { out.push(L::More(p.into(), n.total - n.rows.len(), deep)); } }
        if self.open.contains(&root) { walk(self, &root, all, 1, &mut flat); } let key = id("tree", 0); let list = r(p.x, p.y, p.w, p.h - 4.0);
        if let Some(s) = self.seek.clone() { match flat.iter().position(|l| matches!(l, L::Row(p, ..) if *p == s)) { Some(i) => { ui.scroll_to(key, i as f32 * ROW - list.h / 2.0 + 15.0); self.seek = None; ui.again(0.008); } None => { let up = above(&s); if let Some((i, n, all)) = self.nodes.get(&up).map(|n| (n.i, n.rows.len(), n.total)) { if n < all { self.list(cx, &up, i, n); } else { self.seek = None; } } } } }
        let mark = if self.marked.is_empty() { self.sel.clone() } else { self.marked.clone() }; let mut act = None; enum Do { Turn(String, u32), Mark(String), Show(String, String), More(String) }
        ui.scroll(key, list, flat.len() as f32 * ROW, |ui, q| { let first = (((list.y - q.y) / ROW).floor().max(0.0)) as usize; for (k, l) in flat.iter().enumerate().skip(first).take((list.h / ROW) as usize + 2) {
            let c = r(q.x + 6.0, q.y + k as f32 * ROW, q.w - 12.0, ROW - 1.0); let pad = |deep: usize| c.x + 4.0 + deep as f32 * 18.0;
            match l {
                L::More(p, left, deep) => { if ui.spot(id("more rows of", p), c, "Show more", 6.0, 0, t.raise).click { act = Some(Do::More(p.clone())); } ui.word(r(pad(*deep) + 20.0, c.y, 400.0, c.h), &format!("{} more, show the next {}", count(*left as u64), left.min(&300)), 13.0, t.soft); }
                L::Row(p, x, deep, all) => {
                    let folder = x.i.is_some(); let on = *p == mark; let hit = ui.spot_on(id("node", p), c, &x.n, 6.0, if on { t.lit() } else { 0 }, t.raise, on); let a = if *deep > 0 { self.about(p, folder) } else { Told::default() }; let left = pad(*deep);
                    if folder { ui.sign(if self.open.contains(p) { "down" } else { "right" }, left, c.mid() - 6.0, 12.0, t.faint); } if *deep == 0 { ui.sign("disk", left + 18.0, c.mid() - 8.0, 16.0, t.ink); } else { self.picture(ui, cx, &a, &x.n, folder, left + 18.0, c.mid(), 17.0); }
                    let end = at.x + 12.0 + name; let w = wide(&x.n, 13.5, W) + 4.0; ui.word(r(left + 42.0, c.y, (end - left - 42.0).max(20.0), c.h), &x.n, 13.5, t.ink); let note = if !a.note.is_empty() { a.note.clone() } else if !a.app.is_empty() && plain(&a.app) != plain(&x.n) { a.app.clone() } else { String::new() }; if left + 42.0 + w + 60.0 < end { ui.word(r(left + 50.0 + w, c.y, end - left - 52.0 - w, c.h), &note, 12.0, t.faint); }
                    let k = x.s / all; ui.meter(r(xs[1], c.mid() - 3.0, 92.0, 6.0), k, t.kinds[x.t.min(6)]); ui.num(r(xs[1] + 94.0, c.y, 56.0, c.h), &percent(k * 100.0), 12.0, t.soft); ui.num(r(xs[2], c.y, HEADS[2].2, c.h), &bytes(x.s), 13.0, t.ink);
                    if folder && some > 3 { ui.num(r(xs[3], c.y, HEADS[3].2, c.h), &count(x.f), 12.0, t.soft); ui.num(r(xs[4], c.y, HEADS[4].2, c.h), &count(x.d), 12.0, t.soft); } if some > 5 && x.at > 0 { ui.num(r(xs[5], c.y, HEADS[5].2, c.h), &day(x.at as f64), 12.0, t.soft); }
                    if hit.right { let m = items(cx, &if *deep == 0 { if p.ends_with(SEP) { p.clone() } else { format!("{p}{SEP}") } } else { p.clone() }, folder); cx.menu(ui.mouse, m); }
                    if hit.click { act = Some(match x.i { Some(i) => Do::Turn(p.clone(), i), None => Do::Mark(p.clone()) }); } if hit.twice && !folder { act = Some(Do::Show(p[..p.len() - x.n.len() - 1].into(), x.n.clone())); }
                }
            }
        } });
        match act {
            Some(Do::More(p)) => if let Some((i, n)) = self.nodes.get(&p).map(|n| (n.i, n.rows.len())) { self.list(cx, &p, i, n); }, Some(Do::Mark(p)) => self.marked = p, Some(Do::Show(up, n)) => { let i = self.nodes.get(&up).map_or(0, |n| n.i); self.ask(cx, "show", json!({ "Show": [i, n] })); }
            Some(Do::Turn(p, i)) => { self.marked.clear(); if self.open.contains(&p) && self.sel == p { self.open.remove(&p); } else { if !self.nodes.contains_key(&p) { self.list(cx, &p, i, 0); } self.open.insert(p.clone()); if self.sel != p { self.sel = p; self.see(cx, i); } } } None => {}
        }
    }
    /// What has these words in its name, instead of the tree.
    fn results(&mut self, ui: &mut Ui, cx: &mut Cx, mut p: R) {
        let t = ui.t; let Some(h) = self.hits.clone() else { ui.loads(p, "Looking"); return }; let s = h.small.clone(); let mut l: Vec<Hit> = h.hits.clone(); let all = h.n + s.as_ref().map_or(0, |s| s.all); if let Some(s) = &s { l.extend(s.hits.iter().cloned()); }
        let mut top = p.cut_top(40.0).inset(14.0, 0.0); if s.is_none() && ui.press_r(id("small too", 0), &mut top, "Files below 1 MB too", "", How::Plain) { self.deep = true; }
        ui.word(top, &format!("{} found{}{}", count(all), if all as usize > l.len() { format!(", the largest {}", l.len()) } else { String::new() }, if s.is_none() { ", folders and files of 1 MB and more" } else { "" }), 13.0, t.soft); if let Some(s) = s.filter(|s| !s.done) { let c = p.cut_top(4.0); ui.meter(c.inset(14.0, 0.0), s.folders / s.of.max(1.0), t.rx); }
        if l.is_empty() { ui.none(p, "Nothing with this name."); return; } let mut go = None;
        ui.scroll(id("found", 0), r(p.x, p.y, p.w, p.h - 4.0), l.len() as f32 * 44.0, |ui, q| for (i, x) in l.iter().enumerate() { let c = r(q.x + 6.0, q.y + i as f32 * 44.0, q.w - 14.0, 42.0); if !ui.seen(c) { continue; } let path = join(&x.path, &x.n); let folder = x.i.is_some(); let a = self.about(&path, folder); let hit = ui.spot(id("hit", &path), c, &x.n, 7.0, 0, t.raise); if hit.click { go = Some(x.clone()); } if hit.right { let m = items(cx, &path, folder); cx.menu(ui.mouse, m); }
            self.picture(ui, cx, &a, &x.n, folder, c.x + 8.0, c.mid(), 20.0); let w = c.w - 130.0; ui.word(r(c.x + 38.0, c.y + 3.0, w, 19.0), &x.n, 13.5, t.ink); ui.word(r(c.x + 38.0, c.y + 21.0, w, 17.0), &x.path, 12.0, t.soft); ui.num(r(c.right() - 84.0, c.y, 76.0, c.h), &bytes(x.s), 13.0, t.ink); });
        // The tree comes back, open at that place.
        if let Some(x) = go { ui.put(id("find file", 0), ""); self.words.clear(); self.hits = None; match x.i { Some(i) => self.ask(cx, "way", json!({ "Look": i })), None => self.ask(cx, format!("way {}", x.n), json!({ "Look": x.up })) } }
    }
    /// The same file in several places.
    fn same(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; let mut p = at.inset(14.0, 0.0); let root = self.root(); let known = self.twins.clone().filter(|w| w.root == root);
        let Some(w) = known else { let high = ui.para(r(p.x, p.y + 6.0, p.w, 0.0), "Files of 1 MB and more with exactly the same content. The system itself is left out. Nothing is deleted: you see where the copies are.", 13.0, t.soft); p.cut_top(high + 18.0); let mut b = p.cut_top(36.0); if ui.press_l(id("same go", 0), &mut b, "Look for copies", "", if self.fresh.is_some() { How::Off } else { How::Main }) { self.ask(cx, "same", json!({ "Same": true })); } return };
        let mut h = p.cut_top(if w.done { 58.0 } else { 74.0 }); let line = r(h.x, h.y + 58.0, h.w, 5.0); if w.done { if ui.press_r(id("same again", 0), &mut r(h.x, h.y, h.w, 36.0), "Again", "", How::Plain) { self.ask(cx, "same", json!({ "Same": true })); } } else { if ui.press_r(id("same stop", 0), &mut r(h.x, h.y, h.w, 36.0), "Stop", "", How::Red) { self.ask(cx, "same", json!({ "Same": false })); } ui.meter(line, w.read / w.of.max(1.0), t.rx); } h.cut_right(84.0);
        ui.text(r(h.x, h.y, h.w, 30.0), &bytes(w.extra), 21.0, t.ink, B, AL); ui.word(r(h.x, h.y + 31.0, h.w, 20.0), if w.done { "taken by copies" } else { "in copies so far" }, 13.0, t.soft); if w.groups.is_empty() { if w.done { ui.none(p, "No file is there twice."); } else { ui.loads(p, "Comparing"); } return; }
        let high: f32 = w.groups.iter().map(|g| 40.0 + g.at.len().min(20) as f32 * 24.0).sum(); let mut go = None;
        ui.scroll(id("twins", 0), r(at.x, p.y, at.w, p.h - 6.0), high, |ui, q| { let mut y = q.y; for g in &w.groups { let c = r(q.x + 14.0, y, q.w - 30.0, 32.0); y += 40.0 + g.at.len().min(20) as f32 * 24.0; if !ui.seen(r(c.x, c.y, c.w, y - c.y)) { continue; } ui.line(c.x, c.y, c.w); ui.art(&kind_of(&g.name, false), r(c.x, c.mid() - 6.0, 16.0, 16.0)); ui.word(r(c.x + 24.0, c.y + 2.0, c.w - 108.0, 32.0), &g.name, 13.5, t.ink); ui.num(r(c.right() - 84.0, c.y + 2.0, 84.0, 32.0), &format!("{} × {}", g.at.len(), bytes(g.size)), 12.0, t.ink);
            for (k, (i, dir, name)) in g.at.iter().take(20).enumerate() { let c = r(c.x + 16.0, c.y + 34.0 + k as f32 * 24.0, c.w - 16.0, 23.0); let path = join(dir, name); let hit = ui.spot(id("twin", &path), c, name, 5.0, 0, t.raise); if hit.over { ui.tip(&[(path.clone(), 0, false)]); } if hit.click { go = Some((*i, name.clone())); } if hit.right { let m = items(cx, &path, false); cx.menu(ui.mouse, m); } let short = if *name == g.name { dir.clone() } else { path }; ui.word(r(c.x + 8.0, c.y, c.w - 12.0, c.h), &tail(&short, c.w - 14.0), 12.0, t.soft); } } });
        if let Some((i, n)) = go { self.ask(cx, format!("way {n}"), json!({ "Look": i })); }
    }
    fn side(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; ui.panel(at); let mut p = at.inset(1.0, 1.0); let mut bar = p.cut_top(54.0).inset(13.0, 0.0); if let Some(i) = ui.pick_l("disk tab", &mut bar, &["Types", "Large", "Copies", "Clean", "Health"], [0, 1, 3, 4, 2][self.tab]) { let i = [0, 1, 4, 2, 3][i]; self.tab = i; self.sure = false; if i == 2 && self.wipe.is_none() { self.weigh(cx); } }
        if self.tab == 2 { return self.cleaning(ui, cx, p); } if self.tab == 3 { return self.health(ui, cx, p); } let Some(whole) = self.whole.clone() else { if self.fresh.is_some() || cx.waits("disk", "saved") { ui.loads(p, "Reading the drive"); } else { ui.none(p, "Scan the drive first."); } return }; let look = self.look.clone().unwrap_or_else(|| whole.clone());
        if self.tab == 4 { return self.same(ui, cx, p); }
        if self.tab == 1 {
            if look.largest.is_empty() { ui.none(p, "No file above 1 MB in here."); return; } let mut go = None;
            ui.scroll(id("largest", 0), r(p.x, p.y, p.w, p.h - 6.0), look.largest.len() as f32 * 48.0, |ui, q| for (i, x) in look.largest.iter().enumerate() { let c = r(q.x + 8.0, q.y + i as f32 * 48.0, q.w - 18.0, 46.0); if !ui.seen(c) { continue; } let path = join(&x.2, &x.1); let a = self.about(&path, false); let hit = ui.spot(id("large", &path), c, &x.1, 8.0, 0, t.raise); if hit.click { go = Some((x.0, x.1.clone())); } if hit.right { let m = items(cx, &path, false); cx.menu(ui.mouse, m); } self.picture(ui, cx, &a, &x.1, false, c.x + 8.0, c.mid(), 22.0); let w = c.w - 122.0; ui.word(r(c.x + 40.0, c.y + 4.0, w, 20.0), &x.1, 13.5, t.ink); ui.word(r(c.x + 40.0, c.y + 23.0, w, 18.0), if !a.note.is_empty() { &a.note } else if !a.app.is_empty() { &a.app } else { &x.2 }, 12.0, t.soft); ui.num(r(c.right() - 82.0, c.y, 74.0, c.h), &bytes(x.3), 13.0, t.ink); });
            if let Some((i, n)) = go { self.ask(cx, format!("way {n}"), json!({ "Look": i })); } return;
        }
        let sum = look.kinds.iter().sum::<f64>().max(1.0); let mut l: Vec<(usize, f64)> = look.kinds.iter().copied().enumerate().filter(|k| k.1 > 0.0).collect(); l.sort_by(|a, b| b.1.total_cmp(&a.1));
        ui.flow(id("types", 0), r(p.x, p.y, p.w, p.h - 6.0), |ui, q| {
            let top = q.y; let mut q = r(q.x + 14.0, q.y, q.w - 30.0, 1e6); let c = q.cut_top(26.0); let mut x = c.x; let room = c.w - 2.0 * (l.len() as f32 - 1.0); for (i, b) in &l { let w = ((b / sum) as f32 * room).max(1.0); ui.rect(r(x, c.y + 2.0, w, 18.0), t.kinds[*i], 0, w.min(4.0) / 2.0); x += w + 2.0; } q.cut_top(6.0);
            for (i, b) in &l { let c = q.cut_top(27.0); ui.rect(r(c.x, c.mid() - 5.0, 10.0, 10.0), t.kinds[*i], 0, 3.0); ui.word(r(c.x + 19.0, c.y, c.w - 150.0, c.h), KINDS[*i], 13.0, t.ink); ui.num(r(c.right() - 126.0, c.y, 76.0, c.h), &bytes(*b), 13.0, t.ink); ui.num(r(c.right() - 48.0, c.y, 48.0, c.h), &percent(b / sum * 100.0), 12.0, t.soft); }
            q.cut_top(12.0); let c = q.cut_top(26.0); ui.word(c, "Endings, whole drive", 13.0, t.soft); for (e, b, n, _) in &whole.endings { let c = q.cut_top(27.0); if !ui.seen(c) { continue; } ui.art(&kind_of(&format!("x.{e}"), false), r(c.x, c.mid() - 8.0, 16.0, 16.0)); ui.text(r(c.x + 26.0, c.y, c.w - 170.0, c.h), &if e.is_empty() { "none".into() } else { format!(".{e}") }, 13.0, t.ink, B, AL); ui.num(r(c.right() - 148.0, c.y, 66.0, c.h), &count(*n), 12.0, t.soft); ui.num(r(c.right() - 78.0, c.y, 78.0, c.h), &bytes(*b), 13.0, t.ink); } q.y - top
        });
    }
    /// How the disk is by its own account, and how fast it really is.
    fn health(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; cx.every("disk", "health", 60.0, || Job::Ask(Request::Health)); let on = self.bench["on"] == true; cx.every("disk", "bench", if on { 0.2 } else { 10.0 }, || Job::Tool(json!({ "disk": null }))); if on { ui.again(0.1); }
        let Some(s) = cx.shot.clone() else { return }; let letter = self.drive.clone(); let number = s.volumes.iter().find(|v| v.name == letter).and_then(|v| v.disk); let h = self.healths.iter().find(|h| Some(h.number) == number).cloned(); let b = self.bench.clone(); let mut start = None;
        ui.flow(id("health", &letter), r(at.x, at.y, at.w, at.h - 6.0), |ui, q| {
            let top = q.y; let mut p = r(q.x + 14.0, q.y, q.w - 30.0, 1e6);
            if let Some(h) = &h {
                let (state, why) = h.state(); let (word, ink) = match state { 1 => ("Good", 0xff2c_c06f), 2 => ("Keep an eye on it", t.fresh), 3 => ("Replace it", t.bad), _ => ("Not told", t.faint) };
                let c = p.cut_top(66.0); ui.dial(c.x, c.y + 2.0, 56.0, "ssd", Some(h.left.map_or(if state == 0 { 0.0 } else { 1.0 }, |l| l / 100.0).min(0.919))); ui.dot(c.x + 74.0, c.y + 15.0, 8.0, ink); ui.text(r(c.x + 84.0, c.y + 4.0, c.w - 84.0, 22.0), word, 16.0, t.ink, B, AL); ui.word(r(c.x + 70.0, c.y + 28.0, c.w - 70.0, 18.0), &h.name, 12.5, t.soft);
                let high = ui.para(r(p.x, p.y, p.w, 0.0), if state == 0 && (cfg!(unix) || !cx.counted()) { if cfg!(windows) { "Windows tells how a disk is only with administrator access." } else { "This system does not tell how the disk is." } } else { why }, 13.0, t.soft); p.cut_top(high + 8.0);
                let n = |v: Option<u64>| v.map(count); let facts = [("Life left", h.left.map(percent)), ("Temperature", h.heat.map(degrees)), ("Turned on for", h.hours.map(|v| if v < 48 { format!("{v} h") } else { format!("{} days", count(v / 24)) })), ("Started", n(h.starts).map(|v| format!("{v} times"))), ("Written so far", h.written.map(bytes)), ("Read so far", h.read.map(bytes)), ("Lost power suddenly", n(h.cut).map(|v| format!("{v} times"))), ("Bad places replaced", n(h.moved)), ("Bad places waiting", n(h.waits)), ("Errors not undone", n(h.errors))];
                for (name, v) in facts { let Some(v) = v else { continue }; let c = p.cut_top(27.0); ui.line(c.x, c.y, c.w); ui.word(c, name, 13.0, t.soft); ui.num(c, &v, 13.0, t.ink); }
            } else { let c = p.cut_top(if self.healths.is_empty() { 110.0 } else { 48.0 }); if self.healths.is_empty() && cx.waits("disk", "health") { ui.loads(c, "Asking the disk"); } else { ui.word(c, "This drive does not tell how it is.", 13.0, t.soft); } }
            p.cut_top(14.0); let here = b["drive"] == json!(letter); let busy = on && here; let mut c = p.cut_top(36.0); ui.text(r(c.x, c.y, 160.0, c.h), "Speed", 15.0, t.ink, B, AL);
            if busy { if ui.press_r(id("bench stop", 0), &mut c, "Stop", "", How::Red) { start = Some(json!("stop")); } } else if ui.press_r(id("bench go", 0), &mut c, &format!("Test {letter}"), "play", if on { How::Off } else { How::Main }) { start = Some(json!({ "start": letter, "size": self.how.0, "zeros": self.how.1 })); } if !busy && ui.press_r(id("bench more", 0), &mut c, "Options", "", How::Plain) { self.more = !self.more; } p.cut_top(6.0);
            if self.more && !busy { for (key, name, l, now) in [("bench size", "File", &["256 MB", "1 GB", "4 GB"][..], self.how.0), ("bench full of", "Full of", &["Random", "Zeros"][..], self.how.1 as usize)] { let mut c = p.cut_top(42.0); if let Some(i) = ui.pick_r(key, &mut c, l, now) { if key == "bench size" { self.how.0 = i; } else { self.how.1 = i == 1; } } ui.word(c, name, 13.0, t.soft); } p.cut_top(6.0); }
            let from = if busy { &b["going"] } else { &b["results"][letter.as_str()] }; let get = |k: &str| from[k].as_f64().or((busy && b["phase"] == json!(k)).then(|| b["now"].as_f64().unwrap_or(0.0)));
            // Large pieces and small ones are worlds apart, so each pair has its own scale.
            for (k, other, name, ink) in [("read", "write", "Read", t.rx), ("write", "read", "Write", t.tx), ("small_read", "small_write", "Read small files", t.rx), ("small_write", "small_read", "Write small files", t.tx)] { let c = p.cut_top(42.0); let v = get(k); let most = v.unwrap_or(0.0).max(get(other).unwrap_or(0.0)).max(1.0); ui.word(r(c.x, c.y + 4.0, c.w, 20.0), name, 13.0, if busy && b["phase"] == json!(k) { t.ink } else { t.soft }); ui.num(r(c.x, c.y + 4.0, c.w, 20.0), &v.map_or("0 B/s".into(), rate), 13.0, if v.is_some() { t.ink } else { t.faint }); ui.meter(r(c.x, c.y + 28.0, c.w, 5.0), v.unwrap_or(0.0) / most, ink); }
            let e = b["error"].as_str().filter(|e| here && !on && !e.is_empty()); let say = match (e, from["ts"].as_f64()) { (Some(e), _) => e.to_string(), _ if busy => format!("A file of up to {} is written and deleted again.", ["256 MB", "1 GB", "4 GB"][self.how.0]), (_, Some(w)) => format!("Measured {}{}.", ago(w, cx.now), from["size"].as_f64().map_or(String::new(), |s| format!(" with {} of {}", bytes(s), if from["zeros"] == true { "zeros" } else { "random data" }))), _ => format!("It writes a file of up to {} and deletes it again. That takes 15 seconds.", ["256 MB", "1 GB", "4 GB"][self.how.0]) }; p.cut_top(8.0); let high = ui.para(r(p.x, p.y, p.w, 0.0), &say, 12.5, if e.is_some() { t.bad } else { t.faint }); p.cut_top(high + 8.0); p.y - top
        });
        if let Some(v) = start { cx.job("disk", "bench", Job::Tool(json!({ "disk": v }))); }
    }
    /// Looks in every place at once; what is found shows up as it comes.
    fn weigh(&mut self, cx: &mut Cx) { self.junk = Some(Found::default()); self.had.clear(); self.sure = false; self.ask(cx, "junk", json!({ "Junk": { "fresh": true } })); }
    fn junk_picture(&self, ui: &mut Ui, cx: &mut Cx, j: &Junk, x: f32, mid: f32) { let k = plain(j.name.trim_end_matches(" cache").trim_end_matches(" downloads")); match self.by_name.get(&k).filter(|_| j.id != "temp" && j.id != "bin") { Some(i) => cx.icon(ui, &self.apps[*i].picture, x, mid, 20.0), None => { ui.art(&kind_of(if j.id == "bin" { "trash" } else { "temp" }, true), r(x, (mid - 10.0).round(), 20.0, 20.0)); } } }
    fn cleaning(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; let mut p = at.inset(14.0, 0.0); let tick = |ui: &mut Ui, x: f32, mid: f32, on: bool| { let c = r(x, (mid - 8.0).round(), 16.0, 16.0); ui.rect(c, if on { t.main().0 } else { 0 }, if on { t.main().0 } else { t.faint }, 5.0); if on { ui.sign("check", c.x + 2.0, c.y + 2.0, 12.0, t.main().2); } };
        if self.wipe.is_some() {
            let mut again = false; { let w = self.wipe.as_ref().unwrap(); let c = &w.now; let gone = c.all.files + c.all.left; let part = if c.done { 1.0 } else { (gone as f64 / w.files.max(1) as f64).min(1.0) }; let name = w.l.iter().find(|j| j.id == c.at).map(|j| j.name.clone());
            let h = p.cut_top(76.0); ui.text(r(h.x, h.y, h.w, 30.0), &format!("{} freed", bytes(c.all.bytes)), 21.0, t.ink, B, AL); let s = if c.done { format!("{} files deleted{}", count(c.all.files), if c.all.left > 0 { format!(", {} in use stayed", count(c.all.left)) } else { String::new() }) } else { format!("{}, {}", percent(part * 100.0), name.map_or("starting".into(), |n| format!("now {n}"))) }; ui.word(r(h.x, h.y + 31.0, h.w, 20.0), &s, 13.0, t.soft); ui.meter(r(h.x, h.y + 58.0, h.w, 6.0), part, t.rx);
            let end = p.cut_low(56.0); if c.done { let mut b = end; again = ui.press_l(id("look again", 0), &mut b, "Look again", "", How::Main); } else { ui.para(r(end.x, end.y + 8.0, end.w, 0.0), "You can go on working. It also goes on when you leave this page.", 13.0, t.soft); }
            ui.scroll(id("sweeps", 0), r(p.x - 6.0, p.y, p.w + 16.0, p.h), w.l.len() as f32 * 54.0, |ui, q| for (i, j) in w.l.iter().enumerate() { let q = r(q.x + 6.0, q.y + i as f32 * 54.0, q.w - 16.0, 52.0); let own = c.by.get(&j.id); let done = c.done || own.is_some() && c.at != j.id; let k = if done { 1.0 } else { own.map_or(0.0, |o| ((o.files + o.left) as f64 / j.files.max(1) as f64).min(1.0)) }; tick(ui, q.x, q.mid(), done); self.junk_picture(ui, cx, j, q.x + 27.0, q.mid()); let w = q.w - 140.0; ui.word(r(q.x + 57.0, q.y + 3.0, w, 19.0), &j.name, 13.5, t.ink); let left = own.map_or(0, |o| o.left);
                ui.word(r(q.x + 57.0, q.y + 21.0, w, 17.0), &if done { if left > 0 { format!("Done, {} in use", count(left)) } else { "Done".into() } } else if c.at == j.id { format!("Deleting, {}", percent(k * 100.0)) } else { "Waits".into() }, 12.0, t.soft); ui.meter(r(q.x + 57.0, q.y + 41.0, w, 4.0), k, t.rx); ui.num(r(q.right() - 80.0, q.y, 80.0, 44.0), &bytes(own.map_or(0.0, |o| o.bytes)), 13.0, t.ink); }); } if again { self.wipe = None; self.weigh(cx); } return;
        }
        let Some(j) = self.junk.clone() else { self.weigh(cx); return }; let picked: Vec<Junk> = j.all.iter().filter(|x| self.chosen.contains(&x.id) && x.running.is_empty()).cloned().collect(); let size: f64 = picked.iter().map(|j| j.bytes).sum();
        let h = p.cut_top(if j.done { 60.0 } else { 74.0 }); ui.text(r(h.x, h.y, h.w, 30.0), &bytes(j.all.iter().map(|j| j.bytes).sum()), 21.0, t.ink, B, AL); let s = if j.done { format!("can go, in {} places", j.all.len()) } else { format!("found so far. Looking in {}…", if j.looking.is_empty() { "all places".into() } else { j.looking.iter().take(2).cloned().collect::<Vec<_>>().join(" and ") }) }; ui.word(r(h.x, h.y + 31.0, h.w, 20.0), &s, 13.0, t.soft); if !j.done { ui.meter(r(h.x, h.y + 58.0, h.w, 5.0), (j.places - j.looking.len().min(j.places)) as f64 / j.places.max(1) as f64, t.rx); }
        let mut end = p.cut_low(56.0); let can = !picked.is_empty() && j.done; let sure = self.sure && can; let words = if sure { format!("Delete {} for good", bytes(size)) } else { format!("Clean {}", bytes(size)) }; let go = ui.press_l(id("clean", 0), &mut end, &words, "", if !can { How::Off } else if sure { How::Red } else { How::Main }); if sure && ui.press_l(id("not clean", 0), &mut end, "Cancel", "", How::Plain) { self.sure = false; } if !sure { ui.word(end, "Files in use stay.", 12.0, t.soft); }
        ui.line(p.x, p.low(), p.w); let mut turn = None; if j.done && j.all.is_empty() { ui.none(p, "Nothing to clean away."); }
        ui.scroll(id("junks", 0), r(p.x - 6.0, p.y, p.w + 16.0, p.h - 1.0), j.all.len() as f32 * 48.0, |ui, q| for (i, x) in j.all.iter().enumerate() { let q = r(q.x, q.y + i as f32 * 48.0, q.w - 6.0, 46.0); let on = self.chosen.contains(&x.id) && x.running.is_empty(); let hit = if x.running.is_empty() { ui.spot_on(id("junk", &x.id), q, &x.name, 8.0, 0, t.raise, on) } else { Touch::default() }; if hit.click { turn = Some(x.id.clone()); } if hit.over && !x.path.is_empty() { ui.tip(&[(x.path.clone(), 0, false)]); } tick(ui, q.x + 6.0, q.mid(), on); self.junk_picture(ui, cx, x, q.x + 33.0, q.mid()); let w = q.w - 146.0; ui.word(r(q.x + 63.0, q.y + 4.0, w, 20.0), &x.name, 13.5, if x.running.is_empty() { t.ink } else { t.faint }); ui.word(r(q.x + 63.0, q.y + 23.0, w, 18.0), if x.running.is_empty() { &x.about } else { "Close the browser first" }, 12.0, t.soft); ui.num(r(q.right() - 84.0, q.y, 76.0, q.h), &bytes(x.bytes), 13.0, t.ink); });
        if let Some(i) = turn { self.sure = false; if !self.chosen.remove(&i) { self.chosen.insert(i); } }
        if go { if !sure { self.sure = true; } else { self.sure = false; let ids: Vec<String> = picked.iter().map(|j| j.id.clone()).collect(); let files = picked.iter().map(|j| j.files).sum(); self.wipe = Some(Wipe { l: picked, now: Cleaning::default(), files }); self.ask(cx, "clean", json!({ "Clean": ids })); } }
    }

    /// Lays out the map: which piece stands where. Folders with room show what is in them.
    fn spread(&self, look: &Look, at: R) -> Vec<Tile> {
        fn field(p: &Piece, up: &Place, at: R, deep: usize, out: &mut Vec<Tile>) {
            if at.w < 0.5 || at.h < 0.5 { return; }
            // Folders with nearly nothing but one more folder in them are drawn as one, under the outer name.
            // When one large file is at the end of it, the file is drawn: its name says more.
            let into = |q: &Piece, up: &Place| -> Place { let mut w = up.0.clone(); w.push((q.i.unwrap(), q.n.clone())); (w, join(&up.1, &q.n)).into() };
            let (mut q, mut qup) = (p, up.clone()); while q.i.is_some() && q.k.first().is_some_and(|k| k.s > q.s * 0.94 && k.m == 0) { qup = into(q, &qup); q = &q.k[0]; }
            let single = !std::ptr::eq(p, q); let (shown, up) = if single && q.i.is_none() { (q, &qup) } else { (p, up) };
            let kids: &[Piece] = if single && q.i.is_some() { &q.k } else { &shown.k }; let open = shown.i.is_some() && !kids.is_empty() && deep < 9 && at.w > 18.0 && at.h > 18.0;
            out.push(Tile { at, up: up.clone(), i: shown.i, s: shown.s, f: shown.f, t: shown.t.min(6) as u8, m: shown.m, name: shown.n.as_str().into(), open }); if !open { return; }
            let up = if single && q.i.is_some() { into(q, &qup) } else { into(shown, up) }; let l: Vec<&Piece> = kids.iter().filter(|k| k.s > 0.0).collect(); for (p, b) in l.iter().zip(lay(&l.iter().map(|p| p.s).collect::<Vec<_>>(), if titled(at) { r(at.x + 4.0, at.y + 26.0, at.w - 8.0, at.h - 30.0) } else { at.inset(2.0, 2.0) })) { field(p, &up, b, deep + 1, out); }
        }
        let l: Vec<&Piece> = look.tree.k.iter().filter(|k| k.s > 0.0).collect(); let mut out = vec![]; let base: Place = (look.path.clone(), way_path(&look.path)).into(); for (p, b) in l.iter().zip(lay(&l.iter().map(|p| p.s).collect::<Vec<_>>(), r(0.0, 0.0, at.w, at.h))) { field(p, &base, b, 0, &mut out); } out.shrink_to_fit(); out
    }
    fn map(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; ui.panel(at); let mut bar = r(at.x + 14.0, at.y + 3.0, at.w - 26.0, 44.0); let stage = r((at.x + 14.0).round(), (at.y + 48.0).round(), (at.w - 28.0).floor(), (at.h - 62.0).floor());
        if ui.press_r(id("grow", 0), &mut bar, if self.full { "Leave full view" } else { "Full view" }, if self.full { "shrink" } else { "grow" }, How::Plain) { self.full = !self.full; } let Some(look) = self.look.clone().or_else(|| self.whole.clone()) else { return };
        let words: f32 = KINDS.iter().map(|k| wide(k, 12.0, W) + 32.0).sum(); if bar.w > words + 320.0 { let c = bar.cut_right(words); let mut x = c.x; for i in [1, 2, 3, 4, 5, 6, 0] { ui.rect(r(x, c.mid() - 5.0, 10.0, 10.0), t.kinds[i], 0, 3.0); ui.word(r(x + 16.0, c.y, 200.0, c.h), KINDS[i], 12.0, t.soft); x += wide(KINDS[i], 12.0, W) + 32.0; } }
        let (mut x, mut go) = (bar.x, None); let n = look.path.len(); let skip = n.saturating_sub(5); for (k, (_, name)) in look.path.iter().enumerate().skip(skip) { let name: &str = if name.is_empty() { std::path::MAIN_SEPARATOR_STR } else { name }; if k > skip { ui.word(r(x, bar.y, 12.0, bar.h), "›", 14.0, t.faint); x += 13.0; } let w = wide(name, 14.0, W).min(220.0) + 4.0; if x + w > bar.right() { break; } let hit = ui.spot(id("crumb", k), r(x - 2.0, bar.mid() - 13.0, w + 4.0, 26.0), name, 5.0, 0, 0); ui.word(r(x, bar.y, w + 4.0, bar.h), name, 14.0, if k + 1 == n || hit.over { t.ink } else { t.soft }); if hit.click { go = Some((look.path[..k + 1].to_vec(), None)); } x += w + 5.0; } ui.text(r(x + 8.0, bar.y, 90.0, bar.h), &bytes(look.tree.s), 13.0, t.soft, N, AL);
        if stage.w < 20.0 || stage.h < 20.0 { return; } let stamp = id("", (self.version, stage.w as i32, stage.h as i32)); if self.tiles.0 != stamp { self.tiles = (stamp, self.spread(&look, stage)); } let tiles = std::mem::take(&mut self.tiles.1); if tiles.is_empty() { ui.none(stage, "Only small files in here. The tree above has all of them."); }
        let hit = ui.hit(id("map of files", 0), stage); let on = if hit.over { let m = (ui.mouse.0 - stage.x, ui.mouse.1 - stage.y); tiles.iter().rev().find(|b| b.at.has(m)) } else { None };
        let pic = ui.kept(id("file map", 0), id("", (stamp, t.panel, t.raise)), |k| { let mut m = Pixmap::new(((stage.w * k) as u32).max(1), ((stage.h * k) as u32).max(1)).unwrap(); for b in &tiles {
            let c = b.at; let gap = if c.w.min(c.h) > 9.0 { 1.0 } else if c.w.min(c.h) > 3.0 { 0.5 } else { 0.15 }; let q = r(c.x + gap, c.y + gap, (c.w - 2.0 * gap).max(0.6), (c.h - 2.0 * gap).max(0.6)); let (fill, a) = if b.open { (t.raise, 255) } else { (t.kinds[b.t as usize], if b.m > 0 { 76 } else { 224 }) }; if q.w < 3.0 || q.h < 3.0 { graph::flat(&mut m, [(q.x * k) as i32, (q.y * k) as i32, (q.w * k).ceil() as i32, (q.h * k).ceil() as i32], fill & 0xff_ffff, a); continue; }
            let round = 5f32.min(q.w / 3.0).min(q.h / 3.0); let Some(p) = soft(q, round) else { continue }; let by = Transform::from_scale(k, k); m.fill_path(&p, &chart::paint(fill & 0xff_ffff, a), FillRule::Winding, by, None); if b.open { m.stroke_path(&p, &chart::paint(t.hair2 & 0xff_ffff, 255), &Stroke { width: 0.8, ..Default::default() }, by, None); }
        } chart::image(&m) }); ui.picture(stage, pic, true, 0);
        for b in &tiles {
            let c = b.at; if c.w < 50.0 || c.h < 24.0 || b.open && !titled(c) { continue; } let q = r(stage.x + c.x + 8.0, stage.y + c.y + 6.0, c.w - 13.0, if b.open { 18.0 } else { c.h - 9.0 }); if b.m > 0 { ui.word(r(q.x, q.y, q.w, 17.0), &format!("{} smaller", count(b.m)), 12.0, t.ink); if c.h > 42.0 { ui.text(r(q.x, q.y + 16.0, q.w, 16.0), &bytes(b.s), 11.0, t.soft, N, AL); } continue; }
            let (ink, less) = if b.open { (t.ink, t.soft) } else { (ON, ON) }; let folder = b.file().is_none(); let a = self.about(&b.path(), folder); let tall = q.h >= 34.0 && q.w > 44.0 && !folder || q.h >= 60.0; let large = tall && q.h > 74.0 && q.w > 90.0; let s = if large { 26.0 } else { 14.0 }; self.picture(ui, cx, &a, &b.name, folder, q.x, q.y + if large { 17.0 } else { 9.0 }, s); let x = q.x + s + 7.0; let w = q.right() - x; let size = bytes(b.s); let own = wide(&b.name, 12.0, B);
            ui.text(r(x, q.y, w, 17.0), &b.name, 12.0, ink, B, AL); if tall { ui.text(r(x, q.y + 16.0, w, 16.0), &size, 11.0, less, N, AL); if !a.note.is_empty() && q.h > 56.0 { ui.word(r(if large { q.x } else { x }, q.y + 34.0, q.right() - if large { q.x } else { x }, 16.0), &a.note, 11.0, less); } } else if own + 80.0 < w { ui.text(r(x + own + 9.0, q.y, 70.0, 17.0), &size, 11.0, less, N, AL); }
        }
        if let Some(b) = on {
            let c = r(stage.x + b.at.x, stage.y + b.at.y, b.at.w, b.at.h); if c.w.min(c.h) < 10.0 { let c = r(c.x - 2.0, c.y - 2.0, c.w + 4.0, c.h + 4.0); ui.rect(c, t.ink, 0, 2.0); } else { ui.rect(c, 0, t.ink, 6.0); } let a = if b.m > 0 { Told::default() } else { self.about(&b.path(), b.file().is_none()) }; let last = if !a.note.is_empty() { a.note } else if !a.app.is_empty() { a.app } else if b.m > 0 { "Click to see all of them in the tree".into() } else if b.file().is_none() { format!("{} files", count(b.f)) } else { KINDS[b.t as usize].into() };
            ui.tip(&[(if b.m > 0 { format!("{} smaller files", count(b.m)) } else { b.name.to_string() }, 0, false), (format!("{}  {}", bytes(b.s), percent(b.s / look.tree.s.max(1.0) * 100.0)), 0, true), (last, 0, false)]); if hit.click { go = Some((b.way(), b.file().map(String::from))); } if hit.right && b.m == 0 { let m = items(cx, &b.path(), b.file().is_none()); cx.menu(ui.mouse, m); }
        }
        self.tiles.1 = tiles; if let Some((way, file)) = go { self.reveal(cx, &way, file.as_deref()); }
    }
}
/// The end of a path, which says more than its beginning.
fn tail(s: &str, room: f32) -> String { if wide(s, 12.0, W) <= room { return s.into(); } let l: Vec<char> = s.chars().collect(); let mut n = l.len(); while n > 4 { n -= 1 + n / 24; let q: String = std::iter::once('…').chain(l[l.len() - n..].iter().copied()).collect(); if wide(&q, 12.0, W) <= room { return q; } } s.into() }
/// A rectangle with round corners.
fn soft(q: R, c: f32) -> Option<Path> { let mut b = PathBuilder::new(); let (x, y, e, l) = (q.x, q.y, q.right(), q.low()); b.move_to(x + c, y); b.line_to(e - c, y); b.quad_to(e, y, e, y + c); b.line_to(e, l - c); b.quad_to(e, l, e - c, l); b.line_to(x + c, l); b.quad_to(x, l, x, l - c); b.line_to(x, y + c); b.quad_to(x, y, x + c, y); b.close(); b.finish() }
