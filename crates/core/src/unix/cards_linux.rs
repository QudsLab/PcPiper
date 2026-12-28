// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Graphics cards of AMD, Intel and others through the kernel, NVIDIA through its library, and NPUs.
use super::{super::{line, number, perf::disks}, nvidia::Nvidia};
use crate::model::{Card, Drive};
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, time::Instant};

/// One device the kernel knows. `bus` is where it is plugged in, "0000:03:00.0".
#[derive(Clone, Debug)]
struct Device { at: PathBuf, node: PathBuf, bus: String, name: String, npu: bool }
pub struct Cards { nvidia: Option<Nvidia>, all: Vec<Device>, looked: Instant, /** What each opened card had done until the last time. */ worked: HashMap<(u32, String), HashMap<String, u64>>, counters: HashMap<PathBuf, u64>, at: Instant }

/// Two numbers of maker and model -> their names, out of the list that most systems have.
fn called(maker: u32, model: u32, npu: bool) -> String {
    let who = match maker { 0x1002 | 0x1022 => "AMD", 0x8086 => "Intel", 0x10de => "NVIDIA", 0x1af4 => "Virtual", 0x15ad => "VMware", 0x1414 => "Microsoft", 0x1d17 => "Zhaoxin", _ => "" };
    let list = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids", "/usr/share/pci.ids"].iter().find_map(|p| fs::read_to_string(p).ok()).unwrap_or_default();
    if let Some(n) = model_in(&list, maker, model) { return format!("{who} {n}").trim().into(); } format!("{who} {}", if npu { "NPU" } else { "graphics" }).trim().into()
}
/// "Navi 33 [Radeon RX 7600]": the part in brackets is what people know.
fn model_in(list: &str, maker: u32, model: u32) -> Option<String> {
    let (maker, model) = (format!("{maker:04x}  "), format!("\t{model:04x}  ")); let n = list.lines().skip_while(|l| !l.starts_with(&maker)).skip(1).take_while(|l| l.starts_with('\t') || l.starts_with('#')).find_map(|l| l.strip_prefix(&model))?;
    Some(n.split_once('[').and_then(|x| x.1.split_once(']')).map_or(n, |x| x.0).trim().into())
}
fn hex(p: PathBuf) -> u32 { u32::from_str_radix(line(p).trim_start_matches("0x"), 16).unwrap_or(0) }
fn devices() -> Vec<Device> {
    let mut out: Vec<Device> = vec![];
    for (dir, start, npu) in [("/sys/class/drm", "card", false), ("/sys/class/accel", "accel", true)] {
        let mut l: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()?.strip_prefix(start)).is_some_and(|n| n.parse::<u32>().is_ok())).collect(); l.sort();
        for node in l {
            let Ok(at) = fs::canonicalize(node.join("device")) else { continue }; let (maker, model) = (hex(at.join("vendor")), hex(at.join("device"))); let driver = fs::read_link(at.join("driver")).ok().and_then(|d| Some(d.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
            // NVIDIA's cards tell more through its library; screens of virtual machines and servers draw nothing.
            if driver == "nvidia" || matches!(driver.as_str(), "ast" | "mgag200" | "bochs-drm" | "simple-framebuffer" | "vkms" | "evdi" | "udl") || matches!(maker, 0x1a03 | 0x102b | 0x1234 | 0x1b36) || out.iter().any(|d| d.at == at) { continue; }
            // Those of small boards have no such numbers, only the name of their driver.
            let name = if maker == 0 { if driver.is_empty() { continue; } format!("Graphics ({driver})") } else { called(maker, model, npu) }; let bus = at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); out.push(Device { at, node, bus, name, npu });
        }
    }
    out
}
fn hwmon(at: &Path) -> Option<PathBuf> { fs::read_dir(at.join("hwmon")).ok()?.flatten().next().map(|e| e.path()) }

