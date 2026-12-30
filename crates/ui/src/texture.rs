// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The ground of the window, terraces like those of a map with their lines, and the frosted glass that lies on it.
//! Both are one small picture that is laid side by side, so any number of panels takes no more memory than one.
use crate::scene::{Tones, R};
use slint::{Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use std::{cell::RefCell, collections::HashMap, f32::consts::TAU};

/// Points on each side of it.
pub const SIZE: f32 = 720.0;
/// The corners of a panel.
const ROUND: f32 = 12.0;
/// How often it goes up and down across and along, how far, and where it starts. Whole numbers, so its ends meet.
const HILLS: [(f32, f32, f32, f32); 9] = [(1.0, 1.0, 1.0, 0.3), (1.0, -2.0, 0.8, 1.9), (2.0, 1.0, 0.7, 4.1), (3.0, -1.0, 0.42, 0.8), (-2.0, 3.0, 0.4, 2.6), (3.0, 3.0, 0.24, 5.2), (4.0, -2.0, 0.2, 3.3), (1.0, 5.0, 0.16, 1.1), (-5.0, 2.0, 0.14, 0.2)];
type Buffer = SharedPixelBuffer<Rgb8Pixel>;
thread_local! { static GROUND: RefCell<Option<(Buffer, f32, HashMap<(i32, i32, i32), Image>, Buffer)>> = const { RefCell::new(None) }; }

fn parts(c: u32) -> [f32; 3] { [16, 8, 0].map(|s| ((c >> s) & 255) as f32) }
/// The same uneven grain every time, between -1 and 1.
fn grain(x: usize, y: usize) -> f32 { let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77); h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); h ^= h >> 12; (h & 0xff) as f32 / 127.5 - 1.0 }
/// One way of a blur, across. The ends meet when it goes `round`.
fn smear(l: &[[f32; 3]], w: usize, by: usize, round: bool) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0; 3]; l.len()]; let n = (by * 2 + 1) as f32; let by = by as i32;
    for (from, to) in l.chunks(w).zip(out.chunks_mut(w)) {
        let at = |i: i32| from[if round { i.rem_euclid(w as i32) } else { i.clamp(0, w as i32 - 1) } as usize]; let mut s = [0f32; 3]; for i in -by..=by { for (s, v) in s.iter_mut().zip(at(i)) { *s += v; } }
        for (i, o) in to.iter_mut().enumerate() { *o = s.map(|v| v / n); let (a, b) = (at(i as i32 + by + 1), at(i as i32 - by)); for k in 0..3 { s[k] += a[k] - b[k]; } }
    }
    out
}
fn turned(l: &[[f32; 3]], w: usize) -> Vec<[f32; 3]> { let h = l.len() / w; (0..l.len()).map(|i| l[i % h * w + i / h]).collect() }
fn blur(mut l: Vec<[f32; 3]>, w: usize, by: usize, round: bool) -> Vec<[f32; 3]> { let h = l.len() / w; for _ in 0..3 { l = turned(&smear(&l, w, by, round), w); l = turned(&smear(&l, h, by, round), h); } l }

/// Frosted glass. What shines through stays far enough from the colour of the words that they can be read on anything, and keeps its own colour.
fn frost(v: [f32; 3], own: [f32; 3], much: f32, dark: bool, rough: f32) -> [f32; 3] {
    let light = (v[0] * 0.3 + v[1] * 0.59 + v[2] * 0.11).clamp(1.0, 254.0); const MOST: f32 = 96.0; let v = v.map(|q| (light + (q - light) * 1.4).clamp(0.0, 255.0));
    let v = if dark { let k = MOST * (light / 255.0).powf(0.75) / light; v.map(|q| q * k) } else { let k = MOST * ((255.0 - light) / 255.0).powf(0.75) / (255.0 - light); v.map(|q| 255.0 - (255.0 - q) * k) };
    std::array::from_fn(|i| v[i] + (own[i] - v[i]) * much + rough * 3.0)
}
/// The glass of the overlay over what lies behind it: `v`, `sw` wide, of which each stands for `each` points of the screen.
pub fn glass(v: &[[f32; 3]], sw: usize, each: usize, (w, h): (usize, usize), own: u32, much: f32, dark: bool) -> SharedPixelBuffer<Rgb8Pixel> {
    let (l, sh, own) = (blur(v.to_vec(), sw, 3, false), v.len() / sw, parts(own)); let mut o = SharedPixelBuffer::<Rgb8Pixel>::new(w as u32, h as u32);
    let at = |i: usize, n: usize| { let q = ((i as f32 + 0.5) / each as f32 - 0.5).clamp(0.0, n as f32 - 1.0); let a = q as usize; (a, (a + 1).min(n - 1), q - a as f32) }; let across: Vec<_> = (0..w).map(|x| at(x, sw)).collect();
    for (y, line) in o.make_mut_slice().chunks_mut(w).enumerate() { let (c, d, q) = at(y, sh); for (x, o) in line.iter_mut().enumerate() { let (a, b, p) = across[x]; let g = |k: usize| { let (u, v) = (l[c * sw + a][k] * (1.0 - p) + l[c * sw + b][k] * p, l[d * sw + a][k] * (1.0 - p) + l[d * sw + b][k] * p); u * (1.0 - q) + v * q }; let c = frost([g(0), g(1), g(2)], own, much, dark, grain(x, y)).map(|v| v.round().clamp(0.0, 255.0) as u8); *o = Rgb8Pixel::new(c[0], c[1], c[2]); } } o
}
#[test]
fn words_can_be_read_on_any_glass() { for behind in [0.0f32, 90.0, 255.0] { for (own, dark) in [(0x1b1b1b, true), (0xf4f4f4, false)] { let o = glass(&[[behind; 3]; 80 * 50], 80, 3, (240, 150), own, 0.1, dark); assert_eq!(o.as_slice().len(), 240 * 150); assert!(o.as_slice().iter().all(|p| if dark { p.g < 98 } else { p.g > 157 }), "{behind} {dark}"); } } }

