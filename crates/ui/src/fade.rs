// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! One thing takes the place of another: a page, a part of it, or a sheet over it. Both are drawn once, and then only the two pictures go
//! over into each other. That is far less work than drawing all of a page again for every step, so it stays even on any computer.
use crate::{scene::{id, Id, Pic, Piece, Ui, R}, BigWindow};
use slint::{ComponentHandle, Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
type Shot = SharedPixelBuffer<Rgba8Pixel>;

/// How long it takes, in seconds, and how far what is new comes up from below.
const PAGE: f64 = 0.28; const PART: f64 = 0.22; const RISE: f32 = 14.0;
/// So long the old one may stay while the new one waits for its numbers. More would feel stuck.
const WAIT: f64 = 0.12;
pub struct Fade { key: Id, at: R, from: Shot, to: Option<(Shot, Under)>, since: f64, /** Shows the old one until then at the latest. */ until: f64, /** How often its picture was taken. */ taken: u8, /** The numbers of another time come from the disk. */ news: bool, rise: f32, long: f64, pic: Pic }
/// Where a part of the window begins in what is drawn.
#[derive(Clone, Copy)]
pub struct Start { layer: usize, layers: usize, pieces: usize, fields: usize, hits: usize, spots: usize, scrolls: usize }
#[derive(Default)]
pub struct Fades { now: Option<Fade>, /** What a part showed the last time, and when. */ faces: std::collections::HashMap<Id, (u64, u64)>, /** Everything is drawn as it will be in the end, to take its picture. */ pub bare: bool, /** A choice was made just now, and which one it was. */ pub picked: bool, pub chosen: Option<Id>, /** The choice itself goes over in its own way, so it lies on top. */ pub lifted: Vec<Piece>, window: Option<slint::Weak<BigWindow>>, /** What is covered in this picture. */ pub covers: Option<R>, /** What can be pressed in what comes. */ kept: (Vec<crate::scene::Hit>, Vec<Id>, Vec<(Id, R, f32)>) }
impl Fades {
    /// True: it shows something else than a moment ago.
    pub fn other(&mut self, key: Id, face: u64, turn: u64) -> bool { if self.bare { return false; } self.known(key, face, turn).is_some_and(|(f, t)| t + 6 > turn && f != face) }
    pub fn known(&mut self, key: Id, face: u64, turn: u64) -> Option<(u64, u64)> { self.faces.insert(key, (face, turn)) }
    pub fn of(w: &BigWindow) -> Fades { Fades { window: Some(w.as_weak()), ..Default::default() } }
    pub fn begin(&mut self) { self.lifted.clear(); self.covers = None; self.picked = false; }
}

impl Ui {
    pub fn part(&mut self) -> Start { let layer = *self.stack_top(); Start { layer, layers: self.layers.len(), pieces: self.layers[layer].1.len(), fields: self.fields.len(), hits: self.hits.len(), spots: self.spots.len(), scrolls: self.scrolls.len() } }
    /// The end of a part. `face` is what it shows: another one than the last time comes in calmly. `rise`: from a little below.
    pub fn part_end(&mut self, s: Start, key: Id, at: R, face: u64, rise: bool, may: bool, picks: bool) {
        if self.fades.bare { if self.fades.now.as_ref().is_some_and(|f| f.key == key) { self.fades.kept = (self.hits[s.hits..].to_vec(), self.spots[s.spots..].to_vec(), self.scrolls[s.scrolls..].to_vec()); } return; } let at = self.even(at); let turn = self.turn; let other = self.fades.other(key, face, turn);
        // What was not there a moment ago has nothing to come from.
        let picked = std::mem::take(&mut self.fades.picked) && picks;
        if (other || picked) && self.moves && may { self.fade(key, at, rise && other, WAIT, false, self.clock); }
        self.lay_over(s, key);
    }
    /// While only the pictures move, the part itself need not be drawn: what can be pressed is known. A press ends the motion at once.
    pub fn rides(&mut self, s: Start, key: Id, face: u64) -> bool {
        if self.fades.bare || self.fades.now.as_ref().is_none_or(|f| f.key != key || f.to.is_none()) || self.fades.faces.get(&key).is_none_or(|(f, _)| *f != face) { return false; }
        if self.busy_hands() { self.fade_stop(); return false; } self.fades.known(key, face, self.turn);
        let (h, p, l) = self.fades.kept.clone(); self.hits.extend(h); self.spots.extend(p); self.scrolls.extend(l); self.lay_over(s, key); self.fades.now.is_some()
    }
    pub fn face(&self, key: Id) -> u64 { self.fades.faces.get(&key).map_or(0, |f| f.0) }
    /// The new one is on its way: nothing under it has to be drawn.
    pub fn riding(&self) -> bool { self.fades.now.as_ref().is_some_and(|f| f.to.is_some()) }
    /// Lies the picture between the two over what was drawn since `s`.
    fn lay_over(&mut self, s: Start, key: Id) {
        if self.fades.now.as_ref().is_none_or(|f| f.key != key) { return; }
        let (clock, k) = (self.clock, self.scale); let f = self.fades.now.as_mut().unwrap();
        if f.to.is_some() && f.since == 0.0 { f.since = clock; }
        let part = if f.to.is_some() { ((clock - f.since) / f.long) as f32 } else { 0.0 }; let near = |a: u32, b: f32| (a as f32 - b * k).abs() < 2.0; let same = near(f.from.width(), self.size.0) && near(f.from.height(), self.size.1);
        if part >= 1.0 || !same || !self.moves { return self.fade_stop(); }
        if f.to.is_some() || f.pic.n == 0 { self.serial += 1; let f = self.fades.now.as_mut().unwrap(); f.pic = Pic { n: self.serial, i: over(&f.from, f.to.as_ref(), f.at, k, part, f.rise) }; }
        let f = self.fades.now.as_ref().unwrap(); let (at, pic, f_on) = (f.at, f.pic.clone(), f.to.is_some());
        if self.roam_at.is_some_and(|r| r.0 >= s.layers || r.0 == s.layer && r.1 >= s.pieces) { self.roam_at = None; }
        self.layers.truncate(s.layers); self.layers[s.layer].1.truncate(s.pieces); self.fields.truncate(s.fields); self.cut_back(s.layer);
        self.layer(at); self.push(Piece { r: at, pic, sharp: true, ..Default::default() }); for p in std::mem::take(&mut self.fades.lifted) { self.push(p); } self.close(); self.hole = at; self.fades.covers = Some(at); self.again(if f_on { 0.004 } else { 0.01 });
    }
    /// From what is on the screen now to what will be drawn.
    pub fn fade(&mut self, key: Id, at: R, rise: bool, wait: f64, news: bool, clock: f64) {
        let Some(w) = self.fades.window.as_ref().and_then(|w| w.upgrade()) else { return }; let (mut key, mut at) = (key, at);
        // Two at once are one: the larger, from where the first has come to.
        if let Some(f) = &self.fades.now { if f.at.w * f.at.h > at.w * at.h { (key, at) = (f.key, f.at); } }
        let from = match self.fades.now.take() { Some(f) if f.to.is_none() => f.from, _ => { let Ok(b) = w.window().take_snapshot() else { return }; b } };
        self.fades.now = Some(Fade { key, at, from, to: None, since: 0.0, until: clock + wait, taken: 0, news, rise: if rise { RISE } else { 0.0 }, long: if rise { PAGE } else { PART }, pic: Pic::default() });
    }
    /// The new one has all it needs, or has waited long enough: its picture can be taken.
    pub fn fade_ready(&self, waits: bool) -> bool { self.fades.now.as_ref().is_some_and(|f| f.to.is_none() && (self.clock >= f.until || !f.news && !waits && self.loading.1 != self.clock)) }
    /// The numbers it waited for are there.
    pub fn fade_news(&mut self) { if let Some(f) = &mut self.fades.now { f.news = false; } }
    /// Something new came on the way: its picture may be taken once more.
    pub fn fade_again(&self) -> bool { self.fades.now.as_ref().is_some_and(|f| f.to.is_some() && f.taken < 3 && self.clock - f.since < f.long * 0.6) }
    pub fn fade_catch(&mut self, w: &BigWindow) { if let (Some(f), Ok(b)) = (&mut self.fades.now, w.window().take_snapshot()) { if b.size() == f.from.size() { let u = Under::of(&f.from, &b, f.at, self.scale, self.t.dark); f.to = Some((b, u)); f.taken += 1; } else { self.fades.now = None; } } }
    pub fn fade_stop(&mut self) { self.fades.now = None; self.fades.chosen = None; }
}

/// What lies behind both: the calm ground without words and lines, and which squares are the same in both and stay as they are.
struct Under { same: Vec<bool>, across: usize, tones: Vec<[i32; 3]> }
const SQUARE: usize = 24;
/// The part of the window in its pixels: left, top, width, height.
fn pixels(b: &Shot, at: R, k: f32) -> [usize; 4] { let (bw, bh) = (b.width() as usize, b.height() as usize); let f = |v: f32| (v * k).round().max(0.0) as usize; let (x, y) = (f(at.x).min(bw - 1), f(at.y).min(bh - 1)); [x, y, f(at.w).clamp(1, bw - x), f(at.h).clamp(1, bh - y)] }
impl Under {
    fn of(from: &Shot, to: &Shot, at: R, k: f32, dark: bool) -> Under {
        let bw = from.width() as usize; let [x, y, w, h] = pixels(from, at, k); let (a, b) = (from.as_slice(), to.as_slice()); let (across, down) = (w.div_ceil(SQUARE), h.div_ceil(SQUARE)); let best = |a: i32, b: i32| if dark { a.min(b) } else { a.max(b) };
        let (mut same, mut raw) = (vec![true; across * down], vec![[if dark { 255 } else { 0 }; 3]; across * down]);
        for n in 0..h { let l = (y + n) * bw + x; for i in 0..across { let c = i * SQUARE..((i + 1) * SQUARE).min(w); let s = n / SQUARE * across + i; let (p, q) = (&a[l + c.start..l + c.end], &b[l + c.start..l + c.end]); if p != q { same[s] = false; }
            for v in p.iter().zip(q).step_by(2) { for v in [v.0, v.1] { let o = &mut raw[s]; *o = [best(o[0], v.r as i32), best(o[1], v.g as i32), best(o[2], v.b as i32)]; } } } }
        islands(&mut same, across);
        // Softer, so no square is seen as one.
        let tones = (0..across * down).map(|s| { let (i, j) = (s % across, s / across); let mut sum = [0; 3]; let mut n = 0; for v in j.saturating_sub(1)..(j + 2).min(down) { for u in i.saturating_sub(1)..(i + 2).min(across) { for (o, c) in sum.iter_mut().zip(raw[v * across + u]) { *o += c; } n += 1; } } sum.map(|v| v / n) }).collect();
        Under { same, across, tones }
    }
    /// The ground of one line, from square to square without a step.
    fn line(&self, n: usize, w: usize, out: &mut Vec<[i32; 3]>) {
        let down = self.tones.len() / self.across; let place = |p: usize, most: usize| { let v = (p as f32 + 0.5) / SQUARE as f32 - 0.5; let i = v.floor().max(0.0) as usize; (i.min(most - 1), (i + 1).min(most - 1), ((v - i as f32).clamp(0.0, 1.0) * 256.0) as i32) };
        let (j, jj, v) = place(n, down); let at = |i: usize| -> [i32; 3] { let (a, b) = (self.tones[j * self.across + i], self.tones[jj * self.across + i]); std::array::from_fn(|c| a[c] * 256 + (b[c] - a[c]) * v) };
        out.clear(); out.extend((0..w).map(|p| { let (i, ii, u) = place(p, self.across); (i, ii, u) }).scan((usize::MAX, usize::MAX, [0; 3], [0; 3]), |s, (i, ii, u)| { if (s.0, s.1) != (i, ii) { *s = (i, ii, at(i), at(ii)); } Some(std::array::from_fn(|c| (s.2[c] + (((s.3[c] - s.2[c]) * u) >> 8)) >> 8)) }));
    }
}
/// A few squares that are the same by chance would stand bright while all around them goes: only a large piece, such as a panel that stays, is kept.
fn islands(same: &mut [bool], across: usize) {
    let mut seen = vec![false; same.len()]; let least = (same.len() / 12).max(4);
    for s in 0..same.len() { if seen[s] || !same[s] { continue; } seen[s] = true; let mut piece = vec![s]; let mut i = 0;
        while i < piece.len() { let p = piece[i]; i += 1; let (x, y) = (p % across, p / across); for (ok, q) in [(x > 0, p.wrapping_sub(1)), (x + 1 < across, p + 1), (y > 0, p.wrapping_sub(across)), ((y + 1) * across < same.len(), p + across)] { if ok && same[q] && !seen[q] { seen[q] = true; piece.push(q); } } }
        if piece.len() < least { for p in piece { same[p] = false; } }
    }
}
/// One step between two pictures of the window, of the part that changes.
fn over(from: &Shot, to: Option<&(Shot, Under)>, at: R, k: f32, part: f32, rise: f32) -> Image {
    let bw = from.width() as usize; let [x, y, w, h] = pixels(from, at, k); let mut out = SharedPixelBuffer::<Rgb8Pixel>::new(w as u32, h as u32); let a = from.as_slice(); let part = part.clamp(0.0, 1.0);
    let soft = |v: f32| { let v = v.clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) };
    // The old one is nearly gone before the new one is all there, so words never stand on words.
    let (gone, here) = (((1.0 - soft(part / 0.6)) * 256.0).round() as i32, (soft((part - 0.15) / 0.85) * 256.0).round() as i32);
    // The edges of the panels stay where they are, only what lies between them moves.
    let low = rise * k * (1.0 - part).powi(3); let edge = 48.0 * k; let row = |n: usize| { let d = low * ((n as f32).min((h - 1 - n) as f32) / edge).min(1.0); (n as f32 - d).round().max(0.0) as usize };
    let many = if w * h > 1_500_000 { std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(2, 8) } else if w * h > 400_000 { 2 } else { 1 }; let tall = h.div_ceil(many); let plain = |v: &Rgba8Pixel| Rgb8Pixel { r: v.r, g: v.g, b: v.b };
    std::thread::scope(|s| for (i, rows) in out.make_mut_slice().chunks_mut(tall * w).enumerate() {
        let mut work = move || { let mut ground = Vec::with_capacity(w); for (j, line) in rows.chunks_mut(w).enumerate() {
            let n = i * tall + j; let old = &a[(y + n) * bw + x..][..w]; let Some((b, under)) = to else { for (o, v) in line.iter_mut().zip(old) { *o = plain(v); } continue }; let new = &b.as_slice()[(y + row(n)) * bw + x..][..w]; under.line(n, w, &mut ground);
            for (i, line) in line.chunks_mut(SQUARE).enumerate() { let from = i * SQUARE; let c = from..from + line.len(); if under.same[n / SQUARE * under.across + i] { for (o, v) in line.iter_mut().zip(&old[c]) { *o = plain(v); } } else { blend(line, &old[c.clone()], &new[c.clone()], &ground[c], (gone, here)); } }
        } };
        if (i + 1) * tall >= h { work(); } else { s.spawn(work); }
    });
    Image::from_rgb8(out)
}
fn blend(out: &mut [Rgb8Pixel], a: &[Rgba8Pixel], b: &[Rgba8Pixel], ground: &[[i32; 3]], (p, q): (i32, i32)) {
    let f = |a: u8, b: u8, g: i32| (g + (((a as i32 - g) * p + (b as i32 - g) * q) >> 8)).clamp(0, 255) as u8;
    for (((o, a), b), g) in out.iter_mut().zip(a).zip(b).zip(ground) { *o = Rgb8Pixel { r: f(a.r, b.r, g[0]), g: f(a.g, b.g, g[1]), b: f(a.b, b.b, g[2]) }; }
}
pub fn key(what: &str) -> Id { id("fade", what) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn goes_from_one_to_the_other() {
        let of = |v: u8| { let mut b = Shot::new(40, 30); b.make_mut_slice().fill(Rgba8Pixel::new(v, v, v, 255)); b }; let (a, b) = (of(0), of(200)); let at = crate::scene::r(4.0, 2.0, 20.0, 10.0);
        let seen = |part: f32, rise: f32| { let i = over(&a, Some(&(b.clone(), Under::of(&a, &b, at, 1.0, true))), at, 1.0, part, rise).to_rgb8().unwrap(); assert_eq!((i.width(), i.height()), (20, 10)); i.as_slice()[0].r };
        assert_eq!((seen(0.0, 0.0), seen(0.5, 14.0), seen(1.0, 14.0)), (0, seen(0.5, 0.0), 200)); assert!(seen(0.3, 0.0) < seen(0.4, 0.0));
        // What is the same in both never flickers.
        for dark in [true, false] { for part in [0.1, 0.4, 0.7] { assert_eq!(over(&b, Some(&(b.clone(), Under::of(&b, &b, at, 1.0, dark))), at, 1.0, part, 14.0).to_rgb8().unwrap().as_slice()[50].r, 200); } }
        // At the edge of the window and larger than it: nothing is read from outside.
        let i = over(&a, None, crate::scene::r(30.0, 20.0, 100.0, 100.0), 1.0, 0.0, 14.0).to_rgb8().unwrap(); assert_eq!((i.width(), i.height()), (10, 10));
    }
    #[test]
    fn a_square_the_same_by_chance_goes_with_the_rest() {
        let mut v = vec![false; 200]; v[45] = true; v[46] = true; for y in 0..10 { for x in 14..20 { v[y * 20 + x] = true; } } islands(&mut v, 20);
        assert!(!v[45] && !v[46]); assert_eq!(v.iter().filter(|v| **v).count(), 60);
    }
}
