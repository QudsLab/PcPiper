// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Charts as pictures. They look the same with every way of drawing and on every system.
use crate::look::Colours;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use tiny_skia::*;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Kind { #[default] Bars, Dots, Line }
impl Kind { pub fn of(name: &str) -> Kind { match name { "dots" => Kind::Dots, "line" => Kind::Line, _ => Kind::Bars } } }

/// The highest rates of each of `n` equal parts of the time before `to`.
pub fn parts(points: impl IntoIterator<Item = (f64, f64, f64)>, to: f64, span: f64, n: usize) -> Vec<[f64; 2]> {
    let mut out = vec![[0.0f64; 2]; n];
    for (ts, rx, tx) in points {
        let i = ((ts - to + span) / span * n as f64).floor();
        if i >= 0.0 && (i as usize) < n { let o = &mut out[i as usize]; *o = [o[0].max(rx), o[1].max(tx)]; }
    }
    out
}

pub(crate) fn paint(rgb: u32, alpha: u8) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha);
    p
}
/// Which line of a chart is drawn, and where: `i` is 0 for received and 1 for sent.
/// `high`: the upper edge and the ground. `each`: how many points one colour takes. `shift`: how far the time has gone, in points.
pub(crate) struct Pen { pub c: Colours, pub i: usize, pub wide: f32, pub high: (f32, f32), pub each: f32, pub shift: f64 }
impl Pen {
    /// One colour, or many: by the height, or along the time and a little by the height, the way light runs over metal.
    /// `pale`: mixed with so much white. `off`: moved along by so many colours.
    fn ink(&self, alpha: u8, pale: f32, off: f32) -> Paint<'static> {
        let mut p = paint([self.c.rx, self.c.tx][self.i], alpha);
        let Some(ramp) = self.c.fx.ramps.map(|r| r[self.i]) else { return p };
        // Folds of a mirror are not even: some colours are wide, others only a flash.
        const FOLDS: [f32; 7] = [1.5, 0.45, 1.2, 0.7, 0.35, 1.7, 0.6];
        let last: f32 = (0..ramp.len() - 1).map(|n| FOLDS[n % 7]).sum(); let mut at = 0.0;
        let stops = ramp.iter().enumerate().map(|(n, c)| {
            let [r, g, b] = [16, 8, 0].map(|s| { let v = (c >> s & 255) as f32; (v + (255.0 - v) * pale) as u8 });
            let s = GradientStop::new(at / last, Color::from_rgba8(r, g, b, alpha)); at += FOLDS[n % 7]; s
        }).collect();
        let (from, to, mode) = if self.c.fx.along {
            let long = self.each * last; let x = off * self.each - self.turned(long);
            (Point::from_xy(x, self.high.1), Point::from_xy(x + long * 0.8, self.high.1 - long * 0.4), SpreadMode::Reflect)
        } else { (Point::from_xy(0.0, self.high.1), Point::from_xy(0.0, self.high.0), SpreadMode::Pad) };
        if let Some(s) = LinearGradient::new(from, to, stops, mode, Transform::identity()) { p.shader = s; }
        p
    }
    /// The colours come back after both ways; measured along the ground, where the slope of the line of colours makes that a full `long`.
    fn turned(&self, long: f32) -> f32 { self.shift.rem_euclid(long as f64 * 2.0) as f32 }
    /// The area under a line of one colour. Under many colours it would only be mud, so there is none.
    pub fn fill(&self, m: &mut Pixmap, p: &Path, alpha: u8, by: Transform) { if self.c.fx.ramps.is_none() { m.fill_path(p, &self.ink(alpha, 0.0, 0.0), FillRule::Winding, by, None); } }
    pub fn draw(&self, m: &mut Pixmap, p: &Path, by: Transform) {
        let mut line = |wide: f32, ink: Paint, by: Transform| m.stroke_path(p, &ink, &Stroke { width: wide, line_join: LineJoin::Round, line_cap: LineCap::Round, ..Default::default() }, by, None);
        let thick = [0.65, 1.0, 1.7][(self.c.fx.thick + 1) as usize];
        if self.c.fx.ramps.is_none() { return line(self.wide * thick, self.ink(255, 0.0, 0.0), by); }
        // A round bar of metal: the colours on its sides, and along its upper half the light, which mirrors other colours.
        let wide = self.wide * thick * [2.0, 1.35][self.i];
        line(wide, self.ink(255, 0.0, 0.0), by);
        if wide > 2.0 { line(wide * 0.26, self.ink(230, 0.5, 1.3), by.pre_translate(0.0, -wide * 0.16)); }
    }
}
/// Received and sent from the same ground: lines lie over each other, bars and dots stand on each other.
/// `size` is in points, `scale` is how many pixels of the screen one of them has.
pub fn wave(v: &[[f64; 2]], size: (f32, f32), scale: f32, kind: Kind, c: Colours) -> Image {
    let (pw, ph) = (((size.0 * scale).round() as u32).max(1), ((size.1 * scale).round() as u32).max(1));
    let mut m = Pixmap::new(pw, ph).expect("a size above zero");
    if kind == Kind::Dots { grid(&mut m, v, scale, c, 1.0); return image(&m); }
    let (w, by) = (pw as f32 / scale, Transform::from_scale(scale, scale));
    let base = (ph as f32 - 1.0) / scale; // one pixel for the ground
    if let Some(r) = Rect::from_xywh(0.0, base, w, 1.0 / scale) { m.fill_rect(r, &paint(c.line, 255), by, None); }
    let most = v.iter().map(|p| if kind == Kind::Line { p[0].max(p[1]) } else { p[0] + p[1] }).fold(1.0, f64::max);
    let high = |q: f64| if q > 0.0 { ((q / most) as f32 * (base - 2.0)).max(1.5) } else { 0.0 };
    if kind == Kind::Line {
        if v.len() < 2 { return image(&m); }
        let lines = [0, 1].map(|i| {
            let mut b = PathBuilder::new();
            for (k, p) in v.iter().enumerate() { let (x, y) = (k as f32 / (v.len() - 1) as f32 * w, base - high(p[i])); if k == 0 { b.move_to(x, y) } else { b.line_to(x, y) } }
            b
        });
        // Both areas first, so neither covers the line of the other.
        for (i, b) in lines.iter().enumerate() {
            let mut area = b.clone(); area.line_to(w, base); area.line_to(0.0, base); area.close();
            if let Some(p) = area.finish() { Pen { c, i, wide: 1.3, high: (2.0, base), each: 8.0, shift: 0.0 }.fill(&mut m, &p, 0x38, by); }
        }
        for (i, b) in lines.into_iter().enumerate() { if let Some(p) = b.finish() { Pen { c, i, wide: 1.3, high: (2.0, base), each: 8.0, shift: 0.0 }.draw(&mut m, &p, by); } }
        return image(&m);
    }
    let step = w / v.len().max(1) as f32;
    let wide = (step * 0.62).min(5.0).max(1.5);
    let inks = inks(c); let mut bars: Vec<PathBuilder> = inks.iter().map(|_| PathBuilder::new()).collect(); let n = inks.len() / 2;
    for (k, p) in v.iter().enumerate() {
        let mut y = base;
        for i in [0, 1] { let tall = high(p[i]); if tall > 0.0 { rounded(&mut bars[i * n + k % n], k as f32 * step + (step - wide) / 2.0, y - tall, wide, tall, (wide / 2.0).min(1.5)); y -= tall + 1.0; } }
    }
    for (b, colour) in bars.into_iter().zip(inks) { if let Some(p) = b.finish() { m.fill_path(&p, &paint(colour, 255), FillRule::Winding, by, None); } }
    image(&m)
}
/// A box on whole pixels: thin ones stay sharp.
pub(crate) fn flat(m: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, rgb: u32, alpha: u8) { crate::graph::flat(m, [x, y, w, h].map(|v| v.round() as i32), rgb, alpha); }
pub(crate) fn image(m: &Pixmap) -> Image { Image::from_rgba8_premultiplied(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(m.data(), m.width(), m.height())) }
/// Every place has its dot, and those of the traffic are lit: received at the bottom, sent on top of it.
/// The same dots, but the scale is told, so what is there already stays as high as it is while more comes.
pub fn dots(v: &[[f64; 2]], size: (f32, f32), scale: f32, most: f64, c: Colours) -> Image { let mut m = Pixmap::new(((size.0 * scale).round() as u32).max(1), ((size.1 * scale).round() as u32).max(1)).expect("a size above zero"); grid(&mut m, v, scale, c, most); image(&m) }
fn grid(m: &mut Pixmap, v: &[[f64; 2]], scale: f32, c: Colours, least: f64) {
    let s = (4.0 * scale).round().max(3.0); // whole pixels, so all dots look the same
    let (n, rows) = ((m.width() as f32 / s) as usize, (m.height() as f32 / s) as usize);
    let (left, most) = ((m.width() as f32 - n as f32 * s) / 2.0, v.iter().map(|p| p[0] + p[1]).fold(least, f64::max));
    let lit = |q: f64| if q > 0.0 { ((q / most * rows as f64).round() as usize).max(1) } else { 0 };
    let mut inks = inks(c); let many = inks.len() / 2; inks.push(c.grid); let mut dots: Vec<PathBuilder> = inks.iter().map(|_| PathBuilder::new()).collect();
    for k in 0..n {
        let [a, b] = v.get(k * v.len() / n).map_or([0, 0], |p| p.map(lit));
        for r in 0..rows { dots[if r < a { k % many } else if r < a + b { many + k % many } else { 2 * many }].push_circle(left + (k as f32 + 0.5) * s, m.height() as f32 - (r as f32 + 0.5) * s, s * 0.3); }
    }
    for (b, colour) in dots.into_iter().zip(inks) { if let Some(p) = b.finish() { m.fill_path(&p, &paint(colour, 255), FillRule::Winding, Transform::identity(), None); } }
}
/// The colours of bars and dots: those of received, then as many of sent.
fn inks(c: Colours) -> Vec<u32> { match c.fx.ramps.filter(|_| c.fx.many) { Some(r) => r.iter().flat_map(|l| l.iter().skip(1).take(3).copied()).collect(), None => vec![c.rx, c.tx] } }
fn rounded(b: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.min(h / 2.0);
    b.move_to(x + r, y); b.line_to(x + w - r, y); b.quad_to(x + w, y, x + w, y + r); b.line_to(x + w, y + h - r); b.quad_to(x + w, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h); b.quad_to(x, y + h, x, y + h - r); b.line_to(x, y + r); b.quad_to(x, y, x + r, y); b.close();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_the_highest() {
        let p = parts([(40.5, 1.0, 0.0), (41.0, 5.0, 2.0), (99.9, 7.0, 0.0), (100.0, 9.0, 0.0), (3.0, 9.0, 9.0)], 100.0, 60.0, 30);
        assert_eq!((p[0], p[29], p[10]), ([5.0, 2.0], [7.0, 0.0], [0.0, 0.0]));
    }
    #[test]
    fn draws_every_kind() {
        let c = Colours { rx: 0x3f93f0, tx: 0xd9801f, line: 0x454545, grid: 0x2e2e2e, ..Default::default() };
        for kind in [Kind::Bars, Kind::Dots, Kind::Line] {
            let i = wave(&[[4.0, 1.0]; 30], (227.0, 30.0), 1.5, kind, c);
            assert_eq!((i.size().width, i.size().height), (341, 45));
            let b = i.to_rgba8_premultiplied().unwrap();
            let has = |blue: bool| b.as_slice().iter().any(|p| p.a == 255 && if blue { p.b as i32 > p.r as i32 + 60 } else { p.r as i32 > p.b as i32 + 60 });
            assert!(has(true) && has(false), "{kind:?}");
        }
        // Many colours leave no stray pixel beside the line.
        let many = crate::look::colours("black", "holo", "").1;
        for n in 0..40 {
            let v: Vec<_> = (0..13).map(|i| [((i * (n + 3)) % 11) as f64, ((i * 5 + n) % 7) as f64]).collect();
            let i = wave(&v, (75.0, 37.0), 1.0, Kind::Line, many); let b = i.to_rgba8_premultiplied().unwrap();
            let (w, p) = (b.width() as usize, b.as_slice());
            for k in w..p.len() - w { if p[k].a > 150 { assert!([k - 1, k + 1, k - w, k + w].iter().any(|o| p[*o].a > 60), "{n}: {:?} at {} {}", p[k], k % w, k / w); } }
        }
        wave(&[], (227.0, 30.0), 1.0, Kind::Line, c);
    }
}
