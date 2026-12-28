// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! How fast a drive is. A file is written and read past the memory of the system, in large pieces and in small ones.
//! The system deletes the file as soon as it is closed, so it is gone even when this program ends in the middle of it.
use crate::*;
#[cfg(windows)]
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
#[cfg(unix)]
use std::os::unix::fs::{FileExt, MetadataExt};
use std::{fs::File, path::{Path, PathBuf}, sync::atomic::{AtomicU32, AtomicU64}, time::Instant};
#[cfg(windows)]
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{IO::*, Memory::*}};
use whoisthere_core::{now, Res};

const MB: usize = 1 << 20; const LARGE: usize = MB; const SMALL: usize = 4096; /** Sizes of the file that can be chosen. The second is the usual one. */ const SIZES: [u64; 3] = [256 << 20, 1 << 30, 4 << 30];
/// What is asked: the size of the file, and whether it is full of zeros. Some drives pack those, so they look faster.
#[derive(Clone, Copy)] struct How { size: u64, zeros: bool, /** A part ends here even when there is time left, so a fast SSD is not worn for nothing. */ most: u64 }
impl How { fn of(q: &Value) -> How { let size = SIZES[q["size"].as_u64().unwrap_or(1).min(2) as usize]; How { size, zeros: q["zeros"] == true, most: (size * 4).min(8 << 30) } } }
/// Name, seconds, size of a piece, how many at once, and whether it writes.
const PARTS: [(&str, f64, usize, usize, bool); 4] = [("write", 5.0, LARGE, 8, true), ("read", 4.0, LARGE, 8, false), ("small_read", 3.0, SMALL, 1, false), ("small_write", 3.0, SMALL, 1, true)];
#[derive(Default)]
struct State { on: bool, drive: String, phase: &'static str, part: f64, now: f64, error: String, results: serde_json::Map<String, Value>, going: serde_json::Map<String, Value>, read: bool }
static STATE: Mutex<Option<State>> = Mutex::new(None);
static TURN: AtomicU32 = AtomicU32::new(0);
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T { let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner()); let s = g.get_or_insert_default(); if !s.read { s.read = true; s.results = setting("diskSpeeds").as_object().cloned().unwrap_or_default(); } f(s) }

