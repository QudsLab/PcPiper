// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Pages that browsers refuse. Not on this system yet.
pub fn put(sites: &[&str]) -> Result<(), String> { if sites.is_empty() { Ok(()) } else { Err("PcPiper can not block pages on this system yet.".into()) } }
