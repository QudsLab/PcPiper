// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What a device of the own network tells about itself, and what kind of device it may be. Nobody is asked before the person
//! presses a button for it, and nothing leaves the own network.
use crate::model::{Device, Told};
use std::{collections::HashMap, io::{Read, Write}, net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket}, sync::Mutex, time::{Duration, Instant}};

/// Doors that say what a device is good for.
pub const DOORS: [u16; 24] = [21, 22, 23, 53, 80, 139, 443, 445, 515, 554, 631, 1883, 3389, 5000, 5900, 7000, 8000, 8008, 8080, 8123, 8443, 9100, 32400, 62078];

/// Tidy enough to be shown: a device can send anything.
fn clean(s: &str) -> String { let s = s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&"); s.chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().to_string() }
fn tag(xml: &str, name: &str) -> String { xml.split_once(&format!("<{name}>")).and_then(|(_, r)| r.split_once(&format!("</{name}>"))).map_or(String::new(), |(v, _)| clean(v)) }
/// The page where a device describes itself. Only one on the very device that sent the address is opened.
fn page_of(answer: &str, from: Ipv4Addr) -> Option<(SocketAddrV4, String)> {
    let at = answer.lines().find_map(|l| { let (k, v) = l.split_once(':')?; k.trim().eq_ignore_ascii_case("location").then(|| v.trim().to_string()) })?; let rest = at.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, "")); let (ip, port) = host.split_once(':').unwrap_or((host, "80")); let ip: Ipv4Addr = ip.parse().ok()?;
    (ip == from && path.len() < 300 && path.chars().all(|c| c.is_ascii_graphic())).then_some((SocketAddrV4::new(ip, port.parse().ok()?), format!("/{path}")))
}
fn fetch(at: SocketAddrV4, path: &str) -> Option<String> {
    let mut s = TcpStream::connect_timeout(&SocketAddr::V4(at), Duration::from_secs(2)).ok()?; s.set_read_timeout(Some(Duration::from_secs(2))).ok()?; s.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    s.write_all(format!("GET {path} HTTP/1.0\r\nHost: {at}\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let (mut all, mut b, end) = (vec![], [0u8; 4096], Instant::now() + Duration::from_secs(4)); while all.len() < 64 * 1024 && Instant::now() < end { match s.read(&mut b) { Ok(0) | Err(_) => break, Ok(n) => all.extend_from_slice(&b[..n]) } }
    Some(String::from_utf8_lossy(&all).into())
}
fn card(xml: &str) -> Told { Told { name: tag(xml, "friendlyName"), maker: tag(xml, "manufacturer"), model: tag(xml, "modelName"), about: tag(xml, "modelDescription"), ..Default::default() } }

/// Calls into the own network, and hears who says what it is. Takes about four seconds.
pub fn call(ours: &[Ipv4Addr]) -> HashMap<Ipv4Addr, Told> {
    let found = Mutex::new(HashMap::<Ipv4Addr, Told>::new());
    std::thread::scope(|s| for ip in ours { let found = &found; s.spawn(move || {
        let Ok(u) = UdpSocket::bind((*ip, 0)) else { return }; let _ = u.set_read_timeout(Some(Duration::from_millis(300)));
        for what in ["upnp:rootdevice", "ssdp:all"] { let _ = u.send_to(format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {what}\r\n\r\n").as_bytes(), "239.255.255.250:1900"); }
        let (mut pages, mut b, end) = (HashMap::new(), [0u8; 2048], Instant::now() + Duration::from_millis(3200));
        while Instant::now() < end { if let Ok((n, SocketAddr::V4(from))) = u.recv_from(&mut b) { if from.ip().is_private() && pages.len() < 64 { if let Some(p) = page_of(&String::from_utf8_lossy(&b[..n]), *from.ip()) { pages.entry(*from.ip()).or_insert(p); } } } }
        std::thread::scope(|s| for (ip, (at, path)) in pages { s.spawn(move || { if let Some(t) = fetch(at, &path) { let c = card(&t); if c != Told::default() { found.lock().unwrap_or_else(|e| e.into_inner()).insert(ip, c); } } }); });
    }); });
    found.into_inner().unwrap_or_else(|e| e.into_inner())
}

/// The name that Windows computers and shared drives give to anybody who asks.
pub fn windows_name(ip: Ipv4Addr) -> Option<String> {
    let u = UdpSocket::bind("0.0.0.0:0").ok()?; u.set_read_timeout(Some(Duration::from_millis(800))).ok()?;
    let mut q = vec![0x50, 0x50, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0x20, b'C', b'K']; q.extend([b'A'; 30]); q.extend([0, 0, 0x21, 0, 1]);
    u.send_to(&q, (ip, 137)).ok()?; let mut b = [0u8; 1024]; let (n, from) = u.recv_from(&mut b).ok()?; if from.ip() != ip { return None; } names(&b[..n])
}
fn names(b: &[u8]) -> Option<String> {
    let n = *b.get(56)? as usize; (0..n).find_map(|i| { let e = b.get(57 + i * 18..57 + i * 18 + 18)?; let group = e[16] & 0x80 != 0; (e[15] == 0 && !group).then(|| clean(&String::from_utf8_lossy(&e[..15]))) }).filter(|s| !s.is_empty())
}

/// Which of the doors are open. Each is only opened and closed again.
pub fn doors(ip: Ipv4Addr) -> Vec<u16> {
    let open = Mutex::new(vec![]); std::thread::scope(|s| for p in DOORS { let open = &open; s.spawn(move || if TcpStream::connect_timeout(&(ip, p).into(), Duration::from_millis(900)).is_ok() { open.lock().unwrap_or_else(|e| e.into_inner()).push(p); }); });
    let mut l = open.into_inner().unwrap_or_else(|e| e.into_inner()); l.sort_unstable(); l
}

/// What it looks like, or nothing when that would be a guess in the dark.
pub fn kind(d: &Device) -> &'static str {
    if d.router { return "router"; }
    let t = &d.told; let words = format!(" {} {} {} {} {} ", d.name, t.name, t.maker, t.model, t.about).to_lowercase(); let has = |l: &[&str]| l.iter().any(|w| words.contains(w)); let open = |p: u16| t.doors.contains(&p);
    if has(&["printer", "laserjet", "deskjet", "officejet", "epson", "brother", "pixma"]) || open(9100) || open(515) { return "printer"; }
    if has(&["playstation", "xbox", "nintendo", "steamdeck"]) { return "game"; }
    if has(&["camera", "ipcam", "hikvision", "dahua", "reolink", "doorbell"]) || open(554) { return "camera"; }
    if has(&["bravia", "chromecast", "roku", "webos", "smarttv", "smart-tv", "television", "firetv", "appletv", "apple-tv", " tv", "tv ", "-tv", "[tv]"]) { return "tv"; }
    if has(&["sonos", "homepod", "speaker", "soundbar", " echo"]) { return "speaker"; }
    if has(&["synology", "qnap", "diskstation", "truenas", "storage", "readynas", " nas ", "-nas"]) || open(32400) { return "storage"; }
    if has(&["iphone", "ipad", "android", "galaxy", "pixel", "redmi", "xiaomi", "oneplus", "phone", "huawei-p", "oppo", "vivo", "realme"]) || open(62078) { return "phone"; }
    if has(&["shelly", "tasmota", "esp_", "esp-", "tuya", "philips hue", "bulb", "sensor", "thermostat"]) || open(8123) || open(1883) { return "home"; }
    if has(&["desktop-", "laptop", "macbook", "imac", "-pc", "thinkpad", "computer", "workstation", "ubuntu", "raspberry"]) || open(3389) || open(445) || open(5900) { return "computer"; }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_devices_say() {
        let me = Ipv4Addr::new(192, 168, 0, 9); let say = |at: &str| format!("HTTP/1.1 200 OK\r\nST: upnp:rootdevice\r\nLocation: {at}\r\n\r\n");
        assert_eq!(page_of(&say("http://192.168.0.9:8060/dial/dd.xml"), me), Some((SocketAddrV4::new(me, 8060), "/dial/dd.xml".into())));
        assert_eq!((page_of(&say("http://192.168.0.7/x"), me), page_of(&say("https://example.com/x"), me), page_of("", me)), (None, None, None), "nobody sends us somewhere else");
        let c = card("<root><device><friendlyName>Living room &amp; bar</friendlyName><manufacturer>Example\n</manufacturer><modelName>One</modelName></device></root>"); assert_eq!((c.name.as_str(), c.maker.as_str(), c.model.as_str(), c.about.as_str()), ("Living room & bar", "Example", "One", ""));
        let mut b = vec![0u8; 56]; b.push(2); b.extend(b"WORKGROUP      \0\x84\0"); b.extend(b"OFFICE-PC      \0\x04\0"); assert_eq!(names(&b).as_deref(), Some("OFFICE-PC")); assert_eq!((names(&b[..60]), names(&[])), (None, None));
    }
    #[test]
    fn guesses_only_with_a_reason() {
        let d = |name: &str, doors: &[u16]| Device { name: name.into(), told: Told { doors: doors.to_vec(), ..Default::default() }, ..Default::default() };
        for (n, p, k) in [("DESKTOP-4F2", &[][..], "computer"), ("Alex-iPhone", &[], "phone"), ("", &[9100], "printer"), ("", &[80], ""), ("diskstation", &[445, 5000], "storage"), ("x", &[445], "computer")] { assert_eq!(kind(&d(n, p)), k, "{n}"); }
        assert_eq!(kind(&Device { router: true, name: "iphone".into(), ..Default::default() }), "router");
    }
    #[test]
    fn finds_open_doors() { assert!(doors(Ipv4Addr::LOCALHOST).iter().all(|p| DOORS.contains(p))); }
}