/// How light a place looks, as a grey.
fn light_of(v: [f32; 3]) -> f32 { let q = v.map(|q| (q.clamp(0.0, 255.0) / 255.0).powf(2.2)); (q[0] * 0.2126 + q[1] * 0.7152 + q[2] * 0.0722).powf(1.0 / 2.2) * 255.0 }
/// Keeps glass on the side where the quiet words of a theme can be read: what is too light behind them gets darker, and the other way round.
/// Light and dark still move in it, only closer together, so the picture stays a picture.
struct Calm { dark: bool, /** The last grey on which they are easy to read. */ end: f32, /** From here on it is held back. */ knee: f32 }
impl Calm {
    fn of(t: &Tones) -> Calm {
        let fits = |g: u32| crate::look::contrast(g << 16 | g << 8 | g, t.soft & 0xff_ffff) >= 4.6; let end = if t.dark { (0..256).take_while(|g| fits(*g)).last().unwrap_or(0) } else { (0..256).rev().take_while(|g| fits(*g)).last().unwrap_or(255) } as f32;
        Calm { dark: t.dark, end, knee: if t.dark { end * 0.45 } else { 255.0 - (255.0 - end) * 0.45 } }
    }
    fn on(&self, v: [f32; 3]) -> [f32; 3] {
        let was = light_of(v); let over = if self.dark { was - self.knee } else { self.knee - was }; if over <= 0.0 { return v; }
        let room = (self.end - self.knee).abs().max(1.0); let to = room * (1.0 - (-over / room).exp());
        // A colour keeps its shade: all three go the same way.
        if self.dark { let k = (self.knee + to) / was.max(1.0); v.map(|q| q * k) } else { let k = (255.0 - self.knee + to) / (255.0 - was).max(1.0); v.map(|q| 255.0 - (255.0 - q) * k) }
    }
}

