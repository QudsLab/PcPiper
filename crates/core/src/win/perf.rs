// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Numbers of the whole computer: memory, disks, cores, and the graphics card for each process.
use super::{text, text_at, wide};
use crate::model::{Battery, Volume};
use std::{collections::HashMap, ptr::{null, null_mut}, time::Instant};
use windows_sys::Win32::{Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE}, Storage::FileSystem::*, System::{IO::DeviceIoControl, Performance::*, SystemInformation::*, Threading::*}};

pub fn processors() -> u32 { unsafe { GetActiveProcessorCount(0xffff) }.max(1) }
/// None: this computer has no battery.
pub fn battery() -> Option<Battery> {
    use windows_sys::Win32::System::Power::*;
    let mut s: SYSTEM_BATTERY_STATE = unsafe { std::mem::zeroed() };
    if unsafe { CallNtPowerInformation(SystemBatteryState, std::ptr::null(), 0, (&mut s as *mut SYSTEM_BATTERY_STATE).cast(), size_of::<SYSTEM_BATTERY_STATE>() as u32) } != 0 || !s.BatteryPresent || s.MaxCapacity == 0 { return None; }
    let known = |v: u32| v != u32::MAX && v != 0;
    Some(Battery { level: (s.RemainingCapacity as f64 / s.MaxCapacity as f64 * 100.0).min(100.0), plugged: s.AcOnLine, charging: s.Charging, watts: if known(s.Rate) && s.Rate != 0x8000_0000 { s.Rate as i32 as f64 / 1000.0 } else { 0.0 }, left: (known(s.EstimatedTime) && !s.AcOnLine).then_some(s.EstimatedTime as u64), capacity: s.MaxCapacity as u64 })
}
pub fn up_secs() -> u64 { unsafe { GetTickCount64() / 1000 } }

/// (used, total, promised, most that can be promised)
pub fn memory() -> (u64, u64, u64, u64) {
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys, m.ullTotalPageFile - m.ullAvailPageFile, m.ullTotalPageFile)
    }
}