/// What the kernel writes beside an open card (fdinfo): "drm-pdev: 0000:03:00.0", "drm-engine-gfx: 123 ns", "drm-memory-vram: 5 KiB".
#[derive(Default, Debug, PartialEq)]
struct Open { bus: String, driver: String, client: String, engines: HashMap<String, u64>, /** Work and all time, in cycles. */ cycles: HashMap<String, (u64, u64)>, many: HashMap<String, u64>, bytes: u64 }
fn open(t: &str) -> Option<Open> {
    let mut o = Open::default(); let (mut on, mut kept, mut old) = (0, 0, 0);
    for l in t.lines() {
        let Some((k, v)) = l.split_once(':') else { continue }; let Some(k) = k.strip_prefix("drm-") else { continue }; let v = v.trim(); let mut w = v.split_whitespace(); let n = w.next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0); let size = n * match w.next() { Some("KiB") => 1 << 10, Some("MiB") => 1 << 20, Some("GiB") => 1 << 30, _ => 1 };
        if k == "pdev" { o.bus = v.into(); } else if k == "driver" { o.driver = v.into(); } else if k == "client-id" { o.client = v.into(); }
        else if let Some(e) = k.strip_prefix("engine-capacity-") { o.many.insert(e.into(), n); } else if let Some(e) = k.strip_prefix("engine-") { o.engines.insert(e.into(), n); }
        else if let Some(e) = k.strip_prefix("total-cycles-") { o.cycles.entry(e.into()).or_default().1 = n; } else if let Some(e) = k.strip_prefix("cycles-") { o.cycles.entry(e.into()).or_default().0 = n; }
        else if k.starts_with("resident-") { on += size; } else if k.starts_with("total-") { kept += size; } else if k.starts_with("memory-") { old += size; }
    }
    o.bytes = [on, old, kept].into_iter().find(|b| *b > 0).unwrap_or(0); (!o.client.is_empty()).then_some(o)
}
/// All open cards of the processes that we may look at, each only once.
fn opened() -> Vec<(u32, Open)> {
    let (mut out, mut seen) = (vec![], HashSet::new());
    for p in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = p.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        for f in fs::read_dir(p.path().join("fd")).into_iter().flatten().flatten() {
            if !fs::read_link(f.path()).is_ok_and(|l| l.starts_with("/dev/dri") || l.starts_with("/dev/accel")) { continue; }
            if let Some(o) = fs::read_to_string(p.path().join("fdinfo").join(f.file_name())).ok().and_then(|t| open(&t)) { if seen.insert((o.driver.clone(), o.bus.clone(), o.client.clone())) { out.push((pid, o)); } }
        }
    }
    out
}