/// The grounds one can choose, by the name that is kept and the one that is shown.
pub const GROUNDS: [(&str, &str); 16] = [("terraces", "Terraces"), ("dunes", "Dunes"), ("ripples", "Ripples"), ("cells", "Cells"), ("honeycomb", "Honeycomb"), ("dots", "Dots"), ("weave", "Weave"), ("mist", "Mist"), ("waves", "Waves"), ("scales", "Scales"), ("facets", "Facets"), ("loops", "Loops"), ("grid", "Grid"), ("bricks", "Bricks"), ("stars", "Stars"), ("rain", "Rain")];
/// Before the number of a picture of one's own.
pub const OWN: &str = "own ";
/// One's own picture lies there, and it can be opened.
pub fn is_picture(name: &str) -> bool { name.starts_with(OWN) }
/// Nothing on it: the colour of the theme, or the one that is named after it.
pub const PLAIN: &str = "plain";
/// Where the pictures come from, by their number. A file is only opened when the window needs it.
type From = Box<dyn Fn(i64) -> Option<Vec<u8>> + Send>;
static FROM: std::sync::Mutex<Option<From>> = std::sync::Mutex::new(None);
pub fn from(f: impl Fn(i64) -> Option<Vec<u8>> + Send + 'static) { *FROM.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f)); }
fn opened(name: &str) -> Option<image::RgbImage> { let n = number(name)?; let b = FROM.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|f| f(n))?; image::load_from_memory(&b).ok().map(|i| i.into_rgb8()) }
/// The number in the name of a ground.
pub fn number(name: &str) -> Option<i64> { name.strip_prefix(OWN)?.split(' ').next()?.parse().ok() }
/// A small look at each picture that is kept, the newest first.
static SMALL: std::sync::Mutex<Vec<(i64, Buffer)>> = std::sync::Mutex::new(vec![]);
pub fn keep_small(n: i64, file: &[u8]) { let Ok(i) = image::load_from_memory(file) else { return }; let c = cut(&i.into_rgb8(), 172, 112); let b = Buffer::clone_from_slice(c.as_raw(), 172, 112); let mut g = SMALL.lock().unwrap_or_else(|e| e.into_inner()); g.retain(|p| p.0 != n); g.push((n, b)); g.sort_by_key(|p| -p.0); }
pub fn drop_small(n: i64) { SMALL.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| p.0 != n); }
pub fn small() -> Vec<i64> { SMALL.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|p| p.0).collect() }
pub fn small_of(n: i64) -> Image { SMALL.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|p| p.0 == n).map_or_else(Image::default, |p| Image::from_rgb8(p.1.clone())) }
/// A colour of one's own for the ground, as far as words are still easy to read on it: a dark theme wants it dark, a light one light.
pub fn fitted(t: &Tones, name: &str) -> u32 {
    let Some(mut c) = name.strip_prefix(PLAIN).and_then(crate::look::hex) else { return t.page & 0xff_ffff }; let end = if t.dark { 0.0 } else { 255.0 };
    for _ in 0..40 { if crate::look::contrast(c, t.soft & 0xff_ffff) >= 3.6 && crate::look::contrast(c, t.ink & 0xff_ffff) >= 7.0 { break; } let v = parts(c).map(|v| (v + (end - v) * 0.08 + if t.dark { -0.5 } else { 0.5 }).round().clamp(0.0, 255.0) as u32); c = v[0] << 16 | v[1] << 8 | v[2]; } c
}
/// Takes in a picture of any size. Gives back a file that is large enough for a screen and small on the disk.
pub fn shrink(file: &[u8]) -> Result<Vec<u8>, String> {
    const SIDE: u32 = 2560; let no = |_| "PcPiper can not read this picture. It takes JPG, PNG, WebP and BMP.".to_string();
    let mut r = image::ImageReader::new(std::io::Cursor::new(file)).with_guessed_format().map_err(|e| e.to_string())?; let mut l = image::Limits::default(); l.max_image_width = Some(20_000); l.max_image_height = Some(20_000); l.max_alloc = Some(1 << 30); r.limits(l);
    let mut d = image::ImageReader::into_decoder(r).map_err(no)?; let turn = image::ImageDecoder::orientation(&mut d).unwrap_or(image::metadata::Orientation::NoTransforms); let mut i = image::DynamicImage::from_decoder(d).map_err(no)?; i.apply_orientation(turn);
    if i.width().max(i.height()) > SIDE { i = i.resize(SIDE, SIDE, image::imageops::FilterType::Triangle); }
    let mut o = vec![]; image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, 86).encode_image(&i.into_rgb8()).map_err(|e| e.to_string())?; Ok(o)
}
/// The middle of it, so that this many points are filled.
fn cut(i: &image::RgbImage, w: u32, h: u32) -> image::RgbImage {
    let (iw, ih) = (i.width() as f32, i.height() as f32); let k = (iw / w as f32).min(ih / h as f32); let (cw, ch) = ((w as f32 * k).max(1.0) as u32, (h as f32 * k).max(1.0) as u32);
    let c = image::imageops::crop_imm(i, (i.width() - cw.min(i.width())) / 2, (i.height() - ch.min(i.height())) / 2, cw.min(i.width()), ch.min(i.height())); image::imageops::resize(&*c, w, h, image::imageops::FilterType::Triangle)
}
/// How light the ground is there, from the colour of the page to that of the ink. All of them meet at their ends.
struct Shape { kind: usize, points: Vec<(f32, f32, f32)>, step: f32, line: f32, scale: f32 }
impl Shape {
    fn new(name: &str, dark: bool, scale: f32) -> Shape {
        let kind = GROUNDS.iter().position(|g| g.0 == name).unwrap_or(0); let (step, line) = if dark { (0.017, 0.15) } else { (0.024, 0.24) };
        // Places that look thrown, but are the same every time.
        let some = match kind { 2 => 5, 3 => 9 * 9, _ => 0 }; let points = (0..some).map(|i| { let (a, b, c) = (grain(i, 7) * 0.5 + 0.5, grain(i, 91) * 0.5 + 0.5, grain(i, 23)); if kind == 3 { (((i % 9) as f32 + a) / 9.0 * SIZE, ((i / 9) as f32 + b) / 9.0 * SIZE, c) } else { (a * SIZE, b * SIZE, c) } }).collect();
        Shape { kind, points, step, line, scale }
    }
    /// `x` and `y` in points of the window.
    fn at(&self, x: f32, y: f32) -> f32 {
        let k = TAU / SIZE; let (ax, ay) = (x * k, y * k); let (mut h, mut gx, mut gy) = (0.0, 0.0, 0.0);
        for (a, b, m, s) in HILLS { let (sin, cos) = (a * ax + b * ay + s).sin_cos(); h += m * sin; gx += m * a * cos; gy += m * b * cos; }
        // A line as thin as a pixel, however steep the hill is there.
        let thin = |far: f32| (1.0 - (far - 0.25) * self.scale / 0.9).clamp(0.0, 1.0); let wave = |v: f32, steep: f32| { let f = v - v.floor(); thin(f.min(1.0 - f) / steep.max(1e-5)) };
        let soft = (h * 0.5 + 1.0).max(0.0) * self.step * 1.7; let round = |d: f32| { let d = d.rem_euclid(SIZE); d.min(SIZE - d) };
        match self.kind {
            1 => { let v = 26.0 * y / SIZE + h * 1.1; let steep = ((gx * 1.1 * k).powi(2) + (26.0 / SIZE + gy * 1.1 * k).powi(2)).sqrt(); let f = v - v.floor(); f * self.step * 2.2 + soft * 0.6 + wave(v, steep) * self.line * 0.6 }
            2 => { let (mut v, mut far) = (0.0, f32::MAX); for p in &self.points { let d = round(x - p.0).hypot(round(y - p.1)); if d < far { far = d; v = d / (24.0 + 5.0 * p.2); } } let f = v - v.floor(); soft + (f * TAU).sin() * self.step * 0.6 + wave(v, 1.0 / 24.0) * self.line * 0.7 * (1.0 - far / 420.0).max(0.25) }
            3 => { let (mut a, mut b) = ((f32::MAX, 0.0), f32::MAX); for p in &self.points { let (dx, dy) = (round(x - p.0), round(y - p.1)); let d = dx * dx + dy * dy; if d < a.0 { b = a.0; a = (d, p.2); } else if d < b { b = d; } } let far = (b.sqrt() - a.0.sqrt()) * 0.5; (a.1 + 1.0) * self.step * 1.5 + soft * 0.7 + thin(far) * self.line * 0.75 }
            4 => { let (w, high) = (SIZE / 12.0, SIZE / 14.0); let hex = |ox: f32, oy: f32| { let (dx, dy) = ((x - ox).rem_euclid(w) - w / 2.0, (y - oy).rem_euclid(high * 2.0) - high); (dx.abs().max(dx.abs() * 0.5 + dy.abs() * 0.87), ((x - ox) / w).floor() + ((y - oy) / high / 2.0).floor() * 5.0) }; let (a, b) = (hex(0.0, 0.0), hex(w / 2.0, high)); let c = if a.0 < b.0 { a } else { b }; let shade = grain(c.1.rem_euclid(97.0) as usize, (a.0 < b.0) as usize) + 1.0; soft * 1.2 + shade * self.step * 0.8 + thin((w / 2.0 - c.0).max(0.0)) * self.line * 0.6 }
            5 => { let step = SIZE / 60.0; let d = (x.rem_euclid(step) - step / 2.0).hypot(y.rem_euclid(step) - step / 2.0); let size = 0.7 + (h * 0.5 + 1.0).clamp(0.0, 2.2) * 1.15; soft * 0.8 + ((size - d) * self.scale + 0.5).clamp(0.0, 1.0) * self.line * 0.75 }
            6 => { let w = SIZE / 90.0; let (i, j) = ((x / w).floor(), (y / w).floor()); let up = (i + j).rem_euclid(4.0) < 2.0; let (fx, fy) = (x / w - i, y / w - j); let f = if up { fy } else { fx }; let edge = if up { fx } else { fy }; soft * 1.2 + (0.35 + 0.65 * (f * std::f32::consts::PI).sin()) * (0.75 + 0.25 * (edge * std::f32::consts::PI).sin()) * self.line * if up { 0.5 } else { 0.28 } }
            7 => soft * 2.6,
            8 => { let (p, q) = ((3.0 * ax + h * 0.9).sin(), (2.0 * ax - 1.3).sin()); let v = 34.0 * y / SIZE + p * 0.9 + q * 0.7; let gx = (3.0 * ax + h * 0.9).cos() * 0.9 * (3.0 + gx * 0.9) + (2.0 * ax - 1.3).cos() * 1.4; let steep = (gx * k).hypot(34.0 / SIZE); soft + wave(v, steep) * self.line * (0.35 + 0.65 * (v / 34.0 * TAU).sin().abs()) }
            9 => { let (big, high) = (SIZE / 24.0, SIZE / 48.0); let mut out = soft; for r in (0..4).rev() { let row = (y / high).floor() - 1.0 + r as f32; let cx = if row.rem_euclid(2.0) < 1.0 { 0.0 } else { big }; let dx = (x - cx + big).rem_euclid(big * 2.0) - big; let d = dx.hypot(y - (row + 1.0) * high); if d < big { out = soft + wave(d / big * 3.0, 3.0 / big) * self.line * 0.7 + (1.0 - d / big) * self.step; break; } } out }
            10 => { let (w, high) = (SIZE / 9.0, SIZE / 10.0); let j = (y / high).floor(); let fy = y / high - j; let odd = j.rem_euclid(2.0) * 0.5; let u = x / w + odd; let i = u.floor(); let fx = u - i; let up = fy > (2.0 * fx - 1.0).abs(); let n = if up { i } else { (u + 0.5).floor() }.rem_euclid(9.0); let light = grain(n as usize + if up { 0 } else { 40 }, j.rem_euclid(10.0) as usize + 5) * 0.5 + 0.5; let edge = ((fy - (2.0 * fx - 1.0).abs()).abs() * high * 0.75).min(fy.min(1.0 - fy) * high); soft * 0.5 + light * self.step * 4.2 + thin(edge) * self.line * 0.35 }
            11 => { let w = SIZE / 18.0; let (i, j) = ((x / w).floor(), (y / w).floor()); let (mut fx, fy) = (x - i * w, y - j * w); if grain(i.rem_euclid(18.0) as usize + 3, j.rem_euclid(18.0) as usize + 60) > 0.0 { fx = w - fx; } let d = (fx.hypot(fy) - w / 2.0).abs().min(((w - fx).hypot(w - fy) - w / 2.0).abs()); soft + (thin(d) + thin((d - w * 0.14).abs()) * 0.5) * self.line * 0.75 }
            12 => { let at = |w: f32| { let f = |v: f32| { let f = (v / w).rem_euclid(1.0); f.min(1.0 - f) * w }; thin(f(x)).max(thin(f(y))) }; soft + (at(SIZE / 8.0) * 0.6).max(at(SIZE / 40.0) * 0.26) * self.line }
            13 => { let (w, high) = (SIZE / 10.0, SIZE / 24.0); let j = (y / high).floor(); let u = x / w + j.rem_euclid(2.0) * 0.5; let i = u.floor(); let (fx, fy) = (u - i, y / high - j); let light = grain(i.rem_euclid(10.0) as usize + 11, j.rem_euclid(24.0) as usize + 31) * 0.5 + 0.5; soft * 0.6 + light * self.step * 2.0 + thin((fx.min(1.0 - fx) * w).min(fy.min(1.0 - fy) * high)) * self.line * 0.55 }
            14 => { let w = SIZE / 26.0; let (i, j) = ((x / w).floor(), (y / w).floor()); let g = |n: usize| grain(i.rem_euclid(26.0) as usize + n, j.rem_euclid(26.0) as usize + n * 3) * 0.5 + 0.5; let big = g(200).powi(4); let size = 0.5 + big * 1.5; let far = (x - (i + 0.15 + g(1) * 0.7) * w).hypot(y - (j + 0.15 + g(90) * 0.7) * w); soft * 1.2 + ((size - far) * self.scale + 0.5).clamp(0.0, 1.0) * self.line * (0.4 + big * 2.6) }
            15 => { let w = SIZE / 80.0; let i = (x / w).floor(); let g = |n: usize| grain(i.rem_euclid(80.0) as usize, n) * 0.5 + 0.5; let long = SIZE / [2.0, 3.0, 4.0][(g(3) * 2.99) as usize]; let v = (y / long + g(8)).rem_euclid(1.0); let much = ((v - 0.45) / 0.55).max(0.0); soft + thin((x - (i + 0.5) * w).abs()) * much * much * self.line * (0.35 + g(5) * 0.6) }
            // Every terrace is a little lighter than the one under it.
            _ => { let v = h * 1.7; let steep = (gx * gx + gy * gy).sqrt() * k * 1.7; (v.floor() + 3.0).clamp(-1.0, 7.0) * self.step + (self.line - 0.03) * wave(v, steep) }
        }
    }
}
/// A small look at one of them, for choosing.
pub fn sample(t: &Tones, name: &str, w: f32, h: f32, scale: f32) -> Image {
    let (page, ink, s) = (parts(t.page), parts(t.ink), Shape::new(name, t.dark, scale * 0.6)); let (nw, nh) = ((w * scale) as u32, (h * scale) as u32); let mut b = Buffer::new(nw, nh);
    for (i, o) in b.make_mut_slice().iter_mut().enumerate() { let v = s.at((i as u32 % nw) as f32 / scale * 1.7 + 60.0, (i as u32 / nw) as f32 / scale * 1.7 + 40.0) * 1.25; let c: [u8; 3] = std::array::from_fn(|k| (page[k] + (ink[k] - page[k]) * v).round().clamp(0.0, 255.0) as u8); *o = Rgb8Pixel::new(c[0], c[1], c[2]); } Image::from_rgb8(b)
}
/// Something to lie on for the preview of the overlay: a pattern, brighter than one is in the window, and soft in the `hole` under frosted glass.
pub fn behind(t: &Tones, size: (f32, f32), scale: f32, hole: crate::scene::R, soft: bool, much: f32, own: u32) -> Image {
    let (page, ink, s) = (parts(t.page), parts(t.ink), Shape::new("terraces", t.dark, scale * 0.8)); let (w, h) = (((size.0 * scale) as usize).max(1), ((size.1 * scale) as usize).max(1));
    let mut l: Vec<[f32; 3]> = (0..w * h).map(|i| { let v = (s.at((i % w) as f32 / scale + 30.0, (i / w) as f32 / scale + 90.0) * 3.4).clamp(0.0, 0.62); std::array::from_fn(|k| page[k] + (ink[k] - page[k]) * v) }).collect();
    let (x, y) = (((hole.x * scale) as usize).min(w - 1), ((hole.y * scale) as usize).min(h - 1)); let (bw, bh) = (((hole.w * scale) as usize).clamp(1, w - x), ((hole.h * scale) as usize).clamp(1, h - y)); let own = parts(own); let round = 8.0 * scale;
    let mut b: Vec<[f32; 3]> = (0..bh).flat_map(|j| l[(y + j) * w + x..][..bw].to_vec()).collect(); if soft { b = blur(b, bw, (16.0 * scale) as usize, false); }
    for (i, v) in b.into_iter().enumerate() { let (px, py) = (i % bw, i / bw); let far = |p: usize, n: usize| (round - p as f32 - 0.5).max(p as f32 + 0.5 - (n as f32 - round)).max(0.0); if far(px, bw).hypot(far(py, bh)) > round { continue; } l[(y + py) * w + x + px] = if soft { frost(v, own, much, t.dark, grain(px, py)) } else { std::array::from_fn(|k| v[k] + (own[k] - v[k]) * much) }; }
    let mut o = Buffer::new(w as u32, h as u32); for (o, v) in o.make_mut_slice().iter_mut().zip(l) { let c = v.map(|v| v.round().clamp(0.0, 255.0) as u8); *o = Rgb8Pixel::new(c[0], c[1], c[2]); } Image::from_rgb8(o)
}
/// The ground, and the glass on it, as they are made. It takes a moment, so it is done away from the windows.
pub struct Made { ground: Buffer, glass: Buffer, scale: f32, /** How large one tile is. */ pub size: (f32, f32) }
/// From now on this is what the window lies on.
pub fn lay(m: Made) -> (Image, Image) { let out = (Image::from_rgb8(m.ground.clone()), Image::from_rgb8(m.glass.clone())); GROUND.with(|g| *g.borrow_mut() = Some((m.ground, m.scale, HashMap::new(), m.glass))); out }
/// How much of the ground the glass lets through.
pub const GLASS: [(&str, &str, f32); 3] = [("clear", "Clear", 0.25), ("", "Frosted", 0.45), ("solid", "Solid", 0.82)];
fn flat(t: &Tones, c: u32, scale: f32, own: f32) -> Made {
    const SIDE: f32 = 128.0; let n = (SIDE * scale).round() as usize; let (page, panel) = (parts(c), parts(t.panel)); let mut ground = Buffer::new(n as u32, n as u32); ground.make_mut_slice().fill(Rgb8Pixel::new(page[0] as u8, page[1] as u8, page[2] as u8));
    let mut glass = Buffer::new(n as u32, n as u32); for (i, o) in glass.make_mut_slice().iter_mut().enumerate() { let g = grain(i % n, i / n) * 1.2; let c: [u8; 3] = std::array::from_fn(|k| (panel[k] * own + page[k] * (1.0 - own) + if t.dark { 4.0 } else { 3.0 } + g).round().clamp(0.0, 255.0) as u8); *o = Rgb8Pixel::new(c[0], c[1], c[2]); }
    Made { ground, glass, scale, size: (n as f32 / scale, n as f32 / scale) }
}
/// `size`: of the window, which a picture of one's own fills. `glass`: one of the names above.
pub fn make(t: &Tones, name: &str, scale: f32, size: (f32, f32), glass: &str) -> Made {
    let own = GLASS.iter().find(|g| g.0 == glass).map_or(0.45, |g| g.2); if name.starts_with(PLAIN) { return flat(t, fitted(t, name), scale, own); }
    if name.starts_with(OWN) { if let Some(i) = opened(name) { return photo(t, &i, name, scale, size, own); } }
    let n = (SIZE * scale).round() as usize; let (page, ink, panel) = (parts(t.page), parts(t.ink), parts(t.panel)); let shape = Shape::new(name, t.dark, scale);
    let mut l = vec![[0f32; 3]; n * n]; let cores = std::thread::available_parallelism().map_or(2, |n| n.get()).min(4);
    std::thread::scope(|s| for (part, rows) in l.chunks_mut(n * n.div_ceil(cores)).enumerate() { let shape = &shape; s.spawn(move || for (i, p) in rows.iter_mut().enumerate() { let j = i / n + part * n.div_ceil(cores); let v = shape.at((i % n) as f32 / n as f32 * SIZE, j as f32 / n as f32 * SIZE); *p = std::array::from_fn(|k| page[k] + (ink[k] - page[k]) * v); }); });
    let paint = |l: &[[f32; 3]]| { let mut b = Buffer::new(n as u32, n as u32); for (o, v) in b.make_mut_slice().iter_mut().zip(l) { let c = v.map(|v| v.round().clamp(0.0, 255.0) as u8); *o = Rgb8Pixel::new(c[0], c[1], c[2]); } b };
    let ground = paint(&l); let soft = blur(l, n, (4.0 * scale) as usize, true); let even = soft.iter().fold([0f64; 3], |s, v| std::array::from_fn(|i| s[i] + v[i] as f64)).map(|v| (v / (n * n) as f64) as f32);
    // A light panel is nearly white already, so more of the ground comes through: only below white is there room for lighter and darker.
    // What the blur leaves is stretched again, so light and dark still move behind the glass.
    let glass: Vec<[f32; 3]> = soft.iter().enumerate().map(|(i, v)| { let g = grain(i % n, i / n) * if t.dark { 1.9 } else { 1.7 }; std::array::from_fn(|k| if t.dark { panel[k] * own + even[k] * (1.0 - own) + 4.0 + (v[k] - even[k]) * 1.9 * (1.0 - own) } else { panel[k] * own + even[k] * (1.0 - own) + 3.0 + (v[k] - even[k]) * 1.9 * (1.0 - own) } + g) }).collect();
    Made { ground, glass: paint(&glass), scale, size: (SIZE, SIZE) }
}
/// How much of a picture shows, by the word after its number.
pub const SHOWS: [(&str, &str, f32); 3] = [("soft", "A little", 0.34), ("half", "Half", 0.6), ("full", "All", 1.0)];
fn photo(t: &Tones, i: &image::RgbImage, name: &str, scale: f32, size: (f32, f32), own: f32) -> Made {
    let (w, h) = (((size.0 * scale).round() as u32).max(16), ((size.1 * scale).round() as u32).max(16)); let c = cut(i, w, h); let (page, panel) = (parts(t.page), parts(t.panel)); let much = SHOWS.iter().find(|s| name.ends_with(s.0)).map_or(0.6, |s| s.2);
    let mut ground = Buffer::new(w, h); for (o, p) in ground.make_mut_slice().iter_mut().zip(c.pixels()) { let v: [u8; 3] = std::array::from_fn(|k| (page[k] + (p.0[k] as f32 - page[k]) * much) as u8); *o = Rgb8Pixel::new(v[0], v[1], v[2]); } drop(c);
    // Behind the glass everything is soft, so it is blurred at a quarter of the size, which takes a sixteenth of the time.
    let (sw, sh) = ((w / 4).max(4), (h / 4).max(4)); let small = image::imageops::resize(&cut(i, sw, sh), sw, sh, image::imageops::FilterType::Triangle); let l: Vec<[f32; 3]> = small.pixels().map(|p| std::array::from_fn(|k| page[k] + (p.0[k] as f32 - page[k]) * much)).collect(); let l = blur(l, sw as usize, ((3.5 * scale) as usize).max(3), false);
    let own = own * 0.62 + 0.38; let calm = Calm::of(t); let l: Vec<[f32; 3]> = l.into_iter().map(|v| calm.on(std::array::from_fn(|k| panel[k] * own + v[k] * (1.0 - own)))).collect(); let mut glass = Buffer::new(w, h); let (sw, sh) = (sw as usize, sh as usize);
    for (n, o) in glass.make_mut_slice().iter_mut().enumerate() {
        let (px, py) = (n % w as usize, n / w as usize); let (fx, fy) = ((px as f32 / 4.0 - 0.375).clamp(0.0, sw as f32 - 1.001), (py as f32 / 4.0 - 0.375).clamp(0.0, sh as f32 - 1.001)); let (ix, iy) = (fx as usize, fy as usize); let (dx, dy) = (fx - ix as f32, fy - iy as f32); let a = iy * sw + ix; let g = grain(px, py) * 1.6;
        let c: [u8; 3] = std::array::from_fn(|k| { let v = (l[a][k] * (1.0 - dx) + l[a + 1][k] * dx) * (1.0 - dy) + (l[a + sw][k] * (1.0 - dx) + l[a + sw + 1][k] * dx) * dy; (v + g).round().clamp(0.0, 255.0) as u8 }); *o = Rgb8Pixel::new(c[0], c[1], c[2]);
    }
    Made { ground, glass, scale, size: (w as f32 / scale, h as f32 / scale) }
}
/// The ground outside of a round corner, to lay over the square one of the glass. `x` and `y`: where the corner picture begins in the window. 0 top left, 1 top right, 2 low left, 3 low right.
pub fn corner(x: f32, y: f32, which: i32) -> Image {
    GROUND.with(|g| {
        let mut g = g.borrow_mut(); let Some((b, scale, kept, _)) = g.as_mut() else { return Image::default() }; let (n, high) = (b.width() as i32, b.height() as i32); let (x, y) = (((x * *scale).round() as i32).rem_euclid(n), ((y * *scale).round() as i32).rem_euclid(high));
        if kept.len() > 600 { kept.clear(); } let s = (ROUND * *scale).round() as i32; let from = b.as_slice();
        kept.entry((x, y, which)).or_insert_with(|| {
            let mut o = SharedPixelBuffer::<Rgba8Pixel>::new(s as u32, s as u32); let (cx, cy) = (if which & 1 == 0 { s as f32 } else { 0.0 }, if which & 2 == 0 { s as f32 } else { 0.0 });
            for (i, p) in o.make_mut_slice().iter_mut().enumerate() { let (px, py) = (i as i32 % s, i as i32 / s); let q = from[((y + py) % high * n + (x + px) % n) as usize]; let far = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy) - s as f32; *p = Rgba8Pixel::new(q.r, q.g, q.b, ((far + 0.5).clamp(0.0, 1.0) * 255.0) as u8); }
            Image::from_rgba8(o)
        }).clone()
    })
}

