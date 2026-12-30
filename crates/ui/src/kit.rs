// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The parts all pages are made of: buttons, switches, small charts, pictures of programs and countries.
use crate::{chart::{self, Kind}, lands, scene::*, text::*};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{cell::RefCell, collections::HashMap};
use tiny_skia::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Plain, Main, /** It lets something go on that stands still. */ Red, /** Yes, and it helps. */ Good, Off }

thread_local! { static ART: RefCell<HashMap<String, Option<Image>>> = Default::default(); }
/// Flags, logos and pictures of files: one line that says where each is, then all of them.
pub fn art_bytes(name: &str) -> Option<&'static [u8]> {
    const ART: &[u8] = include_bytes!("../../../app/ui/art.pack");
    static AT: std::sync::OnceLock<(usize, HashMap<String, (usize, usize)>)> = std::sync::OnceLock::new();
    let (from, at) = AT.get_or_init(|| { let n = ART.iter().position(|b| *b == b'\n').unwrap_or(0); (n + 1, serde_json::from_slice(&ART[..n]).unwrap_or_default()) });
    let (start, len) = at.get(name)?;
    ART.get(from + start..from + start + len)
}
pub fn decode(data: &[u8]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let m = Pixmap::decode_png(data).ok()?;
    let b: Vec<u8> = m.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    Some(SharedPixelBuffer::clone_from_slice(&b, m.width(), m.height()))
}
/// A picture of the mushroom by its number, and whether left and right are changed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step(pub usize, pub bool);
const JUMP: usize = 48; const LOOK: usize = 24; /** Sixty a second: it stands, turns round, hops to the other side and stands. */ const WAY: usize = 152;
/// Where the pictures begin, and where each one is and how long.
fn pack() -> &'static (&'static [u8], Vec<(usize, usize)>) {
    static ALL: std::sync::OnceLock<(&'static [u8], Vec<(usize, usize)>)> = std::sync::OnceLock::new();
    ALL.get_or_init(|| { let d: &'static [u8] = include_bytes!("../icons/logo.bin"); let end = d.iter().position(|b| *b == b'\n').unwrap_or(0); let (mut at, mut l) = (0, Vec::<(usize, usize)>::new()); for n in std::str::from_utf8(&d[..end]).unwrap_or("").split(' ').filter_map(|n| n.parse::<usize>().ok()) { if n == 0 { l.extend(l.last().copied()); } else { l.push((at, n)); at += n; } } (&d[end + 1..], l) })
}
/// The number of the picture that is seen `secs` after the first, and how long until the next one. A picture that is due comes at once, so none is late because the one before was.
pub fn film(secs: f64, each: f64) -> (usize, f64) { let n = (secs.max(0.0) * each + 1e-6).floor(); (n as usize, ((n + 1.0) / each - secs).clamp(0.001, 1.0 / each)) }
/// `n` counts thirtieths of a second. None: it is over.
pub fn jump(n: usize) -> Option<Step> { (n < JUMP).then_some(Step(n, false)) }
fn look_round(n: usize) -> Option<Step> { const WAIT: usize = 24; let i = if n < LOOK { n } else if n < LOOK + WAIT { LOOK - 1 } else if n < 2 * LOOK + WAIT { 2 * LOOK + WAIT - 1 - n } else { return None }; Some(Step(JUMP + i, false)) }
/// There, and back with left and right changed: it ends where it began.
fn walk(n: usize) -> Step { let n = n % (2 * WAY); Step(JUMP + LOOK + n % WAY, n >= WAY) }
/// The mushroom as high as it is shown, so nothing is made smaller again on the way to the screen.
pub fn mushroom(step: Step, size: u32) -> Image {
    let (d, l) = pack(); let Some((from, n)) = l.get(step.0) else { return Image::default() }; let Ok(p) = image::load_from_memory(&d[*from..from + n]) else { return Image::default() };
    // The colours are above, and below them how much is seen.
    let p = p.to_rgb8(); let (w, h) = (p.width(), p.height() / 2); let mut o = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    for (i, c) in o.make_mut_slice().iter_mut().enumerate() { let (x, y) = (i as u32 % w, i as u32 / w); let x = if step.1 { w - 1 - x } else { x }; let q = p.get_pixel(x, y).0; let a = p.get_pixel(x, y + h).0[1]; *c = Rgba8Pixel::new(q[0], q[1], q[2], if a < 6 { 0 } else if a > 249 { 255 } else { a }); }
    shrink(&o, (size * w + h / 2) / h, size)
}
/// The rim of a shining button, with its light around and inside. `turn`: how far the colours went round, from 0 to 1.
fn rim(size: (f32, f32), out: f32, k: f32, turn: f32, dark: bool) -> Image {
    // Polished steel: bright streaks between grey and deep shade, no colours.
    const DARK: [u32; 12] = [0xffffff, 0xd4d6da, 0x7c7f85, 0x34363a, 0x9da0a6, 0xf6f7f9, 0xffffff, 0xaeb1b7, 0x4a4d52, 0x26282b, 0x8c8f95, 0xe4e6ea];
    const LIGHT: [u32; 12] = [0xf4f5f7, 0xa8abb1, 0x55585e, 0x1c1e21, 0x6a6d73, 0xc4c7cc, 0xffffff, 0x8a8d93, 0x303338, 0x141618, 0x5e6167, 0xb4b7bd]; let ramp = if dark { DARK } else { LIGHT }; let (w, h) = (size.0 + 2.0 * out, size.1 + 2.0 * out); let (pw, ph) = ((w * k).round().max(1.0) as u32, (h * k).round().max(1.0) as u32); let mut o = SharedPixelBuffer::<Rgba8Pixel>::new(pw, ph); let round = size.1 / 2.0;
    for (i, p) in o.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (((i as u32 % pw) as f32 + 0.5) / k - w / 2.0, ((i as u32 / pw) as f32 + 0.5) / k - h / 2.0); let side = (size.0 / 2.0 - round).max(0.0); let far = (x.abs() - side).max(0.0).hypot(y) - round;
        let line = (1.9 - (far + 1.2).abs()).clamp(0.0, 1.0); let glow = if far > 0.0 { 0.50 * (-far / 4.6).exp() * (1.0 - far / out).clamp(0.0, 1.0) } else { 0.16 * (far / 5.0).exp() }; let here = 0.45 + 0.55 * (((x / w - turn) * std::f32::consts::TAU).cos() * 0.5 + 0.5); let a = line.max(glow * here);
        // Round the button at an even pace, so the colours do not hurry past its ends.
        let long = 4.0 * side + std::f32::consts::TAU * round; let way = if x.abs() <= side { if y < 0.0 { x + side } else { 3.0 * side + std::f32::consts::PI * round - x } } else if x > 0.0 { 2.0 * side + (y.atan2(x - side) + std::f32::consts::FRAC_PI_2) * round } else { let a = (-y).atan2(-(x + side)); 4.0 * side + std::f32::consts::PI * round + (a + std::f32::consts::FRAC_PI_2) * round };
        let at = (way / long + 1.0 - turn).rem_euclid(1.0) * ramp.len() as f32; let (c, d, f) = (ramp[at as usize % ramp.len()], ramp[(at as usize + 1) % ramp.len()], at.fract()); let mix = |s: u32| { let v = (c >> s & 255) as f32 * (1.0 - f) + (d >> s & 255) as f32 * f; let shine = if dark { 236.0 } else { 70.0 }; (v * line + shine * (1.0 - line)) as u8 };
        *p = Rgba8Pixel::new(mix(16), mix(8), mix(0), (a * 255.0) as u8);
    }
    Image::from_rgba8(o)
}
pub fn art(name: &str) -> Option<Image> {
    ART.with(|a| a.borrow_mut().entry(name.into()).or_insert_with(|| { let b = art_bytes(name)?; if name.ends_with(".svg") { Image::load_from_svg_data(b).ok() } else { decode(b).map(Image::from_rgba8) } }).clone())
}

/// Smaller, with every point of it counted: Slint would leave some out.
fn shrink(b: &SharedPixelBuffer<Rgba8Pixel>, w: u32, h: u32) -> Image {
    let (bw, bh, s) = (b.width(), b.height(), b.as_slice()); let mut o = SharedPixelBuffer::<Rgba8Pixel>::new(w.max(1), h.max(1)); let (fx, fy) = (bw as f32 / w.max(1) as f32, bh as f32 / h.max(1) as f32);
    for (i, p) in o.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i as u32 % w.max(1)) as f32 * fx, (i as u32 / w.max(1)) as f32 * fy); let mut a = [0f32; 5];
        for yy in y as u32..((y + fy).ceil() as u32).min(bh) { for xx in x as u32..((x + fx).ceil() as u32).min(bw) { let c = s[(yy * bw + xx) as usize]; let v = c.a as f32 * ((x + fx).min(xx as f32 + 1.0) - x.max(xx as f32)) * ((y + fy).min(yy as f32 + 1.0) - y.max(yy as f32)); a[0] += c.r as f32 * v; a[1] += c.g as f32 * v; a[2] += c.b as f32 * v; a[3] += v; } }
        let m = a[3].max(1e-6); *p = Rgba8Pixel::new((a[0] / m) as u8, (a[1] / m) as u8, (a[2] / m) as u8, (a[3] / (fx * fy)).min(255.0) as u8);
    }
    Image::from_rgba8(o)
}

