// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What graphics cards, NPUs and disks say about themselves, whoever made them.
use crate::model::{Card, Drive, Health};
use std::{collections::HashMap, sync::{Arc, Mutex, Weak}, time::Duration};
#[cfg(target_os = "linux")]
#[path = "cards_linux.rs"]
mod cards;
#[cfg(target_os = "macos")]
#[path = "cards_mac.rs"]
mod cards;
#[path = "nvidia.rs"]
#[cfg(target_os = "linux")]
mod nvidia;

#[derive(Default, Clone)]
pub struct Sensed { pub cards: Vec<Card>, pub disks: Vec<Drive> }
/// The graphics cards together. `of`: process -> (percent, bytes on the card).
#[derive(Default, Clone, Debug)]
pub struct Graphics { pub load: Option<f64>, pub ram: u64, pub of: HashMap<u32, (f64, u64)> }
static NOW: Mutex<Option<Graphics>> = Mutex::new(None);
pub fn graphics() -> Graphics { NOW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default() }

/// Asks on a thread of its own, because a disk that sleeps may take its time.
pub struct Sensors(Arc<Mutex<Sensed>>);
impl Sensors {
    pub fn start() -> Sensors {
        let all = Arc::new(Mutex::new(Sensed::default())); let w: Weak<Mutex<Sensed>> = Arc::downgrade(&all);
        let _ = std::thread::Builder::new().name("sensors".into()).spawn(move || {
            let (mut from, mut n) = (cards::Cards::open(), 0u32);
            loop {
                let (cards, mut of) = from.read(); #[cfg(target_os = "linux")] of.retain(|p, _| std::path::Path::new("/proc").join(p.to_string()).exists()); #[cfg(target_os = "macos")] of.shrink_to_fit(); let disks = (n % 5 == 0).then(cards::drives); n += 1; let Some(a) = w.upgrade() else { return };
                // An NPU is not a graphics card, so it does not count as one in the sum.
                let real = || cards.iter().filter(|c| !c.npu); *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(Graphics { load: real().filter_map(|c| c.load).reduce(f64::max), ram: real().map(|c| c.ram_used).sum(), of });
                { let mut a = a.lock().unwrap_or_else(|e| e.into_inner()); a.cards = cards; if let Some(d) = disks { a.disks = d; } } drop(a); std::thread::sleep(Duration::from_secs(2));
            }
        });
        Sensors(all)
    }
    pub fn now(&self) -> Sensed { self.0.lock().unwrap_or_else(|e| e.into_inner()).clone() }
}
/// How a disk is wearing is only told to the administrator here. Its name, kind and temperature everybody may know.
pub fn health() -> Vec<Health> { cards::drives().into_iter().map(|d| Health { number: d.number, name: d.name, solid: d.solid, heat: d.heat, ..Default::default() }).collect() }

#[test]
fn asks_without_breaking() {
    let s = Sensors::start(); std::thread::sleep(Duration::from_millis(4500)); let n = s.now(); println!("{:?}\n{:?}\n{:?}", n.cards, n.disks, graphics());
    assert!(n.cards.iter().all(|c| !c.name.is_empty() && c.heat.is_none_or(|h| (1.0..130.0).contains(&h)) && c.load.is_none_or(|l| (0.0..=100.0).contains(&l))));
}
