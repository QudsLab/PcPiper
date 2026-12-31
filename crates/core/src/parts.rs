// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Programs of others that some ways out need. None of them is inside this program. When the person agrees, the
//! official file for this kind of computer is taken from its maker, checked, and then used. Where the makers have
//! none, that is said and nothing else is tried.
use crate::{cloud, fyre, ovpn, tor, vpn, win::{fetch::{self, get}, process}, Res};
use serde::{Deserialize, Serialize};
use std::{fs::File, io::{Read, Write}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex, MutexGuard, OnceLock}};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id { Tor, Ovpn, Wire, Fyre, Cloud }
/// What the person is told before anything is taken.
#[derive(Serialize)]
pub struct Part { pub id: Id, pub name: &'static str, pub maker: &'static str, pub what: &'static str, pub licence: &'static str, pub terms: &'static str, pub from: &'static str, pub size: &'static str, /** What installing it changes. */ pub changes: &'static str, pub admin: bool }
pub const ALL: [Part; 5] = [
    Part { id: Id::Tor, name: "Tor", maker: "The Tor Project", what: "Finds the way through the Tor network. This is only the part without a browser.", licence: "Free, open source (BSD)", terms: "https://gitlab.torproject.org/tpo/core/tor/-/raw/main/LICENSE", from: "dist.torproject.org", size: "about 23 MB", changes: "It is unpacked into the folder of PcPiper. Nothing is installed.", admin: false },
    Part { id: Id::Ovpn, name: "OpenVPN Community", maker: "OpenVPN Inc.", what: "Makes the tunnel for profiles with an .ovpn file.", licence: "Free, open source (GPL 2)", terms: "https://openvpn.net/community-license/", from: "swupdate.openvpn.org", size: "about 6 MB", changes: "It adds a program and a network driver to Windows, without its own window and without a start at sign-in.", admin: true },
    Part { id: Id::Wire, name: "WireGuard", maker: "WireGuard LLC", what: "Makes the tunnel for profiles with a .conf file, for the whole computer or for single apps.", licence: "Free, open source (MIT)", terms: "https://github.com/WireGuard/wireguard-windows/blob/master/COPYING", from: "download.wireguard.com", size: "about 8 MB", changes: "It adds a program and a network driver to Windows, without its own window and without a start at sign-in.", admin: true },
    Part { id: Id::Fyre, name: "ProxiFyre", maker: "Vadim Smirnov (WireSock)", what: "Takes in apps that ignore the proxy setting of Windows and brings them to a profile here.", licence: "Free, open source (AGPL 3). Its driver is free for personal use", terms: "https://github.com/wiresock/proxifyre/blob/main/LICENSE", from: "github.com/wiresock", size: "about 3 MB", changes: "It is unpacked into the folder of PcPiper. Its network driver, Windows Packet Filter, is added to Windows, and the Visual C++ files of Microsoft if they are missing.", admin: true },
    Part { id: Id::Cloud, name: "cloudflared", maker: "Cloudflare", what: "Gives a program on this computer an address in the internet.", licence: "Free, open source (Apache 2)", terms: "https://github.com/cloudflare/cloudflared/blob/master/LICENSE", from: "github.com/cloudflare", size: if cfg!(windows) { "about 56 MB" } else if cfg!(target_os = "macos") { "about 22 MB" } else { "about 41 MB" }, changes: "It is one file in the folder of PcPiper. Nothing is installed.", admin: false },
];
fn part(id: Id) -> &'static Part { ALL.iter().find(|p| p.id == id).unwrap() }

/// How the maker calls the file for this kind of computer. None: there is no official one.
fn official(id: Id, os: &str, cpu: &str) -> Option<&'static str> {
    Some(match (id, os, cpu) {
        (Id::Tor, "windows", "x86_64") => "windows-x86_64", (Id::Tor, "windows", "x86") => "windows-i686",
        (Id::Tor, "linux", "x86_64") => "linux-x86_64", (Id::Tor, "linux", "aarch64") => "linux-aarch64",
        (Id::Tor, "macos", "x86_64") => "macos-x86_64", (Id::Tor, "macos", "aarch64") => "macos-aarch64",
        (Id::Tor, "android", "x86_64") => "android-x86_64", (Id::Tor, "android", "aarch64") => "android-aarch64", (Id::Tor, "android", "arm") => "android-armv7",
        (Id::Ovpn, "windows", "x86_64") => "amd64", (Id::Ovpn, "windows", "aarch64") => "arm64", (Id::Ovpn, "windows", "x86") => "x86",
        (Id::Wire, "windows", "x86_64") => "amd64", (Id::Wire, "windows", "aarch64") => "arm64", (Id::Wire, "windows", "x86") => "x86",
        (Id::Fyre, "windows", "x86_64") => "x64", (Id::Fyre, "windows", "aarch64") => "ARM64", (Id::Fyre, "windows", "x86") => "x86",
        (Id::Cloud, "windows", "x86_64" | "aarch64") => "cloudflared-windows-amd64.exe", (Id::Cloud, "windows", "x86") => "cloudflared-windows-386.exe", (Id::Cloud, "linux", "x86_64") => "cloudflared-linux-amd64", (Id::Cloud, "linux", "aarch64") => "cloudflared-linux-arm64",
        (Id::Cloud, "macos", "x86_64") => "cloudflared-darwin-amd64.tgz", (Id::Cloud, "macos", "aarch64") => "cloudflared-darwin-arm64.tgz",
        _ => return None,
    })
}