/// Every country has a colour of its own, the same everywhere.
pub fn land_colour(c: &str, t: &Tones) -> u32 {
    const HUES: [(&str, f64); 32] = [("US", 214.0), ("DE", 47.0), ("NL", 24.0), ("GB", 232.0), ("FR", 222.0), ("SE", 54.0), ("IN", 30.0), ("JP", 350.0), ("SG", 4.0), ("BD", 152.0), ("CN", 0.0), ("IE", 140.0), ("BR", 128.0), ("RU", 200.0), ("CA", 8.0), ("AU", 245.0), ("KR", 262.0), ("FI", 194.0), ("CH", 358.0), ("HK", 335.0), ("PL", 342.0), ("ES", 40.0), ("IT", 146.0), ("NO", 208.0), ("TR", 356.0), ("AE", 158.0), ("PK", 135.0), ("ID", 12.0), ("MY", 60.0), ("ZA", 168.0), ("MX", 142.0), ("UA", 50.0)];
    let b = c.as_bytes(); if b.len() != 2 { return t.soft; }
    let n = (b[0] as f64 - 65.0) * 26.0 + b[1] as f64 - 65.0;
    if t.bare { let l = if t.dark { 0.42 + n.rem_euclid(7.0) * 0.07 } else { 0.28 + n.rem_euclid(7.0) * 0.06 }; return 0xff00_0000 | crate::look::hsl(0.0, 0.0, l as f32); }
    let hue = HUES.iter().find(|h| h.0 == c).map_or((n * 137.5).rem_euclid(360.0), |h| h.1);
    let (s, l) = (0.62 + n.rem_euclid(3.0) * 0.07, if t.dark { 0.6 } else { 0.42 } + n.rem_euclid(2.0) * 0.04);
    let a = s * f64::min(l, 1.0 - l);
    let f = |m: f64| { let q = (m + hue / 30.0) % 12.0; (255.0 * (l - a * (q - 3.0).min(9.0 - q).clamp(-1.0, 1.0))).round() as u32 };
    0xff00_0000 | f(0.0) << 16 | f(8.0) << 8 | f(4.0)
}
pub const PROTOS: [(&str, usize); 5] = [("HTTPS", 1), ("HTTP/3", 3), ("HTTP", 2), ("DNS", 4), ("Other", 0)];
pub fn proto(port: u16, udp: bool) -> usize { match (port, udp) { (443, false) => 0, (443, true) => 1, (80, _) => 2, (53 | 853, _) => 3, _ => 4 } }

fn stamp_of(v: impl Iterator<Item = f64>, more: impl std::hash::Hash) -> u64 { id("", (v.map(|v| v.to_bits()).collect::<Vec<_>>(), more)) }

