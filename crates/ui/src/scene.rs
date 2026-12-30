// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What every page is drawn with. A page says each time what is seen and asks at once whether it was pressed;
//! only what is different from the last time reaches the screen. It knows points, not whether a mouse or a finger made them.
use crate::{chart::Kind, look, signs::sign, Area, BigWindow, El, Input, Layer};
use slint::{Color, ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, rc::Rc};

pub type Id = u64;
pub fn id(what: &str, of: impl Hash) -> Id { let mut h = DefaultHasher::new(); (what, of).hash(&mut h); h.finish() | 1 }

/// A rectangle. Pages are laid out by cutting pieces off it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w: w.max(0.0), h: h.max(0.0) } }
impl R {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn low(&self) -> f32 { self.y + self.h }
    pub fn mid(&self) -> f32 { self.y + self.h / 2.0 }
    pub fn inset(&self, x: f32, y: f32) -> R { r(self.x + x, self.y + y, self.w - 2.0 * x, self.h - 2.0 * y) }
    pub fn cut_top(&mut self, h: f32) -> R { let c = r(self.x, self.y, self.w, h.min(self.h)); self.y += c.h; self.h -= c.h; c }
    pub fn cut_low(&mut self, h: f32) -> R { let h = h.min(self.h); self.h -= h; r(self.x, self.y + self.h, self.w, h) }
    pub fn cut_left(&mut self, w: f32) -> R { let c = r(self.x, self.y, w.min(self.w), self.h); self.x += c.w; self.w -= c.w; c }
    pub fn cut_right(&mut self, w: f32) -> R { let w = w.min(self.w); self.w -= w; r(self.x + self.w, self.y, w, self.h) }
    /// One of `n` beside each other.
    pub fn col(&self, i: usize, n: usize, gap: f32) -> R { let w = (self.w - gap * (n as f32 - 1.0)) / n as f32; r(self.x + i as f32 * (w + gap), self.y, w, self.h) }
    pub fn has(&self, (x, y): (f32, f32)) -> bool { x >= self.x && x < self.right() && y >= self.y && y < self.low() }
    pub fn both(&self, o: &R) -> R { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); r(x, y, self.right().min(o.right()) - x, self.low().min(o.low()) - y) }
    pub fn centre(&self, w: f32, h: f32) -> R { r(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h) }
}

/// Words, words that stand out, numbers.
pub const W: u8 = 0; pub const B: u8 = 1; pub const N: u8 = 2;
/// Left, right, middle.
pub const AL: u8 = 0; pub const AR: u8 = 1; pub const AC: u8 = 2;

