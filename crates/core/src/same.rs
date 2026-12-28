// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Files that are there more than once. Only files with exactly the same bytes count, never the same name alone.
use crate::disk::{Large, Scan};
use serde::Serialize;
use std::{collections::HashMap, fs::File, io::{Read, Seek, SeekFrom}, path::PathBuf, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, Arc, Mutex, MutexGuard}};
use crate::win::crypt::Sum;
#[cfg(windows)]
use windows_sys::Win32::{Foundation::HANDLE, Storage::FileSystem::*};

/// One file, and where it is as well.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Group { pub size: u64, pub name: String, pub kind: u8, /** Number of the folder, its path, the name of the file. */ pub at: Vec<(u32, String, String)> }
#[derive(Serialize, Debug, Default, Clone)]
pub struct Found { pub root: String, pub done: bool, /** Bytes compared so far, and in all. */ pub read: u64, pub of: u64, /** Bytes that the copies take. */ pub extra: u64, pub groups: Vec<Group> }
/// Dropping it ends the work.
pub struct Same { found: Arc<Mutex<Found>>, stop: Arc<AtomicBool> }
impl Drop for Same { fn drop(&mut self) { self.stop.store(true, Relaxed); } }
fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }


const PART: usize = 1 << 16;
/// How long it is, and which file on which drive.
#[cfg(windows)]
fn who(f: &File) -> Option<(u64, (u64, u64))> {
    use std::os::windows::io::AsRawHandle; let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() }; if unsafe { GetFileInformationByHandle(f.as_raw_handle() as HANDLE, &mut i) } == 0 { return None; }
    Some(((i.nFileSizeHigh as u64) << 32 | i.nFileSizeLow as u64, (i.dwVolumeSerialNumber as u64, (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64)))
}
#[cfg(unix)]
fn who(f: &File) -> Option<(u64, (u64, u64))> { use std::os::unix::fs::MetadataExt; let m = f.metadata().ok()?; Some((m.len(), (m.dev(), m.ino()))) }
/// Real length, the file itself (a second name for the same file takes no room), and a sum of its beginning and its end.
fn taste(p: &PathBuf) -> Option<(u64, (u64, u64), [u8; 32])> {
    let mut f = File::open(p).ok()?; let (long, own) = who(&f)?; let s = Sum::new()?; let mut b = vec![0u8; PART.min(long as usize)]; f.read_exact(&mut b).ok()?; if !s.add(&b) { return None; }
    if long > PART as u64 { f.seek(SeekFrom::End(-(b.len() as i64))).ok()?; f.read_exact(&mut b).ok()?; if !s.add(&b) { return None; } }
    Some((long, own, s.end()?))
}
fn whole(p: &PathBuf, stop: &AtomicBool, read: &mut dyn FnMut(u64)) -> Option<[u8; 32]> {
    let mut f = File::open(p).ok()?; let s = Sum::new()?; let mut b = vec![0u8; 1 << 20]; loop { if stop.load(Relaxed) { return None; } let n = f.read(&mut b).ok()?; if n == 0 { return s.end(); } if !s.add(&b[..n]) { return None; } read(n as u64); }
}
/// Files kept only in the cloud would be fetched by reading them.
#[cfg(windows)]
fn here(p: &std::path::Path) -> bool { use std::os::windows::fs::MetadataExt; p.symlink_metadata().is_ok_and(|m| m.file_attributes() & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN) == 0) }
#[cfg(unix)]
fn here(p: &std::path::Path) -> bool { p.symlink_metadata().is_ok_and(|m| m.is_file()) }