impl Ui {
    /// Frosted glass on the ground of the window.
    pub fn panel(&mut self, at: R) {
        // Of a panel that is scrolled only the part inside its list covers the ground.
        let b = self.at().0.both(&at); if b.w * b.h > self.hole.w * self.hole.h { self.hole = b; }
        self.push(Piece { r: at, frost: true, ..Default::default() }); }
    /// Frosted glass over a page: the page itself is blurred behind it. Without a picture of the page it lets nothing through.
    pub fn sheet(&mut self, at: R) {
        let t = self.t; self.sheets += 1; let edge = t.edge(); let key = self.back_key();
        match self.back.take() { Some(b) if b.key == key => { let p = self.kept(id("sheet glass", self.sheets), id("", ([at.x, at.y, at.w, at.h].map(|v| (v * 4.0) as i32), b.n)), |k| b.glass(at, &t, k)); self.back = Some(b); self.picture(at, p, true, 0); } b => { self.back = b; self.rect(at, t.panel, 0, 12.0); } }
        self.rect(at, 0, edge, 12.0);
    }
    /// Something asks for all attention: what lies behind it goes soft.
    pub fn veil(&mut self) {
        let t = self.t; let all = r(0.0, 0.0, self.size.0, self.size.1); self.sheets += 1; self.veiled = true; let key = self.back_key();
        match self.back.take() { Some(b) if b.key == key => { let p = self.kept(id("veil", 0), b.n, |k| b.veil(&t, k)); self.back = Some(b); self.picture(all.inset(-4.0, -4.0), p, false, 0); } b => { self.back = b; self.rect(all, if t.dark { 0x8000_0000 } else { 0x3800_0000 }, 0, 0.0); } }
    }
    pub fn line(&mut self, x: f32, y: f32, w: f32) { let c = self.t.hair; self.rect(r(x, y, w, 1.0), c, 0, 0.0); }
    pub fn dot(&mut self, x: f32, y: f32, size: f32, c: u32) { self.rect(r(x - size / 2.0, y - size / 2.0, size, size), c, 0, size / 2.0); }
    pub fn title(&mut self, at: R, text: &str, count: &str) { let t = self.t; self.text(at, text, 14.0, t.ink, B, AL); let w = wide(text, 14.0, B); self.text(r(at.x + w + 9.0, at.y, 200.0, at.h), count, 13.0, t.soft, N, AL); }

