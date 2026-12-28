// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Here the system installs and removes the program, from a package. What is left is the address of the website.
use crate::*;
pub const LINK: &str = "pcpiper:";
pub const WINDOW: &str = "";
const HELP: &str = "pcpiper          open the window
pcpiper small    open only the small window
pcpiper headless count without a window, for a computer without a screen (Linux)
pcpiper signin   sign in from the terminal, signout ends it (Linux)
pcpiper remote   on, off, status or show: planned, numbers of this computer in your account (Linux)
pcpiper mcp      for AI tools: talks to the one that runs, over stdin and stdout
pcpiper --version";

/// Words for the terminal. None: the window is wanted.
pub fn run(args: &[String]) -> Result<Option<i32>, slint::PlatformError> {
    Ok(match args.get(1).map(String::as_str) {
        None | Some("small" | "updated") => None,
        // An older macOS gives a program that is opened from the Finder a number of its own.
        Some(a) if a.starts_with("-psn_") => None,
        Some("--version" | "-V") => { println!("PcPiper {}", env!("CARGO_PKG_VERSION")); Some(0) }
        Some("--help" | "-h") => { println!("{HELP}"); Some(0) }
        Some(_) => { eprintln!("{HELP}"); Some(2) }
    })
}
/// Such an address may only be this long, and says nothing but letters, numbers and what belongs to an address.
pub fn hand_over(l: &str) {
    if l.len() > 600 || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b":/?&=-_.%".contains(&b)) { return; }
    // The one that runs takes it. Without one, this one will, once its window is there.
    if !desk::tell(l) { let l = l.to_string(); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(2)); big::go(big::To::Account); account::link(&l); }); }
}
/// At the very first start: what is it wanted for?
pub fn wait_to_close() { if setting("asks").is_null() { keep("asks", &json!(true)); } }
pub fn wait_for_links() { #[cfg(target_os = "macos")] links::hear(); desk::listen(); }
#[cfg(target_os = "macos")]
#[path = "links_mac.rs"]
mod links;
