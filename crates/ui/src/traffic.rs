// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The Traffic page: what it shows, and what a pointer or a finger does to it. It is told the numbers and gives back what it wants to know.
use crate::{chart::{self, Kind}, graph::{self, Point, View}, lands::country, look::Colours, shell::kept, text::*, BigWindow, Mark, Row, Tag};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};
use std::{collections::{HashMap, HashSet}, rc::Rc, time::Duration};

pub const RANGES: [f64; 6] = [300.0, 10800.0, 86400.0, 604800.0, 2592000.0, 31536000.0];
/// The live graph runs this far behind the clock, so its right end is always known before it is drawn.
const LAG: f64 = 1.9;
const WAVE: (f32, f32) = (84.0, 24.0);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk { pub app: String, pub title: String, pub path: String, pub remote: String, pub country: String, pub port: u16, pub udp: bool, pub rx: f64, pub tx: f64 }
#[derive(Clone, Debug, PartialEq)]
pub struct Event { pub id: i64, pub ts: f64, pub title: String, pub bad: bool }
/// What the page wants to know now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish { pub range: f64, pub part: (f64, f64), pub chosen: Option<(f64, f64)> }

#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub key: String, pub title: String, pub path: String, pub country: String, pub rx: f64, pub tx: f64, pub n: usize }
fn key(t: &Talk, col: usize) -> String { match col { 0 => t.app.clone(), 1 => t.remote.clone(), 2 => port(t.port, t.udp), _ => t.country.clone() } }
/// The four lists. Choosing something in one narrows the other three.
pub fn lists(talks: &[Talk], only: &[Option<String>; 4]) -> [Vec<Item>; 4] {
    [0, 1, 2, 3].map(|col| {
        let mut all: Vec<Item> = vec![];
        let mut at = HashMap::new();
        for t in talks.iter().filter(|t| (0..4).all(|o| o == col || only[o].as_ref().is_none_or(|k| *k == key(t, o)))) {
            let k = key(t, col);
            let i = *at.entry(k.clone()).or_insert_with(|| { all.push(Item { key: k, title: t.title.clone(), path: t.path.clone(), country: t.country.clone(), rx: 0.0, tx: 0.0, n: 0 }); all.len() - 1 });
            all[i].rx += t.rx; all[i].tx += t.tx; all[i].n += 1;
        }
        all.sort_by(|a, b| (b.rx + b.tx).total_cmp(&(a.rx + a.tx)).then(b.n.cmp(&a.n)));
        all
    })
}
/// Changes only the rows that are different, so the rest is not drawn anew.
fn sync<T: Clone + PartialEq + 'static>(m: &VecModel<T>, new: Vec<T>) {
    for (i, r) in new.iter().enumerate() { match m.row_data(i) { Some(old) if old == *r => {} Some(_) => m.set_row_data(i, r.clone()), None => m.push(r.clone()) } }
    while m.row_count() > new.len() { m.remove(m.row_count() - 1); }
}

