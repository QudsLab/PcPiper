// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! WireGuard for chosen apps only. The tunnel itself is made by WireSock, a free program for personal use
//! that brings the signed driver Windows wants for this. It has to be installed by the person.
use crate::{win, Res};
use std::{io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::Duration};

/// Only these lines are taken over. Others can start programs (PostUp) or change which apps are covered.
const KEYS: [(&str, &[&str]); 2] = [("Interface", &["PrivateKey", "Address", "DNS", "MTU", "ListenPort"]), ("Peer", &["PublicKey", "PresharedKey", "AllowedIPs", "Endpoint", "PersistentKeepalive"])];

/// Checks a WireGuard file and keeps what a tunnel needs. Returns it with the address of the server.
pub fn clean(text: &str) -> Result<(String, String), String> {
    let (mut out, mut part, mut endpoint, mut have, mut peers) = (String::new(), None, String::new(), vec![], 0);
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() { continue; }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            part = KEYS.iter().find(|k| k.0.eq_ignore_ascii_case(name.trim()));
            let Some(p) = part else { return Err(format!("[{name}] does not belong in a WireGuard file.")) };
            peers += (p.0 == "Peer") as usize;
            out += &format!("[{}]\n", p.0);
            continue;
        }
        let (Some((key, value)), Some(p)) = (line.split_once('='), part) else { return Err("This is not a WireGuard file.".into()) };
        let (Some(key), value) = (p.1.iter().find(|k| k.eq_ignore_ascii_case(key.trim())), value.trim()) else { continue };
        if value.is_empty() || value.chars().any(char::is_control) { return Err(format!("{key} has no usable value.")); }
        if *key == "Endpoint" { endpoint = value.into(); }
        have.push(*key);
        out += &format!("{key} = {value}\n");
    }
    if let Some(k) = ["PrivateKey", "Address", "PublicKey", "AllowedIPs", "Endpoint"].iter().find(|k| !have.contains(k)) { return Err(format!("{k} is missing in this file.")); }
    if peers != 1 { return Err("Only files with one [Peer] can be used.".into()); }
    Ok((out, endpoint))
}

/// Adds which apps go through the tunnel (`only`) or stay out of it. The part [Peer] is where WireSock looks for it.
pub fn with_apps(profile: &str, only: bool, apps: &[String]) -> Result<String, String> {
    if apps.is_empty() { return if only { Err("Choose at least one app first.".into()) } else { Ok(profile.into()) }; }
    if let Some(a) = apps.iter().find(|a| a.contains([',', '\n', '\r', '#'])) { return Err(format!("“{a}” has a character that WireSock can not read.")); }
    Ok(profile.replace("[Peer]\n", &format!("[Peer]\n{} = {}\n", if only { "AllowedApps" } else { "DisallowedApps" }, apps.join(", "))))
}

/// Where WireSock is. Only Program Files, where no ordinary program can put another one in its place.
pub fn program() -> Option<PathBuf> {
    let home = win::program_files()?;
    ["WireSock VPN Client", "WireSock Secure Connect"].iter().map(|d| home.join(d).join("bin").join("wiresock-client.exe")).find(|p| p.is_file())
}

pub struct Tunnel { child: Child, file: PathBuf, said: Arc<Mutex<String>> }
impl Tunnel {
    pub fn start(dir: &Path, config: &str) -> Res<Tunnel> {
        let exe = program().ok_or("WireSock is not installed.")?;
        if win::process::list().iter().any(|p| p.name.eq_ignore_ascii_case("wiresock-client.exe") || p.name.eq_ignore_ascii_case("wiresock-client-service.exe")) { return Err("WireSock already runs with another tunnel. Turn that one off first.".into()); }
        let file = dir.join("tunnel.conf");
        std::fs::write(&file, config)?;
        use crate::win::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let child = Command::new(exe).args(["run", "-config"]).arg(&file).args(["-log-level", "info"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn();
        let mut child = match child { Ok(c) => c, Err(e) => { let _ = std::fs::remove_file(&file); return Err(e.into()); } };
        let (said, mut out) = (Arc::new(Mutex::new(String::new())), child.stdout.take().unwrap());
        let s = said.clone();
        std::thread::spawn(move || { let mut b = [0u8; 1024]; while let Ok(n @ 1..) = out.read(&mut b) { let mut s = s.lock().unwrap(); s.push_str(&String::from_utf8_lossy(&b[..n])); if s.len() > 4096 { let mut cut = s.len() - 2048; while !s.is_char_boundary(cut) { cut += 1; } s.drain(..cut); } } });
        let mut t = Tunnel { child, file, said };
        std::thread::sleep(Duration::from_millis(1500));
        let ended = t.ended();
        let _ = std::fs::remove_file(&t.file); // it has read the keys by now
        match ended { Some(why) => Err(why.into()), None => Ok(t) }
    }
    /// Why it does not run any more. None: it runs.
    pub fn ended(&mut self) -> Option<String> {
        self.child.try_wait().ok().flatten()?;
        let s = self.said.lock().unwrap();
        Some(s.lines().rev().find(|l| !l.trim().is_empty()).map_or("WireSock stopped without saying why.".into(), |l| format!("WireSock stopped: {}", l.trim())))
    }
}
impl Drop for Tunnel { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = std::fs::remove_file(&self.file); } }

#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &str = "\u{feff}[interface]\r\nPrivateKey = a=\r\nAddress=10.0.0.2/32\r\nPostUp = calc.exe\r\n# note\r\n[Peer]\r\nPublicKey = b=\r\nAllowedIPs = 0.0.0.0/0\r\nEndpoint = vpn.example:51820\r\nAllowedApps = x\r\n";
    #[test]
    fn keeps_only_what_a_tunnel_needs() {
        let (c, e) = clean(GOOD).unwrap();
        assert_eq!(e, "vpn.example:51820");
        assert!(c.contains("PrivateKey = a=\n") && !c.contains("PostUp") && !c.contains("AllowedApps"));
        assert!(clean("hello").is_err() && clean("[Interface]\nAddress = 1").unwrap_err().contains("PrivateKey"));
        assert!(clean(&format!("{GOOD}[Peer]\nPublicKey = c=")).is_err());
    }
    #[test]
    fn apps() {
        let c = clean(GOOD).unwrap().0;
        let two = [r"C:\a b\x.exe".to_string(), r"C:\y.exe".into()];
        assert!(with_apps(&c, true, &two).unwrap().contains("[Peer]\nAllowedApps = C:\\a b\\x.exe, C:\\y.exe\n"));
        assert!(with_apps(&c, false, &two).unwrap().contains("[Peer]\nDisallowedApps = "));
        assert!(with_apps(&c, true, &[]).is_err() && with_apps(&c, false, &[]).unwrap() == c);
        assert!(with_apps(&c, true, &["a\nPostUp = x".into()]).is_err());
    }
}
