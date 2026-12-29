// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What fills a drive, what can be cleaned away, and which programs are installed: asked by the page, answered as plain values.
use crate::backend;
use serde::Deserialize;
use serde_json::Value;
fn json(v: &impl serde::Serialize) -> Result<Value, String> { serde_json::to_value(v).map_err(|e| e.to_string()) }

#[derive(Deserialize)]
pub enum Disk {
    /** A new scan. The last one stays in view until it is ready. */ Start(String), /** The kept scan of a drive. */ Open(String), Saved, State, Look(u32),
    List { i: u32, order: String, turned: bool, from: usize }, Find(Vec<String>), /** Opens the folder in Explorer, with the file marked. */ Show(u32, Option<String>),
    /** The page is closed: the memory is given back, a running scan goes on. */ Leave, Apps, /** Browsers, games and other installed programs. */ Programs, /** Looks for files nobody needs, anew or as far as it is. */ Junk { fresh: bool }, Clean(Vec<String>), Cleaning,
    /// Folders and larger files by their name. With `small`, the drive is read again for the rest.
    Search { words: String, small: bool }, /** Writes what is below a folder to this file. */ Table(u32, String), /** Files that are there more than once: true begins, false ends, none tells how far it is. */ Same(Option<bool>),
}
pub fn answer(d: Disk) -> Result<Value, String> {
    use std::sync::Mutex;
    use whoisthere_core::{disk::{Hunt, Scan}, junk, same::Same, win::apps};
    #[derive(Default)]
    struct Now { shown: Option<Scan>, fresh: Option<Scan>, /** The page is closed. */ away: bool }
    static FOUND: Mutex<Option<std::sync::Arc<Mutex<junk::Found>>>> = Mutex::new(None);
    static CLEANING: Mutex<Option<std::sync::Arc<Mutex<junk::Cleaning>>>> = Mutex::new(None);
    static NOW: Mutex<Now> = Mutex::new(Now { shown: None, fresh: None, away: false });
    static HUNT: Mutex<Option<Hunt>> = Mutex::new(None); static SAME: Mutex<Option<Same>> = Mutex::new(None);
    match d { // these take a while and need no scan
        Disk::Apps => return json(&apps::installed()),
        Disk::Programs => return json(&apps::known()),
        // Only our own folder is asked: a sleeping hard disk would take seconds to answer.
        Disk::Saved => return json(&std::fs::read_dir(backend::data_dir().join("disk")).into_iter().flatten().flatten().filter_map(|f| {
            let name = name_of(f.file_name().to_string_lossy().strip_suffix(".scan")?);
            Some((name, f.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()))
        }).collect::<Vec<_>>()),
        Disk::Junk { fresh } => { let mut f = FOUND.lock().unwrap_or_else(|e| e.into_inner()); if fresh || f.is_none() { *f = Some(junk::look()); } return json(&*f.as_ref().unwrap().lock().unwrap_or_else(|e| e.into_inner())); }
        Disk::Clean(ids) => { let mut c = CLEANING.lock().unwrap_or_else(|e| e.into_inner()); if !c.as_ref().is_some_and(|c| !c.lock().unwrap_or_else(|e| e.into_inner()).done) { *c = Some(junk::clean(ids)); } return json(&()); }
        Disk::Cleaning => return json(&CLEANING.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|c| c.lock().unwrap_or_else(|e| e.into_inner()).clone())),
        _ => {}
    }
    let file = |root: &str| backend::data_dir().join("disk").join(format!("{}.scan", file_of(root)));
    let mut g = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if g.fresh.as_ref().is_some_and(|s| s.progress().done) { g.shown = g.fresh.take(); }
    // A first scan is shown while it grows.
    let seen = |g: &Now, f: &dyn Fn(&Scan) -> Result<Value, String>| match g.shown.as_ref().or(g.fresh.as_ref()) { Some(s) => f(s), None => Err("This drive has not been scanned.".into()) };
    let gone = || Err("This folder is not known.".into());
    match d {
        Disk::Start(root) => { if !drive(&root) { return Err("This drive is not there.".into()); } g.away = false; if g.shown.as_ref().is_some_and(|s| s.progress().root != root) { g.shown = None; } g.fresh = None; g.fresh = Some(Scan::start(&root, Some(file(&root)))); json(&state(&g.shown, &g.fresh)) }
        Disk::Open(root) => { if !drive(&root) { return Err("This drive is not there.".into()); } g.away = false; if g.fresh.as_ref().is_some_and(|s| s.progress().root != root) { g.fresh = None; } if g.shown.as_ref().is_none_or(|s| s.progress().root != root) { g.shown = Scan::open(&file(&root)); } json(&state(&g.shown, &g.fresh)) }
        Disk::State => json(&state(&g.shown, &g.fresh)),
        Disk::Look(i) => seen(&g, &|s| s.look(i).map_or_else(gone, |l| json(&l))),
        Disk::List { i, order, turned, from } => seen(&g, &|s| s.list(i, &order, turned, from, 300).map_or_else(gone, |l| json(&l))),
        Disk::Search { words, small } => seen(&g, &|s| {
            let mut h = HUNT.lock().unwrap_or_else(|e| e.into_inner()); let now = if small { if h.as_ref().is_none_or(|h| h.found().words != words) { *h = None; *h = Some(s.hunt(&words)); } h.as_ref().map(|h| h.found()) } else { *h = None; None };
            let (n, hits) = s.search(&words, 500); json(&serde_json::json!({ "words": words, "n": n, "hits": hits, "small": now }))
        }),
        Disk::Table(i, to) => seen(&g, &|s| { let mut o = std::io::BufWriter::new(std::fs::File::create(&to).map_err(|e| e.to_string())?); let n = if to.ends_with(".xlsx") { s.sheet(i, &mut o) } else { s.table(i, &mut o) }.and_then(|n| std::io::Write::flush(&mut o).map(|_| n)).map_err(|e| e.to_string())?; json(&serde_json::json!({ "path": to, "n": n })) }),
        Disk::Same(what) => { let mut l = SAME.lock().unwrap_or_else(|e| e.into_inner()); match what { Some(true) => { *l = None; *l = Some(seen(&g, &|_| json(&())).map(|_| Same::start(g.shown.as_ref().or(g.fresh.as_ref()).unwrap()))?); } Some(false) => *l = None, None => {} } json(&l.as_ref().map(|s| s.found(200))) }
        Disk::Find(path) => seen(&g, &|s| json(&s.find(&path))),
        Disk::Show(i, file) => seen(&g, &|s| {
            let Some(p) = s.path(i) else { return gone() };
            if file.as_ref().is_some_and(|f| f.contains('/') || cfg!(windows) && f.contains(['"', '\\'])) { return Err("This is not a file name.".into()); }
            json(&open(&p, file.as_deref())?)
        }),
        Disk::Leave => {
            g.shown = None; *HUNT.lock().unwrap_or_else(|e| e.into_inner()) = None; *SAME.lock().unwrap_or_else(|e| e.into_inner()) = None;
            // A scan that ends while nobody looks is on the drive already, so its memory is given back too.
            if g.fresh.is_some() && !std::mem::replace(&mut g.away, true) { std::thread::spawn(|| loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let mut g = NOW.lock().unwrap_or_else(|e| e.into_inner());
                if !g.away { return; }
                if g.fresh.as_ref().is_none_or(|s| s.progress().done) { (g.fresh, g.away) = (None, false); return; }
            }); }
            json(&())
        }
        Disk::Apps | Disk::Programs | Disk::Saved | Disk::Junk { .. } | Disk::Clean(_) | Disk::Cleaning => json(&()),
    }
}
/// A drive as Windows calls it, or a place where one is put into the tree of folders.
#[cfg(windows)]
fn drive(root: &str) -> bool { matches!(root.as_bytes(), [l, b':'] if l.is_ascii_alphabetic()) && std::path::Path::new(&format!("{root}\\")).exists() }
#[cfg(unix)]
fn drive(root: &str) -> bool { whoisthere_core::win::perf::volumes().iter().any(|v| v.name == root) }
/// The name of the file that keeps the scan of a drive, and back.
#[cfg(windows)]
fn file_of(root: &str) -> String { root.trim_end_matches(':').into() }
#[cfg(windows)]
fn name_of(file: &str) -> String { format!("{file}:") }
#[cfg(unix)]
fn file_of(root: &str) -> String { root.replace('%', "%25").replace('/', "%2F") }
#[cfg(unix)]
fn name_of(file: &str) -> String { file.replace("%2F", "/").replace("%25", "%") }
#[cfg(windows)]
fn open(p: &str, file: Option<&str>) -> Result<(), String> {
    use std::os::windows::process::CommandExt; let arg = match file { Some(f) => format!("/select,\"{}\\{f}\"", p.trim_end_matches('\\')), None => format!("\"{p}\"") };
    std::process::Command::new("explorer.exe").raw_arg(arg).spawn().map(|_| ()).map_err(|e| e.to_string())
}
#[cfg(unix)]
fn open(p: &str, file: Option<&str>) -> Result<(), String> { let p = std::path::Path::new(p); crate::desk::show(&file.map_or(p.to_path_buf(), |f| p.join(f))) }
fn state(shown: &Option<whoisthere_core::disk::Scan>, fresh: &Option<whoisthere_core::disk::Scan>) -> Value { serde_json::json!({ "shown": shown.as_ref().map(|s| s.progress()), "fresh": fresh.as_ref().map(|s| s.progress()) }) }
