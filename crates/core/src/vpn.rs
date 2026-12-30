// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! WireGuard, with the official program of its makers. It makes a network card for the tunnel. For the whole computer
//! Windows sends everything through it and nothing around it, games and calls too. For chosen apps Windows only gets a
//! way that it never prefers, and the relay begins the connections of these apps at our address in the tunnel.
use crate::{win, Res};
use std::{path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};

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

/// The file as WireGuard gets it, and our IPv4 address in the tunnel. `whole`: for everything on this computer.
pub fn config(profile: &str, whole: bool) -> Result<(String, String), String> {
    let values = |key: &str| profile.lines().filter_map(|l| l.split_once(" = ")).filter(|l| l.0 == key).flat_map(|l| l.1.split(',')).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect::<Vec<_>>();
    let ip = values("Address").iter().filter_map(|a| a.split('/').next()?.parse::<std::net::Ipv4Addr>().ok()).next().map(|a| a.to_string()).unwrap_or_default();
    if whole {
        // Nothing may go around the tunnel then, so names have to be asked for inside it too.
        return Ok((if values("DNS").is_empty() { profile.replacen("[Interface]\n", "[Interface]\nDNS = 1.1.1.1, 1.0.0.1\n", 1) } else { profile.into() }, ip));
    }
    if ip.is_empty() { return Err("This file has no IPv4 address, so it can only be used for the whole computer. Take all apps for it.".into()); }
    let l: Vec<&str> = profile.lines().filter(|l| !l.starts_with("DNS = ")).collect();
    Ok(((l.join("\n") + "\n").replacen("[Interface]\n", "[Interface]\nTable = off\n", 1), ip))
}

/// The name of the tunnel and of its network card.
pub const CARD: &str = if cfg!(debug_assertions) { "PcPiperTest" } else { "PcPiper" };
/// Where WireGuard is. Only Program Files, where no ordinary program can put another one in its place.
pub fn program() -> Option<PathBuf> { Some(win::program_files()?.join("WireGuard").join("wireguard.exe")).filter(|p| p.is_file()) }
fn service() -> String { format!("WireGuardTunnel${CARD}") }
fn quiet(exe: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    use crate::win::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    Command::new(exe).args(args).stdin(Stdio::null()).creation_flags(NO_WINDOW).output()
}
fn system(exe: &str, args: &[&str]) -> std::io::Result<std::process::Output> { quiet(&win::fetch::system_folder().join(exe), args) }
/// Only for administrators: the keys lie there for a moment.
fn folder() -> Res<PathBuf> { Ok(win::program_files().ok_or("Windows did not say where programs are.")?.join(if cfg!(debug_assertions) { "PcPiperTest" } else { "PcPiper" }).join("tunnel")) }
/// A tunnel that was left behind, by a crash or when the computer was turned off, may not hold the internet back.
pub fn sweep() {
    if !win::fetch::has_service(&service()) { return; }
    if let Some(exe) = program() { let _ = quiet(&exe, &["/uninstalltunnelservice", CARD]); }
    let until = Instant::now() + Duration::from_secs(8);
    while win::fetch::has_service(&service()) && Instant::now() < until { std::thread::sleep(Duration::from_millis(150)); }
}
/// What `wg show … dump` says about the one peer: when it last answered, as unix seconds.
fn answered(dump: &str) -> i64 { dump.lines().nth(1).and_then(|l| l.split('\t').nth(4)).and_then(|n| n.trim().parse().ok()).unwrap_or(0) }
/// The last thing WireGuard said that went wrong, without its time.
fn wrong(log: &str) -> Option<String> { let mark = format!("[{CARD}] "); log.lines().rev().take(60).filter_map(|l| l.split_once(&mark)).map(|l| l.1.trim()).find(|l| ["nable to", "rror", "ailed", "nvalid"].iter().any(|w| l.contains(w))).map(|l| l.chars().take(160).collect()) }

