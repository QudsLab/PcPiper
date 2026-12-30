// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The large graph of received and sent, and the small one under it. It knows only points and sizes: the same for a mouse and for fingers.
use crate::{chart::{image, paint, Kind, Pen}, look::Colours, text::moment};
use slint::Image;
use std::collections::BTreeMap;
use tiny_skia::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point { pub ts: f64, pub rx: f64, pub tx: f64, /** Nobody was at the computer. */ pub idle: bool }
/// Which time is where. `w` and `h` are in points of the screen's scale.
#[derive(Clone, Copy, Debug)]
pub struct View { pub a: f64, pub b: f64, pub w: f32, pub h: f32, pub scale: f32 }
impl View {
    pub fn x(&self, ts: f64) -> f32 { ((ts - self.a) / (self.b - self.a) * self.w as f64) as f32 }
    pub fn when(&self, x: f32) -> f64 { self.a + (x / self.w) as f64 * (self.b - self.a) }
}

/// Where an axis ends: a round number 5 to 25% above the largest value.
pub fn top(v: f64) -> f64 {
    if v <= 0.0 { return 1.0; }
    let mut unit = 1.0;
    while v / unit >= 1024.0 { unit *= 1024.0; }
    let need = v / unit * 1.05;
    let p = 10f64.powf(need.log10().floor());
    [1.0, 1.15, 1.3, 1.5, 1.75, 2.0, 2.3, 2.6, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 7.0, 8.0, 9.0].into_iter().find(|s| s * p >= need * 0.99999).unwrap_or(10.0) * p * unit
}
/// How many seconds lie between two marks, so that no more than `most` of them are seen.
pub fn every(span: f64, most: f64) -> i64 {
    [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 10800, 21600, 43200, 86400, 172800, 345600, 604800].into_iter().find(|s| span / *s as f64 <= most).unwrap_or(1209600)
}
/// The times written under a graph `w` wide: never more than fit beside each other. A new day is written as its date, and when weeks are too many, the first of a month.
pub fn dates(a: f64, b: f64, w: f32, zone: i64) -> Vec<(f64, String)> {
    let most = (w as f64 / 120.0).floor().max(2.0) + 1.0; let step = every(b - a, most);
    let first = |step: i64| ((a as i64 + zone).div_euclid(step) + 1) * step - zone; let date = |s: i64| moment(s as f64, 1e9, zone).split(',').next().unwrap_or("").to_string();
    if (b - a) / step as f64 <= most {
        let span = if step < 60 { 0.0 } else { 86400.0 };
        return (0..).map(|i| first(step) + i * step).take_while(|s| (*s as f64) < b).map(|s| (s as f64, if step >= 60 && (s + zone).rem_euclid(86400) == 0 { date(s) } else { moment(s as f64, span, zone) })).collect();
    }
    let all: Vec<(f64, String)> = (0..).map(|i| first(86400) + i * 86400).take_while(|s| (*s as f64) < b).filter_map(|s| date(s).strip_prefix("1 ").map(|m| (s as f64, format!("1 {m}")))).collect();
    let each = (all.len() as f64 / most).ceil().max(1.0) as usize; all.into_iter().step_by(each).collect()
}

/// Bars and dots belong to a piece of time, so they move with the graph instead of flickering.
enum How { Line, Bars { secs: f64, all: BTreeMap<i64, [f64; 3]> }, Dots { secs: f64, all: BTreeMap<i64, [f64; 6]> } }
pub struct Drawn { how: How, pub most: f64 }

