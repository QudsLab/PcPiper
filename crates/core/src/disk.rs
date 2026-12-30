// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What fills a drive: every folder with its size. Folders are read by several threads, without administrator
//! rights, so some folders of Windows stay closed. Links are not followed, so nothing is counted twice through them.
#[cfg(windows)]
use crate::win::wide;
use serde::Serialize;
use std::{collections::HashMap, io::Write, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Arc, Condvar, Mutex, MutexGuard}, time::Instant};
use std::path::MAIN_SEPARATOR as SEP;
#[cfg(windows)]
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};

/// Smaller files are only counted, or a drive with millions of them would fill the memory.
const BIG: u64 = 1 << 20;
/// So many things one drawing has at most.
const PIECES: usize = 16_000;

/// What a file is for, by its ending. 0 is everything else.
const KINDS: [&str; 7] = ["",
    " mp4 mkv avi mov webm wmv m4v flv m2ts usm bk2 bik ",
    " jpg jpeg png gif webp heic raw cr2 nef tif tiff bmp psd svg ico exr dds ktx tga hdr xcf kra ",
    " exe dll sys msi msix appx so ocx node pyd lib a o obj rlib rmeta pdb wasm class jar pyc h hpp c cpp cc rs go js mjs ts tsx jsx css py java kt cs d map mui ",
    " zip rar 7z gz xz tar zst bz2 iso img vhd vhdx vmdk vdi qcow2 cab wim esd br tgz apk aab whl crate minizip ",
    " mp3 wav flac ogg m4a aac opus wma bank wem fsb ",
    " db sqlite sqlite3 mdf ldf dat bin json xml csv log txt md pdf doc docx xls xlsx ppt pptx html rsp blend gguf safetensors onnx pt pth pak pck blk pack idx dmp bak sql parquet npy ttf otf etl evtx cache "];
fn kind(ending: &str) -> u8 { if ending.is_empty() { 0 } else { let e = format!(" {ending} "); KINDS.iter().position(|k| k.contains(&e)).unwrap_or(0) as u8 } }

/// Sizes and counts include everything below.
#[derive(Default)]
struct Folder { name: Box<str>, up: u32, size: u64, files: u32, dirs: u32, changed: u32, /** MB of each kind. */ kinds: [f32; 7], kids: Vec<u32>, big: Vec<(Box<str>, u64)> }
#[derive(Default)]
struct Work { folders: Vec<Folder>, todo: Vec<(u32, String)>, busy: usize, left: usize, kinds: HashMap<String, (u64, u64)> }
struct Shared { root: String, keep: Option<PathBuf>, work: Mutex<Work>, more: Condvar, files: AtomicU64, bytes: AtomicU64, closed: AtomicU64, stop: AtomicBool, done: AtomicBool, took: AtomicU64, when: AtomicU64, began: Instant }
/// One look at a drive or folder. Dropping it ends the work.
pub struct Scan(Arc<Shared>);

/// For the drawing: folders in folders, only what is large enough to be seen. `t` is the kind that fills it most.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Piece { /** Folder number. None: a file, or many small things. */ pub i: Option<u32>, pub n: String, pub s: u64, pub f: u32, pub t: u8, /** How many small things this stands for. */ pub m: u32, pub k: Vec<Piece> }
#[derive(Serialize, Debug, Default)]
pub struct Progress { pub root: String, pub done: bool, pub files: u64, pub bytes: u64, pub closed: u64, pub millis: u64, /** When it was finished. */ pub when: u64 }
#[derive(Serialize, Debug, Default)]
pub struct Look { pub path: Vec<(u32, String)>, pub tree: Piece, /** Bytes of each kind. */ pub kinds: [u64; 7], /** Ending, bytes, files, kind. */ pub endings: Vec<(String, u64, u64, u8)>, /** The largest files below: folder, name, folder's path, bytes, kind. */ pub largest: Vec<(u32, String, String, u64, u8)> }
/// A line of the list. Folders have a number, files do not.
#[derive(Serialize, Debug, Default, Clone)]
pub struct Row { pub i: Option<u32>, pub n: String, pub s: u64, pub f: u32, pub d: u32, pub at: u32, pub t: u8 }