    // ---------- buttons
    pub fn press_width(text: &str, sign: &str) -> f32 { (wide(text, 14.0, B) + if sign.is_empty() { 28.0 } else if text.is_empty() { 32.0 } else { 50.0 }).ceil() }
    pub fn press(&mut self, key: Id, at: R, text: &str, sign: &str, how: How) -> bool {
        let t = self.t;
        let (fill, over, ink) = match how { How::Plain => (0, t.raise, t.ink), How::Main => t.main(), How::Red => (0xffc42b3a, 0xffd5394a, 0xffffffff), How::Good => (0xff17854a, 0xff1b9655, 0xffffffff), How::Off => (0, 0, t.faint) };
        if matches!(how, How::Plain | How::Off) { self.rect(at, 0, t.hair2, 8.0); }
        let hit = if how == How::Off { Touch::default() } else { self.spot(key, at, if text.is_empty() { sign } else { text }, 8.0, fill, over) };
        if how == How::Main && t.dark && t.bare { self.rect(at, 0, thin(t.ink, 0.28), 8.0); }
        let w = wide(text, 14.0, B); let mut x = at.x + (at.w - w - if sign.is_empty() { 0.0 } else if text.is_empty() { 14.0 } else { 22.0 }) / 2.0;
        if !sign.is_empty() { self.sign(sign, x.round(), (at.mid() - 7.0).round(), 14.0, ink); x += 22.0; }
        self.text(r(x, at.y, w + 6.0, at.h), text, 14.0, ink, B, AL);
        hit.click
    }
    /// Cuts its place from the right end of a bar.
    pub fn press_r(&mut self, key: Id, bar: &mut R, text: &str, sign: &str, how: How) -> bool { let c = bar.cut_right(Ui::press_width(text, sign)); bar.cut_right(10.0); self.press(key, r(c.x, c.mid() - 16.0, c.w, 32.0), text, sign, how) }
    pub fn press_l(&mut self, key: Id, bar: &mut R, text: &str, sign: &str, how: How) -> bool { let c = bar.cut_left(Ui::press_width(text, sign)); bar.cut_left(10.0); self.press(key, r(c.x, c.mid() - 16.0, c.w, 32.0), text, sign, how) }
    /// Words that can be pressed.
    pub fn link(&mut self, key: Id, x: f32, y: f32, text: &str) -> bool { let t = self.t; let at = r(x, y, wide(text, 13.0, W) + 2.0, 20.0); let hit = self.spot(key, at, text, 3.0, 0, 0); self.word(r(at.x, at.y, at.w + 4.0, at.h), text, 13.0, if hit.over { t.ink } else { t.soft }); self.rect(r(at.x, at.low() - 1.0, at.w, 1.0), t.hair2, 0, 0.0); hit.click }
    pub fn pick_width(options: &[&str]) -> f32 { options.iter().map(|o| (wide(o, 13.0, W) + 22.0).ceil() + 1.0).sum::<f32>() + 5.0 }
    /// One of a few.
    pub fn pick(&mut self, key: &str, x: f32, y: f32, options: &[&str], chosen: usize) -> Option<usize> {
        let t = self.t; let mut out = None; let me = id(key, "pick"); let (layer, first) = (*self.stack_top(), self.at().1.len()); if self.fades.other(me, chosen as u64, self.turn) { self.fades.picked = true; self.fades.chosen = Some(me); }
        self.rect(r(x, y, Ui::pick_width(options), 34.0), t.raise, t.hair, 9.0);
        // The colour goes over to the one that was chosen, so the eye sees what changed.
        let mut to = 3.0; for o in options.iter().take(chosen) { to += (wide(o, 13.0, W) + 22.0).ceil() + 1.0; } let mark = id(key, "mark");
        if let Some(o) = options.get(chosen) {
            let goal = (to, (wide(o, 13.0, W) + 22.0).ceil()); let (gx, gw, was) = self.glide.get(&mark).copied().unwrap_or((goal.0, goal.1, self.clock)); let f = 1.0 - (-(self.clock - was).clamp(0.0, 0.05) as f32 * 20.0).exp();
            let now = (gx + (goal.0 - gx) * f, gw + (goal.1 - gw) * f); let there = (now.0 - goal.0).abs() + (now.1 - goal.1).abs() < 0.6; let now = if there || !self.moves { goal } else { self.again(0.006); now }; self.glide.insert(mark, (now.0, now.1, self.clock)); self.rect(r(x + now.0, y + 3.0, now.1, 28.0), t.fill(), 0, 6.0);
        }
        let mut x = x + 3.0;
        for (i, o) in options.iter().enumerate() {
            let w = (wide(o, 13.0, W) + 22.0).ceil(); let at = r(x, y + 3.0, w, 28.0);
            let hit = self.spot_on(id(key, i), at, o, 6.0, 0, if i == chosen { 0 } else { t.chosen }, i == chosen);
            self.text(at, o, 13.0, if i == chosen { t.on_fill() } else if hit.over { t.ink } else { t.soft }, if i == chosen { B } else { W }, AC); if hit.click && i != chosen { out = Some(i); } x += w + 1.0;
        }
        if self.fades.chosen == Some(me) { let (at, l) = (self.layers[layer].0, &self.layers[layer].1[first..]); self.fades.lifted = l.iter().cloned().map(|mut p| { p.r.x += at.x; p.r.y += at.y; p }).collect(); }
        if let Some(i) = out { self.fades.known(me, i as u64, self.turn); self.fades.picked = true; self.fades.chosen = Some(me); }
        out
    }
    pub fn pick_r(&mut self, key: &str, bar: &mut R, options: &[&str], chosen: usize) -> Option<usize> { let c = bar.cut_right(Ui::pick_width(options)); bar.cut_right(10.0); self.pick(key, c.x, c.mid() - 17.0, options, chosen) }
    pub fn pick_l(&mut self, key: &str, bar: &mut R, options: &[&str], chosen: usize) -> Option<usize> { let c = bar.cut_left(Ui::pick_width(options)); bar.cut_left(10.0); self.pick(key, c.x, c.mid() - 17.0, options, chosen) }
    /// A place to look for something, in small letters.
    pub fn find_r(&mut self, key: Id, bar: &mut R, hint: &str, w: f32) -> String { let c = bar.cut_right(w.min(bar.w)); bar.cut_right(10.0); if c.w < 60.0 { return String::new(); } self.field(key, r(c.x, c.mid() - 17.0, c.w, 34.0), hint, false).trim().to_lowercase() }
    /// A small tick with a word beside it. How wide it is, and whether it was pressed.
    pub fn tick(&mut self, key: Id, x: f32, y: f32, on: bool, can: bool, say: &str) -> (f32, Touch) {
        let t = self.t; let w = wide(say, 12.5, W).ceil() + 24.0; let at = r(x, y, w, 24.0); let hit = if can { self.spot_on(key, r(x - 4.0, y, w + 8.0, 24.0), say, 6.0, 0, t.raise, on) } else { Touch::default() };
        let b = r(x, y + 5.0, 14.0, 14.0); let lit = on && can; self.rect(b, if lit { t.fill() } else { 0 }, if lit { t.fill() } else { t.hair2 }, 4.0); if lit { self.sign("check", b.x + 2.0, b.y + 2.0, 10.0, t.on_fill()); } self.word(r(at.x + 21.0, at.y, w, at.h), say, 12.5, if can { t.body } else { t.faint }); (w, hit)
    }
    pub fn toggle(&mut self, key: Id, right: f32, mid: f32, on: bool, can: bool, say: &str) -> bool {
        let t = self.t; let at = r(right - 38.0, mid - 11.0, 38.0, 22.0); let fill = if !can { t.raise } else if on { t.track() } else { t.hair2 };
        let click = if can { self.spot_on(key, at, say, 11.0, fill, fill, on).click } else { self.rect(at, fill, t.hair2, 11.0); false };
        self.rect(r(if on { at.x + 19.0 } else { at.x + 3.0 }, at.y + 3.0, 16.0, 16.0), if can { t.knob(on) } else { t.faint }, 0, 8.0); click
    }

