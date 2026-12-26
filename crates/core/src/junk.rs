//! Files nobody misses: temporary ones, caches, crash reports. Only the places in `places` are ever touched,
//! links are not followed, and what a program has open stays.
use crate::{disk::read, win::{folder, process, Place}};
use serde::Serialize;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard}};
use windows_sys::Win32::UI::Shell::*;

const DAY: u32 = 86400;
struct Spot { id: &'static str, name: &'static str, about: &'static str, /** Chosen from the start. */ on: bool, /** Younger files stay. */ age: u32, /** Must not be running. */ closed: &'static str, at: Vec<PathBuf>, /** Belongs to another entry. */ not: Vec<PathBuf> }
#[derive(Serialize, Debug, Default, Clone)]
pub struct Junk { pub id: String, pub name: String, pub about: String, pub on: bool, pub bytes: u64, pub files: u64, pub path: String, /** This program has to be closed first. */ pub running: String }
#[derive(Serialize, Debug, Default, PartialEq, Clone)]
pub struct Cleaned { pub bytes: u64, pub files: u64, /** Files that are in use or not ours. */ pub left: u64 }

/// What has been found so far, and where it still looks.
#[derive(Serialize, Debug, Default, Clone)]
pub struct Found { pub all: Vec<Junk>, pub looking: Vec<String>, pub places: usize, pub done: bool }
/// What has been cleaned so far, for each entry and in all.
#[derive(Serialize, Debug, Default, Clone)]
pub struct Cleaning { /** The entry it works on. */ pub at: String, pub by: HashMap<String, Cleaned>, pub all: Cleaned, pub done: bool }
fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