static HOME: OnceLock<PathBuf> = OnceLock::new();
/// Where what was taken is kept. Told once, when the program starts.
pub fn keep_in(dir: PathBuf) { let _ = HOME.set(dir); }
pub fn folder(id: Id) -> Option<PathBuf> { HOME.get().map(|h| h.join(format!("{id:?}").to_lowercase())) }
/// A program in the folder of a part, at most three folders down.
pub fn inside(id: Id, name: &str) -> Option<PathBuf> { find(&folder(id)?, name, 3) }
fn find(dir: &Path, name: &str, deep: u8) -> Option<PathBuf> {
    let p = dir.join(name);
    if p.is_file() { return Some(p); }
    if deep == 0 { return None; }
    std::fs::read_dir(dir).ok()?.flatten().filter(|d| d.file_type().is_ok_and(|t| t.is_dir())).find_map(|d| find(&d.path(), name, deep - 1))
}
pub fn is_official(id: Id) -> bool { official(id, std::env::consts::OS, fetch::processor()).is_some() }
pub fn found(id: Id) -> Option<PathBuf> { match id { Id::Tor => tor::program(), Id::Ovpn => ovpn::program(), Id::Wire => vpn::program(), Id::Fyre => fyre::program(), Id::Cloud => cloud::program() } }

#[derive(Serialize, Clone, Default)]
pub struct Work { pub says: String, pub done: u64, pub total: u64 }
#[derive(Serialize)]
pub struct Line { #[serde(flatten)] pub about: &'static Part, pub here: bool, /** Taken by us, so it can be thrown away again. */ pub ours: bool, /** How we know that it is the one of its maker. */ pub proof: String, pub version: String, pub official: bool, pub work: Option<Work>, pub error: String }
#[derive(Default)]
struct Now { id: Option<Id>, work: Work, error: Option<(Id, String)> }
static NOW: Mutex<Option<Now>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);
fn now() -> MutexGuard<'static, Option<Now>> { let mut g = NOW.lock().unwrap_or_else(|e| e.into_inner()); g.get_or_insert_default(); g }
fn says(text: &str) { if let Some(n) = now().as_mut() { n.work = Work { says: text.into(), ..Default::default() }; } }

