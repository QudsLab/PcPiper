// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Tor, as its own program without a window. It is not part of this one: the official one is fetched when the person
//! agrees, or that of Tor Browser is used, with a folder and settings of its own, so an open Tor Browser is not touched.
use crate::{parts, win, Res};
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::Duration};

/// The one that was fetched, one next to this program (`tor\tor.exe`), or in a Tor Browser on the desktop or where its installer puts it.
pub fn program() -> Option<PathBuf> {
    if let Some(p) = parts::inside(parts::Id::Tor, "tor.exe") { return Some(p); }
    let own = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("tor").join("tor.exe")));
    own.into_iter().chain(browsers()).find(|p| p.is_file())
}
pub fn browsers() -> Vec<PathBuf> { [win::Place::Desktop, win::Place::Local, win::Place::Programs].into_iter().filter_map(win::folder).map(|d| d.join("Tor Browser").join("Browser").join("TorBrowser").join("Tor").join("tor.exe")).collect() }
/// The list of all computers of the network, as somebody already fetched it. It is public and the same for
/// everybody, and fetching it is most of the wait: the newest copy on this computer is taken along.
const LIST: &str = "cached-microdesc-consensus";
fn lists(dir: &Path) -> Vec<PathBuf> {
    let browser = browsers().into_iter().filter_map(|e| e.ancestors().nth(2).map(|d| d.join("Data").join("Tor")));
    let ours = dir.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|d| d.path());
    let mut all: Vec<_> = ours.chain(browser).filter_map(|d| Some((std::fs::metadata(d.join(LIST)).ok()?.modified().ok()?, d))).collect();
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    all.into_iter().map(|d| d.1).collect()
}
fn seed(dir: &Path) {
    let Some(from) = lists(dir).into_iter().next().filter(|d| d != dir) else { return };
    // The list goes last: without its parts it would be of no use.
    for f in ["cached-certs", "cached-microdescs", "cached-microdescs.new", LIST] { let _ = std::fs::copy(from.join(f), dir.join(f)); }
}
/// How many computers let connections out, by country. Empty before the first start.
pub fn exits(dir: &Path) -> HashMap<String, u32> {
    let Some(t) = lists(&dir.join("x")).first().and_then(|d| std::fs::read_to_string(d.join(LIST)).ok()) else { return HashMap::new() };
    count(&t)
}
fn count(list: &str) -> HashMap<String, u32> {
    let (mut out, mut land) = (HashMap::new(), "");
    for l in list.lines() {
        // "r name id date time address port .."
        if let Some(r) = l.strip_prefix("r ") { land = r.split(' ').nth(4).and_then(|a| a.parse().ok()).map_or("", crate::geo::country); }
        else if let Some(s) = l.strip_prefix("s ") { let has = |f| s.split(' ').any(|x| x == f); if land.len() == 2 && has("Exit") && has("Running") && !has("BadExit") { *out.entry(land.to_string()).or_default() += 1; } }
    }
    out
}
/// A country two letters long, or nothing.
pub fn land(c: &str) -> bool { c.is_empty() || c.len() == 2 && c.chars().all(|c| c.is_ascii_alphabetic()) }

fn settings(dir: &Path, exe: &Path, socks: u16, control: u16, exit: &str) -> String {
    let q = |p: &Path| format!("\"{}\"", p.to_string_lossy().replace('\\', "\\\\"));
    let mut s = format!("SocksPort 127.0.0.1:{socks} IsolateSOCKSAuth\nControlPort 127.0.0.1:{control}\nCookieAuthentication 1\nCookieAuthFile {}\nDataDirectory {}\nClientOnly 1\nAvoidDiskWrites 1\nClientBootstrapConsensusMaxInProgressTries 5\nLog notice stdout\n__OwningControllerProcess {}\n", q(&dir.join("cookie")), q(dir), std::process::id());
    for (k, f) in [("GeoIPFile", "geoip"), ("GeoIPv6File", "geoip6")] { if let Some(p) = [exe.with_file_name(f), exe.with_file_name("..").join("data").join(f)].into_iter().find(|p| p.is_file()) { s += &format!("{k} {}\n", q(&p)); } }
    if !exit.is_empty() { s += &format!("ExitNodes {{{}}}\nStrictNodes 1\n", exit.to_lowercase()); }
    s
}
/// "Bootstrapped 45% (requesting_descriptors): Asking for relay descriptors"
fn progress(line: &str) -> Option<(u8, String)> { let r = line.split_once("Bootstrapped ")?.1; let (n, r) = r.split_once('%')?; Some((n.parse().ok()?, r.split_once(": ").map_or("", |x| x.1).trim().into())) }