impl Same {
    /// Compares the files of 1 MB and more that the scan knows. The folders of Windows are left out: it needs its copies.
    pub fn start(scan: &Scan) -> Same {
        let me = Same { found: Arc::new(Mutex::new(Found { root: scan.progress().root, ..Default::default() })), stop: Default::default() }; let mut by: HashMap<u64, Vec<Large>> = HashMap::new(); for l in scan.large(&["windows", "$recycle.bin", "system volume information", "$windows.~bt", "windows.old"]) { by.entry(l.size).or_default().push(l); }
        let mut todo: Vec<Vec<Large>> = by.into_values().filter(|l| l.len() > 1).collect(); todo.sort_by_key(|l| l[0].size * l.len() as u64); open(&me.found).of = todo.iter().map(|l| l[0].size * l.len() as u64).sum();
        // Two at once: more would only make a hard disk jump.
        let (todo, left) = (Arc::new(Mutex::new(todo)), Arc::new(AtomicUsize::new(2)));
        for _ in 0..2 { let (todo, left, found, stop) = (todo.clone(), left.clone(), me.found.clone(), me.stop.clone()); std::thread::spawn(move || {
            #[cfg(windows)]
            unsafe { use windows_sys::Win32::System::Threading::*; SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN); }
            while !stop.load(Relaxed) { let Some(l) = open(&todo).pop() else { break }; compare(l, &found, &stop); }
            if left.fetch_sub(1, Relaxed) == 1 { let mut f = open(&found); f.done = true; f.read = f.of; }
        }); }
        me
    }
    pub fn found(&self, many: usize) -> Found { let f = open(&self.found); Found { groups: f.groups.iter().take(many).cloned().collect(), root: f.root.clone(), ..*f } }
}
#[cfg(windows)]
fn full(dir: &str, name: &str) -> PathBuf { PathBuf::from(format!(r"\\?\{dir}\{name}")) }
#[cfg(unix)]
fn full(dir: &str, name: &str) -> PathBuf { PathBuf::from(format!("{dir}/{name}")) }
fn compare(l: Vec<Large>, found: &Mutex<Found>, stop: &AtomicBool) {
    let all = l[0].size * l.len() as u64; let mut told = 0; let mut like: HashMap<(u64, [u8; 32]), Vec<(Large, PathBuf)>> = HashMap::new(); let mut seen = std::collections::HashSet::new();
    for x in l { if stop.load(Relaxed) { return; } let p = full(&x.path, &x.name); if !here(&p) { continue; } if let Some((long, own, sum)) = taste(&p) { if seen.insert(own) { like.entry((long, sum)).or_default().push((x, p)); } } }
    for ((long, _), l) in like { if l.len() < 2 { continue; } let mut by: HashMap<[u8; 32], Vec<Large>> = HashMap::new();
        for (x, p) in l { if let Some(s) = whole(&p, stop, &mut |n| { told += n; open(found).read += n; }) { by.entry(s).or_default().push(x); } } if stop.load(Relaxed) { return; }
        for mut l in by.into_values().filter(|l| l.len() > 1) { l.sort_by(|a, b| (a.path.len(), &a.path, &a.name).cmp(&(b.path.len(), &b.path, &b.name))); let g = Group { size: long, name: l[0].name.clone(), kind: l[0].kind, at: l.into_iter().map(|x| (x.folder, x.path, x.name)).collect() }; let extra = |g: &Group| g.size * (g.at.len() as u64 - 1); let mut f = open(found); f.extra += extra(&g); let at = f.groups.partition_point(|o| extra(o) >= extra(&g)); f.groups.insert(at, g); }
    }
    // What needed no reading is done as well.
    open(found).read += all.saturating_sub(told);
}

#[test]
fn finds_files_that_are_there_twice() {
    let dir = std::env::temp_dir().join(format!("whoisthere-same-{}", std::process::id())); std::fs::create_dir_all(dir.join("b")).unwrap(); let mut a = vec![7u8; 3 << 20]; a[5] = 1; std::fs::write(dir.join("a.bin"), &a).unwrap(); std::fs::write(dir.join("b").join("other name.bin"), &a).unwrap();
    // The same size, beginning and end, but one byte in the middle is another one. And a second name for the first file.
    a[1 << 20] = 9; std::fs::write(dir.join("c.bin"), &a).unwrap(); std::fs::hard_link(dir.join("a.bin"), dir.join("link.bin")).unwrap(); std::fs::write(dir.join("d.bin"), vec![7u8; 2 << 20]).unwrap();
    let s = Scan::start(&dir.to_string_lossy(), None); while !s.progress().done { std::thread::sleep(std::time::Duration::from_millis(10)); }
    let same = Same::start(&s); let f = (0..500).find_map(|_| { std::thread::sleep(std::time::Duration::from_millis(20)); let f = same.found(100); f.done.then_some(f) }).expect("it ends");
    assert_eq!((f.groups.len(), f.extra, f.read), (1, 3 << 20, f.of), "{f:?}"); assert_eq!(f.groups[0].at.len(), 2); assert!(f.groups[0].at.iter().any(|a| a.2 == "other name.bin") && !f.groups[0].at.iter().any(|a| a.2 == "c.bin")); std::fs::remove_dir_all(dir).unwrap();
}
