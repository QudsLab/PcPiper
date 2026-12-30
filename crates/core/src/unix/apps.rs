// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Installed programs: what they are called, where they are, and where their picture is.
use serde::Serialize;
use std::{fs, path::{Path, PathBuf}};
#[derive(Serialize, Debug, Clone, Default)]
pub struct App { pub name: String, /** Its folder, or empty. */ pub folder: String, /** A file with its picture, or empty. */ pub picture: String }
#[derive(Serialize, Debug, Clone)]
pub struct Browser { /** The same name as in the lists of running apps. */ pub app: String, pub title: String, pub path: String }
#[derive(Serialize, Debug, Clone)]
pub struct Known { pub app: String, pub title: String, pub path: String, /** "browser", "game" or "app" */ pub kind: &'static str }
/// A program of the menu.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry { pub name: String, /** The program itself, or empty. */ pub path: String, pub icon: String, pub kinds: String }

#[cfg(target_os = "linux")]
fn read(t: &str) -> Option<Entry> {
    let mut e = Entry::default(); let (mut on, mut run, mut hidden) = (false, String::new(), false);
    for l in t.lines() { if l.starts_with('[') { on = l == "[Desktop Entry]"; continue; } if !on { continue; } let Some((k, v)) = l.split_once('=') else { continue }; match k.trim() { "Name" => e.name = v.trim().into(), "Exec" => run = v.trim().into(), "Icon" => e.icon = v.trim().into(), "Categories" => e.kinds = v.into(), "NoDisplay" | "Hidden" => hidden |= v.trim() == "true", _ => {} } }
    if e.name.is_empty() || run.is_empty() { return None; } if hidden { e.kinds.push_str("Hidden;"); }
    // "env A=b /usr/bin/app %U", or the path in quotes
    let mut w = run.split_whitespace().skip_while(|w| *w == "env" || w.contains('=') && !w.starts_with('/')); let first = if let Some(r) = run.strip_prefix('"') { r.split('"').next()?.to_string() } else { w.next()?.to_string() };
    let p = if first.starts_with('/') { Some(PathBuf::from(&first)) } else { std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(&first)).find(|f| f.is_file())) }; e.path = p.map(|p| real(&p)).unwrap_or_default(); Some(e)
}
/// Many programs are started by a short script that lies beside them. Then the program is what runs later.
#[cfg(target_os = "linux")]
fn real(p: &Path) -> String {
    use std::io::Read; let p = fs::canonicalize(p).unwrap_or(p.into()); let mut b = [0u8; 2]; let script = fs::File::open(&p).and_then(|mut f| f.read_exact(&mut b)).is_ok() && &b == b"#!"; if !script { return p.to_string_lossy().into(); }
    let own = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let dir = p.parent().unwrap_or(Path::new("/")); let near: Vec<String> = own.split('-').map(Into::into).chain(["chrome", "msedge", "brave", "code"].map(String::from)).collect(); if !dir.starts_with("/usr/bin") && !dir.starts_with("/usr/local/bin") { for n in near { let f = dir.join(&n); if f != p && f.is_file() { return f.to_string_lossy().into(); } } }
    for d in ["/usr/lib", "/usr/lib64", "/usr/share"] { let f = Path::new(d).join(&own).join(&own); if f.is_file() { return f.to_string_lossy().into(); } } p.to_string_lossy().into()
}
#[cfg(target_os = "linux")]
pub fn entries() -> Vec<Entry> {
    let home = super::folder(super::Place::Local); let mut l: Vec<PathBuf> = home.iter().map(|h| h.join("applications")).chain(home.iter().map(|h| h.join("flatpak/exports/share/applications"))).collect(); l.extend(["/usr/local/share/applications", "/usr/share/applications", "/var/lib/flatpak/exports/share/applications", "/var/lib/snapd/desktop/applications"].map(PathBuf::from));
    l.iter().filter_map(|d| fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")).filter_map(|p| read(&fs::read_to_string(p).ok()?)).collect()
}
#[cfg(target_os = "macos")]
pub fn entries() -> Vec<Entry> {
    let home = super::folder(super::Place::Home).map(|h| h.join("Applications")); let mut out = vec![];
    for d in ["/Applications", "/Applications/Utilities", "/System/Applications", "/System/Applications/Utilities", "/System/Cryptexes/App/System/Applications"].into_iter().map(PathBuf::from).chain(home) {
        for p in fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "app")) {
            let name = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let bin = p.join("Contents/MacOS"); let run = Some(bin.join(&name)).filter(|f| f.is_file()).or_else(|| fs::read_dir(&bin).ok()?.flatten().map(|e| e.path()).find(|f| f.is_file()));
            let own = name.to_lowercase(); let web = ["safari", "firefox", "google chrome", "microsoft edge", "brave browser", "opera", "vivaldi", "arc", "tor browser", "chromium", "librewolf", "orion", "zen"].contains(&own.as_str()); out.push(Entry { name, path: run.map(|r| r.to_string_lossy().into_owned()).unwrap_or_default(), icon: p.to_string_lossy().into(), kinds: if web { "WebBrowser;".into() } else { String::new() } });
        }
    }
    out
}

