//! Everything that is seen, for every system. It gets plain numbers and knows nothing of where they come from,
//! so a phone can use the same parts as Windows.
pub mod apps;
pub mod band;
pub mod chart;
pub mod detail;
pub mod disk;
pub mod graph;
pub mod kit;
pub mod lands;
pub mod log;
pub mod look;
pub mod map;
pub mod scene;
pub mod shell;
pub mod signs;
pub mod small;
pub mod system;
pub mod text;
pub mod traffic;
pub mod vpn;
pub mod wall;
pub mod world;
slint::include_modules!();
