// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The picture and the name of the program, made the same way as for the current one.
#[allow(dead_code)]
#[path = "../app/build.rs"]
mod app;
fn main() {
    println!("cargo:rerun-if-changed=../app/icon.ico");
    std::env::set_current_dir("../app").expect("the folder of the current program");
    app::main();
}