enum Hold { No, /** From here a part of the graph is marked. */ Mark(f32), /** The strip: which end, where it began, and the part then. */ Slide(u8, f32, (f64, f64)) }
pub struct Traffic {
    pub kind: Kind, pub small: Kind, pub zone: i64, pub colours: Colours, pub hair: u32, pub counted: bool,
    /// By the path of the program, and by the letters of the country.
    pub icons: HashMap<String, Image>, pub flags: HashMap<String, Image>,
    range: f64, part: (f64, f64), points: Vec<Point>, step: f64, live: bool, end: f64, all: (Vec<Point>, f64, f64, f64), up: f64, chosen: Option<(f64, f64)>, hold: Hold, over: Option<f32>,
    talks: Vec<Talk>, only: [Option<String>; 4], /** The list something was chosen in last. */ newest: usize, waves: HashMap<String, Vec<[f64; 2]>>, pictures: HashMap<String, Image>, events: Vec<Event>, dirty: bool, settled: bool, last: f64,
    rows: [Rc<VecModel<Row>>; 4], marks: Rc<VecModel<Mark>>, tags: Rc<VecModel<Tag>>,
}
impl Traffic {
    pub fn new(w: &BigWindow, zone: i64) -> Traffic {
        let t = Traffic { kind: Kind::Line, small: Kind::Bars, zone, colours: Colours::default(), hair: 0, counted: false, icons: HashMap::new(), flags: HashMap::new(), range: RANGES[0], part: (0.0, 1.0), points: vec![], step: 0.5, live: true, end: 0.0,
            all: (vec![], 0.0, 1.0, 0.5), up: 1024.0, chosen: None, hold: Hold::No, over: None, talks: vec![], only: Default::default(), newest: 0, waves: HashMap::new(), pictures: HashMap::new(), events: vec![], dirty: true, settled: false, last: 0.0, rows: Default::default(), marks: Default::default(), tags: Default::default() };
        let [a, b, c, d] = &t.rows;
        w.set_apps(a.clone().into()); w.set_servers(b.clone().into()); w.set_kinds(c.clone().into()); w.set_lands(d.clone().into());
        w.set_marks(ModelRc::from(t.marks.clone())); w.set_tags(ModelRc::from(t.tags.clone()));
        t
    }
    pub fn wish(&self) -> Wish { Wish { range: self.range, part: self.part, chosen: self.chosen } }
    /// The theme or the kind of graph is another one.
    pub fn restyle(&mut self, w: &BigWindow) { self.pictures.clear(); self.dirty = true; self.strip(w); self.fill(w); }
    fn span(&self) -> (f64, f64) { let wide = kept(self.range as i64, self.end) as f64; let from = self.end - wide; (from + wide * self.part.0, from + wide * self.part.1) }
    fn view(&self, w: &BigWindow) -> View { let (a, b) = self.span(); View { a, b, w: w.get_graph_width(), h: w.get_graph_height(), scale: w.window().scale_factor() } }

    /// `part`: only the chosen piece of the time, with every sample; the strip keeps what it had.
    pub fn history(&mut self, w: &BigWindow, wish: Wish, points: Vec<Point>, step: f64, to: f64, part: bool) {
        if wish.range != self.range { return; } // the answer to an older question
        self.live = wish.range == RANGES[0];
        if !part { self.all = (points.clone(), to - kept(wish.range as i64, to) as f64, to, step); self.strip(w); }
        self.points = points; self.step = step; if !self.live { self.end = to; }
        self.dirty = true;
        let (a, b) = self.chosen.unwrap_or(self.span());
        let (mut sum, mut last) = (0.0, None);
        for p in self.points.iter().filter(|p| p.ts >= a && p.ts <= b) { sum += (p.rx + p.tx) * last.map_or(if self.live { 0.5 } else { step }, |l: f64| (p.ts - l).min(step * 2.5)); last = Some(p.ts); }
        w.set_total(bytes(sum).into());
        // Less was written down than the time that was chosen: say since when.
        w.set_total_name(if self.chosen.is_none() && self.part.0 == 0.0 && self.end > 0.0 && (kept(wish.range as i64, self.end) as f64) < wish.range * 0.97 { format!("Total since {}", moment(a, if self.end - a < 43200.0 { 86400.0 } else { 1e9 }, self.zone).split(',').next().unwrap_or("")) } else { "Total in this time".into() }.into());
    }
    pub fn talks(&mut self, w: &BigWindow, l: Vec<Talk>, counted: bool) { self.talks = l; self.counted = counted; w.set_counted(counted); self.fill(w); }
    pub fn waves(&mut self, w: &BigWindow, all: HashMap<String, Vec<[f64; 2]>>) { self.waves = all; self.pictures.clear(); self.fill(w); }
    pub fn events(&mut self, l: Vec<Event>) { self.events = l; self.dirty = true; }
    /// The next picture is drawn as it is in the end.
    pub fn settle(&mut self) { (self.settled, self.dirty) = (true, true); }
    pub fn window_changed(&mut self, w: &BigWindow) { self.dirty = true; self.strip(w); }

