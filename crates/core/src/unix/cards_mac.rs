// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Graphics of Apple, AMD and Intel: macOS writes the same numbers for all of them.
use super::super::{cf::{Device, Where}, perf::number_of};
use crate::model::{Card, Drive};
use std::collections::HashMap;
pub struct Cards;
impl Cards {
    pub fn open() -> Cards { Cards }
    pub fn read(&mut self) -> (Vec<Card>, HashMap<u32, (f64, u64)>) {
        let mut out: Vec<Card> = vec![];
        for d in Device::all("IOAccelerator") {
            let Some(s) = d.get("PerformanceStatistics", Where::Here) else { continue }; let n = |l: &[&str]| l.iter().find_map(|k| s.number_of(k)); let name = d.get("model", Where::Here).or_else(|| d.get("model", Where::Above)).and_then(|t| t.text()).filter(|t| !t.is_empty()).unwrap_or_else(|| "Graphics".into());
            // Apple's own have no memory of their own: they use that of the computer.
            let own = d.get("VRAM,totalMB", Where::Above).and_then(|v| v.number()).map_or(0, |m| (m as u64) << 20);
            out.push(Card { name, load: n(&["Device Utilization %", "GPU Activity(%)", "Device Utilization % at cur p-state"]).map(|l| l.clamp(0.0, 100.0)), ram_total: own, ram_used: n(&["vramUsedBytes", "In use system memory", "inUseVidMemoryBytes"]).unwrap_or(0.0) as u64, heat: n(&["Temperature(C)"]).filter(|t| (1.0..130.0).contains(t)), watts: n(&["Total Power(W)"]).filter(|w| *w > 0.0), fan: n(&["Fan Speed(%)"]), rpm: n(&["Fan Speed(RPM)"]), ..Default::default() });
        }
        (out, HashMap::new())
    }
}
pub fn drives() -> Vec<Drive> {
    let mut l: Vec<Drive> = Device::all("IOBlockStorageDriver").into_iter().filter_map(|d| {
        let number = number_of(&d)?; let about = d.get("Device Characteristics", Where::Above); let t = |k: &str| about.as_ref().and_then(|a| a.text_of(k)); Some(Drive { number, name: t("Product Name").unwrap_or_else(|| format!("Disk {number}")), solid: match t("Medium Type").as_deref() { Some("Solid State") => Some(true), Some("Rotational") => Some(false), _ => None }, ..Default::default() })
    }).collect(); l.sort_by_key(|d| d.number); l
}
