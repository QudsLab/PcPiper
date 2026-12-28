//! New versions of this program. It asks GitHub now and then which one is the newest. When the person wants it, the file
//! is fetched and checked against the sums that were published with it. It is an installer, which takes the place of this
//! one. The history is not touched.
use crate::*;
use std::path::PathBuf;
#[cfg(any(windows, test))]
use std::path::Path;
#[cfg(windows)]
use std::time::Instant;
use whoisthere_core::win::fetch;

const MINE: &str = env!("CARGO_PKG_VERSION");
const PAGES: &str = "https://github.com/QudsLab/PcPiper/releases";
const OFTEN: Duration = Duration::from_secs(3600);
fn list() -> String { #[cfg(debug_assertions)] if let Ok(s) = std::env::var("PCPIPER_RELEASES") { return s; } "https://api.github.com/repos/QudsLab/PcPiper/releases?per_page=12".into() }
fn home() -> String { #[cfg(debug_assertions)] if let Ok(s) = std::env::var("PCPIPER_RELEASES") { return s.rsplit_once('/').map_or(s.clone(), |s| format!("{}/", s.0)); } "https://github.com/QudsLab/PcPiper/releases/download/".into() }

#[derive(Clone, Debug, Default, PartialEq)]
struct New { version: String, notes: Vec<String>, name: String, file: String, sums: String, /** What GitHub itself says about the file. */ digest: String, /** Where people read about it. */ page: String }
/// The file for this computer.
fn asset(v: &str) -> String {
    let chip = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    if cfg!(target_os = "macos") { format!("PcPiper-{v}-macos-{chip}.dmg") } else if cfg!(unix) { format!("PcPiper-{v}-linux-{chip}.deb") } else if chip == "arm64" { format!("PcPiper-{v}-arm64-setup.exe") } else { format!("PcPiper-{v}-setup.exe") }
}
#[derive(Default)]
struct State { new: Option<New>, /** get, check, swap or nothing */ phase: &'static str, part: f64, error: String, /** GitHub has answered at least once. */ asked: bool }
static STATE: Mutex<Option<State>> = Mutex::new(None);
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T { f(STATE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }

/// `v0.2.10-dev` as numbers.
fn numbers(tag: &str) -> Option<[u32; 3]> { let t = tag.trim_start_matches('v'); let mut n = t.split(['-', '+']).next()?.split('.').map(|n| n.parse().ok()); let v = [n.next()??, n.next()??, n.next()??]; n.next().is_none().then_some(v) }
/// The newest of the list that is newer than `mine` and has all its files.
fn newest(l: &Value, mine: &str, home: &str) -> Option<New> {
    let one = |r: &Value| {
        let tag = r["tag_name"].as_str()?; let n = numbers(tag)?; if r["draft"] == true || n <= numbers(mine)? { return None; }
        let version = n.map(|n| n.to_string()).join("."); let name = asset(&version); let file = |name: &str| r["assets"].as_array()?.iter().find(|a| a["name"] == name).filter(|a| a["browser_download_url"].as_str().is_some_and(|u| u.starts_with(home)));
        let exe = file(&name)?; let sums = file("SHA256SUMS.txt")?; let url = |a: &Value| a["browser_download_url"].as_str().unwrap_or("").to_string();
        Some((n, New { notes: notes(r["body"].as_str().unwrap_or("")), file: url(exe), sums: url(sums), digest: exe["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase(), page: r["html_url"].as_str().filter(|u| u.starts_with(PAGES)).unwrap_or(PAGES).into(), version, name }))
    };
    l.as_array()?.iter().filter_map(one).max_by_key(|n| n.0).map(|n| n.1)
}
/// The lines of a list, without the marks of Markdown.
fn notes(body: &str) -> Vec<String> {
    body.lines().filter_map(|l| l.trim().strip_prefix("- ").or(l.trim().strip_prefix("* "))).map(|l| { let l = l.replace("**", "").replace('`', ""); let mut o = String::new(); let mut rest = l.as_str(); while let Some((a, b)) = rest.split_once("](") { o += &a.replacen('[', "", 1); rest = b.split_once(')').map_or("", |b| b.1); } o += rest; if o.chars().count() > 160 { o = o.chars().take(158).collect::<String>() + "…"; } o }).filter(|l| !l.is_empty()).take(6).collect()
}
fn load(url: &str, most: usize, mut each: impl FnMut(f64)) -> Result<Vec<u8>, String> {
    let mut b = vec![]; let mut all = 0;
    fetch::get(url, |x, total| { all = total; b.extend_from_slice(x); if b.len() > most { return Err("The file is too large.".into()); } if total > 0 { each(b.len() as f64 / total as f64); } Ok(()) }).map_err(|e| e.to_string())?;
    if all > 0 && b.len() as u64 != all { return Err("The connection ended too early.".into()); } Ok(b)
}
fn look() -> Result<(), String> {
    let v: Value = serde_json::from_slice(&load(&list(), 4 << 20, |_| ())?).map_err(|_| "GitHub gave no usable answer.".to_string())?;
    let n = newest(&v, MINE, &home()); state(|s| { s.asked = true; if s.phase.is_empty() { s.new = n; } }); Ok(())
}
/// Now and then, as long as the program is open.
pub fn resume() { std::thread::sleep(Duration::from_secs(4)); loop { let _ = look(); std::thread::sleep(OFTEN); } }

/// null for the state, "check" to look at once, "go" to take the new version.
pub fn answer(q: &Value) -> Result<Value, String> {
    if q == "check" { let e = look().err().unwrap_or_default(); state(|s| s.error = e); }
    if q == "go" {
        let Some(new) = state(|s| if s.phase.is_empty() { s.error.clear(); s.part = 0.0; if s.new.is_some() { s.phase = "get"; } s.new.clone() } else { None }) else { return Ok(tell()) };
        std::thread::spawn(move || if let Err(e) = take(&new) { state(|s| (s.phase, s.error) = ("", e)); });
    }
    Ok(tell())
}
fn tell() -> Value { state(|s| json!({ "mine": MINE, "new": s.new.as_ref().map(|n| &n.version), "notes": s.new.as_ref().map(|n| &n.notes), "phase": s.phase, "part": s.part, "error": s.error, "asked": s.asked })) }

#[cfg(any(windows, test))]
fn beside(exe: &Path, end: &str) -> PathBuf { exe.with_extension(end) }
/// The file, when it is the one that was published.
#[cfg(any(windows, test))]
fn fetched(new: &New) -> Result<Vec<u8>, String> {
    let b = load(&new.file, 300 << 20, |p| state(|s| s.part = p))?; state(|s| s.phase = "check"); let sum = fetch::sha256(&b);
    let sums = String::from_utf8(load(&new.sums, 1 << 16, |_| ())?).unwrap_or_default(); let said = sums.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once(char::is_whitespace)).find(|l| l.1.trim().trim_start_matches('*') == new.name).map(|l| l.0.to_lowercase());
    if sum.len() != 64 || said.as_deref() != Some(&sum) || !new.digest.is_empty() && new.digest != sum || !b.starts_with(b"MZ") { return Err("The file is not the one that was published, so it was thrown away. Try again later.".into()); } Ok(b)
}
/// Here a package belongs to the system, so the person fetches it from the page of the new version.
#[cfg(unix)]
fn take(new: &New) -> Result<(), String> { let r = desk::browse(&new.page); std::thread::sleep(Duration::from_secs(3)); state(|s| s.phase = ""); r }
/// The new file is an installer: it closes this program, takes its place and opens it again. Windows asks for the rights.
#[cfg(windows)]
fn take(new: &New) -> Result<(), String> {
    let began = Instant::now(); let b = fetched(new)?; let dir = kept(); let file = dir.join(&new.name); let no = |e: std::io::Error| format!("The new version could not be kept: {e}");
    std::fs::create_dir_all(&dir).map_err(no)?; std::fs::write(&file, b).map_err(no)?; state(|s| (s.phase, s.part) = ("swap", 1.0));
    // Time to read what is new.
    std::thread::sleep(Duration::from_secs(4).saturating_sub(began.elapsed()));
    let r = std::process::Command::new(&file).args(["--silent", "--open"]).current_dir(&dir).status(); let _ = std::fs::remove_dir_all(&dir);
    match r.map(|r| r.code()) { Ok(Some(0)) => Ok(()), Ok(Some(setup::REFUSED)) => Err("You did not allow it, so nothing was changed.".into()), Ok(_) => Err("The new version could not take its place. This one stays.".into()), Err(e) => Err(format!("The new version did not start: {e}")) }
}
fn kept() -> PathBuf { backend::data_dir().join("update") }
/// A program that runs can not be written over, but it can be given another name.
#[cfg(any(windows, test))]
pub fn put(exe: &Path, b: &[u8]) -> Result<(), String> {
    let (fresh, old) = (beside(exe, "new"), beside(exe, "old")); let no = |e: std::io::Error| format!("PcPiper can not change its own folder: {e}");
    std::fs::write(&fresh, b).map_err(no)?; let _ = std::fs::remove_file(&old);
    if exe.exists() { std::fs::rename(exe, &old).map_err(|e| { let _ = std::fs::remove_file(&fresh); no(e) })?; }
    std::fs::rename(&fresh, exe).map_err(|e| { let _ = std::fs::rename(&old, exe); let _ = std::fs::remove_file(&fresh); no(e) })
}
#[cfg(any(windows, test))]
pub fn back(exe: &Path) { let old = beside(exe, "old"); if old.is_file() { let bad = beside(exe, "new"); if std::fs::rename(exe, &bad).is_ok() { let _ = std::fs::rename(&old, exe); let _ = std::fs::remove_file(bad); } } }
/// Right after an installer has started this one: its file is not needed any more.
pub fn after() { std::thread::spawn(|| for _ in 0..40 { if !kept().exists() || std::fs::remove_dir_all(kept()).is_ok() { return; } std::thread::sleep(Duration::from_millis(500)); }); }

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener};
    #[test]
    fn finds_the_newest() {
        let r = |tag: &str, draft: bool, files: &[&str]| json!({ "tag_name": tag, "draft": draft, "body": "Words\n\n- **Fast** as [the wind](https://x)\n* `two`\n", "assets": files.iter().map(|f| json!({ "name": f, "browser_download_url": format!("https://h/{tag}/{f}"), "digest": "sha256:AB" })).collect::<Vec<_>>() });
        let l = json!([r("v0.0.9-dev", false, &[&asset("0.0.9"), "SHA256SUMS.txt"]), r("v0.0.10-dev", false, &[&asset("0.0.10"), "SHA256SUMS.txt"]), r("v0.2.0", true, &[&asset("0.2.0"), "SHA256SUMS.txt"]), r("v0.3.0", false, &[&asset("0.3.0")]), r("nightly", false, &[])]);
        let n = newest(&l, "0.0.1", "https://h/").unwrap(); assert_eq!((n.version.as_str(), n.digest.as_str(), n.notes), ("0.0.10", "ab", vec!["Fast as the wind".to_string(), "two".into()]));
        assert!(newest(&l, "0.0.10", "https://h/").is_none() && newest(&l, "0.0.1", "https://other/").is_none() && numbers("v1.2").is_none() && numbers("1.2.3.4").is_none());
    }
    /// A small GitHub on this computer: the right file is taken, a wrong one is not.
    #[test]
    fn takes_only_what_was_published() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let base = format!("http://{}", l.local_addr().unwrap()); let sum = fetch::sha256(b"MZ new"); let sums = format!("{}  other.zip\r\n{sum}  PcPiper-9.0.0-setup.exe\r\n", "0".repeat(64));
        std::thread::spawn(move || for mut c in l.incoming().flatten() { let mut b = [0u8; 2048]; let n = c.read(&mut b).unwrap_or(0); let t = String::from_utf8_lossy(&b[..n]).into_owned(); let body: &[u8] = if t.contains("/sums") { sums.as_bytes() } else if t.contains("/bad") { b"MZ bad" } else { b"MZ new" }; let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()); let _ = c.write_all(body); });
        let new = |f: &str, d: &str| New { version: "9.0.0".into(), name: "PcPiper-9.0.0-setup.exe".into(), file: format!("{base}/{f}"), sums: format!("{base}/sums"), digest: d.into(), ..Default::default() };
        assert_eq!(fetched(&new("good", "")).unwrap(), b"MZ new"); assert!(fetched(&new("bad", "")).is_err() && fetched(&new("good", "ff")).is_err());
    }
    #[test]
    fn changes_places() {
        let d = std::env::temp_dir().join(format!("pcpiper-swap-{}", std::process::id())); std::fs::create_dir_all(d.join("data")).unwrap(); std::fs::write(d.join("data/history"), "mine").unwrap(); let exe = d.join("PcPiper.exe"); std::fs::write(&exe, "one").unwrap();
        put(&exe, b"two").unwrap(); let read = |f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_default(); assert_eq!((read("PcPiper.exe"), read("PcPiper.old"), read("data/history")), ("two".into(), "one".into(), "mine".into()));
        back(&exe); assert_eq!((read("PcPiper.exe"), d.join("PcPiper.old").exists(), d.join("PcPiper.new").exists()), ("one".into(), false, false)); put(&exe, b"two").unwrap(); put(&exe, b"three").unwrap(); assert_eq!((read("PcPiper.exe"), read("PcPiper.old")), ("three".into(), "two".into())); std::fs::remove_dir_all(&d).unwrap();
    }
}
