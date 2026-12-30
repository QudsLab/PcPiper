// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! New versions of this program. Our server says whether there is a newer one, and whether this one is safe to keep; when it does not
//! answer, the list of releases at GitHub does. The file always comes from there. When the person wants it, it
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
/// So the button is there within minutes of a new version.
const OFTEN: Duration = Duration::from_secs(900);
fn list() -> String { #[cfg(debug_assertions)] if let Ok(s) = std::env::var("PCPIPER_RELEASES") { return s; } "https://api.github.com/repos/QudsLab/PcPiper/releases?per_page=30".into() }
fn home() -> String { #[cfg(debug_assertions)] if let Ok(s) = std::env::var("PCPIPER_RELEASES") { return s.rsplit_once('/').map_or(s.clone(), |s| format!("{}/", s.0)); } "https://github.com/QudsLab/PcPiper/releases/download/".into() }

#[derive(Clone, Debug, Default, PartialEq)]
struct New { version: String, notes: Vec<String>, name: String, file: String, sums: String, /** What GitHub itself says about the file. */ digest: String, /** Where people read about it. */ page: String, /** The version that runs has a known problem and may not stay. */ must: bool, /** That problem is one of security, in all versions up to this one, and what it is. */ word: Word }
/// What our server says about the version that runs.
#[derive(Clone, Debug, Default, PartialEq)]
struct Word { newer: bool, target: String, must: bool, security: bool, all: bool, reason: String }
fn word(v: &Value) -> Option<Word> {
    let c = &v["check"]; let newer = c["newer_available"].as_bool()?; let is = |k: &str| newer && c[k] == true; let security = is("security");
    Some(Word { newer, target: c["target"].as_str().unwrap_or("").into(), must: security || is("must_update"), security, all: is("all_before"), reason: c["reason"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(300).collect() })
}
/// The new version as our server tells it. GitHub gives its list to one internet line only sixty times an hour, and a line shared by many has used that up
/// long ago; then this is enough. The file still comes from GitHub, and from nowhere else.
fn told(v: &Value, word: &Word, home: &str) -> Option<New> {
    let c = &v["check"]; let n = numbers(&word.target).filter(|n| word.newer && Some(*n) > numbers(MINE))?; let version = n.map(|n| n.to_string()).join("."); let f = &c["file"]; let name = asset(&version); let file = f["url"].as_str().filter(|u| u.starts_with(home) && u.ends_with(&format!("/{name}")) && !u.contains(".."))?.to_string();
    let digest = f["sha256"].as_str().unwrap_or("").to_lowercase(); if digest.len() != 64 || f["name"] != name.as_str() { return None; } let body = c["notes"].as_str().unwrap_or("");
    Some(New { sums: format!("{}/SHA256SUMS.txt", file.rsplit_once('/')?.0), page: format!("{PAGES}/tag/v{version}"), notes: notes(body), must: word.must || too_old(body, numbers(MINE)?), word: word.clone(), name, file, digest, version })
}
fn said() -> Option<(Word, Option<New>)> {
    if cfg!(debug_assertions) && std::env::var_os("PCPIPER_SITE").is_none() { return None; }
    let u = format!("{}/api/version?version={MINE}&os={}&arch={}", crate::account::site(), if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" }, if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" }); let v: Value = serde_json::from_slice(&load(&u, 1 << 20, |_| ()).ok()?).ok()?; let w = word(&v)?; let n = told(&v, &w, &home()); Some((w, n))
}
/// The file for this computer.
fn asset(v: &str) -> String {
    let chip = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    if cfg!(target_os = "macos") { format!("PcPiper-mac-{v}-{chip}.dmg") } else if cfg!(unix) { format!("PcPiper-linux-{v}-{chip}.deb") } else { format!("PcPiper-win-{v}-{chip}.exe") }
}
#[derive(Default)]
struct State { new: Option<New>, /** get, check, swap, wait or nothing */ phase: &'static str, part: f64, error: String, /** GitHub has answered at least once. */ asked: bool }
static STATE: Mutex<Option<State>> = Mutex::new(None);
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T { f(STATE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }

/// `v0.2.10-dev` as numbers.
fn numbers(tag: &str) -> Option<[u32; 3]> { let t = tag.trim_start_matches('v'); let mut n = t.split(['-', '+']).next()?.split('.').map(|n| n.parse().ok()); let v = [n.next()??, n.next()??, n.next()??]; n.next().is_none().then_some(v) }
/// "Every version before 0.0.4 updates itself to this one." in the words of a release: those older ones have a problem that can not wait.
fn too_old(body: &str, mine: [u32; 3]) -> bool { body.lines().filter_map(|l| l.trim().trim_start_matches(['-', '*', ' ']).strip_prefix("Every version before ")?.split_once(" updates itself")).any(|l| numbers(l.0.trim()).is_some_and(|n| mine < n)) }
/// The newest of the list that is newer than `mine` and has all its files.
fn newest(l: &Value, mine: &str, home: &str, word: Option<&Word>) -> Option<New> {
    if word.is_some_and(|w| !w.newer) { return None; } let wants = word.and_then(|w| numbers(&w.target));
    let one = |r: &Value| {
        let tag = r["tag_name"].as_str()?; let n = numbers(tag)?; if r["draft"] == true || n <= numbers(mine)? { return None; }
        let version = n.map(|n| n.to_string()).join("."); let name = asset(&version); let file = |name: &str| r["assets"].as_array()?.iter().find(|a| a["name"] == name).filter(|a| a["browser_download_url"].as_str().is_some_and(|u| u.starts_with(home)));
        let exe = file(&name)?; let sums = file("SHA256SUMS.txt")?; let url = |a: &Value| a["browser_download_url"].as_str().unwrap_or("").to_string();
        Some((n, New { notes: notes(r["body"].as_str().unwrap_or("")), file: url(exe), sums: url(sums), digest: exe["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase(), must: false, word: Word::default(), page: r["html_url"].as_str().filter(|u| u.starts_with(PAGES)).unwrap_or(PAGES).into(), version, name }))
    };
    // The sentence counts wherever it stands: a later version replaces the bad one just as well.
    let all: Vec<_> = l.as_array()?.iter().filter_map(one).collect(); let new = all.iter().find(|n| Some(n.0) == wants).or(all.iter().max_by_key(|n| n.0))?.clone(); let mine = numbers(mine)?; let must = l.as_array()?.iter().filter(|r| r["draft"] != true && r["tag_name"].as_str().and_then(numbers).is_some_and(|n| n > mine && n <= new.0)).any(|r| too_old(r["body"].as_str().unwrap_or(""), mine)); let word = word.cloned().unwrap_or_default(); Some(New { must: must || word.must, word, ..new.1 })
}
/// What is new, without the marks of Markdown: the points of its lists, and before them the line above, which begins with "# ". Tables and what else stands there are for the page.
fn notes(body: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![]; let mut head = None; for l in body.lines().map(str::trim) {
        if let Some(h) = l.starts_with('#').then(|| l.trim_start_matches('#')).or(l.strip_prefix("**").and_then(|l| l.strip_suffix("**")).filter(|l| !l.contains("**"))) { head = Some(plain(h)); continue; }
        if let Some(p) = l.strip_prefix("- ").or(l.strip_prefix("* ")).map(plain).filter(|p| !p.is_empty()) { if let Some(h) = head.take().filter(|h: &String| !h.is_empty()) { out.push(format!("# {h}")); } out.push(p); } if out.len() >= 40 { break; }
    } out
}
fn plain(l: &str) -> String { let l = l.trim().replace("**", "").replace('`', ""); let mut o = String::new(); let mut rest = l.as_str(); while let Some((a, b)) = rest.split_once("](") { o += &a.replacen('[', "", 1); rest = b.split_once(')').map_or("", |b| b.1); } o += rest; if o.chars().count() > 220 { o = o.chars().take(218).collect::<String>() + "…"; } o }
fn load(url: &str, most: usize, mut each: impl FnMut(f64)) -> Result<Vec<u8>, String> {
    let mut b = vec![]; let mut all = 0;
    fetch::get(url, |x, total| { all = total; b.extend_from_slice(x); if b.len() > most { return Err("The file is too large.".into()); } if total > 0 { each(b.len() as f64 / total as f64); } Ok(()) }).map_err(|e| e.to_string())?;
    if all > 0 && b.len() as u64 != all { return Err("The connection ended too early.".into()); } Ok(b)
}
/// `hand`: the person asked for it. GitHub answers only so often, so it is left alone when our server has nothing new to tell.
fn look(hand: bool) -> Result<(), String> {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None); let (w, mut new) = said().map_or((None, None), |(w, n)| (Some(w), n)); let newer = w.as_ref().map(|w| w.newer);
    if newer == Some(false) { state(|s| { s.asked = true; if s.phase.is_empty() { s.new = None; } }); return Ok(()); }
    { let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner()); let have = state(|s| s.new.as_ref().is_some_and(|n| w.as_ref().is_none_or(|w| n.word == *w))); if !hand && l.is_some_and(|t| t.elapsed().as_secs() < 3300) && (newer.is_none() || have) { return Ok(()); } *l = Some(std::time::Instant::now()); }
    // What our server says is shown at once. The list of GitHub may add to it that this version may not stay.
    if new.is_some() { state(|s| if s.phase.is_empty() { s.asked = true; s.new = new.clone(); }); }
    let list = load(&list(), 4 << 20, |_| ()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|_| "GitHub gave no usable answer.".to_string()));
    match list { Ok(v) => new = newest(&v, MINE, &home(), w.as_ref()).or(new), Err(e) if new.is_none() => return Err(e), Err(_) => {} } state(|s| { s.asked = true; if s.phase.is_empty() { s.new = new; } }); Ok(())
}
/// Along with the daily word, once each day also when the server did not take it.
pub fn today(day: i64) { static LAST: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0); if LAST.swap(day, std::sync::atomic::Ordering::Relaxed) != day { let _ = look(false); } }
/// Now and then, as long as the program is open.
pub fn resume() {
    #[cfg(windows)] std::thread::spawn(|| loop { use setup::{show, Sign}; let big = SEEN.big.load(Relaxed); show(Sign::Busy, tunnels::busy()); show(Sign::Seen, big); show(Sign::Small, !big && SEEN.small.load(Relaxed)); std::thread::sleep(Duration::from_secs(2)); });
    std::thread::sleep(Duration::from_millis(700)); loop { let _ = look(false); std::thread::sleep(OFTEN); }
}
/// New versions come by themselves, unless the person turned that off.
#[cfg(windows)]
fn by_itself() -> bool { use whoisthere_core::store::Store; Store::open(&backend::data_dir().join("whoisthere.db")).ok().and_then(|s| s.setting("autoUpdate").ok().flatten()).as_deref() != Some("false") }
/// What waits in the folder of the updates to take the place of this one, and for whom.
#[cfg(windows)]
static READY: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);
/// In the part with the rights: looks for a new version when Windows starts, when the window opens and once an hour. It
/// is fetched and checked at once, and takes the place of this one as soon as nobody looks at the large window. One with
/// a known problem does not wait for that longer than some minutes. A VPN is never cut off. Only the program changes;
/// the history and the settings lie somewhere else.
#[cfg(windows)]
pub fn guard(who: &str) {
    let secs = |s: u64| if setup::hurry() { Duration::from_millis(s * 10) } else { Duration::from_secs(s) }; let wait = |s: u64| std::thread::sleep(secs(s));
    use setup::{shows, Sign}; let _ = std::fs::remove_dir_all(setup::waiting()); wait(20);
    let (mut looked, mut opened, mut left, mut told) = (None::<Instant>, false, Instant::now(), None::<Instant>);
    loop {
        let (open, now) = (shows(Sign::Seen), shows(Sign::Now)); if open { left = Instant::now(); } let past = |t: Option<Instant>, s: u64| t.is_none_or(|t| t.elapsed() > secs(s));
        if past(looked, OFTEN.as_secs()) || open && !opened && past(looked, 60) || now && state(|s| s.new.is_none()) && past(looked, 10) { looked = Some(Instant::now()); let _ = look(now); } opened = open;
        if let Some(new) = state(|s| s.new.clone()).filter(|_| now || by_itself()) {
            let mut e = None; let have = READY.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|r| r.0.ends_with(&new.name));
            if !have { e = ready(&new, who).err(); }
            else if now || !setup::busy() && !carries() && (!open && left.elapsed() > secs(10) || new.must && told.is_some_and(|t| t.elapsed() > secs(300))) { e = Some(swap().map_or("The new version could not take its place.".into(), |e| e.to_string())); }
            else if new.must && told.is_none() { setup::announce(); told = Some(Instant::now()); }
            if let Some(e) = e { report::note("error", &format!("The update by itself: {e}")); state(|s| s.phase = ""); READY.lock().unwrap_or_else(|e| e.into_inner()).take(); let _ = std::fs::remove_dir_all(setup::waiting()); setup::show(Sign::Failed, true); wait(5 * 3600); setup::show(Sign::Failed, false); looked = None; }
        }
        wait(3);
    }
}
/// Fetched, checked, and kept where only administrators can write.
#[cfg(windows)]
fn ready(new: &New, who: &str) -> Result<(), String> {
    let dir = setup::waiting(); let file = dir.join(&new.name); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir).map_err(|e| format!("The new version could not be kept: {e}"))?;
    let (tell, mut last) = (dir.join("part"), 0); let b = fetched(new, |p| { let n = (p * 100.0) as u32; if n >= last + 2 { last = n; let _ = std::fs::write(&tell, n.to_string()); } })?;
    std::fs::write(&file, b).map_err(|e| format!("The new version could not be kept: {e}"))?; *READY.lock().unwrap_or_else(|e| e.into_inner()) = Some((file, who.into())); Ok(())
}
/// The new version closes this one, so this only comes back when it did not work.
#[cfg(windows)]
fn swap() -> Option<std::io::Error> { let (file, who) = READY.lock().unwrap_or_else(|e| e.into_inner()).clone()?; std::process::Command::new(&file).args(["replace", &who]).current_dir(file.parent()?).status().err() }
/// This part ends together with the window, because nothing is wanted in the background. Then the new version takes over right now.
#[cfg(windows)]
pub fn leave() { if by_itself() && !setup::open_now() { if let Some((file, who)) = READY.lock().unwrap_or_else(|e| e.into_inner()).take() { if file.is_file() { let _ = std::process::Command::new(&file).args(["replace", &who]).spawn(); } } } }
/// A tunnel of this part is up.
#[cfg(windows)]
fn carries() -> bool {
    use whoisthere_core::ipc; let Some(mut c) = ipc::Client::open(ipc::PIPE) else { return false };
    matches!(c.ask(&Request::Vpn), Ok(Reply::Vpn(v)) if v.all.iter().any(|w| w.on)) || matches!(c.ask(&Request::Ovpn), Ok(Reply::Ovpn(l)) if !l.is_empty())
}

/// null for the state, "check" to look at once, "go" to take the new version.
pub fn answer(q: &Value) -> Result<Value, String> {
    if q == "check" { let e = look(true).err().unwrap_or_default(); state(|s| s.error = e); }
    if q == "go" {
        let Some(new) = state(|s| if s.phase.is_empty() { s.error.clear(); s.part = 0.0; if s.new.is_some() { s.phase = "get"; } s.new.clone() } else { None }) else { return Ok(tell()) };
        std::thread::spawn(move || if let Err(e) = take(&new) { state(|s| (s.phase, s.error) = ("", e)); });
    }
    Ok(tell())
}
fn tell() -> Value { state(|s| json!({ "mine": MINE, "new": s.new.as_ref().map(|n| &n.version), "notes": s.new.as_ref().map(|n| &n.notes), "phase": s.phase, "part": if s.phase == "wait" { waited() } else { s.part }, "security": s.new.as_ref().is_some_and(|n| n.word.security), "all": s.new.as_ref().is_some_and(|n| n.word.all), "reason": s.new.as_ref().map(|n| &n.word.reason), "error": s.error, "asked": s.asked, "must": s.new.as_ref().is_some_and(|n| n.must), "soon": soon(), "alone": alone() })) }
/// How far the part with the rights is with fetching it.
#[cfg(windows)]
fn waited() -> f64 { std::fs::read_to_string(setup::waiting().join("part")).ok().and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(0.0) / 100.0 }
#[cfg(unix)]
fn waited() -> f64 { 0.0 }
#[cfg(windows)]
fn soon() -> bool { setup::soon() }
/// It updates without anybody doing something.
#[cfg(windows)]
fn alone() -> bool { setup::helped() }
#[cfg(unix)]
fn soon() -> bool { false }
#[cfg(unix)]
fn alone() -> bool { false }

#[cfg(any(windows, test))]
fn beside(exe: &Path, end: &str) -> PathBuf { exe.with_extension(end) }
/// The file, when it is the one that was published.
#[cfg(any(windows, test))]
fn fetched(new: &New, mut far: impl FnMut(f64)) -> Result<Vec<u8>, String> {
    let b = load(&new.file, 300 << 20, |p| { far(p); state(|s| s.part = p); })?; state(|s| s.phase = "check"); let sum = fetch::sha256(&b);
    let sums = String::from_utf8(load(&new.sums, 1 << 16, |_| ())?).unwrap_or_default(); let said = sums.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once(char::is_whitespace)).find(|l| l.1.trim().trim_start_matches('*') == new.name).map(|l| l.0.to_lowercase());
    if sum.len() != 64 || said.as_deref() != Some(&sum) || !new.digest.is_empty() && new.digest != sum || !b.starts_with(b"MZ") { return Err("The file is not the one that was published, so it was thrown away. Try again later.".into()); } Ok(b)
}
/// Here a package belongs to the system, so the person fetches it from the page of the new version.
#[cfg(unix)]
fn take(new: &New) -> Result<(), String> { let r = desk::browse(&new.page); std::thread::sleep(Duration::from_secs(3)); state(|s| s.phase = ""); r }
/// The new file is an installer: it closes this program, takes its place and opens it again. Windows asks for the rights.
#[cfg(windows)]
fn take(new: &New) -> Result<(), String> {
    // The part with the rights does it without a question of Windows. When it does not come around to it, Windows is asked.
    if setup::helped() { setup::show(setup::Sign::Now, true); state(|s| s.phase = "wait"); for _ in 0..600 { if !setup::helped() || setup::shows(setup::Sign::Failed) { break; } std::thread::sleep(Duration::from_millis(500)); } setup::show(setup::Sign::Now, false); state(|s| s.phase = "get"); }
    let began = Instant::now(); let b = fetched(new, |_| ())?; let dir = kept(); let file = dir.join(&new.name); let no = |e: std::io::Error| format!("The new version could not be kept: {e}");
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
        let n = newest(&l, "0.0.1", "https://h/", None).unwrap(); assert_eq!((n.version.as_str(), n.digest.as_str(), n.notes), ("0.0.10", "ab", vec!["Fast as the wind".to_string(), "two".into()]));
        assert!(newest(&l, "0.0.10", "https://h/", None).is_none() && newest(&l, "0.0.1", "https://other/", None).is_none() && numbers("v1.2").is_none() && numbers("1.2.3.4").is_none());
    }
    #[test]
    fn a_bad_version_may_not_stay() {
        let r = |tag: &str, body: &str| json!({ "tag_name": tag, "body": body, "assets": ([asset(&tag[1..]), "SHA256SUMS.txt".into()].map(|f: String| json!({ "name": f, "browser_download_url": format!("https://h/{f}") }))) });
        let must = |l: Value, mine: &str| newest(&l, mine, "https://h/", None).map(|n| (n.version, n.must)); let words = "Fixes\n\n- Every version before 0.0.3 updates itself to this one.\n";
        assert_eq!(must(json!([r("v0.0.3", words)]), "0.0.2"), Some(("0.0.3".into(), true))); assert_eq!(must(json!([r("v0.0.4", "- Better"), r("v0.0.3", words)]), "0.0.2"), Some(("0.0.4".into(), true)));
        assert_eq!(must(json!([r("v0.0.4", "- Better"), r("v0.0.3", words)]), "0.0.3"), Some(("0.0.4".into(), false))); assert_eq!(must(json!([r("v0.0.3", "- Better")]), "0.0.2"), Some(("0.0.3".into(), false)));
        assert_eq!(must(json!([r("v0.0.3", words)]), "0.0.3"), None); assert!(!too_old("Every version before x updates itself", [0, 0, 1]) && !too_old("every version is good", [0, 0, 1]));
    }
    #[test]
    fn our_server_has_the_last_word() {
        let r = |v: &str| json!({ "tag_name": format!("v{v}"), "body": "", "assets": ([asset(v), "SHA256SUMS.txt".into()].map(|f: String| json!({ "name": f, "browser_download_url": format!("https://h/{f}") }))) }); let l = json!([r("0.0.5"), r("0.0.4")]);
        let w = |c: Value| word(&json!({ "check": c })); assert!(w(json!(null)).is_none() && w(json!({ "target": "v1" })).is_none());
        assert!(newest(&l, "0.0.3", "https://h/", w(json!({ "newer_available": false, "security": true })).as_ref()).is_none());
        let n = newest(&l, "0.0.3", "https://h/", w(json!({ "newer_available": true, "target": "v0.0.4", "security": true, "all_before": true, "reason": "Bad\u{7} thing" })).as_ref()).unwrap(); assert!(n.version == "0.0.4" && n.must && n.word.security && n.word.all && n.word.reason == "Bad thing");
        assert_eq!(newest(&l, "0.0.3", "https://h/", w(json!({ "newer_available": true, "target": "v0.0.9" })).as_ref()).unwrap().version, "0.0.5");
        assert_eq!(notes("**New**\n- One\n\n## Download\n\n| a | b |\n\nWords\n## Fixed\n* `Two`"), ["# New", "One", "# Fixed", "Two"]);
    }
    /// GitHub gives no list to a line that asked too often: what our server says is enough, but only for a file at GitHub.
    #[test]
    fn our_server_alone_is_enough() {
        let name = asset("9.1.0"); let v = |url: &str, sha: &str| json!({ "check": { "newer_available": true, "target": "v9.1.0", "notes": "**New**\n- One", "file": { "name": asset("9.1.0"), "sha256": sha, "url": url } } }); let sum = "AB".repeat(32); let ask = |v: Value| told(&v, &word(&v).unwrap(), "https://h/dl/");
        let n = ask(v(&format!("https://h/dl/v9.1.0/{name}"), &sum)).unwrap(); assert!(n.version == "9.1.0" && n.sums == "https://h/dl/v9.1.0/SHA256SUMS.txt" && n.digest == "ab".repeat(32) && n.notes == ["# New", "One"] && !n.must);
        assert!(ask(v(&format!("https://other/dl/v9.1.0/{name}"), &sum)).is_none() && ask(v("https://h/dl/v9.1.0/other.exe", &sum)).is_none() && ask(v(&format!("https://h/dl/../{name}"), &sum)).is_none() && ask(v(&format!("https://h/dl/v9.1.0/{name}"), "ab")).is_none());
        let old = json!({ "check": { "newer_available": true, "target": "v0.0.1", "file": { "name": asset("0.0.1"), "sha256": sum, "url": format!("https://h/dl/v0.0.1/{}", asset("0.0.1")) } } }); assert!(ask(old).is_none());
    }
    /// A small GitHub on this computer: the right file is taken, a wrong one is not.
    #[test]
    fn takes_only_what_was_published() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let base = format!("http://{}", l.local_addr().unwrap()); let sum = fetch::sha256(b"MZ new"); let sums = format!("{}  other.zip\r\n{sum}  PcPiper-win-9.0.0-x64.exe\r\n", "0".repeat(64));
        std::thread::spawn(move || for mut c in l.incoming().flatten() { let mut b = [0u8; 2048]; let n = c.read(&mut b).unwrap_or(0); let t = String::from_utf8_lossy(&b[..n]).into_owned(); let body: &[u8] = if t.contains("/sums") { sums.as_bytes() } else if t.contains("/bad") { b"MZ bad" } else { b"MZ new" }; let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()); let _ = c.write_all(body); });
        let new = |f: &str, d: &str| New { version: "9.0.0".into(), name: "PcPiper-win-9.0.0-x64.exe".into(), file: format!("{base}/{f}"), sums: format!("{base}/sums"), digest: d.into(), ..Default::default() };
        assert_eq!(fetched(&new("good", ""), |_| ()).unwrap(), b"MZ new"); assert!(fetched(&new("bad", ""), |_| ()).is_err() && fetched(&new("good", "ff"), |_| ()).is_err());
    }
    #[test]
    fn changes_places() {
        let d = std::env::temp_dir().join(format!("pcpiper-swap-{}", std::process::id())); std::fs::create_dir_all(d.join("data")).unwrap(); std::fs::write(d.join("data/history"), "mine").unwrap(); let exe = d.join("PcPiper.exe"); std::fs::write(&exe, "one").unwrap();
        put(&exe, b"two").unwrap(); let read = |f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_default(); assert_eq!((read("PcPiper.exe"), read("PcPiper.old"), read("data/history")), ("two".into(), "one".into(), "mine".into()));
        back(&exe); assert_eq!((read("PcPiper.exe"), d.join("PcPiper.old").exists(), d.join("PcPiper.new").exists()), ("one".into(), false, false)); put(&exe, b"two").unwrap(); put(&exe, b"three").unwrap(); assert_eq!((read("PcPiper.exe"), read("PcPiper.old")), ("three".into(), "two".into())); std::fs::remove_dir_all(&d).unwrap();
    }
}
