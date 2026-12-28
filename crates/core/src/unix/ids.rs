// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What tells this computer from every other one. Nothing of it leaves this file as it is: see `crate::ids`.
/// The name of the processor.
#[cfg(target_os = "linux")]
pub fn processor() -> String { std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default().lines().find(|l| l.starts_with("model name") || l.starts_with("Model")).and_then(|l| l.split_once(':')).map(|l| l.1.trim().to_string()).unwrap_or_default() }
#[cfg(target_os = "macos")]
pub fn processor() -> String { super::told("/usr/sbin/sysctl", &["-n", "machdep.cpu.brand_string"]).trim().into() }
#[cfg(target_os = "linux")]
/// Kind and value. Of cards and disks there may be several. Serials are only told to root, so without that they are left out.
pub fn all() -> Vec<(&'static str, String)> {
    use super::line; let dmi = |n: &str| line(format!("/sys/class/dmi/id/{n}")); let inside = |d: &str| -> Vec<std::path::PathBuf> { let mut l: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect(); l.sort(); l };
    let mut l = vec![("machine", line("/etc/machine-id")), ("hardware", dmi("product_uuid")), ("hardware", line("/proc/device-tree/serial-number").trim_matches('\0').into()), ("board", dmi("board_serial"))];
    for c in inside("/sys/class/net") {
        // 0: this address belongs to the card. Others were made up by the system, and change.
        if c.join("device").exists() && line(c.join("addr_assign_type")) == "0" && line(c.join("type")) == "1" { l.push(("net", line(c.join("address")).replace(':', ""))); }
    }
    for d in inside("/sys/block") { if line(d.join("removable")) == "0" { for f in ["device/serial", "device/wwid"] { let s = line(d.join(f)); if !s.is_empty() { l.push(("disk", s)); break; } } } }
    for g in inside("/sys/class/drm") { if g.file_name().is_some_and(|n| !n.to_string_lossy().contains('-') && n.to_string_lossy().starts_with("card")) { l.push(("gpu", format!("{}:{}", line(g.join("device/vendor")), line(g.join("device/device"))))); } } l
}
#[cfg(target_os = "macos")]
pub fn all() -> Vec<(&'static str, String)> {
    use super::cf::{Device, Where}; let mut l = vec![];
    if let Some(d) = Device::all("IOPlatformExpertDevice").first() { let t = |k: &str| d.get(k, Where::Here).and_then(|t| t.text()).unwrap_or_default(); l.push(("machine", t("IOPlatformUUID"))); l.push(("hardware", t("IOPlatformSerialNumber"))); }
    for c in Device::all("IOEthernetController").iter().chain(&Device::all("IO80211Controller")) { if let Some(b) = c.get("IOMACAddress", Where::Here).and_then(|t| t.bytes()) { l.push(("net", b.iter().map(|b| format!("{b:02x}")).collect())); } }
    for d in Device::all("IOPCIDevice").iter().chain(&Device::all("AGXAccelerator")) { if let Some(m) = d.get("gpu-core-count", Where::Here).and_then(|t| t.number()) { l.push(("gpu", format!("apple {m}"))); } } l
}
