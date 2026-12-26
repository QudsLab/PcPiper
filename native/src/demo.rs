//! Example numbers instead of those of this computer, for pictures and for looking at every state. Only in test builds, with PCPIPER_DEMO set.
use std::{collections::HashMap, sync::Mutex, time::{SystemTime, UNIX_EPOCH}};
use whoisthere_core::model::*;

pub fn wanted() -> bool { static W: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *W.get_or_init(|| std::env::var_os("PCPIPER_DEMO").is_some()) }
const MB: f64 = 1048576.0;
/// Name, program, server, country, port, UDP, received and sent for each second in KB.
const ALL: [(&str, &str, &str, &str, u16, bool, f64, f64); 16] = [
    ("Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", "video.example.com", "US", 443, true, 1900.0, 60.0), ("Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", "cdn.example.net", "DE", 443, false, 340.0, 9.0),
    ("Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", "maps.example.org", "NL", 443, true, 210.0, 14.0), ("Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", "news.example.co.uk", "GB", 443, false, 90.0, 6.0),
    ("Docker Desktop", r"D:\Dev\Docker\App\frontend\Docker Desktop.exe", "registry.example.io", "US", 443, false, 820.0, 16.0), ("Docker Desktop", r"D:\Dev\Docker\App\frontend\Docker Desktop.exe", "mirror.example.jp", "JP", 443, false, 260.0, 10.0),
    ("Windows Explorer", r"C:\Windows\explorer.exe", "192.168.0.2", "LAN", 445, false, 410.0, 130.0), ("Python", r"D:\Python\Python314\python.exe", "data.example.br", "BR", 443, false, 30.0, 210.0),
    ("Visual Studio Code", r"D:\Dev\VSCode\App\Code.exe", "updates.example.dev", "IE", 443, false, 160.0, 12.0), ("Blender", r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe", "assets.example.au", "AU", 443, false, 140.0, 8.0),
    ("Firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe", "docs.example.org", "SE", 443, false, 120.0, 11.0), ("Firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe", "forum.example.fr", "FR", 443, false, 38.0, 7.0),
    ("Firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe", "old.example.com", "US", 80, false, 22.0, 3.0), ("Node.js", r"D:\Dev\Toolchains\node\node.exe", "api.example.sg", "SG", 443, false, 44.0, 96.0),
    ("Microsoft Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", "start.example.in", "IN", 443, true, 34.0, 5.0), ("Windows service", "", "resolver.example.net", "CH", 53, true, 2.0, 2.0),
];
fn noise(t: f64, seed: f64) -> f64 { let at = |i: f64| { let x = ((i + seed * 991.0) * 127.1).sin() * 43758.5453; x - x.floor() }; let (i, f) = (t.floor(), t.fract()); let u = f * f * (3.0 - 2.0 * f); at(i) * (1.0 - u) + at(i + 1.0) * u }
fn hump(t: f64, every: f64, seed: f64) -> f64 { (noise(t / every, seed) - 0.42).max(0.0) / 0.58 }
fn point(ts: f64) -> Point {
    let t = ts % 1e6;
    let cpu = 11.0 + 16.0 * noise(t / 9.0, 4.0) + 30.0 * hump(t, 29.0, 3.0);
    Point { ts, cpu, cpu_max: cpu * 1.2, ram: 18.4e9, gpu: 14.0 + 38.0 * hump(t, 23.0, 9.0), read: (0.2 + 9.0 * hump(t, 21.0, 31.0)) * MB, write: (0.4 + 4.0 * hump(t, 27.0, 33.0)) * MB, rx: (0.35 + 3.6 * hump(t, 17.0, 1.0) + 1.5 * hump(t, 7.0, 2.0) * noise(t / 3.0, 13.0) + 0.4 * noise(t / 2.0, 14.0)) * MB, tx: (0.16 + 1.15 * hump(t, 14.0, 15.0) + 0.35 * noise(t / 4.0, 16.0)) * MB, idle: false }
}
static SET: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
/// None: nothing made up for this question.
pub fn answer(q: &Request) -> Option<Reply> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
    let line = |from: f64, to: f64, step: f64| (0..((to - from) / step) as usize).map(|i| point(((from / step).ceil() + i as f64) * step)).collect::<Vec<_>>();
    Some(match q {
        Request::Now => Reply::Now(shot(now)),
        Request::Live { after, .. } => { let from = after.max(now - 600.0); Reply::History(History { from: from as i64, to: now.ceil() as i64, step: 5, points: line(from + 0.01, now, 0.5) }) }
        Request::Fine { from, to } => Reply::History(History { from: *from as i64, to: *to as i64, step: 5, points: line(*from, to.min(now), 5.0) }),
        Request::History { secs, .. } => { let step = (secs / 300).max(60); Reply::History(History { from: now as i64 - secs, to: now as i64, step, points: line(now - *secs as f64, now, step as f64) }) }
        Request::Talks { from, to, app } => Reply::Talks(ALL.iter().filter(|a| app.as_ref().is_none_or(|k| *k == a.1.to_lowercase())).map(|a| Talk { app: a.1.to_lowercase(), title: a.0.into(), path: a.1.into(), remote: a.2.into(), ip: if a.3 == "LAN" { a.2.into() } else { format!("203.0.113.{}", a.4 % 90 + a.2.len() as u16) }, country: a.3.into(), port: a.4, udp: a.5, rx: a.6 * 600.0 * (to - from) as f64, tx: a.7 * 600.0 * (to - from) as f64, first: from + 40, last: to - (a.6 as i64 * 7919) % (to - from).max(1) }).collect()),
        Request::Waves { lines, .. } => Reply::Waves(ALL.iter().enumerate().map(|(i, a)| (if *lines { format!("{}\n{}", a.1.to_lowercase(), a.2) } else { a.1.to_lowercase() }, (0..40).map(|k| { let t = (now + k as f64 * 3.0) / 3.0 % 1e6; [(a.6 * (0.12 + 1.5 * hump(t, 3.0, i as f64))) as f32, (a.7 * (0.2 + 1.3 * hump(t, 4.0, i as f64 + 50.0))) as f32] }).collect())).collect()),
        Request::Events { .. } => Reply::Events([("Microsoft Edge", EventKind::Blocked, 60.0, "start.example.in"), ("Node.js", EventKind::FirstNetwork, 190.0, ""), ("Python", EventKind::PortOpened, 9000.0, "8000"), ("Firefox", EventKind::ProgramChanged, 50000.0, "149.0"), ("Blender", EventKind::FirstNetwork, 200000.0, "")].into_iter().enumerate().map(|(i, (t, kind, ago, d))| { let path = ALL.iter().find(|a| a.0 == t).map_or("", |a| a.1); Event { id: 9 - i as i64, ts: (now - ago) as i64, kind, app: path.to_lowercase(), title: t.into(), path: path.into(), detail: d.into() } }).collect()),
        Request::Apps { .. } => Reply::Apps(shot(now - 77.0).procs.iter().filter(|p| p.parent == 1).map(|p| AppUse { app: p.app.clone(), title: p.title.clone(), path: p.path.clone(), cpu: p.cpu * 1.7, ram: p.ram as f64 * 2.0, gpu: p.gpu, read: p.read, write: p.write, rx: p.rx, tx: p.tx }).collect()),
        Request::About { app } => { let a = ALL.iter().find(|a| a.1.to_lowercase() == *app)?; Reply::About(About { app: app.clone(), title: a.0.into(), path: a.1.into(), publisher: "Example Software Ltd".into(), version: "12.4.1".into(), first_net: Some(now as i64 - 8_000_000) }) }
        Request::Wall => Reply::Wall(WallState { ready: true, apps: ["Microsoft Edge", "Python"].iter().enumerate().map(|(i, t)| { let a = ALL.iter().find(|a| a.0 == *t).unwrap(); BlockedApp { app: a.1.to_lowercase(), title: a.0.into(), path: a.1.into(), since: now as i64 - 90000, tries: 14 - 14 * i as i64, last: Some(now as i64 - 60), remote: a.2.into(), ..Default::default() } }).collect(), ..Default::default() }),
        Request::Block { .. } | Request::AskFirst { .. } | Request::Pause { .. } | Request::FindDevices | Request::VpnApps { .. } => Reply::Done,
        Request::Devices => Reply::Devices(Devices { looking: false, me: vec!["192.168.0.10".into()], all: [("192.168.0.1", "", true, false, 5), ("192.168.0.2", "storage", false, false, 9), ("192.168.0.7", "phone", false, true, 30), ("192.168.0.12", "", false, false, 40), ("192.168.0.15", "printer", false, false, 9000)].into_iter().enumerate().map(|(i, (ip, n, router, new, ago))| Device { mac: format!("{}-00-5E-00-53-0{i}", if n == "phone" { "A2" } else { "00" }), ip: ip.into(), name: n.into(), first: now as i64 - 3_000_000, last: now as i64 - ago, router, new }).collect() }),
        Request::Vpn => Reply::Vpn(serde_json::from_value(serde_json::json!({ "program": true, "error": "", "all": [{ "id": "w1", "name": "Home server", "server": "vpn.example.net:51820", "on": false, "only": true, "apps": [], "address": "10.0.0.2", "dns": "" }] })).unwrap_or_default()),
        Request::Setting { key } => Reply::Setting(SET.lock().unwrap().get_or_insert_default().get(key).cloned().or_else(|| std::env::var(format!("PCPIPER_DEMO_{}", key.to_uppercase())).ok())),
        Request::Set { key, value } => { SET.lock().unwrap().get_or_insert_default().insert(key.clone(), value.clone()); Reply::Done }
        _ => return None,
    })
}
fn shot(now: f64) -> Snapshot {
    let p = point(now); let t = now % 1e6; let mut procs = vec![]; let mut seen = std::collections::HashSet::new();
    for (i, a) in ALL.iter().enumerate() {
        if !seen.insert(a.0) { continue; } let exe = a.1.rsplit('\\').next().filter(|e| !e.is_empty()).unwrap_or("svchost.exe"); let many = [7, 0, 0, 0, 5, 0, 1, 2, 9, 1, 6, 0, 0, 3, 4, 1][i].max(1);
        for k in 0..many { let f = 1.0 / (k as f64 + 1.0); let on = noise(t / 5.0 + k as f64, i as f64); procs.push(Proc { pid: 1200 + (i * 40 + k) as u32 * 4, parent: if k == 0 { 1 } else { 1200 + (i * 40) as u32 * 4 }, created: ((now - 9000.0 - i as f64 * 700.0 + 11644473600.0) as i64 / 100 * 100) * 10_000_000, name: exe.into(), app: a.1.to_lowercase(), title: a.0.into(), path: a.1.into(), cpu: on * f * [6.0, 2.5, 4.0][i % 3], ram: ((90.0 + 700.0 * f * (1.0 + (i % 5) as f64 / 3.0)) * MB) as u64, gpu: if i % 4 == 0 { on * f * 9.0 } else { 0.0 }, gpu_ram: ((40 + i * 21) as f64 * f * MB) as u64, read: on * f * 0.4 * MB * (i % 3) as f64, write: on * f * 0.3 * MB, rx: a.6 * 600.0 * on * f, tx: a.7 * 600.0 * on * f, threads: 24, handles: 610 }); }
    }
    let conns = ALL.iter().map(|a| { let p = procs.iter().find(|p| p.title == a.0).unwrap(); Conn { pid: p.pid, app: p.app.clone(), title: a.0.into(), udp: a.5, local: "192.168.0.10:50112".into(), remote: if a.3 == "LAN" { a.2.into() } else { format!("203.0.113.{}", a.4 % 90 + a.2.len() as u16) }, remote_port: a.4, host: Some(a.2.into()), country: a.3.into(), state: "Connected".into(), rx: 0, tx: 0 } }).collect();
    let gb = 1u64 << 30; let v = |n: &str, l: &str, used: u64, total: u64, d: u32| Volume { name: n.into(), label: l.into(), format: "NTFS".into(), used: used * gb, total: total * gb, disk: Some(d) };
    Snapshot { ts: now as i64, traffic: Traffic::On, procs, conns, volumes: vec![v("C:", "System", 171, 237, 0), v("D:", "Work", 402, 465, 1), v("E:", "Archive", 610, 1200, 2), v("F:", "Media", 330, 663, 2)],
        host: Host { cpu: p.cpu, cores: (0..16).map(|i| (p.cpu * 0.5 + 60.0 * hump(t, 5.0, 60.0 + i as f64)).min(100.0)).collect(), ram_used: 18_400_000_000, ram_total: 34_359_738_368, gpu: Some(p.gpu), gpu_ram: 3 << 30, read: p.read, write: p.write, rx: p.rx, tx: p.tx, up_secs: 190_000, cards: vec![Card { name: "Example Graphics 12 GB".into(), load: Some(p.gpu), ram_used: 3 << 30, ram_total: 12 << 30, heat: Some(52.0 + 6.0 * noise(t / 20.0, 80.0)), watts: Some(60.0 + 70.0 * hump(t, 23.0, 9.0)), fan: Some(34.0), ..Default::default() }], heat: vec![Heat { name: "Example SSD 500".into(), heat: 41.0 }],
            disks: vec![Drive { number: 0, name: "Example SSD 250".into(), solid: Some(true), read: p.read * 0.6, write: p.write * 0.5, busy: 9.0, heat: Some(38.0), ..Default::default() }, Drive { number: 1, name: "Example SSD 500".into(), solid: Some(true), read: p.read * 0.4, write: p.write * 0.5, busy: 14.0, heat: Some(41.0), ..Default::default() }, Drive { number: 2, name: "Example Disk 2 TB".into(), solid: Some(false), busy: 0.0, ..Default::default() }], ..Default::default() } }
}
/// A made up drive: name, size in GB, kind, what is in it.
struct F(&'static str, f64, usize, &'static [F]);
const DRIVE: F = F("D:", 402.0, 3, &[F("Games", 148.0, 0, &[F("SteamLibrary", 131.0, 0, &[F("steamapps", 131.0, 0, &[F("Space Trader", 72.0, 0, &[]), F("Rally 26", 41.0, 1, &[]), F("Chess", 18.0, 3, &[])])]), F("Old", 17.0, 4, &[])]), F("Dev", 118.0, 3, &[F("Docker", 61.0, 4, &[F("docker_data.vhdx", 61.0, 4, &[])]), F("Repos", 34.0, 3, &[F("website", 19.0, 3, &[F("node_modules", 14.0, 3, &[]), F("dist", 5.0, 3, &[])]), F("tools", 15.0, 3, &[])]), F("Toolchains", 23.0, 3, &[F(".rustup", 14.0, 3, &[]), F(".cargo", 9.0, 3, &[])])]), F("Media", 96.0, 1, &[F("holiday.mp4", 38.0, 1, &[]), F("Recordings", 33.0, 1, &[F("talk 1.mkv", 18.0, 1, &[]), F("talk 2.mkv", 15.0, 1, &[])]), F("Pictures", 16.0, 2, &[]), F("Music", 9.0, 5, &[])]), F("Backup", 32.0, 4, &[F("january.zip", 20.0, 4, &[]), F("linux.iso", 5.0, 4, &[]), F("mail.pst", 7.0, 6, &[])]), F("pagefile.sys", 8.0, 0, &[])]);
fn all() -> Vec<(&'static F, Vec<u32>)> { fn walk(f: &'static F, way: Vec<u32>, out: &mut Vec<(&'static F, Vec<u32>)>) { let me = out.len() as u32; let mut w = way; w.push(me); out.push((f, w.clone())); for k in f.3 { walk(k, w.clone(), out); } } let mut o = vec![]; walk(&DRIVE, vec![], &mut o); o }
fn number(f: &'static F) -> Option<u32> { if f.0.contains('.') && !f.0.starts_with('.') { None } else { all().iter().position(|a| std::ptr::eq(a.0, f)).map(|i| i as u32) } }
fn files(f: &F) -> u64 { 1 + (f.1 * 310.0) as u64 }
fn piece(f: &'static F) -> Value { let big = f.3.iter().map(|k| k.1).sum::<f64>(); let mut k: Vec<Value> = f.3.iter().map(piece).collect(); if !f.3.is_empty() && f.1 - big > 0.4 { k.push(json!({ "i": null, "n": "", "s": (f.1 - big) * 1e9, "f": 0, "t": 0, "m": 214, "k": [] })); } json!({ "i": number(f), "n": f.0, "s": f.1 * 1e9, "f": files(f), "t": f.2, "m": 0, "k": k }) }
fn disk(v: &Value, now: f64) -> Value {
    let state = || json!({ "shown": { "root": "D:", "done": true, "files": 412_806, "bytes": 402e9, "closed": 3, "millis": 5200, "when": now - 8000.0 }, "fresh": null });
    let look = |i: u64| { let l = all(); let (f, way) = &l[i as usize]; let mut kinds = [0.0; 7]; fn add(f: &F, k: &mut [f64; 7]) { if f.3.is_empty() { k[f.2] += f.1 * 1e9; } for x in f.3 { add(x, k); } } add(f, &mut kinds); let at = |w: &[u32]| w.iter().map(|i| l[*i as usize].0.0).collect::<Vec<_>>().join("\\");
        let mut big: Vec<Value> = l.iter().filter(|a| a.0.0.contains('.') && !a.0.0.starts_with('.') && a.1.starts_with(way)).map(|a| { let up = &a.1[..a.1.len() - 1]; json!([up.last(), a.0.0, at(up), a.0.1 * 1e9, a.0.2]) }).collect(); big.sort_by(|a, b| b[3].as_f64().unwrap().total_cmp(&a[3].as_f64().unwrap()));
        json!({ "path": way.iter().map(|i| json!([i, l[*i as usize].0.0])).collect::<Vec<_>>(), "tree": piece(f), "kinds": kinds, "largest": big, "endings": [["mp4", 71e9, 214, 1], ["vhdx", 61e9, 1, 4], ["dll", 44e9, 9120, 3], ["js", 21e9, 181_004, 3], ["zip", 20e9, 38, 4], ["jpg", 12e9, 8_410, 2], ["flac", 9e9, 420, 5]] }) };
    if let Some(s) = v.as_str() { return match s { "Saved" => json!([["D:", now - 8000.0]]), "State" => json!({ "shown": null, "fresh": null }), "Programs" => json!(ALL.iter().filter(|a| !a.1.is_empty()).map(|a| json!({ "app": a.1.to_lowercase(), "title": a.0, "path": a.1, "kind": if ["Google Chrome", "Firefox", "Microsoft Edge"].contains(&a.0) { "browser" } else { "other" } })).collect::<Vec<_>>()), "Apps" => json!([{ "name": "Docker Desktop", "folder": "D:\\Dev\\Docker", "picture": r"D:\Dev\Docker\App\frontend\Docker Desktop.exe" }]), _ => Value::Null }; }
    if v.get("Open").is_some() || v.get("Start").is_some() { return state(); }
    if let Some(i) = v["Look"].as_u64() { return look(i); }
    if v["List"].is_object() { let f = all()[v["List"]["i"].as_u64().unwrap_or(0) as usize].0; let rows: Vec<Value> = f.3.iter().map(|k| json!({ "i": number(k), "n": k.0, "s": k.1 * 1e9, "f": files(k), "d": k.3.len(), "at": now as u32 - 400_000, "t": k.2 })).collect(); return json!([rows.len(), rows]); }
    if let Some(p) = v["Find"].as_array() { let mut f = &DRIVE; for n in p { match f.3.iter().find(|k| Some(k.0) == n.as_str()) { Some(k) => f = k, None => return Value::Null } } return json!(number(f)); }
    if v["Junk"].is_object() { return json!({ "all": [{ "id": "temp", "name": "Temporary files", "about": "Left behind by programs", "on": true, "bytes": 3.4e9, "files": 8120, "path": "C:\\Temp", "running": "" }, { "id": "bin", "name": "Recycle Bin", "about": "What you deleted", "on": false, "bytes": 1.9e9, "files": 212, "path": "", "running": "" }, { "id": "ff", "name": "Firefox cache", "about": "Pictures and pages, fetched again when needed", "on": true, "bytes": 0.8e9, "files": 9020, "path": "", "running": "Firefox" }], "looking": [], "places": 9, "done": true }); }
    Value::Null
}
fn ways(v: &Value) -> Value {
    let line = |id: &str, name: &str, kind: &str, host: &str, port: u16, on: bool, percent: u8, apps: &[&str]| json!({ "id": id, "name": name, "kind": kind, "host": host, "port": port, "user": "", "has_password": false, "exit": if kind == "Tor" { "NL" } else { "" }, "only": true, "apps": apps, "every": false, "on": on, "percent": percent, "says": "", "error": "" });
    match v.as_str() { Some("Exits") => json!({ "DE": 420, "NL": 210, "US": 190, "FR": 88, "SE": 41, "JP": 3 }), Some("Parts") => json!([{ "id": "Tor", "name": "Tor", "maker": "The Tor Project", "what": "Finds the way through the Tor network. This is only the part without a browser.", "licence": "Free, open source (BSD)", "from": "dist.torproject.org", "size": "about 23 MB", "changes": "It is unpacked into the folder of PcPiper. Nothing is installed.", "admin": false, "here": false, "ours": false, "version": "", "official": true, "work": null, "error": "" }]),
        _ => json!({ "all": [line("a1", "Tor", "Tor", "", 0, std::env::var_os("PCPIPER_DEMO_BARE").is_none(), if std::env::var_os("PCPIPER_DEMO_BARE").is_none() { 100 } else { 0 }, &[r"c:\program files\mozilla firefox\firefox.exe"]), line("b2", "Office", "Socks", "proxy.example", 1080, false, 0, &[])], "system": true, "port": 41877, "tor": std::env::var_os("PCPIPER_DEMO_BARE").is_none(), "ovpn": true, "fyre": false }) }
}
use serde_json::{json, Value};
pub fn does(j: &pcpiper_ui::shell::Job) -> Option<pcpiper_ui::shell::Answer> {
    use pcpiper_ui::shell::{Answer, Job}; let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
    Some(match j {
        Job::Disk(v) => Answer::Json(disk(v, now)), Job::Ways(v) => Answer::Json(ways(v)), Job::Here => Answer::Json(json!({ "computer": "EXAMPLE-PC", "country": "PL", "data": "" })),
        Job::Closer(..) => Answer::Json(json!({ "user": "Example", "admin": false, "priority": "Normal", "cpu_secs": 812.0, "peak_ram": 1.1e9, "command": "example.exe --type=renderer --lang=en" })), Job::End(..) | Job::Count | Job::File(_) => Answer::Json(Value::Null), _ => return None,
    })
}
