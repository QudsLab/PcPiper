// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Deletes one file so that no tool brings it back: what is in it is written over, its name is changed, then it goes.
//! On an SSD the drive itself decides where it writes, so an older copy can stay in it for a while.
use crate::*;
use std::{io::{Seek, Write}, path::Path};

pub fn answer(q: &Value) -> Result<Value, String> { let p = Path::new(q.as_str().ok_or("Which file?")?); wipe(p)?; Ok(json!({ "name": p.file_name().map(|n| n.to_string_lossy().into_owned()) })) }
/// Never what belongs to the system or to an installed program.
fn guarded(p: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase(); let p = low(p);
    if cfg!(windows) { ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData"].iter().filter_map(std::env::var_os).any(|d| p.starts_with(&(low(Path::new(&d)) + r"\"))) } else { ["/usr/", "/bin/", "/sbin/", "/etc/", "/lib", "/boot/", "/opt/", "/system/", "/library/", "/applications/", "/dev/", "/proc/", "/sys/"].iter().any(|d| p.starts_with(d)) }
}
fn wipe(p: &Path) -> Result<(), String> {
    let say = |e: std::io::Error| match e.kind() { std::io::ErrorKind::NotFound => "This file is not there any more.".to_string(), std::io::ErrorKind::PermissionDenied => "This file may not be changed.".into(), _ if e.raw_os_error() == Some(32) => "A program has this file open. Close it first.".into(), _ => format!("The file was not deleted: {e}") };
    if !p.is_absolute() { return Err("Which file?".into()); } let m = std::fs::symlink_metadata(p).map_err(say)?; if !m.is_file() { return Err("Only a file can be deleted this way.".into()); }
    // The folder may be a link to somewhere else.
    if guarded(&p.canonicalize().map_err(say)?) { return Err("This file belongs to the system or to a program. Remove the program instead.".into()); }
    let mut o = std::fs::OpenOptions::new(); o.write(true);
    #[cfg(windows)]
    { use std::os::windows::fs::OpenOptionsExt; o.share_mode(0); }
    let mut f = o.open(p).map_err(say)?; if names(&f) > 1 { return Err("This file has several names on the drive. The others would lose it too.".into()); }
    let mut seed = whoisthere_core::win::fetch::random::<8>().map(u64::from_le_bytes).unwrap_or(9) | 1; let mut b = vec![0u8; 1 << 20]; let mut left = m.len(); f.rewind().map_err(say)?;
    while left > 0 { for w in b.chunks_exact_mut(8) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; w.copy_from_slice(&seed.to_le_bytes()); } let n = left.min(b.len() as u64) as usize; f.write_all(&b[..n]).map_err(say)?; left -= n as u64; }
    f.sync_all().map_err(say)?; f.set_len(0).map_err(say)?; drop(f);
    // The name goes too. When that is not possible, at least the file does.
    let to = p.with_file_name(format!("{seed:016x}")); let at = if !to.exists() && std::fs::rename(p, &to).is_ok() { to } else { p.to_path_buf() }; std::fs::remove_file(at).map_err(say)
}
/// How many names the file has.
#[cfg(windows)]
fn names(f: &std::fs::File) -> u32 { use std::os::windows::io::AsRawHandle; use windows_sys::Win32::Storage::FileSystem::*; unsafe { let mut i: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed(); if GetFileInformationByHandle(f.as_raw_handle() as _, &mut i) == 0 { 1 } else { i.nNumberOfLinks } } }
#[cfg(unix)]
fn names(f: &std::fs::File) -> u32 { use std::os::unix::fs::MetadataExt; f.metadata().map_or(1, |m| m.nlink() as u32) }

#[test]
fn wipes_only_the_one_file() {
    let d = std::env::temp_dir().join(format!("pcpiper-shred-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = |n: &str| { let p = d.join(n); std::fs::write(&p, vec![7u8; 1_500_000]).unwrap(); p }; let (a, b) = (f("a.txt"), f("b.txt"));
    wipe(&a).unwrap(); assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1); assert!(b.exists() && wipe(&a).is_err() && wipe(&d).is_err());
    let c = d.join("c.txt"); std::fs::hard_link(&b, &c).unwrap(); assert!(wipe(&c).unwrap_err().contains("several names")); assert_eq!(std::fs::read(&b).unwrap(), vec![7u8; 1_500_000]);
    #[cfg(windows)]
    { assert!(guarded(Path::new(r"C:\Windows\notepad.exe")) && guarded(Path::new(r"\\?\C:\Program Files\x\y.exe")) && !guarded(&b)); std::fs::remove_file(&c).unwrap(); let held = std::fs::File::open(&b).unwrap(); assert!(wipe(&b).unwrap_err().contains("open")); drop(held); }
    std::fs::remove_dir_all(d).unwrap();
}