pub struct Tunnel { exe: PathBuf, /** What it was started with. */ pub with: String, pub ip: String, pub whole: bool, heard: Option<(Instant, i64)> }
impl Tunnel {
    pub fn start(profile: &str, whole: bool) -> Res<Tunnel> {
        let exe = program().ok_or("WireGuard is not here yet.")?;
        if !win::process::me().1 { return Err("Windows only lets an administrator start a tunnel.".into()); }
        let (with, ip) = config(profile, whole)?;
        sweep();
        let dir = folder()?;
        std::fs::create_dir_all(&dir)?;
        // The system and administrators, by their numbers: their names are other ones in each language.
        if !system("icacls.exe", &[&dir.to_string_lossy(), "/inheritance:r", "/grant:r", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F"])?.status.success() { return Err("The folder for the keys could not be closed for others.".into()); }
        let file = dir.join(format!("{CARD}.conf"));
        std::fs::write(&file, &with)?;
        let t = Tunnel { exe, with, ip, whole, heard: None };
        let r = t.up(&file);
        let _ = std::fs::remove_file(&file); // it has read the keys by now
        r.map(|_| t)
    }
    fn up(&self, file: &Path) -> Res<()> {
        let o = quiet(&self.exe, &["/installtunnelservice", &file.to_string_lossy()])?;
        let why = || quiet(&self.exe, &["/dumplog"]).ok().and_then(|o| wrong(&String::from_utf8_lossy(&o.stdout))).map_or(String::new(), |w| format!(" It says: {w}"));
        if !o.status.success() { return Err(format!("WireGuard could not start this file.{}", why()).into()); }
        // It is only for now, never at the next start of the computer.
        let _ = system("sc.exe", &["config", &service(), "start=", "demand"]);
        let until = Instant::now() + Duration::from_secs(12);
        loop {
            if win::lan::cards().iter().any(|c| c.0 == CARD && (c.2.is_some() || self.ip.is_empty())) { break; }
            if !win::fetch::has_service(&service()) || Instant::now() > until { return Err(format!("WireGuard did not make the tunnel.{}", why()).into()); }
            std::thread::sleep(Duration::from_millis(150));
        }
        if !self.whole {
            let o = system("netsh.exe", &["interface", "ipv4", "add", "route", "prefix=0.0.0.0/0", &format!("interface={CARD}"), "metric=9000", "store=active"])?;
            if !o.status.success() { return Err("Windows did not take the way through the tunnel.".into()); }
        }
        Ok(())
    }
    /// When the server last answered, as unix seconds. 0: not yet.
    pub fn answered(&mut self) -> i64 {
        if let Some((_, n)) = self.heard.filter(|h| h.0.elapsed() < Duration::from_secs(2)) { return n; }
        let n = quiet(&self.exe.with_file_name("wg.exe"), &["show", CARD, "dump"]).map_or(0, |o| answered(&String::from_utf8_lossy(&o.stdout)));
        self.heard = Some((Instant::now(), n)); n
    }
    /// Why it does not run any more. None: it runs.
    pub fn ended(&mut self) -> Option<String> {
        if win::fetch::has_service(&service()) && win::lan::cards().iter().any(|c| c.0 == CARD) { return None; }
        Some("WireGuard stopped. Connect it again.".into())
    }
}
impl Drop for Tunnel { fn drop(&mut self) { sweep(); } }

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
    fn for_everything_or_for_some() {
        let c = clean(GOOD).unwrap().0;
        let (all, ip) = config(&c, true).unwrap();
        assert!(ip == "10.0.0.2" && all.starts_with("[Interface]\nDNS = 1.1.1.1") && !all.contains("Table"), "{all}");
        let own = clean(&GOOD.replace("Address=", "DNS = 10.9.9.9\r\nAddress = fd00::2/128, ")).unwrap().0;
        assert!(config(&own, true).unwrap().0.matches("DNS").count() == 1);
        let (some, ip) = config(&own, false).unwrap();
        assert!(ip == "10.0.0.2" && some.starts_with("[Interface]\nTable = off\n") && !some.contains("DNS") && some.contains("[Peer]\nPublicKey = b=\n"), "{some}");
        let six = clean(&GOOD.replace("10.0.0.2/32", "fd00::2/128")).unwrap().0;
        assert!(config(&six, false).is_err() && config(&six, true).is_ok());
    }
    #[test]
    fn reads_what_wireguard_says() {
        assert_eq!(answered("priv\tpub\t51820\toff\npeer\t(none)\t1.2.3.4:51820\t0.0.0.0/0\t1700000000\t92\t180\t25\n"), 1700000000);
        assert_eq!(answered("priv\tpub\t51820\toff\npeer\t(none)\t1.2.3.4:51820\t0.0.0.0/0\t0\t0\t0\toff"), 0);
        assert_eq!(answered(""), 0);
        assert_eq!(wrong(&format!("2026-12-31 [TUN] [{CARD}] Starting\n2026-12-31 [TUN] [{CARD}] Unable to resolve one or more DNS hostname endpoints\n2026-12-31 [TUN] [{CARD}] Shutting down\n")).unwrap(), "Unable to resolve one or more DNS hostname endpoints");
    }
}
