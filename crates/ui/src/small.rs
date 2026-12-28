// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What the small window shows. The names are those of `app/ui/mini.js`, so what was chosen there stays chosen.
use crate::{chart::{self, Kind}, look, text::*, Reading, SmallWindow};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

pub const ALL: [&str; 11] = ["speed", "line", "cpu", "ram", "gpu", "vram", "heat", "disks", "power", "io", "app"];
pub const FIRST: [&str; 8] = ["speed", "line", "cpu", "ram", "gpu", "vram", "heat", "disks"];

/// Now. What a computer or phone does not tell is `None`.
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    pub rx: f64, pub tx: f64, pub cpu: f64, pub ram: (f64, f64), pub gpu: Option<f64>, pub vram: Option<(f64, f64)>,
    pub heat: Option<f64>, pub disk_heat: Option<f64>, pub watts: Option<f64>, pub io: f64, /** Its name, and how much. */ pub busiest: (String, String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Choice { pub theme: String, pub pair: String, pub fx: String, pub kind: Kind, pub span: f64, pub tall: f32, pub shown: Vec<String> }
impl Default for Choice { fn default() -> Self { Choice { theme: "ash".into(), pair: "liquid".into(), fx: String::new(), kind: Kind::Bars, span: 60.0, tall: 30.0, shown: FIRST.map(String::from).to_vec() } } }

pub fn readings(n: &Numbers, shown: &[String]) -> Vec<Reading> {
    let share = |(a, b): (f64, f64)| if b > 0.0 { a / b } else { 0.0 };
    let one = |name: &str, r: Option<(String, f64, bool)>| { let (value, share, hot) = r.unwrap_or(("Not told".into(), 0.0, false)); Reading { name: name.into(), value: value.into(), share: share as f32, hot } };
    ALL.iter().filter(|id| shown.iter().any(|s| s == *id)).filter_map(|id| Some(match *id {
        "cpu" => one("CPU", Some((percent(n.cpu), n.cpu / 100.0, false))),
        "ram" => one("RAM", Some((bytes(n.ram.0), share(n.ram), false))),
        "gpu" => one("GPU", n.gpu.map(|v| (percent(v), v / 100.0, false))),
        "vram" => one("VRAM", n.vram.map(|v| (bytes(v.0), share(v), false))),
        "heat" => one("GPU heat", n.heat.map(|v| (degrees(v), v / 100.0, v >= 85.0))),
        "disks" => one("Disk heat", n.disk_heat.map(|v| (degrees(v), v / 100.0, v >= 70.0))),
        "power" => one("GPU power", n.watts.map(|v| (format!("{v:.0} W"), v / 400.0, false))),
        "io" => one("Disk", Some((rate(n.io), n.io / 5e8, false))),
        _ => return None,
    })).collect()
}
/// Shows it all. Only what changed is drawn anew by the toolkit.
pub fn show(w: &SmallWindow, n: &Numbers, traffic: &[(f64, f64, f64)], to: f64, c: &Choice) {
    let colours = look::dress(w, &c.theme, &c.pair, &c.fx);
    let has = |id: &str| c.shown.iter().any(|s| s == id);
    w.set_speeds(has("speed")); w.set_down(rate(n.rx).into()); w.set_up(rate(n.tx).into());
    w.set_chart(has("line")); w.set_tall(c.tall);
    if has("line") { w.set_picture(chart::wave(&chart::parts(traffic.iter().copied(), to, c.span, 30), (227.0, c.tall), w.window().scale_factor(), c.kind, colours)); }
    let app = has("app"); w.set_busiest(if app { n.busiest.0.as_str().into() } else { Default::default() }); w.set_busiest_much(if app { n.busiest.1.as_str().into() } else { Default::default() });
    let new = readings(n, &c.shown);
    let old = w.get_readings();
    if old.row_count() == new.len() { for (i, r) in new.into_iter().enumerate() { if old.row_data(i).as_ref() != Some(&r) { old.set_row_data(i, r); } } } else { w.set_readings(ModelRc::new(VecModel::from(new))); }
}

#[test]
fn shows_what_was_chosen() {
    let n = Numbers { cpu: 6.0, ram: (8.0, 16.0), heat: Some(90.0), ..Default::default() };
    let r = readings(&n, &["heat", "ram", "gpu", "new thing"].map(String::from));
    assert_eq!(r.iter().map(|r| (r.name.as_str(), r.value.as_str(), r.hot)).collect::<Vec<_>>(), [("RAM", "8 B", false), ("GPU", "Not told", false), ("GPU heat", "90°", true)]);
    assert_eq!(r[0].share, 0.5);
}
