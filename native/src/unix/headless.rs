// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! PcPiper without a window, for a Linux computer without a screen: it counts, writes the history down and answers AI tools
//! as always, but draws nothing and needs no display. Opening the window later shows all that was written down.
//!
//! The words for the terminal are here too. They change a setting and tell the one that runs.
use crate::*;
use whoisthere_core::store::Store;

/// It runs without a window.
pub static ON: AtomicBool = AtomicBool::new(false);
/// The system, or a window that wants to take over, asks it to end.
pub static STOP: AtomicBool = AtomicBool::new(false);
/// A command only reads and writes settings. It must not begin to count beside the one that runs.
static PLAIN: Mutex<Option<Store>> = Mutex::new(None);
fn mark() -> std::path::PathBuf { backend::data_dir().join("headless") }

pub fn plain(q: &Request) -> Option<whoisthere_core::Res<Reply>> {
    let g = PLAIN.lock().unwrap_or_else(|e| e.into_inner()); let s = g.as_ref()?;
    Some(match q { Request::Setting { key } => s.setting(key).map(Reply::Setting), Request::Set { key, value } => s.set(key, value).map(|_| Reply::Done), _ => Err("Only settings are here.".into()) })
}

/// `pcpiper headless`
fn run() -> i32 {
    if !first(setup::WINDOW) { eprintln!("PcPiper runs already."); return 1; }
    ON.store(true, Relaxed); report::watch("headless"); whoisthere_core::parts::keep_in(backend::data_dir().join("programs"));
    if let Err(e) = ask(&Request::Now) { eprintln!("PcPiper can not start: {e}"); return 1; }
    let _ = std::fs::write(mark(), ""); println!("PcPiper {} counts without a window. History: {}", env!("CARGO_PKG_VERSION"), backend::data_dir().display());
    std::thread::spawn(desk::listen); std::thread::spawn(thrifty); std::thread::spawn(mcp::resume); std::thread::spawn(|| { tools::packets::forget(); account::resume(); }); std::thread::spawn(report::resume); std::thread::spawn(remote::resume);
    while !STOP.load(Relaxed) { std::thread::sleep(Duration::from_millis(200)); }
    let _ = std::fs::remove_file(mark()); mcp::stop(); tools::packets::forget(); backend::close(); 0
}
/// A window opens and one without a window runs: that one writes everything down and makes room.
pub fn makes_room() -> bool {
    if !mark().exists() || !desk::tell("leave") { return false; }
    println!("The PcPiper without a window makes room for this one."); for _ in 0..60 { std::thread::sleep(Duration::from_millis(100)); if first(setup::WINDOW) { return true; } } false
}

fn sign_in() -> Result<(), String> {
    let v = account::answer(&json!({ "link": whoisthere_core::win::perf::computer(), "quiet": true }))?;
    println!("Open this page on any computer, sign in and enter the code:\n\n  {}\n  {}\n\nWaiting, up to 15 minutes. Ctrl+C ends it.", v["url"].as_str().unwrap_or(""), v["code"].as_str().unwrap_or(""));
    loop { std::thread::sleep(Duration::from_millis(500)); let v = account::answer(&Value::Null)?; if v["linked"] == true { println!("Signed in."); return Ok(()); } if v["waits"] != true { return Err(v["error"].as_str().unwrap_or("It did not work.").into()); } }
}
fn remote(word: Option<&str>) -> Result<(), String> {
    match word {
        Some("show") => { *PLAIN.lock().unwrap_or_else(|e| e.into_inner()) = None; let _ = ask(&Request::Now); std::thread::sleep(Duration::from_secs(3)); let v = remote::answer(&json!("show")); println!("{}", v?["text"].as_str().unwrap_or("")); return Ok(()); }
        Some(w @ ("on" | "off")) => { remote::answer(&json!({ "on": w == "on" }))?; }
        None | Some("status") => {}
        Some(_) => return Err("Write on, off, status or show.".into()),
    }
    let v = remote::answer(&Value::Null)?;
    println!("Remote monitoring is {}. It only sends numbers to your own account; \"pcpiper remote show\" prints them.", if v["on"] == true { "on" } else { "off" }); if v["on"] == true { println!("This is a planned feature: the website may not take the numbers yet."); } Ok(())
}
/// None: these words are not for here.
pub fn words(args: &[String]) -> Option<i32> {
    let (what, more) = (args.get(1)?.as_str(), args.get(2).map(String::as_str)); if what == "headless" { return Some(run()); } if !matches!(what, "signin" | "signout" | "remote") { return None; }
    let _ = std::fs::create_dir_all(backend::data_dir()); match Store::open(&backend::data_dir().join("whoisthere.db")) { Ok(s) => *PLAIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(s), Err(e) => { eprintln!("{e}"); return Some(1); } }
    let r = match what { "signin" => sign_in(), "signout" => account::answer(&json!("out")).map(|_| println!("Signed out.")), _ => remote(more) };
    if what != "remote" && r.is_ok() { desk::tell("account"); }
    Some(match r { Ok(()) => 0, Err(e) => { eprintln!("{e}"); 1 } })
}
