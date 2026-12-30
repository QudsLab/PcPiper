// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The small window.
use crate::*;
use std::collections::HashMap;
use pcpiper_ui::{chart::Kind, small::{self, Choice}};
use slint::{LogicalSize, PhysicalPosition};

/// What was chosen in the large window counts here too: the same names in the same place.
fn choice() -> Choice {
    let (look, graph, mini, d) = (setting("look"), setting("minigraph"), setting("mini"), Choice::default());
    Choice {
        theme: theme(&look),
        pair: text(&graph, "pair").or(text(&look["own"], "net")).or(text(&look, "pair")).unwrap_or(d.pair),
        under: text(&graph, "under").unwrap_or_default(),
        fx: ["line", "thick"].map(|k| text(&graph, k).or(text(&look, k)).unwrap_or_default()).join(" "),
        kind: Kind::of(graph["kind"].as_str().unwrap_or("bars")),
        span: graph["span"].as_f64().filter(|v| (10.0..=600.0).contains(v)).unwrap_or(d.span),
        tall: graph["tall"].as_f64().filter(|v| (10.0..=200.0).contains(v)).map_or(d.tall, |v| v as f32),
        shown: mini.as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or(d.shown),
        wide: graph["wide"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default(),
        back: text(&graph, "back").unwrap_or(d.back), much: graph["much"].as_f64().map_or(d.much, |v| v as f32 / 100.0), colour: graph["colour"].as_str().and_then(pcpiper_ui::look::hex),
    }
}
fn change(what: &str, to: &str) {
    if what == "theme" { return keep_theme(to); }
    let mut g = setting("minigraph");
    if !g.is_object() { g = json!({ "kind": "bars", "pair": "", "span": 60, "tall": 30 }); }
    g[what] = to.parse::<u32>().map_or(json!(to), |n| json!(n));
    keep("minigraph", &g);
}
/// The app that moved the most in the last seconds, and how much. One look alone would jump about, or find everything quiet.
#[derive(Default)]
struct Busy { was: std::collections::VecDeque<HashMap<String, (f64, String)>>, pub app: String }
impl Busy {
    fn look(&mut self, s: &Snapshot) -> (String, String) {
        const SECS: usize = 8; let counted = s.traffic == Traffic::On; let mut now = HashMap::<String, (f64, String)>::new();
        for p in &s.procs { let a = now.entry(p.app.clone()).or_insert_with(|| (0.0, p.title.clone())); a.0 += if counted { p.rx + p.tx } else { p.cpu }; }
        now.retain(|_, a| a.0 > 0.0); self.was.push_back(now); if self.was.len() > SECS { self.was.pop_front(); }
        let mut all = HashMap::<&str, (f64, &str)>::new(); for (k, a) in self.was.iter().flatten() { let o = all.entry(k).or_insert((0.0, &a.1)); o.0 += a.0 / self.was.len() as f64; }
        let Some((k, (v, name))) = all.into_iter().max_by(|a, b| a.1.0.total_cmp(&b.1.0)).filter(|a| a.1.0 > if counted { 1.0 } else { 0.05 }) else { self.app.clear(); return ("Nothing is busy".into(), String::new()) };
        let out = (name.to_string(), if counted { pcpiper_ui::text::rate(v) } else { pcpiper_ui::text::percent(v) }); self.app = k.to_string(); out
    }
}
static BUSY: Mutex<Option<String>> = Mutex::new(None);

/// Where one side of it goes when its length changes: whatever is nearer to the edge of the screen stays, and nothing ends up outside.
fn stay(at: i32, was: i32, now: i32, from: i32, long: i32) -> i32 { let at = if at + was / 2 > from + long / 2 { at + was - now } else { at }; at.min(from + long - now).max(from) }
/// At the top left of the main screen at first.
fn fit(w: &SmallWindow, first: bool) {
    let (k, win) = (w.window().scale_factor(), w.window());
    let new = if w.get_folded() { LogicalSize::new(48.0, 48.0) } else { LogicalSize::new(250.0, w.get_needs().ceil()) }.to_physical(k);
    let old = win.size();
    if !first && old == new { return; }
    if first {
        if let Some(Some((p, s))) = win.with_winit_window(|w| w.primary_monitor().or(w.current_monitor()).map(|m| (m.position(), m.size()))) {
            win.set_position(PhysicalPosition::new(p.x + ((14.0 * k) as i32).min(s.width as i32 - new.width as i32), p.y + (14.0 * k) as i32));
        }
    } else if let (p, Some(Some((m, s)))) = (win.position(), win.with_winit_window(|w| w.current_monitor().map(|m| (m.position(), m.size())))) {
        let to = PhysicalPosition::new(stay(p.x, old.width as i32, new.width as i32, m.x, s.width as i32), stay(p.y, old.height as i32, new.height as i32, m.y, s.height as i32)); if to != p { win.set_position(to); }
    }
    win.set_size(new);
}
/// Only the logo is left of it, or everything is there again.
fn fold(w: &SmallWindow, on: bool) {
    if on { let n = (34.0 * w.window().scale_factor()).round() as u32; if w.get_logo().size().height != n { w.set_logo(pcpiper_ui::kit::mushroom(pcpiper_ui::kit::Step(0, false), n)); } } w.set_folded(on);
}
pub fn open(w: &SmallWindow) { let _ = w.show(); SEEN.small.store(true, Relaxed); }
/// It came by itself, so it goes by itself.
static CAME: AtomicBool = AtomicBool::new(false);
/// While the large window is closed or lies in the taskbar, this one keeps the speeds in sight.
#[derive(Default)]
pub struct Stand { away: Option<bool> }
impl Stand {
    pub fn look(&mut self, big: &slint::Weak<BigWindow>, small: &slint::Weak<SmallWindow>) {
        static LOW: AtomicBool = AtomicBool::new(false); let _ = big.upgrade_in_event_loop(|w| LOW.store(w.window().is_minimized(), Relaxed)); let away = !SEEN.big.load(Relaxed) || LOW.load(Relaxed); let was = self.away.replace(away); if was == Some(away) { return; }
        // Started beside the clock, together with the computer: then only for those who asked for it.
        let wanted = || { let v = setting("overlay"); if was.is_none() { v == true } else { v != false } };
        if away { if !SEEN.small.load(Relaxed) && wanted() { CAME.store(true, Relaxed); let _ = small.upgrade_in_event_loop(|w| open(&w)); } }
        else if CAME.swap(false, Relaxed) { let _ = small.upgrade_in_event_loop(|w| { SEEN.small.store(false, Relaxed); let _ = w.hide(); }); }
    }
}
pub fn prepare(w: &SmallWindow, big: slint::Weak<BigWindow>, tell: mpsc::Sender<()>) {
    let me = w.as_weak();
    w.on_drag(move || { if let Some(w) = me.upgrade() { w.window().with_winit_window(|w| w.drag_window()); } });
    let me = w.as_weak(); w.on_fold(move |on| { if let Some(w) = me.upgrade() { fold(&w, on); fit(&w, false); } std::thread::spawn(move || keep("folded", &json!(on))); });
    let me = w.as_weak();
    w.on_shut(move || { if CAME.swap(false, Relaxed) { big::overlay(false); std::thread::spawn(|| keep("overlay", &json!(false))); } SEEN.small.store(false, Relaxed); if let Some(w) = me.upgrade() { let _ = w.hide(); } tray::left(); });
    let say = tell.clone(); w.on_record(move || { tools::recorder::go(); let _ = say.send(()); });
    w.on_app(|| if let Some(a) = BUSY.lock().unwrap().clone().filter(|a| !a.is_empty()) { big::go(big::To::App(a)); });
    let say = tell.clone();
    w.on_open(move || { if let Some(b) = big.upgrade() { big::open(&b); let _ = say.send(()); } });
    w.on_menu(move |what, to| { change(&what, &to); let _ = tell.send(()); });
}

pub struct Work { w: slint::Weak<SmallWindow>, placed: bool, dark: Option<bool>, busy: Busy }
impl Work {
    pub fn new(w: slint::Weak<SmallWindow>) -> Work { Work { w, placed: false, dark: None, busy: Busy::default() } }
    pub fn show(&mut self, s: &Snapshot, points: &[Point], to: f64) -> bool {
        let (c, n) = (choice(), small::Numbers { rec: tools::recorder::secs(), ..small::numbers(s, self.busy.look(s), desk::front()) }); *BUSY.lock().unwrap() = Some(self.busy.app.clone());
        let dark = pcpiper_ui::look::is_dark(&c.theme);
        let turned = self.dark.replace(dark) != Some(dark);
        let first = !std::mem::replace(&mut self.placed, true); let folded = first && setting("folded") == true;
        let traffic: Vec<_> = points.iter().map(|p| (p.ts, p.rx, p.tx)).collect();
        self.w.upgrade_in_event_loop(move |w| {
            small::show(&w, &n, &traffic, to, &c);
            if turned { menu_theme(dark); }
            if first { desk::little(w.window()); fold(&w, folded); } #[cfg(windows)] lens::over(&w, small::frost(&c).map(|(own, much, dark)| lens::Glass { own, much, dark, scale: w.window().scale_factor() }));
            fit(&w, first);
        }).is_ok()
    }
}

#[test]
fn stays_at_the_near_edge() {
    assert_eq!(stay(14, 250, 48, 0, 1920), 14); assert_eq!(stay(1656, 250, 48, 0, 1920), 1858); assert_eq!(stay(1858, 48, 250, 0, 1920), 1656);
    // The logo was put in the middle or partly outside: what comes back is all on the screen.
    assert_eq!(stay(-20, 48, 250, 0, 1920), 0); assert_eq!(stay(1900, 48, 250, 0, 1920), 1670); assert_eq!(stay(-1900, 250, 48, -1920, 1920), -1900);
}
