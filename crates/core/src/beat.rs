// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What players look at: how many pictures a second an app shows, and how long a small packet is on its way.
//! Both are only measured while the overlay shows them.
use crate::model::Frames;
use std::{collections::{HashMap, VecDeque}, net::Ipv4Addr, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::Duration};

/// A tenth of a millionth of a second, as Windows counts.
const SEC: i64 = 10_000_000;
/// The worst pictures are looked for in this many seconds.
const LONG: i64 = 10;
/// `apps`: the moments of the pictures, by process and by what they are drawn on. One app can draw on several at once, as browsers do,
/// and those are not added together. `None`: told by the system itself, not by the graphics library.
#[derive(Default)]
struct State { apps: HashMap<(u32, Option<u64>), VecDeque<i64>>, last: i64 }
static STATE: Mutex<Option<State>> = Mutex::new(None);
pub static FRAMES: AtomicBool = AtomicBool::new(false);
/// One thread is enough, also when it is chosen again before the last one ended.
static ALIVE: AtomicBool = AtomicBool::new(false);
static PING: AtomicBool = AtomicBool::new(false);
static WAY: Mutex<Option<f64>> = Mutex::new(None);

/// `shown`: the list of what the overlay shows, as it is kept.
pub fn wants(shown: &str) {
    let has = |k: &str| shown.contains(&format!("\"{k}\"")); let frames = ["fps", "low"].iter().any(|k| has(k)); FRAMES.store(frames, Relaxed); if !frames { *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None; }
    if has("ping") { PING.store(true, Relaxed); if !ALIVE.swap(true, Relaxed) { std::thread::spawn(ping); } } else { PING.store(false, Relaxed); }
}
/// Every two seconds one ping to a server that stands near everybody.
fn ping() {
    while PING.load(Relaxed) { let (l, _) = crate::win::line::pings(Ipv4Addr::new(1, 1, 1, 1), 1, Duration::ZERO, || true); *WAY.lock().unwrap_or_else(|e| e.into_inner()) = l.first().copied(); std::thread::sleep(Duration::from_secs(2)); }
    *WAY.lock().unwrap_or_else(|e| e.into_inner()) = None;
    ALIVE.store(false, Relaxed);
}
pub fn way() -> Option<f64> { *WAY.lock().unwrap_or_else(|e| e.into_inner()) }
/// One picture is ready.
#[allow(dead_code)]
pub fn picture(pid: u32, on: Option<u64>, at: i64) { if FRAMES.load(Relaxed) { STATE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().add(pid, on, at); } }
pub fn frames() -> Vec<Frames> { STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map_or(vec![], |s| s.read()) }

impl State {
    fn add(&mut self, pid: u32, on: Option<u64>, at: i64) {
        self.last = self.last.max(at); if self.apps.len() > 200 && !self.apps.contains_key(&(pid, on)) { return; }
        let l = self.apps.entry((pid, on)).or_default(); l.push_back(at); while l.len() > 8000 || l.front().is_some_and(|f| at - f > LONG * SEC) { l.pop_front(); }
    }
    fn read(&mut self) -> Vec<Frames> {
        let last = self.last; self.apps.retain(|_, l| l.back().is_some_and(|b| last - b < LONG * SEC)); let mut best: HashMap<u32, (bool, Frames)> = HashMap::new();
        for ((pid, on), l) in &self.apps {
            let Some(end) = l.back().copied() else { continue }; let from = l.partition_point(|t| *t < end - SEC); let n = l.len() - from; if n < 2 { continue; }
            let fps = (n - 1) as f64 * SEC as f64 / (end - l[from]).max(1) as f64;
            let mut gaps: Vec<i64> = l.iter().zip(l.iter().skip(1)).map(|(a, b)| b - a).collect(); gaps.sort_unstable_by_key(|g| std::cmp::Reverse(*g)); let worst = gaps.len().div_ceil(100); let mean = gaps[..worst].iter().sum::<i64>() as f64 / worst as f64;
            // What stands still for a moment has no pictures, but is not gone yet, so the overlay does not jump.
            let fps = if last - end < 2 * SEC { fps } else { 0.0 };
            // The library says it once for each picture, so it counts before the system. Of several the fastest counts.
            let one = (on.is_some(), Frames { pid: *pid, fps, low: (SEC as f64 / mean.max(1.0)).min(fps) }); if best.get(pid).is_none_or(|b| (one.0, one.1.fps) > (b.0, b.1.fps)) { best.insert(*pid, one); }
        }
        best.into_values().map(|b| b.1).collect()
    }
}

#[test]
fn counts_pictures() {
    let mut s = State::default(); let step = SEC / 100;
    // A hundred a second, and once it hung for a tenth of a second.
    let mut at = 0; for i in 0..500 { at += if i == 200 { SEC / 10 } else { step }; s.add(7, None, at); s.add(7, Some(1), at + 1); if i % 2 == 0 { s.add(7, Some(2), at + 3); } s.add(7, None, at + 2); } s.add(9, None, 5);
    let l = s.read(); assert_eq!(l.len(), 1); let f = &l[0]; assert!(f.pid == 7 && (f.fps - 100.0).abs() < 1.0 && f.low > 25.0 && f.low < 40.0, "{f:?}");
    // It stopped: another one goes on.
    for i in 0..1200 { s.add(8, None, at + i * step); } assert_eq!(s.read().iter().map(|f| f.pid).collect::<Vec<_>>(), [8]);
    // A page that stands still is told with no pictures for a while, and then no more.
    let mut s = State::default(); for i in 0..50 { s.add(1, Some(1), i * step); } s.add(2, None, 5 * SEC); assert!(s.read().iter().any(|f| f.pid == 1 && f.fps == 0.0)); s.add(2, None, 20 * SEC); assert!(s.read().iter().all(|f| f.pid != 1));
}
