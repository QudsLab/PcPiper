//! Measures what every app on this computer uses, and remembers it.
//!
//! `win` asks Windows, `engine` turns the counters into rates and keeps them, `store` is the history,
//! `ipc` carries questions from the window to the background service.
#[cfg(not(all(windows, target_pointer_width = "64")))]
compile_error!("Only 64-bit Windows is supported so far. A new platform needs its own version of the `win` module.");

pub mod disk;
pub mod engine;
pub mod fyre;
pub mod geo;
pub mod ipc;
pub mod junk;
pub use whoisthere_model as model;
pub mod ovpn;
pub mod parts;
pub mod relay;
pub mod store;
pub mod tor;
pub mod vpn;
pub mod win;

pub type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub fn now() -> i64 { moment() as i64 }
/// The same with its fraction.
pub fn moment() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }
