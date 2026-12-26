//! Where apps connect to: the world with light on its lines, or apps on one side and countries on the other.
use crate::{apps::waves_of, chart, graph, kit::*, scene::*, shell::{often, Answer, Cx, Job, RANGES}, text::*, world::{flat, land, lands, Dots, Land}};
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use std::collections::{HashMap, HashSet};
use tiny_skia::*;
use whoisthere_model::*;

const PERIODS: [&str; 5] = ["Live", "3 hours", "24 hours", "Week", "Month"];
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item { pub key: String, pub title: String, pub path: String, pub rx: f64, pub tx: f64, pub n: usize, pub colour: u32, /** Colour, received and sent of each kind of traffic. */ pub parts: Vec<(u32, f64, f64)> }
/// Adds talks up by something, largest first.
pub fn sum<'a>(l: impl IntoIterator<Item = &'a Talk>, key: impl Fn(&Talk) -> String) -> Vec<Item> {
    let (mut out, mut at) = (Vec::<Item>::new(), HashMap::new());
    for t in l { let k = key(t); let i = *at.entry(k.clone()).or_insert_with(|| { out.push(Item { key: k, title: t.title.clone(), path: t.path.clone(), ..Default::default() }); out.len() - 1 }); out[i].rx += t.rx; out[i].tx += t.tx; out[i].n += 1; }
    out.sort_by(|a, b| (b.rx + b.tx).total_cmp(&(a.rx + a.tx)).then(b.n.cmp(&a.n))); out
}
fn mix(c: u32, over: u32, part: f32) -> u32 { let f = |s: u32| { let (a, b) = ((c >> s & 255) as f32, (over >> s & 255) as f32); ((a * part + b * (1.0 - part)).round() as u32) << s }; f(16) | f(8) | f(0) }
/// The picture without what moves on it is kept; the lights are put on a copy.
fn picture(m: &Pixmap) -> SharedPixelBuffer<Rgb8Pixel> { let mut b = SharedPixelBuffer::<Rgb8Pixel>::new(m.width(), m.height()); for (o, p) in b.make_mut_slice().iter_mut().zip(m.pixels()) { *o = Rgb8Pixel { r: p.red(), g: p.green(), b: p.blue() }; } b }
/// A round light with soft edges.
fn light(b: &mut [Rgb8Pixel], w: usize, x: f32, y: f32, r: f32, c: u32, a: f32) {
    let h = b.len() / w.max(1); let (x0, x1) = ((x - r - 1.0).max(0.0) as usize, ((x + r + 2.0).max(0.0) as usize).min(w)); let (y0, y1) = ((y - r - 1.0).max(0.0) as usize, ((y + r + 2.0).max(0.0) as usize).min(h));
    for j in y0..y1 { for i in x0..x1 { let d = r + 0.5 - (i as f32 + 0.5 - x).hypot(j as f32 + 0.5 - y); if d > 0.0 { let p = &mut b[j * w + i]; let v = mix(c, (p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32, a * d.min(1.0)); *p = Rgb8Pixel { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8 }; } } }
}

#[derive(Default)]
pub struct World { items: Vec<Item>, lan: bool, pub chosen: Option<String>, over: Option<&'static str>, z: f32, c: (f32, f32), goal: Option<(f32, f32, f32)>, from: Option<(f32, f32, f32, f32)>, small: bool, dots: Dots, base: Option<(u64, SharedPixelBuffer<Rgb8Pixel>)>, went: HashMap<String, f64>, last: f64, frame: u64, at: (R, R) }
impl World {
    pub fn new() -> World { World { z: 1.0, c: (0.0, World::ends().2), ..Default::default() } }
    pub fn small() -> World { World { small: true, ..World::new() } }
    /// How wide and high all of it is, and its middle.
    fn ends() -> (f32, f32, f32) { let (t, l) = (flat(0.0, 84.0).1, flat(0.0, -57.0).1); (flat(180.0, 0.0).0 * 2.0, l - t, (l + t) / 2.0) }
    pub fn data(&mut self, t: &Tones, talks: &[Talk], kinds: bool) {
        let all = sum(talks, |t| t.country.clone()); self.lan = all.iter().any(|i| i.key == "LAN");
        self.items = all.into_iter().filter(|i| land(&i.key).is_some()).map(|mut i| { i.colour = land_colour(&i.key, t); if kinds { i.parts = sum(talks.iter().filter(|t| t.country == i.key), |t| proto(t.port, t.udp).to_string()).into_iter().take(4).map(|p| (t.kinds[PROTOS[p.key.parse::<usize>().unwrap_or(4)].1], p.rx, p.tx)).collect(); i.colour = i.parts[0].0; } else { i.parts = vec![(i.colour, i.rx, i.tx)]; } i }).collect();
    }
    fn size(&self, i: &Item) -> f32 { let most = self.items.iter().map(|i| i.rx + i.tx).fold(0.0, f64::max); (if most > 0.0 { (i.rx + i.tx) / most } else { i.n as f64 / self.items.iter().map(|i| i.n).max().unwrap_or(1) as f64 }).sqrt() as f32 }
    fn k1(room: &R) -> f32 { let (w, h, _) = World::ends(); (room.w / w * 1.1).min(room.h / h).max(20.0) }
    pub fn zoom(&mut self, by: f32, at: Option<(f32, f32)>) {
        let room = self.at.1; let k = World::k1(&room); let mid = (room.x + room.w / 2.0, room.y + room.h / 2.0); let (x, y) = at.unwrap_or(mid); let (z, cx, cy) = self.goal.unwrap_or((self.z, self.c.0, self.c.1)); let new = (z * by).clamp(1.0, 14.0); let (px, py) = ((x - mid.0) / k, (y - mid.1) / k);
        self.goal = Some(if new == 1.0 { (1.0, 0.0, World::ends().2) } else { (new, cx + px / z - px / new, cy + py / z - py / new) });
    }
    pub fn whole(&mut self) { self.goal = Some((1.0, 0.0, World::ends().2)); }
    fn hold(&mut self) { let (w, h, m) = World::ends(); self.c = (self.c.0.clamp(-w / 2.0, w / 2.0), self.c.1.clamp(m - h / 2.0, m + h / 2.0)); }
    /// Draws into `at`. The world stands in the middle of `room`. True: a country was chosen or let go.
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, room: R) -> bool {
        let t = ui.t; let at = r(at.x.round(), at.y.round(), at.w.floor(), at.h.floor()); self.at = (at, room); if at.w < 40.0 || at.h < 40.0 { return false; } let key = id("world", self.small);
        let hit = ui.hit_as(key, at, if self.small { 0 } else if self.over.is_some_and(|c| self.items.iter().any(|i| i.key == c)) { 1 } else { 2 }); let mut picked = false; let k1 = World::k1(&room);
        if !self.small {
            if ui.began(key) { self.from = Some((self.c.0, self.c.1, 0.0, 0.0)); }
            if hit.held { if let Some((x, y, moved, _)) = self.from { let (dx, dy) = (ui.mouse.0 - ui.from.0, ui.mouse.1 - ui.from.1); if moved > 0.0 || dx.hypot(dy) > 5.0 { self.goal = None; self.c = (x - dx / (k1 * self.z), y - dy / (k1 * self.z)); self.hold(); self.from = Some((x, y, 1.0, 0.0)); } } }
            if hit.click && self.from.is_none_or(|f| f.2 == 0.0) { let new = self.over.filter(|c| self.items.iter().any(|i| i.key == *c) && self.chosen.as_deref() != Some(c)).map(String::from); if new != self.chosen { self.chosen = new; picked = true; } } if !hit.held { self.from = None; }
            if hit.twice { self.zoom(2.0, Some(ui.mouse)); } let step = 60.0 / (k1 * self.z); let by = match ui.keys.as_str() { "\u{f702}" => (-step, 0.0), "\u{f703}" => (step, 0.0), "\u{f700}" => (0.0, -step), "\u{f701}" => (0.0, step), _ => (0.0, 0.0) }; if by != (0.0, 0.0) { self.c = (self.c.0 + by.0, self.c.1 + by.1); self.hold(); } match ui.keys.as_str() { "+" | "=" => self.zoom(1.5, None), "-" => self.zoom(1.0 / 1.5, None), "0" => self.whole(), _ => {} }
        }
        let passed = (cx.now - self.last).clamp(0.0, 0.1); self.last = cx.now;
        if let Some((z, x, y)) = self.goal { let f = 1.0 - (-passed as f32 * 14.0).exp(); self.z += (z - self.z) * f; self.c = (self.c.0 + (x - self.c.0) * f, self.c.1 + (y - self.c.1) * f); if (z - self.z).abs() < 0.004 && (x - self.c.0).abs() < 0.001 && (y - self.c.1).abs() < 0.001 { self.z = z; self.c = (x, y); self.goal = None; } self.hold(); }
        let k = k1 * self.z; let o = (room.x + room.w / 2.0 - self.c.0 * k, room.y + room.h / 2.0 - self.c.1 * k); let moving = self.goal.is_some() || self.from.is_some_and(|f| f.2 > 0.0);
        // Which country is under the pointer? Small ones are hard to hit.
        let was = self.over; self.over = if !hit.over || moving { None } else { let near = self.items.iter().filter_map(|i| land(&i.key)).map(|l| (l, (l.mid.0 * k + o.0 - ui.mouse.0).hypot(l.mid.1 * k + o.1 - ui.mouse.1))).filter(|d| d.1 < 14.0).min_by(|a, b| a.1.total_cmp(&b.1)); near.map(|n| n.0.code).or_else(|| { let (x, y) = ((ui.mouse.0 - o.0) / k, (ui.mouse.1 - o.1) / k); lands().iter().find(|l| l.has(x, y)).map(|l| l.code) }) }; if was != self.over { ui.again(0.008); }
        // The land and the lines are drawn anew only when something changed, the lights each time.
        let s = ui.scale; let home = land(&cx.here.1); let look = id("", (((k * 1000.0) as i64, (o.0 * 8.0) as i64, (o.1 * 8.0) as i64), (at.w as i32, at.h as i32, moving, t.panel, t.rx), &self.chosen, self.over, home.map(|h| h.code), self.items.iter().map(|i| (i.key.as_str(), i.colour, (self.size(i) * 10.0) as i32)).collect::<Vec<_>>()));
        let to = |p: (f32, f32)| ((p.0 * k + o.0 - at.x) * s, (p.1 * k + o.1 - at.y) * s); if self.base.as_ref().is_none_or(|b| b.0 != look) { let m = self.paint(&t, home, at, s, k, o, moving); self.base = Some((look, picture(&m))); }
        let mut b = self.base.as_ref().unwrap().1.clone(); let w = b.width() as usize; let px = b.make_mut_slice(); let mut say: Vec<(&str, (f32, f32), &str)> = vec![];
        if let Some(home) = home {
            let from = to(home.mid); let mut names: Vec<_> = self.items.iter().collect(); names.truncate(6);
            for i in &self.items {
                if i.key == home.code { continue; } let Some(l) = land(&i.key) else { continue }; let end = to(l.mid); let dim = if self.chosen.as_ref().is_some_and(|c| *c != i.key) { 0.18 } else { 1.0 }; let (top, far) = bend(from, end); let on = |p: f32| { let q = 1.0 - p; (q * q * from.0 + 2.0 * q * p * top.0 + p * p * end.0, q * q * from.1 + 2.0 * q * p * top.1 + p * p * end.1) };
                // Received comes home, sent goes out.
                let went = self.went.entry(i.key.clone()).or_default(); *went += passed / (5.0 + (far / s) as f64 * 0.009); let c = i.key.as_bytes(); let shift = (c[0] as usize * 7 + c[1] as usize * 13) as f64 % 100.0 / 100.0; let busy = i.rx + i.tx > 0.0; let mut nth = 0.0;
                for (colour, rx, tx) in &i.parts { for (part, back) in [(rx, true), (tx, false)] { if *part <= 0.0 && (busy || back) { continue; } let p = ((*went + shift + if back { 0.5 } else { 0.0 } + nth * 0.17) % 1.0) as f32; nth += 1.0; for n in 0..6 { let q = p - n as f32 * 0.012; if q >= 0.0 { let (x, y) = on(if back { 1.0 - q } else { q }); light(px, w, x, y, (2.7 - n as f32 * 0.3) * s, colour & 0xff_ffff, (1.0 - n as f32 / 6.0) * dim); } } } }
                let size = 2.5 + 2.0 * self.size(i); dot(px, w, end, size * s, s, i.colour, &t, dim); if !self.small && dim == 1.0 && (self.z > 2.5 || self.over == Some(l.code) || self.chosen.as_deref() == Some(l.code) || names.iter().any(|n| n.key == i.key)) { say.push((name_of(l.code), end, l.code)); }
            }
            dot(px, w, from, 4.0 * s, s, t.ink, &t, 1.0);
            if !self.small && self.lan { let p = (cx.now / 4.5 % 1.0) as f32; for q in [p, 1.0 - (p + 0.5) % 1.0] { light(px, w, from.0, from.1 + (7.0 + 32.0 * q) * s, 1.9 * s, t.ink & 0xff_ffff, 0.9); } }
        }
        self.frame += 1; let p = ui.kept(id("world picture", self.small), self.frame, |_| Image::from_rgb8(b)); ui.picture(at, p, true, 0); ui.again(0.04); if moving { ui.again(0.008); }
        if self.small { return picked; }
        // Names beside their places, on the first side that is free. When none is, the name is left out.
        ui.layer(at); let mut full: Vec<R> = vec![];
        if let Some(h) = home {
            let p = to(h.mid); let (x, y) = (at.x + p.0 / s, at.y + p.1 / s); if self.lan { let c = r(x - 15.0, y + 39.0, 30.0, 30.0); ui.rect(r(x, y + 7.0, 1.0, 32.0), t.soft, 0, 0.0); ui.rect(c, t.panel, t.hair2, 8.0); ui.sign("router", c.x + 5.0, c.y + 5.0, 20.0, t.ink); full.push(c); name(ui, "Own network", (x + 8.0, y + 54.0), "", &at, &mut full); }
            name(ui, "This computer", (x, y), "", &at, &mut full);
        }
        for (text, p, code) in say { name(ui, text, (at.x + p.0 / s, at.y + p.1 / s), code, &at, &mut full); } ui.close();
        if let Some(c) = self.over { let mut l = vec![(name_of(c).to_string(), 0, false)]; match self.items.iter().find(|i| i.key == c) { Some(i) => { if i.rx + i.tx > 0.0 { l.push((format!("{} received", bytes(i.rx)), t.rx, false)); l.push((format!("{} sent", bytes(i.tx)), t.tx, false)); } l.push((format!("{} {}", i.n, if i.n == 1 { "connection" } else { "connections" }), 0, false)); } None => l.push(("Nothing talked to this country".into(), 0, false)) } ui.tip(&l); }
        picked
    }
    #[allow(clippy::too_many_arguments)]
    fn paint(&mut self, t: &Tones, home: Option<&'static Land>, at: R, s: f32, k: f32, o: (f32, f32), moving: bool) -> Pixmap {
        let bg = if self.small { t.bar } else { t.panel } & 0xff_ffff; let mut m = Pixmap::new((at.w * s) as u32, (at.h * s) as u32).unwrap(); m.fill(Color::from_rgba8((bg >> 16) as u8, (bg >> 8) as u8, bg as u8, 255)); let (w, h) = (m.width() as i32, m.height() as i32);
        let gap = Dots::gap(k); let rad = gap * k * 0.35 * s; let n = (rad * 2.0).ceil() as i32 + 1; let (l0, l1, t0, t1) = ((at.x - o.0) / k - gap, (at.right() - o.0) / k + gap, (at.y - o.1) / k - gap, (at.low() - o.1) / k + gap);
        for l in lands() {
            if l.edges[2] < l0 || l.edges[0] > l1 || l.edges[3] < t0 || l.edges[1] > t1 { continue; }
            let i = self.items.iter().find(|i| i.key == l.code); let here = home.is_some_and(|h| h.code == l.code); let over = self.over == Some(l.code);
            let (c, a) = match i { Some(i) => (i.colour, match &self.chosen { Some(c) => if c == l.code { 1.0 } else { 0.22 }, None => if over { 1.0 } else { 0.38 + 0.5 * self.size(i) } }), None if here => (t.soft, if self.chosen.is_some() { 0.22 } else { 0.75 }), None => (t.land, if over { 0.7 } else { 1.0 }) };
            // One dot for each of sixteen places between the pixels: they stay round, and drawing them is only copying.
            let stamps: Vec<Vec<PremultipliedColorU8>> = (0..16).map(|q| { let (fx, fy) = ((q % 4) as f32 / 4.0, (q / 4) as f32 / 4.0); (0..n * n).map(|p| { let d = (rad + 0.5 - ((p % n) as f32 + 0.5 - rad - fx).hypot((p / n) as f32 + 0.5 - rad - fy)).clamp(0.0, 1.0); let v = mix(c & 0xff_ffff, bg, a * d); ColorU8::from_rgba((v >> 16) as u8, (v >> 8) as u8, v as u8, if d > 0.0 { 255 } else { 0 }).premultiply() }).collect() }).collect(); let dots = self.dots.of(l, gap); let px = m.pixels_mut();
            for d in dots { if d.0 <= l0 || d.0 >= l1 || d.1 <= t0 || d.1 >= t1 { continue; } let (x, y) = ((d.0 * k + o.0 - at.x) * s - rad, (d.1 * k + o.1 - at.y) * s - rad); let (xi, yi) = (x.floor() as i32, y.floor() as i32); let st = &stamps[(((y - yi as f32) * 4.0) as usize).min(3) * 4 + (((x - xi as f32) * 4.0) as usize).min(3)]; for j in 0..n { let yy = yi + j; if yy < 0 || yy >= h { continue; } for q in 0..n { let xx = xi + q; let p = st[(j * n + q) as usize]; if xx >= 0 && xx < w && p.alpha() > 0 { px[(yy * w + xx) as usize] = p; } } } }
            // A thin border shows the true shape: of every country that counts, and of all once they are large.
            if !moving && (i.is_some() || here || k > 700.0) { let mut b = PathBuilder::new(); for r in &l.rings { for (n, p) in r.iter().enumerate() { let (x, y) = (((p.0 * k + o.0 - at.x) * s), ((p.1 * k + o.1 - at.y) * s)); if n == 0 { b.move_to(x, y) } else { b.line_to(x, y) } } b.close(); } if let Some(p) = b.finish() { m.stroke_path(&p, &chart::paint(c & 0xff_ffff, (a * 230.0) as u8), &Stroke { width: 0.8 * s, ..Default::default() }, Transform::identity(), None); } }
        }
        if let Some(h) = home { let to = |p: (f32, f32)| ((p.0 * k + o.0 - at.x) * s, (p.1 * k + o.1 - at.y) * s); let from = to(h.mid); for i in &self.items {
            if i.key == h.code { continue; } let Some(l) = land(&i.key) else { continue }; let end = to(l.mid); let (top, _) = bend(from, end); let mut b = PathBuilder::new(); b.move_to(from.0, from.1); b.quad_to(top.0, top.1, end.0, end.1); let Some(p) = b.finish() else { continue };
            let own = self.chosen.as_ref() == Some(&i.key); let dim = if self.chosen.is_some() && !own { 0.18 } else { 1.0 }; let bright = own || self.chosen.is_none() && self.size(i) > 0.75; let c = i.colour & 0xff_ffff;
            if own { m.stroke_path(&p, &chart::paint(c, 40), &Stroke { width: 7.0 * s, ..Default::default() }, Transform::identity(), None); } m.stroke_path(&p, &chart::paint(c, ((if bright { 0.95 } else { 0.55 }) * dim * 255.0) as u8), &Stroke { width: if bright { 1.8 } else { 1.1 } * s, ..Default::default() }, Transform::identity(), None);
        } }
        m
    }
}
/// Where the line to a country is highest, and how far it is.
fn bend(a: (f32, f32), b: (f32, f32)) -> ((f32, f32), f32) { let far = (a.0 - b.0).hypot(a.1 - b.1); (((a.0 + b.0) / 2.0, a.1.min(b.1) - far * 0.22 + (a.1 - b.1).abs() * 0.2), far) }
fn dot(px: &mut [Rgb8Pixel], w: usize, (x, y): (f32, f32), size: f32, s: f32, c: u32, t: &Tones, dim: f32) { light(px, w, x, y, size + 5.0 * s, c & 0xff_ffff, 0.22 * dim); light(px, w, x, y, size + 1.5 * s, t.page & 0xff_ffff, dim); light(px, w, x, y, size, c & 0xff_ffff, dim); }
fn name(ui: &mut Ui, text: &str, (x, y): (f32, f32), code: &str, at: &R, full: &mut Vec<R>) {
    let t = ui.t; let more = if code.is_empty() { 0.0 } else { 23.0 }; let (w, h) = (wide(text, 12.0, B) + 16.0 + more, 22.0); if !at.has((x, y)) { return; }
    let Some(c) = [(x + 10.0, y - 11.0), (x - w - 10.0, y - 11.0), (x - w / 2.0, y + 10.0), (x - w / 2.0, y - 32.0)].into_iter().map(|(a, b)| r(a.round(), b.round(), w, h)).find(|c| c.x > at.x + 4.0 && c.right() < at.right() - 4.0 && full.iter().all(|f| { let b = f.both(c); b.w <= 0.0 || b.h <= 0.0 })) else { return };
    full.push(c); ui.rect(c, t.panel, t.hair2, 6.0); if !code.is_empty() { ui.place(code, c.x + 7.0, c.mid(), 17.0); } ui.text(r(c.x + 7.0 + more, c.y, c.w, c.h), text, 12.0, t.ink, B, AL);
}

pub struct Map { lines: bool, kinds: bool, range: usize, talks: Vec<Talk>, waves: HashMap<String, Vec<[f64; 2]>>, world: World, flow: Flow, want: Option<String> }
impl Default for Map { fn default() -> Map { Map { lines: false, kinds: false, range: 0, talks: vec![], waves: HashMap::new(), world: World::new(), flow: Flow::default(), want: None } } }
impl Map {
    pub fn setting(&mut self, key: &str, v: &str) { if key == "mapView" { self.lines = v == "lines"; } else { self.kinds = v == "kind"; } }
    pub fn zoom(&mut self, by: f32, x: f32, y: f32) { if !self.lines { self.world.zoom(by, Some((x, y))); } }
    pub fn choose(&mut self, c: Option<String>) { self.lines = false; self.want = c; }
    pub fn got(&mut self, what: &str, a: Answer) { match (what, a) { ("talks", Answer::Reply(Reply::Talks(l))) => self.talks = l, ("waves", Answer::Reply(Reply::Waves(m))) => self.waves = waves_of(m), _ => {} } }
    /// What is open now, and what was counted in the last minute.
    fn now(&self, cx: &Cx) -> Vec<Talk> {
        if self.range > 0 { return self.talks.clone(); } let Some(s) = &cx.shot else { return vec![] }; let paths: HashMap<&str, &str> = s.procs.iter().map(|p| (p.app.as_str(), p.path.as_str())).collect(); let mut l = self.talks.clone(); let had: HashSet<(String, String, u16)> = l.iter().map(|t| (t.app.clone(), t.ip.clone(), t.port)).collect();
        for c in s.conns.iter().filter(|c| !c.remote.is_empty() && !had.contains(&(c.app.clone(), c.remote.clone(), c.remote_port))) { l.push(Talk { app: c.app.clone(), title: c.title.clone(), path: paths.get(c.app.as_str()).unwrap_or(&"").to_string(), remote: c.host.clone().unwrap_or(c.remote.clone()), ip: c.remote.clone(), country: c.country.clone(), port: c.remote_port, udp: c.udp, ..Default::default() }); } l.retain(|t| !t.ip.is_empty()); l
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; let secs = if self.range == 0 { 60 } else { RANGES[self.range].0 }; let to = cx.now.ceil() as i64; cx.every("map", "talks", if self.range == 0 { 1.0 } else { often(secs) }, || Job::Ask(Request::Talks { from: to - secs, to, app: None }));
        if self.world.chosen.is_some() { cx.every("map", "waves", if self.range == 0 { 2.0 } else { 30.0 }, || Job::Ask(Request::Waves { secs, lines: true, app: None })); } let talks = self.now(cx); if self.want.is_some() { self.world.chosen = self.want.take(); }
        ui.panel(at); let mut bar = r(at.x + 14.0, at.y + 10.0, at.w - 28.0, 44.0); if let Some(i) = ui.pick_l("map view", &mut bar, &["Map", "Lines"], self.lines as usize) { self.lines = i == 1; cx.save("mapView", &serde_json::json!(if self.lines { "lines" } else { "map" })); }
        if let Some(i) = ui.pick_l("map paint", &mut bar, &["Colour by country", "By protocol"], self.kinds as usize) { self.kinds = i == 1; cx.save("mapPaint", &serde_json::json!(if self.kinds { "kind" } else { "land" })); }
        if let Some(i) = ui.pick_r("map range", &mut bar, &PERIODS, self.range) { self.range = i; self.talks.clear(); self.waves.clear(); cx.stale("map", "talks"); cx.stale("map", "waves"); }
        if self.kinds && bar.w > 300.0 { let mut x = bar.x + 6.0; for (n, c) in PROTOS { ui.dot(x + 4.0, bar.mid(), 8.0, t.kinds[c]); ui.word(r(x + 14.0, bar.y, 70.0, bar.h), n, 13.0, t.soft); x += wide(n, 13.0, W) + 32.0; } }
        let mut body = r(at.x + 1.0, at.y + 60.0, at.w - 2.0, at.h - 61.0); let side = body.cut_right(352.0).inset(12.0, 0.0); let side = r(side.x, side.y, side.w, side.h - 12.0);
        if self.lines { if let Some(a) = self.flow.draw(ui, cx, body.inset(14.0, 4.0), &talks, self.kinds) { cx.open = Some(a); } } else {
            self.world.data(&t, &talks, self.kinds); if self.world.draw(ui, cx, body, r(body.x + 16.0, body.y + 6.0, body.w - 32.0, body.h - 24.0)) { cx.stale("map", "waves"); self.waves.clear(); }
            for (i, (s, n)) in [("plus", "Zoom in"), ("min", "Zoom out"), ("home", "Whole world")].into_iter().enumerate() { let c = r(body.x + 14.0, body.low() - 126.0 + i as f32 * 38.0, 36.0, 36.0); ui.rect(c, t.panel, t.hair2, 8.0); let h = ui.spot(id("map tool", i), c, n, 8.0, 0, t.raise); ui.sign(s, c.x + 10.0, c.y + 10.0, 16.0, t.ink); if h.over { ui.tip(&[(n.into(), 0, false)]); } if h.click { match i { 0 => self.world.zoom(1.6, None), 1 => self.world.zoom(1.0 / 1.6, None), _ => self.world.whole() } } }
        }
        // The same countries as a list.
        let c = self.world.chosen.clone(); ui.rect(side, t.bar, t.hair2, 11.0); let mut p = side.inset(16.0, 12.0); let own: Vec<&Talk> = talks.iter().filter(|t| c.as_ref().is_none_or(|c| t.country == *c)).collect(); let all = sum(&talks, |t| t.country.clone()); let far = all.iter().filter(|i| i.key.len() == 2).count();
        let h = p.cut_top(26.0); if let Some(c) = &c { ui.place(c, h.x, h.mid(), 24.0); ui.text(r(h.x + 33.0, h.y, h.w - 130.0, h.h), name_of(c), 16.0, t.ink, B, AL); if ui.link(id("all countries", 0), h.right() - 88.0, h.y + 3.0, "All countries") { self.world.chosen = None; } } else { ui.text(h, &format!("{far} {}", if far == 1 { "country" } else { "countries" }), 16.0, t.ink, B, AL); }
        let (rx, tx) = own.iter().fold((0.0, 0.0), |s, t| (s.0 + t.rx, s.1 + t.tx)); p.cut_top(8.0); let f = p.cut_top(46.0); ui.figure(f.x, f.y, "Received", &bytes(rx), t.rx); ui.figure(f.x + f.w / 2.0, f.y, "Sent", &bytes(tx), t.tx); let b = p.cut_top(18.0); ui.two_bar(r(b.x, b.y + 5.0, b.w, 4.0), rx, tx, rx + tx, t.rx);
        let list = r(side.x + 6.0, p.y, side.w - 10.0, side.low() - p.y - 8.0); let items = if c.is_some() { sum(own.iter().copied(), |t| format!("{}\n{}", t.app, t.remote)) } else { all }; if items.is_empty() { ui.none(list, "No connection in this time."); return; }
        let most = items.iter().map(|i| i.rx + i.tx).fold(0.0, f64::max); let mut pick = None; let h = if c.is_some() { 54.0 } else { 48.0 }; let small = ui.small; let waves = &self.waves;
        ui.scroll(id("map list", c.is_some()), list, items.len().min(200) as f32 * h, |ui, p| for (k, i) in items.iter().take(200).enumerate() {
            let q = r(p.x, p.y + k as f32 * h, p.w - 8.0, h - 2.0); if !ui.seen(q) { continue; } let value = amount(i.rx, i.tx, i.n);
            if c.is_some() {
                let (app, remote) = i.key.split_once('\n').unwrap_or((&i.key, "")); if ui.spot(id("map talk", &i.key), q, &i.title, 8.0, 0, t.raise).click { cx.open = Some(app.into()); } cx.icon(ui, &i.path, q.x + 10.0, q.mid(), 26.0); let w = q.w - 46.0 - 146.0; ui.word(r(q.x + 46.0, q.y + 7.0, w, 20.0), &i.title, 14.0, t.ink); ui.word(r(q.x + 46.0, q.y + 27.0, w, 17.0), if remote == "others" { "Other servers" } else { remote }, 12.0, t.soft);
                if let Some(v) = waves.get(&i.key) { ui.wave(id("map wave", &i.key), r(q.right() - 138.0, q.mid() - 12.0, 54.0, 24.0), v, small); } ui.num(r(q.right() - 82.0, q.y, 74.0, q.h), &value, 13.0, t.soft);
            } else {
                let there = i.key.len() == 2; if there { if ui.spot(id("map land", &i.key), q, name_of(&i.key), 8.0, 0, t.raise).click { pick = Some(i.key.clone()); } } ui.place(&i.key, q.x + 10.0, q.y + 19.0, 24.0); ui.word(r(q.x + 44.0, q.y + 7.0, q.w - 140.0, 24.0), name_of(&i.key), 14.0, t.ink); ui.num(r(q.right() - 98.0, q.y + 7.0, 90.0, 24.0), &value, 13.0, t.soft); let ink = if there { land_colour(&i.key, &t) } else { t.soft }; if most > 0.0 { ui.two_bar(r(q.x + 44.0, q.low() - 9.0, q.w - 52.0, 3.0), i.rx, i.tx, most, ink); }
            }
        });
        if let Some(c) = pick { self.world.chosen = Some(c); self.lines = false; self.waves.clear(); cx.stale("map", "waves"); }
    }
}

/// Apps on one side, countries on the other, and a line for everything they have to do with each other.
#[derive(Default)]
struct Flow { kept: [Vec<String>; 2], held: Option<(usize, String)>, base: Option<(u64, SharedPixelBuffer<Rgb8Pixel>)>, frame: u64 }
impl Flow {
    /// Gives back the app that was pressed.
    fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, talks: &[Talk], kinds: bool) -> Option<String> {
        const MORE: &str = "\0"; let t = ui.t; if talks.is_empty() { ui.none(at, "No connection in this time."); return None; } let room = ((at.h / 46.0) as usize).max(3); let land_of = |t: &Talk| if t.country.is_empty() { "?".to_string() } else { t.country.clone() }; let ends = [sum(talks, |t| t.app.clone()), sum(talks, land_of)];
        // Keeps the order as long as the same ones are there: names that jump every second can not be read.
        for (kept, l) in self.kept.iter_mut().zip(&ends) { let show: Vec<String> = l.iter().take(if l.len() > room { room - 1 } else { room }).map(|i| i.key.clone()).collect(); if show.len() != kept.len() || show.iter().any(|k| !kept.contains(k)) { *kept = show; } }
        let mut open = None; let mut over = None; let wide1 = (at.w * 0.27).clamp(170.0, 290.0); let mut mids: [HashMap<String, f32>; 2] = Default::default();
        for side in 0..2 {
            let mut l: Vec<(String, Option<&Item>)> = self.kept[side].iter().map(|k| (k.clone(), ends[side].iter().find(|i| i.key == *k))).collect(); let rest = ends[side].len() - l.len().min(ends[side].len()); if rest > 0 { l.push((MORE.into(), None)); } let step = (at.h / l.len() as f32).min(69.0); let top = at.y + (at.h - step * l.len() as f32) / 2.0;
            for (i, (k, item)) in l.into_iter().enumerate() {
                let y = top + step * (i as f32 + 0.5); mids[side].insert(k.clone(), y - at.y); let c = r(if side == 0 { at.x } else { at.right() - wide1 }, (y - 20.0).round(), wide1 - 6.0, 40.0); let Some(item) = item else { ui.sign("more", c.x + 14.0, c.mid() - 8.0, 16.0, t.soft); ui.word(r(c.x + 46.0, c.y, c.w - 50.0, c.h), &format!("{rest} more {}", if side == 0 { "apps" } else { "countries" }), 14.0, t.soft); continue };
                let on = self.held.as_ref() == Some(&(side, k.clone())); let name = if side == 0 { item.title.as_str() } else if k == "?" { "Unknown" } else { name_of(&k) }; let hit = ui.spot_on(id("flow", (side, &k)), c, name, 8.0, if on { t.chosen } else { 0 }, t.raise, on); if hit.over { over = Some((side, k.clone())); } if hit.click { if side == 0 { open = Some(k.clone()); } else { self.held = if on { None } else { Some((side, k.clone())) }; } }
                if side == 0 { cx.icon(ui, &item.path, c.x + 10.0, c.mid(), 24.0); } else { ui.place(&k, c.x + 10.0, c.mid(), 24.0); } ui.word(r(c.x + 46.0, c.y, c.w - 132.0, c.h), name, 14.0, t.ink); ui.num(r(c.right() - 90.0, c.y, 82.0, c.h), &amount(item.rx, item.tx, item.n), 13.0, t.soft);
            }
        }
        let mut links = std::collections::BTreeMap::<(String, String, usize), (f64, f64, usize)>::new(); for a in talks { let pick = |side: usize, k: String| if self.kept[side].contains(&k) { k } else { MORE.to_string() }; let e = links.entry((pick(0, a.app.clone()), pick(1, land_of(a)), if kinds { proto(a.port, a.udp) } else { 9 })).or_default(); *e = (e.0 + a.rx, e.1 + a.tx, e.2 + 1); }
        let known = links.values().any(|l| l.0 + l.1 > 0.0); let weight = |l: &(f64, f64, usize)| if known { (l.0 + l.1).sqrt() + l.2 as f64 * 0.5 } else { l.2 as f64 }; let most = links.values().map(weight).fold(1.0, f64::max); struct Line { a: String, b: String, c: u32, w: f32, y: [f32; 2], rx: f64, tx: f64 }
        let mut l: Vec<Line> = links.iter().filter(|(k, _)| mids[0].contains_key(&k.0) && mids[1].contains_key(&k.1)).map(|(k, v)| Line { c: if kinds { t.kinds[PROTOS[k.2].1] } else if k.1 == MORE { t.faint } else { land_colour(&k.1, &t) }, a: k.0.clone(), b: k.1.clone(), w: (1.2 + 12.0 * weight(v) / most) as f32, y: [0.0; 2], rx: v.0, tx: v.1 }).collect();
        // Lines leave in the order in which they arrive, so they cross as little as possible.
        let mut stops = vec![]; for side in 0..2 { for (k, mid) in &mids[side] { let mut own: Vec<usize> = (0..l.len()).filter(|i| if side == 0 { l[*i].a == *k } else { l[*i].b == *k }).collect(); own.sort_by(|a, b| { let o = |i: &usize| if side == 0 { mids[1][&l[*i].b] } else { mids[0][&l[*i].a] }; o(a).total_cmp(&o(b)) }); let total: f32 = own.iter().map(|i| l[*i].w + 1.0).sum(); let mut y = mid - total / 2.0; for i in own { l[i].y[side] = y + l[i].w / 2.0; y += l[i].w + 1.0; } if total > 0.0 { stops.push((side, *mid, total.max(6.0), if side == 1 && !kinds && k != MORE { land_colour(k, &t) } else { t.soft })); } } }
        let mid = r((at.x + wide1).round(), at.y.round(), (at.w - 2.0 * wide1).floor(), at.h.floor()); if mid.w < 40.0 { return open; } let s = ui.scale; let (w, h) = ((mid.w * s) as u32, (mid.h * s) as u32); let focus = over.or(self.held.clone()); let lit = |l: &Line| focus.as_ref().is_none_or(|f| if f.0 == 0 { l.a == f.1 } else { l.b == f.1 });
        let look = id("", (w, h, l.iter().map(|l| (l.c, (l.w * 10.0) as i32, (l.y[0] * 4.0) as i32, (l.y[1] * 4.0) as i32)).collect::<Vec<_>>(), &focus, t.panel));
        if self.base.as_ref().is_none_or(|b| b.0 != look) {
            let mut m = Pixmap::new(w, h).unwrap(); let bg = t.panel; m.fill(Color::from_rgba8((bg >> 16) as u8, (bg >> 8) as u8, bg as u8, 255)); let half = mid.w / 2.0;
            for l in &l { let mut b = PathBuilder::new(); b.move_to(0.0, l.y[0]); b.cubic_to(half, l.y[0], half, l.y[1], mid.w, l.y[1]); if let Some(p) = b.finish() { m.stroke_path(&p, &chart::paint(l.c & 0xff_ffff, if !lit(l) { 15 } else if focus.is_some() { 153 } else { 90 }), &Stroke { width: l.w, ..Default::default() }, Transform::from_scale(s, s), None); } }
            for (side, y, tall, c) in stops { graph::flat(&mut m, [if side == 0 { 0 } else { w as i32 - (3.0 * s) as i32 }, ((y - tall / 2.0) * s) as i32, (3.0 * s) as i32, (tall * s) as i32], c & 0xff_ffff, 255); } self.base = Some((look, picture(&m)));
        }
        let mut b = self.base.as_ref().unwrap().1.clone(); let px = b.make_mut_slice();
        for (n, l) in l.iter().enumerate().filter(|l| lit(l.1)) {
            let half = mid.w / 2.0; let on = |q: f32| { let y = 1.0 - q; (3.0 * y * y * q * half + 3.0 * y * q * q * half + q * q * q * mid.w, y * y * y * l.y[0] + 3.0 * y * y * q * l.y[0] + 3.0 * y * q * q * l.y[1] + q * q * q * l.y[1]) }; let busy = l.rx + l.tx > 0.0;
            // Received comes to the app, sent goes to the country. Without bytes one quiet point shows that the line is open.
            let mut run = |many: usize, back: bool, slow: f64| for i in 0..many { let q = ((cx.now / slow + n as f64 * 0.37 + i as f64 / many as f64) % 1.0) as f32; for k in 0..5 { let z = q - k as f32 * 0.008; if z < 0.0 { continue; } let (x, y) = on(if back { 1.0 - z } else { z }); light(px, w as usize, x * s, y * s, ((1.5 + l.w * 0.12).min(3.0) - k as f32 * 0.25) * s, l.c & 0xff_ffff, (1.0 - k as f32 / 5.0) * 0.95); } };
            if l.rx > 0.0 { run(1 + (l.w / 5.0).round() as usize, true, 9.0); } if l.tx > 0.0 || !busy { run(1 + if busy { (l.w / 9.0).round() as usize } else { 0 }, false, if busy { 11.0 } else { 15.0 }); }
        }
        self.frame += 1; let p = ui.kept(id("flow picture", 0), self.frame, |_| Image::from_rgb8(b)); ui.picture(mid, p, true, 0); ui.again(0.04); open
    }
}
