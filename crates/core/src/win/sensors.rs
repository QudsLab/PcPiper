//! Temperatures, and what a graphics card says about itself.
use crate::model::{Card, Drive};
use std::{ffi::{c_char, c_void, CStr}, ptr::{null, null_mut}, sync::{Arc, Mutex, Weak}, time::Duration};
use windows_sys::{Wdk::Graphics::Direct3D::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{LibraryLoader::*, IO::DeviceIoControl}}};

/// What Windows itself knows about each card, whoever made it. Older drivers leave the sensors out.
fn windows_cards() -> Vec<Card> {
    unsafe {
        let mut list: [D3DKMT_ADAPTERINFO; 16] = std::mem::zeroed();
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: list.as_mut_ptr() };
        if D3DKMTEnumAdapters2(&mut e) < 0 { return vec![]; }
        let mut out: Vec<Card> = vec![];
        for a in &list[..(e.NumAdapters as usize).min(16)] {
            let one = card(a.hAdapter).map(|c| Card { luid: Some((a.AdapterLuid.HighPart, a.AdapterLuid.LowPart)), ..c });
            D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter });
            out.extend(one);
        }
        out
    }
}
unsafe fn card(h: u32) -> Option<Card> {
    unsafe fn ask<T>(h: u32, what: i32) -> Option<T> {
        let mut v: T = std::mem::zeroed();
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: h, Type: what, pPrivateDriverData: (&mut v as *mut T).cast(), PrivateDriverDataSize: size_of::<T>() as u32 };
        (D3DKMTQueryAdapterInfo(&mut q) >= 0).then_some(v)
    }
    const DRAWS: u32 = 1;
    const SOFTWARE: u32 = 4;
    let kind: u32 = ask(h, KMTQAITYPE_ADAPTERTYPE)?;
    if kind & DRAWS == 0 || kind & SOFTWARE != 0 { return None; }
    let name = ask::<D3DKMT_ADAPTERREGISTRYINFO>(h, KMTQAITYPE_ADAPTERREGISTRYINFO).map(|r| { let s = r.AdapterString; super::text(&s) }).filter(|n| !n.is_empty()).unwrap_or("Graphics card".into());
    let size = ask::<D3DKMT_SEGMENTSIZEINFO>(h, KMTQAITYPE_GETSEGMENTSIZE).map_or(0, |s| s.DedicatedVideoMemorySize);
    let now = ask::<D3DKMT_ADAPTER_PERFDATA>(h, KMTQAITYPE_ADAPTERPERFDATA).map(|p| (p.Temperature, p.Power, p.FanRPM)).unwrap_or_default();
    let some = |v: u32, k: f64| (v > 0).then_some(v as f64 / k);
    Some(Card { name, ram_total: size, heat: some(now.0, 10.0).filter(|t| (1.0..130.0).contains(t)), power: some(now.1, 10.0).filter(|p| *p <= 200.0), rpm: some(now.2, 1.0).filter(|r| *r < 20_000.0), ..Default::default() })
}
/// The maker's own library knows more. Where there is one, its numbers win.
fn merge(mut all: Vec<Card>, told: Vec<Card>) -> Vec<Card> {
    for t in told {
        match all.iter_mut().find(|c| c.name == t.name && c.watts.is_none() && c.load.is_none()) { Some(c) => *c = Card { luid: c.luid, power: c.power, rpm: c.rpm, ..t }, None => all.push(t) }
    }
    all
}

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
            let (nvidia, mut n) = (Nvidia::open(), 0u32);
            loop {
                let cards = merge(windows_cards(), nvidia.as_ref().map(|n| n.read()).unwrap_or_default());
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
