// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! `pcpiper tour <folder>`: opens every page once, keeps a picture of each and a list of what was measured, and ends. This is how each
//! package is looked at on a computer of its own before it is published. Nobody else needs it.
use crate::*;
use std::path::{Path, PathBuf};

pub fn wanted() -> Option<PathBuf> { let mut a = std::env::args().skip(1); (a.next()? == "tour").then(|| a.next().map(PathBuf::from)).flatten() }
/// `at-640-300` presses there, `right-…` with the other button, `drag-1-2-3-4` from one place to another: the way it comes from a mouse.
#[cfg(debug_assertions)]
fn hand(big: &slint::Weak<BigWindow>, name: &str) -> bool {
    use slint::platform::{PointerEventButton::{Left, Right}, WindowEvent::*}; let mut w = name.split('-'); let what = w.next().unwrap_or(""); if !["at", "right", "drag"].contains(&what) { return false; }
    let n: Vec<f32> = w.filter_map(|v| v.parse().ok()).collect(); if n.len() < 2 { return false; } let p = |i: usize| slint::LogicalPosition::new(n[i], n[i + 1]); let button = if what == "right" { Right } else { Left }; let end = if n.len() > 3 { p(2) } else { p(0) };
    let mut l = vec![PointerMoved { position: p(0) }, PointerPressed { position: p(0), button }]; if n.len() > 3 { for i in 1..=6 { let k = i as f32 / 6.0; l.push(PointerMoved { position: slint::LogicalPosition::new(n[0] + (n[2] - n[0]) * k, n[1] + (n[3] - n[1]) * k) }); } } l.push(PointerReleased { position: end, button });
    for e in l { let _ = big.upgrade_in_event_loop(move |b| b.window().dispatch_event(e)); std::thread::sleep(Duration::from_millis(60)); } true
}
pub fn go(dir: PathBuf, big: slint::Weak<BigWindow>, small: slint::Weak<SmallWindow>) {
    let _ = std::fs::create_dir_all(&dir);
    // Nobody may wait for a window that does not come.
    { let dir = dir.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(170)); let _ = std::fs::write(dir.join("too-long.txt"), "It did not end by itself."); std::process::exit(3); }); }
    let now = || match ask(&Request::Now) { Ok(Reply::Now(s)) if s.ts > 0 => Some(s), _ => None };
    while now().is_none() { std::thread::sleep(Duration::from_millis(200)); }
    // For measuring the memory: this many seconds before the drive is read, and this many more for reading it to the end.
    let stay = std::env::var("PCPIPER_STAY").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0); let since = std::time::Instant::now(); let mark = |what: &str| if stay > 0 { eprintln!("{:.1} {what}", since.elapsed().as_secs_f32()); };
    if stay > 0 { let _ = big.upgrade_in_event_loop(|w| w.window().set_size(slint::PhysicalSize::new(1920, 1080))); }
    mark("open, at rest"); std::thread::sleep(Duration::from_secs(stay)); mark("reads the drive and opens every page");
    let first = now().and_then(|s| s.volumes.first().map(|v| v.name.clone())); if let Some(d) = first.as_ref().filter(|_| std::env::var_os("PCPIPER_DEMO").is_none()) { let _ = space::answer(space::Disk::Start(d.clone())); }
    // `PCPIPER_DEMO_SIZE=2560x1600`: larger than the screen may be.
    #[cfg(debug_assertions)] if let Some((w, h)) = std::env::var("PCPIPER_DEMO_SIZE").ok().and_then(|s| { let (w, h) = s.split_once('x')?; Some((w.parse().ok()?, h.parse().ok()?)) }) { std::thread::sleep(Duration::from_secs(2)); let _ = big.upgrade_in_event_loop(move |b| b.window().set_size(slint::PhysicalSize::new(w, h))); }
    // `PCPIPER_DEMO_SHOW=kept:3000,late:900`: only these states, and so long before the picture.
    #[cfg(debug_assertions)] if let Ok(l) = std::env::var("PCPIPER_DEMO_SHOW") {
        let mut reel = None;
        std::thread::sleep(Duration::from_secs(2)); for s in l.split(',') { let (name, ms) = s.split_once(':').unwrap_or((s, "1500")); if name == "film" { reel = Some(film(big.clone(), dir.clone())); std::thread::sleep(Duration::from_millis(ms.parse().unwrap_or(0))); continue; } if !hand(&big, name) { big::go(big::To::Show(name.into())); } std::thread::sleep(Duration::from_millis(ms.parse().unwrap_or(1500))); if reel.is_none() { picture(&big, dir.join(format!("{name}.png"))); } }
        ROLLS.store(false, std::sync::atomic::Ordering::Relaxed); if let Some(r) = reel { let _ = r.join(); }
        let _ = slint::invoke_from_event_loop(|| { let _ = slint::quit_event_loop(); }); return;
    }
    std::thread::sleep(Duration::from_secs(8)); let mut seen = Seen::default();
    for (i, p) in pcpiper_ui::shell::ALL.iter().enumerate().filter(|p| pcpiper_ui::shell::there(p.0)) { if std::env::var_os("PCPIPER_WATCH").is_some() { eprintln!("WATCH opens {}", p.0); } big::go(big::To::Page(i)); std::thread::sleep(Duration::from_millis(if i == pcpiper_ui::shell::DISK { 8000 } else { 2000 })); picture(&big, dir.join(format!("{}.png", p.0))); if let Some(s) = now() { seen.add(&s); } }
    #[cfg(debug_assertions)] if std::env::var_os("PCPIPER_WATCH").is_some() {
        let step = |name: &str, f: fn(&mut pcpiper_ui::shell::Shell)| { eprintln!("WATCH opens {name}"); big::go(big::To::Do(f)); std::thread::sleep(Duration::from_millis(1500)); };
        let _ = big.upgrade_in_event_loop(|w| w.window().set_size(slint::PhysicalSize::new(1920, 1080)));
        for (n, f) in [("large-traffic", (|s| s.turn(0)) as fn(&mut pcpiper_ui::shell::Shell)), ("large-system", |s| s.turn(4)), ("large-apps", |s| s.turn(2)), ("app", |s| { let a = s.cx.shot.as_ref().and_then(|s| s.procs.iter().max_by(|a, b| a.cpu.total_cmp(&b.cpu)).map(|p| p.app.clone())); s.cx.open = a; }), ("light", |s| { s.turn(4); let mut l = s.look().clone(); l.is_dark = false; s.set_look(l); }), ("honeycomb", |s| { let mut l = s.look().clone(); l.set_ground("honeycomb".into()); s.set_look(l); }), ("own-picture", |s| { let b = std::env::var("PCPIPER_PICTURE").ok().and_then(|p| std::fs::read(p).ok()).and_then(|b| pcpiper_ui::texture::shrink(&b).ok()).unwrap_or_default(); pcpiper_ui::texture::from(move |_| Some(b.clone())); let mut l = s.look().clone(); l.set_ground("own 1 half".into()); s.set_look(l); }), ("own-map", |s| s.turn(1))] { step(n, f); }
    }
    // For the website and the README, with made up numbers only.
    #[cfg(debug_assertions)] if std::env::var_os("PCPIPER_DEMO").is_some() { for (n, f) in [("looks", (|s| s.show("looks")) as fn(&mut pcpiper_ui::shell::Shell)), ("report", |s| s.show("report")), ("lines", |s| s.show("lines")), ("app", |s| s.show("app")), ("map-hidden", |s| s.show("hidden"))] { if matches!(n, "looks" | "report") { big::go(big::To::Do(|s| s.show("traffic"))); std::thread::sleep(Duration::from_millis(1500)); } big::go(big::To::Do(f)); std::thread::sleep(Duration::from_millis(2500)); picture(&big, dir.join(format!("{n}.png"))); } }
    if stay > 0 { big::go(big::To::Page(pcpiper_ui::shell::DISK)); mark("on the disk page until the drive is read"); let t = std::time::Instant::now(); while t.elapsed().as_secs() < stay * 5 && space::answer(space::Disk::State).is_ok_and(|v| !v["fresh"].is_null()) { std::thread::sleep(Duration::from_millis(500)); } mark("the drive is read"); std::thread::sleep(Duration::from_secs(8)); mark("the small window too"); }
    { let s = small.clone(); let _ = s.upgrade_in_event_loop(|w| little::open(&w)); } std::thread::sleep(Duration::from_secs(3)); picture(&small, dir.join("small.png"));
    let report = now().map(|s| { seen.add(&s); report(&s, first.as_deref(), &seen) }).unwrap_or_default(); let _ = std::fs::write(dir.join("report.json"), serde_json::to_string_pretty(&report).unwrap_or_default()); println!("{report:#}");
    let _ = slint::invoke_from_event_loop(|| { let _ = slint::quit_event_loop(); });
}
fn picture<T: ComponentHandle + 'static>(w: &slint::Weak<T>, to: PathBuf) {
    if std::env::var_os("PCPIPER_WATCH").is_some() { return; } // it would hold up the window itself
    let (tell, done) = mpsc::channel(); let _ = w.upgrade_in_event_loop(move |w| { let r = w.window().take_snapshot().map_err(|e| e.to_string()).and_then(|b| write(&to, b.width(), b.height(), b.as_bytes())); if let Err(e) = r { eprintln!("{}: {e}", to.display()); } let _ = tell.send(()); });
    let _ = done.recv_timeout(Duration::from_secs(10));
}
fn write(to: &Path, w: u32, h: u32, b: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(to).map_err(|e| e.to_string())?; let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().and_then(|mut o| o.write_image_data(b)).map_err(|e| e.to_string())
}
/// `film`: from here on everything that is seen goes into film.mkv, as often as it can be drawn, until the states are over.
#[cfg(debug_assertions)] fn film(big: slint::Weak<BigWindow>, to: PathBuf) -> std::thread::JoinHandle<()> {
    ROLLS.store(true, std::sync::atomic::Ordering::Relaxed); std::thread::spawn(move || {
        use std::io::Write; let mut out: Option<(std::process::Child, slint::PhysicalSize)> = None; let began = std::time::Instant::now(); let mut n = 0;
        while ROLLS.load(std::sync::atomic::Ordering::Relaxed) {
            let (tell, got) = mpsc::channel(); let _ = big.upgrade_in_event_loop(move |w| { let _ = tell.send(w.window().take_snapshot().ok()); }); let Ok(Some(b)) = got.recv_timeout(Duration::from_secs(10)) else { break };
            let size = slint::PhysicalSize::new(b.width(), b.height());
            if out.is_none() { out = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", size.width, size.height), "-use_wallclock_as_timestamps", "1", "-i", "-", "-fps_mode", "passthrough", "-c:v", "libx264rgb", "-preset", "ultrafast", "-qp", "0"]).arg(to.join("film.mkv")).stdin(std::process::Stdio::piped()).spawn().ok().map(|c| (c, size)); }
            let Some((c, first)) = &mut out else { break }; if *first == size { let _ = c.stdin.as_mut().unwrap().write_all(b.as_bytes()); n += 1; } std::thread::sleep(Duration::from_millis(4));
        }
        eprintln!("film: {n} pictures in {:?}", began.elapsed()); if let Some((mut c, _)) = out { drop(c.stdin.take()); let _ = c.wait(); }
    })
}
#[cfg(debug_assertions)] static ROLLS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// A computer may rest at the very moment of the report, so the most of all moments counts. What a drive holds is given back when its page is left.
#[derive(Default)]
struct Seen { cpu: f64, work: usize, host: [f64; 2], apps: [f64; 2], disk: Value }
impl Seen {
    fn add(&mut self, s: &Snapshot) {
        let sum = |f: fn(&Proc) -> f64| s.procs.iter().map(f).sum::<f64>(); self.cpu = self.cpu.max(s.host.cpu); self.work = self.work.max(s.procs.iter().filter(|p| p.cpu > 0.0).count());
        for (a, b) in [(&mut self.host, [s.host.rx, s.host.tx]), (&mut self.apps, [sum(|p| p.rx), sum(|p| p.tx)])] { for i in 0..2 { a[i] = a[i].max(b[i]); } }
        if let Ok(v) = space::answer(space::Disk::State) { if !v["shown"].is_null() || !v["fresh"].is_null() { self.disk = v; } }
    }
}
fn report(s: &Snapshot, drive: Option<&str>, seen: &Seen) -> Value {
    let h = &s.host;
    json!({ "system": pcpiper_ui::OS, "computer": whoisthere_core::win::perf::computer(), "traffic": format!("{:?}", s.traffic), "country": backend::home_country(), "zone": desk::zone(),
        "cpu": seen.cpu, "threads": h.cores.len(), "ram": [h.ram_used, h.ram_total], "graphics": h.gpu, "cards": h.cards, "heat": h.heat, "disks": h.disks, "volumes": s.volumes, "battery": h.battery,
        "processes": s.procs.len(), "with cpu": seen.work, "with memory": s.procs.iter().filter(|p| p.ram > 0).count(), "with path": s.procs.iter().filter(|p| !p.path.is_empty()).count(),
        "apps rx tx": seen.apps, "host rx tx": seen.host, "connections": s.conns.len(), "connections with app": s.conns.iter().filter(|c| c.pid != 0).count(), "scanned": drive, "scan": seen.disk })
}