pub fn list() -> Vec<Line> {
    let g = now();
    let n = g.as_ref().unwrap();
    ALL.iter().map(|p| {
        let dir = folder(p.id);
        let here = found(p.id);
        Line {
            proof: here.as_ref().map(|h| proof(p, h)).unwrap_or_default(), ours: here.as_ref().zip(dir.as_ref()).is_some_and(|(h, d)| h.starts_with(d)), here: here.is_some(), official: official(p.id, std::env::consts::OS, fetch::processor()).is_some(),
            version: dir.and_then(|d| std::fs::read_to_string(d.join("version")).ok()).unwrap_or_default(),
            work: (n.id == Some(p.id)).then(|| n.work.clone()), error: n.error.as_ref().filter(|e| e.0 == p.id).map(|e| e.1.clone()).unwrap_or_default(), about: p,
        }
    }).collect()
}
/// Windows checks the signature of an installed program, once for each file. What lies in our folder came with the checksum of its maker, or it would not be there.
fn proof(p: &Part, at: &Path) -> String {
    if folder(p.id).is_some_and(|d| at.starts_with(d)) { return format!("Checksum of {} matches", p.maker); }
    static KNOWN: Mutex<Vec<(PathBuf, String)>> = Mutex::new(vec![]);
    if let Some(k) = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|k| k.0 == at) { return k.1.clone(); }
    let s = fetch::signer(at).map_or_else(String::new, |w| format!("Signed by {w}"));
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).push((at.into(), s.clone())); s
}
pub fn stop() { STOP.store(true, Relaxed); }
/// Throws away what was taken. Installed programs are left to Windows.
pub fn remove(id: Id) -> Res<()> {
    if now().as_ref().unwrap().id.is_some() { return Err("Wait until the download is done.".into()); }
    let Some(d) = folder(id).filter(|d| d.is_dir()) else { return Ok(()) };
    if used(&d) { return Err(format!("{} is still in use. Disconnect its profiles first.", part(id).name).into()); }
    Ok(away(&d)?)
}
/// Whether a program from this folder runs. Windows would let us take most of it away meanwhile.
fn used(d: &Path) -> bool { let d = d.to_string_lossy().to_lowercase(); process::list().iter().any(|p| process::path(p.pid).to_lowercase().starts_with(&d)) }
/// Out of the way in one step, then thrown away.
fn away(d: &Path) -> std::io::Result<()> {
    let old = d.with_extension("old");
    let _ = std::fs::remove_dir_all(&old);
    std::fs::rename(d, &old)?;
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}
/// What goes into Windows itself. The part with administrator rights does it, so Windows does not ask for each one, and no window opens.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Fit { Ovpn, Wire, /** What ProxiFyre takes hold of connections with. */ Driver, /** The Visual C++ files that ProxiFyre needs. */ Runtime }
impl Fit {
    pub fn id(self) -> Id { match self { Fit::Ovpn => Id::Ovpn, Fit::Wire => Id::Wire, _ => Id::Fyre } }
    pub fn here(self) -> bool { match self { Fit::Ovpn | Fit::Wire => found(self.id()).is_some(), Fit::Driver => fyre::driver(), Fit::Runtime => fyre::runtime() } }
    /// Its name in the list of installed programs, and its maker there.
    fn listed(self) -> Option<(&'static str, &'static str)> { match self { Fit::Ovpn => Some(("OpenVPN", "OpenVPN")), Fit::Wire => Some(("WireGuard", "WireGuard LLC")), Fit::Driver => Some(("Windows Packet Filter", "NT KERNEL")), Fit::Runtime => None } }
}
/// How to set each one up without a window, for `msiexec` or its own installer.
const OVPN_PARTS: &str = "ADDLOCAL=OpenVPN,Drivers,Drivers.OvpnDco,Drivers.TAPWindows6";
fn begin(id: Id, name: &str) -> Res<()> { let mut g = now(); let n = g.as_mut().unwrap(); if n.id.is_some() { return Err("One download at a time.".into()); } *n = Now { id: Some(id), work: Work { says: name.into(), ..Default::default() }, error: None }; STOP.store(false, Relaxed); Ok(()) }
fn ended(id: Id, r: Res<()>) { let mut g = now(); let n = g.as_mut().unwrap(); n.id = None; if let Err(e) = r { n.error = Some((id, e.to_string())); } }
/// Only administrators can write there, so nobody can put another file in the place of one that was checked.
fn safe_place() -> Res<PathBuf> { Ok(crate::win::program_files().ok_or("Windows did not say where programs are.")?.join(if cfg!(debug_assertions) { "PcPiperTest" } else { "PcPiper" }).join("parts")) }
pub fn fitting() -> crate::model::Fitting { let g = now(); let n = g.as_ref().unwrap(); crate::model::Fitting { busy: n.id.is_some(), says: if n.id.is_some() { n.work.says.clone() } else { String::new() }, done: n.work.done, total: n.work.total, error: n.error.as_ref().map(|e| e.1.clone()).unwrap_or_default() } }
/// Begins to install one without a window. Only with administrator rights.
pub fn fit(w: Fit) -> Res<()> {
    if !process::me().1 { return Err("Windows only lets an administrator install this.".into()); }
    if w.here() { return Ok(()); }
    let dir = safe_place()?;
    begin(w.id(), "Asking its maker")?;
    std::thread::spawn(move || {
        let _ = std::fs::remove_dir_all(&dir);
        let r = std::fs::create_dir_all(&dir).map_err(Into::into).and_then(|_| put_in(w, &dir));
        let _ = std::fs::remove_dir_all(&dir);
        ended(w.id(), r);
    });
    Ok(())
}
fn put_in(w: Fit, dir: &Path) -> Res<()> {
    let (file, _held) = brought(w, dir)?;
    #[cfg(windows)] let online = w == Fit::Driver && crate::relay::reaches(None).is_ok();
    says("Installing");
    let r = match w {
        Fit::Runtime => run(&file, &["/install", "/quiet", "/norestart"]),
        _ => { let file = file.to_string_lossy().to_string(); let more = match w { Fit::Ovpn => OVPN_PARTS, Fit::Wire => "DO_NOT_LAUNCH=1", _ => "" }; let all: Vec<&str> = ["/i", &file, "/qn", "/norestart", more].into_iter().filter(|a| !a.is_empty()).collect(); run(&fetch::system_folder().join("msiexec.exe"), &all) }
    };
    r?;
    // Windows takes this driver into every network card, and they are gone for some seconds. Nothing else goes on until they are back.
    #[cfg(windows)] if online { says("Waiting for the network"); let t = std::time::Instant::now(); let mut good = 0; while good < 3 && t.elapsed().as_secs() < 40 { good = if crate::relay::reaches(None).is_ok() { good + 1 } else { 0 }; std::thread::sleep(std::time::Duration::from_millis(700)); } }
    if w.here() { Ok(()) } else { Err("It was installed, but it is not where it should be. Restart the computer once.".into()) }
}
/// Windows installs one program at a time, so another installer is waited for.
fn run(exe: &Path, args: &[&str]) -> Res<()> {
    use crate::win::CommandExt;
    for _ in 0..40 {
        let code = std::process::Command::new(exe).args(args).creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status()?.code().unwrap_or(-1);
        match code {
            0 | 3010 | 1641 => return Ok(()),
            // The Visual C++ files: a newer one is here already.
            1638 => return Ok(()),
            1618 => { says("Waiting for another installer to end"); std::thread::sleep(std::time::Duration::from_secs(5)); if STOP.load(Relaxed) { return Err("You stopped it.".into()); } says("Installing"); }
            n => return Err(format!("Windows did not install it ({n}).").into()),
        }
    }
    Err("Another installer is still open. Close it, then try again.".into())
}
/// Takes away what `fit` put there.
pub fn unfit(w: Fit) -> Res<()> {
    if !process::me().1 { return Err("Windows only lets an administrator do this.".into()); }
    let (name, maker) = w.listed().ok_or("This one stays: other programs use it too.")?;
    let code = crate::win::apps::product(name, maker).ok_or_else(|| format!("{name} is not among the installed programs."))?;
    begin(w.id(), "Taking it away")?;
    std::thread::spawn(move || ended(w.id(), run(&fetch::system_folder().join("msiexec.exe"), &["/x", &code, "/qn", "/norestart"])));
    Ok(())
}
/// The official file, checked, and held so that nobody changes it any more.
fn brought(w: Fit, dir: &Path) -> Res<(PathBuf, File)> {
    let word = official(w.id(), std::env::consts::OS, fetch::processor()).ok_or("There is no official version for this kind of computer.")?;
    let (got, by) = match w {
        Fit::Ovpn => { let (url, name) = newest_ovpn(&page("https://swupdate.openvpn.org/community/releases/").or_else(|_| page("https://openvpn.net/community/"))?, word).ok_or("openvpn.net shows no installer for this kind of computer now.")?; (load(&url, &dir.join(name), None)?, "OpenVPN") }
        Fit::Wire => { let (sum, name) = newest_guard(&page(&format!("{GUARD}latest.sig"))?, word).ok_or("wireguard.com shows no installer for this kind of computer now.")?; (load(&format!("{GUARD}{name}"), &dir.join(&name), Some(&format!("{B2}{sum}")))?, "WireGuard LLC") }
        Fit::Driver => { let a = release("wiresock", "ndisapi", &format!(".{word}.msi"))?; (load(&a.url, &dir.join(&a.name), Some(&a.sum))?, "") }
        Fit::Runtime => { let word = word.to_lowercase(); (load(&format!("https://aka.ms/vc14/vc_redist.{word}.exe"), &dir.join("vc_redist.exe"), None)?, "Microsoft Corporation") }
    };
    let who = fetch::signer(&got.0).ok_or("The file is not signed by its maker, so it was not opened.")?;
    if !who.contains(by) { return Err(format!("The file is signed by {who}, not by its maker, so it was not opened.").into()); }
    says(&format!("Signed by {who}")); Ok(got)
}
const GUARD: &str = "https://download.wireguard.com/windows-client/";
/// In front of a sum that is not a SHA-256: WireGuard publishes BLAKE2b with 256 bits, which has the same length.
const B2: &str = "blake2b ";
/// BLAKE2b with 256 bits and without a key (RFC 7693).
fn blake2b(all: &[u8]) -> String {
    const IV: [u64; 8] = [0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1, 0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179];
    const ORDER: [[usize; 16]; 10] = [[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3], [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4], [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8], [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13], [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9], [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11], [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10], [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5], [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0]];
    const MIX: [[usize; 4]; 8] = [[0, 4, 8, 12], [1, 5, 9, 13], [2, 6, 10, 14], [3, 7, 11, 15], [0, 5, 10, 15], [1, 6, 11, 12], [2, 7, 8, 13], [3, 4, 9, 14]];
    let mut h = IV; h[0] ^= 0x0101_0020; let n = all.len().div_ceil(128).max(1);
    for i in 0..n {
        let part = &all[i * 128..all.len().min((i + 1) * 128)]; let mut b = [0u8; 128]; b[..part.len()].copy_from_slice(part); let m: Vec<u64> = b.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap_or_default())).collect();
        let mut v = [0u64; 16]; v[..8].copy_from_slice(&h); v[8..].copy_from_slice(&IV); v[12] ^= (i * 128 + part.len()) as u64; if i + 1 == n { v[14] = !v[14]; }
        for round in 0..12 { let s = &ORDER[round % 10]; for (k, [a, b, c, d]) in MIX.into_iter().enumerate() {
            v[a] = v[a].wrapping_add(v[b]).wrapping_add(m[s[2 * k]]); v[d] = (v[d] ^ v[a]).rotate_right(32); v[c] = v[c].wrapping_add(v[d]); v[b] = (v[b] ^ v[c]).rotate_right(24);
            v[a] = v[a].wrapping_add(v[b]).wrapping_add(m[s[2 * k + 1]]); v[d] = (v[d] ^ v[a]).rotate_right(16); v[c] = v[c].wrapping_add(v[d]); v[b] = (v[b] ^ v[c]).rotate_right(63);
        } }
        for k in 0..8 { h[k] ^= v[k] ^ v[k + 8]; }
    }
    h[..4].iter().flat_map(|w| w.to_le_bytes()).map(|b| format!("{b:02x}")).collect()
}
/// Checksum and name of the newest installer, from the list of its makers.
fn newest_guard(list: &str, word: &str) -> Option<(String, String)> {
    list.lines().filter_map(|l| l.split_once("  ")).filter(|(s, n)| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()) && n.trim().strip_prefix(&format!("wireguard-{word}-")).and_then(|n| n.strip_suffix(".msi")).is_some_and(plain)).max_by_key(|(_, n)| numbers(n.trim().rsplit('-').next().unwrap_or(""))).map(|(s, n)| (s.into(), n.trim().into()))
}
/// Begins to take a part. Only after the person has seen what it is and agreed.
pub fn take(id: Id) -> Res<()> {
    let p = part(id);
    let word = official(id, std::env::consts::OS, fetch::processor()).ok_or_else(|| format!("{} has no official version for this kind of computer.", p.name))?;
    let home = folder(id).ok_or("There is no folder for it.")?;
    if used(&home) { return Err(format!("{} is still in use. Disconnect its profiles first.", p.name).into()); }
    begin(id, &format!("Asking {}", p.from))?;
    std::thread::spawn(move || {
        let temp = home.with_extension("part");
        let _ = std::fs::remove_dir_all(&temp);
        let r = std::fs::create_dir_all(&temp).map_err(Into::into).and_then(|_| bring(id, word, &temp, &home));
        let _ = std::fs::remove_dir_all(&temp);
        ended(id, r);
    });
    Ok(())
}

