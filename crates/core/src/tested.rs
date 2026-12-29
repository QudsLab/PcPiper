// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What a speed test of ours moves is not what PcPiper needs for itself. It has a name of its own in every list, so
//! nobody has to wonder about it. Only the addresses of the places that measure count here, and nothing else.
use crate::{now, store::AppId, Res};
use rusqlite::{params, Connection};
use std::{collections::HashMap, net::IpAddr, sync::Mutex, time::Instant};

pub const KEY: &str = "svc:speedtest";
/// Stands where others have the path of their program, and leads to a drawing of its own.
pub const PATH: &str = "speed test";
pub fn app() -> AppId { AppId { key: KEY.into(), title: "Internet speed test".into(), path: PATH.into(), ..Default::default() } }
/// So long after the last word about it an address still belongs to a test: the last answers come late.
const LASTS: u64 = 120;
static NOW: Mutex<Option<HashMap<IpAddr, Instant>>> = Mutex::new(None);
/// A test begins there.
pub fn at(ips: impl Iterator<Item = IpAddr>) { let mut g = NOW.lock().unwrap_or_else(|e| e.into_inner()); let m = g.get_or_insert_default(); m.retain(|_, t| t.elapsed().as_secs() < LASTS); m.extend(ips.map(|i| (i, Instant::now()))); }
pub fn is(ip: &IpAddr, name: Option<&str>) -> bool { name.is_some_and(place) || NOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|m| m.get(ip).is_some_and(|t| t.elapsed().as_secs() < LASTS)) }
/// The names of the places that measure.
pub fn place(name: &str) -> bool {
    let n = name.trim_end_matches('.').to_ascii_lowercase(); let of = |d: &str| n == d || n.strip_suffix(d).is_some_and(|r| r.ends_with('.'));
    n == "speed.cloudflare.com" || ["fast.com", "nflxvideo.net", "speedtest.net", "ooklaserver.net"].into_iter().any(of) || n.split('.').next().is_some_and(|f| f.starts_with("speedtest"))
}
/// The program is this one, whatever it was called and wherever it stood.
fn ours(path: &str) -> bool { let p = path.to_lowercase().replace('\\', "/"); matches!(p.rsplit('/').next().unwrap_or(""), "pcpiper.exe" | "pcpiper" | "whoisthere.exe") }

