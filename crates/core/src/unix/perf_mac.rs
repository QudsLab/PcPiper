// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Numbers of the whole computer, as macOS tells them.
use super::{cf::{Device, Where}, told};
use crate::model::{Battery, Volume};
use std::{collections::HashMap, ffi::CStr, time::Instant};

fn sys<T: Copy>(name: &CStr) -> Option<T> { let mut v = std::mem::MaybeUninit::<T>::zeroed(); let mut n = size_of::<T>(); unsafe { (libc::sysctlbyname(name.as_ptr(), v.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) == 0 && n == size_of::<T>()).then(|| v.assume_init()) } }
pub(super) fn sys_text(name: &CStr) -> String { let mut b = [0u8; 256]; let mut n = 256usize; if unsafe { libc::sysctlbyname(name.as_ptr(), b.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) } != 0 { return String::new(); } String::from_utf8_lossy(b[..n.min(256)].split(|c| *c == 0).next().unwrap_or(&[])).trim().into() }
pub fn processors() -> u32 { sys::<i32>(c"hw.logicalcpu").unwrap_or(1).max(1) as u32 }
/// None: this computer has no battery.
pub fn battery() -> Option<Battery> {
    let l = Device::all("AppleSmartBattery"); let d = l.first()?; let n = |k: &str| d.get(k, Where::Here).and_then(|v| v.number()); if n("BatteryInstalled") == Some(0.0) { return None; }
    let raw = |k: &str| n(k).filter(|v| *v > 0.0); let volt = n("Voltage").unwrap_or(0.0) / 1000.0; let (now, full) = (raw("AppleRawCurrentCapacity"), raw("AppleRawMaxCapacity")); let level = n("CurrentCapacity")? / n("MaxCapacity").filter(|m| *m > 0.0)? * 100.0;
    // The current stands there as a number without a sign.
    let amps = n("InstantAmperage").or(n("Amperage")).map_or(0.0, |a| if a > 9e18 { a - 18446744073709551616.0 } else { a }) / 1000.0; let watts = if amps.abs() < 60.0 { amps * volt } else { 0.0 }; let plugged = n("ExternalConnected") == Some(1.0);
    Some(Battery { level: level.clamp(0.0, 100.0), plugged, charging: n("IsCharging") == Some(1.0), watts, left: if plugged { None } else { n("TimeRemaining").filter(|m| (1.0..6000.0).contains(m)).map(|m| m as u64 * 60).or_else(|| Some((now? / 1000.0 * volt / -watts.min(-0.5) * 3600.0) as u64)) }, capacity: (full.unwrap_or(0.0) * volt) as u64 })
}
pub fn up_secs() -> u64 { sys::<libc::timeval>(c"kern.boottime").map_or(0, |t| (crate::now() - t.tv_sec).max(0) as u64) }
fn port() -> u32 { extern "C" { fn mach_host_self() -> u32; } static P: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); *P.get_or_init(|| unsafe { mach_host_self() }) }

