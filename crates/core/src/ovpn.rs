// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! OpenVPN for chosen apps. The free program of openvpn.net makes the tunnel; it has to be installed by the person.
//! Nothing is sent into it by itself: Windows only gets a way out that it never prefers, and the relay begins its
//! connections at our address inside the tunnel.
use crate::{model::Tunneled, win, Res};
use std::{io::{BufRead, BufReader}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}};

/// Only these lines are taken over. Others can start programs, load files, or send everything through the tunnel.
const KEYS: &[&str] = &["remote", "remote-random", "proto", "port", "resolv-retry", "nobind", "float", "cipher", "data-ciphers", "data-ciphers-fallback", "ncp-ciphers", "auth", "tls-version-min", "tls-version-max", "tls-cipher", "tls-ciphersuites", "remote-cert-tls", "remote-cert-eku", "verify-x509-name", "compress", "comp-lzo", "key-direction", "reneg-sec", "tun-mtu", "mssfix", "fragment", "keepalive", "ping", "ping-restart", "ping-exit", "connect-retry", "connect-timeout", "server-poll-timeout", "explicit-exit-notify", "sndbuf", "rcvbuf"];
const BLOCKS: &[&str] = &["ca", "cert", "key", "tls-auth", "tls-crypt", "tls-crypt-v2", "extra-certs"];

/// Checks an OpenVPN file and keeps what a tunnel needs. Returns it with the server, and whether it wants a name and password.
pub fn clean(text: &str) -> Result<(String, String, bool), String> {
    let (mut out, mut inside, mut server, mut login, mut ca) = (String::from("client\ndev tun\n"), None::<&str>, String::new(), false, false);
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if let Some(b) = inside {
            if line.chars().any(char::is_control) { return Err("This file has characters that do not belong in it.".into()); }
            if line == format!("</{b}>") { inside = None; } else if line.starts_with('<') { return Err(format!("The part <{b}> does not end.")); }
            out += &format!("{line}\n");
            continue;
        }
        if line.is_empty() || line.starts_with(['#', ';']) { continue; }
        if let Some(b) = line.strip_prefix('<').and_then(|l| l.strip_suffix('>')) {
            let Some(b) = BLOCKS.iter().find(|k| **k == b) else { return Err(format!("<{b}> can not be used here.")) };
            ca |= *b == "ca";
            inside = Some(b);
            out += &format!("<{b}>\n");
            continue;
        }
        if line.chars().any(|c| c.is_control() && c != '\t') { return Err("This file has characters that do not belong in it.".into()); }
        let (key, value) = line.split_once(char::is_whitespace).map_or((line, ""), |(k, v)| (k, v.trim()));
        if key == "auth-user-pass" { login = true; continue; }
        if BLOCKS.contains(&key) && value != "[inline]" { return Err(format!("This file needs a second one ({value}). Ask your provider for a file with everything in it.")); }
        if key == "dev" && value.starts_with("tap") { return Err("Only tunnels of the kind \"tun\" can be used for single apps.".into()); }
        if !KEYS.contains(&key) { continue; }
        if key == "remote" && server.is_empty() { server = value.split_whitespace().next().unwrap_or("").into(); }
        out += &format!("{key} {value}\n");
    }
    if inside.is_some() || server.is_empty() || !ca { return Err("This is not a complete OpenVPN file.".into()); }
    Ok((out, server, login))
}

/// Only Program Files, where no ordinary program can put another one in its place.
pub fn program() -> Option<PathBuf> { Some(win::program_files()?.join("OpenVPN").join("bin").join("openvpn.exe")).filter(|p| p.is_file()) }

/// OpenVPN offers only the newer ciphers by itself. A file for an older server names the one that it needs, and without this the two do not agree.
fn ciphers(text: &str) -> Vec<String> {
    const USUAL: &str = "AES-256-GCM:AES-128-GCM:CHACHA20-POLY1305";
    // These OpenVPN only knows with the old part of its library, and it ends at once over one that it does not know.
    const OLD: [&str; 5] = ["BF-CBC", "DES-CBC", "DES-EDE3-CBC", "CAST5-CBC", "SEED-CBC"];
    let word = |k: &str| text.lines().filter_map(|l| l.trim().split_once(char::is_whitespace)).find(|l| l.0 == k).map(|l| l.1.trim().to_uppercase());
    let Some(one) = word("cipher").filter(|c| OLD.contains(&c.as_str()) || ["AES-", "CAMELLIA-", "CHACHA20-POLY1305"].iter().any(|k| c.starts_with(k)) && c.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) else { return vec![] };
    let mut l: Vec<String> = vec![]; if OLD.contains(&one.as_str()) && word("providers").is_none() { l.extend(["--providers", "legacy", "default"].map(String::from)); } if word("data-ciphers").or(word("ncp-ciphers")).is_none() && !USUAL.split(':').any(|u| u == one) { l.extend(["--data-ciphers".into(), format!("{USUAL}:{one}")]); }
    if word("data-ciphers-fallback").is_none() { l.extend(["--data-ciphers-fallback".into(), one]); } l
}