    fn fill(&mut self, w: &BigWindow) {
        // What was chosen may not be there any more. Then it must not empty the other lists.
        for col in 0..4 { if self.only[col].as_ref().is_some_and(|k| !self.talks.iter().any(|t| *k == key(t, col))) { self.only[col] = None; } }
        if !self.talks.iter().any(|t| (0..4).all(|o| self.only[o].as_ref().is_none_or(|k| *k == key(t, o)))) { for col in 0..4 { if col != self.newest { self.only[col] = None; } } }
        let all = lists(&self.talks, &self.only);
        let scale = w.window().scale_factor();
        for (col, items) in all.iter().enumerate() {
            let n: SharedString = if items.is_empty() { "".into() } else { items.len().to_string().into() };
            match col { 0 => w.set_n_apps(n), 1 => w.set_n_servers(n), 2 => w.set_n_kinds(n), _ => w.set_n_lands(n) }
            let most = items.iter().map(|i| i.rx + i.tx).fold(0.0, f64::max).max(1.0);
            let rows = items.iter().take(60).map(|i| {
                let (code, windows) = (i.country.as_str(), i.path.is_empty() || i.path.to_lowercase().get(1..11) == Some(":\\windows\\"));
                let picture = match col { 0 => self.icons.get(&i.path), 2 => None, _ => self.flags.get(code) }.cloned();
                let sign = match (col, &picture) { (2, _) | (_, Some(_)) => 0, (0, None) => if i.path == "speed test" { 4 } else if windows { 1 } else { 2 }, _ if code == "LAN" => 3, _ => 0 };
                let waves = col == 0 && self.counted;
                let wave = if !waves { Image::default() } else { let (v, small, c) = (self.waves.get(&i.key), self.small, self.colours); self.pictures.entry(i.key.clone()).or_insert_with(|| chart::wave(v.map_or(&[], |v| v), WAVE, scale, small, c)).clone() };
                Row {
                    name: match col { 0 => if i.title.is_empty() { i.key.as_str() } else { &i.title }, 1 if i.key == "others" => "Other servers", 3 => country(&i.key), _ => &i.key }.into(), key: i.key.as_str().into(),
                    picture: picture.unwrap_or_default(), sign, flag: col != 0, amount: if i.rx + i.tx > 0.0 { bytes(i.rx + i.tx) } else { format!("{}×", i.n) }.into(),
                    rx: (i.rx / most) as f32, tx: (i.tx / most) as f32, wave, waves, chosen: self.only[col].as_ref() == Some(&i.key),
                }
            }).collect();
            sync(&self.rows[col], rows);
        }
    }
    /// The programs and countries whose pictures are missing.
    pub fn missing(&self) -> (HashSet<String>, HashSet<String>) {
        (self.talks.iter().map(|t| t.path.clone()).filter(|p| !p.is_empty() && p != "speed test" && !self.icons.contains_key(p)).collect(), self.talks.iter().map(|t| t.country.clone()).filter(|c| c.len() == 2 && !self.flags.contains_key(c)).collect())
    }
    pub fn narrow(&mut self, w: &BigWindow, col: usize, key: String) { self.newest = col; let o = &mut self.only[col]; *o = if o.as_ref() == Some(&key) { None } else { Some(key) }; self.fill(w); }