impl Cards {
    pub fn open() -> Cards { Cards { nvidia: Nvidia::open(), all: devices(), looked: Instant::now(), worked: HashMap::new(), counters: HashMap::new(), at: Instant::now() } }
    pub fn read(&mut self) -> (Vec<Card>, HashMap<u32, (f64, u64)>) {
        if self.looked.elapsed().as_secs() > 60 { self.all = devices(); self.looked = Instant::now(); }
        let mut of = HashMap::new(); let mut out = self.nvidia.as_mut().map(|n| n.read(&mut of)).unwrap_or_default(); if self.all.is_empty() { return (out, of); }
        let secs = self.at.elapsed().as_secs_f64().max(1e-3); self.at = Instant::now(); let mut now = HashMap::new(); let mut whole = HashMap::<(String, String), f64>::new(); let mut held = HashMap::<String, u64>::new();
        for (pid, o) in opened() {
            let key = (pid, format!("{} {}", o.bus, o.client)); let old = self.worked.get(&key); let mut all = HashMap::new(); let mut most = 0.0f64;
            for (e, n) in &o.engines { let had = old.and_then(|m| m.get(e)).copied().unwrap_or(*n); let v = n.saturating_sub(had) as f64 / 1e9 / secs * 100.0 / (*o.many.get(e).unwrap_or(&1)).max(1) as f64; most = most.max(v); *whole.entry((o.bus.clone(), e.clone())).or_default() += v; all.insert(e.clone(), *n); }
            for (e, (n, t)) in &o.cycles { let time = format!("{e} time"); let had = |k: &str, n: u64| old.and_then(|m| m.get(k)).copied().unwrap_or(n); let (a, b) = (n.saturating_sub(had(e, *n)), t.saturating_sub(had(&time, *t))); let v = if b == 0 { 0.0 } else { a as f64 / b as f64 * 100.0 / (*o.many.get(e).unwrap_or(&1)).max(1) as f64 }; most = most.max(v); *whole.entry((o.bus.clone(), e.clone())).or_default() += v; all.insert(e.clone(), *n); all.insert(time, *t); }
            let npu = self.all.iter().any(|d| d.npu && d.bus == o.bus); *held.entry(o.bus.clone()).or_default() += o.bytes; if !npu { let p: &mut (f64, u64) = of.entry(pid).or_default(); p.0 = p.0.max(most.min(100.0)); p.1 += o.bytes; } now.insert(key, all);
        }
        self.worked = now;
        for d in self.all.clone() { let seen = whole.iter().filter(|w| w.0 .0 == d.bus).map(|w| *w.1).reduce(f64::max); let c = self.card(&d, secs, seen, held.get(&d.bus).copied().unwrap_or(0)); out.push(c); }
        (out, of)
    }
    /// How much a counter grew. The kernel gives milliseconds or microseconds in which something was the case.
    fn grew(&mut self, p: PathBuf) -> Option<f64> { let n = number(&p)? as u64; let old = self.counters.insert(p, n)?; Some(n.saturating_sub(old) as f64) }
    fn card(&mut self, d: &Device, secs: f64, seen: Option<f64>, held: u64) -> Card {
        let n = |f: &str| number(d.at.join(f)); let h = hwmon(&d.at); let hn = |f: &str| number(h.as_ref()?.join(f)); let some = |v: Option<f64>, k: f64| v.map(|v| v / k);
        // AMD tells it. An NPU of Intel tells how long it worked. For graphics of Intel the time it slept stands there, if nobody can be seen using it.
        let mut load = n("gpu_busy_percent"); if d.npu { load = self.grew(d.at.join("npu_busy_time_us")).map(|us| us / 1e4 / secs); } if load.is_none() { load = seen; }
        if load.is_none() && !d.npu { for p in [d.node.join("gt/gt0/rc6_residency_ms"), d.node.join("power/rc6_residency_ms"), d.at.join("tile0/gt0/gtidle/idle_residency_ms")] { if let Some(ms) = self.grew(p) { load = Some(100.0 - ms / 10.0 / secs); break; } } }
        // Graphics inside of a processor take the memory of the computer (GTT), and only a small part is their own.
        let (own, own_used) = (n("mem_info_vram_total").unwrap_or(0.0), n("mem_info_vram_used").unwrap_or(0.0)); let (total, used) = if own > 0.0 && own < (1u64 << 30) as f64 { (own + n("mem_info_gtt_total").unwrap_or(0.0), own_used + n("mem_info_gtt_used").unwrap_or(0.0)) } else { (own, own_used) };
        let watts = some(hn("power1_average").or_else(|| hn("power1_input")), 1e6).or_else(|| self.grew(h.as_ref()?.join("energy1_input")).map(|uj| uj / 1e6 / secs)); let fan = match (hn("pwm1"), hn("pwm1_max").unwrap_or(255.0)) { (Some(v), most) if most > 0.0 => Some((v / most * 100.0).min(100.0)), _ => None };
        Card { name: d.name.clone(), npu: d.npu, load: load.map(|l| l.clamp(0.0, 100.0)), ram_total: total as u64, ram_used: if used > 0.0 { used as u64 } else { n("npu_memory_utilization").map_or(held, |v| v as u64) }, heat: some(hn("temp1_input").or_else(|| hn("temp2_input")), 1000.0).filter(|t| (1.0..130.0).contains(t)), watts: watts.filter(|w| *w < 2000.0), fan, rpm: hn("fan1_input"), ..Default::default() }
    }
}