/// The colours of the theme, as 0xAARRGGBB.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tones { pub page: u32, pub panel: u32, pub bar: u32, pub raise: u32, pub hair: u32, pub hair2: u32, pub ink: u32, pub body: u32, pub soft: u32, pub faint: u32, pub land: u32, pub grid: u32, pub rx: u32, pub tx: u32, pub bad: u32, /** All is well. */ pub good: u32, pub fresh: u32, pub chosen: u32, pub dark: bool, /** Without colours. */ pub bare: bool, pub fx: look::Fx, /** For kinds of files and of traffic. */ pub kinds: [u32; 7] }
impl Tones {
    pub fn of(theme: &str, pair: &str, fx: &str) -> Tones {
        let (t, c) = look::colours(theme, pair, fx);
        let dark = look::is_dark(theme);
        let [page, panel, bar, raise, hair, hair2, ink, body, soft, faint, land, grid] = t.map(|v| 0xff00_0000 | v);
        let kinds = if dark { [0xff7d7d7d, 0xff3f93f0, 0xffd9801f, 0xff1fa37a, 0xff9a6cf0, 0xffe0568a, 0xffa88a1a] } else { [0xffaeb5be, 0xff5a9fe6, 0xffe39a55, 0xff4bb291, 0xffa284ea, 0xffe27b9f, 0xffc2a63c] }; let bare = c.fx.ramps.is_none() && look::is_bare([c.rx, c.tx]);
        let kinds = if !bare { kinds } else if dark { [0xff85888d, 0xffb9bcc1, 0xffa0a3a8, 0xff929599, 0xffd2d5d9, 0xffacafb4, 0xffc5c8cd] } else { [0xffc9ccd1, 0xff8f949b, 0xffa9adb4, 0xff757a81, 0xffb9bdc3, 0xff9ca1a8, 0xffd3d6da] };
        let all = Tones { page, panel, bar, raise, hair, hair2, ink, body, soft, faint, land, grid, rx: 0xff00_0000 | c.rx, tx: 0xff00_0000 | c.tx, bad: if dark { 0xffe5484d } else { 0xffc42b3a }, good: if bare { 0xff00_0000 | c.rx } else if dark { 0xff3cc27e } else { 0xff17854a }, fresh: if bare { 0xff00_0000 | c.tx } else if dark { 0xffe8b04b } else { 0xffa66e00 }, chosen: 0x1a00_0000 | ink & 0xff_ffff, dark, bare, fx: c.fx, kinds }; if fx.contains("picture") { all.over_picture() } else { all }
    }
    /// The same words over a picture, where the ground is never even: the quiet ones speak up.
    pub fn over_picture(mut self) -> Tones { self.faint = look::between(self.soft, self.ink, 0.2); self.soft = look::between(self.soft, self.ink, 0.62); self.body = look::between(self.body, self.ink, 0.6); self.hair2 = look::between(self.hair2, self.ink, 0.22); self }
    /// A box on glass: thinner glass, so what lies behind both still shows.
    pub fn inner(&self) -> u32 { thin(self.bar, 0.45) }
    /// The edge of glass, and where light falls on it.
    pub fn edge(&self) -> u32 { thin(self.ink, 0.15) }
    /// Behind the one of several that is chosen, so it is found at once.
    pub fn lit(&self) -> u32 { thin(self.rx, if self.dark { 0.26 } else { 0.2 }) }
    /// Words on the colour of received.
    /// The round part of a switch. White is too bright on dark: there it is quiet while off, and dark on the colour while on.
    pub fn knob(&self, on: bool) -> u32 { if !self.dark { 0xffffffff } else if !on { self.soft } else if look::contrast(self.page, self.track()) >= 3.0 { self.page } else { self.body } }
    /// Behind what is chosen, and of the main button. Without colours on dark this is graphite: whole areas of white would blind.
    pub fn fill(&self) -> u32 { if self.dark && self.bare { 0xff4f5359 } else { self.rx } }
    /// The same under the pointer.
    pub fn fill_over(&self) -> u32 { if self.dark && self.bare { 0xff62666d } else { { let c = self.rx; let f = |s: u32| (((c >> s & 255) as f32 * 0.88) as u32) << s; 0xff00_0000 | f(16) | f(8) | f(0) } } }
    /// Behind the round part of a switch that is on.
    pub fn track(&self) -> u32 { if self.dark && self.bare { 0xff8f949b } else { self.rx } }
    /// A button that matters most and a tick: its colour, the same under the pointer, and the words on it.
    pub fn main(&self) -> (u32, u32, u32) { if self.dark { (self.fill(), self.fill_over(), self.on_fill()) } else { (self.ink, self.body, self.page) } }
    pub fn on_fill(&self) -> u32 { let c = self.fill(); let f = |s: u32| (c >> s & 255) as f32; if f(16) * 0.299 + f(8) * 0.587 + f(0) * 0.114 > 150.0 { 0xff0c0c0d } else { 0xffffffff } }
    pub fn pair(&self) -> look::Colours { look::Colours { rx: self.rx & 0xff_ffff, tx: self.tx & 0xff_ffff, line: self.hair2 & 0xff_ffff, grid: self.grid & 0xff_ffff, fx: self.fx } }
}
pub fn thin(c: u32, part: f32) -> u32 { ((part.clamp(0.0, 1.0) * 255.0) as u32) << 24 | c & 0xff_ffff }

/// A picture with a number of its own, so two of them are compared at once.
#[derive(Clone, Default)]
pub struct Pic { pub n: u64, pub i: Image }
#[derive(Clone, Default)]
pub struct Piece { pub r: R, pub fill: u32, pub line: u32, pub round: f32, pub thick: f32, pub text: String, pub size: f32, pub font: u8, pub ink: u32, pub align: u8, pub wrap: bool, pub pic: Pic, pub sharp: bool, pub tint: u32, pub say: String, pub key: i32, pub on: bool, /** Glass on the ground of the window. */ pub frost: bool }
impl PartialEq for Piece {
    fn eq(&self, o: &Piece) -> bool { self.r == o.r && self.fill == o.fill && self.line == o.line && self.round == o.round && self.thick == o.thick && self.size == o.size && self.font == o.font && self.ink == o.ink && self.align == o.align && self.wrap == o.wrap && self.pic.n == o.pic.n && self.sharp == o.sharp && self.tint == o.tint && self.key == o.key && self.on == o.on && self.frost == o.frost && self.text == o.text && self.say == o.say }
}
fn colour(c: u32) -> Color { Color::from_argb_encoded(c) }
impl Piece { fn el(&self) -> El { El { x: self.r.x, y: self.r.y, w: self.r.w, h: self.r.h, fill: colour(self.fill), line: colour(self.line), round: self.round, thick: self.thick, text: self.text.as_str().into(), size: self.size, font: self.font as i32, ink: colour(self.ink), align: self.align as i32, wrap: self.wrap, pic: self.pic.i.clone(), drawn: self.pic.n != 0, sharp: self.sharp, tint: colour(self.tint), say: self.say.as_str().into(), key: self.key, on: self.on, frost: self.frost } } }

#[derive(Clone, Copy, Default)]
pub(crate) struct Hit { id: Id, r: R, cursor: u8 }
/// What the pointer does to something.
#[derive(Clone, Copy, Default, Debug)]
pub struct Touch { pub over: bool, pub click: bool, pub held: bool, pub twice: bool, /** The other button. */ pub right: bool }
#[derive(Clone, PartialEq, Default)]
pub(crate) struct Field { id: Id, r: R, hint: String, secret: bool, stamp: i32, wanted: bool }
struct Kept { stamp: u64, pic: Pic, used: u64 }
struct Shown { r: R, els: Vec<Piece>, model: Rc<VecModel<El>> }

pub struct Ui {
    pub t: Tones, pub scale: f32, pub size: (f32, f32), pub clock: f64, pub mouse: (f32, f32), pub from: (f32, f32), pub esc: bool, pub enter: bool, pub keys: String,
    /// When something moves: how many seconds until it is drawn again.
    pub soon: f64,
    /// How charts are drawn, large and small.
    pub graph: Kind, pub small: Kind,
    /// Charts that are drawn in a way of their own, by name. `rekind`: one of them was changed just now.
    pub kinds: std::collections::BTreeMap<String, Kind>, pub rekind: bool,
    /// How long lists were the last time.
    talls: HashMap<Id, f32>, /** Where the mark behind a choice is on its way to the chosen one: place, width, when. */ pub glide: HashMap<Id, (f32, f32, f64)>, /** Since when something is on its way, and when that was last shown. */ pub loading: (f64, f64),
    pub(crate) layers: Vec<(R, Vec<Piece>)>, stack: Vec<usize>, /** One thing takes the place of another. */ pub fades: crate::fade::Fades, pub(crate) hits: Vec<Hit>, old: Vec<Hit>, pub(crate) spots: Vec<Id>, pub(crate) scrolls: Vec<(Id, R, f32)>, opened: Vec<(usize, f32, R)>, offs: HashMap<Id, f32>,
    began: Id, hot: Id, held: Id, /** The page asks something, and all behind it is soft. */ pub veiled: bool, /** The logo and what shines may move. */ pub moves: bool, /** The window is the one in use. */ pub front: bool, /** The colours of each kind of graph. */ pub own: [look::Colours; 6], /** The logo in the bar: it is on its way, since when, it has a reason to, and where it is drawn: layer, piece, place and size. */ pub roams: (bool, f64, bool), pub roam_at: Option<(usize, usize, R)>, clicked: Id, twice: Id, right: Id, focus: Id, inside: bool, ring: bool, grabbed: f32,
    count: usize, pub(crate) fields: Vec<Field>, was: Vec<Field>, texts: HashMap<Id, (String, i32)>, wanted: Id,
    /// What lies behind the sheets, and how many of them there are in this picture.
    pub back: Option<crate::texture::Back>, pub sheets: usize, /** How many grounds there were. */ pub laid: u32,
    /// The largest panel: under it the ground is left out.
    pub hole: R,
    cache: HashMap<u64, Kept>, pub(crate) serial: u64, pub(crate) turn: u64, areas_was: Vec<R>,
    shown: Vec<Shown>, top: Rc<VecModel<Layer>>, inputs: Rc<VecModel<Input>>, areas: Rc<VecModel<Area>>,
}
/// Where the bar of a list goes up and down, and how long it is. A little away from the ends, where a card is round.
fn rail(at: R, inside: f32) -> (R, f32) { let h = (at.h - 12.0).max(1.0); (r(at.right() - 13.0, at.y + 6.0, 13.0, h), (h * at.h / inside.max(1.0)).max(32.0).min(h)) }