    fn strip(&mut self, w: &BigWindow) { let (p, a, b, step) = &self.all; w.set_strip(graph::strip(p, *step, &View { a: *a, b: *b, w: w.get_strip_width(), h: w.get_strip_height(), scale: w.window().scale_factor() }, self.colours)); }
    fn stand(&mut self, w: &BigWindow) { w.set_stopped(self.chosen.map(|(a, b)| format!("{} – {}", moment(a, self.range, self.zone), moment(b, self.range, self.zone))).unwrap_or_default().into()); self.dirty = true; }
    pub fn resume(&mut self, w: &BigWindow) { self.chosen = None; self.stand(w); }
    pub fn choose_range(&mut self, w: &BigWindow, i: usize) { self.range = RANGES[i.min(5)]; w.set_range(i as i32); self.points.clear(); self.live = i == 0; self.chosen = None; self.put(w, (0.0, 1.0)); self.stand(w); }
    /// The part of the time that is looked at.
    fn put(&mut self, w: &BigWindow, (a, b): (f64, f64)) {
        let wide = (b - a).clamp(0.02, 1.0);
        let a = a.clamp(0.0, 1.0 - wide);
        self.part = (a, a + wide); w.set_from(a as f32); w.set_to((a + wide) as f32); self.dirty = true;
    }
    pub fn whole(&mut self, w: &BigWindow) { self.put(w, (0.0, 1.0)); }
    pub fn zoom(&mut self, w: &BigWindow, x: f32, by: f64) { let ((a, b), at) = (self.part, (x / w.get_graph_width()) as f64); let (wide, p) = (((b - a) * by).min(1.0), a + (b - a) * at); self.put(w, (p - wide * at, p + wide * (1.0 - at))); }
    /// True: the numbers have to be asked for anew.
    pub fn slide(&mut self, w: &BigWindow, what: i32, x: f32) -> bool {
        let (wide, (a, b)) = (w.get_strip_width(), self.part);
        let x = x / wide;
        match (what, &self.hold) {
            (0, _) => {
                let near = |v: f64| (x - v as f32).abs() * wide < 9.0;
                let mut f = (a, b);
                let end = if near(a) { 0 } else if near(b) { 1 } else { if (x as f64) < a || x as f64 > b { let half = (b - a) / 2.0; self.put(w, (x as f64 - half, x as f64 + half)); f = self.part; } 2 };
                self.hold = Hold::Slide(end, x, f); false
            }
            (1, Hold::Slide(end, from, (a, b))) => {
                let (d, a, b) = ((x - from) as f64, *a, *b);
                match end { 0 => self.put(w, ((a + d).clamp(0.0, b - 0.02), b)), 1 => self.put(w, (a, (b + d).clamp(a + 0.02, 1.0))), _ => { let d = d.clamp(-a, 1.0 - b); self.put(w, (a + d, b + d)) } }
                false
            }
            (2, _) => { self.hold = Hold::No; true }
            _ => false,
        }
    }
    fn around(&mut self, w: &BigWindow, ts: f64) { let (a, b) = self.span(); let half = (self.step / 2.0).max((b - a) / 100.0); self.chosen = Some((ts - half, ts + half)); self.stand(w); }
    /// True: a moment was chosen, so the lists have to be asked for anew.
    pub fn point(&mut self, w: &BigWindow, what: i32, x: f32) -> bool {
        let v = self.view(w);
        self.dirty = true;
        match what {
            0 => { self.hold = Hold::Mark(x); false }
            1 => { self.over = Some(x.clamp(0.0, v.w)); if let Hold::Mark(from) = self.hold { if (x - from).abs() > 6.0 { self.chosen = Some((v.when(x.min(from).max(0.0)), v.when(x.max(from).min(v.w)))); } } false }
            2 => { if let Hold::Mark(from) = std::mem::replace(&mut self.hold, Hold::No) { if (x - from).abs() <= 6.0 { self.around(w, v.when(x)); } } self.stand(w); true }
            _ => { self.over = None; false }
        }
    }

