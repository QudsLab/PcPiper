// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Temperatures, and what a graphics card says about itself.
use crate::model::{Health, Card, Drive};
use std::{ffi::{c_char, c_void, CStr}, ptr::{null, null_mut}, sync::{Arc, Mutex, Weak}, time::Duration};
use windows_sys::{Wdk::Graphics::Direct3D::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{LibraryLoader::*, IO::DeviceIoControl}}};

type Luid = (i32, u32);
/// Graphics inside of a processor (they use the memory of the computer), and processors for AI. The counters do not say which is which.
#[derive(Default, Clone)]
pub(super) struct Sorts { pub shares: Vec<Luid>, pub npu: Vec<Luid> }
static SORTS: Mutex<Sorts> = Mutex::new(Sorts { shares: vec![], npu: vec![] });
pub(super) fn sorts() -> Sorts { SORTS.lock().unwrap_or_else(|e| e.into_inner()).clone() }

/// Newer versions of Windows also list what only computes. Asked by name, so the program still starts on older ones.
unsafe fn adapters(list: &mut [D3DKMT_ADAPTERINFO; 16]) -> usize {
    type Newer = unsafe extern "system" fn(*mut D3DKMT_ENUMADAPTERS3) -> i32; const WITH_COMPUTE: u64 = 1;
    let gdi = GetModuleHandleW(super::wide("gdi32.dll").as_ptr());
    if !gdi.is_null() { if let Some(f) = GetProcAddress(gdi, c"D3DKMTEnumAdapters3".as_ptr().cast()) {
        let mut e: D3DKMT_ENUMADAPTERS3 = std::mem::zeroed(); e.NumAdapters = 16; e.pAdapters = list.as_mut_ptr(); std::ptr::write((&mut e.Filter as *mut D3DKMT_ENUMADAPTERS_FILTER).cast(), WITH_COMPUTE);
        if std::mem::transmute::<unsafe extern "system" fn() -> isize, Newer>(f)(&mut e) >= 0 { return (e.NumAdapters as usize).min(16); }
    } }
    let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: list.as_mut_ptr() }; if D3DKMTEnumAdapters2(&mut e) < 0 { 0 } else { (e.NumAdapters as usize).min(16) }
}
/// What Windows itself knows about each card, whoever made it. Older drivers leave the sensors out.
fn windows_cards() -> Vec<Card> {
    unsafe {
        let mut list: [D3DKMT_ADAPTERINFO; 16] = std::mem::zeroed();
        let many = adapters(&mut list); let (mut out, mut s) = (Vec::<Card>::new(), Sorts::default());
        for a in &list[..many] {
            let luid = (a.AdapterLuid.HighPart, a.AdapterLuid.LowPart); let one = card(a.hAdapter).map(|(c, shares)| { if shares { s.shares.push(luid); } if c.npu { s.npu.push(luid); } Card { luid: Some(luid), ..c } });
            D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter });
            out.extend(one);
        }
        *SORTS.lock().unwrap_or_else(|e| e.into_inner()) = s; out
    }
}
/// The card, and whether it uses the memory of the computer.
unsafe fn card(h: u32) -> Option<(Card, bool)> {
    unsafe fn ask<T>(h: u32, what: i32) -> Option<T> {
        let mut v: T = std::mem::zeroed();
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: h, Type: what, pPrivateDriverData: (&mut v as *mut T).cast(), PrivateDriverDataSize: size_of::<T>() as u32 };
        (D3DKMTQueryAdapterInfo(&mut q) >= 0).then_some(v)
    }
    const DRAWS: u32 = 1;
    const SOFTWARE: u32 = 4;
    const COMPUTES: u32 = 1 << 11;
    let kind: u32 = ask(h, KMTQAITYPE_ADAPTERTYPE)?;
    if kind & (DRAWS | COMPUTES) == 0 || kind & SOFTWARE != 0 { return None; }
    let name = ask::<D3DKMT_ADAPTERREGISTRYINFO>(h, KMTQAITYPE_ADAPTERREGISTRYINFO).map(|r| { let s = r.AdapterString; super::text(&s) }).filter(|n| !n.is_empty()).unwrap_or(if kind & COMPUTES != 0 { "NPU" } else { "Graphics card" }.into());
    // Cards of servers only compute as well, but they are graphics cards.
    let npu = kind & COMPUTES != 0 && !["NVIDIA", "Radeon", "Instinct", "Tesla"].iter().any(|n| name.contains(n));
    let size = ask::<D3DKMT_SEGMENTSIZEINFO>(h, KMTQAITYPE_GETSEGMENTSIZE).map_or((0, 0), |s| (s.DedicatedVideoMemorySize, s.SharedSystemMemorySize));
    // Those of Intel and AMD inside of a processor have only a small part of their own.
    let shares = size.0 < 1 << 30; let size = if shares { size.0 + size.1 } else { size.0 };
    let now = ask::<D3DKMT_ADAPTER_PERFDATA>(h, KMTQAITYPE_ADAPTERPERFDATA).map(|p| (p.Temperature, p.Power, p.FanRPM)).unwrap_or_default();
    let most = ask::<D3DKMT_ADAPTER_PERFDATACAPS>(h, KMTQAITYPE_ADAPTERPERFDATA_CAPS).map_or(0, |c| c.MaxFanRPM);
    let clock = ask::<D3DKMT_NODE_PERFDATA>(h, KMTQAITYPE_NODEPERFDATA).map(|n| n.Frequency as f64 / 1e6).filter(|c| (1.0..10_000.0).contains(c));
    let some = |v: u32, k: f64| (v > 0).then_some(v as f64 / k);
    Some((Card { clock, name, npu, ram_total: size, heat: some(now.0, 10.0).filter(|t| (1.0..130.0).contains(t)), power: some(now.1, 10.0).filter(|p| *p <= 200.0), rpm: some(now.2, 1.0).filter(|r| *r < 20_000.0), fan: (100..20_000).contains(&most).then(|| (now.2 as f64 / most as f64 * 100.0).min(100.0)), ..Default::default() }, shares))
}
/// The maker's own library knows more. Where there is one, its numbers win.
fn merge(mut all: Vec<Card>, told: Vec<Card>) -> Vec<Card> {
    for t in told {
        match all.iter_mut().find(|c| c.name == t.name && c.watts.is_none() && c.load.is_none()) { Some(c) => *c = Card { luid: c.luid, clock: c.clock, power: c.power, rpm: c.rpm, fan: t.fan.or(c.fan), ..t }, None => all.push(t) }
    }
    all
}

