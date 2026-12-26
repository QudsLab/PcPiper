//! The small window.
use crate::*;
use pcpiper_ui::{chart::Kind, small::{self, Choice, Numbers}};
use slint::{LogicalSize, PhysicalPosition};

/// What was chosen in the large window counts here too: the same names in the same place.
fn choice() -> Choice {
    let (look, graph, mini, d) = (setting("look"), setting("minigraph"), setting("mini"), Choice::default());
    Choice {
        theme: theme(&look),
        pair: text(&graph, "pair").or(text(&look, "pair")).unwrap_or(d.pair),
        fx: text(&look, "line").unwrap_or_default(),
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
fn numbers(s: &Snapshot) -> Numbers {
    let (h, card) = (&s.host, s.host.cards.first());
    let hottest = h.heat.iter().filter(|h| h.name != "Mainboard").map(|h| h.heat).fold(0.0, f64::max);
    let mut apps = std::collections::HashMap::<&str, (f64, &str)>::new();
    for p in &s.procs { let a = apps.entry(&p.app).or_insert((0.0, &p.title)); a.0 += p.rx + p.tx; }
    let busiest = apps.into_values().max_by(|a, b| a.0.total_cmp(&b.0)).filter(|a| a.0 > 1.0).map(|a| a.1.to_string()).unwrap_or_else(|| if s.traffic == Traffic::On { "Quiet now".into() } else {
        format!("{} apps connected", s.conns.iter().filter(|c| !c.remote.is_empty()).map(|c| &c.app).collect::<std::collections::HashSet<_>>().len())
    });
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
    w.on_shut(move || { SEEN.small.store(false, Relaxed); if let Some(w) = me.upgrade() { let _ = w.hide(); } });
    let say = tell.clone();
    w.on_open(move || { if let Some(b) = big.upgrade() { big::open(&b); let _ = say.send(()); } });
    w.on_menu(move |what, to| { change(&what, &to); let _ = tell.send(()); });
}

pub struct Work { w: slint::Weak<SmallWindow>, placed: bool, dark: Option<bool> }
impl Work {
    pub fn new(w: slint::Weak<SmallWindow>) -> Work { Work { w, placed: false, dark: None } }
    pub fn show(&mut self, s: &Snapshot, points: &[Point], to: f64) -> bool {
        let (c, n) = (choice(), numbers(s));
        let dark = pcpiper_ui::look::is_dark(&c.theme);
        let turned = self.dark.replace(dark) != Some(dark);
        let first = !std::mem::replace(&mut self.placed, true);
        let traffic: Vec<_> = points.iter().map(|p| (p.ts, p.rx, p.tx)).collect();
        self.w.upgrade_in_event_loop(move |w| {
            small::show(&w, &n, &traffic, to, &c);
            if turned { menu_theme(dark); }
            if first { use winit::platform::windows::WindowExtWindows; round(w.window()); badge(w.window()); w.window().with_winit_window(|w| { w.set_skip_taskbar(true); w.set_resizable(false); }); }
            fit(&w, first);
        }).is_ok()
    }
}