    // ---------- numbers as lengths
    pub fn meter(&mut self, at: R, share: f64, c: u32) { let g = self.t.grid; self.rect(at, g, 0, at.h / 2.0); let w = (at.w as f64 * share.clamp(0.0, 1.0)) as f32; if w > 0.4 { self.rect(r(at.x, at.y, w.max(at.h.min(2.0)), at.h), c, 0, at.h / 2.0); } }
    /// A number on its way to where it belongs, so nothing jumps.
    pub fn eased(&mut self, key: Id, goal: f32) -> f32 { let (x, _, was) = self.glide.get(&key).copied().unwrap_or((goal, 0.0, self.clock)); let x = x + (goal - x) * (1.0 - (-(self.clock - was).clamp(0.0, 0.1) as f32 * 9.0).exp()); let x = if (goal - x).abs() < 0.003 || !self.moves { goal } else { self.again(0.006); x }; self.glide.insert(key, (x, 0.0, self.clock)); x }
    /// Received and sent, against the most of the list.
    pub fn two_bar(&mut self, at: R, rx: f64, tx: f64, most: f64, c: u32) { let t = self.t; let m = most.max(1.0); let a = (at.w as f64 * rx / m) as f32; let b = (at.w as f64 * tx / m) as f32; self.rect(at, t.grid, 0, 1.5); if a > 0.4 { self.rect(r(at.x, at.y, a, at.h), c, 0, 1.5); } if b > 2.4 { self.rect(r(at.x + a + 2.0, at.y, b - 2.0, at.h), t.tx, 0, 1.5); } }
    /// A length that can be drawn with the pointer. Gives back where it is held.
    pub fn slide(&mut self, key: Id, at: R, share: f64, can: bool, say: &str) -> Option<f64> {
        let t = self.t; let y = at.mid(); let bar = r(at.x + 8.0, y - 2.0, at.w - 16.0, 4.0); if !can { self.rect(bar, t.grid, 0, 2.0); return None; }
        let hit = self.hit_as(key, at, 2); let to = hit.held.then(|| (((self.mouse.0 - bar.x) / bar.w) as f64).clamp(0.0, 1.0)); let v = to.unwrap_or(share).clamp(0.0, 1.0); let _ = say;
        self.meter(bar, v, t.rx); let x = bar.x + bar.w * v as f32; self.rect(r(x - 7.0, y - 7.0, 14.0, 14.0), if hit.over || hit.held { t.ink } else { t.body }, t.panel, 7.0); to
    }
    /// A number between two small buttons.
    pub fn steps(&mut self, key: &str, right: f32, mid: f32, text: &str) -> i32 {
        let t = self.t; let mut out = 0; let w = 118.0; let at = r(right - w, mid - 15.0, w, 30.0); self.rect(at, 0, t.hair2, 8.0);
        for (i, (x, sign, say)) in [(at.x + 1.0, "min", "Less"), (at.right() - 29.0, "plus", "More")].into_iter().enumerate() { let b = r(x, at.y + 1.0, 28.0, 28.0); if self.spot(id(key, i), b, say, 7.0, 0, t.raise).click { out = i as i32 * 2 - 1; } self.sign(sign, b.x + 8.0, b.y + 8.0, 12.0, t.soft); }
        self.text(r(at.x + 28.0, at.y, w - 56.0, 30.0), text, 13.0, t.ink, N, AC); out
    }
    pub fn figure(&mut self, x: f32, y: f32, name: &str, value: &str, c: u32) -> f32 {
        let t = self.t; let d = if c != 0 { 14.0 } else { 0.0 }; if c != 0 { self.dot(x + 3.5, y + 10.0, 7.0, c); }
        self.word(r(x + d, y, 220.0, 19.0), name, 13.0, t.soft); self.text(r(x, y + 20.0, 260.0, 20.0), value, 15.0, if c != 0 { c } else { t.ink }, N, AL);
        (wide(name, 13.0, W) + d).max(wide(value, 15.0, N)).max(92.0)
    }
    /// A ring that shows how much of something is used, with the drawing of what it is inside.
    pub fn dial(&mut self, x: f32, y: f32, size: f32, sign: &str, share: Option<f64>) {
        let t = self.t; let v = share.map_or(-1, |s| (s * 200.0) as i32);
        let p = self.kept(id("dial", (sign, size as i32)), id("", (v, t.rx, t.bad, t.grid, (self.scale * 100.0) as i32)), |k| {
            let n = ((size * k) as u32).max(1); let mut m = Pixmap::new(n, n).unwrap(); let (c, w) = (size / 2.0, 3.0);
            let by = Transform::from_scale(k, k); let ring = Stroke { width: w, line_cap: LineCap::Round, ..Default::default() };
            if let Some(p) = PathBuilder::from_circle(c, c, c - w / 2.0) { m.stroke_path(&p, &chart::paint(t.grid & 0xff_ffff, 255), &ring, by, None); }
            if let Some(s) = share.map(|s| s.clamp(0.0, 1.0)).filter(|s| *s > 0.004) {
                let mut b = PathBuilder::new(); let steps = (s * 64.0).ceil() as usize + 1;
                for i in 0..=steps { let a = (s * i as f64 / steps as f64 * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2) as f32; let (px, py) = (c + (c - w / 2.0) * a.cos(), c + (c - w / 2.0) * a.sin()); if i == 0 { b.move_to(px, py) } else { b.line_to(px, py) } }
                if let Some(p) = b.finish() { m.stroke_path(&p, &chart::paint(if s > 0.92 { t.bad } else { t.rx } & 0xff_ffff, 255), &ring, by, None); }
            }
            chart::image(&m)
        });
        self.picture(r(x, y, size, size), p, true, 0); let s = (size * 0.44).round(); self.sign(sign, (x + (size - s) / 2.0).round(), (y + (size - s) / 2.0).round(), s, t.ink);
    }