/// (used, total, promised, most that can be promised)
pub fn memory() -> (u64, u64, u64, u64) {
    let total = sys::<u64>(c"hw.memsize").unwrap_or(0); let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(1) as u64;
    let mut v: libc::vm_statistics64 = unsafe { std::mem::zeroed() }; let mut n = (size_of::<libc::vm_statistics64>() / 4) as u32; if unsafe { libc::host_statistics64(port(), libc::HOST_VM_INFO64, (&mut v as *mut libc::vm_statistics64).cast(), &mut n) } != 0 { return (0, total, 0, total); }
    // As the Activity Monitor counts it: what apps have, what can not be moved, and what is compressed.
    let used = ((v.internal_page_count as u64).saturating_sub(v.purgeable_count as u64) + v.wire_count as u64 + v.compressor_page_count as u64) * page; let swap = sys::<[u64; 4]>(c"vm.swapusage").unwrap_or_default();
    (used.min(total), total, used.min(total) + swap[2], total + swap[0])
}
pub fn volumes() -> Vec<Volume> {
    let mut l: *mut libc::statfs = std::ptr::null_mut(); let n = unsafe { libc::getmntinfo(&mut l, libc::MNT_NOWAIT) }; if n <= 0 || l.is_null() { return vec![]; } let say = |b: &[libc::c_char]| unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().into_owned();
    unsafe { std::slice::from_raw_parts(l, n as usize) }.iter().filter_map(|s| {
        let (at, dev) = (say(&s.f_mntonname), say(&s.f_mntfromname)); if !dev.starts_with("/dev/disk") || s.f_blocks == 0 || at != "/" && !at.starts_with("/Volumes/") { return None; }
        let unit = s.f_bsize as u64; let label = if at == "/" { "Macintosh HD".into() } else { at.rsplit('/').next()?.to_string() };
        Some(Volume { name: at, label, format: say(&s.f_fstypename), used: (s.f_blocks - s.f_bavail.min(s.f_blocks)) * unit, total: s.f_blocks * unit, disk: Some(whole_of(&dev)) })
    }).collect()
}
/// A volume of APFS lies on a disk that is only made up; the real one stands above it.
fn whole_of(dev: &str) -> u32 {
    type Known = std::collections::HashMap<String, u32>; static KNOWN: std::sync::Mutex<Option<Known>> = std::sync::Mutex::new(None); let mut g = KNOWN.lock().unwrap_or_else(|e| e.into_inner()); let g = g.get_or_insert_default(); if let Some(n) = g.get(dev) { return *n; }
    let own = |s: &str| s.trim_start_matches("/dev/").strip_prefix("disk").and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok()); let t = told("/usr/sbin/diskutil", &["info", dev]);
    let n = t.lines().find_map(|l| l.trim().strip_prefix("APFS Physical Store:")).and_then(|v| own(v.trim())).or(own(dev)).unwrap_or(0); g.insert(dev.into(), n); n
}

#[derive(Default, Debug)]
pub struct Perf { pub cores: Vec<f64>, pub gpu: Option<f64>, pub gpu_ram: u64, pub board: Option<f64>, pub gpu_of: HashMap<u32, (f64, u64)>, pub cards: HashMap<(i32, u32), (f64, u64)> }
/// For each core: (all time, idle time)
fn times() -> Vec<(u64, u64)> {
    extern "C" { fn host_processor_info(host: u32, flavor: i32, count: *mut u32, info: *mut *mut i32, n: *mut u32) -> i32; fn vm_deallocate(task: u32, at: usize, size: usize) -> i32; static mach_task_self_: u32; }
    unsafe {
        let (mut count, mut info, mut n) = (0u32, std::ptr::null_mut::<i32>(), 0u32); if host_processor_info(port(), 2, &mut count, &mut info, &mut n) != 0 || info.is_null() { return vec![]; } // 2: PROCESSOR_CPU_LOAD_INFO
        let out = std::slice::from_raw_parts(info as *const u32, n as usize).chunks_exact(4).map(|c| (c.iter().map(|v| *v as u64).sum(), c[2] as u64)).collect(); vm_deallocate(mach_task_self_, info as usize, n as usize * 4); out // user, system, idle, nice
    }
}
fn share(new: (u64, u64), old: (u64, u64)) -> f64 { let all = new.0.saturating_sub(old.0); if all == 0 { 0.0 } else { (100.0 - new.1.saturating_sub(old.1) as f64 / all as f64 * 100.0).clamp(0.0, 100.0) } }
pub struct Counters { was: Vec<(u64, u64)> }
impl Counters {
    pub fn new() -> Counters { Counters { was: times() } }
    pub fn read(&mut self) -> Perf { let now = times(); let cores = now.iter().enumerate().map(|(i, n)| share(*n, self.was.get(i).copied().unwrap_or(*n))).collect(); self.was = now; let g = super::sensors::graphics(); Perf { cores, gpu: g.load, gpu_ram: g.ram, gpu_of: g.of, ..Default::default() } }
}
impl Default for Counters { fn default() -> Self { Counters::new() } }

