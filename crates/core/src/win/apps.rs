// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Installed programs: what they are called, where they are, and where their picture is.
use super::{text, wide};
use serde::Serialize;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::*;

#[derive(Serialize, Debug, Clone, Default)]
pub struct App { pub name: String, /** Its folder, or empty. */ pub folder: String, /** A file with its picture, or empty. */ pub picture: String }

/// The number under which Windows Installer knows a program, by the beginning of its name and of its maker.
pub fn product(name: &str, maker: &str) -> Option<String> {
    let mut out = None;
    unsafe {
        let mut key = null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall").as_ptr(), 0, KEY_READ, &mut key) != 0 { return None; }
        for i in 0.. {
            let (mut k, mut n) = ([0u16; 256], 256u32);
            match RegEnumKeyExW(key, i, k.as_mut_ptr(), &mut n, null_mut(), null_mut(), null_mut(), null_mut()) { 0 => {} 234 => continue, _ => break }
            let code = text(&k); if !(code.len() == 38 && code.starts_with('{') && code.ends_with('}')) { continue; }
            // "OpenVPN 2.7" is meant, "OpenVPN Connect" is not.
            let title = value(key, &k, "DisplayName"); let rest = title.strip_prefix(name).map(str::trim);
            if rest.is_some_and(|r| r.is_empty() || r.starts_with(|c: char| c.is_ascii_digit()) || matches!(r, "x64" | "x86" | "ARM64")) && value(key, &k, "Publisher").to_lowercase().starts_with(&maker.to_lowercase()) { out = Some(code); break; }
        }
        RegCloseKey(key);
    }
    out
}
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
#[derive(Serialize, Debug, Clone)]
pub struct Known { pub app: String, pub title: String, pub path: String, /** "browser", "game" or "app" */ pub kind: &'static str }
/// Every program somebody may want to choose before it runs: browsers, games, and the rest of what is installed.
pub fn known() -> Vec<Known> {
    let mut out: Vec<Known> = browsers().into_iter().map(|b| Known { app: b.app, title: b.title, path: b.path, kind: "browser" }).collect();
    let mut add = |title: String, path: String, kind| { let path = path.replace('/', "\\"); let app = path.to_lowercase(); if !title.is_empty() && !out.iter().any(|k| k.app == app || k.title == title) && std::path::Path::new(&path).is_file() { out.push(Known { app, title, path, kind }); } };
    for (title, path) in games() { add(title, path, "game"); }
    for a in installed() {
        let low = a.picture.to_lowercase();
        // Pictures of installers and parts of Windows are not the program itself.
        if low.ends_with(".exe") && !low.contains(r"\windows\") && !low.contains(r"\package cache\") && !low.contains(r"\installer\") && !low.contains("webview2") && !helper(low.rsplit('\\').next().unwrap_or("")) { add(a.name, a.picture, "app"); }
    }
    out
}
/// Programs that come with another one and are not what a person starts.
fn helper(file: &str) -> bool { ["unins", "setup", "install", "crash", "redist", "report", "helper", "update", "repair", "dxweb", "anticheat"].iter().any(|w| file.contains(w)) }
/// Games are registered under the name of their launcher, so the launchers are asked where they put them.
fn games() -> Vec<(String, String)> {
    use std::path::{Path, PathBuf};
    let mut out = vec![];
    let mut add = |name: String, folder: &Path, or: Option<PathBuf>| if let Some(p) = largest(folder).or(or) { out.push((name, p.to_string_lossy().replace('/', "\\"))); };
    // HoYoPlay: Genshin Impact, Star Rail and the others.
    for maker in [r"Software\Cognosphere\HYP", r"Software\miHoYo\HYP"] { for version in keys(HKEY_CURRENT_USER, maker) { for game in keys(HKEY_CURRENT_USER, &format!(r"{maker}\{version}")) {
        let folder = unsafe { value(HKEY_CURRENT_USER, &wide(&format!(r"{maker}\{version}\{game}")), "GameInstallPath") };
        if let Some(name) = Path::new(&folder).file_name() { let name = name.to_string_lossy(); add(name.strip_suffix(" game").unwrap_or(&name).into(), Path::new(&folder), None); }
    } } }
    // Steam: each library has a small file for each game.
    let steam = PathBuf::from(unsafe { value(HKEY_CURRENT_USER, &wide(r"Software\Valve\Steam"), "SteamPath") });
    let list = std::fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    for library in list.lines().filter_map(|l| quoted(l, "path")) {
        let at = PathBuf::from(library).join("steamapps");
        for f in std::fs::read_dir(&at).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "acf")) {
            let t = std::fs::read_to_string(f.path()).unwrap_or_default();
            let get = |k| t.lines().find_map(|l| quoted(l, k));
            if let (Some(name), Some(dir)) = (get("name"), get("installdir")) { if !name.contains("Redistributable") { add(name, &at.join("common").join(dir), None); } }
        }
    }
    // Epic: the same, as JSON.
    let epic = PathBuf::from(std::env::var("ProgramData").unwrap_or_default()).join(r"Epic\EpicGamesLauncher\Data\Manifests");
    for f in std::fs::read_dir(epic).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "item")) {
        let v: serde_json::Value = std::fs::read(f.path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let get = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let folder = PathBuf::from(get("InstallLocation"));
        if folder.is_absolute() { add(get("DisplayName"), &folder, Some(folder.join(get("LaunchExecutable")))); }
    }
    out
}
/// `"key"   "value"` in the files of Steam.
fn quoted(line: &str, key: &str) -> Option<String> { let mut p = line.trim().split('"'); (p.nth(1)? == key).then(|| p.nth(1).map(|v| v.replace(r"\\", r"\"))).flatten() }
/// The largest program of a game. Many have a small one that starts the real one some folders further in.
fn largest(folder: &std::path::Path) -> Option<std::path::PathBuf> {
    if !folder.is_absolute() || folder.components().count() < 3 { return None; }
    let (mut now, mut best) = (vec![folder.to_path_buf()], (0, None));
    for _ in 0..5 {
        let mut next = vec![];
        for d in now { for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(kind) = f.file_type() else { continue }; let name = f.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir() { if next.len() < 400 { next.push(f.path()); } }
            else if name.ends_with(".exe") && !helper(&name) { let n = f.metadata().map_or(0, |m| m.len()); if n > best.0 { best = (n, Some(f.path())); } }
        } }
        now = next;
    }
    best.1
}
fn keys(hive: HKEY, at: &str) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let mut key = null_mut();
        if RegOpenKeyExW(hive, wide(at).as_ptr(), 0, KEY_READ, &mut key) != 0 { return out; }
        for i in 0.. {
            let (mut name, mut n) = ([0u16; 256], 256u32);
            match RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut n, null_mut(), null_mut(), null_mut(), null_mut()) { 0 => out.push(text(&name)), 234 => {} _ => break }
        }
        RegCloseKey(key);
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
    #[test]
    fn finds_games() {
        assert_eq!((super::quoted("\t\t\"path\"\t\t\"D:\\\\Lib\"", "path"), super::quoted("\"name\"  \"A game\"", "path"), super::quoted("{", "path")), (Some("D:\\Lib".into()), None, None));
        let (t, l) = (std::time::Instant::now(), super::known());
        for k in &l { println!("{} | {} | {}", k.kind, k.title, k.path); }
        println!("{:?}", t.elapsed());
        assert!(l.iter().all(|k| k.app == k.path.to_lowercase() && !k.title.is_empty()));
    }
    #[test] fn finds_programs() { let l = super::installed(); assert!(!l.is_empty() && l.iter().all(|a| !a.name.is_empty()) && l.iter().any(|a| a.picture.contains(':'))); } }