/// A file or folder that was looked for. `i` is its own number when it is a folder, `up` the one it lies in.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Hit { pub i: Option<u32>, pub up: u32, pub n: String, /** The folder it lies in. */ pub path: String, pub s: u64, pub t: u8 }
/// Looks for the small files, which the scan only counted. Dropping it ends the work.
pub struct Hunt { found: Arc<Mutex<Hunted>>, stop: Arc<AtomicBool> }
#[derive(Serialize, Debug, Default, Clone)]
pub struct Hunted { pub words: String, pub done: bool, pub folders: u32, pub of: u32, pub all: u64, pub hits: Vec<Hit> }
impl Drop for Hunt { fn drop(&mut self) { self.stop.store(true, Relaxed); } }
impl Hunt { pub fn found(&self) -> Hunted { lock(&self.found).clone() } }
/// A file of the scan, for those who compare them.
pub(crate) struct Large { pub folder: u32, pub path: String, pub name: String, pub size: u64, pub kind: u8 }
/// Every word has to be in the name. `*.mp4` means the end of it.
struct Words(Vec<(String, bool)>);
impl Words {
    fn new(s: &str) -> Words { Words(s.to_lowercase().split_whitespace().map(|w| (w.trim_matches('*').to_string(), w.starts_with('*') && !w.ends_with('*'))).filter(|w| !w.0.is_empty()).collect()) }
    fn fit(&self, name: &str) -> bool { let n = name.to_lowercase(); !self.0.is_empty() && self.0.iter().all(|(w, end)| if *end { n.ends_with(w.as_str()) } else { n.contains(w.as_str()) }) }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn ending(name: &str) -> String { name.rsplit_once('.').map_or("", |x| x.1).chars().take(12).collect::<String>().to_lowercase() }

pub(crate) struct Entry { pub name: String, pub dir: bool, pub size: u64, /** Seconds since 1970: made, changed. */ pub made: u32, pub changed: u32 }
#[cfg(windows)]
fn secs(filetime: i64) -> u32 { (filetime / 10_000_000 - 11_644_473_600).clamp(0, u32::MAX as i64) as u32 }
/// None: Windows does not let us in.
#[cfg(windows)]
pub(crate) fn read(path: &str, buf: &mut [u64]) -> Option<Vec<Entry>> {
    use std::ptr::{null, null_mut};
    unsafe {
        let h = CreateFileW(wide(&format!(r"\\?\{path}")).as_ptr(), FILE_LIST_DIRECTORY, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, null_mut());
        if h == INVALID_HANDLE_VALUE { return None; }
        let mut out = vec![];
        while GetFileInformationByHandleEx(h, FileIdBothDirectoryInfo, buf.as_mut_ptr().cast(), size_of_val(buf) as u32) != 0 {
            let mut at = buf.as_ptr() as *const u8;
            loop {
                let e = &*(at as *const FILE_ID_BOTH_DIR_INFO);
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(std::ptr::addr_of!((*(at as *const FILE_ID_BOTH_DIR_INFO)).FileName) as *const u16, e.FileNameLength as usize / 2));
                let dir = e.FileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0;
                // Links lead somewhere else. Folders of OneDrive look like links but are not: their tag stands in EaSize.
                let link = e.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 && e.EaSize & 0xffff_0fff != 0x9000_001a;
                if name != "." && name != ".." && !(dir && link) { out.push(Entry { name, dir, size: e.AllocationSize.max(0) as u64, made: secs(e.CreationTime), changed: secs(e.LastWriteTime) }); }
                if e.NextEntryOffset == 0 { break; }
                at = at.add(e.NextEntryOffset as usize);
            }
        }
        CloseHandle(h);
        Some(out)
    }
}

/// None: the system does not let us in. What is mounted inside of a folder is another drive, so it is left out.
#[cfg(unix)]
pub(crate) fn read(path: &str, _: &mut [u64]) -> Option<Vec<Entry>> {
    use std::os::unix::fs::MetadataExt; let dir = Path::new(path); let mounted = mounted(); let secs = |s: i64| s.clamp(0, u32::MAX as i64) as u32;
    Some(std::fs::read_dir(dir).ok()?.flatten().filter_map(|e| {
        // Other ways macOS has to say the whole drive once more.
        if cfg!(target_os = "macos") && path == "/" && [".nofollow", ".resolve", ".vol"].iter().any(|n| e.file_name() == *n) { return None; }
        let m = e.metadata().ok()?; let is = m.is_dir(); if is && mounted.contains(&e.path()) { return None; }
        let made = m.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        // What it takes on the drive, not how long it says it is.
        Some(Entry { name: e.file_name().to_string_lossy().into_owned(), dir: is, size: m.blocks() * 512, made: secs(made), changed: secs(m.mtime()) })
    }).collect())
}
#[cfg(unix)]
fn mounted() -> Arc<std::collections::HashSet<PathBuf>> {
    type Kept = Option<(Instant, Arc<std::collections::HashSet<PathBuf>>)>; static KEPT: Mutex<Kept> = Mutex::new(None); let mut g = lock(&KEPT);
    if let Some((t, l)) = &*g { if t.elapsed().as_secs() < 20 { return l.clone(); } } let l = Arc::new(crate::win::mounts().into_iter().collect()); *g = Some((Instant::now(), Arc::clone(&l))); l
}

