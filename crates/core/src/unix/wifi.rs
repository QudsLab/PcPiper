// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Which Wi-Fi network this computer is in. Not on this system yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Air { pub name: String, pub station: String, pub open: bool }
pub fn air() -> Result<(Option<Air>, Vec<Air>), String> { Err("PcPiper does not watch Wi-Fi on this system yet.".into()) }
