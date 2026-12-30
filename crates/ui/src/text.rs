// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Numbers as people read them.
pub fn bytes(v: f64) -> String {
    let (mut v, mut i) = (v.max(0.0), 0);
    while v >= 1023.5 && i < 4 { v /= 1024.0; i += 1; }
    let digits = if i == 0 || v >= 99.95 { 0 } else { 1 };
    format!("{v:.digits$} {}", ["B", "KB", "MB", "GB", "TB"][i])
}
pub fn rate(v: f64) -> String { if v < 1.0 { "0 B/s".into() } else { bytes(v) + "/s" } }
pub fn percent(v: f64) -> String { if v < 0.05 { "0%".into() } else if v >= 10.0 { format!("{v:.0}%") } else { format!("{v:.1}%") } }
pub fn degrees(v: f64) -> String { format!("{v:.0}°") }

#[test]
fn reads_well() {
    assert_eq!([bytes(0.0), bytes(1023.0), bytes(1024.0), bytes(2.5 * 1048576.0), bytes(300.0 * 1048576.0)], ["0 B", "1023 B", "1.0 KB", "2.5 MB", "300 MB"]);
    assert_eq!([rate(0.4), percent(0.01), percent(6.44), percent(42.6), degrees(39.6)], ["0 B/s", "0%", "6.4%", "43%", "40°"]);
}
/// What a port is used for.
pub fn port(port: u16, udp: bool) -> String {
    match (port, udp) {
        (443, false) => "HTTPS", (443, true) => "QUIC", (80, false) => "HTTP, not encrypted", (53, _) => "DNS", (853, false) => "DNS, encrypted", (22, false) => "SSH", (123, true) => "Time", (5353, true) => "mDNS",
        (1900, true) => "SSDP", (3478, true) => "STUN", (445, false) => "File sharing", (3389, _) => "Remote desktop", (993 | 587 | 465, false) => "Mail", (5228, false) => "Google push", (137, true) => "NetBIOS",
        (67 | 547, true) => "DHCP", (51820, true) => "WireGuard", (1194, true) => "OpenVPN", (9001, false) => "Tor", (0, _) => "Incoming",
        _ => return format!("{} {port}", if udp { "UDP" } else { "TCP" }),
    }.into()
}
/// A time as the clock on the wall shows it: with seconds, without them, or with the day. `zone` is how far that clock is ahead, in seconds.
pub fn moment(ts: f64, span: f64, zone: i64) -> String {
    let t = ts.floor() as i64 + zone;
    let (day, s) = (t.div_euclid(86400), t.rem_euclid(86400));
    if span <= 3600.0 { return format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60); }
    let clock = format!("{:02}:{:02}", s / 3600, s / 60 % 60);
    if span <= 86400.0 { return clock; }
    // Days since 1970 as day and month, after Howard Hinnant's algorithm.
    let e = (day + 719468).rem_euclid(146097);
    let y = (e - e / 1460 + e / 36524 - e / 146096) / 365;
    let d = e - (365 * y + y / 4 - y / 100);
    let m = (5 * d + 2) / 153;
    format!("{} {}, {clock}", d - (153 * m + 2) / 5 + 1, ["Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "Jan", "Feb"][m as usize])
}
#[test]
fn tells_the_time() {
    assert_eq!([moment(1798260933.4, 300.0, 6 * 3600), moment(1798260933.0, 86400.0, 0), moment(1798260933.0, 1e6, 0), moment(951782400.0, 1e6, 0)], ["10:55:33", "04:55", "26 Dec, 04:55", "29 Feb, 00:00"]);
    assert_eq!([port(443, true), port(8080, false), port(0, false)], ["QUIC", "TCP 8080", "Incoming"]);
}
static ZONE: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
pub fn set_zone(z: i64) { ZONE.store(z, std::sync::atomic::Ordering::Relaxed); }
pub fn zone() -> i64 { ZONE.load(std::sync::atomic::Ordering::Relaxed) }
/// 12:04:59, 12:04, and 26 Dec, 12:04.
pub fn second(ts: f64) -> String { moment(ts, 0.0, zone()) }
pub fn minute(ts: f64) -> String { moment(ts, 86400.0, zone()) }
pub fn day(ts: f64) -> String { moment(ts, 1e9, zone()) }
pub fn when(ts: f64, span: f64) -> String { moment(ts, span, zone()) }
pub fn ago(ts: f64, now: f64) -> String { let s = (now - ts).max(0.0) as i64; if s < 60 { "now".into() } else if s < 3600 { format!("{} min ago", s / 60) } else if s < 86400 { format!("{} h ago", s / 3600) } else { day(ts) } }
pub fn lasting(s: f64) -> String { let s = s.max(0.0) as i64; let (d, h, m) = (s / 86400, s % 86400 / 3600, s % 3600 / 60); if d > 0 { format!("{d}d {h}h") } else if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") } }
/// 12,345
pub fn count(n: u64) -> String { let s = n.to_string(); s.char_indices().flat_map(|(i, c)| (i > 0 && (s.len() - i).is_multiple_of(3)).then_some(',').into_iter().chain([c])).collect() }
#[test]
fn counts_and_lasts() { assert_eq!([count(1), count(1234567), lasting(90061.0), lasting(59.0), ago(100.0, 400.0)], ["1", "1,234,567", "1d 1h", "0m", "5 min ago"]); }