impl Ui {
    pub fn new(w: &BigWindow) -> Ui {
        let u = Ui { t: Tones::of("ash", "sky", ""), scale: 1.0, size: (0.0, 0.0), clock: 0.0, loading: (0.0, -9.0), mouse: (-1.0, -1.0), from: (0.0, 0.0), esc: false, enter: false, keys: String::new(), soon: 9.0, graph: Kind::Line, small: Kind::Bars, kinds: Default::default(), rekind: false, talls: HashMap::new(), glide: HashMap::new(), layers: vec![], stack: vec![], fades: crate::fade::Fades::of(w), hits: vec![], old: vec![], spots: vec![], scrolls: vec![], opened: vec![], offs: HashMap::new(), began: 0, hot: 0, held: 0, veiled: false, own: Default::default(), roams: (true, 0.0, false), roam_at: None, moves: true, front: true, clicked: 0, twice: 0, right: 0, focus: 0, inside: false, ring: false, grabbed: 0.0,
            count: 0, fields: vec![], was: vec![], texts: HashMap::new(), wanted: 0, back: None, laid: 0, sheets: 0, hole: R::default(), cache: HashMap::new(), serial: 0, turn: 0, areas_was: vec![], shown: vec![], top: Default::default(), inputs: Default::default(), areas: Default::default() };
        w.set_layers(ModelRc::from(u.top.clone())); w.set_inputs(ModelRc::from(u.inputs.clone())); w.set_areas(ModelRc::from(u.areas.clone()));
        u
    }
    pub fn begin(&mut self, w: &BigWindow, clock: f64) {
        self.scale = w.window().scale_factor();
        let s = w.window().size().to_logical(self.scale);
        self.size = (s.width, s.height); self.clock = clock; self.soon = 9.0; self.turn += 1; self.sheets = 0; self.veiled = false; self.hole = R::default();
        self.fades.begin(); self.roam_at = None; self.layers.clear(); self.hits.clear(); self.spots.clear(); self.scrolls.clear(); self.opened.clear(); self.fields.clear();
        self.stack.clear(); self.layer(r(0.0, 0.0, s.width, s.height));
    }
    /// Shows what was said since `begin`. True: something was pressed, so it has to be said once more.
    pub fn end(&mut self, w: &BigWindow, areas: Vec<R>) -> bool {
        let again = self.clicked != 0 || self.twice != 0 || self.right != 0 || self.esc || self.enter || !self.keys.is_empty();
        w.set_hole_x(self.hole.x); w.set_hole_y(self.hole.y); w.set_hole_w(self.hole.w); w.set_hole_h(self.hole.h);
        self.clicked = 0; self.twice = 0; self.right = 0; self.began = 0; self.esc = false; self.enter = false; self.keys.clear();
        for (i, (at, els)) in std::mem::take(&mut self.layers).into_iter().enumerate() {
            if i == self.shown.len() { let model = Rc::new(VecModel::default()); self.top.push(Layer { x: at.x, y: at.y, w: at.w, h: at.h, els: ModelRc::from(model.clone()) }); self.shown.push(Shown { r: at, els: vec![], model }); }
            let s = &mut self.shown[i];
            if s.r != at { s.r = at; self.top.set_row_data(i, Layer { x: at.x, y: at.y, w: at.w, h: at.h, els: ModelRc::from(s.model.clone()) }); }
            for (k, p) in els.iter().enumerate() { match s.els.get(k) { Some(o) if o == p => {} Some(_) => s.model.set_row_data(k, p.el()), None => s.model.push(p.el()) } }
            for _ in els.len()..s.els.len() { s.model.remove(els.len()); }
            s.els = els;
        }
        let n = self.count;
        while self.shown.len() > n { self.shown.pop(); self.top.remove(self.shown.len()); }
        if self.fields != self.was {
            for (i, f) in self.fields.iter().enumerate() {
                if self.was.get(i) == Some(f) { continue; }
                let v = Input { x: f.r.x, y: f.r.y, w: f.r.w, h: f.r.h, key: i as i32, text: self.texts.get(&f.id).map_or("", |t| &t.0).into(), hint: f.hint.as_str().into(), secret: f.secret, stamp: f.stamp, wanted: f.wanted };
                if i < self.inputs.row_count() { self.inputs.set_row_data(i, v); } else { self.inputs.push(v); }
            }
            while self.inputs.row_count() > self.fields.len() { self.inputs.remove(self.inputs.row_count() - 1); }
            self.was = self.fields.clone();
        }
        if areas != self.areas_was {
            for (i, a) in areas.iter().enumerate() { let v = Area { x: a.x, y: a.y, w: a.w, h: a.h }; if i < self.areas.row_count() { self.areas.set_row_data(i, v); } else { self.areas.push(v); } }
            while self.areas.row_count() > areas.len() { self.areas.remove(self.areas.row_count() - 1); }
            self.areas_was = areas;
        }
        self.old = std::mem::take(&mut self.hits);
        let was = self.hot; self.aim();
        w.set_cursor(self.old.iter().rev().find(|h| h.id == self.hot).map_or(0, |h| h.cursor as i32));
        // Large pictures take megabytes, so they go soon after their page was left. Small ones may wait for it to come back.
        if self.turn.is_multiple_of(8) { let t = self.turn; self.cache.retain(|_, k| { let s = k.pic.i.size(); t - k.used < if s.width as u64 * s.height as u64 > 60_000 { 8 } else { 240 } }); }
        again || was != self.hot
    }
    fn aim(&mut self) { self.hot = if self.held != 0 { self.held } else if !self.inside { 0 } else { self.old.iter().rev().find(|h| h.r.has(self.mouse)).map_or(0, |h| h.id) }; }