/// {"start": "C:"}, "stop" or null for the state.
pub fn answer(q: &Value) -> Result<Value, String> {
    if let Some(d) = q["start"].as_str() {
        if if cfg!(windows) { d.len() != 2 || !d.as_bytes()[0].is_ascii_alphabetic() || !d.ends_with(':') } else { !Path::new(d).is_absolute() || !Path::new(d).is_dir() } { return Err("There is no such drive.".into()); }
        let turn = TURN.fetch_add(1, Relaxed) + 1; let d = d.to_string(); let how = How::of(q); state(|s| { (s.on, s.phase, s.part, s.now) = (true, "write", 0.0, 0.0); s.error.clear(); s.going.clear(); s.drive = d.clone(); });
        std::thread::spawn(move || { let r = run(turn, &d, how); if TURN.load(Relaxed) != turn { return; } state(|s| { (s.on, s.phase, s.now) = (false, "", 0.0); match r { Ok(()) => { let mut v = std::mem::take(&mut s.going); v.insert("ts".into(), json!(now())); v.insert("size".into(), json!(how.size)); v.insert("zeros".into(), json!(how.zeros)); s.results.insert(d, Value::Object(v)); keep("diskSpeeds", &Value::Object(s.results.clone())); } Err(e) => s.error = e.to_string() } }); });
    }
    if q == "stop" { TURN.fetch_add(1, Relaxed); state(|s| (s.on, s.phase, s.now) = (false, "", 0.0)); }
    Ok(state(|s| json!({ "on": s.on, "drive": s.drive, "phase": s.phase, "part": s.part, "now": s.now, "error": s.error, "going": s.going, "results": s.results })))
}
/// The top of the drive, or another folder on it where this person may write.
#[cfg(unix)]
fn places(d: &str) -> Vec<PathBuf> { let on = |p: &Path| p.metadata().ok().map(|m| m.dev()); let here = on(Path::new(d)); let mut l = vec![PathBuf::from(d)]; l.extend([std::env::temp_dir(), "/var/tmp".into(), backend::data_dir(), whoisthere_core::win::folder(whoisthere_core::win::Place::Home).unwrap_or_default()].into_iter().filter(|p| here.is_some() && on(p) == here)); l }
#[cfg(unix)]
fn open(p: &Path, new: bool, _write: bool) -> std::io::Result<File> {
    let mut o = std::fs::OpenOptions::new(); o.read(true).write(true).create_new(new); #[cfg(target_os = "linux")] std::os::unix::fs::OpenOptionsExt::custom_flags(&mut o, libc::O_DIRECT | libc::O_DSYNC); let f = o.open(p)?;
    #[cfg(target_os = "macos")] unsafe { if libc::fcntl(std::os::fd::AsRawFd::as_raw_fd(&f), libc::F_NOCACHE, 1) < 0 { return Err(std::io::Error::last_os_error()); } }
    // Without its name it is gone as soon as it is closed, however this program ends.
    if new { std::fs::remove_file(p)?; } Ok(f)
}
#[cfg(unix)]
fn free_on(d: &str) -> Option<u64> { let c = std::ffi::CString::new(d).ok()?; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64) }
#[cfg(windows)]
fn free_on(d: &str) -> Option<u64> { let mut free = 0u64; (unsafe { GetDiskFreeSpaceExW(whoisthere_core::win::wide(&format!("{d}\\")).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free) }
/// The top of the drive, or where a person without rights may write on it.
#[cfg(windows)]
fn places(d: &str) -> Vec<PathBuf> { let on = |p: &Path| p.to_string_lossy().to_uppercase().starts_with(&d.to_uppercase()); let mut l = vec![PathBuf::from(format!("{d}\\"))]; l.extend([std::env::temp_dir(), backend::data_dir(), whoisthere_core::win::folder(whoisthere_core::win::Place::Home).unwrap_or_default()].into_iter().filter(|p| on(p))); l }
#[cfg(windows)]
fn open(p: &Path, new: bool, write: bool) -> std::io::Result<File> {
    let mut o = std::fs::OpenOptions::new(); o.read(true).write(true).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).custom_flags(FILE_FLAG_NO_BUFFERING | if write { FILE_FLAG_WRITE_THROUGH } else { 0 } | if new { FILE_FLAG_DELETE_ON_CLOSE } else { 0 }); if new { o.create_new(true); } o.open(p)
}
fn run(turn: u32, d: &str, how: How) -> Res<()> {
    let free = free_on(d).ok_or("This drive does not answer.")?;
    if free < how.size * 2 { return Err(format!("The test needs {} GB of free space on this drive.", how.size as f64 / (1u64 << 29) as f64).into()); }
    let name = format!("PcPiper-speed-test-{:08x}.tmp", u32::from_le_bytes(whoisthere_core::win::fetch::random::<4>().unwrap_or_default()));
    let mut why = String::new(); let Some((path, own)) = places(d).into_iter().find_map(|p| { let p = p.join(&name); match open(&p, true, true) { Ok(f) => Some((p, f)), Err(e) => { why = e.to_string(); None } } }) else { return Err(format!("Nothing can be written on this drive: {why}").into()) };
    let mut filled = 0; for (phase, secs, piece, many, write) in PARTS { let v = part(turn, &path, &own, phase, secs, piece, many, write, &mut filled, how)?; state(|s| if TURN.load(Relaxed) == turn { s.going.insert(phase.into(), json!(v)); }); } Ok(())
}
/// Memory that begins at a whole page, as reading past Windows wants it.
struct Page(*mut u8, usize);
#[cfg(unix)]
fn space(n: usize) -> *mut u8 { let p = unsafe { libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) }; if p == libc::MAP_FAILED { std::ptr::null_mut() } else { p.cast() } }
#[cfg(windows)]
fn space(n: usize) -> *mut u8 { unsafe { VirtualAlloc(std::ptr::null(), n, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE).cast() } }
impl Page { fn new(n: usize, zeros: bool) -> Page { unsafe { let p = space(n); let mut x = 0x9e37_79b9_7f4a_7c15u64; if !p.is_null() && !zeros { for i in 0..n / 8 { x ^= x << 13; x ^= x >> 7; x ^= x << 17; p.cast::<u64>().add(i).write(x); } } Page(p, n) } } }
impl Drop for Page { fn drop(&mut self) { if !self.0.is_null() { #[cfg(windows)] unsafe { VirtualFree(self.0.cast(), 0, MEM_RELEASE); } #[cfg(unix)] unsafe { libc::munmap(self.0.cast(), self.1); } } } }
/// The same file for one more thread. Windows wants to know at each opening whether it is for writing.
#[cfg(windows)]
fn again(_own: &File, path: &Path, write: bool) -> std::io::Result<File> { open(path, false, write) }
#[cfg(unix)]
fn again(own: &File, _path: &Path, _write: bool) -> std::io::Result<File> { own.try_clone() }
/// One piece, from or to its place in the file.
#[cfg(windows)]
fn move_one(f: &File, b: &Page, at: u64, write: bool) -> std::io::Result<usize> {
    let mut o: OVERLAPPED = unsafe { std::mem::zeroed() }; o.Anonymous.Anonymous.Offset = at as u32; o.Anonymous.Anonymous.OffsetHigh = (at >> 32) as u32; let mut n = 0u32; let h = f.as_raw_handle() as HANDLE;
    let ok = unsafe { if write { WriteFile(h, b.0, b.1 as u32, &mut n, &mut o) } else { ReadFile(h, b.0, b.1 as u32, &mut n, &mut o) } }; if ok == 0 { Err(std::io::Error::last_os_error()) } else { Ok(n as usize) }
}
#[cfg(unix)]
fn move_one(f: &File, b: &Page, at: u64, write: bool) -> std::io::Result<usize> { unsafe { if write { f.write_at(std::slice::from_raw_parts(b.0, b.1), at) } else { f.read_at(std::slice::from_raw_parts_mut(b.0, b.1), at) } } }
#[allow(clippy::too_many_arguments)]
fn part(turn: u32, path: &Path, own: &File, phase: &'static str, secs: f64, piece: usize, many: usize, write: bool, filled: &mut u64, how: How) -> Res<f64> {
    let (bytes, next, from, end, why) = (AtomicU64::new(0), AtomicU64::new(0), Instant::now(), AtomicU64::new(*filled), Mutex::new(String::new())); let first = phase == "write"; state(|s| if TURN.load(Relaxed) == turn { (s.phase, s.part, s.now) = (phase, 0.0, 0.0); });
    let last = AtomicU64::new(0); let on = || TURN.load(Relaxed) == turn && from.elapsed().as_secs_f64() < secs && !(write && bytes.load(Relaxed) >= how.most); let room = if first { how.size } else { *filled } / piece as u64; if room == 0 { return Err("The drive took nothing.".into()); }
    std::thread::scope(|s| {
        for t in 0..many { let (bytes, next, end, why, on, last) = (&bytes, &next, &end, &why, &on, &last); s.spawn(move || {
            let r = (|| -> std::io::Result<()> {
                let f = again(own, path, write)?; let b = Page::new(piece, how.zeros); if b.0.is_null() { return Err(std::io::Error::last_os_error()); } let mut x = 0x2545_f491_4f6c_dd1du64.wrapping_mul(t as u64 * 2 + 1);
                while on() {
                    let i = if piece == LARGE { next.fetch_add(1, Relaxed) % room } else { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % room }; let at = i * piece as u64; let n = move_one(&f, &b, at, write)?;
                    bytes.fetch_add(n as u64, Relaxed); last.fetch_max(from.elapsed().as_micros() as u64, Relaxed); if first { end.fetch_max(at + n as u64, Relaxed); }
                } Ok(())
            })(); if let Err(e) = r { *why.lock().unwrap() = e.to_string(); }
        }); }
        while on() { std::thread::sleep(Duration::from_millis(100)); let t = from.elapsed().as_secs_f64(); state(|s| if TURN.load(Relaxed) == turn { s.part = (t / secs).min(1.0); s.now = bytes.load(Relaxed) as f64 / t.max(0.05); }); if !why.lock().unwrap().is_empty() { break; } }
    });
    // Pieces were written side by side, so the last few may have holes before them.
    if first { *filled = end.load(Relaxed).saturating_sub((many * piece) as u64).max(bytes.load(Relaxed).min(piece as u64)); }
    let w = why.into_inner().unwrap(); if !w.is_empty() { return Err(w.into()); } if TURN.load(Relaxed) != turn { return Err("stopped".into()); } Ok(bytes.load(Relaxed) as f64 / (last.load(Relaxed) as f64 / 1e6).max(1e-3))
}

/// Needs 2 GB of room and some seconds.
#[test]
fn measures_a_drive_and_leaves_nothing() {
    state(|s| s.read = true); assert!(answer(&json!({ "start": "nowhere" })).is_err()); let t = std::env::temp_dir(); let d = if cfg!(windows) { t.to_string_lossy()[..2].to_string() } else { std::env::current_dir().unwrap().to_string_lossy().into_owned() };
    let left = || places(&d).iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("PcPiper-speed-test-")).count();
    // A virus scanner may hold the file for a moment longer; then Windows deletes it when that lets go.
    let gone = || { let t = Instant::now(); while left() > 0 { assert!(t.elapsed().as_secs() < 8, "the file stayed"); std::thread::sleep(Duration::from_millis(50)); } println!("gone after {:?}", t.elapsed()); };
    answer(&json!({ "start": d })).unwrap(); std::thread::sleep(Duration::from_millis(900)); assert_eq!(left(), cfg!(windows) as usize); let v = loop { let v = answer(&Value::Null).unwrap(); if v["on"] == false { break v; } std::thread::sleep(Duration::from_millis(100)); };
    assert_eq!(v["error"], "", "{v}"); let r = &v["results"][&d]; for k in ["read", "write", "small_read", "small_write"] { assert!(r[k].as_f64().unwrap() > 1000.0, "{v}"); } println!("{r}"); gone();
    answer(&json!({ "start": d, "size": 0, "zeros": true })).unwrap(); std::thread::sleep(Duration::from_millis(500)); answer(&json!("stop")).unwrap(); gone();
}