pub struct Tor { child: Child, pub socks: u16, control: u16, dir: PathBuf, at: Arc<Mutex<(u8, String)>> }
impl Tor {
    pub fn start(dir: &Path, exit: &str) -> Res<Tor> {
        if !land(exit) { return Err("The country has two letters.".into()); }
        let exe = program().ok_or("Tor is not here yet.")?;
        std::fs::create_dir_all(dir)?;
        seed(dir);
        // Two free ports. Somebody could take one before Tor does; it then ends and says so.
        let (a, b) = (TcpListener::bind("127.0.0.1:0")?, TcpListener::bind("127.0.0.1:0")?);
        let (socks, control) = (a.local_addr()?.port(), b.local_addr()?.port());
        drop((a, b));
        let file = dir.join("torrc");
        std::fs::write(&file, settings(dir, &exe, socks, control, exit))?;
        use crate::win::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let mut child = Command::new(&exe).arg("-f").arg(&file).arg("--defaults-torrc").arg(dir.join("none")).arg("--ignore-missing-torrc").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn()?;
        let (at, out) = (Arc::new(Mutex::new((0, "Starting".to_string()))), child.stdout.take().unwrap());
        let w = at.clone();
        std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { let mut w = w.lock().unwrap(); if let Some(p) = progress(&l) { *w = p; } else if l.contains("[err]") { w.1 = l.split_once("[err] ").map_or(l.clone(), |x| x.1.into()); } });
        Ok(Tor { child, socks, control, dir: dir.into(), at })
    }
    /// How far it is, 0 to 100, and what it does now. An error when it has ended.
    pub fn state(&mut self) -> Result<(u8, String), String> { let s = self.at.lock().unwrap().clone(); match self.child.try_wait() { Ok(None) => Ok(s), _ => Err(format!("Tor stopped: {}", s.1)) } }
    /// New ways through the network for connections from now on.
    pub fn renew(&self) -> Res<()> {
        let cookie: String = std::fs::read(self.dir.join("cookie"))?.iter().map(|b| format!("{b:02x}")).collect();
        let mut s = TcpStream::connect(("127.0.0.1", self.control))?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.write_all(format!("AUTHENTICATE {cookie}\r\nSIGNAL NEWNYM\r\nQUIT\r\n").as_bytes())?;
        let mut a = String::new();
        s.read_to_string(&mut a)?;
        if a.lines().filter(|l| l.starts_with("250")).count() >= 2 { Ok(()) } else { Err(format!("Tor answered: {}", a.lines().next().unwrap_or("nothing")).into()) }
    }
}
impl Drop for Tor { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_and_writes_what_tor_wants() {
        assert_eq!(progress("Dec 26 [notice] Bootstrapped 45% (x): Asking for it"), Some((45, "Asking for it".into())));
        assert_eq!(progress("Opening Socks listener"), None);
        let s = settings(Path::new("C:\\a b"), Path::new("C:\\none\\tor.exe"), 1, 2, "DE");
        assert!(s.contains("DataDirectory \"C:\\\\a b\"\n") && s.contains("ExitNodes {de}\nStrictNodes 1\n") && !s.contains("GeoIP"));
        assert_eq!(count("r a b 2026-01-01 00:00:00 8.8.8.8 1 0\nm x\ns Exit Fast Running\nr a b 2026-01-01 00:00:00 8.8.4.4 1 0\ns Fast Running\n"), [("US".to_string(), 1)].into());
        assert!(land("") && land("DE") && !land("de}\nx") && !land("1a"));
    }
}
