// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The same questions as in `win`, asked of Linux and macOS. What a system does not tell stays empty.
pub mod apps;
#[cfg(target_os = "macos")]
mod cf;
pub(crate) mod crypt;
pub(crate) mod ids;
pub mod fetch;
pub mod lan;
pub mod line;
pub mod net;
pub mod pages;
#[cfg_attr(target_os = "linux", path = "perf_linux.rs")]
#[cfg_attr(target_os = "macos", path = "perf_mac.rs")]
pub mod perf;
#[cfg_attr(target_os = "linux", path = "process_linux.rs")]
#[cfg_attr(target_os = "macos", path = "process_mac.rs")]
pub mod process;
pub mod proxy;
#[path = "../win/quic.rs"]
mod quic;
pub mod sensors;
pub mod sign;
#[path = "../win/sniff.rs"]
pub mod sniff;
#[cfg(target_os = "linux")]
mod sockets_linux;
#[cfg(target_os = "macos")]
mod sockets_mac;
pub mod trace;
pub mod wall;
pub mod wifi;

use std::{os::unix::fs::{DirBuilderExt, OpenOptionsExt}, path::{Path, PathBuf}, process::Command};

pub enum Place { Desktop, Local, Programs, Programs86, Home, Data }
pub fn program_files() -> Option<PathBuf> { folder(Place::Programs) }
fn home() -> Option<PathBuf> { std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute()) }
/// A folder that the person set by a variable of the system, or where it is by default.
fn set(name: &str, or: &str) -> Option<PathBuf> { std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(home()?.join(or))) }
pub fn folder(place: Place) -> Option<PathBuf> {
    let mac = cfg!(target_os = "macos");
    match place {
        Place::Desktop => Some(home()?.join("Desktop")),
        Place::Local => if mac { Some(home()?.join("Library/Application Support")) } else { set("XDG_DATA_HOME", ".local/share") },
        Place::Programs => Some(if mac { "/Applications" } else { "/usr" }.into()),
        Place::Programs86 => None,
        Place::Home => home(),
        Place::Data => if mac { Some(home()?.join("Library/Caches")) } else { set("XDG_CACHE_HOME", ".cache") },
    }
}
/// Windows shows a black window for a moment unless it is told not to. Here there is nothing to hide.
pub trait CommandExt { fn creation_flags(&mut self, _: u32) -> &mut Self { self } }
impl CommandExt for Command {}

#[cfg(target_os = "macos")]
/// What a small program of the system answers. Empty: it is not there, or it did not want to.
pub(crate) fn told(program: &str, words: &[&str]) -> String {
    Command::new(program).args(words).env("LC_ALL", "C").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}
/// The first whole number of a small file of the system.
#[cfg(target_os = "linux")]
pub(crate) fn number(path: impl AsRef<Path>) -> Option<f64> { std::fs::read_to_string(path).ok()?.split_whitespace().next()?.parse().ok() }
#[cfg(target_os = "linux")]
pub(crate) fn line(path: impl AsRef<Path>) -> String { std::fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default() }

/// Keys and passwords are locked with a key of their own, in a file that only this person can read.
pub fn locked(data: &[u8], shut: bool) -> Option<Vec<u8>> {
    let dir = folder(Place::Local)?.join("PcPiper"); let key = key(&dir.join("key"), &dir)?;
    if shut { crypt::shut(&key, data) } else { crypt::open(&key, data) }
}
pub fn locked_for_me(data: &[u8], shut: bool) -> Option<Vec<u8>> { locked(data, shut) }
fn key(file: &Path, dir: &Path) -> Option<[u8; 32]> {
    let read = || std::fs::read(file).ok()?.try_into().ok();
    if let Some(k) = read() { return Some(k); }
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).ok()?;
    let k: [u8; 32] = fetch::random()?; let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file) { Ok(f) => f, Err(_) => return read() };
    std::io::Write::write_all(&mut f, &k).ok()?; Some(k)
}

#[test]
fn locks_and_opens() {
    let dir = std::env::temp_dir().join(format!("pcpiper-key-{}", std::process::id())); let k = key(&dir.join("key"), &dir).unwrap(); assert_eq!(key(&dir.join("key"), &dir), Some(k));
    let b = crypt::shut(&k, b"secret").unwrap(); assert!(!b.windows(6).any(|w| w == b"secret")); assert_eq!(crypt::open(&k, &b).unwrap(), b"secret"); assert_eq!(crypt::open(&[1; 32], &b), None);
    use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(dir.join("key")).unwrap().permissions().mode() & 0o777, 0o600); std::fs::remove_dir_all(dir).unwrap();
}
/// Every place where a drive or something like one is put into the tree of folders.
#[cfg(target_os = "linux")]
pub(crate) fn mounts() -> Vec<PathBuf> { std::fs::read_to_string("/proc/self/mounts").unwrap_or_default().lines().filter_map(|l| Some(l.split(' ').nth(1)?.replace("\\040", " ").into())).collect() }
#[cfg(target_os = "macos")]
pub(crate) fn mounts() -> Vec<PathBuf> {
    let mut l: *mut libc::statfs = std::ptr::null_mut(); let n = unsafe { libc::getmntinfo(&mut l, libc::MNT_NOWAIT) }; if n <= 0 || l.is_null() { return vec![]; }
    unsafe { std::slice::from_raw_parts(l, n as usize) }.iter().map(|s| unsafe { std::ffi::CStr::from_ptr(s.f_mntonname.as_ptr()) }.to_string_lossy().into_owned().into()).collect()
}