fn bring(id: Id, word: &str, temp: &Path, home: &Path) -> Res<()> {
    match id {
        Id::Tor => {
            let v = tor_version(&page("https://aus1.torproject.org/torbrowser/update_3/release/download-windows-x86_64.json")?)?;
            let (name, at) = (format!("tor-expert-bundle-{word}-{v}.tar.gz"), format!("https://dist.torproject.org/torbrowser/{v}/"));
            let sum = sum_of(&page(&format!("{at}sha256sums-signed-build.txt"))?, &name).ok_or("The Tor Project lists no checksum for this file.")?;
            let (file, _held) = load(&format!("{at}{name}"), &temp.join(&name), Some(&sum))?;
            unpack(&file, temp, home, &v, "tor.exe")
        }
        // Without the part that has the rights Windows asks for each one. Only its progress is shown.
        Id::Ovpn => asked(Fit::Ovpn, temp, &format!("/qb /norestart {OVPN_PARTS}")),
        Id::Wire => asked(Fit::Wire, temp, "/qb /norestart DO_NOT_LAUNCH=1"),
        Id::Fyre => {
            if !fyre::runtime() { asked(Fit::Runtime, temp, "/install /passive /norestart")?; }
            if !fyre::driver() { says("Asking github.com for the driver"); asked(Fit::Driver, temp, "/qb /norestart")?; }
            says("Asking github.com");
            let a = release("wiresock", "proxifyre", &format!("-{word}.zip"))?;
            let (file, _held) = load(&a.url, &temp.join(&a.name), Some(&a.sum))?;
            unpack(&file, temp, home, &a.version, fyre::EXE)
        }
        Id::Cloud => {
            says("Asking github.com"); let a = release("cloudflare", "cloudflared", word)?; let (file, held) = load(&a.url, &temp.join(&a.name), Some(&a.sum))?;
            if word.ends_with(".tgz") { return unpack(&file, temp, home, &a.version, "cloudflared"); }
            // It is the program itself.
            let out = temp.join("new"); std::fs::create_dir_all(&out)?; let to = out.join(if cfg!(windows) { "cloudflared.exe" } else { "cloudflared" }); drop(held); std::fs::rename(&file, &to)?; #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755))?; }
            std::fs::write(out.join("version"), &a.version)?; if home.exists() { away(home)?; } Ok(std::fs::rename(out, home)?)
        }
    }
}
/// The newest file of a project. GitHub answers its API only 60 times an hour for one address, which all people behind
/// a VPN share. Its ordinary page tells the same.
fn release(who: &str, repo: &str, end: &str) -> Res<Asset> {
    let at = format!("https://github.com/{who}/{repo}/releases/");
    if let Ok(j) = page(&format!("https://api.github.com/repos/{who}/{repo}/releases/latest")) { return asset(&j, &format!("{at}download/"), end); }
    let tag = tag_of(&page(&format!("{at}latest"))?, who, repo).ok_or("Its maker shows no version now.")?;
    asset_of(&page(&format!("{at}expanded_assets/{tag}"))?, who, repo, &tag, end).ok_or_else(|| "Its maker shows no file with a checksum for this kind of computer now.".into())
}
/// A short text of a page, up to 4 MB.
fn page(url: &str) -> Res<String> {
    let mut all = vec![];
    get(url, |b, _| { all.extend(b); if all.len() > 4 << 20 { return Err("This page is far too long.".into()); } Ok(()) })?;
    Ok(String::from_utf8_lossy(&all).into())
}
/// Brings a file here and checks it. The returned handle keeps everybody from changing it afterwards.
fn load(url: &str, to: &Path, sum: Option<&str>) -> Res<(PathBuf, File)> {
    const MOST: u64 = 150 << 20;
    let (mut f, mut done) = (File::create(to)?, 0u64);
    says("Downloading");
    get(url, |b, total| {
        if STOP.load(Relaxed) { return Err("You stopped the download.".into()); }
        done += b.len() as u64;
        if done > MOST || total > MOST { return Err("This file is far larger than it should be.".into()); }
        f.write_all(b)?;
        if let Some(n) = now().as_mut() { (n.work.done, n.work.total) = (done, total); }
        Ok(())
    })?;
    f.sync_all()?;
    drop(f);
    says("Checking that it is the file of its maker");
    let mut held = held(to)?;
    if let Some(sum) = sum {
        let mut all = Vec::with_capacity(done as usize);
        held.read_to_end(&mut all)?;
        let is = match sum.strip_prefix(B2) { Some(s) => blake2b(&all).eq_ignore_ascii_case(s), None => fetch::sha256(&all).eq_ignore_ascii_case(sum) };
        if !is { return Err("The file is not the one its maker published, so it was thrown away.".into()); }
    }
    Ok((to.into(), held))
}
/// While it is open, others may only read it.
#[cfg(windows)]
fn held(f: &Path) -> std::io::Result<File> { use std::os::windows::fs::OpenOptionsExt; std::fs::OpenOptions::new().read(true).share_mode(1).open(f) }
#[cfg(unix)]
fn held(f: &Path) -> std::io::Result<File> { File::open(f) }
fn asked(w: Fit, temp: &Path, how: &str) -> Res<()> {
    let (file, held) = brought(w, temp)?;
    fetch::install(&file, &held, how)?;
    if w.here() { Ok(()) } else { Err("The installer was closed, but the program is not there yet.".into()) }
}
/// Windows brings a program for archives. The new folder takes the place of the old one only when all is there.
fn unpack(file: &Path, temp: &Path, home: &Path, version: &str, must: &str) -> Res<()> {
    use crate::win::CommandExt;
    says("Unpacking");
    let out = temp.join("new");
    std::fs::create_dir_all(&out)?;
    let r = std::process::Command::new(fetch::system_folder().join(if cfg!(windows) { "tar.exe" } else { "tar" })).arg("-xf").arg(file).arg("-C").arg(&out).creation_flags(0x0800_0000).output().map_err(|_| "This Windows has no program to unpack it.")?;
    if !r.status.success() || find(&out, must, 3).is_none() { return Err("The file could not be unpacked.".into()); }
    std::fs::write(out.join("version"), version)?;
    if home.exists() { away(home)?; }
    Ok(std::fs::rename(out, home)?)
}

