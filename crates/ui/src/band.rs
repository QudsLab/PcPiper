//! Charts that share one moment: pointing at it in one shows it in all of them. And the strip that chooses a part of the time.
use crate::{chart::{self, Kind}, graph::{self, View}, kit::How, scene::*, shell::{often, Answer, Cx, Job, RANGES}, text::*};
use tiny_skia::*;
use whoisthere_model::{Point, Reply, Request};

#[derive(Clone, Copy, PartialEq)]
pub enum Draw { Line, Dots, /** Two directions, in the kind of the large graph. */ Twin }
pub struct Def { pub name: &'static str, pub sign: &'static str, pub draw: Draw, pub a: fn(&Point) -> f64, pub b: fn(&Point) -> f64, pub show: fn(f64) -> String, /** The top of the scale, when it is known. */ pub max: Option<f64>, pub names: Option<[&'static str; 2]>, pub note: String }
pub fn cpu() -> Def { Def { name: "Processor", sign: "system", draw: Draw::Dots, a: |p| p.cpu, b: |p| p.cpu_max, show: percent, max: Some(100.0), names: None, note: String::new() } }
pub fn ram(most: f64) -> Def { Def { name: "Memory", sign: "ram", draw: Draw::Line, a: |p| p.ram, b: |_| 0.0, show: bytes, max: (most > 0.0).then_some(most), names: None, note: String::new() } }
pub fn gpu() -> Def { Def { name: "Graphics", sign: "gpu", draw: Draw::Line, a: |p| p.gpu, b: |_| 0.0, show: percent, max: Some(100.0), names: None, note: String::new() } }
pub fn disk() -> Def { Def { name: "Disk", sign: "drive", draw: Draw::Twin, a: |p| p.read, b: |p| p.write, show: rate, max: None, names: Some(["Read", "Write"]), note: String::new() } }
pub fn net() -> Def { Def { name: "Network", sign: "map", draw: Draw::Twin, a: |p| p.rx, b: |p| p.tx, show: rate, max: None, names: Some(["Received", "Sent"]), note: String::new() } }

/// The live charts run this far behind the clock, so their right end is always known before it is drawn.
const LAG: f64 = 1.9;
pub const HEAD: f32 = 62.0;
const FOOT: f32 = 22.0;
/// The time that is looked at, the numbers in it, and what the pointer does there.
pub struct Time {
    /// Names the questions of this one.
    pub to: &'static str, pub app: Option<String>, pub range: usize, pub f: (f64, f64), pub points: Vec<Point>, pub step: f64, pub sel: Option<(f64, f64)>,
    pub least: i64, all: (Vec<Point>, f64), over: Option<f64>, plots: Vec<(Id, R)>, from: Option<f64>, end: f64, grab: (f64, f64, u8, f64), now: f64,
}
impl Time {
    pub fn new(to: &'static str, app: Option<String>) -> Time { Time { to, app, range: 0, f: (0.0, 1.0), points: vec![], step: 0.5, sel: None, least: 0, all: (vec![], 0.5), over: None, plots: vec![], from: None, end: 0.0, grab: (0.0, 1.0, 9, 0.0), now: 0.0 } }
    pub fn secs(&self) -> i64 { RANGES[self.range].0.max(self.least) }
    fn live(&self) -> bool { self.secs() == 300 }
    pub fn set_range(&mut self, cx: &mut Cx, i: usize) { self.range = i; self.f = (0.0, 1.0); self.points.clear(); self.all.0.clear(); self.sel = None; self.end = 0.0; cx.stale(self.to, "time"); }
    pub fn resume(&mut self, cx: &mut Cx) { self.sel = None; cx.stale(self.to, "time"); }
    fn whole(&self) -> (f64, f64) { let end = if self.live() { self.now - LAG } else if self.end > 0.0 { self.end } else { self.now }; (end - self.secs() as f64, end) }
    /// What is seen of it.
    pub fn view(&self) -> (f64, f64) { let (a, b) = self.whole(); (a + (b - a) * self.f.0, a + (b - a) * self.f.1) }
    /// Asks for what is missing. A long time comes in minutes; when only a short part of it is looked at, every sample of that part.
    pub fn work(&mut self, cx: &mut Cx) {
        if self.sel.is_none() || self.now == 0.0 { self.now = cx.now; }
        let (secs, app, last) = (self.secs(), self.app.clone(), self.points.last().map_or(0.0, |p| p.ts)); let (a, b) = self.view();
        let fine = !self.live() && app.is_none() && b - a <= 7200.0 && secs > 7200 && a > cx.now - 172800.0;
        cx.every(self.to, "time", often(secs), || Job::Ask(if secs == 300 { Request::Live { app, after: last } } else if fine { Request::Fine { from: a, to: b } } else { Request::History { secs, app } }));
    }
    /// The same under another name, always in minutes.
    pub fn work_as(&mut self, cx: &mut Cx, to: &'static str, what: &str, secs: i64, app: String) { self.now = cx.now; cx.every(to, what, 10.0, || Job::Ask(Request::History { secs, app: Some(app) })); }
    pub fn got(&mut self, a: Answer) {
        let Answer::Reply(Reply::History(h)) = a else { return };
        // What was asked before the range changed fits no more.
        let long = (h.to - h.from) as f64; let wide = self.secs() as f64;
        if self.live() {
            if long > 700.0 { return; } let last = self.points.last().map_or(0.0, |p| p.ts); self.points.extend(h.points.into_iter().filter(|p| p.ts > last)); let old = self.points.partition_point(|p| p.ts < h.to as f64 - 620.0); self.points.drain(..old); self.step = 0.5; self.all = (vec![], 0.5);
        } else if long < wide * 0.9 { if h.points.len() > 5 { (self.points, self.step) = (h.points, h.step.max(1) as f64); } }
        else if long < wide * 1.1 { self.end = h.to as f64; (self.points, self.step) = (h.points, h.step.max(1) as f64); self.all = (self.points.clone(), self.step); }
    }
    /// The average of something in a chosen time.
    pub fn mean(&self, (a, b): (f64, f64), of: fn(&Point) -> f64) -> f64 { let l: Vec<f64> = self.points.iter().filter(|p| p.ts >= a - 1.0 && p.ts <= b + 1.0).map(of).collect(); l.iter().sum::<f64>() / l.len().max(1) as f64 }
    fn near(&self, ts: f64) -> Option<&Point> { self.points.iter().min_by(|a, b| (a.ts - ts).abs().total_cmp(&(b.ts - ts).abs())) }

    /// One chart. True: a time was chosen in it.
    pub fn band(&mut self, ui: &mut Ui, at: R, d: &Def, choose: bool, bare: bool) -> bool {
        let t = ui.t; let mut at = at; if !bare { ui.panel(at); at = at.inset(16.0, 0.0); at.cut_low(4.0); }
        let head = if bare { at.cut_top(22.0) } else { at.cut_top(HEAD) }; let foot = at.cut_low(FOOT); let plot = r(at.x.round(), at.y.round(), at.w.floor(), at.h.floor()); if plot.w < 20.0 || plot.h < 20.0 { return false; }
        let (mut a, mut b) = self.view(); let px = (b - a) / (plot.w * ui.scale) as f64;
        // The time moves by whole pixels, so nothing in the picture trembles.
        if self.live() && self.sel.is_none() { b = (b / px).floor() * px; a = b - px * (plot.w * ui.scale) as f64; ui.again(px.clamp(0.016, 1.0)); }
        let v = View { a, b, w: plot.w, h: plot.h, scale: ui.scale };
        let mut l: Vec<&Point> = self.points.iter().filter(|p| p.ts >= a - self.step * 2.0 && p.ts <= b + self.step * 2.0).collect(); l.dedup_by(|x, y| x.ts == y.ts);
        let kind = ui.graph; let plain = d.draw == Draw::Line || d.draw == Draw::Twin && kind == Kind::Line;
        let two: Vec<graph::Point> = if d.draw == Draw::Twin { l.iter().map(|p| graph::Point { ts: p.ts, rx: (d.a)(p), tx: (d.b)(p), idle: false }).collect() } else { vec![] };
        let drawn = (d.draw == Draw::Twin).then(|| graph::prepare(&two, self.step, &v, kind));
        let most = drawn.as_ref().map_or_else(|| l.iter().map(|p| (d.a)(p)).fold(0.0, f64::max), |d| d.most); let top = d.max.unwrap_or_else(|| if d.sign == "system" { [5.0, 10.0, 25.0, 50.0].into_iter().find(|v| *v >= most).unwrap_or(100.0) } else { graph::top(most.max(1024.0)) });
        let gap = [30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 10800, 21600, 43200, 86400, 172800, 604800].into_iter().find(|s| (b - a) / *s as f64 <= (plot.w as f64 / 130.0).max(2.0)).unwrap_or(1209600) as f64; let z = zone() as f64;
        let marks: Vec<f64> = (0..).map(|i| (((a + z) / gap).ceil() + i as f64) * gap - z).take_while(|s| *s < b).collect(); let xs: Vec<f32> = marks.iter().map(|s| v.x(*s)).collect();
        let key = id("band", (self.to, d.name)); let stamp = id("", ((a / px).round() as i64, (b / px).round() as i64, l.len(), l.last().map(|p| (p.ts.to_bits(), (d.a)(p).to_bits())), top.to_bits(), (kind as u8, t.rx, t.fx, t.grid, plot.w as i32, plot.h as i32)));
        let step = self.step; let live = self.live();
        let p = ui.kept(key, stamp, |_| if let Some(q) = &drawn { graph::draw(q, &two, step, &v, top, &xs, t.pair(), t.hair & 0xff_ffff) } else { single(&l, step, live, &v, d, top, &xs, &t) });
        ui.picture(plot, p, true, 0); ui.rect(r(plot.x, plot.low() - 1.0, plot.w, 1.0), t.hair2, 0, 0.0);
        for (s, x) in marks.iter().zip(&xs) { if *x > 30.0 && *x < plot.w - 30.0 { ui.text(r(plot.x + x - 60.0, foot.y + 2.0, 120.0, 18.0), &when(*s, if gap < 60.0 { 0.0 } else if gap < 86400.0 { 86400.0 } else { 1e9 }), 11.0, t.soft, N, AC); } }
        if d.max.is_none() { let s = (d.show)(top).replace(".0 ", " "); let w = wide(&s, 11.0, N) + 6.0; if !plain { ui.rect(r(plot.x, plot.y, w, 16.0), t.panel, 0, 0.0); } ui.text(r(plot.x + 2.0, plot.y + 1.0, w + 8.0, 15.0), &s, 11.0, t.soft, N, AL); }
        // The pointer: it shows the moment in every chart, and marks a time.
        let spot = id("plot", (self.to, d.name)); let hit = ui.hit_as(spot, plot, 3); self.plots.push((spot, plot)); let mut out = false;
        let whole = self.view(); let at_x = |x: f32| whole.0 + (whole.1 - whole.0) * (((x - plot.x) / plot.w) as f64).clamp(0.0, 1.0);
        if choose && hit.held { let (x0, x1) = (ui.from.0, ui.mouse.0); if (x1 - x0).abs() > 6.0 { self.from = Some(0.0); self.sel = Some((at_x(x0.min(x1)), at_x(x0.max(x1)))); } }
        if choose && hit.click { if self.from.take().is_none() { let m = at_x(ui.mouse.0); let half = self.step.max((whole.1 - whole.0) / 60.0) / 2.0; self.sel = Some((m - half, m + half)); } out = true; }
        if let Some((s, e)) = self.sel { let (x0, x1) = (v.x(s).max(0.0), v.x(e).min(plot.w)); if x1 > x0 { ui.rect(r(plot.x + x0, plot.y, x1 - x0, plot.h), t.chosen, t.ink, 0.0); } }
        let p = match self.over { Some(o) => self.near(a + (b - a) * o), None => self.points.iter().rev().find(|p| p.ts <= b + 3.0) };
        if let (Some(p), Some(_)) = (p, self.over) { let x = v.x(p.ts); if x >= 0.0 && x <= plot.w { ui.rect(r(plot.x + x, plot.y, 1.0, plot.h), t.ink, 0, 0.0); if plain { let y = |q: f64| plot.low() - 1.0 - ((q / top).min(1.0) as f32) * (plot.h - 1.0); if d.draw == Draw::Twin { ui.dot(plot.x + x, y((d.b)(p)), 7.0, t.tx); } ui.dot(plot.x + x, y((d.a)(p)), 7.0, t.rx); } } }
        let (one, other) = p.map_or(("…".into(), String::new()), |p| ((d.show)((d.a)(p)), if d.draw == Draw::Twin { (d.show)((d.b)(p)) } else { String::new() }));
        let time = p.filter(|_| self.over.is_some()).map(|p| when(p.ts, whole.1 - whole.0)).unwrap_or_default();
        if bare { let s = if other.is_empty() { one } else { format!("{one}   {other}") }; ui.num(r(head.x, head.y, head.w, 20.0), &if time.is_empty() { s } else { format!("{time}   {s}") }, 13.0, t.ink); return out; }
        ui.dial(head.x, head.y + 12.0, 38.0, d.sign, d.max.map(|m| p.map_or(0.0, |p| (d.a)(p) / m)));
        let right = wide(&one, 15.0, N).max(wide(&other, 12.0, N) + 44.0).max(wide(&time, 11.0, N)) + 8.0; let name = r(head.x + 52.0, head.y + 12.0, head.w - 60.0 - right, 20.0);
        ui.text(name, d.name, 14.0, t.ink, B, AL);
        if let Some([x, y]) = d.names { let mut x0 = name.x; for (n, c) in [(x, t.rx), (y, t.tx)] { ui.dot(x0 + 3.5, name.y + 29.0, 7.0, c); ui.word(r(x0 + 13.0, name.y + 19.0, 90.0, 19.0), n, 13.0, t.soft); x0 += wide(n, 13.0, W) + 28.0; } } else { ui.word(r(name.x, name.y + 19.0, name.w, 19.0), &d.note, 13.0, t.soft); }
        ui.num(r(head.right() - 200.0, head.y + 10.0, 200.0, 20.0), &one, 15.0, t.ink); let low = r(head.right() - 260.0, head.y + 30.0, 260.0, 16.0);
        if !other.is_empty() { ui.num(low, &other, 12.0, t.soft); } if !time.is_empty() { ui.num(r(low.x, low.y + if other.is_empty() { 0.0 } else { 15.0 }, low.w, 15.0), &time, 11.0, t.soft); } out
    }
    /// Has to be said before the charts of a page are drawn: where the pointer is counts for all of them.
    pub fn begin(&mut self, ui: &Ui) { self.over = self.plots.iter().find(|p| ui.is_hot(p.0)).map(|p| (((ui.mouse.0 - p.1.x) / p.1.w) as f64).clamp(0.0, 1.0)); self.plots.clear(); }

    /// All of the time in small, with a window that can be moved and stretched.
    pub fn strip(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, get: [fn(&Point) -> f64; 2], most: Option<f64>) {
        let t = ui.t; let at = r(at.x.round(), at.y.round(), at.w.floor(), at.h.floor()); let (a, b) = self.whole(); let l: &Vec<Point> = if self.live() || self.all.0.is_empty() { &self.points } else { &self.all.0 }; let step = if self.live() { 0.5 } else { self.all.1 };
        let key = id("strip", self.to); let stamp = id("", (l.len(), l.last().map(|p| p.ts.to_bits()), if self.live() { (a / 2.0) as i64 } else { a as i64 }, (t.rx, t.fx, t.grid, at.w as i32, self.range)));
        let p = ui.kept(key, stamp, |k| {
            let mut m = Pixmap::new(((at.w * k) as u32).max(1), ((at.h * k) as u32).max(1)).unwrap(); let top = most.unwrap_or_else(|| l.iter().map(|p| get[0](p).max(get[1](p))).fold(1024.0, f64::max));
            for (g, i) in [(get[1], 1), (get[0], 0)] { for (area, part) in paths(l, step, |p| (((p.ts - a) / (b - a)) as f32 * at.w, at.h - 1.0 - (g(p) / top).min(1.0) as f32 * (at.h - 5.0)), at.h) { let pen = chart::Pen { c: t.pair(), i, wide: 1.2, high: (4.0, at.h), each: 18.0, shift: 0.0 }; pen.fill(&mut m, &area, 0x38, Transform::from_scale(k, k)); pen.draw(&mut m, &part, Transform::from_scale(k, k)); } }
            chart::image(&m)
        });
        ui.rect(at, t.bar, t.hair, 6.0); ui.picture(at, p, true, 0);
        let key = id("strip hold", self.to); let hit = ui.hit_as(key, at, 2); let x = ((ui.mouse.0 - at.x) / at.w) as f64;
        if ui.began(key) { let end = 9.0 / at.w as f64; let which = if (x - self.f.0).abs() < end { 0 } else if (x - self.f.1).abs() < end { 1 } else { 2 }; if which == 2 && (x < self.f.0 || x > self.f.1) { let w = self.f.1 - self.f.0; let a = (x - w / 2.0).clamp(0.0, 1.0 - w); self.f = (a, a + w); } self.grab = (self.f.0, self.f.1, which, x); }
        if hit.held && self.grab.2 < 3 {
            let (a, b, which, from) = self.grab; let d = x - from; let was = self.f;
            self.f = match which { 0 => ((a + d).clamp(0.0, b - 0.02), b), 1 => (a, (b + d).clamp(a + 0.02, 1.0)), _ => { let d = d.clamp(-a, 1.0 - b); (a + d, b + d) } };
            if self.f != was && !self.live() { cx.stale(self.to, "time"); }
        }
        if hit.twice { self.f = (0.0, 1.0); cx.stale(self.to, "time"); }
        let w = r(at.x + at.w * self.f.0 as f32, at.y, at.w * (self.f.1 - self.f.0) as f32, at.h); ui.rect(w, t.chosen, if hit.over { t.ink } else { t.soft }, 6.0);
        for x in [w.x + 3.0, w.right() - 6.0] { ui.rect(r(x, w.mid() - 7.0, 3.0, 14.0), t.soft, 0, 1.5); }
    }
    /// Red, because it stands still: it lets the time go on.
    pub fn go_on(&mut self, ui: &mut Ui, cx: &mut Cx, bar: &mut R) -> bool { if self.sel.is_some() && ui.press_r(id("resume", self.to), bar, "Resume", "play", How::Red) { self.resume(cx); return true; } false }
}
/// Lines and the areas under them. A hole longer than a few steps is left open.
fn paths(l: &[Point], step: f64, at: impl Fn(&Point) -> (f32, f32), ground: f32) -> Vec<(Path, Path)> {
    let mut out = vec![]; let mut from = 0;
    for i in 1..=l.len() {
        if i < l.len() && l[i].ts - l[i - 1].ts <= step * 3.0 + 1.0 { continue; }
        let part = &l[from..i]; from = i; if part.len() < 2 { continue; }
        let b = graph::curve(&part.iter().map(&at).collect::<Vec<_>>());
        let mut a = b.clone(); a.line_to(at(&part[part.len() - 1]).0, ground); a.line_to(at(&part[0]).0, ground); a.close();
        if let (Some(a), Some(b)) = (a.finish(), b.finish()) { out.push((a, b)); }
    }
    out
}
/// One value: a line, or dots lit from the ground, with a paler part up to its highest.
#[allow(clippy::too_many_arguments)]
fn single(l: &[&Point], step: f64, live: bool, v: &View, d: &Def, top: f64, marks: &[f32], t: &Tones) -> slint::Image {
    let k = v.scale; let mut m = Pixmap::new(((v.w * k).round() as u32).max(1), ((v.h * k).round() as u32).max(1)).unwrap(); let (pw, ph) = (m.width(), m.height());
    for x in marks { chart::flat(&mut m, x * k, 0.0, 1.0, ph as f32, t.hair & 0xff_ffff, 255); }
    if d.draw == Draw::Line {
        for y in [0.0, ph as f32 / 2.0] { chart::flat(&mut m, 0.0, y, pw as f32, 1.0, t.hair & 0xff_ffff, 255); }
        let own: Vec<Point> = l.iter().map(|p| (*p).clone()).collect(); let by = Transform::from_scale(k, k);
        for (a, b) in paths(&own, step, |p| (v.x(p.ts), v.h - 1.0 - ((d.a)(p) / top).min(1.0) as f32 * (v.h - 2.0)), v.h - 1.0) { let pen = chart::Pen { c: t.pair(), i: 0, wide: 1.6, high: (0.0, v.h), each: 30.0, shift: graph::shift(v) }; pen.fill(&mut m, &a, 0x2e, by); pen.draw(&mut m, &b, by); }
        return chart::image(&m);
    }
    let s = (7.0 * k).round().max(3.0) as usize; let rows = ph as usize / s; let secs = (v.b - v.a) / (pw as f64) * s as f64; let first = (v.a / secs).floor() as i64;
    let mut all = std::collections::BTreeMap::<i64, [f64; 3]>::new();
    for (i, p) in l.iter().enumerate() { let to = (p.ts + step * if live { 0.9 } else { 1.2 }).min(l.get(i + 1).map_or(f64::MAX, |n| n.ts - 0.001)).max(p.ts); for c in (p.ts / secs).floor() as i64..=(to / secs).floor() as i64 { let o = all.entry(c).or_default(); *o = [o[0] + 1.0, o[1] + (d.a)(p), o[2].max((d.b)(p))]; } }
    let part = |q: f64| if q <= 0.0 { 0 } else { ((q / top * rows as f64).round() as usize).clamp(1, rows) };
    let (on, half, off) = (graph::stamp(s, t.rx & 0xff_ffff, 255), graph::stamp(s, t.rx & 0xff_ffff, 0x66), graph::stamp(s, t.grid & 0xff_ffff, 255)); let left = ((first as f64 * secs - v.a) / (v.b - v.a) * pw as f64).round() as i32;
    for c in 0..=(pw as usize / s + 1) { let (a, peak) = all.get(&(first + c as i64)).map_or((0, 0), |o| (part(o[1] / o[0]), part(o[2]))); for j in 0..rows { graph::put(&mut m, if j < a { &on } else if j < peak { &half } else { &off }, s, left + (c * s) as i32, ph as i32 - ((j + 1) * s) as i32); } }
    chart::image(&m)
}