impl Scan {
    /// `root` is a drive ("C:") or a folder. The result is written to `keep` when it is ready.
    pub fn start(root: &str, keep: Option<PathBuf>) -> Scan {
        let path = root.trim_end_matches(SEP).to_string();
        let work0 = Work { folders: vec![Folder { name: path.as_str().into(), ..Default::default() }], todo: vec![(0, format!("{path}{SEP}"))], left: threads(), ..Default::default() };
        let s = Arc::new(Shared::new(path, keep, work0));
        for _ in 0..threads() { let s = s.clone(); std::thread::spawn(move || work(&s)); }
        Scan(s)
    }
    /// The last result, from its file.
    pub fn open(file: &Path) -> Option<Scan> { load_kept(&std::fs::read(file).ok()?).map(|s| Scan(Arc::new(s))) }
    pub fn progress(&self) -> Progress { let s = &self.0; let done = s.done.load(Relaxed); Progress { root: if s.root.is_empty() { SEP.to_string() } else { s.root.clone() }, done, files: s.files.load(Relaxed), bytes: s.bytes.load(Relaxed), closed: s.closed.load(Relaxed), millis: if done { s.took.load(Relaxed) } else { s.began.elapsed().as_millis() as u64 }, when: s.when.load(Relaxed) } }
    pub fn path(&self, folder: u32) -> Option<String> { let w = lock(&self.0.work); path(&w.folders, folder).map(|p| if p.len() == 2 && cfg!(windows) || p.is_empty() { format!("{p}{SEP}") } else { p }) }
    /// Everything in a folder, also the smallest file: files are read from the drive now, folders have their size from the scan.
    /// Answers how many there are, and `many` of them starting at `from`.
    pub fn list(&self, at: u32, order: &str, turned: bool, from: usize, many: usize) -> Option<(usize, Vec<Row>)> {
        let (dir, mut l) = { let w = lock(&self.0.work); let f = &w.folders; (path(f, at)?, f[at as usize].kids.iter().map(|&i| { let d = &f[i as usize]; Row { i: Some(i), n: d.name.to_string(), s: d.size, f: d.files, d: d.dirs, at: d.changed, t: main_kind(d) } }).collect::<Vec<_>>()) };
        l.extend(read(&format!("{dir}{SEP}"), &mut vec![0u64; 16 * 1024]).unwrap_or_default().into_iter().filter(|e| !e.dir).map(|e| Row { i: None, t: kind(&ending(&e.name)), n: e.name, s: e.size, at: e.changed, ..Default::default() }));
        let name = |r: &Row| r.n.to_lowercase();
        match order {
            "name" => l.sort_by_cached_key(|r| (r.i.is_none(), name(r))),
            "files" => l.sort_by_key(|r| std::cmp::Reverse((r.f, r.s))),
            "dirs" => l.sort_by_key(|r| std::cmp::Reverse((r.d, r.s))),
            "at" => l.sort_by_key(|r| std::cmp::Reverse(r.at)),
            _ => l.sort_by_cached_key(|r| (std::cmp::Reverse(r.s), name(r))),
        }
        if turned { l.reverse(); }
        Some((l.len(), l.into_iter().skip(from).take(many).collect()))
    }
    /// The folder with this path, if the scan has it. Used to find it again after a new scan.
    pub fn find(&self, path: &[String]) -> Option<u32> { let w = lock(&self.0.work); let mut at = 0u32; for n in path { at = *w.folders[at as usize].kids.iter().find(|k| *w.folders[**k as usize].name == **n)?; } Some(at) }
    /// Folders and files of 1 MB and more with these words in their name, the largest first. The first number is how many there are.
    pub fn search(&self, words: &str, many: usize) -> (usize, Vec<Hit>) {
        let k = Words::new(words); let w = lock(&self.0.work); let f = &w.folders; let mut l: Vec<(u32, Option<&str>, u64)> = vec![];
        for (i, d) in f.iter().enumerate() { if i > 0 && k.fit(&d.name) { l.push((i as u32, None, d.size)); } l.extend(d.big.iter().filter(|b| k.fit(&b.0)).map(|b| (i as u32, Some(&*b.0), b.1))); }
        l.sort_by_key(|x| std::cmp::Reverse(x.2));
        (l.len(), l.into_iter().take(many).map(|(i, file, s)| { let d = &f[i as usize]; match file { Some(n) => Hit { i: None, up: i, n: n.into(), path: path(f, i).unwrap_or_default(), s, t: kind(&ending(n)) }, None => Hit { i: Some(i), up: d.up, n: d.name.to_string(), path: path(f, d.up).unwrap_or_default(), s, t: main_kind(d) } } }).collect())
    }
    /// The same for the files below 1 MB. For that every folder is read again.
    pub fn hunt(&self, words: &str) -> Hunt {
        let of = lock(&self.0.work).folders.len() as u32; let h = Hunt { found: Arc::new(Mutex::new(Hunted { words: words.into(), of, ..Default::default() })), stop: Default::default() }; let (next, left) = (Arc::new(std::sync::atomic::AtomicU32::new(0)), Arc::new(std::sync::atomic::AtomicUsize::new(threads())));
        for _ in 0..threads() { let (s, found, stop, next, left, k) = (self.0.clone(), h.found.clone(), h.stop.clone(), next.clone(), left.clone(), Words::new(words)); std::thread::spawn(move || {
            let mut buf = vec![0u64; 16 * 1024]; let mut own = vec![]; let mut n = 0;
            loop {
                let i = next.fetch_add(1, Relaxed); if i >= of || stop.load(Relaxed) { break; } let Some(p) = path(&lock(&s.work).folders, i) else { break }; n += 1;
                own.extend(read(&format!("{p}{SEP}"), &mut buf).unwrap_or_default().into_iter().filter(|e| !e.dir && e.size < BIG && k.fit(&e.name)).map(|e| Hit { i: None, up: i, t: kind(&ending(&e.name)), n: e.name, path: p.clone(), s: e.size }));
                if n == 128 { let mut f = lock(&found); f.folders += n; f.take(&mut own); n = 0; }
            }
            let mut f = lock(&found); f.folders += n; f.take(&mut own); if left.fetch_sub(1, Relaxed) == 1 { f.done = true; }
        }); }
        h
    }
    /// Every file of 1 MB and more. What lies in one of `not`, right below the top, is left out.
    pub(crate) fn large(&self, not: &[&str]) -> Vec<Large> {
        let w = lock(&self.0.work); let f = &w.folders; let mut out = vec![]; let mut todo = vec![0u32];
        while let Some(i) = todo.pop() { let d = &f[i as usize]; todo.extend(d.kids.iter().filter(|k| i != 0 || !not.contains(&f[**k as usize].name.to_lowercase().as_str()))); if d.big.is_empty() { continue; } let p = path(f, i).unwrap_or_default(); out.extend(d.big.iter().map(|b| Large { folder: i, path: p.clone(), name: b.0.to_string(), size: b.1, kind: kind(&ending(&b.0)) })); } out
    }
    /// Everything below a folder as a table: folders with their sums, and files of 1 MB and more.
    pub fn table(&self, at: u32, o: &mut dyn Write) -> std::io::Result<u64> {
        let quoted = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        // The mark at the beginning tells Excel that names may have any letter.
        o.write_all("\u{feff}Path,What,Bytes,Files,Folders,Changed\r\n".as_bytes())?;
        self.lines(at, &mut |p, size, d| { match d { Some((files, dirs, day)) => writeln!(o, "{},Folder,{size},{files},{dirs},{day}\r", quoted(p))?, None => writeln!(o, "{},File,{size},,,\r", quoted(p))? } Ok(true) })
    }
    /// The same for Excel, which has room for a million lines.
    pub fn sheet(&self, at: u32, o: &mut dyn Write) -> std::io::Result<u64> {
        use crate::sheet::{Cell::*, Sheet}; let mut s = Sheet::new(&[90, 9, 16, 10, 10, 12], &["Path", "What", "Bytes", "Files", "Folders", "Changed"])?;
        let n = self.lines(at, &mut |p, size, d| match d { Some((files, dirs, day)) => s.row(&[Text(p), Text("Folder"), Number(size), Number(files), Number(dirs), Text(&day)]), None => s.row(&[Text(p), Text("File"), Number(size)]) })?; s.end(o)?; Ok(n)
    }
    /// Path and size of each. A folder also has its files, folders and the day it was changed. False ends it.
    #[allow(clippy::type_complexity)]
    fn lines(&self, at: u32, each: &mut dyn FnMut(&str, u64, Option<(u64, u64, String)>) -> std::io::Result<bool>) -> std::io::Result<u64> {
        let w = lock(&self.0.work); let f = &w.folders; let Some(top) = path(f, at) else { return Err(std::io::Error::other("This folder is not known.")) };
        let (mut n, mut todo) = (0, vec![(at, top)]);
        while let Some((i, p)) = todo.pop() { let d = &f[i as usize]; if !each(&p, d.size as u64, Some((d.files as u64, d.dirs as u64, day(d.changed))))? { return Ok(n); } n += 1; for b in &d.big { if !each(&format!("{p}{SEP}{}", b.0), b.1 as u64, None)? { return Ok(n); } n += 1; } let mut k = d.kids.clone(); k.sort_by_key(|k| f[*k as usize].size); todo.extend(k.into_iter().map(|k| (k, format!("{p}{SEP}{}", f[k as usize].name)))); }
        Ok(n)
    }
    /// Also while it is still reading: then it is what was found so far.
    pub fn look(&self, at: u32) -> Option<Look> {
        let w = lock(&self.0.work);
        let f = &w.folders;
        let here = f.get(at as usize)?;
        let mut up = vec![(at, here.name.to_string())];
        while up.last()?.0 != 0 { let i = f[up.last()?.0 as usize].up; up.push((i, f[i as usize].name.to_string())); }
        up.reverse();
        let (mut largest, mut todo) = (vec![], vec![at]);
        while let Some(i) = todo.pop() { let d = &f[i as usize]; todo.extend(&d.kids); largest.extend(d.big.iter().map(|b| (i, &b.0, b.1))); if largest.len() > 50_000 { largest.sort_by_key(|x| std::cmp::Reverse(x.2)); largest.truncate(200); } }
        largest.sort_by_key(|x| std::cmp::Reverse(x.2));
        largest.truncate(200);
        let mut endings: Vec<_> = if at == 0 { w.kinds.iter().map(|(k, v)| (k.clone(), v.0, v.1, kind(k))).collect() } else { vec![] };
        endings.sort_by_key(|k| std::cmp::Reverse(k.1));
        endings.truncate(200);
        // As many as there is room for on a screen: each has at least about one point of it.
        let mut sizes = vec![]; let mut todo = vec![at]; let fair = (here.size / 1_500_000).max(1); while let Some(i) = todo.pop() { let d = &f[i as usize]; if d.size < fair { continue; } sizes.push(d.size); todo.extend(&d.kids); sizes.extend(d.big.iter().map(|b| b.1).filter(|s| *s >= fair)); }
        let least = if sizes.len() > PIECES { *sizes.select_nth_unstable_by_key(PIECES, |s| std::cmp::Reverse(*s)).1 + 1 } else { fair }; let mut tree = piece(f, at, least, 14); let dir = path(f, at);
        let answer = Look { path: up, tree: Piece::default(), kinds: here.kinds.map(|k| (k as f64 * MB) as u64), endings, largest: largest.into_iter().map(|(i, n, s)| (i, n.to_string(), path(f, i).unwrap_or_default(), s, kind(&ending(n)))).collect() }; drop(w); if let Some(d) = dir { small_ones(&mut tree, &d); } Some(Look { tree, ..answer })
    }
}
/// More than this nobody reads.
const HITS: usize = 500;
impl Hunted { fn take(&mut self, l: &mut Vec<Hit>) { self.all += l.len() as u64; self.hits.append(l); self.hits.sort_by_key(|h| std::cmp::Reverse(h.s)); self.hits.truncate(HITS); } }
/// Seconds since 1970 as 2026-12-27. Nothing for 0.
fn day(s: u32) -> String { if s == 0 { return String::new(); } let z = s as i64 / 86400 + 719468; let era = z / 146097; let d = z - era * 146097; let y = (d - d / 1460 + d / 36524 - d / 146096) / 365; let doy = d - (365 * y + y / 4 - y / 100); let m = (5 * doy + 2) / 153; let month = if m < 10 { m + 3 } else { m - 9 }; format!("{}-{month:02}-{:02}", y + era * 400 + (month <= 2) as i64, doy - (153 * m + 2) / 5 + 1) }
const MB: f64 = 1048576.0;
fn main_kind(d: &Folder) -> u8 { d.kinds.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |x| x.0 as u8) }
impl Shared {
    fn new(root: String, keep: Option<PathBuf>, w: Work) -> Shared { Shared { root, keep, work: Mutex::new(w), more: Condvar::new(), files: AtomicU64::new(0), bytes: AtomicU64::new(0), closed: AtomicU64::new(0), stop: AtomicBool::new(false), done: AtomicBool::new(false), took: AtomicU64::new(0), when: AtomicU64::new(0), began: Instant::now() } }
}
impl Drop for Scan { fn drop(&mut self) { self.0.stop.store(true, Relaxed); self.0.more.notify_all(); } }