/// Once: the tests of earlier versions stand in the history under the name of PcPiper. They get their own line, and
/// what is taken from one is given to the other, so the sums stay.
pub fn sort_out(db: &mut Connection) -> Res<usize> {
    const DONE: &str = "testsApart"; if db.query_row("SELECT COUNT(*) FROM setting WHERE key = ?1", [DONE], |r| r.get::<_, i64>(0))? > 0 { return Ok(0); }
    let tx = db.transaction()?; let mut moved = 0;
    {
        let us: Vec<i64> = tx.prepare("SELECT id, path FROM app")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?.into_iter().filter(|a| ours(&a.1)).map(|a| a.0).collect();
        // When a test ended. The servers of Speedtest have the names of their owners, so there the time tells.
        let ends: Vec<i64> = tx.query_row("SELECT value FROM setting WHERE key = 'speeds'", [], |r| r.get::<_, String>(0)).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).and_then(|v| Some(v.as_array()?.iter().filter_map(|t| t["ts"].as_i64()).collect())).unwrap_or_default();
        let to: i64 = { let a = app(); tx.query_row("INSERT INTO app(key, title, path) VALUES(?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET title = excluded.title RETURNING id", params![a.key, a.title, a.path], |r| r.get(0))? };
        for us in us {
            type Row = (i64, i64, String, String, i64, i64, i64, i64, f64, f64);
            let l: Vec<Row> = tx.prepare("SELECT step, ts, remote, ip, port, udp, first, last, rx, tx FROM talk WHERE app = ?1")?.query_map([us], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)))?.collect::<Result<_, _>>()?;
            let mut hours: HashMap<i64, (f64, f64)> = HashMap::new();
            for (step, ts, remote, ip, port, udp, first, last, rx, tx_) in l {
                let much = rx + tx_ > 3e6 && !remote.to_lowercase().contains("github"); if !place(&remote) && !(much && ends.iter().any(|e| *e >= first && *e - 150 <= last)) { continue; }
                tx.prepare_cached("INSERT INTO talk VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) ON CONFLICT DO UPDATE SET rx = rx + excluded.rx, tx = tx + excluded.tx")?.execute(params![step, ts, to, remote, ip, port, udp, first, last, rx, tx_])?;
                tx.prepare_cached("DELETE FROM talk WHERE step = ?1 AND ts = ?2 AND app = ?3 AND remote = ?4 AND ip = ?5 AND port = ?6 AND udp = ?7")?.execute(params![step, ts, us, remote, ip, port, udp])?;
                if step == crate::store::HOUR { let h = hours.entry(ts).or_default(); h.0 += rx; h.1 += tx_; } moved += 1;
            }
            // The use of apps has no servers in it. A test is by far the most that PcPiper ever moves, so the largest parts of that hour are it.
            for (hour, much) in hours { for step in [crate::store::FINE, crate::store::COARSE] { for (col, mut left) in [("rx", much.0), ("tx", much.1)] {
                let parts: Vec<(i64, f64)> = tx.prepare_cached(&format!("SELECT ts, {col} FROM app_use WHERE step = ?1 AND app = ?2 AND ts >= ?3 AND ts < ?4 ORDER BY {col} DESC"))?.query_map(params![step, us, hour, hour + crate::store::HOUR], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
                for (ts, has) in parts { let n = has.min(left); if n <= 0.0 { break; } left -= n; tx.prepare_cached(&format!("UPDATE app_use SET {col} = {col} - ?4 WHERE step = ?1 AND ts = ?2 AND app = ?3"))?.execute(params![step, ts, us, n])?;
                    tx.prepare_cached(&format!("INSERT INTO app_use(step, ts, app, cpu, ram, gpu, read, write, rx, tx) VALUES(?1, ?2, ?3, 0, 0, 0, 0, 0, {}) ON CONFLICT DO UPDATE SET {col} = {col} + excluded.{col}", if col == "rx" { "?4, 0" } else { "0, ?4" }))?.execute(params![step, ts, to, n])?; }
            } } }
        }
        tx.execute("INSERT OR REPLACE INTO setting(key, value) VALUES(?1, ?2)", params![DONE, now().to_string()])?;
    }
    tx.commit()?; Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::*;
    #[test]
    fn knows_the_places() {
        for n in ["speed.cloudflare.com", "fast.com", "api.fast.com", "ipv4-c1-dhk001.1.oca.nflxvideo.net", "www.speedtest.net", "speedtest.example.com", "x.ooklaserver.net."] { assert!(place(n), "{n}"); }
        for n in ["github.com", "cloudflare.com", "breakfast.com", "notspeedtest.net", "pcpiper.qudslab.com", "1.2.3.4", "", "my.speedtest.example.com"] { assert!(!place(n), "{n}"); }
        assert!(ours(r"C:\Program Files\PcPiper\PcPiper.exe") && ours("/usr/bin/pcpiper") && !ours(r"C:\PcPiper\other.exe") && !ours(""));
        let ip = "192.0.2.7".parse().unwrap(); assert!(!is(&ip, None)); at([ip].into_iter()); assert!(is(&ip, None) && is(&"192.0.2.8".parse().unwrap(), Some("fast.com")) && !is(&"192.0.2.8".parse().unwrap(), Some("github.com")));
    }
    /// The bytes change their line and nothing else: the sums stay, and what was PcPiper's own stays with it.
    #[test]
    fn sorts_the_old_tests_out() {
        let file = std::env::temp_dir().join(format!("pcpiper-tested-{}.db", std::process::id())); let _ = std::fs::remove_file(&file); let mut s = Store::open(&file).unwrap(); let me = r"C:\Program Files\PcPiper\PcPiper.exe"; let who: HashMap<String, AppId> = [("me", me), ("web", r"C:\web.exe")].map(|(k, p)| (k.to_string(), AppId { key: k.into(), title: k.into(), path: p.into(), ..Default::default() })).into();
        let l = |app: &str, remote: &str| Line { app: app.into(), remote: remote.into(), ip: "192.0.2.1".into(), port: 443, udp: false }; let t = 7200;
        s.write_talk(t, &[(l("me", "speed.cloudflare.com"), (900e6, 300e6)), (l("me", "github.com"), (50e6, 1e6)), (l("me", "server.of.somebody"), (70e6, 40e6)), (l("web", "fast.com"), (5e6, 1e6))].into(), &who).unwrap();
        for step in [FINE, COARSE] { for (at, me, web) in [(t, 800e6, 5e6), (t + 600, 220e6, 0.0)] { s.write_use(step, &Window { start: at, secs: 60.0, apps: [("me".to_string(), Sum { cpu: 9.0, rx: me, tx: me / 3.0, ..Default::default() }), ("web".into(), Sum { rx: web, ..Default::default() })].into(), ..Default::default() }, &who).unwrap(); } }
        s.set("speeds", &format!("[{{\"ts\":{}}}]", t + 40)).unwrap(); drop(s);
        let sums = |s: &Store| { let l = s.apps(t + 1200, t, t + 1200).unwrap(); let f = |k: &str| l.iter().find(|a| a.app == k).map_or((0.0, 0.0), |a| (a.rx.round(), a.cpu.round())); (f("me"), f(KEY), f("web")) }; let mut db = Connection::open(&file).unwrap();
        let before = sums(&Store::open(&file).unwrap()); assert_eq!(sort_out(&mut db).unwrap(), 4, "two servers, by the minute and by the hour"); let s = Store::open(&file).unwrap(); let after = sums(&s); assert_eq!((after.0.0 + after.1.0, after.0.1, after.2), (before.0.0, before.0.1, before.2)); assert!(after.1.0 > 0.0 && after.0.0 > 0.0, "{before:?} {after:?}");
        let left: Vec<(String, String)> = s.talks(t + 1200, t, t + 1200, None).unwrap().into_iter().map(|t| (t.app, t.remote)).collect(); let has = |a: &str, r: &str| left.iter().any(|l| l.0 == a && l.1 == r); assert!(has(KEY, "speed.cloudflare.com") && has(KEY, "server.of.somebody") && has("me", "github.com") && has("web", "fast.com") && left.len() == 4, "{left:?}");
        assert_eq!(sort_out(&mut db).unwrap(), 0, "only once"); drop((s, db)); for e in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(format!("{}{e}", file.display())); }
    }
    /// PCPIPER_OLD=<copy of a history> cargo test -p whoisthere-core -- --ignored sorts_a_real_one
    #[test] #[ignore]
    fn sorts_a_real_one() { let mut db = Connection::open(std::env::var("PCPIPER_OLD").unwrap()).unwrap(); let t = Instant::now(); println!("{} rows in {:?}", sort_out(&mut db).unwrap(), t.elapsed()); }
}