    /// Draws if there is something new to see. Gives back how long the picture stays right: a third of a pixel.
    pub fn paint(&mut self, w: &BigWindow, clock: f64) -> Duration {
        let live = self.live && self.chosen.is_none();
        if live { self.end = clock - LAG; }
        let v = self.view(w);
        if v.w < 20.0 || v.h < 20.0 { return Duration::from_millis(200); }
        let dt = (clock - self.last).clamp(0.0, 0.1);
        self.last = clock;
        let reach = self.step * 3.0;
        let mut seen: Vec<Point> = self.points[self.points.partition_point(|p| p.ts < v.a - reach)..].iter().copied().take_while(|p| p.ts <= v.b + reach).collect();
        // Late numbers: the line waits at its height.
        if self.live { if let Some(l) = seen.last().copied().filter(|l| l.ts < v.b && v.b - l.ts < 8.0) { seen.push(Point { ts: v.b, ..l }); } }
        let d = graph::prepare(&seen, self.step, &v, self.kind);
        let want = graph::top(d.most.max(1024.0));
        self.up += (want - self.up) * if self.points.is_empty() { 1.0 } else { 1.0 - (-dt / 0.14).exp() };
        if (want - self.up).abs() < want * 0.002 || std::mem::take(&mut self.settled) { self.up = want; }
        let moving = self.up != want;
        if live || moving || self.dirty { self.look(w, &v, &d, &seen); }
        self.dirty = false;
        if moving { Duration::from_millis(16) } else if live { Duration::from_secs_f64(((v.b - v.a) / (v.w * v.scale) as f64 / 3.0).clamp(0.016, 1.0)) } else { Duration::from_millis(33) }
    }
    fn look(&mut self, w: &BigWindow, v: &View, d: &graph::Drawn, seen: &[Point]) {
        let at: Vec<(f32, String)> = graph::dates(v.a, v.b, v.w, self.zone).into_iter().map(|(s, t)| (v.x(s), t)).collect();
        w.set_picture(graph::draw(d, seen, self.step, v, self.up, &at.iter().map(|m| m.0).collect::<Vec<_>>(), self.colours, self.hair));
        sync(&self.marks, at.iter().filter(|m| m.0 > 40.0 && m.0 < v.w - 26.0).map(|m| Mark { x: m.0, text: m.1.as_str().into() }).collect());
        let short = |v: f64| SharedString::from(rate(v).replace(".0 ", " "));
        w.set_boxed(self.kind == Kind::Dots); w.set_highest(short(self.up)); w.set_half(short(self.up / 2.0));
        let (x0, x1) = self.chosen.map_or((0.0, 0.0), |(a, b)| (v.x(a).max(0.0), v.x(b).min(v.w)));
        w.set_chosen_from(x0); w.set_chosen_wide((x1 - x0).max(0.0));
        // The newest first; one that would lie on another is left out.
        let (mut free, mut tags) = (f32::MAX, vec![]);
        for (i, e) in self.events.iter().enumerate() {
            let x = v.x(e.ts);
            if e.ts < v.a || e.ts > v.b || x > free - 24.0 || x < 8.0 { continue; }
            tags.push(Tag { x: x.min(v.w - 120.0), text: e.title.as_str().into(), bad: e.bad, event: i as i32 }); free = x - 118.0;
            if tags.len() > 7 { break; }
        }
        sync(&self.tags, tags);
        let near = self.over.and_then(|x| { let ts = v.when(x); seen.iter().min_by(|a, b| (a.ts - ts).abs().total_cmp(&(b.ts - ts).abs())) });
        w.set_pointed(near.is_some());
        if let Some(p) = near {
            let y = |q: f64| v.h - 1.0 - (q / self.up) as f32 * (v.h - 1.0);
            w.set_pointed_x(v.x(p.ts)); w.set_pointed_rx(y(p.rx)); w.set_pointed_tx(y(p.tx)); w.set_pointed_dots(self.kind == Kind::Line);
            w.set_pointed_time(moment(p.ts, self.range, self.zone).into()); w.set_pointed_down(rate(p.rx).into()); w.set_pointed_up(rate(p.tx).into());
        }
    }
    /// The number of the event whose name was pressed. Its moment stays chosen, for the way back.
    pub fn tagged(&mut self, w: &BigWindow, event: i32) -> Option<i64> { let (ts, id) = self.events.get(event as usize).map(|e| (e.ts, e.id))?; self.around(w, ts); Some(id) }
}

#[test]
fn choosing_narrows_the_others() {
    let t = |app: &str, remote: &str, country: &str, rx: f64| Talk { app: app.into(), title: app.to_uppercase(), remote: remote.into(), country: country.into(), port: 443, rx, ..Default::default() };
    let all = [t("a", "x", "DE", 5.0), t("b", "y", "US", 9.0), t("a", "y", "US", 1.0)];
    let l = lists(&all, &Default::default());
    assert_eq!(l[0].iter().map(|i| (i.key.as_str(), i.rx, i.n)).collect::<Vec<_>>(), [("b", 9.0, 1), ("a", 6.0, 2)]);
    let l = lists(&all, &[None, None, None, Some("DE".into())]);
    assert_eq!((l[0].len(), l[1].len(), l[3].len()), (1, 1, 2));
}