fn path(f: &[Folder], mut i: u32) -> Option<String> { let mut p = vec![&*f.get(i as usize)?.name]; while i != 0 { i = f[i as usize].up; p.push(&f[i as usize].name); } p.reverse(); Some(p.join(std::path::MAIN_SEPARATOR_STR)) }
/// The files below 1 MB of this one folder by their names too: the scan only counted them.
fn small_ones(p: &mut Piece, dir: &str) {
    if p.k.is_empty() && p.f > 0 { p.k.push(Piece { s: p.s, f: p.f, m: p.f, t: p.t, ..Default::default() }); }
    let Some(rest) = p.k.last_mut().filter(|r| r.m > 0) else { return }; 
    let mut l: Vec<Piece> = read(&format!("{dir}{SEP}"), &mut vec![0u64; 16 * 1024]).unwrap_or_default().into_iter().filter(|e| !e.dir && e.size > 0 && e.size < BIG).map(|e| Piece { t: kind(&ending(&e.name)), n: e.name, s: e.size, f: 1, ..Default::default() }).collect();
    l.sort_by_key(|p| std::cmp::Reverse(p.s)); l.truncate(PIECES); let (s, n) = l.iter().fold((0, 0), |a, p| (a.0 + p.s, a.1 + 1)); if s > rest.s || n > rest.m { return; }
    rest.s -= s; rest.f -= n; rest.m -= n; let gone = rest.s == 0 || rest.m == 0; if gone { p.k.pop(); } p.k.extend(l); p.k.sort_by_key(|p| std::cmp::Reverse(p.s));
}
fn piece(f: &[Folder], i: u32, least: u64, deep: u32) -> Piece {
    let d = &f[i as usize];
    let mut k = vec![];
    if deep > 0 {
        k.extend(d.kids.iter().filter(|k| f[**k as usize].size >= least).map(|k| piece(f, *k, least, deep - 1)));
        k.extend(d.big.iter().filter(|b| b.1 >= least).map(|b| Piece { n: b.0.to_string(), s: b.1, f: 1, t: kind(&ending(&b.0)), ..Default::default() }));
        k.sort_by_key(|p| std::cmp::Reverse(p.s));
        let (seen, n) = k.iter().fold((0, 0), |a, p| (a.0 + p.s, a.1 + p.f));
        let (rest, many) = (d.size.saturating_sub(seen), d.files.saturating_sub(n));
        if rest > 0 && many > 0 && !k.is_empty() { k.push(Piece { s: rest, f: many, m: many, t: main_kind(d), ..Default::default() }); }
    }
    Piece { i: Some(i), n: d.name.to_string(), s: d.size, f: d.files, t: main_kind(d), m: 0, k }
}