fn places() -> Vec<Spot> {
    let (Some(local), Some(home), Some(data)) = (folder(Place::Local), folder(Place::Home), folder(Place::Data)) else { return vec![] };
    let l = |p: &str| local.join(p);
    let dumps = vec![l(r"Temp\wsl-crashes"), l("CrashDumps")];
    let spot = |id, name, about, on, age, closed, at| Spot { id, name, about, on, age, closed, at, not: vec![] };
    let browser = |id, name, exe, dir: &str| {
        let mut at = vec![];
        for p in std::fs::read_dir(l(dir)).into_iter().flatten().flatten() { let p = p.path(); if p.join("Preferences").is_file() { at.extend(["Cache", "Code Cache", "GPUCache"].map(|c| p.join(c))); } }
        spot(id, name, "Pages load a little slower the first time. Sign-ins and history stay.", false, 0, exe, at)
    };
    let mut firefox = vec![];
    for p in std::fs::read_dir(l(r"Mozilla\Firefox\Profiles")).into_iter().flatten().flatten() { firefox.push(p.path().join("cache2")); }
    vec![
        Spot { not: dumps.clone(), ..spot("temp", "Temporary files", "Left behind by programs. Only files older than 3 days.", true, 3 * DAY, "", vec![l("Temp")]) },
        spot("dumps", "Crash dumps", "Memory of programs that crashed, for their makers.", true, 0, "", dumps),
        spot("reports", "Windows error reports", "Already sent, or waiting to be sent.", true, 0, "", vec![data.join(r"Microsoft\Windows\WER\ReportArchive"), data.join(r"Microsoft\Windows\WER\ReportQueue"), l(r"Microsoft\Windows\WER")]),
        spot("shaders", "Shader caches", "Games and graphics programs build them again, and may stutter once.", false, 0, "", vec![l(r"NVIDIA\DXCache"), l(r"NVIDIA\GLCache"), l("D3DSCache"), l(r"AMD\DxCache")]),
        browser("chrome", "Google Chrome cache", "chrome.exe", r"Google\Chrome\User Data"),
        browser("edge", "Microsoft Edge cache", "msedge.exe", r"Microsoft\Edge\User Data"),
        browser("brave", "Brave cache", "brave.exe", r"BraveSoftware\Brave-Browser\User Data"),
        spot("firefox", "Firefox cache", "Pages load a little slower the first time. Sign-ins and history stay.", false, 0, "firefox.exe", firefox),
        spot("npm", "npm downloads", "Fetched again when a project needs them.", false, 0, "", vec![l(r"npm-cache\_cacache")]),
        spot("pip", "Python downloads", "Fetched again when a project needs them.", false, 0, "", vec![l(r"pip\cache")]),
        spot("yarn", "Yarn downloads", "Fetched again when a project needs them.", false, 0, "", vec![l(r"Yarn\Cache")]),
        spot("cargo", "Rust downloads", "Fetched again when a project needs them.", false, 0, "", vec![home.join(r".cargo\registry\cache")]),
        spot("go", "Go build cache", "Built again when a project needs it.", false, 0, "", vec![l("go-build")]),
    ]
}
/// Calls `each` for every file that may go. Afterwards, with `tidy`, empty folders go too.
fn walk(dir: &Path, s: &Spot, now: u32, tidy: bool, each: &mut dyn FnMut(&Path, u64)) {
    fn into(dir: &Path, top: bool, s: &Spot, now: u32, tidy: bool, buf: &mut [u64], each: &mut dyn FnMut(&Path, u64)) {
        if s.not.iter().any(|n| n == dir) { return; }
        let Some(l) = read(&format!("{}\\", dir.display()), buf) else { return };
        for e in l {
            let p = dir.join(&e.name);
            if e.dir { into(&p, false, s, now, tidy, buf, each); }
            else if s.age == 0 || now.saturating_sub(e.made.max(e.changed)) > s.age { each(&p, e.size); }
        }
        // Only works when it is empty. A new folder may be waiting for its files.
        if tidy && !top && (s.age == 0 || std::fs::metadata(dir).and_then(|m| m.created()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t.as_secs() > s.age as u64))) { let _ = std::fs::remove_dir(dir); }
    }
    // The place itself must be a real folder too.
    if !std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) { return; }
    into(dir, true, s, now, tidy, &mut vec![0u64; 16 * 1024], each);
}
fn bin() -> SHQUERYRBINFO { unsafe { let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..std::mem::zeroed() }; SHQueryRecycleBinW(std::ptr::null(), &mut q); q } }
fn running(l: &[process::Raw], exe: &str) -> bool { !exe.is_empty() && l.iter().any(|p| p.name.eq_ignore_ascii_case(exe)) }

