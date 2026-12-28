// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The small window.
use crate::*;
use std::collections::HashMap;
use pcpiper_ui::{chart::Kind, small::{self, Choice, Numbers}};
use slint::{LogicalSize, PhysicalPosition};

/// What was chosen in the large window counts here too: the same names in the same place.
fn choice() -> Choice {
    let (look, graph, mini, d) = (setting("look"), setting("minigraph"), setting("mini"), Choice::default());
    Choice {
        theme: theme(&look),
        pair: text(&graph, "pair").or(text(&look["own"], "net")).or(text(&look, "pair")).unwrap_or(d.pair),
        fx: ["line", "thick"].map(|k| text(&look, k).unwrap_or_default()).join(" "),
        kind: Kind::of(graph["kind"].as_str().unwrap_or("bars")),
        span: graph["span"].as_f64().filter(|v| (10.0..=600.0).contains(v)).unwrap_or(d.span),
        tall: graph["tall"].as_f64().filter(|v| (10.0..=200.0).contains(v)).map_or(d.tall, |v| v as f32),
        shown: mini.as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or(d.shown),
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
fn numbers(s: &Snapshot, busiest: (String, String)) -> Numbers {
    let (h, card) = (&s.host, s.host.cards.iter().find(|c| !c.npu));
    let hottest = h.heat.iter().filter(|h| h.name != "Mainboard").map(|h| h.heat).fold(0.0, f64::max);
    Numbers {
        rx: h.rx, tx: h.tx, cpu: h.cpu, ram: (h.ram_used as f64, h.ram_total as f64), gpu: h.gpu,
        vram: Some(card.map_or((h.gpu_ram as f64, 0.0), |c| (c.ram_used as f64, c.ram_total as f64))),
        heat: card.and_then(|c| c.heat), disk_heat: (hottest > 0.0).then_some(hottest), watts: card.and_then(|c| c.watts), io: h.read + h.write, busiest,
    }
}

/// Lower right, above the taskbar. The lower edge stays where it is when the height changes.
fn fit(w: &SmallWindow, first: bool) {
    let (k, win) = (w.window().scale_factor(), w.window());
    let new = LogicalSize::new(250.0, w.get_needs().ceil()).to_physical(k);
    let old = win.size();
    if !first && old == new { return; }
    if first {
        if let Some(Some((p, s))) = win.with_winit_window(|w| w.current_monitor().map(|m| (m.position(), m.size()))) {
            win.set_position(PhysicalPosition::new(p.x + s.width as i32 - new.width as i32 - (16.0 * k) as i32, p.y + s.height as i32 - new.height as i32 - (64.0 * k) as i32));
        }
    } else { let p = win.position(); win.set_position(PhysicalPosition::new(p.x, p.y + old.height as i32 - new.height as i32)); }
    win.set_size(new);
}
pub fn open(w: &SmallWindow) { let _ = w.show(); SEEN.small.store(true, Relaxed); }
pub fn prepare(w: &SmallWindow, big: slint::Weak<BigWindow>, tell: mpsc::Sender<()>) {
    let me = w.as_weak();
    w.on_drag(move || { if let Some(w) = me.upgrade() { w.window().with_winit_window(|w| w.drag_window()); } });
    let me = w.as_weak();
    w.on_shut(move || { SEEN.small.store(false, Relaxed); if let Some(w) = me.upgrade() { let _ = w.hide(); } tray::left(); });
    w.on_app(|| if let Some(a) = BUSY.lock().unwrap().clone().filter(|a| !a.is_empty()) { big::go(big::To::App(a)); });
    let say = tell.clone();
    w.on_open(move || { if let Some(b) = big.upgrade() { big::open(&b); let _ = say.send(()); } });
    w.on_menu(move |what, to| { change(&what, &to); let _ = tell.send(()); });
}

pub struct Work { w: slint::Weak<SmallWindow>, placed: bool, dark: Option<bool>, busy: Busy }
impl Work {
    pub fn new(w: slint::Weak<SmallWindow>) -> Work { Work { w, placed: false, dark: None, busy: Busy::default() } }
    pub fn show(&mut self, s: &Snapshot, points: &[Point], to: f64) -> bool {
        let (c, n) = (choice(), numbers(s, self.busy.look(s))); *BUSY.lock().unwrap() = Some(self.busy.app.clone());
        let dark = pcpiper_ui::look::is_dark(&c.theme);
        let turned = self.dark.replace(dark) != Some(dark);
        let first = !std::mem::replace(&mut self.placed, true);
        let traffic: Vec<_> = points.iter().map(|p| (p.ts, p.rx, p.tx)).collect();
        self.w.upgrade_in_event_loop(move |w| {
            small::show(&w, &n, &traffic, to, &c);
            if turned { menu_theme(dark); }
            if first { desk::little(w.window()); }
            fit(&w, first);
        }).is_ok()
    }
}