/// The picture of a program: a file with it.
#[cfg(target_os = "linux")]
pub fn picture(icon: &str) -> Option<PathBuf> {
    if icon.is_empty() { return None; } if icon.starts_with('/') { return Some(PathBuf::from(icon)).filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "png" || e == "svg")); }
    let home = super::folder(super::Place::Local); let l: Vec<PathBuf> = home.iter().flat_map(|h| [h.join("icons"), h.join("flatpak/exports/share/icons")]).chain(["/usr/share/icons", "/usr/local/share/icons", "/var/lib/flatpak/exports/share/icons"].map(PathBuf::from)).collect();
    for size in ["64x64", "128x128", "48x48", "256x256", "512x512", "32x32"] { for d in &l { for theme in ["hicolor", "Adwaita", "breeze", "Papirus", "gnome"] { let p = d.join(theme).join(size).join("apps").join(format!("{icon}.png")); if p.is_file() { return Some(p); } } } }
    for d in &l { for theme in ["hicolor", "Adwaita", "breeze", "Papirus", "gnome"] { let p = d.join(theme).join("scalable/apps").join(format!("{icon}.svg")); if p.is_file() { return Some(p); } } }
    ["png", "svg"].iter().map(|e| PathBuf::from(format!("/usr/share/pixmaps/{icon}.{e}"))).find(|p| p.is_file())
}
#[cfg(target_os = "macos")]
pub fn picture(app: &str) -> Option<PathBuf> {
    let dir = Path::new(app).join("Contents/Resources"); let named = super::told("/usr/bin/plutil", &["-extract", "CFBundleIconFile", "raw", "-o", "-", &format!("{app}/Contents/Info.plist")]); let named = named.trim().trim_end_matches(".icns");
    Some(dir.join(format!("{named}.icns"))).filter(|p| !named.is_empty() && p.is_file()).or_else(|| fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "icns")))
}
/// The picture for a running program.
pub fn picture_of(path: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")] { picture(super::process::bundle(path)?) }
    #[cfg(target_os = "linux")] {
        type Kept = Option<(std::time::Instant, Vec<Entry>)>; static ALL: std::sync::Mutex<Kept> = std::sync::Mutex::new(None); let mut g = ALL.lock().unwrap_or_else(|e| e.into_inner()); if g.as_ref().is_none_or(|g| g.0.elapsed().as_secs() > 300) { *g = Some((std::time::Instant::now(), entries())); } let l = &g.as_ref()?.1;
        let e = l.iter().find(|e| e.path == path).or_else(|| { let d = Path::new(path).parent()?; (d.components().count() > 3).then(|| l.iter().find(|e| Path::new(&e.path).parent() == Some(d)))? })?; picture(&e.icon)
    }
}
pub fn product(_: &str, _: &str) -> Option<String> { None }
pub fn installed() -> Vec<App> {
    let mut out: Vec<App> = vec![]; for e in entries() { if e.kinds.contains("Hidden;") || out.iter().any(|o| o.name == e.name) { continue; } let folder = if cfg!(target_os = "macos") { e.icon.clone() } else { Path::new(&e.path).parent().filter(|d| d.components().count() > 3).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default() }; out.push(App { name: e.name, folder, picture: e.path }); } out
}
pub fn browsers() -> Vec<Browser> { known().into_iter().filter(|k| k.kind == "browser").map(|k| Browser { app: k.app, title: k.title, path: k.path }).collect() }
/// Every program somebody may want to choose before it runs: browsers, games, and the rest of what is installed.
pub fn known() -> Vec<Known> {
    let mut out: Vec<Known> = vec![]; for e in entries() { let app = e.path.to_lowercase(); if e.path.is_empty() || e.kinds.contains("Hidden;") || out.iter().any(|k| k.app == app || k.title == e.name) { continue; } out.push(Known { app, title: e.name, path: e.path, kind: if e.kinds.contains("WebBrowser") { "browser" } else if e.kinds.contains("Game;") { "game" } else { "app" } }); }
    out.sort_by_key(|k| (match k.kind { "browser" => 0, "game" => 1, _ => 2 }, k.title.to_lowercase())); out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_programs() { for k in known().iter().take(5) { println!("{k:?} {:?}", picture_of(&k.path)); } if cfg!(target_os = "macos") { assert!(browsers().iter().any(|b| b.title == "Safari") && installed().len() > 10); } }
    #[test]
    #[cfg(target_os = "linux")]
    fn reads_an_entry() {
        let e = read("[Desktop Entry]\nName=Shell\nExec=env A=b /bin/sh %U\nIcon=sh\nCategories=System;\n[Desktop Action new]\nName=Other\nExec=x\n").unwrap(); assert_eq!((e.name.as_str(), e.icon.as_str()), ("Shell", "sh")); assert!(e.path.starts_with('/') && Path::new(&e.path).is_file(), "{e:?}"); assert_eq!(read("[Desktop Entry]\nName=x\n"), None);
    }
}