// ---------- the file of a finished scan: small numbers take one byte
const MARK: &[u8] = b"WITSCAN2";
/// The same, packed: about half.
const PACKED: &[u8] = b"WITSCANZ";
fn load_kept(b: &[u8]) -> Option<Shared> { match b.strip_prefix(PACKED) { Some(b) => load(&crate::unpack(b)?), None => load(b) } }
fn num(o: &mut Vec<u8>, mut v: u64) { while v > 127 { o.push(v as u8 | 128); v >>= 7; } o.push(v as u8); }
fn word(o: &mut Vec<u8>, s: &str) { num(o, s.len() as u64); o.extend(s.as_bytes()); }
fn write(s: &Shared, w: &Work) -> Vec<u8> {
    let mut o = MARK.to_vec();
    word(&mut o, &s.root);
    for v in [&s.files, &s.bytes, &s.closed, &s.took, &s.when] { num(&mut o, v.load(Relaxed)); }
    num(&mut o, w.kinds.len() as u64);
    for (k, v) in &w.kinds { word(&mut o, k); num(&mut o, v.0); num(&mut o, v.1); }
    num(&mut o, w.folders.len() as u64);
    for f in &w.folders {
        word(&mut o, &f.name);
        for v in [f.up as u64, f.size, f.files as u64, f.dirs as u64, f.changed as u64] { num(&mut o, v); }
        o.push(f.kinds.iter().enumerate().fold(0, |a, k| if *k.1 > 0.0 { a | 1 << k.0 } else { a }));
        for k in f.kinds { if k > 0.0 { o.extend(k.to_le_bytes()); } }
        num(&mut o, f.big.len() as u64);
        for b in &f.big { word(&mut o, &b.0); num(&mut o, b.1); }
    }
    o
}
fn load(b: &[u8]) -> Option<Shared> {
    struct In<'a>(&'a [u8]);
    impl<'a> In<'a> {
        fn take(&mut self, n: usize) -> Option<&'a [u8]> { let r = self.0.get(..n)?; self.0 = &self.0[n..]; Some(r) }
        fn num(&mut self) -> Option<u64> { let (mut v, mut at) = (0, 0); loop { let b = self.take(1)?[0]; v |= ((b & 127) as u64).checked_shl(at)?; if b < 128 { return Some(v); } at += 7; } }
        fn word(&mut self) -> Option<&'a str> { let n = self.num()? as usize; std::str::from_utf8(self.take(n)?).ok() }
    }
    let mut r = In(b.strip_prefix(MARK)?);
    let s = Shared::new(r.word()?.into(), None, Work::default());
    for v in [&s.files, &s.bytes, &s.closed, &s.took, &s.when] { v.store(r.num()?, Relaxed); }
    let mut w = Work::default();
    for _ in 0..r.num()? { let k = r.word()?.to_string(); w.kinds.insert(k, (r.num()?, r.num()?)); }
    for i in 0..r.num()? as u32 {
        let mut f = Folder { name: r.word()?.into(), up: r.num()? as u32, size: r.num()?, files: r.num()? as u32, dirs: r.num()? as u32, changed: r.num()? as u32, ..Default::default() };
        if i > 0 { if f.up >= i { return None; } w.folders[f.up as usize].kids.push(i); }
        let has = r.take(1)?[0];
        for k in 0..7 { if has & 1 << k != 0 { f.kinds[k] = f32::from_le_bytes(r.take(4)?.try_into().ok()?); } }
        for _ in 0..r.num()? { f.big.push((r.word()?.into(), r.num()?)); }
        w.folders.push(f);
    }
    if w.folders.is_empty() { return None; }
    *lock(&s.work) = w;
    s.done.store(true, Relaxed);
    Some(s)
}