/// Which disk a volume begins on. The counters do not name the letters of dynamic disks, so Windows is asked.
unsafe fn disk_of(letter: char) -> Option<u32> {
    const EXTENTS: u32 = 0x560000; // IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS
    let h = CreateFileW(wide(&format!(r"\\.\{letter}:")).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
    if h == INVALID_HANDLE_VALUE { return None; }
    let (mut b, mut got) = ([0u64; 128], 0u32);
    let ok = DeviceIoControl(h, EXTENTS, null(), 0, b.as_mut_ptr().cast(), size_of_val(&b) as u32, &mut got, null_mut()) != 0;
    CloseHandle(h);
    (ok && b[0] as u32 > 0).then_some(b[1] as u32)
}
/// Disks inside this computer. Network drives can take minutes to answer, so they are left out.
pub fn volumes() -> Vec<Volume> {
    const FIXED: u32 = 3;
    unsafe {
        let mask = GetLogicalDrives();
        (0..26).filter(|i| mask >> i & 1 == 1).filter_map(|i| {
            let name = format!("{}:", (b'A' + i as u8) as char);
            let root = wide(&format!("{name}\\"));
            if GetDriveTypeW(root.as_ptr()) != FIXED { return None; }
            let (mut total, mut free) = (0u64, 0u64);
            (GetDiskFreeSpaceExW(root.as_ptr(), null_mut(), &mut total, &mut free) != 0 && total > 0).then(|| {
                let (mut label, mut format) = ([0u16; 64], [0u16; 32]);
                GetVolumeInformationW(root.as_ptr(), label.as_mut_ptr(), 64, null_mut(), null_mut(), null_mut(), format.as_mut_ptr(), 32);
                Volume { name, label: super::text(&label), format: super::text(&format), used: total - free, total, disk: disk_of((b'A' + i as u8) as char) }
            })
        }).collect()
    }
}

#[derive(Default, Debug)]
pub struct Perf {
    pub cores: Vec<f64>,
    /// Percent of the busiest engine. None without a graphics card that counts.
    pub gpu: Option<f64>,
    pub gpu_ram: u64,
    /// The mainboard in degrees Celsius, on computers that tell.
    pub board: Option<f64>,
    /// Process id -> (percent, bytes on the card)
    pub gpu_of: HashMap<u32, (f64, u64)>,
    /// Each card -> (percent, bytes in use)
    pub cards: HashMap<(i32, u32), (f64, u64)>,
}

/// Windows' performance counters. Each question gives the rates since the one before.
pub struct Counters { query: PDH_HQUERY, cores: PDH_HCOUNTER, gpu: PDH_HCOUNTER, gpu_ram: PDH_HCOUNTER, gpu_shared: PDH_HCOUNTER, card_ram: PDH_HCOUNTER, card_shared: PDH_HCOUNTER, board: PDH_HCOUNTER }
unsafe impl Send for Counters {}
impl Counters {
    pub fn new() -> Counters {
        unsafe {
            let query = open();
            let add = |p| add(query, p);
            let c = Counters {
                cores: add(r"\Processor Information(*)\% Processor Time"),
                gpu: add(r"\GPU Engine(*)\Utilization Percentage"), gpu_ram: add(r"\GPU Process Memory(*)\Dedicated Usage"), gpu_shared: add(r"\GPU Process Memory(*)\Shared Usage"),
                card_ram: add(r"\GPU Adapter Memory(*)\Dedicated Usage"), card_shared: add(r"\GPU Adapter Memory(*)\Shared Usage"), board: add(r"\Thermal Zone Information(*)\Temperature"), query,
            };
            PdhCollectQueryData(query);
            c
        }
    }
    pub fn read(&mut self) -> Perf {
        unsafe {
            PdhCollectQueryData(self.query);
            let mut cores: Vec<((u32, u32), f64)> = all(self.cores).into_iter().filter_map(|(n, v)| { let (a, b) = n.split_once(',')?; Some(((a.parse().ok()?, b.parse().ok()?), v.clamp(0.0, 100.0))) }).collect();
            cores.sort_by_key(|c| c.0);
            // Whoever made the card, Windows counts the same. Memory of the computer only counts for those that have none of their own.
            let sorts = super::sensors::sorts(); let of = |n: &str, l: &[(i32, u32)]| luid(n).is_some_and(|x| l.contains(&x)); let with = |mut own: Vec<(String, f64)>, shared| { if !sorts.shares.is_empty() { own.extend(all(shared).into_iter().filter(|v| of(&v.0, &sorts.shares))); } own };
            let (engines, card_ram) = (all(self.gpu), with(all(self.card_ram), self.card_shared)); let drawn = |l: Vec<(String, f64)>| l.into_iter().filter(|v| !of(&v.0, &sorts.npu)).collect::<Vec<_>>();
            let (gpu, gpu_of) = gpu(&drawn(engines.clone()), &drawn(with(all(self.gpu_ram), self.gpu_shared)));
            Perf { cards: cards(&engines, &card_ram), board: all(self.board).iter().map(|v| v.1 - 273.15).filter(|v| (1.0..130.0).contains(v)).reduce(f64::max), cores: cores.into_iter().map(|c| c.1).collect(), gpu, gpu_of, gpu_ram: drawn(card_ram).iter().map(|v| v.1 as u64).sum() }
        }
    }
}
impl Default for Counters { fn default() -> Self { Counters::new() } }
impl Drop for Counters { fn drop(&mut self) { unsafe { PdhCloseQuery(self.query); } } }

/// The numbers a card is known by: `..luid_0x00000000_0x0000E1A1_phys_0..`
fn luid(n: &str) -> Option<(i32, u32)> { let mut p = n.split_once("luid_0x")?.1.split('_'); Some((u32::from_str_radix(p.next()?, 16).ok()? as i32, u32::from_str_radix(p.next()?.strip_prefix("0x")?, 16).ok()?)) }
fn cards(engines: &[(String, f64)], ram: &[(String, f64)]) -> HashMap<(i32, u32), (f64, u64)> {
    let (mut one, mut out) = (HashMap::<&str, f64>::new(), HashMap::<(i32, u32), (f64, u64)>::new());
    for (n, v) in engines { if let Some(i) = n.find("luid_") { *one.entry(&n[i..]).or_default() += v; } }
    for (n, v) in one { if let Some(l) = luid(n) { let o = out.entry(l).or_default(); o.0 = o.0.max(v.min(100.0)); } }
    for (n, v) in ram { if let Some(l) = luid(n) { out.entry(l).or_default().1 += *v as u64; } }
    out
}

/// What can be asked twice a second without anybody noticing: the whole computer, not its processes.
#[derive(Clone, Debug, Default)]
pub struct Beat { pub secs: f64, pub cpu: f64, pub read: f64, pub write: f64, pub rx: f64, pub tx: f64, /** Number, read, written, percent of the time it was busy. */ pub disks: Vec<(u32, f64, f64, f64)> }
pub struct Pulse { query: PDH_HQUERY, read: PDH_HCOUNTER, write: PDH_HCOUNTER, idle: PDH_HCOUNTER, cpu: (u64, u64), net: (u64, u64), at: Instant }
unsafe impl Send for Pulse {}
impl Pulse {
    pub fn new() -> Pulse {
        unsafe {
            let q = open();
            let p = Pulse { query: q, read: add(q, r"\PhysicalDisk(*)\Disk Read Bytes/sec"), write: add(q, r"\PhysicalDisk(*)\Disk Write Bytes/sec"), idle: add(q, r"\PhysicalDisk(*)\% Idle Time"), cpu: times(), net: super::net::card_bytes(), at: Instant::now() };
            PdhCollectQueryData(q);
            p
        }
    }
    /// The averages since the last time.
    pub fn beat(&mut self) -> Beat {
        unsafe {
            PdhCollectQueryData(self.query);
            let (secs, cpu, net) = (self.at.elapsed().as_secs_f64().max(1e-3), times(), super::net::card_bytes());
            let (all_time, rest) = (cpu.0.saturating_sub(self.cpu.0), cpu.1.saturating_sub(self.cpu.1));
            let per = |new: u64, old: u64| new.saturating_sub(old) as f64 / secs;
            let mut b = Beat { secs, cpu: if all_time > 0 { (100.0 - rest as f64 / all_time as f64 * 100.0).clamp(0.0, 100.0) } else { 0.0 }, rx: per(net.0, self.net.0), tx: per(net.1, self.net.1), ..Default::default() };
            (self.cpu, self.net, self.at) = (cpu, net, Instant::now());
            let (write, idle): (HashMap<_, _>, HashMap<_, _>) = (all(self.write).into_iter().collect(), all(self.idle).into_iter().collect());
            for (n, r) in all(self.read) {
                let w = write.get(&n).copied().unwrap_or(0.0);
                if n == "_Total" { (b.read, b.write) = (r, w); continue; }
                // "2 F: G: H:"
                if let Some(i) = n.split(' ').next().and_then(|i| i.parse().ok()) { b.disks.push((i, r, w, (100.0 - idle.get(&n).copied().unwrap_or(100.0)).clamp(0.0, 100.0))); }
            }
            b.disks.sort_by_key(|d| d.0);
            b
        }
    }
}
impl Default for Pulse { fn default() -> Self { Pulse::new() } }
impl Drop for Pulse { fn drop(&mut self) { unsafe { PdhCloseQuery(self.query); } } }
/// Time of all processors, and the part in which they had nothing to do.
fn times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user); }
    let n = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    (n(kernel) + n(user), n(idle)) // the time of the kernel has the idle time in it
}
unsafe fn open() -> PDH_HQUERY { let mut q = null_mut(); PdhOpenQueryW(null(), 0, &mut q); q }
/// The English names work on a Windows in any language. A counter that does not exist stays null.
unsafe fn add(q: PDH_HQUERY, p: &str) -> PDH_HCOUNTER { let mut c = null_mut(); if PdhAddEnglishCounterW(q, wide(p).as_ptr(), 0, &mut c) == 0 { c } else { null_mut() } }
unsafe fn all(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
    if c.is_null() { return vec![]; }
    let (mut size, mut n) = (0u32, 0u32);
    for _ in 0..4 {
        let mut buf = vec![0u64; size as usize / 8 + 1];
        let r = PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, if size == 0 { null_mut() } else { buf.as_mut_ptr().cast() });
        if r == PDH_MORE_DATA { continue; }
        if r != 0 || size == 0 { break; }
        return std::slice::from_raw_parts(buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, n as usize).iter()
            // A core that did nothing at all is "invalid" to Windows. It counts as 0: left out, all cores after it would move up.
            .map(|i| (text_at(i.szName), if i.FmtValue.CStatus <= 1 { i.FmtValue.Anonymous.doubleValue } else { 0.0 })).collect();
    }
    vec![]
}

