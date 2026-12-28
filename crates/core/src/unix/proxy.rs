// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The proxy setting of the system. PcPiper does not change it on this system.
pub const SCRIPT: &str = "/whoisthere.pac";
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Setting { pub flags: u32, pub script: String }
impl Setting { pub fn ours(&self) -> bool { false } }
pub fn read() -> Option<Setting> { None }
pub fn write(_: &Setting) -> Result<(), String> { Err("PcPiper does not change the proxy setting of this system.".into()) }
pub fn with_script(old: &Setting, _: u16) -> Setting { old.clone() }
pub fn without() -> Setting { Setting { flags: 0, script: String::new() } }