// ---------- reading what the makers publish
fn plain(v: &str) -> bool { !v.is_empty() && v.len() < 20 && v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') }
fn tor_version(json: &str) -> Res<String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| "The Tor Project did not say which version is the newest.")?;
    v["version"].as_str().filter(|v| plain(v)).map(Into::into).ok_or_else(|| "The Tor Project did not say which version is the newest.".into())
}
fn sum_of(list: &str, name: &str) -> Option<String> { list.lines().filter_map(|l| l.split_once(char::is_whitespace)).find(|(_, n)| n.trim().trim_start_matches('*') == name).map(|(s, _)| s.to_string()).filter(|s| s.len() == 64) }
fn numbers(v: &str) -> Vec<u32> { v.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect() }
/// Pages list several versions: the highest one counts.
fn newest_ovpn(html: &str, word: &str) -> Option<(String, String)> {
    const AT: &str = "https://swupdate.openvpn.org/community/releases/";
    let end = format!("-{word}.msi");
    let name = html.match_indices("OpenVPN-").filter_map(|(i, _)| { let n = &html[i..]; let n = &n[..n.find(".msi")? + 4]; (n.len() < 60 && n.ends_with(&end) && n.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))).then_some(n) }).max_by_key(|n| numbers(n.strip_suffix(&end).unwrap_or(n)))?;
    Some((format!("{AT}{name}"), name.into()))
}
#[derive(Debug, PartialEq)]
struct Asset { name: String, url: String, sum: String, version: String }
fn asset(json: &str, at: &str, end: &str) -> Res<Asset> {
    let v: serde_json::Value = serde_json::from_str(json)?;
    let version = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let a = v["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(end))).ok_or("Its maker shows no file for this kind of computer now.")?;
    let (name, url) = (a["name"].as_str().unwrap_or(""), a["browser_download_url"].as_str().unwrap_or(""));
    let sum = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|s| s.len() == 64).ok_or("Its maker lists no checksum for this file.")?;
    if !plain(&version) || !url.starts_with(at) || !name.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) { return Err("The page of its maker looks different than expected.".into()); }
    Ok(Asset { name: name.into(), url: url.into(), sum: sum.into(), version })
}