/// Names look like `pid_1234_luid_0x0_0x1_phys_0_eng_3_engtype_3D`. A card has several engines that work side
/// by side, so shares of different engines are not added up: the busiest one counts, as in Task Manager.
fn gpu(engines: &[(String, f64)], ram: &[(String, f64)]) -> (Option<f64>, HashMap<u32, (f64, u64)>) {
    let split = |n: &str| -> Option<(u32, String)> { let (pid, engine) = n.strip_prefix("pid_")?.split_once('_')?; Some((pid.parse().ok()?, engine.into())) };
    let (mut total, mut own, mut out) = (HashMap::<String, f64>::new(), HashMap::<(u32, String), f64>::new(), HashMap::<u32, (f64, u64)>::new());
    for (n, v) in engines { if let Some((pid, e)) = split(n) { *total.entry(e.clone()).or_default() += v; *own.entry((pid, e)).or_default() += v; } }
    for ((pid, _), v) in own { let o = out.entry(pid).or_default(); o.0 = o.0.max(v.min(100.0)); }
    for (n, v) in ram { if let Some((pid, _)) = split(n) { out.entry(pid).or_default().1 += *v as u64; } }
    ((!engines.is_empty()).then(|| total.values().fold(0.0f64, |a, v| a.max(*v)).min(100.0)), out)
}

