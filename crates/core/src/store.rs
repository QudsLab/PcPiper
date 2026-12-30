// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! One SQLite file with everything: what each app used, who it talked to, events and settings.
//! The whole computer is kept twice a second for two days, or as fine and as long as the person wants, each app by the minute for two days and by ten
//! minutes for three months, the network log by the
//! minute for a week and by the hour for three months.
//!
//! Rows hold sums, not averages (percent x seconds, bytes), so two parts of the same minute, for example
//! around a restart, can simply be added.
use crate::{model::*, Res};
use rusqlite::{params, Connection};
use std::{collections::HashMap, path::Path};

pub const FINE: i64 = 60;
pub const COARSE: i64 = 600;
const KEEP_FINE: i64 = 2 * 86400;
/// Every sample, two a second, is kept this long.
pub const KEEP_EACH: i64 = 2 * 86400;
pub const HOUR: i64 = 3600;
const KEEP_TALK_FINE: i64 = 7 * 86400;
const EACH: usize = 32;
const MAX_SETTINGS: i64 = 200;
const MAX_POINTS: i64 = 360;
/// Points of a small chart.
pub const WAVE: i64 = 40;
/// A program that talks to thousands of others (file sharing) would fill the disk.
const SERVERS_PER_APP: usize = 200;
/// Lines of the log that are told one by one.
const MOST_TALKS: usize = 2000;
const MOST_ADDRESSES: usize = 20_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sum { pub cpu: f64, pub ram: f64, pub gpu: f64, pub read: f64, pub write: f64, pub rx: f64, pub tx: f64 }
impl Sum {
    pub fn add(&mut self, o: &Sum) { self.cpu += o.cpu; self.ram += o.ram; self.gpu += o.gpu; self.read += o.read; self.write += o.write; self.rx += o.rx; self.tx += o.tx; }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppId { pub key: String, pub title: String, pub path: String, pub publisher: String, pub version: String }

#[derive(Clone, Debug, Default)]
pub struct Window { pub start: i64, pub secs: f64, pub cpu_max: f64, pub idle: f64, pub host: Sum, pub apps: HashMap<String, Sum> }

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Line { pub app: String, pub remote: String, pub ip: String, pub port: u16, pub udp: bool }
/// A line of the network log -> received, sent
pub type Lines = HashMap<Line, (f64, f64)>;

/// What is remembered about an app between two starts.
#[derive(Clone, Debug, Default)]
pub struct Known { pub stamp: String, pub first_net: Option<i64>, pub ports: Vec<u16> }

/// One sample for each `secs`: the average, with the highest load of the processor. None: they stay as they are.
fn coarser(l: &[Point], secs: f64) -> Option<Vec<Point>> {
    if secs < 1.0 || l.is_empty() { return None; } let mut out: Vec<Point> = vec![]; let mut n = 0.0;
    for p in l {
        match out.last_mut() {
            Some(o) if (o.ts / secs).floor() == (p.ts / secs).floor() => { let mix = |a: &mut f64, b: f64| *a += (b - *a) / (n + 1.0); mix(&mut o.cpu, p.cpu); mix(&mut o.ram, p.ram); mix(&mut o.gpu, p.gpu); mix(&mut o.read, p.read); mix(&mut o.write, p.write); mix(&mut o.rx, p.rx); mix(&mut o.tx, p.tx); o.cpu_max = o.cpu_max.max(p.cpu_max); o.idle &= p.idle; n += 1.0; }
            _ => { out.push(p.clone()); n = 1.0; }
        }
    }
    Some(out)
}
pub struct Store { db: Connection, ids: HashMap<String, i64> }
/// So many rows of parts are enough for a chart.
const FINE_PARTS: i64 = 400;
/// What was told about an address is asked anew after a month; after this long without that it is forgotten.
const KEEP_WHOSE: i64 = 90 * 86400;
/// A device that did not answer for so long was away. Phones sleep for minutes.
const STAY_GAP: i64 = 900;
/// So long after the last look this program did not run.
const WATCH_GAP: i64 = 300;
impl Store {
    /// The speed tests of earlier versions get a line of their own.
    pub fn sort_out(&mut self) -> Res<usize> { crate::tested::sort_out(&mut self.db) }
    pub fn open(file: &Path) -> Res<Store> { Store::with(Connection::open(file)?) }
    fn with(db: Connection) -> Res<Store> {
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA cache_size = -768;
            CREATE TABLE IF NOT EXISTS app(id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE, title TEXT NOT NULL, path TEXT NOT NULL, publisher TEXT NOT NULL DEFAULT '', version TEXT NOT NULL DEFAULT '', stamp TEXT NOT NULL DEFAULT '', first_net INTEGER, ports TEXT NOT NULL DEFAULT '');
            CREATE TABLE IF NOT EXISTS host_use(step INTEGER, ts INTEGER, secs REAL, cpu_max REAL, cpu REAL, ram REAL, gpu REAL, read REAL, write REAL, rx REAL, tx REAL, idle REAL, PRIMARY KEY(step, ts)) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS each(ts INTEGER PRIMARY KEY, data BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS app_use(step INTEGER, ts INTEGER, app INTEGER, cpu REAL, ram REAL, gpu REAL, read REAL, write REAL, rx REAL, tx REAL, PRIMARY KEY(step, ts, app)) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS app_time(ts INTEGER, app INTEGER, front REAL, back REAL, PRIMARY KEY(ts, app)) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS part(ts INTEGER PRIMARY KEY, data TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS talk(step INTEGER, ts INTEGER, app INTEGER, remote TEXT, ip TEXT, port INTEGER, udp INTEGER, first INTEGER, last INTEGER, rx REAL, tx REAL, PRIMARY KEY(step, ts, app, remote, ip, port, udp)) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS event(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, kind TEXT NOT NULL, app INTEGER NOT NULL, detail TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS blocked(app INTEGER PRIMARY KEY, since INTEGER NOT NULL, tries INTEGER NOT NULL DEFAULT 0, last INTEGER, remote TEXT NOT NULL DEFAULT '');
            CREATE TABLE IF NOT EXISTS device(mac TEXT PRIMARY KEY, ip TEXT NOT NULL, name TEXT NOT NULL, first INTEGER NOT NULL, last INTEGER NOT NULL) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS device_own(mac TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT '', told TEXT NOT NULL DEFAULT '') WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS stay(mac TEXT, begin INTEGER, till INTEGER NOT NULL, ip TEXT NOT NULL, PRIMARY KEY(mac, begin)) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS address(ip TEXT PRIMARY KEY, at INTEGER NOT NULL, owner TEXT NOT NULL, data TEXT NOT NULL) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS secret(key TEXT PRIMARY KEY, value BLOB NOT NULL) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS setting(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;")?;
        Ok(Store { db, ids: HashMap::new() })
    }

    pub fn write_use(&mut self, step: i64, w: &Window, who: &HashMap<String, AppId>) -> Res<()> {
        let tx = self.db.transaction()?;
        {
            let h = &w.host;
            tx.prepare_cached("INSERT INTO host_use VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) ON CONFLICT DO UPDATE SET secs = secs + excluded.secs, idle = idle + excluded.idle, cpu_max = MAX(cpu_max, excluded.cpu_max),
                cpu = cpu + excluded.cpu, ram = ram + excluded.ram, gpu = gpu + excluded.gpu, read = read + excluded.read, write = write + excluded.write, rx = rx + excluded.rx, tx = tx + excluded.tx")?
                .execute(params![step, w.start, w.secs, w.cpu_max, h.cpu, h.ram, h.gpu, h.read, h.write, h.rx, h.tx, w.idle])?;
            let mut put = tx.prepare_cached("INSERT INTO app_use VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) ON CONFLICT DO UPDATE SET cpu = cpu + excluded.cpu, ram = ram + excluded.ram,
                gpu = gpu + excluded.gpu, read = read + excluded.read, write = write + excluded.write, rx = rx + excluded.rx, tx = tx + excluded.tx")?;
            for (key, s) in &w.apps {
                // Small and idle: not worth a row.
                if s.cpu < 0.05 * w.secs && s.gpu < 0.05 * w.secs && s.ram < 50e6 * w.secs && s.read + s.write < 65536.0 && s.rx + s.tx < 1.0 { continue; }
                put.execute(params![step, w.start, id(&tx, &mut self.ids, key, who)?, s.cpu, s.ram, s.gpu, s.read, s.write, s.rx, s.tx])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Seconds in front and in the background, by the hour.
    pub fn write_time(&mut self, now: i64, all: &HashMap<String, (f64, f64)>, who: &HashMap<String, AppId>) -> Res<()> {
        let tx = self.db.transaction()?;
        {
            let mut put = tx.prepare_cached("INSERT INTO app_time(ts, app, front, back) VALUES(?1, ?2, ?3, ?4) ON CONFLICT DO UPDATE SET front = front + excluded.front, back = back + excluded.back")?;
            for (key, (front, back)) in all { put.execute(params![now / HOUR * HOUR, id(&tx, &mut self.ids, key, who)?, front, back])?; }
        }
        tx.commit()?;
        Ok(())
    }
    /// The other parts of the computer, one row for each minute.
    pub fn write_parts(&self, p: &PartsAt) -> Res<()> { self.db.execute("INSERT OR REPLACE INTO part(ts, data) VALUES(?1, ?2)", params![p.ts, serde_json::to_string(&(&p.all, &p.cores))?])?; Ok(()) }
    /// At most some hundred of them, evenly spread.
    pub fn parts(&self, from: i64, to: i64) -> Res<Vec<PartsAt>> {
        let each = ((to - from) / FINE_PARTS / 60).max(1); let each = if each > 1 { (each + 9) / 10 * 10 } else { 1 };
        let l = self.db.prepare_cached("SELECT ts, data FROM part WHERE ts >= ?1 AND ts <= ?2 AND ts / 60 % ?3 = 0 ORDER BY ts")?.query_map(params![from, to, each], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(l.into_iter().filter_map(|(ts, d)| serde_json::from_str(&d).ok().map(|(all, cores)| PartsAt { ts, all, cores })).collect())
    }
    pub fn times(&self, from: i64, to: i64) -> Res<Vec<AppTime>> {
        let l = self.db.prepare_cached("SELECT p.key, p.title, p.path, SUM(front), SUM(back) FROM app_time t JOIN app p ON p.id = t.app WHERE ts >= ?1 AND ts <= ?2 GROUP BY t.app ORDER BY SUM(front) DESC, SUM(back) DESC")?
            .query_map(params![from / HOUR * HOUR, to], |r| Ok(AppTime { app: r.get(0)?, title: r.get(1)?, path: r.get(2)?, front: r.get(3)?, back: r.get(4)? }))?.collect::<Result<_, _>>()?;
        Ok(l)
    }
    /// What the log knows about one address of an app: since when, on how many days, how much, and who else.
    pub fn met(&self, app: &str, ip: &str) -> Res<Why> {
        let (first, days, rx, tx) = self.db.query_row("SELECT MIN(first), COUNT(DISTINCT ts / 86400), TOTAL(rx), TOTAL(tx) FROM talk t JOIN app p ON p.id = t.app WHERE step = ?1 AND ip = ?2 AND p.key = ?3", params![HOUR, ip, app], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        let others = self.db.prepare_cached("SELECT DISTINCT p.title FROM talk t JOIN app p ON p.id = t.app WHERE step = ?1 AND ip = ?2 AND p.key <> ?3 LIMIT 12")?.query_map(params![HOUR, ip, app], |r| r.get(0))?.collect::<Result<_, _>>()?;
        Ok(Why { asked: vec![], first, days, rx, tx, others })
    }

    /// Samples of about a minute in one row: 32 bytes each. Fewer of them when the person wants that.
    pub fn write_each(&self, l: &[Point]) -> Res<()> {
        let coarse = coarser(l, self.number("sampleSecs").unwrap_or(0.0).clamp(0.0, 60.0)); let l = coarse.as_deref().unwrap_or(l);
        let Some(first) = l.first().map(|p| (p.ts * 1000.0) as i64) else { return Ok(()) };
        let mut b = Vec::with_capacity(l.len() * EACH);
        for p in l { let ms = (p.ts * 1000.0) as i64 - first; b.extend((ms as u32 | (p.idle as u32) << 31).to_le_bytes()); for v in [p.cpu, p.ram, p.gpu, p.read, p.write, p.rx, p.tx] { b.extend((v as f32).to_le_bytes()); } }
        self.db.prepare_cached("INSERT OR REPLACE INTO each VALUES(?1, ?2)")?.execute(params![first, b])?;
        Ok(())
    }
    pub fn each(&self, from: f64, to: f64) -> Res<Vec<Point>> {
        let mut out = vec![];
        let mut q = self.db.prepare_cached("SELECT ts, data FROM each WHERE ts > ?1 AND ts <= ?2 ORDER BY ts")?;
        let mut rows = q.query(params![(from * 1000.0) as i64 - 180_000, (to * 1000.0) as i64])?;
        while let Some(r) = rows.next()? {
            let (first, data): (i64, Vec<u8>) = (r.get(0)?, r.get(1)?);
            for s in data.chunks_exact(EACH) {
                let n = |i: usize| [s[i * 4], s[i * 4 + 1], s[i * 4 + 2], s[i * 4 + 3]];
                let (at, f) = (u32::from_le_bytes(n(0)), |i| f32::from_le_bytes(n(i)) as f64);
                let ts = (first + (at & 0x7fff_ffff) as i64) as f64 / 1000.0;
                if ts >= from && ts <= to { out.push(Point { ts, cpu: f(1), cpu_max: f(1), ram: f(2), gpu: f(3), read: f(4), write: f(5), rx: f(6), tx: f(7), idle: at >> 31 == 1 }); }
            }
        }
        Ok(out)
    }

    pub fn write_talk(&mut self, now: i64, all: &Lines, who: &HashMap<String, AppId>) -> Res<()> {
        let mut by_app: HashMap<&str, Vec<_>> = HashMap::new();
        for (k, v) in all { by_app.entry(&k.app).or_default().push((k, v)); }
        let tx = self.db.transaction()?;
        for step in [FINE, HOUR] {
            let ts = now / step * step;
            let mut known = tx.prepare_cached("SELECT COUNT(*) FROM talk WHERE step = ?1 AND ts = ?2 AND app = ?3")?;
            let mut add = tx.prepare_cached("UPDATE talk SET last = ?8, rx = rx + ?9, tx = tx + ?10 WHERE step = ?1 AND ts = ?2 AND app = ?3 AND remote = ?4 AND ip = ?5 AND port = ?6 AND udp = ?7")?;
            let mut new = tx.prepare_cached("INSERT INTO talk VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9, ?10) ON CONFLICT DO UPDATE SET last = excluded.last, rx = rx + excluded.rx, tx = tx + excluded.tx")?;
            for (app, list) in &mut by_app {
                let id = id(&tx, &mut self.ids, app, who)?;
                let mut n: usize = known.query_row(params![step, ts, id], |r| r.get::<_, i64>(0))? as usize;
                list.sort_by(|a, b| (b.1 .0 + b.1 .1).total_cmp(&(a.1 .0 + a.1 .1)));
                for (l, (rx, sent)) in list {
                    if add.execute(params![step, ts, id, l.remote, l.ip, l.port, l.udp, now, rx, sent])? > 0 { continue; }
                    if n < SERVERS_PER_APP { new.execute(params![step, ts, id, l.remote, l.ip, l.port, l.udp, now, rx, sent])?; n += 1; }
                    else { new.execute(params![step, ts, id, "others", crate::geo::of(&l.ip), 0, l.udp, now, rx, sent])?; }
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// What was remembered about the apps. Empty for a new file.
    pub fn known(&self) -> Res<HashMap<String, Known>> {
        let out = self.db.prepare("SELECT key, stamp, first_net, ports FROM app")?.query_map([], |r| Ok((r.get(0)?, Known { stamp: r.get(1)?, first_net: r.get(2)?, ports: r.get::<_, String>(3)?.split(',').filter_map(|p| p.parse().ok()).collect() })))?.collect::<Result<_, _>>()?;
        Ok(out)
    }
    pub fn remember(&mut self, a: &AppId, k: &Known) -> Res<()> {
        let id = id(&self.db, &mut self.ids, &a.key, &HashMap::from([(a.key.clone(), a.clone())]))?;
        self.db.execute("UPDATE app SET title = ?2, path = ?3, publisher = ?4, version = ?5, stamp = ?6, first_net = ?7, ports = ?8 WHERE id = ?1", params![id, a.title, a.path, a.publisher, a.version, k.stamp, k.first_net, k.ports.iter().map(u16::to_string).collect::<Vec<_>>().join(",")])?;
        Ok(())
    }
    pub fn event(&mut self, ts: i64, kind: &EventKind, a: &AppId, detail: &str) -> Res<()> {
        let id = id(&self.db, &mut self.ids, &a.key, &HashMap::from([(a.key.clone(), a.clone())]))?;
        self.db.execute("INSERT INTO event(ts, kind, app, detail) VALUES(?1, ?2, ?3, ?4)", params![ts, serde_json::to_string(kind)?, id, detail])?;
        Ok(())
    }
    pub fn events(&self, limit: u32) -> Res<Vec<Event>> {
        let rows = self.db.prepare_cached("SELECT e.id, ts, kind, key, title, path, detail FROM event e JOIN app a ON a.id = e.app ORDER BY e.id DESC LIMIT ?1")?
            .query_map([limit.min(1000)], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows.into_iter().filter_map(|(id, ts, kind, app, title, path, detail)| Some(Event { id, ts, kind: serde_json::from_str(&kind).ok()?, app, title, path, detail })).collect())
    }
    pub fn about(&self, app: &str) -> Res<About> {
        Ok(self.db.query_row("SELECT key, title, path, publisher, version, first_net FROM app WHERE key = ?1", [app], |r| Ok(About { app: r.get(0)?, title: r.get(1)?, path: r.get(2)?, publisher: r.get(3)?, version: r.get(4)?, first_net: r.get(5)? }))?)
    }
    pub fn programs(&self) -> Res<Vec<Named>> {
        let added: std::collections::HashSet<String> = self.setting("added")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let all = self.db.prepare_cached("SELECT key, title, path, first_net FROM app WHERE path != '' AND key NOT LIKE 'svc:%' ORDER BY id DESC LIMIT 5000")?.query_map([], |r| Ok((Named { app: r.get(0)?, title: r.get(1)?, path: r.get(2)? }, r.get::<_, Option<i64>>(3)?.is_some())))?.collect::<Result<Vec<_>, _>>()?;
        Ok(all.into_iter().filter(|(a, net)| *net || added.contains(&a.app)).map(|a| a.0).collect())
    }
    pub fn add_app(&self, a: &Named, by_hand: bool) -> Res<()> {
        self.db.execute("INSERT INTO app(key, title, path) VALUES(?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET title = excluded.title, path = excluded.path", params![a.app, a.title, a.path])?;
        if by_hand { let mut l: Vec<String> = self.setting("added")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(); if !l.contains(&a.app) { l.push(a.app.clone()); self.set("added", &serde_json::to_string(&l)?)?; } }
        Ok(())
    }
    pub fn blocked(&self) -> Res<Vec<BlockedApp>> {
        let out = self.db.prepare_cached("SELECT key, title, path, since, tries, last, remote FROM blocked b JOIN app a ON a.id = b.app ORDER BY since DESC")?
            .query_map([], |r| Ok(BlockedApp { app: r.get(0)?, title: r.get(1)?, path: r.get(2)?, since: r.get(3)?, tries: r.get(4)?, last: r.get(5)?, remote: r.get(6)?, error: String::new() }))?.collect::<Result<_, _>>()?;
        Ok(out)
    }
    pub fn block(&self, app: &str, on: bool) -> Res<()> {
        if on { self.db.execute("INSERT INTO blocked(app, since) SELECT id, ?2 FROM app WHERE key = ?1 ON CONFLICT DO NOTHING", params![app, crate::now()])?; }
        else { self.db.execute("DELETE FROM blocked WHERE app = (SELECT id FROM app WHERE key = ?1)", [app])?; }
        Ok(())
    }
    pub fn tried(&self, app: &str, ts: i64, times: i64, remote: &str) -> Res<()> {
        self.db.execute("UPDATE blocked SET tries = tries + ?3, last = ?2, remote = ?4 WHERE app = (SELECT id FROM app WHERE key = ?1)", params![app, ts, times, remote])?;
        Ok(())
    }

    /// An empty name keeps the one that is known.
    pub fn device(&self, mac: &str, ip: &str, name: &str, ts: i64) -> Res<()> {
        self.db.prepare_cached("INSERT INTO device VALUES(?1, ?2, ?3, ?4, ?4) ON CONFLICT DO UPDATE SET ip = excluded.ip, last = excluded.last, name = CASE excluded.name WHEN '' THEN name ELSE excluded.name END")?.execute(params![mac, ip, name, ts])?;
        Ok(())
    }
    /// It is in the network at this moment. A phone sleeps for minutes, so short gaps count as stayed. An empty `mac` stands for this program looking.
    pub fn stays(&self, mac: &str, ip: &str, ts: i64) -> Res<()> {
        use rusqlite::OptionalExtension; let gap = if mac.is_empty() { WATCH_GAP } else { STAY_GAP }; let last: Option<(i64, i64, String)> = self.db.prepare_cached("SELECT begin, till, ip FROM stay WHERE mac = ?1 ORDER BY begin DESC LIMIT 1")?.query_row([mac], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
        match last { Some((b, t, i)) if i == ip && ts - t <= gap && ts >= b => { self.db.prepare_cached("UPDATE stay SET till = MAX(till, ?3) WHERE mac = ?1 AND begin = ?2")?.execute(params![mac, b, ts])?; } _ => { self.db.prepare_cached("INSERT INTO stay VALUES(?1, ?2, ?2, ?3) ON CONFLICT DO UPDATE SET ip = excluded.ip")?.execute(params![mac, ts, ip])?; } } Ok(())
    }
    pub fn stayed(&self, from: i64, to: i64, mac: Option<&str>) -> Res<Stays> {
        let mut all: Vec<Stay> = self.db.prepare_cached("SELECT mac, begin, till, ip FROM stay WHERE till >= ?1 AND begin <= ?2 AND (?3 IS NULL OR mac = ?3 OR mac = '') ORDER BY begin LIMIT 20000")?.query_map(params![from, to, mac], |r| Ok(Stay { mac: r.get(0)?, from: r.get(1)?, to: r.get(2)?, ip: r.get(3)? }))?.collect::<Result<_, _>>()?;
        let watched = all.iter().filter(|s| s.mac.is_empty()).map(|s| [s.from, s.to]).collect(); all.retain(|s| !s.mac.is_empty()); Ok(Stays { from, to, watched, all })
    }
    pub fn name_device(&self, mac: &str, name: Option<&str>, kind: Option<&str>, told: Option<&Told>) -> Res<()> {
        self.db.execute("INSERT INTO device_own(mac) VALUES(?1) ON CONFLICT DO NOTHING", [mac])?; let told = told.map(serde_json::to_string).transpose()?;
        self.db.execute("UPDATE device_own SET name = IFNULL(?2, name), kind = IFNULL(?3, kind), told = IFNULL(?4, told) WHERE mac = ?1", params![mac, name, kind, told])?; Ok(())
    }
    /// What went between this computer and one address, by app and port.
    pub fn talked(&self, ip: &str, from: i64) -> Res<Vec<Talk>> {
        Ok(self.db.prepare_cached("SELECT p.key, p.title, p.path, remote, ip, port, udp, MIN(first), MAX(last), SUM(rx), SUM(tx) FROM talk t JOIN app p ON p.id = t.app WHERE step = ?1 AND ts >= ?2 AND ip = ?3 GROUP BY t.app, port, udp ORDER BY SUM(rx) + SUM(tx) DESC LIMIT 60")?
            .query_map(params![HOUR, from / HOUR * HOUR, ip], |r| Ok(Talk { app: r.get(0)?, title: r.get(1)?, path: r.get(2)?, remote: r.get(3)?, ip: r.get(4)?, country: String::new(), owner: String::new(), port: r.get(5)?, udp: r.get(6)?, first: r.get(7)?, last: r.get(8)?, rx: r.get(9)?, tx: r.get(10)? }))?.collect::<Result<_, _>>()?)
    }
    pub fn devices(&self) -> Res<Vec<Device>> {
        let out = self.db.prepare_cached("SELECT mac, ip, d.name, first, last, IFNULL(o.name, ''), IFNULL(o.kind, ''), IFNULL(o.told, '') FROM device d LEFT JOIN device_own o USING(mac) ORDER BY last DESC, ip LIMIT 1000")?.query_map([], |r| Ok(Device { mac: r.get(0)?, ip: r.get(1)?, name: r.get(2)?, first: r.get(3)?, last: r.get(4)?, router: false, new: false, own: r.get(5)?, sure: r.get_ref(6)?.as_str().is_ok_and(|s| !s.is_empty()), kind: r.get(6)?, told: serde_json::from_str(r.get_ref(7)?.as_str().unwrap_or("")).unwrap_or_default() }))?.collect::<Result<_, _>>()?;
        Ok(out)
    }

    /// Stays in the file as Windows locked it. None: forget it.
    pub fn keep_secret(&self, key: &str, value: Option<&[u8]>) -> Res<()> {
        match value {
            Some(v) => { let v = crate::win::locked(v, true).ok_or("This computer could not lock the keys")?; self.db.execute("INSERT INTO secret VALUES(?1, ?2) ON CONFLICT DO UPDATE SET value = excluded.value", params![key, v])? }
            None => self.db.execute("DELETE FROM secret WHERE key = ?1", [key])?,
        };
        Ok(())
    }
    pub fn secret(&self, key: &str) -> Res<Option<Vec<u8>>> {
        use rusqlite::OptionalExtension;
        let v: Option<Vec<u8>> = self.db.query_row("SELECT value FROM secret WHERE key = ?1", [key], |r| r.get(0)).optional()?;
        v.map(|v| crate::win::locked(&v, false).ok_or_else(|| "These keys were locked by another computer. Add the file again.".into())).transpose()
    }

    /// When this file was made.
    pub fn born(&self) -> Res<i64> {
        self.db.execute("INSERT INTO setting VALUES('born', ?1) ON CONFLICT DO NOTHING", [crate::now().to_string()])?;
        Ok(self.setting("born")?.and_then(|v| v.parse().ok()).unwrap_or(0))
    }
    /// What the server told about addresses, so it is not asked for the same one again.
    pub fn keep_whose(&mut self, l: &[Whose]) -> Res<()> {
        let t = self.db.transaction()?;
        for w in l.iter().take(200).filter(|w| w.ip.parse::<std::net::IpAddr>().is_ok() && w.owner.len() <= 400 && w.data.len() <= 8192) { t.prepare_cached("INSERT OR REPLACE INTO address(ip, at, owner, data) VALUES(?1, ?2, ?3, ?4)")?.execute(params![w.ip, w.at, w.owner, w.data])?; }
        Ok(t.commit()?)
    }
    pub fn whose(&self, ips: &[String]) -> Res<Vec<Whose>> {
        use rusqlite::OptionalExtension; let mut q = self.db.prepare_cached("SELECT ip, at, owner, data FROM address WHERE ip = ?1")?; let mut o = vec![];
        for ip in ips { if let Some(w) = q.query_row([ip], |r| Ok(Whose { ip: r.get(0)?, at: r.get(1)?, owner: r.get(2)?, data: r.get(3)? })).optional()? { o.push(w); } } Ok(o)
    }
    /// Every address of a time, each once, the busiest first.
    pub fn addresses(&self, now: i64, from: i64, to: i64) -> Res<Vec<Address>> {
        let step = if to - from <= 6 * HOUR && from >= now - KEEP_TALK_FINE { FINE } else { HOUR }; let mut at: HashMap<String, usize> = HashMap::new(); let mut o: Vec<Address> = vec![];
        let mut q = self.db.prepare_cached("SELECT p.key, p.title, p.path, remote, ip, port, udp, MIN(first), MAX(last), SUM(rx), SUM(tx) FROM talk t JOIN app p ON p.id = t.app WHERE step = ?1 AND ts >= ?2 AND ts <= ?3 GROUP BY t.app, remote, ip, port, udp ORDER BY SUM(rx) + SUM(tx) DESC, MAX(last) DESC")?;
        for t in q.query_map(params![step, from / step * step, to], |r| Ok(Talk { app: r.get(0)?, title: r.get(1)?, path: r.get(2)?, remote: r.get(3)?, ip: r.get(4)?, port: r.get(5)?, udp: r.get(6)?, first: r.get(7)?, last: r.get(8)?, rx: r.get(9)?, tx: r.get(10)?, ..Default::default() }))? {
            // Many small ones may have been put together for one country: that is no address.
            let t = t?; if t.ip.is_empty() || crate::geo::is_land(&t.ip) { continue; } let app = (t.title.clone(), t.path.clone());
            match at.get(&t.ip) {
                Some(i) => { let a = &mut o[*i]; let k = &mut a.top; (k.first, k.last, k.rx, k.tx) = (k.first.min(t.first), k.last.max(t.last), k.rx + t.rx, k.tx + t.tx); if k.remote == k.ip { k.remote = t.remote; } if !a.apps.contains(&app) { a.apps.push(app); } }
                None => { if o.len() >= MOST_ADDRESSES { continue; } at.insert(t.ip.clone(), o.len()); o.push(Address { top: t, apps: vec![app], ..Default::default() }); }
            }
        }
        let mut q = self.db.prepare_cached("SELECT ip, at, owner, data FROM address")?; let mut l = q.query([])?;
        while let Some(r) = l.next()? { if let Some(i) = at.get(r.get_ref(0)?.as_str().unwrap_or("")) { let a = &mut o[*i]; (a.at, a.top.owner, a.data) = (r.get(1)?, r.get(2)?, r.get(3)?); } }
        o.sort_by(|a, b| (b.top.rx + b.top.tx).total_cmp(&(a.top.rx + a.top.tx))); Ok(o)
    }
    /// Writes the owner beside each address of the log.
    pub fn owners(&self, l: &mut [Talk]) -> Res<()> {
        use rusqlite::OptionalExtension; let mut q = self.db.prepare_cached("SELECT owner FROM address WHERE ip = ?1")?;
        for t in l.iter_mut().filter(|t| !t.ip.is_empty()) { t.owner = q.query_row([&t.ip], |r| r.get(0)).optional()?.unwrap_or_default(); } Ok(())
    }
    pub fn setting(&self, key: &str) -> Res<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(self.db.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set(&self, key: &str, value: &str) -> Res<()> {
        let n: i64 = self.db.query_row("SELECT COUNT(*) FROM setting WHERE key <> ?1", [key], |r| r.get(0))?;
        if key.len() > 64 || value.len() > 65536 || n >= MAX_SETTINGS { return Err("this setting is too large".into()); }
        self.db.execute("INSERT INTO setting VALUES(?1, ?2) ON CONFLICT DO UPDATE SET value = excluded.value", [key, value])?;
        Ok(())
    }

    pub fn unset(&self, key: &str) -> Res<()> { self.db.execute("DELETE FROM setting WHERE key = ?1", [key])?; Ok(()) }

    fn number(&self, key: &str) -> Option<f64> { self.setting(key).ok().flatten()?.parse().ok() }
    /// How far back every sample goes, in seconds.
    pub fn keeps_each(&self) -> i64 { self.number("sampleDays").map_or(KEEP_EACH, |d| d.clamp(1.0, 366.0) as i64 * 86400) }
    /// How far back the history goes, in seconds. The person decides; without a choice nothing is deleted.
    fn keeps(&self) -> Option<i64> { self.setting("keepDays").ok().flatten()?.parse::<i64>().ok().filter(|d| *d > 0).map(|d| d.clamp(7, 36500) * 86400) }
    pub fn forget_old(&self, now: i64) -> Res<()> {
        let long = self.keeps().map_or(i64::MIN / 4, |k| now - k);
        self.db.execute("DELETE FROM address WHERE at < ?1", [now - KEEP_WHOSE])?;
        self.db.execute("DELETE FROM app_time WHERE ts < ?1", [long])?; self.db.execute("DELETE FROM stay WHERE till < ?1", [long])?;
        self.db.execute("DELETE FROM part WHERE ts < ?1 OR ts < ?2 AND ts / 60 % 10 != 0", [long, now - 2 * 86400])?;
        for t in ["host_use", "app_use"] { for (step, keep) in [(FINE, now - KEEP_FINE), (COARSE, long)] { self.db.execute(&format!("DELETE FROM {t} WHERE step = ?1 AND ts < ?2"), params![step, keep])?; } }
        self.db.execute("DELETE FROM each WHERE ts < ?1", [(now - self.keeps_each()) * 1000])?;
        for (step, keep) in [(FINE, now - KEEP_TALK_FINE), (HOUR, long)] { self.db.execute("DELETE FROM talk WHERE step = ?1 AND ts < ?2", params![step, keep])?; }
        Ok(())
    }

    pub fn history(&self, now: i64, secs: i64, app: Option<&str>) -> Res<History> {
        let step = if secs <= 86400 { FINE } else { COARSE };
        let every = ((secs / MAX_POINTS).max(step) + step - 1) / step * step;
        // An app without a row used next to nothing, so the time still counts.
        let sql = match app {
            None => "SELECT ts / ?3 * ?3 b, SUM(cpu) / SUM(secs), MAX(cpu_max), SUM(ram) / SUM(secs), SUM(gpu) / SUM(secs), SUM(read) / SUM(secs), SUM(write) / SUM(secs), SUM(rx) / SUM(secs), SUM(tx) / SUM(secs), SUM(idle) > 0.5 * SUM(secs) FROM host_use WHERE step = ?1 AND ts >= ?2 AND ?4 IS NULL GROUP BY b ORDER BY b",
            Some(_) => "SELECT h.ts / ?3 * ?3 b, TOTAL(a.cpu) / SUM(h.secs), COALESCE(MAX(a.cpu / h.secs), 0), TOTAL(a.ram) / SUM(h.secs), TOTAL(a.gpu) / SUM(h.secs), TOTAL(a.read) / SUM(h.secs), TOTAL(a.write) / SUM(h.secs), TOTAL(a.rx) / SUM(h.secs), TOTAL(a.tx) / SUM(h.secs), SUM(h.idle) > 0.5 * SUM(h.secs)
                FROM host_use h LEFT JOIN app_use a ON a.step = h.step AND a.ts = h.ts AND a.app = (SELECT id FROM app WHERE key = ?4) WHERE h.step = ?1 AND h.ts >= ?2 GROUP BY b ORDER BY b",
        };
        let points = self.db.prepare_cached(sql)?.query_map(params![step, now - secs, every, app], |r| Ok(Point { ts: r.get(0)?, cpu: r.get(1)?, cpu_max: r.get(2)?, ram: r.get(3)?, gpu: r.get(4)?, read: r.get(5)?, write: r.get(6)?, rx: r.get(7)?, tx: r.get(8)?, idle: r.get(9)? }))?.collect::<Result<_, _>>()?;
        Ok(History { from: now - secs, to: now, step: every, points })
    }

    /// Who used what between two moments. Whole minutes, or ten of them when it is long ago.
    pub fn apps(&self, now: i64, from: i64, to: i64) -> Res<Vec<AppUse>> {
        let step = if to - from <= 86400 && from >= now - KEEP_FINE { FINE } else { COARSE };
        let from = from / step * step;
        let time: f64 = self.db.query_row("SELECT TOTAL(secs) FROM host_use WHERE step = ?1 AND ts >= ?2 AND ts <= ?3", params![step, from, to], |r| r.get(0))?;
        let time = time.max(1.0);
        let out = self.db.prepare_cached("SELECT p.key, p.title, p.path, SUM(cpu), SUM(ram), SUM(gpu), SUM(read), SUM(write), SUM(rx), SUM(tx) FROM app_use a JOIN app p ON p.id = a.app WHERE step = ?1 AND ts >= ?2 AND ts <= ?3 GROUP BY a.app")?
            .query_map(params![step, from, to], |r| Ok(AppUse { app: r.get(0)?, title: r.get(1)?, path: r.get(2)?, cpu: r.get::<_, f64>(3)? / time, ram: r.get::<_, f64>(4)? / time, gpu: r.get::<_, f64>(5)? / time, read: r.get::<_, f64>(6)? / time, write: r.get::<_, f64>(7)? / time, rx: r.get::<_, f64>(8)? / time, tx: r.get::<_, f64>(9)? / time }))?.collect::<Result<_, _>>()?;
        Ok(out)
    }

    /// When this day or month began here.
    pub fn began(&self, month: bool) -> Res<i64> { Ok(self.db.query_row("SELECT CAST(strftime('%s', 'now', 'localtime', ?1, 'utc') AS INTEGER)", [if month { "start of month" } else { "start of day" }], |r| r.get(0))?) }
    /// What an app, or without one everything, received and sent since then. The parts of ten minutes, and after the last of them the minutes.
    pub fn used(&self, app: &str, from: i64) -> Res<f64> {
        let last: i64 = self.db.query_row("SELECT COALESCE(MAX(ts), -600) + 600 FROM host_use WHERE step = ?1", [COARSE], |r| r.get(0))?; let mut sum = 0.0;
        for (step, at) in [(COARSE, from), (FINE, from.max(last))] { sum += if app.is_empty() { self.db.query_row("SELECT TOTAL(rx) + TOTAL(tx) FROM host_use WHERE step = ?1 AND ts >= ?2", params![step, at], |r| r.get::<_, f64>(0))? } else { self.db.query_row("SELECT TOTAL(rx) + TOTAL(tx) FROM app_use WHERE step = ?1 AND ts >= ?2 AND app = (SELECT id FROM app WHERE key = ?3)", params![step, at, app], |r| r.get::<_, f64>(0))? }; } Ok(sum)
    }

    /// Small charts for each app, or for each of its servers.
    pub fn waves(&self, now: i64, secs: i64, lines: bool, app: Option<&str>) -> Res<HashMap<String, Vec<[f32; 2]>>> {
        let step = if !lines { if secs <= 86400 { FINE } else { COARSE } } else if secs <= 6 * HOUR { FINE } else { HOUR };
        let n = (secs / step).clamp(2, WAVE);
        let (wide, from) = (secs as f64 / n as f64, now - secs);
        let (key, table) = if lines { ("p.key || char(10) || t.remote", "talk") } else { ("p.key", "app_use") };
        let mut out: HashMap<String, Vec<[f32; 2]>> = HashMap::new();
        let mut q = self.db.prepare_cached(&format!("SELECT {key} k, CAST((ts - ?2) / ?3 AS INTEGER) b, SUM(rx), SUM(tx) FROM {table} t JOIN app p ON p.id = t.app WHERE step = ?1 AND ts > ?2 AND rx + tx > 0 AND (?4 IS NULL OR p.key = ?4) GROUP BY k, b LIMIT 40000"))?;
        let mut rows = q.query(params![step, from, wide, app])?;
        while let Some(r) = rows.next()? {
            let i = r.get::<_, i64>(1)?.clamp(0, n - 1) as usize;
            out.entry(r.get(0)?).or_insert_with(|| vec![[0.0; 2]; n as usize])[i] = [(r.get::<_, f64>(2)? / wide) as f32, (r.get::<_, f64>(3)? / wide) as f32];
        }
        Ok(out)
    }

    pub fn talks(&self, now: i64, from: i64, to: i64, app: Option<&str>) -> Res<Vec<Talk>> {
        // Minutes for a short look, hours for a long one: adding up a week of minutes would take too long.
        let step = if to - from <= 6 * HOUR && from >= now - KEEP_TALK_FINE { FINE } else { HOUR };
        let out = self.db.prepare_cached("SELECT p.key, p.title, p.path, remote, ip, port, udp, MIN(first), MAX(last), SUM(rx), SUM(tx) FROM talk t JOIN app p ON p.id = t.app WHERE step = ?1 AND ts >= ?2 AND ts <= ?3 AND (?4 IS NULL OR p.key = ?4)
            GROUP BY t.app, remote, ip, port, udp ORDER BY SUM(rx) + SUM(tx) DESC, MAX(last) DESC")?
            .query_map(params![step, from / step * step, to, app], |r| Ok(Talk { app: r.get(0)?, title: r.get(1)?, path: r.get(2)?, remote: r.get(3)?, ip: r.get(4)?, country: String::new(), owner: String::new(), port: r.get(5)?, udp: r.get(6)?, first: r.get(7)?, last: r.get(8)?, rx: r.get(9)?, tx: r.get(10)? }))?.collect::<Result<_, _>>()?;
        Ok(few(out, MOST_TALKS))
    }
}
/// The busiest ones one by one, and all others together for each app and country. So no country is missing, however little went there.
fn few(mut l: Vec<Talk>, most: usize) -> Vec<Talk> {
    let rest = if l.len() > most { l.split_off(most) } else { return l };
    // Some of the first ones may be such a sum already.
    let mut at: HashMap<(String, String, u16, bool), usize> = l.iter().enumerate().filter(|(_, t)| t.remote == "others").map(|(i, t)| ((t.app.clone(), t.ip.clone(), t.port, t.udp), i)).collect();
    for mut t in rest {
        t.ip = crate::geo::of(&t.ip).into(); t.remote = "others".into();
        match at.get(&(t.app.clone(), t.ip.clone(), t.port, t.udp)) { Some(i) => { let o = &mut l[*i]; (o.first, o.last, o.rx, o.tx) = (o.first.min(t.first), o.last.max(t.last), o.rx + t.rx, o.tx + t.tx); } None => { at.insert((t.app.clone(), t.ip.clone(), t.port, t.udp), l.len()); l.push(t); } }
    } l
}

fn id(db: &Connection, ids: &mut HashMap<String, i64>, key: &str, who: &HashMap<String, AppId>) -> Res<i64> {
    if let Some(i) = ids.get(key) { return Ok(*i); }
    let (title, path) = who.get(key).map_or((key, ""), |a| (&a.title, &a.path));
    let i = db.query_row("INSERT INTO app(key, title, path) VALUES(?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET title = excluded.title, path = excluded.path RETURNING id", params![key, title, path], |r| r.get(0))?;
    ids.insert(key.into(), i);
    Ok(i)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store() -> Store { Store::with(Connection::open_in_memory().unwrap()).unwrap() }
    fn window(start: i64, secs: f64, cpu: f64, rx: f64) -> Window {
        let s = Sum { cpu: cpu * secs, rx, ..Default::default() };
        Window { start, secs, cpu_max: cpu, idle: 0.0, host: s.clone(), apps: [("a".to_string(), s)].into() }
    }
    #[test]
    fn remembers_what_was_added() {
        let s = store(); let one = |a: &str, t: &str| Named { app: a.into(), title: t.into(), path: format!(r"C:\{a}.exe") };
        s.add_app(&one("a", "A"), true).unwrap(); s.add_app(&one("b", "B"), false).unwrap(); s.add_app(&one("a", "A new"), true).unwrap();
        assert_eq!(s.programs().unwrap().iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["A new"]);
    }
    #[test]
    fn an_address_is_kept_and_forgotten() {
        let mut s = store(); let one = |ip: &str, at: i64| Whose { ip: ip.into(), at, owner: "Example".into(), data: "{}".into() };
        s.keep_whose(&[one("8.8.8.8", 10), one("not one", 10), one("1.1.1.1", KEEP_WHOSE)]).unwrap(); s.keep_whose(&[one("8.8.8.8", 20)]).unwrap();
        let ask = |s: &Store| s.whose(&["8.8.8.8".into(), "1.1.1.1".into(), "not one".into()]).unwrap().iter().map(|w| w.at).collect::<Vec<_>>(); assert_eq!(ask(&s), [20, KEEP_WHOSE]);
        let mut l = [Talk { ip: "8.8.8.8".into(), ..Default::default() }, Talk::default()]; s.owners(&mut l).unwrap(); assert_eq!((l[0].owner.as_str(), l[1].owner.as_str()), ("Example", "")); s.forget_old(KEEP_WHOSE + 30).unwrap(); assert_eq!(ask(&s), [KEEP_WHOSE]);
    }
    /// One line for one address, whatever apps and ports it was used with, and what the server told beside it.
    #[test]
    fn every_address_stands_there_once() {
        let mut s = store(); for (i, k) in ["a", "b"].iter().enumerate() { s.db.execute("INSERT INTO app(id, key, title, path) VALUES(?1, ?2, ?2, ?2)", params![i as i64 + 90, k]).unwrap(); }
        for (app, name, ip, port, rx) in [(90, "8.8.8.8", "8.8.8.8", 443, 5.0), (91, "dns.example", "8.8.8.8", 53, 3.0), (90, "x", "9.9.9.9", 443, 90.0), (90, "others", "US", 0, 900.0)] { s.db.execute("INSERT INTO talk VALUES(3600, 7200, ?1, ?2, ?3, ?4, 0, 7300, 7400, ?5, 1)", params![app, name, ip, port, rx]).unwrap(); }
        s.keep_whose(&[Whose { ip: "8.8.8.8".into(), at: 10, owner: "Example".into(), data: "{}".into() }]).unwrap(); let l = s.addresses(9000, 0, 9000).unwrap_or_default(); let l = if l.is_empty() { s.addresses(9000 + 10 * 86400, 0, 9000).unwrap() } else { l };
        assert_eq!(l.iter().map(|a| a.top.ip.as_str()).collect::<Vec<_>>(), ["9.9.9.9", "8.8.8.8"]); let a = &l[1]; assert_eq!((a.top.rx, a.top.tx, a.top.remote.as_str(), a.top.app.as_str(), a.apps.len(), a.top.owner.as_str(), a.at), (8.0, 2.0, "dns.example", "a", 2, "Example", 10)); assert!(l[0].data.is_empty());
    }
    #[test]
    fn halves_of_a_minute_add_up() {
        let (mut s, who) = (store(), HashMap::new());
        s.write_use(FINE, &window(6000, 30.0, 10.0, 300.0), &who).unwrap();
        s.write_use(FINE, &window(6000, 30.0, 30.0, 300.0), &who).unwrap();
        let mut idle = window(6060, 60.0, 0.0, 0.0);
        idle.host.cpu = 60.0;
        s.write_use(FINE, &idle, &who).unwrap();
        for app in [None, Some("a")] {
            let h = s.history(6100, 3600, app).unwrap();
            assert_eq!((h.points.len(), h.points[0].cpu, h.points[0].rx), (2, 20.0, 10.0), "{app:?}");
        }
        assert_eq!(s.history(6100, 3600, None).unwrap().points[0].cpu_max, 30.0);
        assert_eq!(s.history(6100, 3600, Some("a")).unwrap().points[1].cpu, 0.0);
        let a = &s.apps(6100, 2500, 6100).unwrap()[0];
        assert_eq!((a.cpu, a.rx), (10.0, 5.0)); // half of the recorded time it did nothing
    }
    #[test]
    fn log_adds_up_and_stays_small() {
        let (mut s, who) = (store(), HashMap::new());
        let line = |app: &str, remote: String| Line { app: app.into(), remote, ip: "1.2.3.4".into(), port: 443, udp: false };
        let one: Lines = [(line("a", "x.org".into()), (5.0, 1.0))].into();
        s.write_talk(7200, &one, &who).unwrap();
        s.write_talk(7300, &one, &who).unwrap();
        let e = s.talks(7300, 7200, 7300, Some("a")).unwrap();
        assert_eq!((e.len(), e[0].rx, e[0].first, e[0].last), (1, 10.0, 7200, 7300));
        assert_eq!(s.talks(7300, 7260, 7300, None).unwrap()[0].rx, 5.0); // only the second minute
        assert_eq!(s.talks(7300, 0, 7300 + 7 * HOUR, None).unwrap()[0].rx, 10.0); // by the hour, not twice
        let many: Lines = (0..500).map(|i| (line("b", format!("h{i}")), (1.0, 0.0))).collect();
        s.write_talk(7300, &many, &who).unwrap();
        let e = s.talks(7300, 7200, 7300, Some("b")).unwrap();
        assert_eq!((e.len(), e.iter().map(|e| e.rx).sum::<f64>()), (SERVERS_PER_APP + 1, 500.0));
    }
    #[test]
    fn no_country_gets_lost() {
        let (mut s, who) = (store(), HashMap::new()); let line = |i: usize, ip: &str| Line { app: "a".into(), remote: format!("h{i}"), ip: ip.into(), port: 443, udp: false };
        let mut many: Lines = (0..300).map(|i| (line(i, "8.8.8.8"), (100.0, 0.0))).collect(); many.insert(line(900, "193.0.6.139"), (1.0, 0.0)); many.insert(line(901, "202.4.96.1"), (0.0, 0.0));
        s.write_talk(7300, &many, &who).unwrap(); let lands = |l: &[Talk]| l.iter().map(|t| crate::geo::of(&t.ip).to_string()).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        let l = s.talks(7300, 7200, 7300, None).unwrap(); assert_eq!(lands(&l), ["BD", "NL", "US"]);
        let f = few(l, 10); assert_eq!((lands(&f), f.iter().map(|t| t.rx).sum::<f64>(), f.len()), (vec!["BD".to_string(), "NL".into(), "US".into()], 30001.0, 10 + 3)); // the rest of the US by its port, and one line for each other country
    }
    #[test]
    fn remembers_apps_events_and_settings() {
        let mut s = store();
        let a = AppId { key: "a".into(), title: "A".into(), publisher: "P".into(), ..Default::default() };
        s.remember(&a, &Known { stamp: "1".into(), first_net: Some(5), ports: vec![80, 443] }).unwrap();
        assert_eq!(s.known().unwrap()["a"].ports, [80, 443]);
        assert_eq!((s.about("a").unwrap().publisher.as_str(), s.about("a").unwrap().first_net), ("P", Some(5)));
        s.event(9, &EventKind::PortOpened, &a, "80").unwrap();
        assert_eq!((s.events(10).unwrap()[0].kind.clone(), s.events(10).unwrap()[0].ts), (EventKind::PortOpened, 9));
        s.set("theme", "dark").unwrap();
        s.set("theme", "light").unwrap();
        assert_eq!((s.setting("theme").unwrap().as_deref(), s.setting("no").unwrap()), (Some("light"), None));
        assert!(s.set("k", &"x".repeat(70_000)).is_err());
    }
    #[test]
    fn waves_have_the_right_height() {
        let (mut s, who) = (store(), HashMap::new());
        s.write_use(FINE, &window(3600, 60.0, 1.0, 9000.0), &who).unwrap();
        let w = s.waves(7200, 3601, false, None).unwrap();
        assert_eq!(w["a"].len(), WAVE as usize);
        assert!((w["a"].iter().map(|v| v[0] as f64).sum::<f64>() * 3601.0 / WAVE as f64 - 9000.0).abs() < 1.0);
        s.write_talk(7000, &[(Line { app: "a".into(), remote: "x".into(), ip: "1.1.1.1".into(), port: 1, udp: false }, (5.0, 5.0))].into(), &who).unwrap();
        assert!(s.waves(7200, 3600, true, Some("a")).unwrap().contains_key("a\nx") && s.waves(7200, 3600, true, Some("b")).unwrap().is_empty());
    }
    #[test]
    fn blocked_apps_devices_and_secrets() {
        let mut s = store();
        s.remember(&AppId { key: "a".into(), title: "A".into(), ..Default::default() }, &Known::default()).unwrap();
        s.block("a", true).unwrap();
        s.block("a", true).unwrap();
        s.tried("a", 9, 3, "x").unwrap();
        s.tried("a", 10, 2, "y").unwrap();
        let b = s.blocked().unwrap();
        assert_eq!((b.len(), b[0].tries, b[0].last, b[0].remote.as_str()), (1, 5, Some(10), "y"));
        s.block("a", false).unwrap();
        assert!(s.blocked().unwrap().is_empty());
        s.device("AA", "10.0.0.2", "phone", 5).unwrap();
        s.device("AA", "10.0.0.3", "", 8).unwrap();
        let d = &s.devices().unwrap()[0];
        assert_eq!((d.ip.as_str(), d.name.as_str(), d.first, d.last), ("10.0.0.3", "phone", 5, 8));
        // It came, slept for a moment, went, came back, and got another address.
        for (t, ip) in [(1000, "a"), (1030, "a"), (1700, "a"), (9000, "a"), (9030, "b")] { s.stays("AA", ip, t).unwrap(); } for t in [1000, 1030, 1100, 9000] { s.stays("", "", t).unwrap(); }
        let l = s.stayed(0, 10000, Some("AA")).unwrap(); assert_eq!(l.all.iter().map(|s| (s.from, s.to, s.ip.as_str())).collect::<Vec<_>>(), [(1000, 1700, "a"), (9000, 9000, "a"), (9030, 9030, "b")]); assert_eq!(l.watched, [[1000, 1100], [9000, 9000]]);
        assert!(s.stayed(2000, 8000, None).unwrap().all.is_empty() && s.stayed(0, 10000, Some("BB")).unwrap().all.is_empty());
        s.name_device("AA", Some("Mine"), None, None).unwrap(); s.name_device("AA", None, Some("phone"), Some(&Told { model: "One".into(), ..Default::default() })).unwrap(); let d = &s.devices().unwrap()[0]; assert_eq!((d.own.as_str(), d.kind.as_str(), d.sure, d.told.model.as_str(), d.name.as_str()), ("Mine", "phone", true, "One", "phone"));
        s.keep_secret("vpn", Some(b"key")).unwrap();
        assert_eq!(s.secret("vpn").unwrap().unwrap(), b"key");
        assert_ne!(s.db.query_row("SELECT value FROM secret", [], |r| r.get::<_, Vec<u8>>(0)).unwrap(), b"key");
        s.keep_secret("vpn", None).unwrap();
        assert!(s.secret("vpn").unwrap().is_none());
    }
    #[test]
    fn counts_the_time_of_an_app() {
        let (mut s, who) = (store(), HashMap::new());
        for _ in 0..2 { s.write_time(7300, &[("a".to_string(), (30.0, 5.0)), ("b".to_string(), (0.0, 60.0))].into(), &who).unwrap(); }
        s.write_time(20000, &[("a".to_string(), (1.0, 0.0))].into(), &who).unwrap();
        let t = s.times(7200, 9000).unwrap();
        assert_eq!((t[0].app.as_str(), t[0].front, t[0].back, t[1].back), ("a", 60.0, 10.0, 120.0));
        // Without a choice it stays, however old it is.
        s.forget_old(7300 + 4000 * 86400).unwrap(); assert_eq!(s.times(0, 90000).unwrap().len(), 2);
        s.set("keepDays", "0").unwrap(); s.forget_old(7300 + 4000 * 86400).unwrap(); assert_eq!(s.times(0, 90000).unwrap().len(), 2);
        s.set("keepDays", "90").unwrap(); s.forget_old(7300 + 90 * 86400 + 10).unwrap();
        assert_eq!(s.times(0, 90000).unwrap().len(), 1);
    }
    #[test]
    fn knows_why() {
        let (mut s, who) = (store(), HashMap::new());
        let l = |app: &str| Line { app: app.into(), remote: "a.example".into(), ip: "1.2.3.4".into(), port: 443, udp: false };
        s.write_talk(1000, &[(l("a"), (5.0, 7.0)), (l("b"), (1.0, 1.0))].into(), &who).unwrap();
        s.write_talk(200_000, &[(l("a"), (5.0, 7.0))].into(), &who).unwrap();
        let w = s.met("a", "1.2.3.4").unwrap();
        assert_eq!((w.first.is_some(), w.days, w.rx, w.tx, w.others.as_slice()), (true, 2, 10.0, 14.0, &["b".to_string()][..]));
        assert_eq!(s.met("a", "9.9.9.9").unwrap(), Why::default());
    }
    #[test]
    fn keeps_samples_as_fine_and_as_long_as_wanted() {
        let s = Store::with(Connection::open_in_memory().unwrap()).unwrap(); let l: Vec<Point> = (0..20).map(|i| Point { ts: 1000.0 + i as f64 / 2.0, cpu: i as f64, cpu_max: i as f64, rx: 8.0, ..Default::default() }).collect();
        s.write_each(&l).unwrap(); assert_eq!(s.each(0.0, 2000.0).unwrap().len(), 20); s.db.execute("DELETE FROM each", []).unwrap();
        s.set("sampleSecs", "5").unwrap(); s.write_each(&l).unwrap(); let c = s.each(0.0, 2000.0).unwrap(); assert_eq!(c.iter().map(|p| (p.ts, p.cpu, p.rx)).collect::<Vec<_>>(), [(1000.0, 4.5, 8.0), (1005.0, 14.5, 8.0)]);
        s.forget_old(1000 + 3 * 86400).unwrap(); assert!(s.each(0.0, 2000.0).unwrap().is_empty()); s.set("sampleDays", "365").unwrap(); s.write_each(&l).unwrap(); s.forget_old(1000 + 300 * 86400).unwrap(); assert_eq!(s.each(0.0, 2000.0).unwrap().len(), 2);
    }
    #[test]
    fn forgets() {
        let mut s = store();
        s.write_use(FINE, &window(6000, 60.0, 10.0, 1.0), &HashMap::new()).unwrap();
        s.forget_old(6000 + KEEP_FINE + 61).unwrap();
        assert!(s.apps(6000, 2400, 6000).unwrap().is_empty());
        let l: Vec<Point> = (0..120).map(|i| Point { ts: 9000.25 + i as f64 / 2.0, cpu: i as f64, cpu_max: i as f64, rx: 5e9, idle: i > 100, ..Default::default() }).collect();
        s.write_each(&l).unwrap();
        assert_eq!(s.each(9001.0, 9002.0).unwrap(), l[2..4]);
        assert!(s.each(0.0, 1e9).unwrap()[119].idle);
        s.forget_old(9100 + KEEP_EACH).unwrap();
        assert!(s.each(0.0, 1e9).unwrap().is_empty());
    }
}