    // ---------- pictures
    /// The logo, a mushroom. It jumps when it is first seen, whenever the pointer is on it, and now and then by itself; between two jumps it looks round.
    pub fn logo(&mut self, x: f32, y: f32, high: f32) {
        const REST: f64 = 14.0; let now = self.clock; let at = r(x, y, high, high); let over = at.has(self.mouse); let mut step = Step(0, false);
        if self.moves {
            // What it does (0 it rests, 1 it jumps, 2 it looks round), what it did last, and since when.
            let s = self.glide.entry(id("logo", high as i32)).or_insert((1.0, 2.0, now)); if over && s.0 == 0.0 { *s = (1.0, 1.0, now); }
            if s.0 == 0.0 && now - s.2 >= REST { *s = if s.1 == 1.0 { (2.0, 2.0, now) } else { (1.0, 1.0, now) }; }
            if s.0 > 0.0 { let n = film(now - s.2, 30.0).0; match if s.0 == 1.0 { jump(n) } else { look_round(n) } { Some(q) => step = q, None => *s = (0.0, s.1, now) } }
            let wait = if s.0 > 0.0 { film(now - s.2, 30.0).1 } else { (REST - (now - s.2)).clamp(0.02, 1.0) }; self.again(wait);
        }
        self.mushroom(id("logo", high as i32), x, y, high, high, step);
    }
    /// The logo in the bar: it turns, hops to the other end of its stage and back, and rests a little. While something loads, or with the pointer on it, it does not rest.
    pub fn roam(&mut self, x: f32, y: f32, high: f32) -> f32 {
        let wide = high * 122.0 / 63.0; let at = r(x, y, wide, high); self.roams.2 = at.has(self.mouse) || self.loading.1 >= self.clock - 0.3; let i = self.at().1.len(); self.roam_at = Some((*self.stack_top(), i, at)); let step = self.roam_step(self.clock).0; self.mushroom(id("roam", 0), x, y, wide, high, step); if self.at().1.len() == i { self.roam_at = None; } wide
    }
    /// What it does at this moment, and how long that lasts.
    fn roam_step(&mut self, now: f64) -> (Step, f64) {
        const TRIP: f64 = 2.0 * WAY as f64 / 60.0; const REST: f64 = 5.0; if !self.moves { return (walk(0), 9.0); } let (on, since, eager) = self.roams;
        // Behind other windows it stays at home, so it costs nothing there.
        if !self.front && !on && !eager { return (walk(0), 1.0); }
        if on && now - since >= TRIP { self.roams = if eager && now - since < TRIP + 0.1 { (true, since + TRIP, eager) } else { (eager, now, eager) }; } else if !on && (eager || now - since >= REST) { self.roams = (true, now, eager); }
        if !self.roams.0 { return (walk(0), if eager { 0.01 } else { (REST - (now - self.roams.1)).max(0.01) }); } let (n, next) = film(now - self.roams.1, 60.0); (walk(n), next)
    }
    /// Only the logo moves on, and the rest of the window stays as it is: that takes next to nothing. Gives back when it wants to move again.
    pub fn roam_on(&mut self, now: f64) -> Option<f64> {
        let (layer, piece, at) = self.roam_at?; let (step, next) = self.roam_step(now); let h = (at.h * self.scale).round(); let p = self.kept(id("roam", 0), id("", (pack().1.get(step.0).copied(), step.1, h as i32)), |_| mushroom(step, h as u32)); self.repaint((layer, piece), p); Some(next)
    }
    /// How long something has been on its way. What is on its way next, right after it, goes on where this one was, and nothing starts in the middle of a jump.
    fn loading(&mut self) -> f64 { let (now, (began, last)) = (self.clock, self.loading); let began = if (0.0..0.4).contains(&(now - last)) { began } else { now }; self.loading = (began, now); now - began }
    /// It turns round and hops to and fro on a stage that stays where it is, as long as something takes its time. `x`: the middle.
    pub fn hops(&mut self, x: f32, y: f32, high: f32, time: f64) { let (n, next) = film(time, 60.0); let wide = high * 122.0 / 63.0; self.mushroom(id("hops", 0), x - wide / 2.0, y, wide, high, walk(n)); self.again(next); }
    /// It stands and looks to the other side now and then. `x`: the middle.
    pub fn greets(&mut self, x: f32, y: f32, high: f32) { let mut step = Step(JUMP, false); if self.moves { let (n, next) = film(self.clock.rem_euclid(5.0), 30.0); step = look_round(n).unwrap_or(step); self.again(if n >= 2 * LOOK + 24 { (5.0 - self.clock.rem_euclid(5.0)).max(0.01) } else { next }); } self.mushroom(id("greets", 0), x - high / 2.0, y, high, high, step); }
    /// Only the picture that is seen now is kept, so all this motion takes no memory.
    fn mushroom(&mut self, key: Id, x: f32, y: f32, wide: f32, high: f32, step: Step) {
        // On whole points of the screen, so it is never drawn between two.
        let k = self.scale; let h = (high * k).round(); let at = r((x * k).round() / k, (y * k).round() / k, (wide * k).round() / k, h / k);
        let p = self.kept(key, id("", (pack().1.get(step.0).copied(), step.1, h as i32)), |_| mushroom(step, h as u32)); self.picture(at, p, false, 0);
    }
    /// A button that is meant to be seen: polished steel runs round its rim, with a faint light.
    pub fn shine(&mut self, key: Id, at: R, text: &str, sign: &str) -> crate::scene::Touch {
        const STEPS: usize = 64; const ROUND: f64 = 5.0; const OUT: f32 = 16.0; let t = self.t; let mut step = STEPS / 8; if self.moves { let (n, next) = film(self.clock.rem_euclid(ROUND), STEPS as f64 / ROUND); step = n % STEPS; self.again(next); }
        self.rect(at, t.panel, 0, at.h / 2.0); let p = self.kept(id("shine", key), id("", (step, at.w as i32, at.h as i32, t.dark)), |k| rim((at.w, at.h), OUT, k, step as f32 / STEPS as f32, t.dark)); self.picture(r(at.x - OUT, at.y - OUT, at.w + 2.0 * OUT, at.h + 2.0 * OUT), p, false, 0);
        let hit = self.spot(key, at, text, at.h / 2.0, 0, thin(t.ink, 0.10)); self.sign(sign, at.x + 14.0, at.mid() - 8.0, 16.0, t.ink); self.text(r(at.x + 37.0, at.y, at.w - 44.0, at.h), text, 14.0, t.ink, B, AL); hit
    }
    pub fn shine_width(text: &str) -> f32 { (wide(text, 14.0, B) + 54.0).ceil() }
    /// The logo of a place that measures the speed, as sharp as the screen can show it.
    pub fn tester(&mut self, name: &str, at: R) {
        let data: &'static [u8] = match name { "cloudflare" => include_bytes!("../icons/place-cloudflare.webp"), "speedtest" => include_bytes!("../icons/place-speedtest.webp"), "fast" => include_bytes!("../icons/place-fast.webp"), _ => return };
        let n = (at.w * self.scale).round() as u32; let p = self.kept(id("place", (name, n)), 0, |_| image::load_from_memory(data).map(|p| { let p = p.to_rgba8(); shrink(&SharedPixelBuffer::clone_from_slice(p.as_raw(), p.width(), p.height()), n, n) }).unwrap_or_default()); self.picture(at, p, false, 0);
    }
    pub fn art(&mut self, name: &str, at: R) -> bool { let p = self.kept(id("art", name), 0, |_| art(name).unwrap_or_default()); let ok = p.n != 0; self.picture(at, p, false, 0); ok }
    pub fn place(&mut self, code: &str, x: f32, mid: f32, w: f32) {
        let t = self.t; let h = w * 0.75;
        if code == "LAN" { self.sign("router", x + (w - 19.0) / 2.0, mid - 9.5, 19.0, t.ink); }
        else if code.len() != 2 || !self.art(&format!("flag/{}.png", code.to_lowercase()), r(x, mid - h / 2.0, w, h)) { self.text(r(x, mid - 10.0, w, 20.0), "?", 13.0, t.faint, N, AC); }
        else if !t.dark { self.rect(r(x, mid - h / 2.0, w, h), 0, t.hair2, 1.0); } // white flags on white paper
    }

