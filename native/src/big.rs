// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The large window: what it asks for and what its buttons do. How it looks and counts is in `pcpiper_ui`.
use crate::*;
use pcpiper_ui::{kit::{art_bytes, decode}, look, shell::{kept, Look, Shell, Win}, traffic::{Event, Talk, Traffic, RANGES}};
use slint::Image;
use std::{cell::{Cell, RefCell}, collections::HashSet, time::{Instant, SystemTime, UNIX_EPOCH}};

thread_local! {
    static PAGE: RefCell<Option<Traffic>> = const { RefCell::new(None) };
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
    /// When the shell has to be drawn again.
    static DUE: Cell<Option<Instant>> = const { Cell::new(None) };
    static DRESSED: RefCell<Option<Look>> = const { RefCell::new(None) };
}
fn shell<T>(f: impl FnOnce(&mut Shell) -> T) -> Option<T> { SHELL.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f))) }
/// Something changed: draw it now.
pub fn wake(w: &slint::Weak<BigWindow>) { DUE.set(None); tick(w.clone(), Duration::ZERO); }
/// Does something with the page. Only the thread of the windows may.
fn with<T>(w: &BigWindow, f: impl FnOnce(&mut Traffic, &BigWindow) -> T) -> Option<T> { PAGE.with(|p| p.try_borrow_mut().ok().and_then(|mut p| p.as_mut().map(|p| f(p, w)))) }
fn clock() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }
pub fn point(p: &whoisthere_core::model::Point) -> Point { Point { ts: p.ts, rx: p.rx, tx: p.tx, idle: p.idle } }