/// What can be asked twice a second without anybody noticing: the whole computer, not its processes.
#[derive(Clone, Debug, Default)]
pub struct Beat { pub secs: f64, pub cpu: f64, pub read: f64, pub write: f64, pub rx: f64, pub tx: f64, /** Number, read, written, percent of the time it was busy. */ pub disks: Vec<(u32, f64, f64, f64)> }
pub struct Pulse { cpu: (u64, u64), net: (u64, u64), numbers: HashMap<u64, u32>, disks: HashMap<u32, [f64; 3]>, at: Instant }
fn total() -> (u64, u64) { times().iter().fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1)) }
/// Number of the disk -> bytes read and written, and nanoseconds in which it worked.
fn moved(numbers: &mut HashMap<u64, u32>) -> HashMap<u32, [f64; 3]> {
    Device::all("IOBlockStorageDriver").into_iter().filter_map(|d| {
        let n = match numbers.get(&d.id()) { Some(n) => *n, None => { let n = number_of(&d)?; numbers.insert(d.id(), n); n } }; let s = d.get("Statistics", Where::Here)?; let v = |k: &str| s.number_of(k).unwrap_or(0.0); Some((n, [v("Bytes (Read)"), v("Bytes (Write)"), v("Total Time (Read)") + v("Total Time (Write)")]))
    }).collect()
}
pub(super) fn number_of(d: &Device) -> Option<u32> { d.get("BSD Name", Where::Below)?.text()?.strip_prefix("disk")?.split('s').next()?.parse().ok() }
impl Pulse {
    pub fn new() -> Pulse { let mut numbers = HashMap::new(); Pulse { cpu: total(), net: super::net::card_bytes(), disks: moved(&mut numbers), numbers, at: Instant::now() } }
    /// The averages since the last time.
    pub fn beat(&mut self) -> Beat {
        let (secs, cpu, net, d) = (self.at.elapsed().as_secs_f64().max(1e-3), total(), super::net::card_bytes(), moved(&mut self.numbers)); let per = |new: u64, old: u64| new.saturating_sub(old) as f64 / secs;
        let mut b = Beat { secs, cpu: share(cpu, self.cpu), rx: per(net.0, self.net.0), tx: per(net.1, self.net.1), ..Default::default() };
        for (n, v) in &d { let old = self.disks.get(n).unwrap_or(v); let grew = |i: usize| (v[i] - old[i]).max(0.0) / secs; b.read += grew(0); b.write += grew(1); b.disks.push((*n, grew(0), grew(1), (grew(2) / 1e7).min(100.0))); } b.disks.sort_by_key(|d| d.0);
        (self.cpu, self.net, self.disks, self.at) = (cpu, net, d, Instant::now()); b
    }
}
impl Default for Pulse { fn default() -> Self { Pulse::new() } }
/// The name of this computer.
pub fn computer() -> String { let n = sys_text(c"kern.hostname"); n.strip_suffix(".local").unwrap_or(&n).into() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_make_sense() {
        let (used, total, _, most) = memory(); assert!(used > 0 && used < total && most >= total); assert!(processors() > 0 && up_secs() > 0 && !computer().is_empty()); let v = volumes(); println!("{v:?} {:?}", battery()); assert!(!v.is_empty() && v.iter().all(|v| v.used <= v.total));
        let (mut c, mut p) = (Counters::new(), Pulse::new()); let until = Instant::now() + std::time::Duration::from_millis(600); while Instant::now() < until { std::hint::black_box(1); }
        let (c, b) = (c.read(), p.beat()); println!("{c:?} {b:?}"); assert_eq!(c.cores.len(), processors() as usize); assert!(b.cpu > 0.0 && !b.disks.is_empty());
    }
}
