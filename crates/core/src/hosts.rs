// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Ads and trackers, turned away for every program: their names stand in the hosts file of the system and lead nowhere.
//! Only what is between the two marks is ever written or taken away. All other lines stay as they are.
use crate::Res;
use std::path::{Path, PathBuf};

/// The list of Peter Lowe, which is kept for this purpose since 2001.
const LIST: &str = "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=nohtml&showintro=0&mimetype=plaintext";
const FROM: &str = "# PcPiper: ads and trackers begin here. Switch them off in PcPiper.";
const TO: &str = "# PcPiper: ads and trackers end here.";
/// What the person blocks stands in a part of its own.
const MINE: [&str; 2] = ["# PcPiper: domains you blocked begin here. Allow them in PcPiper.", "# PcPiper: domains you blocked end here."];
/// One at a time changes the file.
static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// These are left out: Windows itself needs some of them, and takes a hosts file with them for an attack.
const OF_WINDOWS: [&str; 7] = ["microsoft.com", "microsoftemail.com", "windows.com", "live.com", "msn.com", "bing.com", "bing.net"];

fn place() -> PathBuf { if cfg!(windows) { crate::win::fetch::system_folder().join(r"drivers\etc\hosts") } else { "/etc/hosts".into() } }
/// The names in a list, one in a line. Anything that is not the name of a server is left out.
fn names(text: &str) -> Vec<String> {
    let fine = |n: &str| n.len() < 200 && n.contains('.') && n.split('.').all(|p| !p.is_empty() && p.len() < 64 && !p.starts_with('-') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))) && n.parse::<std::net::IpAddr>().is_err();
    let mut l: Vec<String> = text.lines().filter_map(|l| l.split('#').next()?.split_whitespace().last().map(str::to_lowercase)).filter(|n| fine(n) && !OF_WINDOWS.iter().any(|w| n == w || n.ends_with(&format!(".{w}")))).take(20_000).collect(); l.sort(); l.dedup(); l
}
/// The file without our part. When somebody took the last mark away, our part ends where other lines begin.
fn without(b: &[u8], [from, to]: [&str; 2]) -> Vec<u8> {
    let (mut out, mut ours) = (Vec::with_capacity(b.len()), false);
    for l in b.split_inclusive(|c| *c == b'\n') { let s = l.trim_ascii(); if s == from.as_bytes() { ours = true; continue; } if ours { if s == to.as_bytes() { ours = false; continue; } if s.starts_with(b"0.0.0.0 ") || s.starts_with(b":: ") { continue; } ours = false; } out.extend_from_slice(l); } out
}
fn put(at: &Path, names: &[String]) -> Result<bool, String> { let l: Vec<String> = names.iter().map(|n| format!("0.0.0.0 {n}")).collect(); write(at, [FROM, TO], &l) }
/// True: the file is another one now.
fn write(at: &Path, marks: [&str; 2], lines: &[String]) -> Result<bool, String> {
    let _one = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let was = match std::fs::read(at) { Ok(b) => b, Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![], Err(e) => return Err(format!("The hosts file could not be read: {e}")) }; let mut new = without(&was, marks); let end = if cfg!(windows) { "\r\n" } else { "\n" };
    if !lines.is_empty() { if new.last().is_some_and(|c| *c != b'\n') { new.extend_from_slice(end.as_bytes()); } for l in [marks[0]].into_iter().chain(lines.iter().map(|l| l.as_str())).chain([marks[1]]) { new.extend_from_slice(l.as_bytes()); new.extend_from_slice(end.as_bytes()); } }
    if new == was { return Ok(false); }
    // Half a file is worse than the old one.
    std::fs::write(at, &new).map(|_| true).map_err(|e| { let _ = std::fs::write(at, &was); if e.kind() == std::io::ErrorKind::PermissionDenied { "The hosts file may not be changed. Another protection program may guard it.".to_string() } else { format!("The hosts file could not be written: {e}") } })
}
/// Fetches the list and puts it in place. How many names there are.
pub fn on() -> Res<usize> {
    let mut b = vec![]; crate::win::fetch::get(LIST, |p, _| { b.extend_from_slice(p); if b.len() > 8 << 20 { Err("The list of ads is larger than it should be.".into()) } else { Ok(()) } })?;
    let l = names(&String::from_utf8_lossy(&b)); if l.len() < 500 { return Err("The list of ads could not be read.".into()); } put(&place(), &l)?; fresh(); Ok(l.len())
}
/// Whether Windows itself needs this name.
pub fn needed(n: &str) -> bool { OF_WINDOWS.iter().any(|w| n == *w || n.ends_with(&format!(".{w}"))) }
/// Exactly these names lead nowhere, their subdomains go on. Both kinds of addresses are answered, or the other one would still be asked for.
fn both(names: &[&str]) -> Vec<String> { names.iter().flat_map(|n| [format!("0.0.0.0 {n}"), format!(":: {n}")]).collect() }
pub fn mine(names: &[&str]) -> Result<(), String> { if write(&place(), MINE, &both(names))? { fresh(); } Ok(()) }
pub fn off() -> Result<(), String> { put(&place(), &[])?; fresh(); Ok(()) }
/// The system forgets what it was told about names before.
fn fresh() {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; let _ = std::process::Command::new(crate::win::fetch::system_folder().join("ipconfig.exe")).arg("/flushdns").creation_flags(0x0800_0000).stdout(std::process::Stdio::null()).status(); }
    #[cfg(target_os = "macos")]
    { let _ = std::process::Command::new("/usr/bin/dscacheutil").arg("-flushcache").status(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn touches_only_its_own_part() {
        let l = names("# list\n127.0.0.1 ads.example.com\nTRACK.example.net\nads.example.com\nlocalhost\n10.0.0.1\nevil.com\"\nbat.bing.com\nnotbing.com\n-a.example\n"); assert_eq!(l, ["ads.example.com", "notbing.com", "track.example.net"]);
        let at = std::env::temp_dir().join(format!("pcpiper-hosts-{}", std::process::id())); let own: &[u8] = b"# mine \xff\r\n127.0.0.1 my.site\r\n10.0.0.5 nas"; std::fs::write(&at, own).unwrap();
        put(&at, &l).unwrap(); let t = String::from_utf8_lossy(&std::fs::read(&at).unwrap()).into_owned(); assert!(t.contains("10.0.0.5 nas") && t.contains("\n0.0.0.0 track.example.net") && t.matches("0.0.0.0 ").count() == 3);
        put(&at, &l[..1]).unwrap(); let t = std::fs::read(&at).unwrap(); assert_eq!(String::from_utf8_lossy(&t).matches("0.0.0.0 ").count(), 1);
        // Somebody wrote below it, or took the last mark away.
        std::fs::write(&at, [&t[..], b"1.2.3.4 later\r\n"].concat()).unwrap(); put(&at, &[]).unwrap(); let t = std::fs::read(&at).unwrap(); assert!(t.starts_with(own) && t.ends_with(b"1.2.3.4 later\r\n") && !String::from_utf8_lossy(&t).contains("PcPiper"));
        assert_eq!(without(format!("a\n{FROM}\n0.0.0.0 x.y\nb\n").as_bytes(), [FROM, TO]), b"a\nb\n");
        // The two parts leave each other alone.
        std::fs::write(&at, own).unwrap(); put(&at, &l).unwrap(); assert!(write(&at, MINE, &both(&["example.org"])).unwrap() && !write(&at, MINE, &both(&["example.org"])).unwrap()); let text = || String::from_utf8_lossy(&std::fs::read(&at).unwrap()).into_owned(); assert!(text().contains("\n:: example.org\r\n") || text().contains("\n:: example.org\n"));
        put(&at, &[]).unwrap(); assert!(text().contains("0.0.0.0 example.org") && !text().contains("track.example.net")); put(&at, &l).unwrap(); write(&at, MINE, &[]).unwrap(); assert!(!text().contains("example.org") && text().contains("track.example.net")); assert!(needed("www.bing.com") && !needed("notbing.com"));
        std::fs::remove_file(at).unwrap();
    }
    #[test]
    #[ignore = "asks the internet"]
    fn the_list_is_there() { let mut b = vec![]; crate::win::fetch::get(LIST, |p, _| { b.extend_from_slice(p); Ok(()) }).unwrap(); let n = names(&String::from_utf8_lossy(&b)).len(); println!("{n} names"); assert!(n > 2000); }
}
