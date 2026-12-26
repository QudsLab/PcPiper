//! Installed programs: what they are called, where they are, and where their picture is.
use super::{text, wide};
use serde::Serialize;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::*;

#[derive(Serialize, Debug, Clone, Default)]
pub struct App { pub name: String, /** Its folder, or empty. */ pub folder: String, /** A file with its picture, or empty. */ pub picture: String }

pub fn installed() -> Vec<App> {
    const AT: [(HKEY, &str); 3] = [(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"), (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"), (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall")];
    let mut out: Vec<App> = vec![];
    for (hive, at) in AT { unsafe {
        let mut key = null_mut();
        if RegOpenKeyExW(hive, wide(at).as_ptr(), 0, KEY_READ, &mut key) != 0 { continue; }
        for i in 0.. {
            let (mut name, mut n) = ([0u16; 256], 256u32);
            match RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut n, null_mut(), null_mut(), null_mut(), null_mut()) { 0 => {} 234 => continue, _ => break }
            let get = |v| value(key, &name, v);
            let a = App { name: get("DisplayName"), folder: get("InstallLocation").trim_matches('"').trim_end_matches('\\').to_string(), picture: get("DisplayIcon") };
            if a.name.is_empty() { continue; }
            let mut p = a.picture.trim_matches('"').to_string();
            if let Some((file, n)) = p.rsplit_once(',') { if n.trim().parse::<i32>().is_ok() { p = file.trim_matches('"').to_string(); } }
            if p.is_empty() || p.starts_with(r"\\") { p = program(&a.folder).unwrap_or_default(); }
            if !out.iter().any(|o| o.name == a.name && o.folder == a.folder) { out.push(App { picture: p, ..a }); }
        }
        RegCloseKey(key);
    } }
    out
}
#[derive(Serialize, Debug, Clone)]
pub struct Browser { /** The same name as in the lists of running apps. */ pub app: String, pub title: String, pub path: String }
/// Browsers tell Windows that they are one, wherever they are installed. Tor Browser does not, so it is looked for.
pub fn browsers() -> Vec<Browser> {
    const AT: [(HKEY, &str); 3] = [(HKEY_LOCAL_MACHINE, r"SOFTWARE\Clients\StartMenuInternet"), (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Clients\StartMenuInternet"), (HKEY_CURRENT_USER, r"SOFTWARE\Clients\StartMenuInternet")];
    let mut paths: Vec<String> = vec![];
    for (hive, at) in AT { unsafe {
        let mut key = null_mut();
        if RegOpenKeyExW(hive, wide(at).as_ptr(), 0, KEY_READ, &mut key) != 0 { continue; }
        for i in 0.. {
            let (mut name, mut n) = ([0u16; 256], 256u32);
            match RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut n, null_mut(), null_mut(), null_mut(), null_mut()) { 0 => {} 234 => continue, _ => break }
            paths.push(exe(&value(key, &wide(&format!("{}\\shell\\open\\command", text(&name))), "")));
        }
        RegCloseKey(key);
    } }
    paths.extend(crate::tor::browsers().into_iter().filter_map(|t| Some(t.ancestors().nth(3)?.join("firefox.exe").to_string_lossy().into())));
    let mut out: Vec<Browser> = vec![];
    for path in paths {
        let (app, file) = (path.to_lowercase(), path.rsplit('\\').next().unwrap_or("").to_string());
        // Internet Explorer is still listed, but only opens Edge.
        if !path.contains(':') || app.ends_with("iexplore.exe") || out.iter().any(|b| b.app == app) || !std::path::Path::new(&path).is_file() { continue; }
        let title = if app.contains("\\tor browser\\") { "Tor Browser".into() } else { Some(super::process::named(&path).title).filter(|t| !t.is_empty()).unwrap_or(file) };
        out.push(Browser { app, title, path });
    }
    out
}
/// The program of a command line, with or without quotes.
fn exe(command: &str) -> String {
    match command.trim().strip_prefix('"') { Some(r) => r.split('"').next().unwrap_or("").into(), None => { let n = command.to_lowercase().find(".exe").map_or(0, |i| i + 4); command.get(..n).unwrap_or("").trim().into() } }
}
/// Its largest program. Some, like Discord, keep it in a folder with the version in its name.
fn program(folder: &str) -> Option<String> {
    if folder.len() < 4 { return None; }
    let (mut all, mut inner) = (vec![], vec![]);
    for f in std::fs::read_dir(folder).ok()?.flatten() { let p = f.path(); if p.is_dir() { if f.file_name().to_string_lossy().starts_with("app-") { inner.push(p); } } else { all.push(p); } }
    for d in inner { all.extend(std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path())); }
    all.into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))).max_by_key(|p| p.metadata().map_or(0, |m| m.len())).map(|p| p.to_string_lossy().into())
}
unsafe fn value(key: HKEY, sub: &[u16], name: &str) -> String {
    let (mut b, mut n) = ([0u16; 1024], 2046u32);
    if RegGetValueW(key, sub.as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr().cast(), &mut n) != 0 { return String::new(); }
    text(&b).trim().to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_browsers() {
        assert_eq!((super::exe("\"C:\\a b\\x.exe\" --y"), super::exe("C:\\a b\\x.EXE -z"), super::exe("")), ("C:\\a b\\x.exe".into(), "C:\\a b\\x.EXE".into(), String::new()));
        let l = super::browsers();
        println!("{l:?}");
        assert!(l.iter().any(|b| b.app.ends_with("msedge.exe")) && l.iter().all(|b| !b.title.is_empty() && b.app == b.path.to_lowercase()));
    }
    #[test] fn finds_programs() { let l = super::installed(); assert!(!l.is_empty() && l.iter().all(|a| !a.name.is_empty()) && l.iter().any(|a| a.picture.contains(':'))); } }
