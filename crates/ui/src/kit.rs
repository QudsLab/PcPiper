//! The parts all pages are made of: buttons, switches, small charts, pictures of programs and countries.
use crate::{chart::{self, Kind}, lands, scene::*, text::*};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{cell::RefCell, collections::HashMap};
use tiny_skia::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Plain, Main, /** It lets something go on that stands still. */ Red, Off }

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
pub fn art(name: &str) -> Option<Image> {
    ART.with(|a| a.borrow_mut().entry(name.into()).or_insert_with(|| { let b = art_bytes(name)?; if name.ends_with(".svg") { Image::load_from_svg_data(b).ok() } else { decode(b).map(Image::from_rgba8) } }).clone())
}

/// Every country has a colour of its own, the same everywhere.
pub fn land_colour(c: &str, t: &Tones) -> u32 {
    const HUES: [(&str, f64); 32] = [("US", 214.0), ("DE", 47.0), ("NL", 24.0), ("GB", 232.0), ("FR", 222.0), ("SE", 54.0), ("IN", 30.0), ("JP", 350.0), ("SG", 4.0), ("BD", 152.0), ("CN", 0.0), ("IE", 140.0), ("BR", 128.0), ("RU", 200.0), ("CA", 8.0), ("AU", 245.0), ("KR", 262.0), ("FI", 194.0), ("CH", 358.0), ("HK", 335.0), ("PL", 342.0), ("ES", 40.0), ("IT", 146.0), ("NO", 208.0), ("TR", 356.0), ("AE", 158.0), ("PK", 135.0), ("ID", 12.0), ("MY", 60.0), ("ZA", 168.0), ("MX", 142.0), ("UA", 50.0)];
    let b = c.as_bytes(); if b.len() != 2 { return t.soft; }
    let n = (b[0] as f64 - 65.0) * 26.0 + b[1] as f64 - 65.0;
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
    pub fn panel(&mut self, at: R) { let t = self.t; self.rect(at, t.panel, t.hair2, 12.0); }
    pub fn line(&mut self, x: f32, y: f32, w: f32) { let c = self.t.hair; self.rect(r(x, y, w, 1.0), c, 0, 0.0); }
    pub fn dot(&mut self, x: f32, y: f32, size: f32, c: u32) { self.rect(r(x - size / 2.0, y - size / 2.0, size, size), c, 0, size / 2.0); }
    pub fn title(&mut self, at: R, text: &str, count: &str) { let t = self.t; self.text(at, text, 14.0, t.ink, B, AL); let w = wide(text, 14.0, B); self.text(r(at.x + w + 9.0, at.y, 80.0, at.h), count, 13.0, t.soft, N, AL); }

    // ---------- buttons
    pub fn press_width(text: &str, sign: &str) -> f32 { (wide(text, 14.0, B) + if sign.is_empty() { 28.0 } else if text.is_empty() { 18.0 } else { 50.0 }).ceil() }
    pub fn press(&mut self, key: Id, at: R, text: &str, sign: &str, how: How) -> bool {
        let t = self.t;
        let (fill, over, ink) = match how { How::Plain => (0, t.raise, t.ink), How::Main => (t.ink, t.body, t.page), How::Red => (0xffc42b3a, 0xffd5394a, 0xffffffff), How::Off => (0, 0, t.faint) };
        if matches!(how, How::Plain | How::Off) { self.rect(at, 0, t.hair2, 8.0); }
        let hit = if how == How::Off { Touch::default() } else { self.spot(key, at, if text.is_empty() { sign } else { text }, 8.0, fill, over) };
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
        let t = self.t; let mut out = None; self.rect(r(x, y, Ui::pick_width(options), 34.0), t.raise, t.hair, 9.0); let mut x = x + 3.0;
        for (i, o) in options.iter().enumerate() {
            let w = (wide(o, 13.0, W) + 22.0).ceil(); let at = r(x, y + 3.0, w, 28.0);
            let hit = self.spot_on(id(key, i), at, o, 6.0, if i == chosen { t.chosen } else { 0 }, t.chosen, i == chosen);
            self.text(at, o, 13.0, if i == chosen || hit.over { t.ink } else { t.soft }, W, AC); if hit.click && i != chosen { out = Some(i); } x += w + 1.0;
        }
        out
    }
    pub fn pick_r(&mut self, key: &str, bar: &mut R, options: &[&str], chosen: usize) -> Option<usize> { let c = bar.cut_right(Ui::pick_width(options)); bar.cut_right(10.0); self.pick(key, c.x, c.mid() - 17.0, options, chosen) }
    pub fn pick_l(&mut self, key: &str, bar: &mut R, options: &[&str], chosen: usize) -> Option<usize> { let c = bar.cut_left(Ui::pick_width(options)); bar.cut_left(10.0); self.pick(key, c.x, c.mid() - 17.0, options, chosen) }
    /// A place to look for something, in small letters.
    pub fn find_r(&mut self, key: Id, bar: &mut R, hint: &str, w: f32) -> String { let c = bar.cut_right(w.min(bar.w)); bar.cut_right(10.0); if c.w < 60.0 { return String::new(); } self.field(key, r(c.x, c.mid() - 17.0, c.w, 34.0), hint, false).trim().to_lowercase() }
    pub fn toggle(&mut self, key: Id, right: f32, mid: f32, on: bool, can: bool, say: &str) -> bool {
        let t = self.t; let at = r(right - 38.0, mid - 11.0, 38.0, 22.0); let fill = if !can { t.raise } else if on { t.rx } else { t.hair2 };
        let click = if can { self.spot_on(key, at, say, 11.0, fill, fill, on).click } else { self.rect(at, fill, t.hair2, 11.0); false };
        self.rect(r(if on { at.x + 19.0 } else { at.x + 3.0 }, at.y + 3.0, 16.0, 16.0), if can { 0xffffffff } else { t.faint }, 0, 8.0); click
    }

    // ---------- numbers as lengths
    pub fn meter(&mut self, at: R, share: f64, c: u32) { let g = self.t.grid; self.rect(at, g, 0, at.h / 2.0); let w = (at.w as f64 * share.clamp(0.0, 1.0)) as f32; if w > 0.4 { self.rect(r(at.x, at.y, w.max(at.h.min(2.0)), at.h), c, 0, at.h / 2.0); } }
    /// Received and sent, against the most of the list.
    pub fn two_bar(&mut self, at: R, rx: f64, tx: f64, most: f64, c: u32) { let t = self.t; let m = most.max(1.0); let a = (at.w as f64 * rx / m) as f32; let b = (at.w as f64 * tx / m) as f32; self.rect(at, t.grid, 0, 1.5); if a > 0.4 { self.rect(r(at.x, at.y, a, at.h), c, 0, 1.5); } if b > 2.4 { self.rect(r(at.x + a + 2.0, at.y, b - 2.0, at.h), t.tx, 0, 1.5); } }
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
    pub fn art(&mut self, name: &str, at: R) -> bool { let p = self.kept(id("art", name), 0, |_| art(name).unwrap_or_default()); let ok = p.n != 0; self.picture(at, p, false, 0); ok }
    pub fn place(&mut self, code: &str, x: f32, mid: f32, w: f32) {
        let t = self.t; let h = w * 0.75;
        if code == "LAN" { self.sign("router", x + (w - 19.0) / 2.0, mid - 9.5, 19.0, t.ink); }
        else if code.len() != 2 || !self.art(&format!("flag/{}.png", code.to_lowercase()), r(x, mid - h / 2.0, w, h)) { self.text(r(x, mid - 10.0, w, 20.0), "?", 13.0, t.faint, N, AC); }
        else if !t.dark { self.rect(r(x, mid - h / 2.0, w, h), 0, t.hair2, 1.0); } // white flags on white paper
    }

    // ---------- small charts
    pub fn wave(&mut self, key: Id, at: R, v: &[[f64; 2]], kind: Kind) {
        let t = self.t; let p = self.kept(key ^ 0x77, stamp_of(v.iter().flatten().copied(), (kind as u8, t.rx, t.fx, t.grid, at.w as i32, at.h as i32, (self.scale * 100.0) as i32)), |k| chart::wave(v, (at.w, at.h), k, kind, t.pair())); self.picture(at, p, true, 0);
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
    pub fn none(&mut self, at: R, text: &str) { let c = self.t.soft; self.para(r(at.x + 8.0, at.y + 8.0, at.w - 16.0, 60.0), text, 14.0, c); }
}
pub fn name_of(code: &str) -> &str { lands::country(code) }
/// Bytes, or a word for it when nobody counts them.
pub fn amount(rx: f64, tx: f64, n: usize) -> String { if rx + tx > 0.0 { bytes(rx + tx) } else { format!("{n}×") } }