pub fn drives() -> Vec<Drive> {
    disks().into_iter().enumerate().map(|(i, n)| {
        let at = PathBuf::from("/sys/block").join(&n); let name = [line(at.join("device/vendor")), line(at.join("device/model"))].join(" "); let name = name.trim().trim_start_matches("ATA ").to_string();
        // A disk of NVMe has its sensor beside it, others below it (drivetemp).
        let heat = [at.join("device/hwmon"), at.join("device/device/hwmon"), at.join("device")].iter().find_map(|d| fs::read_dir(d).ok()?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("hwmon")).find_map(|e| number(e.path().join("temp1_input")))).map(|t| t / 1000.0).filter(|t| (1.0..130.0).contains(t));
        Drive { number: i as u32, name: if name.is_empty() { format!("Disk {n}") } else { name }, solid: number(at.join("queue/rotational")).map(|v| v == 0.0), heat, ..Default::default() }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_all_makers() {
        let amd = open("pos: 0\ndrm-driver: amdgpu\ndrm-client-id: 9\ndrm-pdev: 0000:03:00.0\ndrm-memory-vram: 2048 KiB\ndrm-memory-gtt: 0 KiB\ndrm-engine-gfx: 5000 ns\ndrm-engine-capacity-gfx: 1\n").unwrap(); assert_eq!((amd.bus.as_str(), amd.engines["gfx"], amd.bytes), ("0000:03:00.0", 5000, 2 << 20));
        let xe = open("drm-driver: xe\ndrm-client-id: 2\ndrm-pdev: 0000:00:02.0\ndrm-total-vram0: 9 MiB\ndrm-resident-vram0: 3 MiB\ndrm-cycles-rcs: 10\ndrm-total-cycles-rcs: 100\n").unwrap(); assert_eq!((xe.cycles["rcs"], xe.bytes), ((10, 100), 3 << 20)); assert_eq!(open("pos: 0\nflags: 02\n"), None);
        let l = "1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t7480  Navi 33 [Radeon RX 7600]\n8086  Intel Corporation\n\t7d1d  Meteor Lake NPU\n"; assert_eq!((model_in(l, 0x1002, 0x7480), model_in(l, 0x8086, 0x7d1d), model_in(l, 0x1002, 0x7d1d)), (Some("Radeon RX 7600".into()), Some("Meteor Lake NPU".into()), None));
    }
    /// A computer with an AMD card, one of Intel, and an NPU, made of files.
    #[test]
    fn measures_made_up_cards() {
        let dir = std::env::temp_dir().join(format!("pcpiper-cards-{}", std::process::id())); let put = |p: &str, v: &str| { let p = dir.join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, v).unwrap(); };
        for (p, v) in [("amd/gpu_busy_percent", "37\n"), ("amd/mem_info_vram_total", "8573157376\n"), ("amd/mem_info_vram_used", "1000000000\n"), ("amd/hwmon/hwmon1/temp1_input", "51000\n"), ("amd/hwmon/hwmon1/power1_average", "42000000\n"), ("amd/hwmon/hwmon1/pwm1", "51\n"), ("amd/hwmon/hwmon1/fan1_input", "900\n"), ("npu/npu_busy_time_us", "1000000\n"), ("node/gt/gt0/rc6_residency_ms", "1000\n")] { put(p, v); }
        let mut c = Cards { nvidia: None, all: vec![], looked: Instant::now(), worked: HashMap::new(), counters: HashMap::new(), at: Instant::now() }; let d = |at: &str, npu| Device { at: dir.join(at), node: dir.join("node"), bus: at.into(), name: at.into(), npu };
        let a = c.card(&d("amd", false), 2.0, None, 0); assert_eq!((a.load, a.ram_total, a.heat, a.watts, a.fan, a.rpm), (Some(37.0), 8573157376, Some(51.0), Some(42.0), Some(20.0), Some(900.0)));
        assert_eq!((c.card(&d("npu", true), 2.0, None, 0).load, c.card(&d("intel", false), 2.0, None, 0).load), (None, None)); put("npu/npu_busy_time_us", "1500000\n"); put("node/gt/gt0/rc6_residency_ms", "2500\n");
        assert_eq!((c.card(&d("npu", true), 2.0, None, 0).load, c.card(&d("intel", false), 2.0, None, 0).load), (Some(25.0), Some(25.0))); assert_eq!(c.card(&d("intel", false), 2.0, Some(60.0), 0).load, Some(60.0)); fs::remove_dir_all(dir).unwrap();
    }
}
