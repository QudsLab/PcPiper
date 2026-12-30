// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! PLANNED, AND OFF: looking at this computer from another one.
//!
//! What it is for: somebody has a server or a second computer and wants to see on the website, in their own account,
//! whether it is well. For that this file sends a few numbers there, and nothing else.
//!
//! What to know when you read this code:
//! - It does nothing by itself. It needs two decisions of the person: to sign in, and `pcpiper remote on`. An
//!   installation, an update or the server can not turn it on. There is no switch in the window yet, because the website is not ready.
//! - It only sends. Nobody can do anything to this computer through it: of the answer only one number is read, the seconds until the next time.
//! - `numbers` below is the whole list of what is sent, and `pcpiper remote show` prints it. No servers or addresses that
//!   apps talk to, no packets, no files or folders, no command lines, no windows, no keys.
//! - `pcpiper remote off`, or signing out, ends it.
use crate::*;
use std::collections::HashMap;

const PATH: &str = "/api/v1/remote";
/// Apps that go along, the busiest first.
const APPS: usize = 10;

fn on() -> bool { setting("remote")["on"] == true }
fn round(v: f64) -> f64 { (v * 10.0).round() / 10.0 + 0.0 }

/// Everything that is sent.
fn numbers(s: &Snapshot, name: &str) -> Value {
    let h = &s.host; let hottest = h.heat.iter().map(|x| x.heat).chain(h.disks.iter().filter_map(|d| d.heat)).chain(h.cards.iter().filter_map(|c| c.heat)).fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
    let mut apps: HashMap<&str, (&str, [f64; 4])> = HashMap::new();
    for p in &s.procs { let a = apps.entry(&p.app).or_insert((if p.title.is_empty() { &p.name } else { &p.title }, [0.0; 4])); for (a, b) in a.1.iter_mut().zip([p.cpu, p.ram as f64 / 1048576.0, p.rx, p.tx]) { *a += b; } }
    // The one with the most of something, each measured by its own kind.
    let mut apps: Vec<_> = apps.into_values().collect(); let all = apps.iter().fold([1.0; 4], |a, x| std::array::from_fn(|i| a[i] + x.1[i])); let weight = |x: &[f64; 4]| (0..4).map(|i| x[i] / all[i]).fold(0.0, f64::max); apps.sort_by(|a, b| weight(&b.1).total_cmp(&weight(&a.1)).then(a.0.cmp(b.0))); apps.truncate(APPS);
    json!({ "v": 1, "at": s.ts, "name": name, "version": env!("CARGO_PKG_VERSION"), "system": report::system(),
        "host": { "processor": round(h.cpu), "memory": round(h.ram_used as f64 * 100.0 / h.ram_total.max(1) as f64), "memory_gb": (h.ram_total as f64 / (1u64 << 30) as f64).round(), "graphics": h.gpu.map(round), "disk": h.disks.iter().map(|d| d.busy).reduce(f64::max).map(round), "received": h.rx.round(), "sent": h.tx.round(), "hottest": hottest.map(round), "battery": h.battery.as_ref().map(|b| round(b.level)), "up_secs": h.up_secs },
        "volumes": s.volumes.iter().take(20).map(|v| json!({ "name": v.name, "size": v.total, "free": v.total.saturating_sub(v.used) })).collect::<Vec<_>>(),
        "apps": apps.iter().map(|(n, x)| json!({ "name": n, "processor": round(x[0]), "memory_mb": x[1].round(), "received": x[2].round(), "sent": x[3].round() })).collect::<Vec<_>>() })
}
pub fn now() -> Option<Value> { match ask(&Request::Now) { Ok(Reply::Now(s)) if s.ts > 0 => { let n = account::name(); Some(numbers(&s, if n.is_empty() { "My computer" } else { &n })) } _ => None } }

/// Seconds until the next time. The server may only choose how often.
fn send() -> Result<u64, String> { let token = account::token(); if token.is_empty() { return Err("Sign in first.".into()); } Ok(sealed::post(PATH, &token, &now().ok_or("There are no numbers yet.")?, false)?["every"].as_u64().unwrap_or(60).clamp(10, 3600)) }
/// Runs along with the program and does nothing as long as nobody turned it on.
pub fn resume() {
    let mut failed = 0u32;
    loop { let rest = if on() && !account::token().is_empty() { match report::safely(send) { Some(Ok(n)) => { failed = 0; n } _ => { failed += 1; 60 << failed.min(5) } } } else { 30 }; std::thread::sleep(Duration::from_secs(rest)); }
}
/// {"on": bool}, "show" for what is sent, null for the state.
pub fn answer(q: &Value) -> Result<Value, String> {
    if let Some(b) = q["on"].as_bool() { if b && account::token().is_empty() { return Err("Sign in first: what is sent goes to your own account.".into()); } keep("remote", &json!({ "on": b })); }
    if q == "show" { return Ok(json!({ "text": serde_json::to_string_pretty(&now().ok_or("There are no numbers yet.")?).unwrap_or_default() })); }
    Ok(json!({ "on": on(), "linked": !account::token().is_empty() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whoever adds something to what is sent has to change this test, and the list in docs/how-it-works.md.
    #[test]
    fn sends_these_numbers_and_nothing_else() {
        let p = |app: &str, title: &str, cpu: f64| Proc { pid: 7, app: app.into(), title: title.into(), name: "x.exe".into(), path: r"C:\Users\somebody\secret\x.exe".into(), cpu, ram: 100 << 20, ..Default::default() };
        let mut s = Snapshot { frames: vec![], ping: None, ts: 5, traffic: Traffic::On, host: Host { cpu: 12.34, ram_used: 1 << 30, ram_total: 4 << 30, ..Default::default() }, volumes: vec![Volume { name: "C:".into(), label: "Private".into(), format: String::new(), disk: None, total: 10, used: 4 }], procs: vec![p("a", "Editor", 1.0), p("a", "Editor", 2.0), p("b", "", 9.0)], conns: vec![] };
        for i in 0..30 { s.procs.push(p(&format!("n{i}"), "Small", 0.0)); }
        let v = numbers(&s, "Box"); let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>().join(" ");
        assert_eq!(keys(&v), "apps at host name system v version volumes"); assert_eq!(keys(&v["host"]), "battery disk graphics hottest memory memory_gb processor received sent up_secs"); assert_eq!((keys(&v["apps"][0]), keys(&v["volumes"][0])), ("memory_mb name processor received sent".into(), "free name size".into()));
        assert_eq!((v["apps"].as_array().unwrap().len(), &v["apps"][0]["name"], &v["apps"][1]), (APPS, &json!("x.exe"), &json!({ "name": "Editor", "processor": 3.0, "memory_mb": 200.0, "received": 0.0, "sent": 0.0 }))); assert_eq!((v["host"]["processor"].as_f64(), v["host"]["memory"].as_f64(), v["host"]["graphics"].is_null()), (Some(12.3), Some(25.0), true));
        let t = v.to_string(); for no in ["secret", "Users", "Private"] { assert!(!t.contains(no), "{no}"); }
    }
}
