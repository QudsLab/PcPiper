// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! NVIDIA's own library, which comes with its driver. Each name has exactly the parameters NVIDIA writes in nvml.h.
use crate::model::Card;
use std::{collections::HashMap, ffi::{c_char, c_void, CStr}, ptr::null_mut};
type One<A> = unsafe extern "C" fn(*mut c_void, A) -> i32;
type Two<A, B> = unsafe extern "C" fn(*mut c_void, A, B) -> i32;
#[repr(C)] #[derive(Clone, Copy, Default)] struct Used { pid: u32, bytes: u64, a: u32, b: u32 }
#[repr(C)] #[derive(Clone, Copy, Default)] struct Busy { pid: u32, at: u64, load: u32, memory: u32, writes: u32, reads: u32 }
type Users = Option<Two<*mut u32, *mut Used>>;
pub struct Nvidia { cards: Vec<*mut c_void>, seen: u64, name: Two<*mut c_char, u32>, heat: Two<u32, *mut u32>, memory: One<*mut [u64; 3]>, load: One<*mut [u32; 2]>, power: One<*mut u32>, fan: One<*mut u32>, draws: Users, computes: Users, busy: Option<unsafe extern "C" fn(*mut c_void, *mut Busy, *mut u32, u64) -> i32> }
unsafe impl Send for Nvidia {}
impl Nvidia {
    pub fn open() -> Option<Nvidia> {
        unsafe {
            let lib = libc::dlopen(c"libnvidia-ml.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL); if lib.is_null() { return None; }
            let find = |n: &CStr| Some(libc::dlsym(lib, n.as_ptr())).filter(|p| !p.is_null()); macro_rules! get { ($n:literal) => { std::mem::transmute::<*mut c_void, _>(find($n)?) } } macro_rules! may { ($n:literal) => { find($n).map(|p| std::mem::transmute::<*mut c_void, _>(p)) } }
            let init: unsafe extern "C" fn() -> i32 = get!(c"nvmlInit_v2"); let count: unsafe extern "C" fn(*mut u32) -> i32 = get!(c"nvmlDeviceGetCount_v2"); let by: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32 = get!(c"nvmlDeviceGetHandleByIndex_v2");
            let mut n = 0; if init() != 0 || count(&mut n) != 0 { return None; } let cards: Vec<_> = (0..n.min(16)).filter_map(|i| { let mut h = null_mut(); (by(i, &mut h) == 0).then_some(h) }).collect(); if cards.is_empty() { return None; }
            Some(Nvidia { cards, seen: 0, name: get!(c"nvmlDeviceGetName"), heat: get!(c"nvmlDeviceGetTemperature"), memory: get!(c"nvmlDeviceGetMemoryInfo"), load: get!(c"nvmlDeviceGetUtilizationRates"), power: get!(c"nvmlDeviceGetPowerUsage"), fan: get!(c"nvmlDeviceGetFanSpeed"), draws: may!(c"nvmlDeviceGetGraphicsRunningProcesses_v3"), computes: may!(c"nvmlDeviceGetComputeRunningProcesses_v3"), busy: may!(c"nvmlDeviceGetProcessUtilization") })
        }
    }
    pub fn read(&mut self, of: &mut HashMap<u32, (f64, u64)>) -> Vec<Card> {
        let from = self.seen; self.cards.clone().into_iter().map(|h| unsafe {
            let (mut name, mut heat, mut memory, mut load, mut power, mut fan) = ([0 as c_char; 96], 0u32, [0u64; 3], [0u32; 2], 0u32, 0u32);
            let mut mine = HashMap::<u32, u64>::new(); for f in [self.draws, self.computes].into_iter().flatten() { let mut l = [Used::default(); 128]; let mut n = 128; if f(h, &mut n, l.as_mut_ptr()) == 0 { for u in &l[..(n as usize).min(128)] { if u.bytes != u64::MAX { let m = mine.entry(u.pid).or_default(); *m = (*m).max(u.bytes); } } } } for (p, b) in mine { of.entry(p).or_default().1 += b; }
            if let Some(f) = self.busy { let mut l = [Busy::default(); 256]; let mut n = 256; if f(h, l.as_mut_ptr(), &mut n, from) == 0 { let mut last = HashMap::<u32, Busy>::new(); for b in &l[..(n as usize).min(256)] { self.seen = self.seen.max(b.at); let o = last.entry(b.pid).or_insert(*b); if b.at >= o.at { *o = *b; } } for (p, b) in last { let o = of.entry(p).or_default(); o.0 = o.0.max(b.load.min(100) as f64); } } }
            Card { name: if (self.name)(h, name.as_mut_ptr(), 96) == 0 { CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned() } else { "NVIDIA graphics".into() }, heat: ((self.heat)(h, 0, &mut heat) == 0).then_some(heat as f64), load: ((self.load)(h, &mut load) == 0).then_some(load[0].min(100) as f64), watts: ((self.power)(h, &mut power) == 0).then_some(power as f64 / 1000.0), fan: ((self.fan)(h, &mut fan) == 0).then_some(fan as f64), ram_total: if (self.memory)(h, &mut memory) == 0 { memory[0] } else { 0 }, ram_used: memory[2], ..Default::default() }
        }).collect()
    }
}