    // ---------- small charts
    pub fn wave(&mut self, key: Id, at: R, v: &[[f64; 2]], kind: Kind) {
        let was = self.dye(crate::look::NET); let t = self.t; self.t = was; let p = self.kept(key ^ 0x77, stamp_of(v.iter().flatten().copied(), (kind as u8, t.rx, t.fx, t.grid, at.w as i32, at.h as i32, (self.scale * 100.0) as i32)), |k| chart::wave(v, (at.w, at.h), k, kind, t.pair())); self.picture(at, p, true, 0);
    }
    /// One value over the last minute. `top`: what the upper edge stands for.
    pub fn spark(&mut self, key: Id, at: R, v: impl Iterator<Item = f64>, top: Option<f64>, c: u32) {
        let v: Vec<f64> = v.collect(); let (grid, off, kind) = (self.t.hair2, self.t.grid, self.small);
        // Other colours than the one of what is received have their meaning, so they stay as they are.
        let mut pen = self.t.pair(); if c != self.t.rx { pen.rx = c & 0xff_ffff; pen.fx.ramps = None; }
        let p = self.kept(key ^ 0x33, stamp_of(v.iter().map(|x| (x * 1000.0).round()), (top.map(f64::to_bits), c, pen.fx, grid, kind as u8, at.w as i32, at.h as i32, (self.scale * 100.0) as i32)), |k| {
            let (pw, ph) = (((at.w * k).round() as u32).max(1), ((at.h * k).round() as u32).max(1)); let mut m = Pixmap::new(pw, ph).unwrap();
            let most = top.unwrap_or(v.iter().copied().fold(0.0, f64::max) * 1.1).max(1e-9);
            // The highest of the seconds that belong to column `i` of `n`.
            let get = |i: usize, n: usize| { let (a, b) = (i * 60 / n, ((i + 1) * 60 / n).max(i * 60 / n + 1)); let miss = 60usize.saturating_sub(v.len()); let from = v.len().saturating_sub(60); (a..b).filter(|s| *s >= miss).filter_map(|s| v.get(from + s - miss)).copied().fold(-1.0, f64::max) / most };
            match kind {
                Kind::Line => {
                    let by = Transform::from_scale(k, k); let base = at.h - 1.0; if let Some(q) = Rect::from_xywh(0.0, base, at.w, 1.0 / k) { m.fill_rect(q, &chart::paint(grid & 0xff_ffff, 255), by, None); }
                    let step = at.w / 59.0; let miss = 60usize.saturating_sub(v.len()); let p: Vec<(f32, f32)> = v.iter().rev().take(60).rev().enumerate().map(|(i, q)| ((miss + i) as f32 * step, base - (q / most).clamp(0.0, 1.0) as f32 * (base - 1.5))).collect();
                    if p.len() > 1 {
                        let mut b = PathBuilder::new(); b.move_to(p[0].0, p[0].1); for q in &p[1..] { b.line_to(q.0, q.1); }
                        let pen = chart::Pen { c: pen, i: 0, wide: 1.3, high: (1.5, base), each: 8.0, shift: 0.0 }; let mut a = b.clone(); a.line_to(p[p.len() - 1].0, base); a.line_to(p[0].0, base); a.close();
                        if let Some(a) = a.finish() { pen.fill(&mut m, &a, 0x30, by); }
                        if let Some(b) = b.finish() { pen.draw(&mut m, &b, by); }
                    }
                }
                Kind::Bars => {
                    let step = [60usize, 30, 20, 15].into_iter().find(|n| at.w * k / *n as f32 >= 3.0).unwrap_or(12); let each = pw as f32 / step as f32; let wide = (each * 0.64).round().max(1.0);
                    chart::flat(&mut m, 0.0, ph as f32 - 1.0, pw as f32, 1.0, grid & 0xff_ffff, 255);
                    for i in 0..step { let q = get(i, step); if q >= 0.0 { let h = (q.min(1.0) as f32 * (ph as f32 - 3.0)).round().max(1.0); chart::flat(&mut m, (i as f32 * each).round(), ph as f32 - 1.0 - h, wide, h, c & 0xff_ffff, 255); } }
                }
                Kind::Dots => {
                    let s = (4.0 * k).round().max(3.0); let (n, rows) = ((pw as f32 / s) as usize, (ph as f32 / s) as usize); let mut lit = [PathBuilder::new(), PathBuilder::new()];
                    for i in 0..n { let q = get(i, n); let up = if q > 0.0 { ((q.min(1.0) * rows as f64).round() as usize).max(1) } else { 0 }; for j in 0..rows { lit[(j >= up) as usize].push_circle((i as f32 + 0.5) * s, ph as f32 - (j as f32 + 0.5) * s, s * 0.3); } }
                    for (b, col) in lit.into_iter().zip([c, off]) { if let Some(b) = b.finish() { m.fill_path(&b, &chart::paint(col & 0xff_ffff, 255), FillRule::Winding, Transform::identity(), None); } }
                }
            }
            chart::image(&m)
        });
        self.picture(at, p, true, 0);
    }

