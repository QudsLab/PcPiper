// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! PcPiper: the large window, page by page, the small one, and its own installer.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[allow(dead_code)]
#[path = "../../app/src/backend.rs"]
mod backend;
#[cfg(windows)]
#[path = "../../app/src/helper.rs"]
mod helper;
#[cfg_attr(windows, path = "../../app/src/icon.rs")]
#[cfg_attr(unix, path = "unix/icon.rs")]
mod icon;
#[path = "../../app/src/space.rs"]
mod space;
#[path = "../../app/src/tunnels.rs"]
mod tunnels;
mod account;
mod advice;
mod big;
mod does;
mod guest;
#[cfg(debug_assertions)]
mod demo;
mod little;
mod remote;
mod report;
mod sealed;
mod mcp;
#[cfg_attr(windows, path = "windows/desk.rs")]
#[cfg_attr(unix, path = "unix/desk.rs")]
mod desk;
#[cfg(windows)] #[path = "windows/lens.rs"] mod lens;
#[cfg_attr(unix, path = "unix/setup.rs")]
mod setup;
#[cfg(target_os = "linux")]
#[path = "unix/headless.rs"]
mod headless;
mod tools;
mod tour;
#[cfg_attr(unix, path = "unix/tray.rs")]
mod tray;
mod update; mod whose; mod greet;

use desk::{badge, first, menu_theme, old_runs, round, select, show_other, tidy};
use pcpiper_ui::{graph::Point, traffic::Wish, BigWindow, SmallWindow};
use serde_json::{json, Value};
use slint::{winit_030::{winit, WinitWindowAccessor}, ComponentHandle};
use std::{sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc, Mutex}, time::Duration};
use whoisthere_core::model::*;


/// The libraries of the graphics card alone fill 20 MB while they start and never look at it again.
fn thrifty() { std::thread::sleep(Duration::from_secs(12)); let mut n = 0; loop { tidy(n % 20 == 0); n += 1; std::thread::sleep(Duration::from_secs(30)); } }

/// Asks the collector, or in a test build the made up numbers.
fn ask(q: &Request) -> whoisthere_core::Res<Reply> {
    #[cfg(debug_assertions)]
    if demo::wanted() { return demo::answer(q).ok_or("Not in the example".into()); }
    #[cfg(debug_assertions)] { static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); if *ON.get_or_init(|| std::env::var_os("PCPIPER_WATCH").is_some()) { let t = std::time::Instant::now(); let a = backend::ask(q); if t.elapsed() > Duration::from_millis(60) { let mut n = format!("{q:?}"); n.truncate(60); eprintln!("ASK {} ms {n}", t.elapsed().as_millis()); } return a; } }
    #[cfg(target_os = "linux")] if let Some(r) = headless::plain(q) { return r; }
    backend::ask(q)
}
fn setting(key: &str) -> Value { match ask(&Request::Setting { key: key.into() }) { Ok(Reply::Setting(Some(s))) => serde_json::from_str(&s).unwrap_or_default(), _ => Value::Null } }
fn keep(key: &str, v: &Value) { let _ = ask(&Request::Set { key: key.into(), value: v.to_string() }); }
fn text(v: &Value, k: &str) -> Option<String> { v[k].as_str().filter(|s| !s.is_empty()).map(String::from) }
fn is_dark(look: &Value) -> bool { look["isDark"].as_bool().unwrap_or(true) }
/// The theme that was chosen, by name.
fn theme(look: &Value) -> String { let d = is_dark(look); text(look, if d { "dark" } else { "light" }).unwrap_or(if d { "ash" } else { "paper" }.into()) }
fn keep_theme(to: &str) {
    let (mut look, dark) = (setting("look"), pcpiper_ui::look::is_dark(to));
    if !look.is_object() { look = json!({ "dark": "ash", "light": "paper", "pair": "liquid", "small": "bars", "graph": "line" }); }
    look["isDark"] = json!(dark); look[if dark { "dark" } else { "light" }] = json!(to);
    keep("look", &look);
}
#[allow(dead_code)]
fn turn() { let mut look = setting("look"); let dark = !is_dark(&look); if !look.is_object() { look = json!({}); } look["isDark"] = json!(dark); let t = theme(&look); keep_theme(&t); }