/// How far a line of the log says it is.
fn heard(line: &str, login: bool, t: &mut Tunneled) {
    let line = line.trim_end();
    const STEPS: [(&str, u8, &str); 5] = [("link remote", 20, "Asking the server"), ("TLS: Initial packet", 40, "The server answered"), ("Peer Connection Initiated", 60, "Checked who the server is"), ("PUSH_REPLY", 80, "Got an address"), ("Initialization Sequence Completed", 100, "")];
    if let Some(ip) = line.split_once("PUSH_REPLY").and_then(|r| r.1.split_once("ifconfig ")).and_then(|r| r.1.split([' ', ',', '\'']).next()) { t.ip = ip.into(); }
    if let Some(s) = STEPS.iter().rev().find(|s| line.contains(s.0)) { (t.percent, t.says) = (s.1, s.2.into()); if s.1 == 100 { t.error.clear(); } }
    // A server that asks for no name can only mean that it takes nobody more just now. A moment later it often does.
    if line.contains("AUTH_FAILED") && !login { (t.percent, t.says) = (20, "The server is full, trying again".into()); }
    else if line.contains("AUTH_FAILED") { t.error = "The server did not accept the name or password.".into(); }
    else if line.contains("Access is denied") || line.contains("requires elevation") { t.error = "Windows only lets an administrator start a tunnel.".into(); }
    else if line.contains("Exiting due to fatal error") && t.error.is_empty() { t.error = format!("OpenVPN stopped: {}", t.says); }
    else if t.percent < 100 && (line.contains("ERROR") || line.contains("Cannot") || line.contains("Options error")) { t.says = line.chars().take(200).collect(); }
}

pub struct Ovpn { child: Child, files: [PathBuf; 2], at: Arc<Mutex<Tunneled>>, #[cfg(windows)] end: String }
impl Ovpn {
    pub fn start(dir: &Path, id: &str, text: &str, user: &str, password: &str) -> Res<Ovpn> {
        let exe = program().ok_or("OpenVPN Community is not here yet. OpenVPN Connect can not be used by others.")?;
        let (config, _, asks) = clean(text)?;
        // Without a certificate of our own OpenVPN only begins with a name and a password.
        let login = asks || !config.contains("\n<cert>\n");
        let files = [dir.join(format!("{id}.ovpn")), dir.join(format!("{id}.login"))];
        let mut c = Command::new(exe);
        std::fs::write(&files[0], config)?;
        c.arg("--config").arg(&files[0]).args(["--route-nopull", "--route", "0.0.0.0", "0.0.0.0", "vpn_gateway", "9000", "--script-security", "1", "--auth-nocache", "--auth-retry", if login { "none" } else { "nointeract" }, "--suppress-timestamps", "--verb", "3"]);
        c.args(ciphers(text));
        // It is asked to end by this name, so that it takes its way out of Windows with it.
        #[cfg(windows)] let end = format!("PcPiper-ovpn-{}-{id}-{}", std::process::id(), crate::now()); #[cfg(windows)] c.args(["--service", &end, "0"]);
        if login { std::fs::write(&files[1], format!("{}\n{}\n", user.replace(['\r', '\n'], ""), password.replace(['\r', '\n'], "")))?; c.arg("--auth-user-pass").arg(&files[1]); }
        use crate::win::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let at = Arc::new(Mutex::new(Tunneled { id: id.into(), says: "Starting".into(), ..Default::default() }));
        let child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn();
        let mut child = match child { Ok(c) => c, Err(e) => { for f in &files { let _ = std::fs::remove_file(f); } return Err(e.into()); } };
        let (w, gone, out) = (at.clone(), files.clone(), child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for l in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                let mut w = w.lock().unwrap_or_else(|e| e.into_inner());
                heard(&String::from_utf8_lossy(&l), login, &mut w);
                // It has read the keys by now; they do not stay on the disk.
                if w.percent >= 20 { for f in &gone { let _ = std::fs::remove_file(f); } }
            }
        });
        Ok(Ovpn { child, files, at, #[cfg(windows)] end })
    }
    pub fn state(&mut self) -> Tunneled {
        let mut s = self.at.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if !matches!(self.child.try_wait(), Ok(None)) { s.percent = 0; s.ip.clear(); if s.error.is_empty() { s.error = format!("OpenVPN stopped: {}", s.says); } }
        if s.percent < 100 { s.ip.clear(); }
        s
    }
}
#[cfg(windows)]
fn ask_to_end(o: &Ovpn) -> bool { use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE}}; let n: Vec<u16> = o.end.encode_utf16().chain([0]).collect(); unsafe { let h = OpenEventW(EVENT_MODIFY_STATE, 0, n.as_ptr()); if h.is_null() { return false; } let ok = SetEvent(h) != 0; CloseHandle(h); ok } }
#[cfg(unix)]
fn ask_to_end(o: &Ovpn) -> bool { unsafe { libc::kill(o.child.id() as i32, libc::SIGTERM) == 0 } }
impl Drop for Ovpn { fn drop(&mut self) {
    if matches!(self.child.try_wait(), Ok(None)) && ask_to_end(self) { let t = std::time::Instant::now(); while t.elapsed().as_secs() < 4 && matches!(self.child.try_wait(), Ok(None)) { std::thread::sleep(std::time::Duration::from_millis(50)); } }
    let _ = self.child.kill(); let _ = self.child.wait(); for f in &self.files { let _ = std::fs::remove_file(f); } } }

