// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Measures what every app on this computer uses, and remembers it.
//!
//! `win` asks the system (on Linux and macOS the files are in `unix`), `engine` turns the counters into rates and keeps them, `store` is the history,
//! `ipc` carries questions from the window to the background service.
#[cfg(not(all(any(windows, target_os = "linux", target_os = "macos"), target_pointer_width = "64")))]
compile_error!("Only 64-bit Windows, Linux and macOS are supported. A new platform needs its own version of the `win` module.");

pub mod beat;
pub mod cloud;
pub mod deep;
pub mod disk;
pub mod engine;
pub mod free;
pub mod fyre;
pub mod geo;
pub mod hosts;
pub mod ids;
#[cfg(windows)]
pub mod ipc;
#[cfg(unix)]
#[path = "unix/ipc.rs"]
pub mod ipc;
pub mod junk;
pub use whoisthere_model as model;
pub mod meet;
pub mod near;
pub mod ovpn;
pub mod parts;
pub mod record;
pub mod relay;
pub mod same;
pub mod sheet;
pub mod store;
pub mod tested;
pub mod tor;
pub mod vpn;
#[cfg(windows)]
pub mod win;
#[cfg(unix)]
#[path = "unix/mod.rs"]
pub mod win;

pub type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Whoever wants to hear of mistakes that stop nobody.
pub static TELL: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();
pub fn note(what: &str) { eprintln!("{what}"); if let Some(f) = TELL.get() { f(what); } }

/// Smaller, for the way to the window and for the disk. The quick kind: it takes less time than it saves.
pub(crate) fn pack(b: &[u8]) -> Vec<u8> { use std::io::Write; let mut o = flate2::write::DeflateEncoder::new(Vec::with_capacity(b.len() / 6), flate2::Compression::fast()); let _ = o.write_all(b); o.finish().unwrap_or_default() }
/// None: it is damaged, or larger than anything of ours.
pub(crate) fn unpack(b: &[u8]) -> Option<Vec<u8>> { use std::io::Read; const MOST: u64 = 1 << 30; let mut o = vec![]; let n = flate2::read::DeflateDecoder::new(b).take(MOST).read_to_end(&mut o).ok()?; ((n as u64) < MOST).then_some(o) }
pub fn now() -> i64 { moment() as i64 }
/// The same with its fraction.
pub fn moment() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }
