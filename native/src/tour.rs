//! `pcpiper tour <folder>`: opens every page once, keeps a picture of each and a list of what was measured, and ends. This is how each
//! package is looked at on a computer of its own before it is published. Nobody else needs it.
use crate::*;
use std::path::{Path, PathBuf};

pub fn wanted() -> Option<PathBuf> { let mut a = std::env::args().skip(1); (a.next()? == "tour").then(|| a.next().map(PathBuf::from)).flatten() }
pub fn go(dir: PathBuf, big: slint::Weak<BigWindow>, small: slint::Weak<SmallWindow>) {
    let _ = std::fs::create_dir_all(&dir);
    // Nobody may wait for a window that does not come.
    { let dir = dir.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(150)); let _ = std::fs::write(dir.join("too-long.txt"), "It did not end by itself."); std::process::exit(3); }); }
    let now = || match ask(&Request::Now) { Ok(Reply::Now(s)) if s.ts > 0 => Some(s), _ => None };
    while now().is_none() { std::thread::sleep(Duration::from_millis(200)); }
    let first = now().and_then(|s| s.volumes.first().map(|v| v.name.clone())); if let Some(d) = &first { let _ = space::answer(space::Disk::Start(d.clone())); }
    std::thread::sleep(Duration::from_secs(8));
    for (i, p) in pcpiper_ui::shell::ALL.iter().enumerate().filter(|p| pcpiper_ui::shell::there(p.0)) { big::go(big::To::Page(i)); std::thread::sleep(Duration::from_millis(if i == pcpiper_ui::shell::DISK { 8000 } else { 2000 })); picture(&big, dir.join(format!("{}.png", p.0))); }
    { let s = small.clone(); let _ = s.upgrade_in_event_loop(|w| little::open(&w)); } std::thread::sleep(Duration::from_secs(3)); picture(&small, dir.join("small.png"));
    let report = now().map(|s| report(&s, first.as_deref())).unwrap_or_default(); let _ = std::fs::write(dir.join("report.json"), serde_json::to_string_pretty(&report).unwrap_or_default()); println!("{report:#}");
    let _ = slint::invoke_from_event_loop(|| { let _ = slint::quit_event_loop(); });
}
fn picture<T: ComponentHandle + 'static>(w: &slint::Weak<T>, to: PathBuf) {
    let (tell, done) = mpsc::channel(); let _ = w.upgrade_in_event_loop(move |w| { let r = w.window().take_snapshot().map_err(|e| e.to_string()).and_then(|b| write(&to, b.width(), b.height(), b.as_bytes())); if let Err(e) = r { eprintln!("{}: {e}", to.display()); } let _ = tell.send(()); });
    let _ = done.recv_timeout(Duration::from_secs(10));
}
fn write(to: &Path, w: u32, h: u32, b: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(to).map_err(|e| e.to_string())?; let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().and_then(|mut o| o.write_image_data(b)).map_err(|e| e.to_string())
}
fn report(s: &Snapshot, drive: Option<&str>) -> Value {
    let h = &s.host; let sum = |f: fn(&Proc) -> f64| s.procs.iter().map(f).sum::<f64>(); let disk = space::answer(space::Disk::State).unwrap_or_default();
    json!({ "system": pcpiper_ui::OS, "computer": whoisthere_core::win::perf::computer(), "traffic": format!("{:?}", s.traffic), "country": backend::home_country(), "zone": desk::zone(),
        "cpu": h.cpu, "threads": h.cores.len(), "ram": [h.ram_used, h.ram_total], "graphics": h.gpu, "cards": h.cards, "heat": h.heat, "disks": h.disks, "volumes": s.volumes, "battery": h.battery,
        "processes": s.procs.len(), "with cpu": s.procs.iter().filter(|p| p.cpu > 0.0).count(), "with memory": s.procs.iter().filter(|p| p.ram > 0).count(), "with path": s.procs.iter().filter(|p| !p.path.is_empty()).count(),
        "apps rx tx": [sum(|p| p.rx), sum(|p| p.tx)], "host rx tx": [h.rx, h.tx], "connections": s.conns.len(), "connections with app": s.conns.iter().filter(|c| c.pid != 0).count(), "scanned": drive, "scan": disk })
}