/// On a small screen the window would begin and end outside of it, with its buttons. Room is left for the bars of the system.
fn fitting(size: [f64; 2], screen: [f64; 2]) -> Option<[f64; 2]> { let to = [size[0].min(screen[0] - 24.0).max(940.0), size[1].min(screen[1] - 110.0).max(600.0)]; (to != size).then_some(to) }
#[test]
fn a_small_screen_gets_a_small_window() { let w = [1280.0, 800.0]; assert_eq!(fitting(w, [1920.0, 1080.0]), None); assert_eq!(fitting(w, [1366.0, 768.0]), Some([1280.0, 658.0])); assert_eq!(fitting(w, [1024.0, 768.0]), Some([1000.0, 658.0])); assert_eq!(fitting(w, [800.0, 600.0]), Some([940.0, 600.0])); }
fn fit(w: &BigWindow) {
    w.window().with_winit_window(|w| {
        let Some(m) = w.current_monitor().or_else(|| w.primary_monitor()) else { return }; let k = w.scale_factor(); let (s, i, at) = (m.size(), w.inner_size(), m.position()); if s.width == 0 || w.is_maximized() { return; }
        let Some(to) = fitting([i.width as f64 / k, i.height as f64 / k], [s.width as f64 / k, s.height as f64 / k]) else { return };
        let _ = w.request_inner_size(winit::dpi::LogicalSize::new(to[0], to[1])); w.set_outer_position(winit::dpi::PhysicalPosition::new(at.x as f64 + ((s.width as f64 - to[0] * k) / 2.0).max(0.0), at.y as f64 + ((s.height as f64 - to[1] * k) / 2.0).max(0.0)));
    });
}
pub fn open(w: &BigWindow) {
    let _ = w.show();
    // Only when it opens for the first time: later its size is what the person made of it.
    static FITS: AtomicBool = AtomicBool::new(false);
    // Asked more than once, because some systems make the window, or give it its size, only a moment later.
    if !FITS.swap(true, Relaxed) { fit(w); for ms in [100, 400, 1200] { let w = w.as_weak(); slint::Timer::single_shot(Duration::from_millis(ms), move || if let Some(w) = w.upgrade() { fit(&w); }); } }
    SEEN.big.store(true, Relaxed);
    let win = w.window();
    win.set_minimized(false);
    round(win); badge(win);
    win.with_winit_window(|w| w.focus_window());
    tick(w.as_weak(), Duration::from_millis(1));
}
/// Pictures with example numbers do not tell where they were made.
fn zone() -> i64 { if example() { 0 } else { desk::zone() } }
/// The switch of the overlay was turned somewhere else.
pub fn overlay(on: bool) { shell(|s| s.overlay = on); }
/// Another window or a link leads to a place in this one.
pub enum To { Account, App(String), Page(usize), Here, /** For tests. */ #[cfg(debug_assertions)] Do(fn(&mut Shell)), #[cfg(debug_assertions)] Show(String) }
pub static WINDOW: std::sync::OnceLock<slint::Weak<BigWindow>> = std::sync::OnceLock::new();
pub fn go(to: To) { if let Some(w) = WINDOW.get() { let _ = w.upgrade_in_event_loop(move |w| { open(&w); shell(|s| match to { To::Account => s.profile(), To::App(a) => s.cx.open = Some(a), To::Page(p) => s.turn(p), To::Here => {}, #[cfg(debug_assertions)] To::Do(f) => f(s), #[cfg(debug_assertions)] To::Show(n) => s.show(&n) }); wake(&w.as_weak()); }); } }
/// Colours and kinds of graphs, for the whole window.
fn dress(w: &BigWindow, l: &Look) {
    // All of the Traffic page is about the network.
    let c = look::dress(w, l.theme(), l.pair_of(look::NET), &l.worn_fx()); let hair = look::colours(l.theme(), &l.pair, "").0[4];
    with(w, |p, w| { (p.colours, p.hair, p.kind, p.small) = (c, hair, l.graph, l.small); p.restyle(w); });
}
/// What the shell wants from the window.
fn wishes(w: &BigWindow) {
    let win = w.window();
    for wish in shell(|s| s.wins()).unwrap_or_default() { match wish {
        Win::Drag => { win.with_winit_window(|w| w.drag_window()); }
        Win::Small => w.invoke_small(), Win::ShowSmall => if !SEEN.small.load(Relaxed) { w.invoke_small(); },
        Win::Minimize => win.set_minimized(true),
        Win::Maximize => win.set_maximized(!win.is_maximized()),
        Win::Close => { let _ = w.hide(); closed(w); }
        // From a window that already fills the screen Windows would not go further, so it is made smaller first, and large again afterwards.
        Win::Look => {}
    } }
}
/// Nobody looks any more, and the small window may stay for days: what is not needed is given back.
fn closed(w: &BigWindow) {
    SEEN.big.store(false, Relaxed);
    shell(|s| s.closed());
    for (tag, job) in shell(|s| s.jobs()).unwrap_or_default() { does::it(w.as_weak(), tag, job); }
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(2)); crate::tidy(true); }); tray::left();
}
/// Draws, and comes back when the picture has moved far enough to be seen.
fn tick(w: slint::Weak<BigWindow>, after: Duration) {
    thread_local! { static TIMER: slint::Timer = slint::Timer::default(); }
    #[cfg(debug_assertions)] LASTS.set(Some(Instant::now() + after));
    TIMER.with(|t| t.start(slint::TimerMode::SingleShot, after, move || {
        let Some(b) = w.upgrade() else { return };
        if !SEEN.big.load(Relaxed) { return; }
        #[cfg(debug_assertions)] let watch = Watch::new(b.get_page());
        let win = b.window();
        if win.with_winit_window(|w| w.is_minimized().unwrap_or(false)).unwrap_or(false) { return tick(w.clone(), Duration::from_millis(300)); }
        b.set_large(win.is_maximized()); let front = win.with_winit_window(|w| w.has_focus()).unwrap_or(true); shell(|s| s.front(front));
        thread_local! { static SIZE: Cell<(u32, u32, f32)> = const { Cell::new((0, 0, 0.0)) }; static GRAPH: Cell<(f32, f32, f32)> = const { Cell::new((0.0, 0.0, 0.0)) }; }
        let size = (win.size().width, win.size().height, win.scale_factor());
        if SIZE.replace(size) != size { DUE.set(None); }
        let mut next = Duration::from_millis(300);
        if DUE.get().is_none_or(|d| d <= Instant::now()) {
            let woken = DUE.get().is_none(); let wait = shell(|s| s.frame(&b, clock(), woken)).unwrap_or(Duration::from_millis(100));
            // The traffic has pictures of its own, so they change together with the rest.
            if let Some(l) = shell(|s| s.shown().clone()) { if DRESSED.with(|d| d.borrow().as_ref() != Some(&l)) { dress(&b, &l); DRESSED.set(Some(l)); } }
            DUE.set(Some(Instant::now() + wait));
            for (tag, job) in shell(|s| s.jobs()).unwrap_or_default() { does::it(b.as_weak(), tag, job); }
            wishes(&b);
            let traffic = b.get_page() == 0;
            if SEEN.traffic.swap(traffic, Relaxed) != traffic && traffic { b.invoke_again(); }
        }
        if let Some(d) = DUE.get() { next = next.min(d.saturating_duration_since(Instant::now())); }
        if b.get_page() == 0 {
            let size = (b.get_graph_width(), b.get_graph_height(), win.scale_factor());
            if GRAPH.replace(size) != size { with(&b, |p, w| p.window_changed(w)); }
            let rest = shell(|s| s.rest()).unwrap_or(0.0); // Under a picture that comes nobody sees it. When its own picture is taken it stands as it will be.
            let (rides, bare) = shell(|s| (s.riding(), s.bares())).unwrap_or_default(); if !rides { next = next.min(with(&b, |p, w| { if bare { p.settle(); } p.paint(w, clock()) }).unwrap_or(Duration::from_millis(50)).max(Duration::from_secs_f64(rest))); }
        }
        if let Some(wait) = shell(|s| s.caught(&b, clock())).flatten() { DUE.set(Some(Instant::now() + wait)); next = wait; }
        #[cfg(debug_assertions)] watch.end();
        tick(w.clone(), next.max(Duration::from_millis(1)));
    }));
}
/// For tests, with PCPIPER_WATCH: says when the window was held up, by its own drawing or by putting it on the screen.
#[cfg(debug_assertions)]
struct Watch { began: Instant, page: i32, on: bool }
#[cfg(debug_assertions)]
impl Watch {
    fn new(page: i32) -> Watch {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); let on = *ON.get_or_init(|| std::env::var_os("PCPIPER_WATCH").is_some());
        let began = Instant::now(); if on { if let Some(l) = LASTS.get() { let late = began.saturating_duration_since(l); if late > Duration::from_millis(30) { eprintln!("WATCH page {page} screen {} ms", late.as_millis()); } } } Watch { began, page, on }
    }
    fn end(self) { if !self.on { return; } { thread_local! { static SINCE: Cell<Option<Instant>> = const { Cell::new(None) }; } let on = shell(|s| s.loads()).unwrap_or(false); match SINCE.get() { None if on => SINCE.set(Some(self.began)), Some(t) if !on => { eprintln!("WATCH page {} waited {} ms", self.page, t.elapsed().as_millis()); SINCE.set(None); } _ => {} } } let t = self.began.elapsed(); if t > Duration::from_millis(if shell(|s| s.moving()).unwrap_or(false) { 0 } else { 20 }) { eprintln!("WATCH page {} draw {} ms", self.page, t.as_millis()); } }
}
#[cfg(debug_assertions)]
thread_local! { static LASTS: Cell<Option<Instant>> = const { Cell::new(None) }; }
/// The answer to something the shell asked.
pub fn answer(w: &slint::Weak<BigWindow>, tag: pcpiper_ui::shell::Tag, a: pcpiper_ui::shell::Answer) { shell(|s| s.answer(tag, a)); wake(w); }

pub fn prepare(w: &BigWindow, small: slint::Weak<SmallWindow>, tell: mpsc::Sender<()>) {
    w.global::<pcpiper_ui::Look>().on_corner(|x, y, which, _| pcpiper_ui::texture::corner(x, y, which));
    let _ = WINDOW.set(w.as_weak());
    PAGE.with(|p| *p.borrow_mut() = Some(Traffic::new(w, zone())));
    SHELL.with(|s| { let mut new = Shell::new(w, zone()); new.start(); *s.borrow_mut() = Some(new); });
    let me = w.as_weak();
    w.window().on_close_requested(move || { if let Some(w) = me.upgrade() { closed(&w); } slint::CloseRequestResponse::HideWindow });
    let say = tell.clone();
    w.on_small(move || { if let Some(s) = small.upgrade() { if SEEN.small.load(Relaxed) { s.invoke_shut(); } else { little::open(&s); let _ = say.send(()); } } });
    let say = tell.clone();
    w.on_again(move || { let _ = say.send(()); });
    macro_rules! to { ($name:ident, |$s:ident $(, $a:ident)*| $f:expr) => { { let me = w.as_weak(); w.$name(move |$($a),*| { if shell(|$s| $f).unwrap_or(false) { wake(&me); } }); } } }
    to!(on_pointer, |s, what, x, y| s.point(what, x, y));
    to!(on_wheel, |s, x, y, by| s.wheel(x, y, by));
    { let me = w.as_weak(); w.on_other(move |col, key, x, y| { shell(|s| s.row_menu(col, &key, (x, y))); wake(&me); }); }
    to!(on_act, |s, key| { s.act(key); true });
    to!(on_edited, |s, i, text| { s.edited(i, &text); true });
    to!(on_done, |s, _i| { s.entered(); true });
    { let me = w.as_weak(); w.on_typed(move |k, ctrl, shift| { let ours = shell(|s| s.key(&k, ctrl, shift)).unwrap_or(false); if ours { wake(&me); } ours }); }
    let me = w.as_weak();
    w.on_allow(move || { shell(|s| s.cx.count()); wake(&me); });
    let me = w.as_weak(); w.on_addresses(move || { shell(|s| s.show("addresses")); wake(&me); });
    // An event in the graph leads to the log, to that event.
    let me = w.as_weak();
    w.on_tagged(move |i| { let Some(w) = me.upgrade() else { return }; if let Some(id) = with(&w, |p, w| p.tagged(w, i)).flatten() { shell(|s| s.show_event(id)); if let Some(n) = with(&w, |p, _| p.wish()) { *WISH.lock().unwrap() = n; } wake(&me); } });

    // What a click changes in the page, and then what has to be asked for anew.
    macro_rules! on { ($name:ident, |$p:ident, $w:ident $(, $a:ident)*| $f:expr) => { {
        let (me, tell) = (w.as_weak(), tell.clone());
        w.$name(move |$($a),*| { if let Some(w) = me.upgrade() {
            let (ask, wish) = with(&w, |$p, $w| { let ask: bool = $f; (ask, $p.wish()) }).unwrap_or((false, *WISH.lock().unwrap()));
            *WISH.lock().unwrap() = wish;
            if ask { let _ = tell.send(()); }
            tick(w.as_weak(), Duration::from_millis(4));
        } });
    } } }
    on!(on_choose_range, |p, w, i| { shell(|s| s.fade_time(w, clock())); DUE.set(None); p.choose_range(w, i as usize); true });
    on!(on_resume, |p, w| { p.resume(w); true });
    on!(on_narrow, |p, w, col, key| { p.narrow(w, col as usize, key.to_string()); false });
    on!(on_point, |p, w, what, x| p.point(w, what, x));
    on!(on_zoom, |p, w, x, by| { p.zoom(w, x, by as f64); true });
    on!(on_slide, |p, w, what, x| p.slide(w, what, x));
    on!(on_whole, |p, w| { p.whole(w); true });
}
pub struct Work { w: slint::Weak<BigWindow>, asked: Option<(Wish, Instant)>, waves: Option<(f64, Instant)>, events: Option<Instant>, had: HashSet<String>, began: Option<Instant> }
impl Work {
    pub fn new(w: slint::Weak<BigWindow>) -> Work { Work { w, asked: None, waves: None, events: None, had: HashSet::new(), began: None } }
    /// False: the windows are gone.
    pub fn show(&mut self, s: &Snapshot, live: &[Point], to: f64) -> bool {
        if self.began.is_none_or(|at| at.elapsed() >= Duration::from_secs(if pcpiper_ui::shell::BEGAN.load(Relaxed) > 0 { 3600 } else { 30 })) { self.began = Some(Instant::now()); began(); }
        let wish = *WISH.lock().unwrap();
        let counted = s.traffic == whoisthere_core::model::Traffic::On;
        let shot = s.clone();
        if !SEEN.traffic.load(Relaxed) { return self.w.upgrade_in_event_loop(move |w| { shell(|s| s.snapshot(shot)); wake(&w.as_weak()); }).is_ok(); }
        let now = wish.range == RANGES[0];
        // A long time changes slowly.
        let due = |last: &Option<(f64, Instant)>, secs: u64| last.is_none_or(|(r, at)| r != wish.range || at.elapsed() >= Duration::from_secs(secs));
        let fresh = now || self.asked.is_none_or(|(w, at)| w != wish || at.elapsed() >= Duration::from_secs(if wish.range <= 10800.0 { 10 } else if wish.range <= 2592000.0 { 30 } else { 300 }));
        let (rx, tx) = (s.host.rx, s.host.tx);
        let mut news = None;
        if fresh {
            self.asked = Some((wish, Instant::now()));
            let (points, step, to, part) = if now { (live.to_vec(), 0.5, to, false) } else { history(wish) };
            let end = if now { clock() - 1.9 } else { to };
            let (a, b) = wish.chosen.unwrap_or({ let wide = kept(wish.range as i64, end) as f64; (end - wide * (1.0 - wish.part.0), end - wide * (1.0 - wish.part.1)) });
            let talks = match ask(&Request::Talks { from: a.floor() as i64, to: b.ceil() as i64, app: None }) { Ok(Reply::Talks(l)) => l, _ => vec![] };
            let talks: Vec<Talk> = talks.into_iter().map(|t| Talk { app: t.app, title: t.title, path: t.path, remote: t.remote, country: t.country, port: t.port, udp: t.udp, rx: t.rx, tx: t.tx }).collect();
            news = Some((points, step, to, part, talks));
        }
        let waves = (counted && due(&self.waves, if now { 3 } else { 30 })).then(|| {
            self.waves = Some((wish.range, Instant::now()));
            match ask(&Request::Waves { secs: kept(wish.range as i64, clock()), lines: false, app: None }) { Ok(Reply::Waves(m)) => m.into_iter().map(|(k, v)| (k, v.into_iter().map(|p| p.map(f64::from)).collect())).collect(), _ => std::collections::HashMap::<String, Vec<[f64; 2]>>::new() }
        });
        let events = self.events.is_none_or(|at| at.elapsed() >= Duration::from_secs(5)).then(|| {
            self.events = Some(Instant::now());
            match ask(&Request::Events { limit: 200 }) { Ok(Reply::Events(l)) => l.into_iter().map(|e| Event { id: e.id, ts: e.ts as f64, title: e.title, bad: matches!(e.kind, EventKind::Blocked) }).collect(), _ => vec![] }
        });
        // Pictures are taken from the files once, before the names that need them are shown.
        let (mut icons, mut flags) = (vec![], vec![]);
        if let Some((.., talks)) = &news { for t in talks {
            if !t.path.is_empty() && self.had.insert(t.path.clone()) { if let Some(p) = icon::png(&t.path).and_then(|b| decode(&b)) { icons.push((t.path.clone(), p)); } }
            if t.country.len() == 2 && self.had.insert(t.country.clone()) { if let Some(p) = art_bytes(&format!("flag/{}.png", t.country.to_lowercase())).and_then(decode) { flags.push((t.country.clone(), p)); } }
        } }
        self.w.upgrade_in_event_loop(move |w| {
            shell(|s| s.snapshot(shot)); wake(&w.as_weak());
            w.set_down(pcpiper_ui::text::rate(rx).into()); w.set_up(pcpiper_ui::text::rate(tx).into());
            with(&w, |p, w| {
                p.icons.extend(icons.into_iter().map(|(k, b)| (k, Image::from_rgba8(b)))); p.flags.extend(flags.into_iter().map(|(k, b)| (k, Image::from_rgba8(b))));
                if let Some((points, step, to, part, talks)) = news { if !part && wish.range <= 600.0 { shell(|s| s.before(points.clone())); } p.history(w, wish, points, step, to, part); p.talks(w, talks, counted); if wish.range == WISH.lock().unwrap().range { shell(|s| s.fade_news()); } }
                if let Some(m) = waves { p.waves(w, m); }
                if let Some(l) = events { p.events(l); }
            });
        }).is_ok()
    }
}
/// Finds out when the first numbers were written down: roughly in the whole year, then closer.
fn began() {
    let first = |secs: i64| match ask(&Request::History { secs, app: None }) { Ok(Reply::History(h)) => h.points.first().map(|p| (p.ts as i64, h.to - p.ts as i64 + h.step)), _ => None };
    // In the first minutes nothing stands in the numbers of the year yet.
    let Some((at, secs)) = first(366 * 86400).or_else(|| first(86400)) else { return };
    pcpiper_ui::shell::BEGAN.store(first(secs).map_or(at, |f| f.0), Relaxed);
}
/// A long time in minutes. When only a short part of it is looked at, every sample of that part.
fn history(w: Wish) -> (Vec<Point>, f64, f64, bool) {
    let end = clock();
    let (a, b) = { let wide = kept(w.range as i64, end) as f64; (end - wide * (1.0 - w.part.0), end - wide * (1.0 - w.part.1)) };
    if b - a <= 7200.0 && w.range > 7200.0 && a > end - pcpiper_ui::shell::FINE_DAYS.load(Relaxed) as f64 * 86400.0 {
        if let Ok(Reply::History(h)) = ask(&Request::Fine { from: a, to: b }) { if h.points.len() > 5 { return (h.points.iter().map(point).collect(), h.step as f64, end, true); } }
    }
    match ask(&Request::History { secs: kept(w.range as i64, end), app: None }) { Ok(Reply::History(h)) => (h.points.iter().map(point).collect(), h.step as f64, h.to as f64, false), _ => (vec![], 60.0, end, false) }
}
