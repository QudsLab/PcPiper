// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The light of the screens can not be set here yet, and the page for it is not shown.
use crate::*;
pub fn answer(_: &Value) -> Result<Value, String> { Err("The screens can not be set on this system yet.".into()) }
pub fn evening(_warm: f64, _anew: bool) {}
pub fn resume() {}
pub fn close() {}
