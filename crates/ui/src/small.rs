// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What the small window shows. The names are those of `app/ui/mini.js`, so what was chosen there stays chosen.
use std::collections::HashMap;
use crate::{chart::{self, Kind}, look, text::*, Block, SmallWindow};
use crate::scene::{id, r, thin, Tones, Ui, AL, N, R, W};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

pub const ALL: [&str; 18] = ["speed", "line", "fps", "low", "ping", "cpu", "ram", "gpu", "vram", "clock", "heat", "power", "fan", "disks", "io", "time", "app", "rec"];
/// Only Windows tells how many pictures an app shows, and has a recorder to ask.
pub fn there(id: &str) -> bool { cfg!(windows) || !["fps", "low", "rec"].contains(&id) }
pub const FIRST: [&str; 8] = ["speed", "line", "cpu", "ram", "gpu", "vram", "heat", "disks"];

/// Now. What a computer or phone does not tell is `None`.
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    pub rx: f64, pub tx: f64, pub cpu: f64, pub ram: (f64, f64), pub gpu: Option<f64>, pub vram: Option<(f64, f64)>,
    pub heat: Option<f64>, pub disk_heat: Option<f64>, pub watts: Option<f64>, pub io: f64, /** Also what is only there while something plays. */ pub all: bool, /** Pictures a second of the game, film or browser in front, and in its worst moments. All of its processes count: a browser draws in another one than the one with the window. None: there is none, or nobody may count them. */ pub fps: Option<(f64, f64)>, pub ping: Option<f64>, /** Megahertz of the graphics card. */ pub clock: Option<f64>, pub fan: Option<f64>, /** For so many seconds it records. */ pub rec: Option<f64>, pub time: String, /** Its name, and how much. */ pub busiest: (String, String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Choice { pub theme: String, pub pair: String, pub fx: String, pub kind: Kind, pub span: f64, pub tall: f32, /** In this order. */ pub shown: Vec<String>, /** These are as wide as the overlay, or only half as wide, unlike the others. */ pub wide: Vec<String>, /** "frost", "clear" or "solid". */ pub back: String, /** How much of its own colour covers what lies behind it. */ pub much: f32, /** Another colour than the theme has. */ pub colour: Option<u32>, /** Below a value: "" a bar, "dots", or "none". */ pub under: String }
impl Default for Choice { fn default() -> Self { Choice { theme: "ash".into(), pair: "liquid".into(), fx: String::new(), kind: Kind::Bars, span: 60.0, tall: 30.0, shown: FIRST.map(String::from).to_vec(), wide: vec![], back: "frost".into(), much: MUCH, colour: None, under: String::new() } } }
pub const MUCH: f32 = 0.55;
pub const BACKS: [(&str, &str); 3] = [("frost", "Frosted"), ("clear", "Clear"), ("solid", "Solid")];
/// Less than this and nobody could read it.
pub const LEAST: f32 = 0.1;

/// Only Windows lets a window of this kind be seen through.
pub const GLASS: bool = cfg!(windows);
/// `front`: the process whose window is in front, and whether it fills the screen.
pub fn numbers(s: &whoisthere_model::Snapshot, busiest: (String, String), front: Option<(u32, bool)>) -> Numbers {
    let (h, card) = (&s.host, s.host.cards.iter().find(|c| !c.npu));
    let hottest = h.heat.iter().filter(|h| h.name != "Mainboard").map(|h| h.heat).fold(0.0, f64::max);
    Numbers {
        rx: h.rx, tx: h.tx, cpu: h.cpu, ram: (h.ram_used as f64, h.ram_total as f64), gpu: h.gpu,
        vram: Some(card.map_or((h.gpu_ram as f64, 0.0), |c| (c.ram_used as f64, c.ram_total as f64))),
        heat: card.and_then(|c| c.heat), disk_heat: (hottest > 0.0).then_some(hottest), watts: card.and_then(|c| c.watts), io: h.read + h.write, busiest,
        fps: front.and_then(|f| s.procs.iter().find(|p| p.pid == f.0 && crate::sorts::plays(&p.title, &p.path, f.1))).and_then(|p| s.frames.iter().filter(|x| x.pid == p.pid || s.procs.iter().any(|q| q.pid == x.pid && q.app == p.app)).max_by(|a, b| a.fps.total_cmp(&b.fps))).map(|f| (f.fps, f.low)), all: false, ping: s.ping, clock: card.and_then(|c| c.clock), fan: card.and_then(|c| c.fan), rec: None, time: day(s.ts as f64).rsplit(' ').next().unwrap_or("").into(),
    }
}
/// Kinds of what stands there, as `small.slint` knows them.
const SPEEDS: i32 = 0; const CHART: i32 = 1; const APP: i32 = 2; const CELL: i32 = 3; const REC: i32 = 4;
/// So wide is what is in it, and so much room is between.
const WIDE: f32 = 224.0; const HALF: f32 = 104.0; const GAP: f32 = 16.0;
/// Speeds and the busiest app need all of the width. All others can have it.
pub fn can_turn(id: &str) -> bool { !["speed", "app"].contains(&id) }
pub fn is_wide(id: &str, wide: &[String]) -> bool { !can_turn(id) || (id == "line") != wide.iter().any(|w| w == id) }
/// Pictures a second. Without one this is only seen where the overlay is arranged.
fn game(v: Option<f64>) -> (String, f64, bool) { v.map_or(("Idle".into(), 0.0, false), |v| (format!("{v:.0}"), v / 240.0, false)) }
/// Everything that is shown, where it stands, with its value and its colour. And how tall all of it is.
pub fn blocks(n: &Numbers, c: &Choice) -> (Vec<(&'static str, Block)>, f32) {
    let share = |(a, b): (f64, f64)| if b > 0.0 { a / b } else { 0.0 }; let colour = |v: u32| slint::Color::from_argb_encoded(0xff00_0000 | v & 0xff_ffff);
    let [rx, tx] = look::swatch(&c.theme, &c.pair); let many: Vec<u32> = rx.iter().chain(&tx).copied().collect(); let (mut turn, mut x, mut y, mut low) = (0, 0.0, 0.0, 0.0f32); let mut out = vec![]; let under = ["", "dots", "none"].iter().position(|u| *u == c.under).unwrap_or(0) as i32;
    for id in c.shown.iter().filter_map(|s| ALL.iter().find(|a| *a == s)).filter(|id| there(id) && (n.all || n.fps.is_some() || !["fps", "low"].contains(id))) {
        let one = |name: &str, r: Option<(String, f64, bool)>| { let (value, share, hot) = r.unwrap_or(("None".into(), 0.0, false)); Block { kind: CELL, name: name.into(), value: value.into(), share: share as f32, hot, h: if under == 2 { 16.0 } else { 23.0 }, under, ..Default::default() } };
        let mut b = match *id {
            "speed" => Block { kind: SPEEDS, name: rate(n.rx).into(), value: rate(n.tx).into(), h: 24.0, ink: colour(rx[0]), other: colour(tx[0]), ..Default::default() },
            "line" => Block { kind: CHART, h: c.tall, ..Default::default() }, "app" => Block { kind: APP, name: n.busiest.0.as_str().into(), value: n.busiest.1.as_str().into(), h: 26.0, ..Default::default() },
            "rec" => Block { kind: REC, name: if n.rec.is_some() { "Stop" } else { "Record" }.into(), value: n.rec.map_or(String::new(), |s| format!("{}:{:02}", s as u64 / 60, s as u64 % 60)).into(), hot: n.rec.is_some(), h: 26.0, ..Default::default() },
            "fps" => one("FPS", Some(game(n.fps.map(|f| f.0)))), "low" => one("1% low", Some(game(n.fps.map(|f| f.1)))),
            "ping" => one("Ping", n.ping.map(|v| (format!("{v:.0} ms"), v / 200.0, v >= 150.0))), "clock" => one("GPU MHz", n.clock.map(|v| (count(v as u64), v / 3500.0, false))), "fan" => one("GPU fan", n.fan.map(|v| (percent(v), v / 100.0, false))), "time" => one("Time", Some((n.time.clone(), 0.0, false))),
            "cpu" => one("CPU", Some((percent(n.cpu), n.cpu / 100.0, false))), "ram" => one("RAM", Some((bytes(n.ram.0), share(n.ram), false))), "gpu" => one("GPU", n.gpu.map(|v| (percent(v), v / 100.0, false))), "vram" => one("VRAM", n.vram.map(|v| (bytes(v.0), share(v), false))),
            "heat" => one("GPU heat", n.heat.map(|v| (degrees(v), v / 100.0, v >= 85.0))), "disks" => one("Disk heat", n.disk_heat.map(|v| (degrees(v), v / 100.0, v >= 70.0))), "power" => one("GPU power", n.watts.map(|v| (format!("{v:.0} W"), v / 400.0, false))), _ => one("Disk", Some((rate(n.io), n.io / 5e8, false))),
        };
        let all = is_wide(id, &c.wide); if x > 0.0 && (all || x > HALF + GAP) { x = 0.0; y = low + 8.0; } b.x = x; b.y = y; b.w = if all { WIDE } else { HALF }; low = low.max(y + b.h); x += b.w + GAP; if b.kind == CELL { b.ink = colour(many[turn % many.len()]); turn += 1; }
        out.push((*id, b));
    }
    (out, low.max(24.0))
}
/// The graph inside, `w` wide.
fn graph(traffic: &[(f64, f64, f64)], to: f64, c: &Choice, size: (f32, f32), scale: f32) -> slint::Image { let v = chart::parts(traffic.iter().copied(), to, c.span, (size.0 / size.1 * c.tall / 7.5) as usize); chart::wave(&if c.kind == Kind::Line { round(&v) } else { v }, size, scale, c.kind, look::colours(&c.theme, &c.pair, &format!("{} many", c.fx)).1) }
/// Its own colour, how much of it there is, and whether it is dark, while it is frosted.
pub fn frost(c: &Choice) -> Option<(u32, f32, bool)> { let t = Tones::of(&c.theme, &c.pair, &c.fx); (GLASS && c.back == "frost").then(|| (c.colour.map_or(look::colours(&c.theme, "", "").0[1], |v| crate::texture::fitted(&t, &format!("{} #{v:06x}", crate::texture::PLAIN))), c.much.clamp(LEAST, 1.0), t.dark)) }
/// The same as a line without corners, which never goes above or below what is there.
fn round(v: &[[f64; 2]]) -> Vec<[f64; 2]> {
    const EACH: usize = 8; if v.len() < 2 { return v.to_vec(); } let at = |i: isize| v[i.clamp(0, v.len() as isize - 1) as usize];
    (0..=(v.len() - 1) * EACH).map(|k| { let (i, x) = ((k / EACH) as isize, (k % EACH) as f64 / EACH as f64); let w = [(1.0 - x).powi(3), 3.0 * x.powi(3) - 6.0 * x * x + 4.0, -3.0 * x.powi(3) + 3.0 * x * x + 3.0 * x + 1.0, x.powi(3)]; [0, 1].map(|q| (0..4).map(|n| w[n as usize] * at(i + n - 1)[q]).sum::<f64>() / 6.0) }).collect()
}
/// The graph as it would be drawn in one of its ways, to choose from.
pub fn sample(ui: &mut Ui, at: R, traffic: &[(f64, f64, f64)], to: f64, c: &Choice, kind: Kind) {
    let c = Choice { kind, tall: 7.5 * at.h / 11.0, ..c.clone() }; let pic = ui.kept(id("overlay sample", kind as u8), id("", (to.to_bits(), traffic.len(), &c.pair, &c.fx, &c.theme, at.w as i32, at.h as i32, c.span as i32)), |s| graph(traffic, to, &c, (at.w, at.h), s)); ui.picture(at, pic, true, 0);
}
/// What each of them says just now.
pub fn says(n: &Numbers) -> HashMap<&'static str, String> { blocks(n, &Choice { shown: ALL.map(String::from).to_vec(), ..Default::default() }).0.into_iter().map(|(id, b)| (id, if [SPEEDS, APP].contains(&b.kind) { b.name } else { b.value }.to_string())).collect() }
/// What a person did to the arrangement: another order, or another width.
#[derive(Default)]
pub struct Hold { /** What is drawn along, and where in it the pointer is. */ held: Option<(String, (f32, f32))>, order: Vec<String> }
/// The same window as a picture on the page, on something bright, so everybody sees what they choose. As large as there is room.
/// Everything in it can be drawn to another place, made wider or taken away. Gives back the new order and the new widths.
#[allow(clippy::too_many_arguments)]
pub fn preview(ui: &mut Ui, at: R, n: &Numbers, traffic: &[(f64, f64, f64)], to: f64, c: &Choice, hold: &mut Hold) -> Option<(Vec<String>, Vec<String>)> {
    let t = Tones::of(&c.theme, &c.pair, &c.fx); let mut c = c.clone(); if hold.held.is_some() { c.shown = hold.order.clone(); } let (l, tall) = blocks(n, &c); let mut out = None; let needs = tall + 21.0;
    let k = ((at.w - 40.0) / 250.0).min((at.h - 32.0) / needs).clamp(0.5, 2.4); let b = at.centre((250.0 * k).round(), (needs * k).round());
    let own = c.colour.map_or(look::colours(&c.theme, "", "").0[1], |v| crate::texture::fitted(&t, &format!("{} #{v:06x}", crate::texture::PLAIN))); let much = if GLASS && c.back != "solid" { c.much.clamp(LEAST, 1.0) } else { 1.0 }; let soft = GLASS && c.back == "frost";
    let pic = ui.kept(id("overlay behind", 0), id("", (at.w as i32, at.h as i32, b.w as i32, b.h as i32, (much * 100.0) as i32, own, soft, t.page, t.ink)), |s| crate::texture::behind(&t, (at.w, at.h), s, r(b.x - at.x, b.y - at.y, b.w, b.h), soft, much, own)); ui.picture(at, pic, true, 0);
    ui.rect(b, 0, thin(t.ink, 0.16), 8.0); let p = b.inset(13.0 * k, 10.0 * k); let mouse = ui.mouse; let place = |b: &Block| r(p.x + b.x * k, p.y + b.y * k, b.w * k, b.h * k); let ink = |c: slint::Color| c.as_argb_encoded();
    if l.is_empty() { ui.none(b, "Choose something to show"); }
    let mut drawn = None; let one = |ui: &mut Ui, q: R, b: &Block| match b.kind {
        SPEEDS => { let mut x = q.x; for (v, i) in [(&b.name, b.ink), (&b.value, b.other)] { ui.dot(x + 4.0 * k, q.mid(), 7.0 * k, ink(i)); ui.text(r(x + 14.0 * k, q.y, 74.0 * k, q.h), v, 12.0 * k, t.ink, N, AL); x += 86.0 * k; } }
        CHART => { let pic = ui.kept(id("overlay graph", 0), id("", (to.to_bits(), traffic.len(), c.kind as u8, &c.pair, &c.fx, &c.theme, q.w as i32, q.h as i32, c.span as i32)), |s| graph(traffic, to, &c, (q.w, q.h), s)); ui.picture(q, pic, true, 0); }
        APP => { ui.rect(q, 0, t.hair2, 7.0 * k); ui.text(r(q.x + 9.0 * k, q.y, q.w * 0.6, q.h), &b.name, 12.0 * k, t.body, W, AL); ui.num(r(q.x, q.y, q.w - 9.0 * k, q.h), &b.value, 12.0 * k, t.ink); }
        REC => { ui.rect(q, 0, if b.hot { t.bad } else { t.hair2 }, 7.0 * k); ui.dot(q.x + 13.0 * k, q.mid(), 8.0 * k, t.bad); ui.text(r(q.x + 24.0 * k, q.y, q.w, q.h), &b.name, 12.0 * k, t.ink, W, AL); ui.num(r(q.x, q.y, q.w - 9.0 * k, q.h), &b.value, 12.0 * k, t.ink); }
        _ => { ui.word(r(q.x, q.y, q.w, 16.0 * k), &b.name, 12.0 * k, t.body); ui.num(r(q.x, q.y, q.w, 16.0 * k), &b.value, 12.0 * k, if b.hot { t.bad } else { t.ink }); let ink = if b.hot { t.bad } else { ink(b.ink) }; match b.under { 0 => { let bar = r(q.x, q.y + 20.0 * k, q.w, 3.0 * k); ui.rect(bar, t.grid, 0, bar.h / 2.0); if b.share > 0.005 { ui.rect(r(bar.x, bar.y, bar.w * b.share.min(1.0), bar.h), ink, 0, bar.h / 2.0); } } 1 => { let many = (b.w / 6.0) as usize; for i in 0..many { ui.rect(r(q.x + i as f32 * 6.0 * k, q.y + 20.0 * k, 3.0 * k, 3.0 * k), if (i as f32) < b.share * many as f32 { ink } else { t.grid }, 0, 1.5 * k); } } _ => {} } }
    };
    let mut still = false;
    for (name, b) in &l {
        let q = place(b); let touch = ui.hit_as(id("overlay part", name), r(q.x - 5.0, q.y - 4.0, q.w + 10.0, q.h + 8.0), 2); let mine = hold.held.as_ref().is_some_and(|h| h.0 == *name);
        if touch.held { still = true; if hold.held.is_none() && (mouse.0 - ui.from.0).hypot(mouse.1 - ui.from.1) > 5.0 { hold.held = Some((name.to_string(), (ui.from.0 - q.x, ui.from.1 - q.y))); hold.order = l.iter().map(|x| x.0.to_string()).collect(); } }
        if mine { ui.rect(r(q.x - 5.0, q.y - 4.0, q.w + 10.0, q.h + 8.0), thin(t.ink, 0.08), thin(t.ink, 0.3), 7.0); drawn = Some(b.clone()); continue; } one(ui, q, b);
        let turns = can_turn(name); let x = r(q.right() - 17.0, q.y - 11.0, 22.0, 22.0); let y = r(x.x - 26.0, x.y, 22.0, 22.0); let (kx, ky) = (id("overlay part off", name), id("overlay part wide", name));
        if hold.held.is_none() && (touch.over || ui.is_over(kx) || ui.is_over(ky)) {
            ui.rect(r(q.x - 5.0, q.y - 4.0, q.w + 10.0, q.h + 8.0), 0, thin(t.ink, 0.45), 7.0);
            if ui.spot(kx, x, "Take it away", 6.0, t.raise, t.hair2).click { out = Some((c.shown.iter().filter(|s| s != name).cloned().collect(), c.wide.clone())); } ui.sign("close", x.x + 5.0, x.y + 5.0, 12.0, t.ink);
            if turns { let all = is_wide(name, &c.wide); if ui.spot(ky, y, if all { "Half as wide" } else { "As wide as the overlay" }, 6.0, t.raise, t.hair2).click { let mut w = c.wide.clone(); if w.iter().any(|x| x == name) { w.retain(|x| x != name); } else { w.push(name.to_string()); } out = Some((c.shown.clone(), w)); } ui.sign(if all { "narrower" } else { "wider" }, y.x + 5.0, y.y + 5.0, 12.0, t.ink); }
        }
    }
    if let Some((name, off)) = hold.held.clone() {
        if still {
            // It goes before the first one whose place is under the pointer, or behind it.
            let mut rest: Vec<String> = hold.order.iter().filter(|s| **s != name).cloned().collect(); let shown = Choice { shown: rest.clone(), ..c.clone() }; let (l, _) = blocks(n, &shown); let i = l.iter().filter(|(_, b)| { let q = place(b); mouse.1 > q.low() + 4.0 || mouse.1 > q.y - 4.0 && if b.w > HALF { mouse.1 > q.mid() } else { mouse.0 > q.x + q.w / 2.0 } }).count(); rest.insert(i.min(rest.len()), name.clone());
            if rest != hold.order { hold.order = rest; ui.again(0.004); }
            if let Some(b) = drawn { let q = place(&b); let q = r(mouse.0 - off.0, mouse.1 - off.1, q.w, q.h); ui.rect(r(q.x - 8.0, q.y - 6.0, q.w + 16.0, q.h + 12.0), t.panel | 0xff00_0000, t.ink, 8.0); one(ui, q, &b); }
        } else { hold.held = None; out = Some((std::mem::take(&mut hold.order), c.wide.clone())); ui.again(0.004); }
    }
    out
}
/// Shows it all. Only what changed is drawn anew by the toolkit.
pub fn show(w: &SmallWindow, n: &Numbers, traffic: &[(f64, f64, f64)], to: f64, c: &Choice) {
    look::dress(w, &c.theme, &c.pair, &c.fx);
    // What lies behind it comes from outside, already made soft. Until it is there, and where nothing can be seen through, the colour alone has to be enough for the words.
    let tones = crate::scene::Tones::of(&c.theme, &c.pair, &c.fx); let own = c.colour.map_or(look::colours(&c.theme, "", "").0[1], |v| crate::texture::fitted(&tones, &format!("{} #{v:06x}", crate::texture::PLAIN)));
    let much = if GLASS && c.back != "solid" { c.much.clamp(LEAST, 1.0) } else { 1.0 }; let much = if GLASS && c.back == "frost" { much.max(0.85) } else { much }; w.set_back(slint::Color::from_argb_encoded(((much * 255.0) as u32) << 24 | own & 0xff_ffff)); w.set_rim(slint::Color::from_argb_encoded(crate::scene::thin(tones.ink, 0.16)));
    let (new, tall) = blocks(n, c); w.set_tall(tall); if let Some((_, b)) = new.iter().find(|b| b.1.kind == CHART) { w.set_picture(graph(traffic, to, c, (b.w, b.h), w.window().scale_factor())); }
    let old = w.get_blocks(); if old.row_count() == new.len() { for (i, (_, r)) in new.into_iter().enumerate() { if old.row_data(i).as_ref() != Some(&r) { old.set_row_data(i, r); } } } else { w.set_blocks(ModelRc::new(VecModel::from(new.into_iter().map(|b| b.1).collect::<Vec<_>>()))); }
}

#[test]
fn a_line_has_no_corners() { let v: Vec<[f64; 2]> = (0..12).map(|i| [if i % 2 == 0 { 0.0 } else { 9.0 }, 3.0]).collect(); let l = round(&v); assert_eq!(l.len(), 89); assert!(l.iter().all(|p| (0.0..=9.0).contains(&p[0]) && (p[1] - 3.0).abs() < 1e-9)); assert!(l.windows(3).all(|w| (w[2][0] - 2.0 * w[1][0] + w[0][0]).abs() < 0.4)); }
#[test]
fn stands_in_the_chosen_order() {
    let n = Numbers { cpu: 6.0, ram: (8.0, 16.0), heat: Some(90.0), ..Default::default() }; let c = |shown: &[&str], wide: &[&str]| Choice { shown: shown.iter().map(|s| s.to_string()).collect(), wide: wide.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    let (l, _) = blocks(&n, &c(&["heat", "ram", "speed", "gpu", "new thing", "cpu"], &["cpu"]));
    assert_eq!(l.iter().map(|(_, r)| (r.name.as_str(), r.value.as_str(), r.hot)).collect::<Vec<_>>(), [("GPU heat", "90°", true), ("RAM", "8 B", false), ("0 B/s", "0 B/s", false), ("GPU", "None", false), ("CPU", "6.0%", false)]);
    // Pictures a second are only there while something plays, and where the overlay is arranged. Only Windows tells them.
    let l = |n: Numbers| blocks(&n, &c(&["fps", "low", "cpu"], &[])).0.iter().map(|b| b.1.value.to_string()).collect::<Vec<_>>(); assert_eq!(l(Numbers::default()), ["0%"]); let on = if cfg!(windows) { 0 } else { 2 }; assert_eq!(l(Numbers { all: true, ..Default::default() }), ["Idle", "Idle", "0%"][on..]); assert_eq!(l(Numbers { fps: Some((300.0, 210.0)), ..Default::default() }), ["300", "210", "0%"][on..]);
    let (l, tall) = blocks(&n, &c(&["heat", "ram", "speed", "gpu", "new thing", "cpu"], &["cpu"]));
    assert_eq!(l.iter().map(|(_, b)| (b.x, b.y, b.w)).collect::<Vec<_>>(), [(0.0, 0.0, 104.0), (120.0, 0.0, 104.0), (0.0, 31.0, 224.0), (0.0, 63.0, 104.0), (0.0, 94.0, 224.0)]); assert_eq!((l[1].1.share, tall), (0.5, 117.0));
    // Chrome has six colours, and all of them are seen.
    let (l, _) = blocks(&n, &Choice { pair: "liquid".into(), ..c(&["cpu", "ram", "gpu", "vram", "heat", "power"], &[]) }); let inks: std::collections::HashSet<_> = l.iter().map(|b| b.1.ink.as_argb_encoded()).collect(); assert_eq!(inks.len(), 6);
}
