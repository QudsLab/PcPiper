// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Numbers of the whole computer, as the kernel writes them into /proc and /sys.
use super::{line, number};
use crate::model::{Battery, Volume};
use std::{collections::HashMap, ffi::CString, fs, path::Path, time::Instant};

pub fn processors() -> u32 { unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) }.max(1) as u32 }
/// None: this computer has no battery.
pub fn battery() -> Option<Battery> {
    let all: Vec<_> = fs::read_dir("/sys/class/power_supply").ok()?.flatten().map(|e| e.path()).collect();
    // Mice and headsets have batteries too; theirs belong to a "Device".
    let b = all.iter().find(|p| line(p.join("type")) == "Battery" && line(p.join("scope")) != "Device")?; let n = |f: &str| number(b.join(f)); let plugged = all.iter().any(|p| matches!(line(p.join("type")).as_str(), "Mains" | "USB") && line(p.join("online")) == "1");
    // Some tell micro watts, others micro ampere, which the voltage turns into watts.
    let volt = n("voltage_now").unwrap_or(0.0) / 1e6; let energy = |f: &str, c: &str| n(f).map(|v| v / 1e6).or_else(|| Some(n(c)? / 1e6 * volt)); let (now, full) = (energy("energy_now", "charge_now"), energy("energy_full", "charge_full"));
    let level = n("capacity").or_else(|| Some(now? / full? * 100.0))?.clamp(0.0, 100.0); let state = line(b.join("status")); let watts = energy("power_now", "current_now").unwrap_or(0.0).abs(); let out = state == "Discharging";
    Some(Battery { level, plugged: plugged || !out, charging: state == "Charging", watts: if out { -watts } else { watts }, left: if out && watts > 0.1 { now.map(|e| (e / watts * 3600.0) as u64) } else { None }, capacity: (full.unwrap_or(0.0) * 1000.0) as u64 })
}
pub fn up_secs() -> u64 { number("/proc/uptime").unwrap_or(0.0) as u64 }

/// (used, total, promised, most that can be promised)
pub fn memory() -> (u64, u64, u64, u64) {
    let t = fs::read_to_string("/proc/meminfo").unwrap_or_default(); let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
    let total = get("MemTotal"); (total.saturating_sub(get("MemAvailable")), total, get("Committed_AS"), total + get("SwapTotal"))
}
/// Whole disks have a number here, in the order of their names, that stays the same while the computer runs.
pub(super) fn disks() -> Vec<String> {
    let mut l: Vec<String> = fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !["loop", "ram", "zram", "dm-", "md", "sr", "fd", "nbd"].iter().any(|p| n.starts_with(p)) && number(format!("/sys/block/{n}/size")).unwrap_or(0.0) > 0.0).collect(); l.sort_by_key(|n| (n.len(), n.clone())); l
}
/// The disk below a partition, also through encryption (LUKS) and LVM.
fn disk_of(dev: &str, all: &[String]) -> Option<u32> {
    let real = fs::canonicalize(dev).ok()?; let mut n = real.file_name()?.to_string_lossy().into_owned();
    for _ in 0..6 {
        if let Some(i) = all.iter().position(|d| *d == n) { return Some(i as u32); }
        let at = fs::canonicalize(format!("/sys/class/block/{n}")).ok()?; if at.join("partition").exists() { n = at.parent()?.file_name()?.to_string_lossy().into_owned(); } else { n = fs::read_dir(at.join("slaves")).ok()?.flatten().next()?.file_name().to_string_lossy().into_owned(); }
    }
    None
}
pub fn volumes() -> Vec<Volume> {
    let (all, mut out, t) = (disks(), Vec::<(String, Volume)>::new(), fs::read_to_string("/proc/self/mounts").unwrap_or_default());
    for l in t.lines() {
        let w: Vec<&str> = l.split(' ').collect(); let [dev, at, kind, ..] = w[..] else { continue }; if !dev.starts_with("/dev/") && kind != "zfs" || matches!(kind, "squashfs" | "iso9660" | "udf" | "erofs") || dev.starts_with("/dev/loop") { continue; }
        // The same volume can be mounted at many places. The shortest one is where a person knows it.
        let at = at.replace("\\040", " "); if at.starts_with("/snap/") || at.starts_with("/var/lib/docker") || at.starts_with("/etc/") || at.starts_with("/mnt/wslg") || !Path::new(&at).is_dir() { continue; }
        if let Some((_, v)) = out.iter_mut().find(|o| o.0 == dev) { if at.len() < v.name.len() { v.name = at; } continue; }
        let Ok(c) = CString::new(at.as_str()) else { continue }; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 || s.f_blocks == 0 { continue; } let unit = s.f_frsize as u64;
        out.push((dev.into(), Volume { name: at, label: label(dev), format: kind.into(), used: (s.f_blocks as u64 - s.f_bfree as u64) * unit, total: s.f_blocks as u64 * unit, disk: disk_of(dev, &all) }));
    }
    let mut l: Vec<Volume> = out.into_iter().map(|o| o.1).collect(); l.sort_by(|a, b| a.name.cmp(&b.name)); l
}
fn label(dev: &str) -> String { let Ok(real) = fs::canonicalize(dev) else { return String::new() }; fs::read_dir("/dev/disk/by-label").into_iter().flatten().flatten().find(|e| fs::canonicalize(e.path()).is_ok_and(|p| p == real)).map(|e| e.file_name().to_string_lossy().replace("\\x20", " ")).unwrap_or_default() }

