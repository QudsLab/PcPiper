// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The small tools: screens and the speed test. Everything they keep is in the settings, and they work while the program is open.
use crate::*;
pub mod bench;
pub mod evening;
pub mod packets;
pub mod recorder;
pub mod records;
#[cfg_attr(unix, path = "../unix/screens.rs")]
pub mod screens;
pub mod shred;
pub mod speed;
pub mod tunnel;

pub fn answer(v: &Value) -> Result<Value, String> {
    let (tool, q) = v.as_object().and_then(|o| o.iter().next()).ok_or("Nothing was asked.")?;
    match tool.as_str() { "screens" => screens::answer(q), "evening" => evening::answer(q), "recorder" => recorder::answer(q), "tray" => tray::answer(q), "speed" => speed::answer(q), "disk" => bench::answer(q), "shred" => shred::answer(q), "packets" => packets::answer(q), "ground" => ground(q), "browse" => browse(q), "tunnel" => tunnel::answer(q), "remote" => remote::answer(q), "account" => account::answer(q), "update" => update::answer(q), "report" => report::answer(q), "guest" => guest::answer(q), "advice" => advice::answer(q), _ => Err("There is no such tool.".into()) }
}
/// What was set the last time is set again.
pub fn resume() { packets::forget(); account::resume(); tidy(); screens::resume(); evening::resume(); }
/// Opens a page of the own network, of one's own tunnel or of Cloudflare in the browser. No other address comes from here.
fn browse(q: &Value) -> Result<Value, String> { let u = q.as_str().unwrap_or(""); if !may_open(u) { return Err("This address is not opened from here.".into()); } desk::browse(u)?; Ok(Value::Null) }
fn may_open(u: &str) -> bool {
    let Some((how, rest)) = u.split_once("://") else { return false }; let host = rest.split('/').next().unwrap_or(""); if !u.chars().all(|c| c.is_ascii_graphic()) || host.contains('@') || !["http", "https"].contains(&how) { return false; }
    let name = host.split(':').next().unwrap_or(""); name == "localhost" || name.parse::<std::net::Ipv4Addr>().is_ok_and(|i| i.is_private() || i.is_loopback()) || how == "https" && (name.ends_with(".trycloudflare.com") || name == "one.dash.cloudflare.com")
}
#[test] fn opens_only_what_belongs_here() { for u in ["http://192.168.0.1:80/", "https://a-b.trycloudflare.com", "http://localhost:3000/", "https://one.dash.cloudflare.com/"] { assert!(may_open(u), "{u}"); } for u in ["http://example.com/", "https://192.168.0.1@example.com/", "file:///c:/x", "http://a.trycloudflare.com.example.com/", "https://eviltrycloudflare.com/", "http://192.168.0.1/ x", ""] { assert!(!may_open(u), "{u}"); } }
/// Pictures for the ground of the window. A smaller copy of each is kept, so the first one may go.
fn ground(q: &Value) -> Result<Value, String> {
    if let Some(n) = q["drop"].as_i64() { return match std::fs::remove_file(picture(n)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("The picture could not be deleted: {e}")), _ => Ok(Value::Null) }; }
    if q == "list" { let mut l: Vec<i64> = std::fs::read_dir(pictures()).into_iter().flatten().flatten().filter_map(|f| f.path().file_stem()?.to_str()?.parse().ok()).collect(); l.sort(); for n in &l { if let Ok(b) = std::fs::read(picture(*n)) { pcpiper_ui::texture::keep_small(*n, &b); } } return Ok(json!(l)); }
    let Some(from) = desk::ask_file("Pictures (*.jpg, *.png, *.webp, *.bmp)", "*.jpg;*.jpeg;*.png;*.webp;*.bmp")? else { return Ok(Value::Null) }; if std::fs::metadata(&from).map_err(|e| e.to_string())?.len() > 200 << 20 { return Err("This picture is too large.".into()); }
    let no = |e: std::io::Error| format!("The picture could not be kept: {e}"); let small = pcpiper_ui::texture::shrink(&std::fs::read(&from).map_err(|e| e.to_string())?)?; let n = whoisthere_core::now(); std::fs::create_dir_all(pictures()).map_err(no)?; std::fs::write(picture(n), &small).map_err(no)?; pcpiper_ui::texture::keep_small(n, &small); Ok(json!({ "n": n }))
}
fn pictures() -> std::path::PathBuf { backend::data_dir().join("grounds") }
fn picture(n: i64) -> std::path::PathBuf { pictures().join(format!("{n}.jpg")) }
/// Tells the window where its pictures are. Older versions kept only one, which gets its number now.
pub fn dress() {
    pcpiper_ui::texture::from(|n| { let to = picture(n); if !to.exists() { let old = backend::data_dir().join("ground.jpg"); if old.exists() && std::fs::create_dir_all(pictures()).is_ok() { let _ = std::fs::rename(old, &to); } } std::fs::read(to).ok() });
}
/// Before the program ends: the screens look as they did.
pub fn close() { let _ = speed::answer(&json!("stop")); let _ = bench::answer(&json!("stop")); evening::stop(); screens::close(); tunnel::close(); packets::forget(); }
/// The words of Windows for what went wrong.
#[cfg(windows)]
pub fn told() -> String { std::io::Error::last_os_error().to_string() }

#[cfg(unix)]
pub fn tidy() {}
/// Versions of a few days could take over downloads of a browser. What they left in the registry and beside the history goes away.
#[cfg(windows)]
pub fn tidy() {
    use windows_sys::Win32::System::Registry::*;
    use whoisthere_core::win::{text, wide};
    let (dir, inbox) = (backend::data_dir().join("browser"), backend::data_dir().join("inbox")); let mine = dir.join("host.json"); if !mine.is_file() { return; }
    for b in [r"Google\Chrome", r"Microsoft\Edge", "Chromium", r"BraveSoftware\Brave-Browser"] { unsafe {
        let key = wide(&format!(r"Software\{b}\NativeMessagingHosts\com.qudslab.pcpiper")); let mut t = [0u16; 1024]; let mut n = 2048u32;
        let ok = RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), t.as_mut_ptr().cast(), &mut n) == 0;
        // Another copy of this program keeps its own.
        if ok && text(&t).eq_ignore_ascii_case(&mine.to_string_lossy()) { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()); }
    } }
    for f in ["manifest.json", "background.js", "icon.png"] { let _ = std::fs::remove_file(dir.join("extension").join(f)); }
    for f in ["seen.json", "host.json"] { let _ = std::fs::remove_file(dir.join(f)); }
    for d in [dir.join("extension"), dir, inbox] { let _ = std::fs::remove_dir(d); }
    keep("loads", &Value::Null); keep("loadLimit", &Value::Null);
}