/// Fills a picture that lies at this place on glass with that glass, so its own ground can not be told from it.
pub fn fill(m: &mut tiny_skia::Pixmap, x: f32, y: f32) {
    GROUND.with(|g| { let g = g.borrow(); let Some((_, scale, _, b)) = g.as_ref() else { return }; let (n, high) = (b.width() as usize, b.height() as usize); let (x, y) = (((x * scale).round() as i32).rem_euclid(n as i32) as usize, ((y * scale).round() as i32).rem_euclid(high as i32) as usize); let (w, from) = (m.width() as usize, b.as_slice());
        for (j, l) in m.data_mut().chunks_mut(w * 4).enumerate() { let row = &from[(y + j) % high * n..][..n]; for (i, p) in l.chunks_mut(4).enumerate() { let q = row[(x + i) % n]; p.copy_from_slice(&[q.r, q.g, q.b, 255]); } } })
}

/// The whole window, small and blurred: what shows through the glass of a sheet that lies over a page.
pub struct Back { w: usize, h: usize, /** Pixels of the window for one of these. */ step: usize, l: Vec<[f32; 3]>, pub key: (i32, i32, u32), /** Each one has its own. */ pub n: u64 }
impl Back {
    pub fn of(b: &SharedPixelBuffer<Rgba8Pixel>, scale: f32, key: (i32, i32, u32)) -> Back {
        const STEP: usize = 4; let (bw, bh) = (b.width() as usize, b.height() as usize); let (w, h) = ((bw / STEP).max(1), (bh / STEP).max(1)); let from = b.as_slice();
        let l = (0..w * h).map(|i| { let (x, y) = (i % w * STEP, i / w * STEP); let mut s = [0f32; 3]; let mut n = 0.0; for py in (y..(y + STEP).min(bh)).step_by(2) { for px in (x..(x + STEP).min(bw)).step_by(2) { let p = from[py * bw + px]; for (s, v) in s.iter_mut().zip([p.r, p.g, p.b]) { *s += v as f32; } n += 1.0; } } { let c = s.map(|v| v / f32::max(n, 1.0)); let grey = (c[0] + c[1] + c[2]) / 3.0; c.map(|v| grey + (v - grey) * 1.7) } }).collect();
        Back { w, h, step: STEP, l: blur(l, w, ((2.0 * scale) as usize).max(2), false), key, n: { static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1); N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) } }
    }
    /// All of it, softer and further away. It is drawn large again, so it takes next to no memory.
    pub fn veil(&self, t: &Tones, scale: f32) -> Image {
        let l = blur(self.l.clone(), self.w, ((3.0 * scale) as usize).max(3), false); let page = parts(t.page); let own = if t.dark { 0.42 } else { 0.3 };
        let mut o = SharedPixelBuffer::<Rgba8Pixel>::new(self.w as u32, self.h as u32); for (p, v) in o.make_mut_slice().iter_mut().zip(l) { let f = |i: usize| (page[i] * own + v[i] * (1.0 - own)).clamp(0.0, 255.0) as u8; *p = Rgba8Pixel::new(f(0), f(1), f(2), 255); } Image::from_rgba8(o)
    }
    /// A piece of it as frosted glass with round corners.
    pub fn glass(&self, at: R, t: &Tones, scale: f32) -> Image {
        let (w, h) = (((at.w * scale).round() as usize).max(1), ((at.h * scale).round() as usize).max(1)); let (x0, y0) = ((at.x * scale).round(), (at.y * scale).round()); let panel = parts(t.panel); let own = if t.dark { 0.48 } else { 0.38 }; let round = ROUND * scale; let calm = Calm::of(t);
        let mut o = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32); let k = self.step as f32;
        for (i, p) in o.make_mut_slice().iter_mut().enumerate() {
            let (px, py) = (i % w, i / w); let (fx, fy) = (((x0 + px as f32) / k - 0.5).clamp(0.0, self.w as f32 - 1.001), ((y0 + py as f32) / k - 0.5).clamp(0.0, self.h as f32 - 1.001)); let (ix, iy) = (fx as usize, fy as usize); let (dx, dy) = (fx - ix as f32, fy - iy as f32); let a = iy * self.w + ix; let (r1, r2) = ((ix + 1 < self.w) as usize, if iy + 1 < self.h { self.w } else { 0 });
            let g = grain(px, py) * 1.6; let c: [f32; 3] = std::array::from_fn(|j| { let l = &self.l; let v = (l[a][j] * (1.0 - dx) + l[a + r1][j] * dx) * (1.0 - dy) + (l[a + r2][j] * (1.0 - dx) + l[a + r2 + r1][j] * dx) * dy; panel[j] * own + v * (1.0 - own) }); let c = calm.on(c).map(|v| (v + g).round().clamp(0.0, 255.0) as u8);
            let (ex, ey) = (px as f32 + 0.5, py as f32 + 0.5); let (cx, cy) = (ex.clamp(round, (w as f32 - round).max(round)), ey.clamp(round, (h as f32 - round).max(round))); let out = (ex - cx).hypot(ey - cy) - round; let a = (0.5 - out).clamp(0.0, 1.0);
            // Slint takes the colours as they are, not yet thinned by the last number.
            *p = Rgba8Pixel::new(c[0], c[1], c[2], (a * 255.0) as u8);
        }
        Image::from_rgba8(o)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_ground_meets_its_ends() { for (g, _) in GROUNDS { let s = Shape::new(g, true, 1.0); let mut most = 0f32; for i in 0..240 { let p = i as f32 * 3.0 + 0.4; for (a, b) in [((0.0, p), (SIZE, p)), ((p, 0.0), (p, SIZE))] { most = most.max((s.at(a.0 + 0.01, a.1 + 0.01) - s.at(b.0 + 0.01, b.1 + 0.01)).abs()); } } assert!(most < 0.05, "{g} {most}"); } }
    #[test]
    fn takes_a_picture_of_ones_own() {
        let mut i = image::RgbImage::new(3000, 1000); for (x, _, p) in i.enumerate_pixels_mut() { p.0 = if x < 1500 { [250, 20, 20] } else { [20, 20, 250] }; } let mut f = std::io::Cursor::new(vec![]); i.write_to(&mut f, image::ImageFormat::Png).unwrap();
        let small = shrink(f.get_ref()).unwrap(); let back = image::load_from_memory(&small).unwrap(); assert_eq!((back.width(), back.height()), (2560, 853)); assert!(shrink(b"no picture").is_err());
        let t = Tones::of("ash", "liquid", ""); keep_small(5, &small); assert_eq!((super::small(), small_of(5).size().width), (vec![5], 172)); from(move |n| (n == 5).then(|| small.clone())); let m = make(&t, "own 5 full", 1.0, (400.0, 300.0), ""); assert_eq!(m.size, (400.0, 300.0)); let (a, b) = lay(m); let (a, b) = (a.to_rgb8().unwrap(), b.to_rgb8().unwrap()); let (l, r) = (a.as_slice()[150 * 400 + 40], a.as_slice()[150 * 400 + 360]); assert!(l.r > 230 && l.b < 40 && r.b > 230 && r.r < 40); let g = b.as_slice()[150 * 400 + 40]; assert!(g.r > g.b + 40 && g.r < 150, "{g:?}");
        assert_eq!(corner(390.0, 290.0, 3).size().width, 12); drop_small(5); assert!(super::small().is_empty()); assert_eq!(make(&t, "own 6 full", 1.0, (400.0, 300.0), "").size, (SIZE, SIZE), "a lost picture is no trouble");
    }
    /// The quiet words too, on the glass over any picture, however bright it is, in every theme.
    #[test]
    fn words_can_be_read_over_every_picture() {
        for (theme, dark, _) in crate::look::THEMES { for much in ["soft", "half", "full"] { for (glass, ..) in GLASS {
            let t = Tones::of(theme, "sky", "").over_picture(); let mut i = image::RgbImage::new(160, 120); for (x, y, p) in i.enumerate_pixels_mut() { p.0 = match (x / 40 + y / 40) % 5 { 0 => [255; 3], 1 => [0; 3], 2 => [250, 220, 30], 3 => [20, 250, 60], _ => [30, 40, 250] }; }
            let own = GLASS.iter().find(|g| g.0 == glass).unwrap().2; let m = photo(&t, &i, &format!("own 1 {much}"), 1.0, (320.0, 240.0), own);
            let worst = m.glass.as_slice().iter().map(|p| crate::look::contrast((p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32, t.soft & 0xff_ffff)).fold(99.0, f32::min); assert!(worst >= 4.2, "{theme} {dark} {much} {glass} {worst}");
            let l: Vec<u8> = m.glass.as_slice().iter().map(|p| p.g).collect(); assert!(glass == "solid" || much == "soft" || l.iter().max().unwrap() - l.iter().min().unwrap() > 8, "{theme}: nothing of the picture is left");
        } } }
    }
    #[test]
    fn words_can_be_read_on_every_colour() {
        for (theme, ..) in crate::look::THEMES { let t = Tones::of(theme, "sky", ""); for i in 0..60 { let c = crate::look::hsl(i as f32 / 60.0, 1.0, (i % 7) as f32 / 6.0); let f = fitted(&t, &format!("plain #{c:06x}")); assert!(crate::look::contrast(f, t.soft & 0xff_ffff) >= 3.5 && crate::look::contrast(f, t.ink & 0xff_ffff) >= 6.9, "{theme} {c:06x} {f:06x}"); } assert_eq!(fitted(&t, "plain"), t.page & 0xff_ffff); }
        let t = Tones::of("ash", "sky", ""); assert_eq!(fitted(&t, "plain #101a2c"), 0x101a2c, "what can be read stays as it is"); let m = make(&t, "plain #101a2c", 1.5, (900.0, 700.0), "solid"); assert_eq!(m.ground.as_slice()[9], Rgb8Pixel::new(0x10, 0x1a, 0x2c)); assert_eq!(m.size, (128.0, 128.0));
    }
    #[test]
    fn a_blur_keeps_the_light() {
        let mut l = vec![[0f32; 3]; 60 * 40]; l[20 * 60 + 2] = [240.0; 3]; for round in [true, false] { let b = blur(l.clone(), 60, 3, round); let s: f32 = b.iter().map(|v| v[0]).sum(); if round { assert!((s - 240.0).abs() < 1.0, "{s}"); assert!(b[20 * 60 + 58][0] > 0.0); } assert!(b[20 * 60 + 2][0] < 20.0); }
    }
    #[test]
    fn a_picture_is_turned_and_turned_back() { let l: Vec<[f32; 3]> = (0..12).map(|i| [i as f32; 3]).collect(); let t = turned(&l, 4); assert_eq!((t[1][0], t.len()), (4.0, 12)); assert_eq!(turned(&t, 3), l); }
}