const DOT: f32 = 7.0;
/// First it tells how high it gets, then it is drawn.
pub fn prepare(points: &[Point], step: f64, v: &View, kind: Kind) -> Drawn {
    let near = |p: &&Point| p.ts >= v.a - step && p.ts <= v.b + step;
    match kind {
        Kind::Line => Drawn { most: points.iter().filter(near).map(|p| p.rx.max(p.tx)).fold(0.0, f64::max), how: How::Line },
        Kind::Bars => {
            let px = v.w as f64 / (v.b - v.a);
            let secs = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 14400, 21600, 43200].into_iter().find(|s| *s as f64 * px >= 8.0).unwrap_or(86400) as f64;
            let mut all = BTreeMap::<i64, [f64; 3]>::new();
            for p in points.iter().filter(|p| p.ts <= v.b) { let o = all.entry((p.ts / secs).floor() as i64).or_default(); o[0] += p.rx; o[1] += p.tx; o[2] += 1.0; }
            for o in all.values_mut() { *o = [o[0] / o[2], o[1] / o[2], 1.0]; }
            Drawn { most: all.iter().filter(|(k, _)| **k as f64 * secs >= v.a - secs).map(|(_, o)| o[0] + o[1]).fold(0.0, f64::max), how: How::Bars { secs, all } }
        }
        Kind::Dots => {
            let secs = (v.b - v.a) / v.w as f64 * DOT as f64;
            let mut all = BTreeMap::<i64, [f64; 6]>::new();
            for (i, p) in points.iter().enumerate() {
                // A number counts until the next one.
                let to = (p.ts + step * 0.95).min(points.get(i + 1).map_or(f64::MAX, |n| n.ts - 0.001));
                for k in (p.ts / secs).floor() as i64..=(to / secs).floor() as i64 {
                    let o = all.entry(k).or_default();
                    *o = [o[0] + 1.0, o[1] + p.rx, o[2] + p.tx, o[3].max(p.rx), o[4].max(p.tx), o[5].max(p.rx + p.tx)];
                }
            }
            Drawn { most: points.iter().filter(near).map(|p| p.rx + p.tx).fold(0.0, f64::max), how: How::Dots { secs, all } }
        }
    }
}

/// Colours along the time belong to their moment, so they move with the graph.
pub(crate) fn shift(v: &View) -> f64 { v.a / (v.b - v.a) * v.w as f64 }
/// Parts of a record without a hole in it.
pub(crate) fn whole(points: &[Point], step: f64) -> impl Iterator<Item = &[Point]> { points.chunk_by(move |a, b| b.ts - a.ts <= step * 2.5) }
/// A curve through all points that never swings past them.
pub(crate) fn curve(p: &[(f32, f32)]) -> PathBuilder {
    let mut b = PathBuilder::new();
    let Some(first) = p.first() else { return b };
    b.move_to(first.0, first.1);
    let n = p.len();
    if n < 3 { b.line_to(p[n - 1].0 + if n == 1 { 2.0 } else { 0.0 }, p[n - 1].1); return b; }
    let d: Vec<f32> = p.windows(2).map(|w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0).max(1e-3)).collect();
    let m: Vec<f32> = (0..n).map(|i| if i == 0 { d[0] } else if i == n - 1 { d[n - 2] } else if d[i - 1] * d[i] <= 0.0 { 0.0 } else { 2.0 * d[i - 1] * d[i] / (d[i - 1] + d[i]) }).collect();
    for i in 0..n - 1 { let w = (p[i + 1].0 - p[i].0) / 3.0; b.cubic_to(p[i].0 + w, p[i].1 + m[i] * w, p[i + 1].0 - w, p[i + 1].1 - m[i + 1] * w, p[i + 1].0, p[i + 1].1); }
    b
}
/// Lines over each other, both areas first, so neither covers the line of the other.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lines(m: &mut Pixmap, parts: &[&[Point]], at: impl Fn(&Point, f64) -> (f32, f32), base: f32, wide: f32, c: Colours, shift: f64, fill: u8, by: Transform) {
    let paths: Vec<(usize, PathBuilder, f32, f32)> = parts.iter().flat_map(|part| [0, 1].map(|i| {
        let p: Vec<_> = part.iter().map(|q| at(q, if i == 0 { q.rx } else { q.tx })).collect();
        (i, curve(&p), p[0].0, p[p.len() - 1].0 + if p.len() == 1 { 2.0 } else { 0.0 })
    })).collect();
    for (i, b, from, to) in &paths {
        let mut b = b.clone(); b.line_to(*to, base); b.line_to(*from, base); b.close();
        if let Some(p) = b.finish() { Pen { c, i: *i, wide, high: (0.0, base), each: if shift > 0.0 { 30.0 } else { 18.0 }, shift }.fill(m, &p, fill, by); }
    }
    for (i, b, ..) in paths { if let Some(p) = b.finish() { Pen { c, i, wide, high: (0.0, base), each: if shift > 0.0 { 30.0 } else { 18.0 }, shift }.draw(m, &p, by); } }
}

/// One dot, drawn once and then only copied: a full grid has twenty thousand of them.
pub(crate) fn stamp(s: usize, rgb: u32, alpha: u8) -> Vec<PremultipliedColorU8> {
    let mut m = Pixmap::new(s as u32, s as u32).expect("a size above zero");
    if let Some(p) = PathBuilder::from_circle(s as f32 / 2.0, s as f32 / 2.0, s as f32 * 0.3) { m.fill_path(&p, &paint(rgb, alpha), FillRule::Winding, Transform::identity(), None); }
    m.pixels().to_vec()
}
pub(crate) fn put(m: &mut Pixmap, stamp: &[PremultipliedColorU8], s: usize, x: i32, y: i32) {
    let (w, h) = (m.width() as i32, m.height() as i32);
    let px = m.pixels_mut();
    for r in 0..s as i32 { for c in 0..s as i32 {
        let (x, y, p) = (x + c, y + r, stamp[(r as usize) * s + c as usize]);
        if p.alpha() > 0 && x >= 0 && x < w && y >= 0 && y < h { px[(y * w + x) as usize] = p; }
    } }
}