/// With the "v" that some makers write in front.
fn tag_of(html: &str, who: &str, repo: &str) -> Option<String> { let m = format!("/{who}/{repo}/releases/tag/"); let t: String = html.split_once(&m)?.1.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.').collect(); plain(t.trim_start_matches('v')).then_some(t) }
/// The link to the file, and the first checksum after it, before the next link.
fn asset_of(html: &str, who: &str, repo: &str, tag: &str, end: &str) -> Option<Asset> {
    let mark = format!("href=\"/{who}/{repo}/releases/download/{tag}/");
    html.split(&mark).skip(1).find_map(|r| {
        let (name, after) = r.split_once('"')?;
        let sum = after.split_once("sha256:")?.1.get(..64)?;
        (name.ends_with(end) && name.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) && sum.chars().all(|c| c.is_ascii_hexdigit())).then(|| Asset { name: name.into(), url: format!("https://github.com/{who}/{repo}/releases/download/{tag}/{name}"), sum: sum.into(), version: tag.trim_start_matches('v').into() })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_where_there_is_none() {
        assert_eq!(official(Id::Tor, "windows", "aarch64"), None);
        assert_eq!(official(Id::Wire, "linux", "x86_64"), None);
        assert_eq!(official(Id::Tor, "android", "aarch64"), Some("android-aarch64"));
        assert!(ALL.iter().all(|p| official(p.id, "windows", "x86_64").is_some() && official(p.id, "plan9", "x86_64").is_none()));
    }
    #[test]
    fn reads_what_makers_publish() {
        assert_eq!(tor_version(r#"{"version":"16.0.4"}"#).unwrap(), "16.0.4");
        assert!(tor_version(r#"{"version":"../../x"}"#).is_err() && tor_version("no").is_err());
        let s = "a".repeat(64);
        assert_eq!(sum_of(&format!("{}  other.gz\n{s}  tor.gz\n", "b".repeat(64)), "tor.gz"), Some(s.clone()));
        let page = "<a href=\"https://swupdate.openvpn.org/community/releases/OpenVPN-2.7.9-I002-amd64.msi\">OpenVPN-2.7.10-I001-amd64.msi</a> OpenVPN-2.7.11-I001-arm64.msi OpenVPN-GUI";
        assert_eq!(newest_ovpn(page, "amd64").unwrap().0, "https://swupdate.openvpn.org/community/releases/OpenVPN-2.7.10-I001-amd64.msi");
        assert_eq!(newest_ovpn("nothing", "amd64"), None);
        let list = format!("untrusted comment: x\nRWRN==\n{s}  wireguard-amd64-1.9.1.msi\n{}  wireguard-amd64-1.10.0.msi\n{s}  wireguard-arm64-2.0.msi\n{s}  wireguard-amd64-9/../x.msi\n", "c".repeat(64));
        assert_eq!(newest_guard(&list, "amd64").unwrap(), ("c".repeat(64), "wireguard-amd64-1.10.0.msi".to_string()));
        assert_eq!(newest_guard("<html>", "amd64"), None);
        let long: Vec<u8> = (0..1000).map(|i| (i % 251) as u8).collect(); assert_eq!((blake2b(b"").as_str(), blake2b(&long[..128]).as_str(), blake2b(&long).as_str()), ("0e5751c026e543b2e8ab2eb06099daa1d1e5df47778f7787faab45cdf12fe3a8", "c3582f71ebb2be66fa5dd750f80baae97554f3b015663c8be377cfcb2488c1d1", "b372d0608f720c8c3dd41e9c8eecb10143b41abe520b616607e754bf79c08331"));
        let j = |url: &str| format!(r#"{{"tag_name":"v2.12.0","assets":[{{"name":"ProxiFyre-v2.12.0-x64.zip.sha256"}},{{"name":"ProxiFyre-v2.12.0-x64.zip","browser_download_url":"{url}","digest":"sha256:{s}"}}]}}"#);
        assert_eq!(asset(&j("https://good/x"), "https://good/", "-x64.zip").unwrap().version, "2.12.0");
        assert!(asset(&j("https://bad/x"), "https://good/", "-x64.zip").is_err() && asset(&j("https://good/x"), "https://good/", "-ARM64.zip").is_err());
        let html = format!("<a href=\"/wiresock/p/releases/tag/v2.1\">..<a href=\"/wiresock/p/releases/download/v2.1/p-x86.zip\"> no sum <a href=\"/wiresock/p/releases/download/v2.1/p-x64.zip\"> <b>sha256:{s}</b>");
        let t = tag_of(&html, "wiresock", "p").unwrap();
        assert_eq!(asset_of(&html, "wiresock", "p", &t, "-x64.zip").unwrap(), Asset { name: "p-x64.zip".into(), url: "https://github.com/wiresock/p/releases/download/v2.1/p-x64.zip".into(), sum: s.clone(), version: "2.1".into() });
        assert_eq!(asset_of(&html, "wiresock", "p", &t, "-x86.zip"), None); // never the sum of another file
    }
    /// Asks the real makers, and takes the real Tor. Only by hand: `cargo test -- --ignored makers`.
    #[test]
    #[ignore]
    fn asks_the_real_makers() {
        let dir = std::env::temp_dir().join(format!("parts{}", std::process::id()));
        keep_in(dir.clone());
        take(Id::Tor).unwrap();
        let t = std::time::Instant::now();
        while list()[0].work.is_some() { assert!(t.elapsed().as_secs() < 120); std::thread::sleep(std::time::Duration::from_millis(200)); }
        let l = &list()[0];
        assert!(l.here && l.ours && l.error.is_empty(), "{}", l.error);
        let v = std::process::Command::new(found(Id::Tor).unwrap()).arg("--version").output().unwrap();
        println!("{} in {:?}: {}", l.version, t.elapsed(), String::from_utf8_lossy(&v.stdout).lines().next().unwrap_or(""));
        // The installer of OpenVPN is fetched and checked, never opened here.
        let (url, name) = newest_ovpn(&page("https://swupdate.openvpn.org/community/releases/").or_else(|_| page("https://openvpn.net/community/")).unwrap(), "amd64").unwrap();
        let (file, _held) = load(&url, &dir.join(name), None).unwrap();
        println!("{url} signed by {:?}", fetch::signer(&file));
        assert!(fetch::signer(&file).unwrap().contains("OpenVPN"));
        println!("WireGuard {:?}", newest_guard(&page(&format!("{GUARD}latest.sig")).unwrap(), "amd64").unwrap());
        for (repo, end) in [("ndisapi", ".x64.msi"), ("proxifyre", "-x64.zip")] { println!("{:?}", release("wiresock", repo, end).unwrap()); }
        assert!(load("https://dist.torproject.org/robots.txt", &dir.join("x"), Some(&"0".repeat(64))).is_err());
        drop(_held);
        remove(Id::Tor).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Installs all of them without a window, starts a WireGuard tunnel for some apps and one for everything, and takes both away again.
    /// Only for a computer that is thrown away afterwards: it needs administrator rights and changes Windows.
    #[cfg(windows)]
    #[test]
    #[ignore = "changes Windows, only in CI"]
    fn installs_for_real() {
        if std::env::var_os("GITHUB_ACTIONS").is_none() { return; }
        let wait = |w: Fit, here: bool| { let t = std::time::Instant::now(); loop { let f = fitting(); if !f.busy { assert_eq!((w.here(), f.error.as_str()), (here, ""), "{w:?}"); return; } assert!(t.elapsed().as_secs() < 240, "{w:?} {f:?}"); std::thread::sleep(std::time::Duration::from_millis(300)); } };
        for w in [Fit::Wire, Fit::Ovpn, Fit::Runtime, Fit::Driver] { let t = std::time::Instant::now(); let was = w.here(); fit(w).unwrap(); wait(w, true); println!("{w:?} was here {was}, took {:?}, {}", t.elapsed(), found(w.id()).map(|p| proof(part(w.id()), &p)).unwrap_or_default()); }
        // The keys of the example in the handbook of WireGuard, and a server that nobody has.
        let c = vpn::clean("[Interface]\nPrivateKey = yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=\nAddress = 10.192.122.3/32\n[Peer]\nPublicKey = xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=\nAllowedIPs = 0.0.0.0/0\nEndpoint = 192.0.2.1:51820\n").unwrap().0;
        let card = || crate::win::lan::cards().into_iter().find(|c| c.0 == vpn::CARD).and_then(|c| c.2).map(|i| i.to_string());
        let mut t = vpn::Tunnel::start(&c, false).unwrap(); assert_eq!((card().as_deref(), t.answered(), t.ended()), (Some("10.192.122.3"), 0, None));
        // Everything else goes on as before beside it, and nothing comes through it.
        use crate::relay::{reaches, Kind, Places, Route}; let way = Route { id: "x".into(), kind: Kind::Wire, host: t.ip.clone(), port: 0, user: String::new(), password: String::new(), only: true, apps: Default::default(), places: Places::read("").unwrap() };
        let first = reaches(None); std::thread::sleep(std::time::Duration::from_secs(3)); println!("Beside the tunnel: {first:?}\n{}", String::from_utf8_lossy(&std::process::Command::new("route").args(["print", "-4"]).output().unwrap().stdout));
        assert_eq!(reaches(None), Ok(())); assert!(reaches(Some(&way)).is_err()); drop(t); assert_eq!(card(), None);
        // For everything: then nothing may get around a server that does not answer, and afterwards the internet is back.
        let t = vpn::Tunnel::start(&c, true).unwrap(); assert!(reaches(None).is_err()); drop(t); assert_eq!(card(), None); std::thread::sleep(std::time::Duration::from_secs(3)); assert_eq!(reaches(None), Ok(()));
        for w in [Fit::Wire, Fit::Ovpn, Fit::Driver] { unfit(w).unwrap(); wait(w, false); }
    }
}