fn example() -> bool { #[cfg(debug_assertions)] { demo::wanted() } #[cfg(not(debug_assertions))] { false } }

/// Which windows are seen. What nobody sees asks for nothing.
pub struct Seen { pub big: AtomicBool, pub small: AtomicBool, /** The Traffic page is open in the large one. */ pub traffic: AtomicBool }
pub static SEEN: Seen = Seen { big: AtomicBool::new(false), small: AtomicBool::new(false), traffic: AtomicBool::new(true) };
pub static WISH: Mutex<Wish> = Mutex::new(Wish { range: 300.0, part: (0.0, 1.0), chosen: None });

/// The pages live from this one. After a mistake it begins again instead of leaving them empty.
fn work_on(big: slint::Weak<BigWindow>, small: slint::Weak<SmallWindow>, wake: mpsc::Receiver<()>) { while report::safely(|| work(big.clone(), small.clone(), &wake)).is_none() { std::thread::sleep(Duration::from_secs(1)); } }
/// Everything that takes time happens here, so the windows never wait.
fn work(big: slint::Weak<BigWindow>, small: slint::Weak<SmallWindow>, wake: &mpsc::Receiver<()>) {
    let mut points: Vec<Point> = vec![];
    let big_too = big.clone(); let (mut b, mut s) = (big::Work::new(big), little::Work::new(small.clone())); let (first, mut stand) = (big_too, little::Stand::default());
    loop {
        stand.look(&first, &small);
        let (one, two) = (SEEN.big.load(Relaxed), SEEN.small.load(Relaxed));
        if one || two {
            if let Ok(Reply::Now(now)) = ask(&Request::Now) {
                // Right after its start the collector has not looked yet, and does not know what Windows allows.
                if now.ts == 0 { std::thread::sleep(Duration::from_millis(100)); continue; }
                let mut to = now.ts as f64;
                let last = points.last().map_or(0.0, |p| p.ts);
                if !two && !SEEN.traffic.load(Relaxed) { if !b.show(&now, &points, to) { return; } }
                else if let Ok(Reply::History(h)) = ask(&Request::Live { app: None, after: last }) {
                    points.extend(h.points.iter().filter(|p| p.ts > last).map(big::point));
                    to = h.to as f64;
                    let old = points.partition_point(|p| p.ts <= to - 620.0);
                    points.drain(..old);
                }
                if one && (two || SEEN.traffic.load(Relaxed)) && !b.show(&now, &points, to) { return; }
                if two && !s.show(&now, &points, to) { return; }
            }
        }
        // A choice shows at once. Several at the same time are one.
        match wake.recv_timeout(Duration::from_secs(1)) { Err(mpsc::RecvTimeoutError::Disconnected) => return, _ => while wake.try_recv().is_ok() {} }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    // For tests: pcpiper-native set <key> <value>
    #[allow(unused_mut)] let mut args: Vec<String> = std::env::args().collect(); #[cfg(windows)] if args.len() == 1 && setup::installed() { args.extend(setup::as_before()); } #[cfg(unix)] desk::heed();
    if let [_, set, key, value] = &args[..] { if set == "set" { keep(key, &serde_json::from_str(value).unwrap_or(Value::Null)); backend::close(); return Ok(()); } }
    // An AI tool started it, to talk to the one that runs.
    if args.get(1).is_some_and(|a| a == "mcp") { mcp::bridge(); return Ok(()); }
    #[cfg(target_os = "linux")] if let Some(code) = headless::words(&args) { std::process::exit(code); }
    // The website opened it with an address of its own. The window that is open takes it.
    if let Some(l) = args.get(1).filter(|a| a.starts_with(setup::LINK)) { setup::hand_over(l); if !first(setup::WINDOW) { show_other(); return Ok(()); } return start(false); }
    report::watch(match args.get(1).map(String::as_str) { Some("background" | "collect") => "background", Some("place" | "unplace" | "remove") => "setup", _ => "window" });
    if tour::wanted().is_some() { return if example() || first(setup::WINDOW) { start(false) } else { eprintln!("PcPiper runs already."); Ok(()) }; }
    // The installer and what removes the program are this program too.
    if let Some(code) = setup::run(&args)? { std::process::exit(code); }
    // It has just taken the place of an older version.
    let updated = args.get(1).is_some_and(|a| a == "updated");
    if updated { update::after(); }
    // The collector with administrator rights is this program too.
    std::thread::spawn(thrifty); #[cfg(windows)] let _ = helper::MEND.set(setup::mend);
    let only_small = args.get(1).is_some_and(|a| a == "small"); let hidden = args.get(1).is_some_and(|a| a == "tray");
    if hidden { if !first(setup::WINDOW) { return Ok(()); } tray::HIDDEN.store(true, Relaxed); #[cfg(windows)] std::thread::spawn(setup::awake); return start(false); }
    #[cfg(windows)] if !only_small && !updated { if let Some(code) = helper::run() { std::process::exit(code); } }
    #[cfg(target_os = "linux")] let room = || headless::makes_room();
    #[cfg(not(target_os = "linux"))] let room = || false;
    if !example() && !first(setup::WINDOW) && !room() { show_other(); return Ok(()); }
    start(only_small)
}
fn start(only_small: bool) -> Result<(), slint::PlatformError> {
    if !example() {
        #[cfg(windows)] { let _ = backend::LET_GO.set(setup::let_go); backend::WAKES.store(true, Relaxed); }
        whoisthere_core::parts::keep_in(backend::data_dir().join("programs"));
        if !old_runs() { std::thread::spawn(tunnels::tidy); }
        // The collector names the connections of the search for free servers, so nobody takes them for something else.
        let _ = whoisthere_core::free::TELL.set(|ips| { let _ = ask(&Request::Tries { ips }); });
    }
    // The thread of the windows comes before the ones that count and scan, so a busy computer does not make them stutter.
    #[cfg(windows)] unsafe { use windows_sys::Win32::System::Threading::*; SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); }
    select()?;
    let (tell, wake) = mpsc::channel::<()>();
    if !example() || std::env::var_os("PCPIPER_PICTURE").is_some() { tools::dress(); }
    let _ = pcpiper_ui::shell::WEAK.set(pcpiper_ui::shell::is_weak(whoisthere_core::win::perf::memory().1, std::thread::available_parallelism().map_or(8, |n| n.get())));
    let (big, small) = (BigWindow::new()?, SmallWindow::new()?);
    if example() { big.set_name("PcPiper, example".into()); }
    let both = (big.as_weak(), small.as_weak());
    big::prepare(&big, both.1.clone(), tell.clone());
    little::prepare(&small, both.0.clone(), tell);
    tray::prepare(both.1.clone())?;
    if only_small { little::open(&small); } else if !tray::HIDDEN.load(Relaxed) { big::open(&big); }
    if let Some(dir) = tour::wanted() { let (b, s) = both.clone(); std::thread::spawn(move || tour::go(dir, b, s)); }
    std::thread::spawn(move || work_on(both.0, both.1, wake));
    std::thread::spawn(mcp::resume);
    if !example() { std::thread::spawn(tools::resume); std::thread::spawn(update::resume); std::thread::spawn(report::resume); std::thread::spawn(greet::resume); std::thread::spawn(whose::resume); std::thread::spawn(whose::ask_all); std::thread::spawn(remote::resume); std::thread::spawn(setup::wait_to_close); #[cfg(windows)] std::thread::spawn(tray::mend); std::thread::spawn(setup::wait_for_links); std::thread::spawn(tray::wait); }
    slint::run_event_loop_until_quit()?;
    tray::close(); mcp::stop();
    if !example() { tools::close(); tunnels::close(); }
    backend::close();
    Ok(())
}