/// A plain rectangle on whole pixels: x, y, width, height. Drawn before everything else.
pub(crate) fn flat(m: &mut Pixmap, [x, y, w, h]: [i32; 4], rgb: u32, alpha: u8) {
    let c = ColorU8::from_rgba((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha).premultiply();
    let wide = m.width() as i32;
    let (from, to) = (x.clamp(0, wide), (x + w).clamp(0, wide));
    for r in y.max(0)..(y + h).min(m.height() as i32) { m.pixels_mut()[(r * wide + from) as usize..(r * wide + to) as usize].fill(c); }
}
/// The picture between the top and the ground. `up` is the value at the top; `marks` are the places of the times.
pub fn draw(d: &Drawn, points: &[Point], step: f64, v: &View, up: f64, marks: &[f32], c: Colours, hair: u32) -> Image {
    let (pw, ph) = (((v.w * v.scale).round() as u32).max(1), ((v.h * v.scale).round() as u32).max(1));
    let mut m = Pixmap::new(pw, ph).expect("a size above zero");
    let (by, base, one) = (Transform::from_scale(v.scale, v.scale), v.h - 1.0, 1.0 / v.scale);
    let bar = |m: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, rgb: u32, alpha: u8| flat(m, [x, y, w, h].map(|n| (n * v.scale).round() as i32), rgb, alpha);
    // While nobody was at the computer.
    let mut away = None;
    for p in points.iter().copied().chain([Point { ts: v.b, ..Default::default() }]) {
        if p.idle && away.is_none() { away = Some(p.ts); } else if !p.idle { if let Some(from) = away.take() { let x = v.x(from).max(0.0); bar(&mut m, x, 0.0, (v.x(p.ts) - x).max(0.0), base, hair, 90); } }
    }
    for x in marks { bar(&mut m, *x, 0.0, one, base, hair, 255); }
    let per = (v.h - 1.0) as f64 / up;
    match &d.how {
        How::Line => {
            for y in [0.0, v.h / 2.0] { bar(&mut m, 0.0, y, v.w, one, hair, 255); }
            let parts: Vec<_> = whole(points, step).collect();
            lines(&mut m, &parts, |p, q| (v.x(p.ts), base - (q * per) as f32), base, 1.6, c, shift(v), 0x2e, by);
        }
        How::Bars { secs, all } => {
            for y in [0.0, v.h / 2.0] { bar(&mut m, 0.0, y, v.w, one, hair, 255); }
            let full = (secs / (v.b - v.a) * v.w as f64) as f32;
            let high = |q: f64| if q < 1.0 { 0.0 } else { ((q * per) as f32).max(1.5) };
            for (k, o) in all {
                let (x, mut y) = (v.x(*k as f64 * secs) + full * 0.17, base);
                if x + full < 0.0 || x > v.w { continue; }
                for (t, colour) in [(high(o[0]), c.rx), (high(o[1]), c.tx)] {
                    if t <= 0.0 { continue; }
                    // On whole pixels, so every bar has sharp sides; only its four corners are taken off.
                    let [l, u, r, g] = [x, y - t, x + full * 0.66, y].map(|n| (n * v.scale).round() as i32);
                    let round = i32::from(r - l > 3 && g - u > 3);
                    flat(&mut m, [l + round, u, r - l - 2 * round, g - u], colour, 255);
                    flat(&mut m, [l, u + round, r - l, g - u - 2 * round], colour, 255);
                    y -= t + 1.0;
                }
            }
        }
        How::Dots { secs, all } => {
            let s = (DOT * v.scale).round().max(3.0) as usize;
            let rows = ph as usize / s;
            let part = |q: f64| if q < 1.0 { 0 } else { ((q / up * rows as f64).round() as usize).max(1) };
            let [rx, tx, off] = [c.rx, c.tx, c.grid].map(|c| stamp(s, c, 255));
            let [rx2, tx2] = [c.rx, c.tx].map(|c| stamp(s, c, 0x66));
            let first = (v.a / secs).floor() as i64;
            let left = (v.x(first as f64 * secs) * v.scale).round() as i32;
            for k in 0..=(pw as usize / s + 1) {
                let o = all.get(&(first + k as i64));
                let (a, b, peak, shade) = o.map_or((0, 0, 0, &rx2), |o| (part(o[1] / o[0]), part(o[2] / o[0]), part(o[5]), if o[3] >= o[4] { &rx2 } else { &tx2 }));
                for r in 0..rows { put(&mut m, if r < a { &rx } else if r < a + b { &tx } else if r < peak { shade } else { &off }, s, left + (k * s) as i32, ph as i32 - ((r + 1) * s) as i32); }
            }
        }
    }
    image(&m)
}
/// All of the time in one strip.
pub fn strip(points: &[Point], step: f64, v: &View, c: Colours) -> Image {
    let mut m = Pixmap::new(((v.w * v.scale).round() as u32).max(1), ((v.h * v.scale).round() as u32).max(1)).expect("a size above zero");
    let most = points.iter().map(|p| p.rx.max(p.tx)).fold(1024.0, f64::max);
    let from = points.partition_point(|p| p.ts < v.a);
    let parts: Vec<_> = whole(&points[from..], step).collect();
    lines(&mut m, &parts, |p, q| (v.x(p.ts), v.h - (q / most) as f32 * (v.h - 4.0)), v.h, 1.2, c, 0.0, 0x38, Transform::from_scale(v.scale, v.scale));
    image(&m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn axis_ends_near_the_top() {
        for v in [3.0, 900.0, 1500.0, 2.2e6, 9.9e8] { let t = top(v); assert!(t >= v * 1.049 && t <= v * 1.27, "{v} {t}"); }
        assert_eq!((every(300.0, 16.0), every(86400.0, 16.0), every(2.6e6, 5.0)), (30, 10800, 604800));
    }
    #[test]
    fn dates_fit_beside_each_other() {
        let (b, day) = (1798617600.0, 86400.0); // 30 Dec 2026, 08:00
        for w in [300.0, 700.0, 1200.0, 1838.0, 3400.0] { for span in [300.0, 3600.0, 10800.0, day, 4.0 * day, 7.0 * day, 30.0 * day, 100.0 * day, 365.0 * day] {
            let l = dates(b - span, b, w, 21600); assert!(!l.is_empty(), "{w} {span}");
            for p in l.windows(2) { let apart = (p[1].0 - p[0].0) / span * w as f64; assert!(apart > 70.0, "{w} {span} {apart} {p:?}"); }
            assert!((b - l[l.len() - 1].0) / span < 0.6, "{w} {span} {l:?}"); // up to the end, not only half of it
        } }
        let l = dates(b - 365.0 * day, b, 1838.0, 0); assert_eq!((l.len(), l[0].1.as_str(), l[11].1.as_str()), (12, "1 Jan", "1 Dec"));
        assert!(dates(b - 2.0 * day, b, 900.0, 0).iter().any(|d| d.1 == "29 Dec") && dates(b - 2.0 * day, b, 900.0, 0).iter().any(|d| d.1 == "12:00"));
    }
    #[test]
    fn stacked_reaches_higher_than_overlapped() {
        let p: Vec<_> = (0..600).map(|i| Point { ts: 1.8e9 + i as f64 / 2.0, rx: 3e6, tx: 1e6, idle: false }).collect();
        let v = View { a: 1.8e9, b: 1.8e9 + 300.0, w: 900.0, h: 200.0, scale: 1.5 };
        let c = Colours { rx: 0x3f93f0, tx: 0xd9801f, line: 0x454545, grid: 0x2e2e2e, ..Default::default() };
        for (kind, most) in [(Kind::Line, 3e6), (Kind::Bars, 4e6), (Kind::Dots, 4e6)] {
            let d = prepare(&p, 0.5, &v, kind);
            assert_eq!(d.most, most);
            let i = draw(&d, &p, 0.5, &v, top(d.most), &[30.0], c, 0x2d2d2d);
            assert_eq!((i.size().width, i.size().height), (1350, 300));
            // A good part of it has the colour of what was received.
            let blue = i.to_rgba8_premultiplied().unwrap().as_slice().iter().filter(|p| p.b > 40 && p.b > p.r + 20).count();
            assert!(blue > 50_000, "{kind:?} {blue}");
        }
        // Without a single point nothing falls over.
        for kind in [Kind::Line, Kind::Bars, Kind::Dots] { draw(&prepare(&[], 5.0, &v, kind), &[], 5.0, &v, 1024.0, &[], c, 0); }
        strip(&[], 5.0, &v, c);
    }
}