#[derive(Default, Debug)]
pub struct Perf { pub cores: Vec<f64>, pub gpu: Option<f64>, pub gpu_ram: u64, /** The processor in degrees Celsius, on computers that tell. */ pub board: Option<f64>, pub gpu_of: HashMap<u32, (f64, u64)>, pub cards: HashMap<(i32, u32), (f64, u64)> }

/// "cpu", "cpu0", ...: (all time, idle time)
fn times() -> Vec<(u64, u64)> {
    fs::read_to_string("/proc/stat").unwrap_or_default().lines().take_while(|l| l.starts_with("cpu")).map(|l| { let v: Vec<u64> = l.split_whitespace().skip(1).take(8).filter_map(|n| n.parse().ok()).collect(); (v.iter().sum(), v.get(3).unwrap_or(&0) + v.get(4).unwrap_or(&0)) }).collect()
}
fn share(new: (u64, u64), old: (u64, u64)) -> f64 { let all = new.0.saturating_sub(old.0); if all == 0 { 0.0 } else { (100.0 - new.1.saturating_sub(old.1) as f64 / all as f64 * 100.0).clamp(0.0, 100.0) } }
pub struct Counters { was: Vec<(u64, u64)> }
impl Counters {
    pub fn new() -> Counters { Counters { was: times() } }
    pub fn read(&mut self) -> Perf {
        let now = times(); let cores = now.iter().enumerate().skip(1).map(|(i, n)| share(*n, self.was.get(i).copied().unwrap_or(*n))).collect(); self.was = now;
        let g = super::sensors::graphics(); Perf { cores, board: warmth(), gpu: g.load, gpu_ram: g.ram, gpu_of: g.of, cards: HashMap::new() }
    }
}
impl Default for Counters { fn default() -> Self { Counters::new() } }
/// Intel and AMD processors, and those of small boards, tell under different names.
fn warmth() -> Option<f64> {
    let ok = |v: f64| Some(v / 1000.0).filter(|t| (1.0..130.0).contains(t));
    for h in fs::read_dir("/sys/class/hwmon").into_iter().flatten().flatten() { let p = h.path(); if matches!(line(p.join("name")).as_str(), "coretemp" | "k10temp" | "zenpower" | "cpu_thermal" | "k8temp") { if let Some(t) = number(p.join("temp1_input")).and_then(ok) { return Some(t); } } }
    fs::read_dir("/sys/class/thermal").into_iter().flatten().flatten().map(|z| z.path()).filter(|p| ["x86_pkg_temp", "cpu"].iter().any(|k| line(p.join("type")).contains(k))).find_map(|p| number(p.join("temp")).and_then(ok))
}