    // ---------- what the window tells
    /// True: something may look different now.
    pub fn point(&mut self, what: i32, x: f32, y: f32) -> bool {
        let was = self.hot;
        if what != 3 { self.mouse = (x, y); self.inside = true; }
        match what {
            0 => { self.aim(); self.held = self.hot; self.began = self.hot; self.from = self.mouse; self.ring = false; self.focus = 0; true }
            2 => { let h = std::mem::take(&mut self.held); self.aim(); if h != 0 && self.hot == h { self.clicked = h; } true }
            3 => { self.inside = false; if self.held == 0 { self.mouse = (-1.0, -1.0); } self.aim(); true }
            4 => { self.aim(); self.twice = self.hot; true }
            5 => { if self.held != 0 { return false; } self.aim(); self.right = self.hot; self.ring = false; self.focus = 0; true }
            _ => { self.aim(); self.held != 0 || was != self.hot || self.old.iter().any(|h| h.id == self.hot && h.cursor >= 2) }
        }
    }
    /// The wheel. True: a list moved. False: whoever is under the pointer may use it.
    pub fn wheel(&mut self, x: f32, y: f32, by: f32) -> bool {
        self.mouse = (x, y);
        let Some((id, _, most)) = self.scrolls.iter().rev().find(|s| s.1.has((x, y)) && s.2 > 0.0).copied() else { return false };
        let o = self.offs.entry(id).or_default(); *o = (*o - by * 1.4).clamp(0.0, most); true
    }
    pub fn act(&mut self, key: i32) { if let Some(id) = self.spots.get(key as usize) { self.clicked = *id; } }
    pub fn edited(&mut self, i: i32, text: &str) { if let Some(f) = self.was.get(i as usize) { let e = self.texts.entry(f.id).or_default(); e.0 = text.into(); } }
    /// True: it was for us.
    pub fn key(&mut self, k: &str, shift: bool) -> bool {
        match k {
            "\u{1b}" => self.esc = true,
            "\t" | "\u{19}" => {
                let n = self.spots.len(); if n == 0 { return false; }
                let at = self.spots.iter().position(|s| *s == self.focus);
                self.focus = self.spots[match (at, shift || k != "\t") { (None, false) => 0, (None, true) => n - 1, (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n }]; self.ring = true;
            }
            "\n" | " " if self.focus != 0 => self.clicked = self.focus,
            "\n" => self.enter = true,
            _ => { self.keys = k.into(); }
        }
        true
    }
    pub fn enter(&mut self) { self.enter = true; }

    // ---------- layers
    pub fn at(&mut self) -> &mut (R, Vec<Piece>) { let i = *self.stack.last().unwrap(); &mut self.layers[i] }
    /// What follows lies over everything before it and is cut off at `at`.
    pub fn layer(&mut self, at: R) { let at = self.even(at); self.layers.push((at, vec![])); self.count = self.layers.len(); self.stack.push(self.layers.len() - 1); }
    /// What a picture of the page belongs to: size, theme and ground.
    pub fn back_key(&self) -> (i32, i32, u32) { (self.size.0 as i32, self.size.1 as i32, self.t.page ^ self.t.rx.rotate_left(5) ^ (self.laid & 255) << 24) }
    /// Somebody presses or types.
    pub(crate) fn busy_hands(&self) -> bool { self.held != 0 || self.clicked != 0 || self.twice != 0 || self.right != 0 || self.esc || self.enter || !self.keys.is_empty() }
    /// Everything over this layer was taken away.
    pub(crate) fn cut_back(&mut self, layer: usize) { self.count = self.layers.len(); if let Some(i) = self.stack.iter().position(|l| *l == layer) { self.stack.truncate(i + 1); } }
    pub fn stack_top(&self) -> &usize { self.stack.last().unwrap() }
    pub fn close(&mut self) { if self.stack.len() > 1 { self.stack.pop(); } }
    /// A list that can be longer than its place. `f` gets the rectangle of all of it; what is outside is not made.
    pub fn scroll(&mut self, id: Id, at: R, inside: f32, f: impl FnOnce(&mut Ui, R)) { let p = self.open_list(id, at, inside); f(self, p); self.shut_list(); }
    /// The two ends of `scroll`, for what does not fit into one function. The bar stands at the right edge of `at`.
    pub fn open_list(&mut self, id: Id, at: R, inside: f32) -> R {
        let most = (inside - at.h).max(0.0); let (track, tall) = rail(at, inside); let grip = id ^ 0x5c;
        // Pressed beside the bar: it comes to the pointer, and can be drawn on from there.
        if self.began == grip { let off = self.offs.get(&id).copied().unwrap_or(0.0); let y = track.y + (track.h - tall) * off / most.max(1.0); let to = if (y..=y + tall).contains(&self.from.1) { off } else { ((self.from.1 - tall / 2.0 - track.y) / (track.h - tall).max(1.0) * most).clamp(0.0, most) }; self.grabbed = to; self.offs.insert(id, to); }
        if self.held == grip { let d = (self.mouse.1 - self.from.1) / (track.h - tall).max(1.0) * most; let v = (self.grabbed + d).clamp(0.0, most); self.offs.insert(id, v); }
        let off = { let o = self.offs.entry(id).or_default(); *o = o.clamp(0.0, most); *o };
        if self.held != grip { self.grabbed = if self.hot == grip { off } else { self.grabbed }; }
        self.layer(at); self.opened.push((self.scrolls.len(), inside, at)); self.scrolls.push((id, at, most));
        r(at.x, at.y - off.round(), at.w, inside)
    }
    pub fn shut_list(&mut self) {
        let Some((i, inside, at)) = self.opened.pop() else { return }; let (id, _, most) = self.scrolls[i];
        if most > 1.0 {
            let off = self.offs.get(&id).copied().unwrap_or(0.0); let (track, tall) = rail(at, inside); let y = track.y + (track.h - tall) * off / most; let c = self.t.soft;
            let t = self.hit_as(id ^ 0x5c, track, 0); let on = t.over || t.held; let w = if on { 6.0 } else { 3.0 };
            self.rect(r(at.right() - 3.0 - w, y, w, tall), thin(c, if on { 0.8 } else { 0.4 }), 0, w / 2.0);
        }
        self.close();
    }
    /// The same when only drawing it tells how long it is: `f` gives that back.
    pub fn flow(&mut self, id: Id, at: R, f: impl FnOnce(&mut Ui, R) -> f32) {
        let was = self.talls.get(&id).copied().unwrap_or(at.h); let mut now = was;
        self.scroll(id, at, was, |ui, p| now = f(ui, p));
        if (now - was).abs() > 0.5 { self.talls.insert(id, now); self.soon = 0.008; }
    }
    /// How high something was the last time, and how high it is now.
    pub fn tall(&self, id: Id, first: f32) -> f32 { self.talls.get(&id).copied().unwrap_or(first) }
    pub fn set_tall(&mut self, id: Id, h: f32) { if self.talls.get(&id).is_none_or(|o| (o - h).abs() > 0.5) { self.talls.insert(id, h); self.soon = 0.008; } }
    /// From now on in the colours of one kind of graph. Gives back those from before, to set them again.
    pub fn dye(&mut self, part: usize) -> Tones { let was = self.t; let c = self.own[part]; if c.rx != 0 { (self.t.rx, self.t.tx, self.t.fx) = (0xff00_0000 | c.rx, 0xff00_0000 | c.tx, c.fx); } was }
    /// Another picture for something that is already on the screen. Nothing else is looked at.
    pub fn repaint(&mut self, (layer, piece): (usize, usize), pic: Pic) { if let Some(s) = self.shown.get_mut(layer) { if let Some(p) = s.els.get_mut(piece) { if p.pic.n != pic.n { p.pic = pic; s.model.set_row_data(piece, p.el()); } } } }
    /// When it is drawn again at the latest.
    pub fn again(&mut self, secs: f64) { self.soon = self.soon.min(secs); }
    pub fn scroll_to(&mut self, id: Id, y: f32) { self.offs.insert(id, y.max(0.0)); }
    /// Whether anything of it would be seen.
    pub fn seen(&mut self, at: R) -> bool { let c = self.at().0; let b = c.both(&at); b.w > 0.0 && b.h > 0.0 }

    // ---------- things
    /// One point of the screen, however large its points are.
    fn one(&self) -> f32 { self.scale.floor().max(1.0) / self.scale }
    /// Edges lie on whole points of the screen: between two of them a border would be thick on one side and thin on the other.
    pub(crate) fn even(&self, a: R) -> R { let k = self.scale; let f = |v: f32| (v * k).round() / k; let (x, y) = (f(a.x), f(a.y)); r(x, y, f(a.x + a.w) - x, f(a.y + a.h) - y) }
    pub fn push(&mut self, mut p: Piece) -> bool {
        if p.frost || p.line >> 24 != 0 { p.r = self.even(p.r); } else if p.text.is_empty() && p.pic.n == 0 && (p.r.h == 1.0 || p.r.w == 1.0) { let one = self.one(); let e = self.even(p.r); p.r = r(e.x, e.y, if p.r.w == 1.0 { one } else { e.w }, if p.r.h == 1.0 { one } else { e.h }); }
        let l = self.at(); let b = l.0.both(&p.r); if b.w <= 0.0 || b.h <= 0.0 { return false; }
        p.r.x -= l.0.x; p.r.y -= l.0.y; l.1.push(p); true
    }
    pub fn rect(&mut self, r: R, fill: u32, line: u32, round: f32) { let one = self.one(); self.push(Piece { r, fill, line, round, thick: if line >> 24 != 0 { one } else { 0.0 }, ..Default::default() }); }
    pub fn text(&mut self, r: R, text: &str, size: f32, ink: u32, font: u8, align: u8) { if !text.is_empty() && r.w > 2.0 { self.push(Piece { r, text: text.into(), size, ink, font, align, ..Default::default() }); } }
    pub fn word(&mut self, r: R, text: &str, size: f32, ink: u32) { self.text(r, text, size, ink, W, AL); }
    pub fn num(&mut self, r: R, text: &str, size: f32, ink: u32) { self.text(r, text, size, ink, N, AR); }
    /// Words over several lines. Gives back how high they are.
    pub fn para(&mut self, at: R, text: &str, size: f32, ink: u32) -> f32 {
        let (mut lines, mut w, space) = (1, 0.0, wide(" ", size, W));
        for p in text.split(' ') { let n = wide(p, size, W); if w > 0.0 && w + space + n > at.w - 1.0 { lines += 1; w = n; } else { w += if w > 0.0 { space + n } else { n }; } }
        let h = lines as f32 * (size * 1.32).ceil() + 2.0;
        self.push(Piece { r: r(at.x, at.y, at.w, h + 4.0), text: text.into(), size, ink, wrap: true, ..Default::default() }); h
    }
    pub fn picture(&mut self, r: R, pic: Pic, sharp: bool, tint: u32) { if pic.n != 0 { self.push(Piece { r, pic, sharp, tint, ..Default::default() }); } }
    /// One of our own drawings, in one colour.
    pub fn sign(&mut self, name: &str, x: f32, y: f32, size: f32, tint: u32) { let p = self.kept(id("sign", name), 0, |_| Image::load_from_svg_data(sign(name)).unwrap_or_default()); self.picture(r(x, y, size, size), p, false, tint); }
    /// Makes a picture only when its `stamp` is another one than before.
    pub fn kept(&mut self, key: u64, stamp: u64, make: impl FnOnce(f32) -> Image) -> Pic {
        let turn = self.turn;
        if let Some(k) = self.cache.get_mut(&key) { if k.stamp == stamp { k.used = turn; return k.pic.clone(); } }
        self.serial += 1;
        let i = make(self.scale);
        let pic = Pic { n: if i.size().width == 0 { 0 } else { self.serial }, i };
        self.cache.insert(key, Kept { stamp, pic: pic.clone(), used: turn }); pic
    }
    /// Something was pressed or typed and is not told yet.
    pub fn busy(&self) -> bool { self.clicked != 0 || self.twice != 0 || self.right != 0 || self.esc || self.enter || !self.keys.is_empty() }
    pub fn forget(&mut self) { self.cache.clear(); }

    // ---------- touching
    /// `cursor`: 0 arrow, 1 finger, 2 hand that grabs, 3 cross. With the last two every move is told.
    pub fn hit_as(&mut self, id: Id, at: R, cursor: u8) -> Touch {
        let c = self.at().0; let at = c.both(&at);
        if at.w > 0.0 && at.h > 0.0 { self.hits.push(Hit { id, r: at, cursor }); }
        Touch { over: self.hot == id, click: self.clicked == id, held: self.held == id, twice: self.twice == id, right: self.right == id }
    }
    pub fn hit(&mut self, id: Id, at: R) -> Touch { self.hit_as(id, at, 1) }
    /// A place that can be pressed, with a name for those who do not see it, and for the keyboard.
    pub fn spot(&mut self, id: Id, at: R, say: &str, round: f32, fill: u32, over: u32) -> Touch { self.spot_on(id, at, say, round, fill, over, false) }
    #[allow(clippy::too_many_arguments)]
    pub fn spot_on(&mut self, id: Id, at: R, say: &str, round: f32, fill: u32, over: u32, on: bool) -> Touch {
        let t = self.hit(id, at); let key = self.spots.len() as i32; self.spots.push(id);
        let ring = self.ring && self.focus == id;
        self.push(Piece { r: at, fill: if t.over || t.held { over } else { fill }, line: if ring { self.t.ink } else { 0 }, thick: if ring { 1.5 } else { 0.0 }, round, say: say.into(), key, on, ..Default::default() });
        t
    }
    /// Nothing under it can be touched.
    pub fn cover(&mut self, id: Id, at: R) -> Touch { self.hit_as(id, at, 0) }
    /// The pointer is on it.
    pub fn is_over(&self, id: Id) -> bool { self.hot == id }
    /// It was pressed just now.
    pub fn began(&self, id: Id) -> bool { self.began == id }
    /// The window has taken the pointer: it will not tell when it is let go.
    pub fn let_go(&mut self) { self.held = 0; }
    pub fn is_hot(&self, id: Id) -> bool { self.hot == id }
    pub fn holds(&self, id: Id) -> bool { self.held == id }

    // ---------- typing
    pub fn field(&mut self, id: Id, at: R, hint: &str, secret: bool) -> String {
        let (text, n) = self.texts.entry(id).or_default().clone();
        // Half seen in a list: it is drawn, but nobody can type in it.
        let c = self.at().0; if c.both(&at) != at { self.still(at, &text, hint, secret); return text; }
        let wanted = self.wanted == id;
        self.fields.push(Field { id, r: at, hint: hint.into(), secret, stamp: (id as i32 & 0xffff) << 12 | n & 0xfff, wanted }); if wanted { self.wanted = 0; }
        text
    }
    pub fn typed(&self, id: Id) -> String { self.texts.get(&id).map(|t| t.0.clone()).unwrap_or_default() }
    pub fn put(&mut self, id: Id, text: &str) { let e = self.texts.entry(id).or_default(); e.0 = text.into(); e.1 += 1; }
    pub fn want(&mut self, id: Id) { self.texts.entry(id).or_default().1 += 1; self.wanted = id; }
    pub fn count_fields(&self) -> usize { self.fields.len() }
    /// Something lies over these fields: they are drawn, but nobody can type in them.
    pub fn still_fields(&mut self, from: usize) {
        for f in self.fields.split_off(from) {
            let text = self.typed(f.id); self.still(f.r, &text, &f.hint, f.secret);
        }
    }
    fn still(&mut self, at: R, text: &str, hint: &str, secret: bool) {
        let t = self.t; self.rect(at, t.bar, t.hair2, 8.0);
        if text.is_empty() { self.word(at.inset(12.0, 0.0), hint, 14.0, t.faint) } else { self.word(at.inset(12.0, 0.0), if secret { "••••" } else { text }, 14.0, t.ink) }
    }
}

/// How wide a text is, from the fonts themselves.
pub fn wide(text: &str, size: f32, font: u8) -> f32 {
    thread_local! { static WIDTHS: std::cell::RefCell<HashMap<(u8, char), f32>> = Default::default(); static FACES: [ttf_parser::Face<'static>; 3] = [ttf_parser::Face::parse(include_bytes!("../fonts/SpaceGrotesk-Regular.ttf"), 0).unwrap(), ttf_parser::Face::parse(include_bytes!("../fonts/SpaceGrotesk-Medium.ttf"), 0).unwrap(), ttf_parser::Face::parse(include_bytes!("../fonts/JetBrainsMono-Regular.ttf"), 0).unwrap()]; }
    WIDTHS.with(|w| { let mut w = w.borrow_mut(); text.chars().map(|c| *w.entry((font, c)).or_insert_with(|| FACES.with(|f| { let f = &f[font as usize]; f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g)).map_or(if c as u32 > 0x2e80 { 1.0 } else { 0.6 }, |a| a as f32 / f.units_per_em() as f32) }))).sum::<f32>() * size })
}

#[test]
fn cuts_and_measures() {
    let mut a = r(10.0, 10.0, 100.0, 50.0);
    assert_eq!((a.cut_left(30.0), a.cut_right(20.0), a), (r(10.0, 10.0, 30.0, 50.0), r(90.0, 10.0, 20.0, 50.0), r(40.0, 10.0, 50.0, 50.0)));
    assert_eq!(r(0.0, 0.0, 100.0, 10.0).col(1, 2, 10.0), r(55.0, 0.0, 45.0, 10.0));
    assert!((wide("00", 10.0, N) - 12.0).abs() < 0.1 && wide("Traffic", 14.0, W) > 35.0 && wide("Traffic", 14.0, W) < 60.0);
}