/// Looks in all places at once, in the background.
pub fn look() -> Arc<Mutex<Found>> {
    let out = Arc::new(Mutex::new(Found::default()));
    let o = out.clone();
    std::thread::spawn(move || {
        let (now, procs) = (crate::now() as u32, process::list());
        let spots = places();
        { let mut f = open(&o); f.places = spots.len() + 1; f.looking = spots.iter().map(|s| s.name.to_string()).chain(["Recycle Bin".into()]).collect(); }
        let found = |j: Junk| { let mut f = open(&o); f.looking.retain(|n| *n != j.name); if j.files > 0 { f.all.push(j); f.all.sort_by_key(|j| std::cmp::Reverse(j.bytes)); } };
        std::thread::scope(|t| {
            t.spawn(|| { let q = bin(); found(Junk { id: "bin".into(), name: "Recycle Bin".into(), about: "What you deleted, on all drives. It can not be brought back afterwards.".into(), bytes: q.i64Size.max(0) as u64, files: q.i64NumItems.max(0) as u64, ..Default::default() }) });
            for s in &spots { t.spawn(|| {
                let mut j = Junk { id: s.id.into(), name: s.name.into(), about: s.about.into(), on: s.on, running: if running(&procs, s.closed) { s.closed.into() } else { String::new() }, path: s.at.iter().find(|p| p.exists()).map(|p| p.display().to_string()).unwrap_or_default(), ..Default::default() };
                for a in &s.at { walk(a, s, now, false, &mut |_, n| { j.bytes += n; j.files += 1; }); }
                found(j);
            }); }
        });
        open(&o).done = true;
    });
    out
}
/// Deletes in the background, one entry after the other.
pub fn clean(ids: Vec<String>) -> Arc<Mutex<Cleaning>> {
    let out = Arc::new(Mutex::new(Cleaning::default()));
    let o = out.clone();
    std::thread::spawn(move || {
        let (now, procs) = (crate::now() as u32, process::list());
        for s in places().iter().filter(|s| ids.iter().any(|i| i == s.id) && !running(&procs, s.closed)) {
            open(&o).at = s.id.into();
            empty(s, now, &o);
            open(&o).by.entry(s.id.into()).or_default();
        }
        if ids.iter().any(|i| i == "bin") {
            open(&o).at = "bin".into();
            let q = bin();
            let ok = q.i64NumItems == 0 || unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) } == 0;
            note(&o, "bin", if ok { Cleaned { bytes: q.i64Size as u64, files: q.i64NumItems as u64, left: 0 } } else { Cleaned { left: q.i64NumItems as u64, ..Default::default() } });
        }
        let mut c = open(&o);
        (c.at, c.done) = (String::new(), true);
    });
    out
}
fn note(o: &Mutex<Cleaning>, id: &str, n: Cleaned) { let mut c = open(o); let c = &mut *c; if !c.by.contains_key(id) { c.by.insert(id.into(), Cleaned::default()); } for t in [c.by.get_mut(id).unwrap(), &mut c.all] { t.bytes += n.bytes; t.files += n.files; t.left += n.left; } }
fn empty(s: &Spot, now: u32, o: &Mutex<Cleaning>) { for a in &s.at { walk(a, s, now, true, &mut |p, n| note(o, s.id, if std::fs::remove_file(p).is_ok() { Cleaned { bytes: n, files: 1, left: 0 } } else { Cleaned { left: 1, ..Default::default() } })); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_takes_what_it_may() {
        let dir = std::env::temp_dir().join(format!("whoisthere-junk-{}", std::process::id()));
        let (place, other) = (dir.join("place"), dir.join("other"));
        for d in [place.join(r"sub\deep"), place.join("mine"), other.clone()] { std::fs::create_dir_all(d).unwrap(); }
        for f in [place.join("a.tmp"), place.join(r"sub\deep\b.tmp"), place.join(r"mine\keep.dmp"), place.join("open.tmp"), other.join("keep.txt")] { std::fs::write(f, [1u8; 5000]).unwrap(); }
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(place.join("link")).arg(&other).output().unwrap().status.success());
        use std::os::windows::fs::OpenOptionsExt;
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(place.join("open.tmp")).unwrap(); // others may read, not delete
        let s = |age| Spot { id: "x", name: "", about: "", on: true, age, closed: "", at: vec![place.clone()], not: vec![place.join("mine")] };
        let c = Mutex::new(Cleaning::default());
        empty(&s(3 * DAY), crate::now() as u32, &c);
        assert_eq!(open(&c).all, Cleaned::default()); // everything is too young
        empty(&s(0), crate::now() as u32, &c);
        { let c = open(&c); assert_eq!((c.all.files, c.by["x"].left), (2, 1)); }
        drop(held);
        assert!(!place.join("a.tmp").exists() && !place.join("sub").exists() && place.exists());
        assert!(place.join(r"mine\keep.dmp").exists() && other.join("keep.txt").exists() && place.join("link").exists());
        std::fs::remove_dir(place.join("link")).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn places_are_inside_the_home() {
        let (home, data) = (folder(Place::Home).unwrap(), folder(Place::Data).unwrap());
        let l = places();
        assert!(l.len() > 8);
        for p in l.iter().flat_map(|s| &s.at) { assert!((p.starts_with(&home) || p.starts_with(&data)) && p.components().count() >= home.components().count() + 2, "{p:?}"); }
    }
}