fn work(s: &Shared) {
    let (mut buf, mut kinds) = (vec![0u64; 16 * 1024], HashMap::<String, (u64, u64)>::new());
    let mut seen = 0u32;
    let mut w = lock(&s.work);
    loop {
        if s.stop.load(Relaxed) { return; }
        let Some((at, dir)) = w.todo.pop() else {
            if w.busy == 0 { break; }
            w = s.more.wait_timeout(w, std::time::Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
            continue;
        };
        w.busy += 1;
        drop(w);
        let (mut subs, mut own) = (vec![], Folder::default());
        let mut sorts = [0u64; 7];
        match read(&dir, &mut buf) {
            None => { s.closed.fetch_add(1, Relaxed); }
            Some(l) => for e in l {
                if e.dir { subs.push(e.name); continue; }
                own.files += 1; own.size += e.size; own.changed = own.changed.max(e.changed);
                let k = ending(&e.name);
                match kinds.get_mut(&k) { Some(v) => *v = (v.0 + e.size, v.1 + 1), None => { kinds.insert(k, (e.size, 1)); } }
                sorts[kind_of(&e.name) as usize] += e.size;
                if e.size >= BIG { own.big.push((e.name.into(), e.size)); }
            }
        }
        s.files.fetch_add(own.files as u64, Relaxed);
        s.bytes.fetch_add(own.size, Relaxed);
        w = lock(&s.work);
        own.dirs = subs.len() as u32;
        for n in subs {
            let i = w.folders.len() as u32;
            w.todo.push((i, format!("{dir}{n}{SEP}")));
            w.folders.push(Folder { name: n.into(), up: at, ..Default::default() });
            w.folders[at as usize].kids.push(i);
        }
        let f = &mut w.folders[at as usize];
        f.big = own.big;
        // Every folder above grows at once, so there is something to see from the first second.
        let mut i = at as usize;
        loop { let f = &mut w.folders[i]; f.size += own.size; f.files += own.files; f.dirs += own.dirs; f.changed = f.changed.max(own.changed); for k in 0..7 { f.kinds[k] += (sorts[k] as f64 / MB) as f32; } if i == 0 { break; } i = f.up as usize; }
        seen += 1;
        if seen.is_multiple_of(256) { merge(&mut w, &mut kinds); }
        w.busy -= 1;
        s.more.notify_all();
    }
    merge(&mut w, &mut kinds);
    s.more.notify_all();
    w.left -= 1;
    if w.left > 0 { return; }
    s.took.store(s.began.elapsed().as_millis() as u64, Relaxed);
    s.when.store(crate::now() as u64, Relaxed);
    s.done.store(true, Relaxed);
    if let Some(p) = &s.keep { // written beside the old one first, so a power cut does not cost both
        let data = write(s, &w);
        drop(w); let data = [PACKED, &crate::pack(&data)].concat();
        let part = p.with_extension("part");
        let _ = p.parent().map(std::fs::create_dir_all);
        if std::fs::File::create(&part).and_then(|mut f| f.write_all(&data)).is_ok() { let _ = std::fs::rename(&part, p); }
    }
}
fn kind_of(name: &str) -> u8 { kind(&ending(name)) }
fn merge(w: &mut Work, kinds: &mut HashMap<String, (u64, u64)>) { for (k, v) in kinds.drain() { let e = w.kinds.entry(k).or_default(); *e = (e.0 + v.0, e.1 + v.1); } }
fn threads() -> usize { std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 12) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(target_os = "macos")]
    fn the_drive_is_in_it_once() { let l: Vec<String> = read("/", &mut []).unwrap().into_iter().map(|e| e.name).collect(); assert!(l.iter().any(|n| n == "Applications") && !l.iter().any(|n| n == ".nofollow" || n == ".resolve" || n == ".vol"), "{l:?}"); }
    #[test]
    fn adds_up() {
        let dir = std::env::temp_dir().join(format!("whoisthere-disk-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a").join("deep")).unwrap();
        std::fs::write(dir.join("a").join("deep").join("film.MP4"), vec![1u8; 3 << 20]).unwrap();
        for i in 0..20 { std::fs::write(dir.join("a").join(format!("{i}.txt")), vec![1u8; 70_000]).unwrap(); }
        std::fs::write(dir.join("big.bin"), vec![1u8; 2 << 20]).unwrap();
        let s = Scan::start(&dir.to_string_lossy(), Some(dir.with_extension("scan")));
        for _ in 0..200 { if s.progress().done { break; } std::thread::sleep(std::time::Duration::from_millis(20)); }
        let p = s.progress();
        assert!(p.done && p.files == 22 && p.closed == 0, "{p:?}");
        let l = s.look(0).unwrap();
        assert_eq!((l.tree.s, l.tree.f), (p.bytes, 22));
        assert!(l.tree.s >= (5 << 20) + 20 * 70_000);
        let a = &l.tree.k[0];
        assert_eq!((a.n.as_str(), a.f, a.k.iter().map(|k| k.s).sum::<u64>()), ("a", 21, a.s));
        assert_eq!((a.t, l.kinds[1] >= 3 << 20), (1, true)); // mostly film
        let (n, rows) = s.list(a.i.unwrap(), "size", false, 0, 5).unwrap();
        assert_eq!((n, rows.len(), rows[0].n.as_str(), rows[0].f, rows[0].d), (21, 5, "deep", 1, 0)); // 20 small files and a folder: none is left out
        assert_eq!(s.list(0, "name", false, 0, 9).unwrap().1.iter().map(|r| r.n.as_str()).collect::<Vec<_>>(), ["a", "big.bin"]);
        let kept = dir.with_extension("scan");
        for _ in 0..200 { if kept.exists() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
        let again = Scan::open(&kept).unwrap();
        assert_eq!(again.look(0).unwrap().tree, l.tree);
        assert_eq!((again.progress().when, again.find(&["a".into(), "deep".into()])), (s.progress().when, s.find(&["a".into(), "deep".into()])));
        let raw = std::fs::read(&kept).unwrap();
        assert!(load_kept(&raw[..raw.len() - 3]).is_none() && load_kept(b"something").is_none() && load_kept(&crate::unpack(&raw[8..]).unwrap()).is_some()); // a damaged file is not used
        std::fs::remove_file(kept).unwrap();
        assert_eq!((l.largest[0].1.as_str(), l.endings[0].0.as_str()), ("film.MP4", "mp4"));
        let inside = s.look(a.i.unwrap()).unwrap();
        assert_eq!(inside.path.len(), 2);
        assert_eq!(s.path(a.i.unwrap()).unwrap(), dir.join("a").to_string_lossy());
        assert!(s.look(999).is_none());
        let (n, hits) = s.search("*.mp4 film", 9); assert_eq!((n, hits[0].n.as_str(), hits[0].path.ends_with(&format!("a{SEP}deep"))), (1, "film.MP4", true)); assert_eq!((s.search("deep", 9).1[0].i.is_some(), s.search("19.txt", 9).0, s.search("  ", 9).0), (true, 0, 0));
        let h = s.hunt("9.TXT"); let f = (0..200).find_map(|_| { std::thread::sleep(std::time::Duration::from_millis(10)); let f = h.found(); f.done.then_some(f) }).unwrap(); assert_eq!((f.all, f.hits.len(), f.folders, f.hits[0].path.ends_with(&format!("{SEP}a"))), (2, 2, 3, true));
        let mut o = vec![]; assert_eq!(s.table(0, &mut o).unwrap(), 5); let o = String::from_utf8(o).unwrap(); assert!(o.contains(&format!("\"{}\",File,{},,,\r\n", dir.join("big.bin").display(), 2 << 20)) && o.lines().count() == 6, "{o}"); assert_eq!((day(951_782_400).as_str(), day(1_798_329_600).as_str()), ("2000-02-29", "2026-12-27"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
#[test]
#[ignore = "reads a real folder, PCPIPER_SCAN"]
fn shows_the_small_ones_of_a_real_folder() {
    let root = std::env::var("PCPIPER_SCAN").unwrap(); let s = Scan::start(&root, None); while !s.progress().done { std::thread::sleep(std::time::Duration::from_millis(50)); }
    fn count(p: &Piece) -> (u64, u64) { let mut a = if p.k.is_empty() { (1, if p.m > 0 { p.m as u64 } else { 0 }) } else { (0, 0) }; for k in &p.k { let b = count(k); a.0 += b.0; a.1 += b.1; } a }
    for at in [0, 1] { let t = Instant::now(); let Some(l) = s.look(at) else { continue }; let ms = t.elapsed().as_millis(); let n = count(&l.tree); println!("{at}: {} files, {} drawn, {} only counted, {ms} ms, {} KB sent", l.tree.f, n.0, n.1, serde_json::to_vec(&l).unwrap().len() / 1024); }
}