/// The name of this computer.
pub fn computer() -> String {
    let (mut b, mut n) = ([0u16; 256], 256u32);
    unsafe { GetComputerNameExW(ComputerNameDnsHostname, b.as_mut_ptr(), &mut n); }
    text(&b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busiest_engine_counts() {
        let e = |n: &str, v| (n.to_string(), v);
        let (all, of) = gpu(&[e("pid_1_luid_0_eng_0_engtype_3D", 30.0), e("pid_2_luid_0_eng_0_engtype_3D", 20.0), e("pid_1_luid_0_eng_1_engtype_Copy", 10.0)], &[e("pid_1_luid_0", 5.0)]);
        assert_eq!((all, of[&1], of[&2]), (Some(50.0), (30.0, 5), (20.0, 0)));
        assert_eq!(gpu(&[], &[]).0, None);
        assert_eq!(cards(&[e("pid_1_luid_0x00000000_0x0000E1A1_phys_0_eng_0_engtype_3D", 30.0), e("pid_2_luid_0x00000000_0x0000E1A1_phys_0_eng_0_engtype_3D", 20.0)], &[e("luid_0x00000000_0x0000E1A1_phys_0", 7.0)])[&(0, 0xe1a1)], (50.0, 7));
    }
    #[test]
    fn answers() {
        let (mut c, mut p) = (Counters::new(), Pulse::new());
        // Under a heavy load Windows sometimes has no first number yet.
        let many = (0..4).map(|_| { std::thread::sleep(std::time::Duration::from_millis(300)); c.read().cores.len() }).find(|n| *n > 0);
        assert_eq!(many, Some(processors() as usize));
        let t = Instant::now();
        let b = p.beat();
        println!("{:?} {b:?}", t.elapsed());
        assert!(b.secs > 0.25 && (0.0..=100.0).contains(&b.cpu) && !b.disks.is_empty());
        let (used, total, ..) = memory();
        assert!(used > 0 && used < total && volumes().iter().any(|v| v.name == "C:" && b.disks.iter().any(|d| Some(d.0) == v.disk)) && !computer().is_empty());
    }
}