#[cfg(test)]
mod tests {
    use super::*;
    /// Killed, it would leave its way out in Windows. Only asks this computer, so no tunnel comes up.
    #[test] #[ignore = "needs OpenVPN"]
    fn ends_when_it_is_asked() {
        let d = std::env::temp_dir().join(format!("pcpiper-ovpn-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let key = std::env::var("PCPIPER_CA").map(|p| std::fs::read_to_string(p).unwrap()).unwrap();
        let mut o = Ovpn::start(&d, "a1", &format!("client\ndev tun\nproto udp\nremote 127.0.0.1 9\nremote-cert-tls server\nauth-user-pass\n<ca>\n{key}\n</ca>\n"), "vpn", "vpn").unwrap();
        std::thread::sleep(std::time::Duration::from_secs(2)); println!("{:?}", o.state()); assert!(matches!(o.child.try_wait(), Ok(None)));
        assert!(ask_to_end(&o)); let t = std::time::Instant::now(); while matches!(o.child.try_wait(), Ok(None)) { assert!(t.elapsed().as_secs() < 5); std::thread::sleep(std::time::Duration::from_millis(20)); }
        println!("ended after {:?}: {:?}", t.elapsed(), o.child.try_wait()); drop(o); let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn keeps_only_what_a_tunnel_needs() {
        let file = "# mine\nclient\ndev tun\nremote vpn.x.org 1194 udp\nup C:\\evil.bat\nplugin x.dll\nredirect-gateway def1\nauth-user-pass\ncipher AES-256-GCM\n<ca>\n-----BEGIN\nabc\n</ca>\n";
        let (t, server, login) = clean(file).unwrap();
        assert_eq!((server.as_str(), login), ("vpn.x.org", true));
        assert!(t.contains("cipher AES-256-GCM\n<ca>\n-----BEGIN\nabc\n</ca>\n") && !["evil", "plugin", "redirect", "auth-user"].iter().any(|b| t.contains(b)), "{t}");
        assert!(clean("remote x 1\nca ca.crt\n").unwrap_err().contains("ca.crt"));
        assert!(clean("remote x 1\n<up>\nx\n</up>\n").is_err() && clean("hello").is_err() && clean("remote x\n<ca>\nx").is_err() && clean("remote x\n<ca>\n<connection>\n</ca>").is_err());
    }
    #[test]
    fn older_servers_get_their_cipher() {
        assert_eq!(ciphers("remote x 1\ncipher AES-128-CBC\n"), ["--data-ciphers", "AES-256-GCM:AES-128-GCM:CHACHA20-POLY1305:AES-128-CBC", "--data-ciphers-fallback", "AES-128-CBC"]);
        assert_eq!(ciphers("cipher AES-256-GCM"), ["--data-ciphers-fallback", "AES-256-GCM"]);
        assert_eq!(ciphers("cipher AES-256-CBC\ndata-ciphers AES-256-CBC"), ["--data-ciphers-fallback", "AES-256-CBC"]);
        assert_eq!(ciphers("cipher BF-CBC")[..5], ["--providers", "legacy", "default", "--data-ciphers", "AES-256-GCM:AES-128-GCM:CHACHA20-POLY1305:BF-CBC"]);
        assert!(ciphers("remote x 1").is_empty() && ciphers("cipher MADE-UP").is_empty() && ciphers("cipher none").is_empty() && ciphers("cipher a;b").is_empty());
    }
    #[test]
    fn follows_the_log() {
        let mut t = Tunneled::default();
        heard("UDPv4 link remote: [AF_INET]1.2.3.4:1194", true, &mut t);
        assert_eq!(t.percent, 20);
        heard("PUSH: Received control message: 'PUSH_REPLY,route-gateway 10.8.0.1,ifconfig 10.8.0.6 255.255.255.0,peer-id 1'", true, &mut t);
        assert_eq!((t.percent, t.ip.as_str()), (80, "10.8.0.6"));
        heard("Initialization Sequence Completed", true, &mut t);
        assert_eq!((t.percent, t.error.as_str()), (100, ""));
        let mut full = Tunneled::default(); heard("AUTH: Received control message: AUTH_FAILED", false, &mut full); assert!(full.error.is_empty() && full.says.contains("full"));
        heard("AUTH: Received control message: AUTH_FAILED", true, &mut t);
        assert!(!t.error.is_empty());
    }
}
