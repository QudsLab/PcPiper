// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! There is no place beside the clock here yet: the program ends when its last window is closed.
use crate::*;
pub static HIDDEN: AtomicBool = AtomicBool::new(false);
pub fn left() { if !SEEN.big.load(Relaxed) && !SEEN.small.load(Relaxed) { let _ = slint::quit_event_loop(); } }
pub fn answer(_: &Value) -> Result<Value, String> { Ok(json!({ "stays": false })) }
pub fn prepare(_: slint::Weak<SmallWindow>) -> Result<(), slint::PlatformError> { Ok(()) }
pub fn close() {}
pub fn wait() {}