/// How much each NVIDIA card may take, in watts, asked once from the program that comes with the driver. With it Windows' own numbers say as much
/// as NVIDIA's library, which takes 20 MB of memory and does not give them back when it is closed.
fn limits() -> Vec<(String, f64)> {
    use std::os::windows::process::CommandExt; let exe = super::fetch::system_folder().join("nvidia-smi.exe"); if !exe.is_file() { return vec![]; }
    let o = std::process::Command::new(exe).args(["--query-gpu=name,power.default_limit", "--format=csv,noheader,nounits"]).stdin(std::process::Stdio::null()).creation_flags(0x0800_0000).output(); o.map(|o| limits_in(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}
fn limits_in(t: &str) -> Vec<(String, f64)> { t.lines().filter_map(|l| { let (n, w) = l.rsplit_once(',')?; Some((n.trim().to_string(), w.trim().parse().ok().filter(|w| (5.0..2000.0).contains(w))?)) }).collect() }
/// NVIDIA's own library comes with the driver. Only the copy in Windows' folder is loaded.
struct Nvidia { cards: Vec<*mut c_void>, name: Two<*mut c_char, u32>, heat: Two<u32, *mut u32>, memory: One<*mut [u64; 3]>, load: One<*mut [u32; 2]>, power: One<*mut u32>, fan: One<*mut u32> }
type One<A> = unsafe extern "C" fn(*mut c_void, A) -> i32;
type Two<A, B> = unsafe extern "C" fn(*mut c_void, A, B) -> i32;
impl Nvidia {
    fn open() -> Option<Nvidia> {
        unsafe {
            let lib = LoadLibraryExW(super::wide("nvml.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if lib.is_null() { return None; }
            // Each name has exactly the parameters NVIDIA writes in nvml.h.
            macro_rules! get { ($n:literal) => { std::mem::transmute(GetProcAddress(lib, $n.as_ptr().cast())?) } }
            let init: unsafe extern "C" fn() -> i32 = get!(c"nvmlInit_v2");
            let count: unsafe extern "C" fn(*mut u32) -> i32 = get!(c"nvmlDeviceGetCount_v2");
            let by: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32 = get!(c"nvmlDeviceGetHandleByIndex_v2");
            let mut n = 0;
            if init() != 0 || count(&mut n) != 0 { return None; }
            let cards = (0..n.min(16)).filter_map(|i| { let mut h = null_mut(); (by(i, &mut h) == 0).then_some(h) }).collect();
            Some(Nvidia { cards, name: get!(c"nvmlDeviceGetName"), heat: get!(c"nvmlDeviceGetTemperature"), memory: get!(c"nvmlDeviceGetMemoryInfo"), load: get!(c"nvmlDeviceGetUtilizationRates"), power: get!(c"nvmlDeviceGetPowerUsage"), fan: get!(c"nvmlDeviceGetFanSpeed") })
        }
    }
    fn read(&self) -> Vec<Card> {
        self.cards.iter().map(|&h| unsafe {
            let (mut name, mut heat, mut memory, mut load, mut power, mut fan) = ([0 as c_char; 96], 0u32, [0u64; 3], [0u32; 2], 0u32, 0u32);
            let named = (self.name)(h, name.as_mut_ptr(), 96) == 0;
            Card {
                name: if named { CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned() } else { "Graphics card".into() },
                heat: ((self.heat)(h, 0, &mut heat) == 0).then_some(heat as f64),
                load: ((self.load)(h, &mut load) == 0).then_some(load[0] as f64),
                watts: ((self.power)(h, &mut power) == 0).then_some(power as f64 / 1000.0),
                fan: ((self.fan)(h, &mut fan) == 0).then_some(fan as f64),
                ram_total: if (self.memory)(h, &mut memory) == 0 { memory[0] } else { 0 }, ram_used: memory[2], ..Default::default()
            }
        }).collect()
    }
}

/// Model, kind and temperature of a disk. Needs no rights: the disk is opened without reading it.
fn disk(n: u32) -> Option<Drive> {
    const QUERY: u32 = 0x2D1400; // IOCTL_STORAGE_QUERY_PROPERTY
    unsafe {
        let h = CreateFileW(super::wide(&format!(r"\\.\PhysicalDrive{n}")).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
        if h == INVALID_HANDLE_VALUE { return None; }
        let ask = |what: u32| { let (q, mut b, mut got) = ([what, 0, 0], vec![0u8; 1024], 0u32); (DeviceIoControl(h, QUERY, q.as_ptr().cast(), 12, b.as_mut_ptr().cast(), 1024, &mut got, null_mut()) != 0).then(|| { b.truncate(got as usize); b }) };
        let (about, seeks, heat) = (ask(0), ask(7), ask(52)); // StorageDeviceProperty, ..SeekPenaltyProperty, ..TemperatureProperty
        CloseHandle(h);
        Some(Drive { number: n, name: about.and_then(|b| model(&b)).unwrap_or(format!("Disk {n}")), solid: seeks.and_then(|b| Some(*b.get(8)? == 0)), heat: heat.and_then(|b| celsius(&b)), ..Default::default() })
    }
}
/// How the disks are, by their own account. Most of it is only told to an administrator.
pub fn health() -> Vec<Health> { (0..16).filter_map(|n| { let d = disk(n)?; let mut h = Health { number: n, name: d.name, solid: d.solid, heat: d.heat, ..Default::default() }; unsafe { ask_health(n, &mut h); } Some(h) }).collect() }
unsafe fn ask_health(n: u32, h: &mut Health) {
    let path = super::wide(&format!(r"\\.\PhysicalDrive{n}")); let open = |rights: u32| CreateFileW(path.as_ptr(), rights, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
    let mut d = open(GENERIC_READ | GENERIC_WRITE); if d == INVALID_HANDLE_VALUE { d = open(0); } if d == INVALID_HANDLE_VALUE { return; }
    let ask = |code: u32, q: &[u8], size: usize| { let (mut b, mut got) = (vec![0u8; size], 0u32); (DeviceIoControl(d, code, q.as_ptr().cast(), q.len() as u32, b.as_mut_ptr().cast(), size as u32, &mut got, null_mut()) != 0).then_some(b) };
    // An NVMe disk has a page of its log for this: StorageDeviceProtocolSpecificProperty, NVMe, log page 2.
    let mut q: Vec<u8> = [50u32, 0, 3, 2, 2, 0, 40, 512, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect(); q.resize(560, 0);
    if let Some(b) = ask(0x2D1400, &q, 560) { let at = 8 + u32::from_le_bytes(b[24..28].try_into().unwrap()) as usize; if let Some(p) = b.get(at..at + 512) { nvme(p, h); } }
    if h.hours.is_none() {
        // The older way, for SATA: SMART_RCV_DRIVE_DATA with "read attributes".
        let mut q = vec![0u8; 33]; q[..4].copy_from_slice(&512u32.to_le_bytes()); q[4..11].copy_from_slice(&[0xD0, 1, 1, 0x4F, 0xC2, 0xA0, 0xB0]); if let Some(b) = ask(0x7C088, &q, 528) { smart(&b[16..], h); }
    }
    if let Some(b) = ask(0x2D1100, &[], 516) { h.fails |= b[0] != 0; } CloseHandle(d);
}
fn nvme(p: &[u8], h: &mut Health) {
    let big = |at: usize| u128::from_le_bytes(p[at..at + 16].try_into().unwrap()); let heat = u16::from_le_bytes([p[1], p[2]]) as f64 - 273.0; if big(112) == 0 && big(128) == 0 { return; }
    if h.heat.is_none() { h.heat = Some(heat).filter(|t| (1.0..150.0).contains(t)); } h.left = Some((100.0 - p[5] as f64).max(0.0)); (h.read, h.written) = (Some(big(32) as f64 * 512_000.0), Some(big(48) as f64 * 512_000.0));
    let n = |at: usize| Some(big(at).min(u64::MAX as u128) as u64); (h.starts, h.hours, h.cut, h.errors) = (n(112), n(128), n(144), n(160)); h.solid = Some(true);
    // Its own warnings: not enough spare left, worn out, only readable. Too hot is told by the temperature.
    h.fails |= p[0] & 0b1101 != 0;
}
fn smart(b: &[u8], h: &mut Health) {
    for a in b.get(2..362).into_iter().flat_map(|b| b.chunks_exact(12)) {
        let raw = a[5..11].iter().rev().fold(0u64, |s, b| s << 8 | *b as u64); let low = raw & 0xffff_ffff; let v = a[3] as f64;
        match a[0] { 5 => h.moved = Some(low), 9 => h.hours = Some(low & 0xff_ffff), 12 => h.starts = Some(low), 187 => h.errors = Some(low & 0xffff), 197 => h.waits = Some(low), 192 | 174 => h.cut = Some(low & 0xff_ffff), 194 if h.heat.is_none() => h.heat = Some((raw & 0xff) as f64).filter(|t| (1.0..150.0).contains(t)),
            // Makers count the life that is left under different numbers. All of them begin at 100.
            169 | 177 | 202 | 231 | 233 if h.solid != Some(false) && (1.0..=100.0).contains(&v) => h.left = Some(h.left.map_or(v, |l| l.min(v))), 241 if h.solid != Some(false) => h.written = Some(raw as f64 * 512.0).filter(|b| *b > 1e9), _ => {} }
    }
}
fn model(b: &[u8]) -> Option<String> {
    let at = u32::from_le_bytes(b.get(16..20)?.try_into().ok()?) as usize;
    let s = b.get(at..).filter(|_| at > 0)?;
    let s = String::from_utf8_lossy(&s[..s.iter().position(|c| *c == 0)?]).trim().to_string();
    (!s.is_empty()).then_some(s)
}
/// The first sensor is the one for the whole disk.
fn celsius(b: &[u8]) -> Option<f64> {
    if u16::from_le_bytes(b.get(12..14)?.try_into().ok()?) == 0 { return None; }
    Some(i16::from_le_bytes(b.get(26..28)?.try_into().ok()?) as f64).filter(|t| (1.0..150.0).contains(t))
}

#[derive(Default, Clone)]
pub struct Sensed { pub cards: Vec<Card>, pub disks: Vec<Drive> }
/// Asks on a thread of its own, because a disk that sleeps may take its time.
pub struct Sensors(Arc<Mutex<Sensed>>);
impl Sensors {
    pub fn start() -> Sensors {
        let all = Arc::new(Mutex::new(Sensed::default()));
        let w: Weak<Mutex<Sensed>> = Arc::downgrade(&all);
        let _ = std::thread::Builder::new().name("sensors".into()).spawn(move || {
            let (limits, mut n) = (limits(), 0u32);
            // Older drivers tell Windows less, and on some computers that program is missing. Only then the library is opened.
            let enough = |all: &[Card]| all.iter().filter(|c| c.name.contains("NVIDIA")).all(|c| c.heat.is_some() && c.power.is_some() && limits.iter().any(|l| l.0 == c.name));
            let nvidia = if enough(&windows_cards()) { None } else { Nvidia::open() };
            loop {
                let mut cards = windows_cards();
                for c in &mut cards { if let (Some(p), Some((_, most))) = (c.power, limits.iter().find(|l| l.0 == c.name)) { c.watts = Some(p / 100.0 * most); } }
                let cards = merge(cards, nvidia.as_ref().map(|n| n.read()).unwrap_or_default());
                let disks = (n % 5 == 0).then(|| (0..16).filter_map(disk).collect::<Vec<_>>());
                n += 1;
                let Some(a) = w.upgrade() else { return };
                { let mut a = a.lock().unwrap_or_else(|e| e.into_inner()); a.cards = cards; if let Some(d) = disks { a.disks = d; } }
                drop(a);
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        Sensors(all)
    }
    pub fn now(&self) -> Sensed { self.0.lock().unwrap_or_else(|e| e.into_inner()).clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_a_disk_says() {
        let mut p = vec![0u8; 512]; p[1..3].copy_from_slice(&313u16.to_le_bytes()); p[5] = 12; p[48] = 200; p[112] = 9; p[128] = 77; let mut h = Health::default(); nvme(&p, &mut h);
        assert_eq!((h.left, h.heat, h.written, h.starts, h.hours, h.state().0), (Some(88.0), Some(40.0), Some(200.0 * 512_000.0), Some(9), Some(77), 1)); p[0] = 1; nvme(&p, &mut h); assert_eq!(h.state().0, 3); let mut e = Health::default(); nvme(&[0; 512], &mut e); assert_eq!((e.clone(), e.state().0), (Health::default(), 0));
        let mut b = vec![0u8; 512]; for (i, (id, v, raw)) in [(5u8, 100u8, 0u32), (9, 90, 4000), (197, 100, 2), (177, 94, 60)].into_iter().enumerate() { let a = &mut b[2 + i * 12..]; a[0] = id; a[3] = v; a[5..9].copy_from_slice(&raw.to_le_bytes()); }
        let mut h = Health::default(); smart(&b, &mut h); assert_eq!((h.moved, h.hours, h.waits, h.left, h.state().0), (Some(0), Some(4000), Some(2), Some(94.0), 2));
        // Whatever this computer answers, it may not break.
        for h in health() { println!("{:?} left {:?} hours {}", h.state().0, h.left, h.hours.is_some()); }
    }
    /// Both ways, side by side, on a computer with such a card.
    #[test]
    fn windows_knows_as_much_as_the_library() {
        assert_eq!(limits_in("Card A, 180.00\nCard B, [N/A]\n"), [("Card A".to_string(), 180.0)]);
        let Some(v) = Nvidia::open() else { return }; let l = limits();
        for _ in 0..4 { let (a, b) = (windows_cards(), v.read()); for t in &b { if let (Some(w), Some((_, most))) = (a.iter().find(|c| c.name == t.name), l.iter().find(|l| l.0 == t.name)) { println!("heat {:?} {:?}, watts {:?} {:?}, fan {:?} {:?}, memory {} {}", w.heat, t.heat, w.power.map(|p| p / 100.0 * most), t.watts, w.fan, t.fan, w.ram_total >> 20, t.ram_total >> 20); if let (Some(a), Some(b)) = (w.heat, t.heat) { assert!((a - b).abs() < 6.0); } } } std::thread::sleep(Duration::from_millis(400)); }
    }
    #[test]
    fn reads_what_windows_answers() {
        let mut b = vec![0u8; 40]; b[12] = 1; b[26] = 43;
        assert_eq!(celsius(&b), Some(43.0));
        b[12] = 0;
        assert_eq!((celsius(&b), celsius(&[])), (None, None));
        let c = |name: &str, watts| Card { name: name.into(), watts, luid: watts.is_none().then_some((0, 1)), ..Default::default() };
        let l = merge(vec![c("A", None), c("B", None)], vec![c("B", Some(5.0)), c("C", Some(6.0))]);
        assert_eq!((l.len(), l[1].watts, l[1].luid, l[2].name.as_str()), (3, Some(5.0), Some((0, 1)), "C"));
        println!("{:?}", windows_cards());
        let s = Sensors::start();
        std::thread::sleep(Duration::from_millis(1500));
        let n = s.now();
        println!("{:?} {:?}", n.cards, n.disks);
        assert!(n.cards.iter().all(|c| c.heat.is_none_or(|h| h < 130.0)));
    }
}