    // ---------- what floats
    /// Something to know about what the pointer is on. Lines are (text, colour or 0, is a number).
    pub fn tip(&mut self, lines: &[(String, u32, bool)]) {
        let t = self.t; let w = lines.iter().map(|l| wide(&l.0, 13.0, if l.2 { N } else { W }) + if l.1 != 0 { 14.0 } else { 0.0 }).fold(0.0, f32::max).min(460.0) + 26.0; let h = lines.len() as f32 * 20.0 + 16.0;
        let (mx, my) = self.mouse; let at = r((mx + 16.0).min(self.size.0 - w - 10.0), if my + 18.0 + h > self.size.1 - 8.0 { my - h - 10.0 } else { my + 18.0 }, w, h);
        self.layer(at); self.rect(at, t.raise, t.hair2, 9.0);
        for (i, (s, c, n)) in lines.iter().enumerate() { let y = at.y + 8.0 + i as f32 * 20.0; let d = if *c != 0 { self.dot(at.x + 16.5, y + 10.0, 7.0, *c); 14.0 } else { 0.0 }; self.text(r(at.x + 13.0 + d, y, w - 20.0 - d, 20.0), s, 13.0, if i == 0 { t.ink } else { t.soft }, if *n { N } else if i == 0 { B } else { W }, AL); }
        self.close();
    }
    /// Something is on its way: a small field of dots with a light that goes around in it.
    pub fn waits(&mut self, x: f32, mid: f32, size: f32) {
        const RING: [(f32, f32); 8] = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (2.0, 1.0), (2.0, 2.0), (1.0, 2.0), (0.0, 2.0), (0.0, 1.0)];
        let c = self.t.rx; let one = size / 5.0; let (n, next) = film(self.loading(), 30.0); let on = (n % 30) as f32 / 30.0 * 8.0;
        for (i, (a, b)) in RING.into_iter().enumerate() { let late = (on - i as f32).rem_euclid(8.0); let lit = (1.0 - late * 0.15).max(0.14).max(1.0 - (8.0 - late)); self.dot(x + (a - 1.0) * one * 1.9, mid + (b - 1.0) * one * 1.9, one, thin(c, lit)); } self.again(next);
    }
    /// A page or a list is on its way: a small dot graph through which a wave goes, and what it waits for.
    pub fn loads(&mut self, at: R, text: &str) {
        const WIDE: usize = 15; const HIGH: usize = 6; const WAIT: f64 = 0.15; let t = self.t; let step = if at.h > 220.0 { 10.0 } else { 7.0 }; let (w, h) = (WIDE as f32 * step, HIGH as f32 * step); if at.h < h + 12.0 { return self.waits(at.x + at.w / 2.0, at.mid(), 20.0); }
        let words = at.h > h + 44.0; let (x, y) = (at.x + (at.w - w) / 2.0, at.y + ((at.h - h - if words { 38.0 } else { 0.0 }) * 0.42).max(6.0)); 
        // What is there at once needs no sign that it is on its way.
        let time = self.loading(); if time < WAIT { return self.again(WAIT - time); }
        // Where there is room the mushroom hops along a row of dots.
        if self.moves && at.h > 220.0 {
            let size = 82.0; let y = (at.y + (at.h - size - 60.0) * 0.42).round(); self.hops(at.x + at.w / 2.0, y, size, time - WAIT);
            let n = 23; for i in 0..n { self.dot(at.x + at.w / 2.0 + (i as f32 - (n / 2) as f32) * 8.0, y + size + 5.0, 3.0, t.hair2); }
            if words { self.text(r(at.x, y + size + 22.0, at.w, 22.0), text, 14.0, t.soft, W, AC); } return;
        }
        let (n, next) = film(time - WAIT, 30.0); let time = n as f32 / 30.0;
        for i in 0..WIDE {
            let f = i as f32; let up = 0.5 + 0.32 * (f * 0.55 - time * 3.4).sin() + 0.18 * (f * 0.23 + time * 1.9).sin(); let lit = up * HIGH as f32;
            for j in 0..HIGH { let much = (lit - j as f32).clamp(0.0, 1.0); self.dot(x + (f + 0.5) * step, y + h - (j as f32 + 0.5) * step, (step * 0.55).round(), if much > 0.0 { thin(t.rx, 0.25 + 0.75 * much) } else { t.grid }); }
        }
        if words { self.text(r(at.x, y + h + 14.0, at.w, 22.0), text, 14.0, t.soft, W, AC); } self.again(next);
    }
    pub fn none(&mut self, at: R, text: &str) { let c = self.t.soft; self.para(r(at.x + 8.0, at.y + 8.0, at.w - 16.0, 60.0), text, 14.0, c); }
}
pub fn name_of(code: &str) -> &str { lands::country(code) }
/// Bytes, or a word for it when nobody counts them.
pub fn amount(rx: f64, tx: f64, n: usize) -> String { if rx + tx > 0.0 { bytes(rx + tx) } else { format!("{n}×") } }

#[cfg(test)]
mod mushroom {
    use super::*;
    #[test]
    fn every_step_has_its_picture() {
        assert_eq!(pack().1.len(), JUMP + LOOK + WAY); let look = |n: usize| { let b = mushroom(walk(n), 60).to_rgba8().unwrap(); (b.width() as usize, b.as_slice().iter().map(|p| p.a as f32).collect::<Vec<_>>()) };
        // Where the middle of the mushroom is, all the way there and back and round to the beginning again: it never leaps from one place to another.
        let at = |n: usize| { let (w, a) = look(n); assert_eq!(w, 116); let all: f32 = a.iter().sum(); let sum = |f: fn(usize, usize) -> usize| a.iter().enumerate().map(|(i, a)| f(i, w) as f32 * a).sum::<f32>() / all; (sum(|i, w| i % w), sum(|i, w| i / w)) };
        let l: Vec<_> = (0..2 * WAY).map(at).collect(); for i in 0..l.len() { let (a, b) = (l[i], l[(i + 1) % l.len()]); assert!((a.0 - b.0).abs() < 3.0 && (a.1 - b.1).abs() < 2.0, "{i} {a:?} {b:?}"); } assert!(l[0].0 - l[WAY].0 > 50.0);
        // A look round ends as it started.
        assert_eq!((look_round(0), look_round(2 * LOOK + 23), look_round(2 * LOOK + 24)), (Some(Step(JUMP, false)), Some(Step(JUMP, false)), None));
        // Every picture comes once when it is asked for just when it is due.
        let (mut t, mut was) = (0.0, 0); for _ in 0..500 { let (n, next) = film(t, 60.0); assert!(n == was || n == was + 1); was = n; t += next; } assert!(was > 495);
    }
}
