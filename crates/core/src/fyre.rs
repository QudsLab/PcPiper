// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! ProxiFyre, for apps that ignore the proxy setting of Windows: it takes hold of their connections with a driver and
//! brings them to our relay. It runs as a child of this program from its own folder, without its service, so one
//! that the person installed is not touched. The relay knows the profile by the name it signs in with.
use crate::{parts, win, Res};
use std::{collections::{HashMap, HashSet}, io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::Duration};

pub const EXE: &str = "ProxiFyre.exe";
pub fn driver() -> bool { win::fetch::has_service("ndisrd") }
/// The Visual C++ files of Microsoft. A fresh Windows does not have them, and without them ProxiFyre does not start.
pub fn runtime() -> bool { cfg!(windows) && ["vcruntime140.dll", "msvcp140.dll"].iter().all(|f| win::fetch::system_folder().join(f).is_file()) }
/// Only the one that was taken with the person's word: its settings lie beside it.
pub fn program() -> Option<PathBuf> { driver().then(|| parts::inside(parts::Id::Fyre, EXE))? }

/// A running profile, in the order in which the relay asks them.
pub struct Rule<'a> { pub id: &'a str, /** Also apps that ignore the setting. */ pub every: bool, pub only: bool, pub apps: &'a HashSet<String> }
/// The settings file. `own` are programs that must never be led back here, or their connections would go in circles.
pub fn settings(rules: &[Rule], port: u16, key: &str, own: &[String]) -> String {
    // Each app belongs to the first profile that fits it, as in the relay. Named apps have to stand before "all others".
    let (mut taken, mut rest): (HashMap<&str, (&str, bool)>, Option<&Rule>) = (HashMap::new(), None);
    for r in rules {
        if r.only { for a in r.apps { if rest.is_none_or(|c| c.apps.contains(a)) { taken.entry(a).or_insert((r.id, r.every)); } } }
        else if rest.is_none() { rest = Some(r); }
    }
    let way = |id: &str, apps: Vec<&str>| serde_json::json!({ "appNames": apps, "socks5ProxyEndpoint": format!("127.0.0.1:{port}"), "username": id, "password": key, "socks5Transport": "TCP", "supportedProtocols": ["TCP", "UDP"], "supportedAddressFamilies": ["IPv4", "IPv6"] });
    let mut list = vec![];
    for r in rules.iter().filter(|r| r.only && r.every) { let mut a: Vec<&str> = taken.iter().filter(|t| t.1.0 == r.id).map(|t| *t.0).collect(); a.sort(); if !a.is_empty() { list.push(way(r.id, a)); } }
    let mut out: Vec<String> = own.to_vec();
    if let Some(c) = rest.filter(|c| c.every) {
        let mut a: Vec<String> = c.apps.iter().filter(|a| !taken.get(a.as_str()).is_some_and(|t| t.1)).cloned().chain(taken.iter().filter(|t| !t.1.1).map(|t| t.0.to_string())).collect::<HashSet<_>>().into_iter().collect();
        a.sort();
        out.extend(a);
        list.push(way(c.id, vec![""]));
    }
    if list.is_empty() { return String::new(); }
    serde_json::json!({ "logLevel": "Error", "bypassLan": true, "proxies": list, "excludes": out }).to_string()
}

pub struct Fyre { child: Child, file: PathBuf, pub with: String, said: Arc<Mutex<String>> }
impl Fyre {
    pub fn start(with: String) -> Res<Fyre> {
        let exe = program().ok_or("ProxiFyre is not here yet.")?;
        if win::process::list().iter().any(|p| p.name.eq_ignore_ascii_case(EXE)) { return Err("ProxiFyre already runs with settings of its own. Stop that one first, or lead it here by hand.".into()); }
        let file = exe.with_file_name("app-config.json");
        std::fs::write(&file, &with)?;
        use crate::win::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let child = Command::new(&exe).arg("--allow-not-admin").current_dir(exe.parent().unwrap()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn();
        let mut child = match child { Ok(c) => c, Err(e) => { let _ = std::fs::remove_file(&file); return Err(e.into()); } };
        let (said, mut out) = (Arc::new(Mutex::new(String::new())), child.stdout.take().unwrap());
        let s = said.clone();
        std::thread::spawn(move || { let mut b = [0u8; 1024]; while let Ok(n @ 1..) = out.read(&mut b) { let mut s = s.lock().unwrap_or_else(|e| e.into_inner()); s.push_str(&String::from_utf8_lossy(&b[..n])); if s.len() > 4096 { let mut cut = s.len() - 2048; while !s.is_char_boundary(cut) { cut += 1; } s.drain(..cut); } } });
        let mut f = Fyre { child, file, with, said };
        std::thread::sleep(Duration::from_millis(1200));
        match f.ended() { Some(why) => Err(why.into()), None => Ok(f) }
    }
    /// Why it does not run any more. None: it runs.
    pub fn ended(&mut self) -> Option<String> {
        self.child.try_wait().ok().flatten()?;
        let s = self.said.lock().unwrap_or_else(|e| e.into_inner());
        Some(s.lines().rev().find(|l| !l.trim().is_empty()).map_or("ProxiFyre stopped without saying why.".into(), |l| format!("ProxiFyre stopped: {}", l.trim())))
    }
}
impl Drop for Fyre { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = std::fs::remove_file(&self.file); } }

/// Other programs that do the same and can be led to the relay by hand.
pub fn others() -> Vec<&'static str> {
    let homes: Vec<PathBuf> = [win::Place::Programs, win::Place::Programs86].into_iter().filter_map(win::folder).collect();
    [("Proxifier", "Proxifier\\Proxifier.exe"), ("ProxyCap", "Proxy Labs\\ProxyCap\\pcapui.exe"), ("ProxiFyre", "ProxiFyre\\ProxiFyre.exe")].into_iter().filter(|(_, p)| homes.iter().any(|h| h.join(p).is_file())).map(|o| o.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gives_each_app_to_one_profile() {
        let set = |a: &[&str]| a.iter().map(|a| a.to_string()).collect::<HashSet<_>>();
        let (a, b, c) = (set(&["x.exe", "y.exe"]), set(&["z.exe", "s.exe"]), set(&["z.exe", "x.exe", "w.exe"]));
        let rules = [Rule { id: "one", every: true, only: true, apps: &a }, Rule { id: "all", every: true, only: false, apps: &b }, Rule { id: "late", every: true, only: true, apps: &c }];
        let v: serde_json::Value = serde_json::from_str(&settings(&rules, 41877, "k", &["me.exe".into()])).unwrap();
        let p = v["proxies"].as_array().unwrap();
        assert_eq!(p.iter().map(|p| (p["username"].as_str().unwrap(), p["appNames"].to_string())).collect::<Vec<_>>(), [("one", r#"["x.exe","y.exe"]"#.to_string()), ("late", r#"["z.exe"]"#.into()), ("all", r#"[""]"#.into())]);
        assert_eq!(v["excludes"].to_string(), r#"["me.exe","s.exe"]"#);
        // Apps of a profile that does not want this stay out of the others too.
        let v: serde_json::Value = serde_json::from_str(&settings(&[Rule { id: "one", every: false, only: true, apps: &a }, Rule { id: "all", every: true, only: false, apps: &set(&[]) }], 1, "k", &[])).unwrap();
        assert_eq!(v["excludes"].to_string(), r#"["x.exe","y.exe"]"#);
        assert_eq!(settings(&[Rule { id: "one", every: false, only: true, apps: &a }], 1, "k", &[]), "");
    }
}
