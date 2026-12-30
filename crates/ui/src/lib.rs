// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Everything that is seen, for every system. It gets plain numbers and knows nothing of where they come from,
//! so a phone can use the same parts as Windows.
pub mod addresses;
pub mod apps;
pub mod band;
pub mod chart;
pub mod detail;
pub mod disk;
pub mod fade;
pub mod graph;
pub mod kit;
pub mod lands;
pub mod log;
pub mod look;
pub mod map;
pub mod menu;
pub mod packs;
mod apart;
pub mod pages;
pub mod report;
pub mod scene;
pub mod shell;
pub mod signs;
pub mod small;
pub mod sorts;
pub mod speed;
pub mod system;
pub mod text;
pub mod texture;
pub mod ready;
pub mod tips;
pub mod tools;
pub mod traffic;
pub mod usage;
pub mod tunnels;
pub mod vpn;
pub mod device;
pub mod wall;
pub mod why;
pub mod world;
/// The system this was built for, as people call it, and how the parts of its paths are set apart.
pub const OS: &str = if cfg!(windows) { "Windows" } else if cfg!(target_os = "macos") { "macOS" } else if cfg!(target_os = "android") { "Android" } else { "Linux" };
pub const SEP: char = std::path::MAIN_SEPARATOR;
/// The last part of a path.
pub fn own_name(path: &str) -> &str { path.rsplit(SEP).next().filter(|n| !n.is_empty()).unwrap_or(path) }
slint::include_modules!();
