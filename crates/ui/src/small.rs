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
pub struct Choice { pub theme: String, pub pair: String, pub fx: String, pub kind: Kind, pub span: f64, pub tall: f32, pub shown: Vec<String>, /** "frost", "clear" or "solid". */ pub back: String, /** How much of its own colour covers what lies behind it. */ pub much: f32, /** Another colour than the theme has. */ pub colour: Option<u32> }
impl Default for Choice { fn default() -> Self { Choice { theme: "ash".into(), pair: "liquid".into(), fx: String::new(), kind: Kind::Bars, span: 60.0, tall: 30.0, shown: FIRST.map(String::from).to_vec(), back: "frost".into(), much: MUCH, colour: None } } }
pub const MUCH: f32 = 0.55;
pub const BACKS: [(&str, &str); 3] = [("frost", "Frosted"), ("clear", "Clear"), ("solid", "Solid")];
/// Less than this and nobody could read it.
pub const LEAST: f32 = 0.1;

/// Only Windows lets a window of this kind be seen through.
pub const GLASS: bool = cfg!(windows);
/// Points of light and shadow without an order, side by side like tiles.
fn grain() -> slint::Image {
    let mut b = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(96, 96); let mut n = 0x9e37_79b9u32;
    for p in b.make_mut_slice() { n ^= n << 13; n ^= n >> 17; n ^= n << 5; let v = if n & 1 == 0 { 255 } else { 0 }; *p = slint::Rgba8Pixel::new(v, v, v, (n >> 8 & 7) as u8); } slint::Image::from_rgba8(b)
}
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
    // Behind it Windows makes everything soft. Here come the colour, a fine grain and a thin rim, as on real frosted glass.
    let tones = crate::scene::Tones::of(&c.theme, &c.pair, &c.fx); let own = c.colour.map_or(look::colours(&c.theme, "", "").0[1], |v| crate::texture::fitted(&tones, &format!("{} #{v:06x}", crate::texture::PLAIN)));
    let much = if GLASS && c.back != "solid" { c.much.clamp(LEAST, 1.0) } else { 1.0 }; w.set_back(slint::Color::from_argb_encoded(((much * 255.0) as u32) << 24 | own & 0xff_ffff)); w.set_rim(slint::Color::from_argb_encoded(crate::scene::thin(tones.ink, 0.16)));
    let rough = GLASS && c.back == "frost"; if w.get_frosted() != rough || rough && w.get_grain().size().width == 0 { w.set_frosted(rough); if rough { w.set_grain(grain()); } }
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