/// What can be asked twice a second without anybody noticing: the whole computer, not its processes.
#[derive(Clone, Debug, Default)]
pub struct Beat { pub secs: f64, pub cpu: f64, pub read: f64, pub write: f64, pub rx: f64, pub tx: f64, /** Number, read, written, percent of the time it was busy. */ pub disks: Vec<(u32, f64, f64, f64)> }
pub struct Pulse { cpu: (u64, u64), net: (u64, u64), names: Vec<String>, disks: HashMap<String, [u64; 3]>, at: Instant, looked: Instant }
/// Bytes read and written, and milliseconds in which it worked.
fn moved(names: &[String]) -> HashMap<String, [u64; 3]> {
    fs::read_to_string("/proc/diskstats").unwrap_or_default().lines().filter_map(|l| { let w: Vec<&str> = l.split_whitespace().collect(); let n = w.get(2)?; if !names.iter().any(|x| x == n) { return None; } let v = |i: usize| w.get(i).and_then(|v| v.parse::<u64>().ok()); Some((n.to_string(), [v(5)? * 512, v(9)? * 512, v(12)?])) }).collect()
}
impl Pulse {
    pub fn new() -> Pulse { let names = disks(); Pulse { cpu: times().first().copied().unwrap_or_default(), net: super::net::card_bytes(), disks: moved(&names), names, at: Instant::now(), looked: Instant::now() } }
    /// The averages since the last time.
    pub fn beat(&mut self) -> Beat {
        if self.looked.elapsed().as_secs() > 10 { self.names = disks(); self.looked = Instant::now(); }
        let (secs, cpu, net, d) = (self.at.elapsed().as_secs_f64().max(1e-3), times().first().copied().unwrap_or_default(), super::net::card_bytes(), moved(&self.names)); let per = |new: u64, old: u64| new.saturating_sub(old) as f64 / secs;
        let mut b = Beat { secs, cpu: share(cpu, self.cpu), rx: per(net.0, self.net.0), tx: per(net.1, self.net.1), ..Default::default() };
        for (i, n) in self.names.iter().enumerate() { let Some(v) = d.get(n) else { continue }; let old = self.disks.get(n).unwrap_or(v); let (r, w) = (per(v[0], old[0]), per(v[1], old[1])); b.read += r; b.write += w; b.disks.push((i as u32, r, w, (per(v[2], old[2]) / 10.0).min(100.0))); }
        (self.cpu, self.net, self.disks, self.at) = (cpu, net, d, Instant::now()); b
    }
}
impl Default for Pulse { fn default() -> Self { Pulse::new() } }
/// The name of this computer.
pub fn computer() -> String { line("/proc/sys/kernel/hostname") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_make_sense() {
        let (used, total, _, most) = memory(); assert!(used > 0 && used < total && most >= total); assert!(processors() > 0 && up_secs() > 0 && !computer().is_empty());
        let v = volumes(); println!("{v:?} {:?} {:?} {:?}", disks(), battery(), warmth()); assert!(v.iter().all(|v| v.used <= v.total));
        let (mut c, mut p) = (Counters::new(), Pulse::new()); let until = Instant::now() + std::time::Duration::from_millis(400); while Instant::now() < until { std::hint::black_box(1); }
        let (c, b) = (c.read(), p.beat()); println!("{c:?} {b:?}"); assert_eq!(c.cores.len(), processors() as usize); assert!(b.cpu > 0.0 && c.cores.iter().any(|c| *c > 30.0));
    }
}
