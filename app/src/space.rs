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
}
pub fn answer(d: Disk) -> Result<Value, String> {
    use std::{os::windows::process::CommandExt, sync::Mutex};
    use whoisthere_core::{disk::Scan, junk, win::apps};
    #[derive(Default)]
    struct Now { shown: Option<Scan>, fresh: Option<Scan>, /** The page is closed. */ away: bool }
    static FOUND: Mutex<Option<std::sync::Arc<Mutex<junk::Found>>>> = Mutex::new(None);
    static CLEANING: Mutex<Option<std::sync::Arc<Mutex<junk::Cleaning>>>> = Mutex::new(None);
    static NOW: Mutex<Now> = Mutex::new(Now { shown: None, fresh: None, away: false });
    match d { // these take a while and need no scan
        Disk::Apps => return json(&apps::installed()),
        Disk::Programs => return json(&apps::known()),
        // Only our own folder is asked: a sleeping hard disk would take seconds to answer.
        Disk::Saved => return json(&std::fs::read_dir(backend::data_dir().join("disk")).into_iter().flatten().flatten().filter_map(|f| {
            let name = f.file_name().to_string_lossy().strip_suffix(".scan")?.to_string();
            Some((name + ":", f.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()))
        }).collect::<Vec<_>>()),
        Disk::Junk { fresh } => { let mut f = FOUND.lock().unwrap_or_else(|e| e.into_inner()); if fresh || f.is_none() { *f = Some(junk::look()); } return json(&*f.as_ref().unwrap().lock().unwrap_or_else(|e| e.into_inner())); }
        Disk::Clean(ids) => { let mut c = CLEANING.lock().unwrap_or_else(|e| e.into_inner()); if !c.as_ref().is_some_and(|c| !c.lock().unwrap_or_else(|e| e.into_inner()).done) { *c = Some(junk::clean(ids)); } return json(&()); }
        Disk::Cleaning => return json(&CLEANING.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|c| c.lock().unwrap_or_else(|e| e.into_inner()).clone())),
        _ => {}
    }
    let file = |root: &str| backend::data_dir().join("disk").join(format!("{}.scan", root.trim_end_matches(':')));
    let drive = |root: &str| matches!(root.as_bytes(), [l, b':'] if l.is_ascii_alphabetic()) && std::path::Path::new(&format!("{root}\\")).exists();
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
        Disk::Find(path) => seen(&g, &|s| json(&s.find(&path))),
        Disk::Show(i, file) => seen(&g, &|s| {
            let Some(p) = s.path(i) else { return gone() };
            if file.as_ref().is_some_and(|f| f.contains(['"', '\\', '/'])) { return Err("This is not a file name.".into()); }
            let arg = match &file { Some(f) => format!("/select,\"{}\\{f}\"", p.trim_end_matches('\\')), None => format!("\"{p}\"") };
            json(&std::process::Command::new("explorer.exe").raw_arg(arg).spawn().map(|_| ()).map_err(|e| e.to_string())?)
        }),
        Disk::Leave => {
            g.shown = None;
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
fn state(shown: &Option<whoisthere_core::disk::Scan>, fresh: &Option<whoisthere_core::disk::Scan>) -> Value { serde_json::json!({ "shown": shown.as_ref().map(|s| s.progress()), "fresh": fresh.as_ref().map(|s| s.progress()) }) }
