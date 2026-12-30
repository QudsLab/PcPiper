// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What the computer does: processor, memory, graphics, disk and network over the time, who it is, and the parts themselves.
use crate::{look, band::{self, own, Def, Draw, Face, Time}, kit::*, scene::*, shell::{ranges, together, Answer, Cx, Job, Sum}, text::*};
use whoisthere_model::*;

/// Name, and how it is written.
const WHAT: [(&str, fn(f64) -> String); 6] = [("Processor", percent), ("Memory", bytes), ("Graphics", percent), ("Graphics memory", bytes), ("Disk", rate), ("Network", rate)];
const GAP: f32 = 14.0;
pub struct System { part: Part, /** Where the list opens. */ face: R, time: Time, what: usize, then: Option<((f64, f64), Vec<AppUse>)>, open: bool, held: Option<Snapshot> }
impl Default for System { fn default() -> System { System { part: Part::All, face: R::default(), time: Time::new("system", None), what: 0, then: None, open: false, held: None } } }
fn opened(v: f64) -> String { format!("{v:.0}×") }

struct Who { l: Vec<(Sum, f64)>, show: fn(f64) -> String, /** Counted, not measured. */ opened: bool, about: &'static str, whole: f64, /** What is used in all, and the words for the rest. */ left: Option<(f64, &'static str, &'static str)> }
impl System {
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        match (what, a) {
            ("time", a) => self.time.got(a),
            ("who", Answer::Reply(Reply::Apps(l))) => if let Some(s) = self.time.sel { self.then = Some((s, l)); },
            ("parts", Answer::Reply(Reply::Parts(l))) => cx.past.old = l,
            ("table", Answer::Json(v)) => if let Some(p) = v.as_str() { cx.say(format!("Kept in {p}")); },
            (_, Answer::Bad(e)) => cx.say(e), _ => {}
        }
    }
    fn who(&self, cx: &Cx, s: &Snapshot) -> Who {
        let h = &s.host; let i = self.what; let mut show = WHAT[i].1; let mut about = "";
        let mut l: Vec<(Sum, f64)> = if let Some((_, apps)) = &self.then { about = "on average"; apps.iter().map(|a| { let v = [a.cpu, a.ram, a.gpu, 0.0, a.read + a.write, a.rx + a.tx]; (Sum { app: a.app.clone(), title: a.title.clone(), path: a.path.clone(), n: 0, v, rx: a.rx, tx: a.tx }, v[i]) }).collect() }
            else {
                // Traffic and disk come in bursts, so they are the average of a minute.
                let burst = i > 3; if burst { about = "average of the last minute"; }
                let mut l: Vec<_> = together(s).into_iter().map(|a| { let v = cx.past.apps.get(&a.app).filter(|p| burst && !p.is_empty()).map_or(a.v[i], |p| p.iter().map(|x| x[i]).sum::<f64>() / p.len() as f64); (a, v) }).collect();
                if i == 5 && !cx.counted() { show = opened; about = "connections open now"; for (a, v) in &mut l { *v = s.conns.iter().filter(|c| !c.remote.is_empty() && c.app == a.app).count() as f64; } }
                l
            };
        l.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.title.cmp(&b.0.title))); let own: f64 = l.iter().map(|a| a.1).sum();
        let avg = |now: f64, of: fn(&Point) -> f64| self.then.as_ref().map_or(now, |t| self.time.mean(t.0, of)); let cards: u64 = h.cards.iter().filter(|c| !c.npu).map(|c| c.ram_total).sum();
        let (top, left) = match i { 0 => (100.0, Some((avg(h.cpu, |p| p.cpu), "Everything else", "Idle"))), 1 => (h.ram_total as f64, Some((avg(h.ram_used as f64, |p| p.ram), SHARED, "Free"))), 2 => (100.0, Some((avg(h.gpu.unwrap_or(0.0), |p| p.gpu), "Everything else", "Idle"))), 3 => (if cards > 0 { cards } else { h.gpu_ram } as f64, Some((h.gpu_ram as f64, SHARED, "Free"))), _ => (0.0, None) };
        Who { whole: own.max(top).max(1e-9), opened: i == 5 && self.then.is_none() && !cx.counted(), l, show, about, left }
    }
    fn row(&self, ui: &mut Ui, cx: &mut Cx, at: R, a: &Sum, v: f64, w: &Who, most: f64) { let was = ui.dye([look::CPU, 2, 3, 3, look::DISK, look::NET][self.what]); self.line(ui, cx, at, a, v, w, most); ui.t = was; }
    #[allow(clippy::too_many_arguments)]
    fn line(&self, ui: &mut Ui, cx: &mut Cx, at: R, a: &Sum, v: f64, w: &Who, most: f64) {
        let t = ui.t; let hit = ui.spot(id("who", (&a.app, self.open, at.y as i32 > 0)), at, &a.title, 8.0, 0, t.raise); if hit.click { cx.open = Some(a.app.clone()); } if hit.right { let m = cx.app_items(&a.app, &a.title, &a.path); cx.menu(ui.mouse, m); }
        cx.icon(ui, &a.path, at.x + 10.0, at.mid(), 26.0); let part = !matches!(self.what, 0 | 2); let right = at.right() - 12.0; let num = 86.0; let pc = if part { 52.0 } else { 0.0 };
        ui.num(r(right - pc - num, at.y, num, at.h), &(w.show)(v), 13.0, t.ink); if part { ui.num(r(right - pc, at.y, pc, at.h), &percent(v / w.whole * 100.0), 12.0, t.soft); }
        let mut x = right - pc - num - 14.0; let room = x - at.x - 48.0; let chart = self.then.is_none() && self.held.is_none() && !w.opened && room > 250.0;
        let bar = (room * 0.24).clamp(50.0, 150.0); ui.meter(r(x - bar, at.mid() - 2.5, bar, 5.0), v / most, t.rx); x -= bar + 14.0;
        if chart { let i = self.what; if let Some(p) = cx.past.apps.get(&a.app) { ui.spark(id("who line", (&a.app, i)), r(x - 84.0, at.mid() - 12.0, 84.0, 24.0), p.iter().map(|x| x[i]), None, t.rx); } x -= 98.0; }
        let name = r(at.x + 46.0, at.y, x - at.x - 48.0, at.h); if a.n == 0 { ui.word(name, &a.title, 14.0, t.ink); } else { ui.word(r(name.x, at.mid() - 19.0, name.w, 20.0), &a.title, 14.0, t.ink); ui.word(r(name.x, at.mid() + 1.0, name.w, 17.0), &if a.n == 1 { "1 process".into() } else { format!("{} processes", a.n) }, 12.0, t.soft); }
    }
    /// The wheel over a chart.
    pub fn zoom(&mut self, cx: &mut Cx, by: f32, at: (f32, f32)) -> bool { !self.open && self.time.zoom(cx, by, at) }
    /// What stands on the left, and what is shown of it.
    fn parts(s: &Snapshot) -> Vec<Part> {
        let h = &s.host; let mut l = vec![Part::All, Part::Cpu, Part::Ram]; if h.cards.is_empty() { if h.gpu.is_some() { l.push(Part::Gpu(0)); } } else { l.extend((0..h.cards.len()).map(Part::Gpu)); }
        l.extend(hardware(s).into_iter().filter_map(|d| d.0).map(|d| Part::Disk(d.number))); l.push(Part::Net); if h.battery.is_some() { l.push(Part::Battery); } l
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; self.time.begin(ui); self.time.work(cx); let mut at = at; let Some(s) = cx.shot.clone() else { return }; let (from, to) = self.time.span(); if from > 0.0 { cx.every("system", "parts", 60.0, || Job::Ask(Request::Parts { from: from as i64 - 60, to: to as i64 })); }
        let l = System::parts(&s); if !l.contains(&self.part) { self.part = Part::All; }
        // The time: chosen, stopped, looked at closer, and kept as a table.
        let mut bar = at.cut_top(38.0); at.cut_top(8.0);
        if let Some(i) = ui.pick_r("system range", &mut bar, &ranges(), self.time.range) { self.time.set_range(cx, i); self.then = None; cx.stale("system", "parts"); } if self.time.go_on(ui, cx, &mut bar) { self.then = None; self.open = false; }
        if ui.press_r(id("system save", 0), &mut bar, "", "save", How::Plain) { self.table(cx, &s); }
        if self.part == Part::All && ui.press_r(id("who all", 0), &mut bar, if self.then.is_some() { "Who was it" } else { "Who is it" }, "", How::Plain) { self.open = !self.open; self.held = None; }
        let span = self.time.secs() as f64; let (a, b) = self.time.view(); let says = match (self.time.pointed(), self.time.sel) { (Some(p), _) => second_or_day(p, span), (_, Some((a, b))) => format!("{} – {}, on average", second_or_day(a, span), second_or_day(b, span)), _ if self.time.stopped() => format!("Stopped at {}. Recording goes on.", second_or_day(b, span)), _ => "Turn the wheel over a chart to look closer".into() }; ui.word(r(bar.x + 4.0, bar.y, bar.w - 10.0, bar.h), &says, 13.0, t.soft);
        // The parts begin where the charts begin, and end with the last one.
        let mut rail = at.cut_left(if at.w > 1500.0 { 230.0 } else { 196.0 }); at.cut_left(GAP); rail.h = rail.h.min(l.len() as f32 * 58.0 + 15.0); self.rail(ui, cx, rail, &s, &l);
        let c = at.cut_top(46.0); at.cut_top(10.0); ui.panel(c); let mut i = c.inset(9.0, 7.0); let e = format!("{} – {}", second_or_day(a, span), second_or_day(b, span)); let w = i.cut_right(wide(&e, 11.5, N) + 14.0); ui.num(r(w.x, w.y, w.w - 4.0, w.h), &e, 11.5, t.soft); let was = ui.dye(look::CPU); self.time.strip(ui, cx, i, [|p| p.cpu, |p| p.gpu], Some(100.0)); ui.t = was;
        let chosen = if self.part == Part::All { self.face = r(at.x, at.y, at.w, 0.0); self.all(ui, cx, at, &s) } else {
            let mut out = false; ui.flow(id("system", &format!("{:?}", self.part)), r(at.x, at.y, at.w + 12.0, at.h), |ui, p| { let top = p.y; let mut p = r(p.x, p.y, at.w, 1e6); out = self.one(ui, cx, &mut p, &s); p.y - top }); out
        };
        if chosen { if let Some((a, b)) = self.time.sel { self.then = None; self.open = false; cx.ask("system", "who", Request::Apps { from: a.floor() as i64, to: b.ceil() as i64 }); } }
        if self.open { self.list(ui, cx, &s, at, self.face); }
    }
    fn rail(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, s: &Snapshot, l: &[Part]) {
        let t = ui.t; let h = &s.host; ui.panel(at);
        ui.scroll(id("system rail", 0), at.inset(1.0, 7.0), l.len() as f32 * 58.0, |ui, p| for (i, q) in l.iter().enumerate() {
            let c = r(p.x + 6.0, p.y + i as f32 * 58.0, p.w - 12.0, 55.0); let on = self.part == *q;
            let (name, value, key, top) = match q {
                Part::All => ("Everything".to_string(), format!("Running for {}", lasting(h.up_secs as f64)), String::new(), None), Part::Cpu => ("Processor".into(), percent(h.cpu), "cpu".into(), Some(100.0)), Part::Ram => ("Memory".into(), bytes(h.ram_used as f64), "ram".into(), Some(h.ram_total as f64)),
                Part::Gpu(i) => (called(h, *i), percent(h.cards.get(*i).and_then(|c| c.load).or(if h.cards.get(*i).is_some_and(|c| c.npu) { None } else { h.gpu }).unwrap_or(0.0)), if h.cards.is_empty() { "gpu".into() } else { format!("load{i}") }, Some(100.0)),
                Part::Disk(n) => { let d = h.disks.iter().find(|d| d.number == *n); (format!("Disk {}", letters(s, *n)), d.map_or("0 B/s".into(), |d| rate(d.read + d.write)), format!("busy{n}"), Some(100.0)) }
                Part::Net => ("Network".into(), rate(h.rx + h.tx), "net".into(), None), Part::Battery => ("Battery".into(), h.battery.as_ref().map_or(String::new(), |b| percent(b.level)), "level".into(), Some(100.0)),
            };
            if ui.spot_on(id("system part", i), c, &name, 9.0, if on { t.lit() } else { 0 }, t.chosen, on).click { self.part = *q; self.open = false; self.what = match q { Part::Cpu | Part::All => 0, Part::Ram => 1, Part::Gpu(_) => 2, Part::Disk(_) => 4, _ => 5 }; }
            ui.sign(q.sign(h), c.x + 12.0, c.mid() - 9.0, 18.0, if on { t.rx } else { t.soft }); let line = if key.is_empty() { 0.0 } else { (c.w * 0.31).round() }; let w = c.w - 48.0 - line;
            ui.text(r(c.x + 41.0, c.y + 8.0, w, 20.0), &name, 13.5, t.ink, if on { B } else { W }, AL); ui.text(r(c.x + 41.0, c.y + 28.0, w + 4.0, 18.0), &value, 12.0, t.soft, if key.is_empty() { W } else { N }, AL);
            if line > 0.0 { if let Some(l) = cx.past.long.get(&key) { let from = l.len().saturating_sub(60); let was = ui.dye(look::part_of(q.sign(h))); let ink = ui.t.rx; ui.spark(id("rail line", i), r(c.right() - line - 8.0, c.y + 13.0, line, 29.0), l.iter().skip(from).map(|p| (p.1[0] + if key == "net" { p.1[1] } else { 0.0 }) as f64), top, ink); ui.t = was; } }
        });
    }
    /// The charts of all parts at once, all with the same time under them.
    fn all(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, s: &Snapshot) -> bool {
        let h = &s.host; let v = self.time.view(); let line = |k: String| cx.past.line(&k, v); let two = |mut d: Def, a, b| { d.draw = Draw::Twin; d.names = Some([a, b]); d };
        let mut l: Vec<Option<Def>> = vec![Some(band::cpu()), None, Some(band::ram(h.ram_total as f64))]; let many = h.cards.len() > 1;
        if !many && h.gpu.is_some() { l.push(Some(band::gpu())); }
        for (i, c) in h.cards.iter().enumerate() {
            let n = |s: &str| format!("{}{s}", called(h, i)); if many { l.push(Some(own(n(""), "gpu", percent, Some(100.0), line(format!("load{i}"))))); }
            if c.ram_total > 0 { l.push(Some(own(n(" memory"), "chip", bytes, Some(c.ram_total as f64), line(format!("vram{i}"))))); } if c.watts.is_some() { l.push(Some(own(n(" power"), "power", watts, None, line(format!("watts{i}"))))); }
        }
        if cx.past.long.contains_key("heats") { l.push(Some(two(own("Heat, card and disk", "heat", degrees, Some(100.0), line("heats".into())), "Card", "Disk"))); } l.push(Some(band::net()));
        for d in hardware(s).into_iter().filter_map(|d| d.0) { l.push(Some(two(own(format!("Disk {}", letters(s, d.number)), if d.solid == Some(true) { "ssd" } else { "drive" }, rate, None, line(format!("disk{}", d.number))), "Read", "Write"))); }
        if h.battery.is_some() { l.push(Some(own("Battery", "battery", percent, Some(100.0), line("level".into())))); }
        // How full the volumes are changes slowly, so it stands still below.
        let mut at = at; let vol = at.cut_low(62.0); at.cut_low(10.0); self.volumes(ui, vol, s);
        let cols = if at.w > 1500.0 { 4 } else if at.w > 760.0 { 3 } else { 2 }; let rows = l.len().div_ceil(cols); let tall = ((at.h - 10.0 * (rows as f32 - 1.0)) / rows as f32).floor(); let mut out = false;
        let mut each = |me: &mut System, ui: &mut Ui, p: R, tall: f32| for (i, d) in l.iter().enumerate() { let (row, col) = (i / cols, i % cols); let here = (l.len() - row * cols).min(cols); let c = r(p.x, p.y + row as f32 * (tall + 10.0), p.w, tall).col(col, here, 10.0); if !ui.seen(c) { continue; } match d { Some(d) => out |= me.time.band(ui, c, d, true, Face::Tight), None => out |= me.cores(ui, cx, c, h) } };
        if tall >= 92.0 { each(self, ui, at, tall); } else { ui.scroll(id("system all", 0), r(at.x, at.y, at.w + 12.0, at.h), rows as f32 * 128.0 - 10.0, |ui, p| each(self, ui, r(p.x, p.y, at.w, p.h), 118.0)); } out
    }
    /// Each thread is a line, each step to the right a moment. The brighter, the busier.
    fn cores(&mut self, ui: &mut Ui, cx: &Cx, at: R, h: &Host) -> bool {
        let was = ui.dye(look::CPU); let t = ui.t; ui.t = was; ui.panel(at); let mut p = at.inset(11.0, 0.0); let head = p.cut_top(30.0); p.cut_low(9.0); ui.sign("chip", head.x, head.y + 8.0, 15.0, t.soft); ui.word(r(head.x + 23.0, head.y + 5.0, 140.0, 20.0), &format!("{} threads", h.cores.len()), 13.0, t.ink);
        let (a, b) = self.time.view(); let point = self.time.pointed(); let l = &cx.past.carpet; let old = &cx.past.old; let far = cx.past.each(); let born = l.front().map_or(f64::MAX, |x| x.0); let now = match point { Some(ts) => l.iter().min_by(|x, y| (x.0 - ts).abs().total_cmp(&(y.0 - ts).abs())).filter(|x| (x.0 - ts).abs() < 3.0).map(|x| &x.1).or(old.iter().filter(|x| (x.ts as f64) <= ts && ts < x.ts as f64 + far * 1.5).next_back().map(|x| &x.cores)), None => l.iter().rev().find(|x| x.0 <= b + 2.0).map(|x| &x.1) }; let most = now.and_then(|x| x.iter().enumerate().max_by_key(|x| x.1)); if let Some((i, v)) = most { ui.num(r(head.x + 150.0, head.y + 5.0, head.w - 150.0, 20.0), &format!("No. {} {v}%", i + 1), 12.5, t.ink); }
        let plot = r(p.x.round(), p.y.round(), p.w.floor(), p.h.floor()); let n = h.cores.len().max(1); let cols = (plot.w / 4.0).floor().max(1.0) as usize; let secs = (b - a) / cols as f64; let last = (b / secs).floor() as i64; let first = last - cols as i64 + 1;
        let mut all = vec![(0u32, 0u32); cols * n]; let from = l.partition_point(|x| x.0 < a - secs - 2.0);
        for (ts, v, long) in old.iter().map(|x| (x.ts as f64, &x.cores, far)).filter(|x| x.0 < born && x.0 > a - far && x.0 <= b).chain(l.iter().skip(from).take_while(|x| x.0 <= b + 2.0).map(|x| (x.0, &x.1, 1.0))) { let to = ((ts + long).min(if ts < born { born } else { f64::MAX }) / secs).floor() as i64; for c in (ts / secs).floor() as i64..=to { let c = c - first; if c < 0 || c >= cols as i64 { continue; } for (i, v) in v.iter().enumerate().take(n) { let o = &mut all[i * cols + c as usize]; o.0 += *v as u32; o.1 += 1; } } }
        let key = id("carpet", 0); let k = ui.scale; let pic = ui.kept(key, id("", (&all, t.rx, t.grid, plot.w as i32, plot.h as i32)), |_| {
            let (w, hh) = ((plot.w * k) as u32, (plot.h * k) as u32); let mut b = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w.max(1), hh.max(1)); let mix = |v: f32| { let f = |s: u32| { let (x, y) = (((t.grid >> s) & 255) as f32, ((t.rx >> s) & 255) as f32); (x + (y - x) * v) as u8 }; slint::Rgba8Pixel::new(f(16), f(8), f(0), 255) };
            let (cw, ch) = (w as f32 / cols as f32, hh as f32 / n as f32); let gap = if ch >= 4.0 * k { 1.0 * k } else { 0.0 };
            for (i, p) in b.make_mut_slice().iter_mut().enumerate() { let (x, y) = ((i as u32 % w.max(1)) as f32, (i as u32 / w.max(1)) as f32); let (c, q) = ((x / cw) as usize, (y / ch) as usize); if c >= cols || q >= n || y - q as f32 * ch >= ch - gap || x - c as f32 * cw >= cw - k { continue; } let (s, m) = all[q * cols + c]; *p = mix(if m == 0 { 0.0 } else { (s as f32 / m as f32 / 100.0).powf(0.75) }); }
            slint::Image::from_rgba8(b)
        });
        ui.picture(plot, pic, true, 0); let out = self.time.touch(ui, id("plot", "carpet"), plot, true); if let Some(ts) = point { ui.rect(r(plot.x + ((ts - a) / (b - a)) as f32 * plot.w, plot.y, 1.0, plot.h), t.ink, 0, 0.0); } out
    }
    fn volumes(&self, ui: &mut Ui, at: R, s: &Snapshot) {
        let was = ui.dye(look::DISK); let t = ui.t; ui.t = was; ui.panel(at); let n = s.volumes.len(); if n == 0 { return; } let i = at.inset(14.0, 0.0);
        for (k, v) in s.volumes.iter().enumerate() { let c = i.col(k, n, 22.0); let full = v.used as f64 / v.total.max(1) as f64; let name = crate::own_name(&v.name); let long = (wide(name, 14.0, B) + 8.0).max(28.0); ui.text(r(c.x, c.y + 11.0, long.min(c.w), 20.0), name, 14.0, t.ink, B, AL); let free = format!("{} free", bytes((v.total - v.used) as f64)); let w = wide(&free, 12.0, N) + 6.0; if c.w > w + long + 2.0 { ui.num(r(c.right() - w, c.y + 11.0, w, 20.0), &free, 12.0, t.soft); } if c.w > w + long + 52.0 { ui.word(r(c.x + long, c.y + 11.0, c.w - w - long - 6.0, 20.0), if v.label.is_empty() { "Local disk" } else { &v.label }, 13.0, t.soft); } ui.meter(r(c.x, c.y + 39.0, c.w, 6.0), full, if full > 0.9 { t.bad } else { t.rx }); }
    }
    /// One part of the computer closer.
    fn one(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, s: &Snapshot) -> bool {
        let h = &s.host; let v = self.time.view(); let mut out = false; let big = 268.0; let low = 186.0; let line = |cx: &Cx, k: String| cx.past.line(&k, v);
        macro_rules! row { ($p:expr, $tall:expr, [$($d:expr),* $(,)?]) => { { let l: Vec<Def> = [$($d),*].into_iter().flatten().collect(); if !l.is_empty() { let c = $p.cut_top($tall); $p.cut_top(GAP); for (i, d) in l.iter().enumerate() { out |= self.time.band(ui, c.col(i, l.len(), GAP), d, true, Face::Full); } } } } }
        let note = |mut d: Def, n: String| { d.note = n; Some(d) };
        match self.part {
            Part::Cpu => {
                row!(p, big, [note(band::cpu(), format!("{} threads, {} processes", h.cores.len(), s.procs.len()))]); let c = p.cut_top((h.cores.len() as f32 * 9.0 + 39.0).clamp(130.0, 330.0)); p.cut_top(GAP); out |= self.cores(ui, cx, c, h);
                threads(ui, cx, p, h); facts(ui, p, &[("Running for", lasting(h.up_secs as f64)), ("Processes", s.procs.len().to_string()), ("Threads in use", s.procs.iter().map(|p| p.threads as u64).sum::<u64>().to_string()), (if cfg!(windows) { "Handles" } else { "Open files" }, s.procs.iter().map(|p| p.handles as u64).sum::<u64>().to_string())]); self.used(ui, cx, p, s, &[0]);
            }
            Part::Ram => { row!(p, big, [note(band::ram(h.ram_total as f64), format!("of {}", bytes(h.ram_total as f64)))]); facts(ui, p, &[("In use", bytes(h.ram_used as f64)), ("Free", bytes(h.ram_total.saturating_sub(h.ram_used) as f64)), ("Promised to apps", bytes(h.commit_used as f64)), ("Most it can promise", bytes(h.commit_limit as f64))]); self.used(ui, cx, p, s, &[1]); }
            Part::Gpu(i) => {
                let c = h.cards.get(i); let many = h.cards.len() > 1; let name = c.map_or(String::new(), |c| c.name.clone());
                row!(p, big, [if many { note(own(called(h, i), "gpu", percent, Some(100.0), line(cx, format!("load{i}"))), name) } else { note(band::gpu(), if name.is_empty() { format!("{} of memory in use", bytes(h.gpu_ram as f64)) } else { name }) }]);
                if let Some(c) = c {
                    row!(p, low, [(c.ram_total > 0).then(|| Def { note: format!("of {}", bytes(c.ram_total as f64)), ..own(if c.npu { "Memory" } else { "Graphics memory" }, "chip", bytes, Some(c.ram_total as f64), line(cx, format!("vram{i}"))) }), c.heat.map(|_| own("Temperature", "heat", degrees, Some(100.0), line(cx, format!("heat{i}"))))]);
                    row!(p, low, [if c.watts.is_some() { Some(own("Power", "power", watts, None, line(cx, format!("watts{i}")))) } else { c.power.map(|_| Def { note: "Of the most it may take".into(), ..own("Power", "power", percent, Some(100.0), line(cx, format!("watts{i}"))) }) }, if c.fan.is_some() { Some(own("Fan", "usage", percent, Some(100.0), line(cx, format!("fan{i}")))) } else { c.rpm.map(|_| own("Fan", "usage", rpm, None, line(cx, format!("fan{i}")))) }]);
                }
                self.used(ui, cx, p, s, &[2, 3]);
            }
            Part::Disk(n) => {
                let none = Drive::default(); let d = h.disks.iter().find(|d| d.number == n).unwrap_or(&none); let sign = if d.solid == Some(true) { "ssd" } else { "drive" };
                row!(p, big, [Some(Def { draw: Draw::Twin, names: Some(["Read", "Write"]), ..own(format!("Disk {}", letters(s, n)), sign, rate, None, line(cx, format!("disk{n}"))) })]);
                row!(p, low, [Some(Def { note: "Of the time".into(), ..own("Busy", sign, percent, Some(100.0), line(cx, format!("busy{n}"))) }), d.heat.map(|_| own("Temperature", "heat", degrees, Some(100.0), line(cx, format!("warm{n}"))))]);
                facts(ui, p, &[("Name", d.name.clone()), ("Kind", match d.solid { Some(true) => "Solid state", Some(false) => "Hard disk", _ => "Not told" }.into()), ("Volumes", letters(s, n))]); drives(ui, p, s, n); self.used(ui, cx, p, s, &[4]);
            }
            Part::Net => { row!(p, big, [Some(band::net())]); let open: Vec<&Conn> = s.conns.iter().filter(|c| !c.remote.is_empty()).collect(); let n = |f: &dyn Fn(&Conn) -> String| open.iter().map(|c| f(c)).filter(|k| !k.is_empty()).collect::<std::collections::HashSet<_>>().len().to_string(); facts(ui, p, &[("Connections open", open.len().to_string()), ("Servers", n(&|c| c.remote.clone())), ("Countries", n(&|c| c.country.clone())), ("Apps online", n(&|c| c.app.clone()))]); self.used(ui, cx, p, s, &[5]); }
            Part::Battery => if let Some(b) = &h.battery { row!(p, big, [Some(own("Battery", "battery", percent, Some(100.0), line(cx, "level".into()))), Some(Def { note: if b.charging { "Going in" } else { "Going out" }.into(), ..own("Battery power", "power", watts, None, line(cx, "charge".into())) })]); facts(ui, p, &[("State", if b.charging { "Charging" } else if b.plugged { "Plugged in" } else { "On battery" }.into()), ("Left", b.left.map_or("Not told".into(), |l| lasting(l as f64))), ("Holds", format!("{:.1} Wh", b.capacity as f64 / 1000.0))]); },
            Part::All => {}
        }
        out
    }
    /// Who uses it, or who it was at the chosen time.
    fn used(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, s: &Snapshot, picks: &[usize]) {
        let t = ui.t; if !picks.contains(&self.what) { self.what = picks[0]; }
        let w = self.who(cx, s); let some: Vec<_> = w.l.iter().filter(|a| a.1 > 0.0).collect(); let cols = if p.w > 1500.0 { 3 } else { 2 }; let many = some.len().min(12); let rows = many.div_ceil(cols);
        let tall = if many == 0 { 116.0 } else { 58.0 + 74.0 + rows as f32 * 46.0 + 12.0 }; let c = p.cut_top(tall); p.cut_top(GAP); ui.panel(c); self.face = c;
        let mut b = r(c.x + 16.0, c.y + 8.0, c.w - 32.0, 44.0); let head = b.cut_left(112.0); ui.text(head, if self.then.is_some() { "Who used it" } else { "Who uses it" }, 14.0, t.ink, B, AL); if let Some(i) = if picks.len() > 1 { ui.pick_l("who what", &mut b, &picks.iter().map(|i| WHAT[*i].0).collect::<Vec<_>>(), picks.iter().position(|i| *i == self.what).unwrap_or(0)) } else { None } { self.what = picks[i]; }
        if let Some(((a, e), _)) = &self.then { let s = format!("{} – {}", when(*a, 0.0), when(*e, 0.0)); let c = b.cut_left(wide(&s, 12.0, N) + 10.0); ui.text(c, &s, 12.0, t.soft, N, AL); }
        if many > 0 && ui.press_r(id("who all", 0), &mut b, if self.open { "Close list" } else { "Show all" }, "", How::Plain) { self.open = !self.open; self.held = None; ui.again(0.008); }
        if many > 0 && self.then.is_none() && ui.press_r(id("who map", 0), &mut b, "Usage map", "apps", How::Plain) { cx.fields = Some(self.what); }
        let own: f64 = w.l.iter().map(|a| a.1).sum(); let mut sum = match w.left { Some((v, ..)) => format!("{} of {}", (w.show)(v.min(w.whole)), (w.show)(w.whole)), None => format!("{} in all", (w.show)(own)) }; if !w.about.is_empty() { sum += &format!(", {}", w.about); } ui.text(b, &sum, 13.0, t.soft, W, AR);
        if many == 0 { let text = if self.then.is_some() && self.what == 3 { "Graphics memory of each app is not kept in the history." } else if self.what == 5 { "Quiet: no app sent or received anything in this time." } else { "Quiet: no app used it in this time." }; ui.none(r(c.x + 8.0, c.y + 56.0, c.w - 20.0, 40.0), text); }
        else {
            // Only those with room for their name stand in the strip. All others are in the list below.
            let strip = r(c.x + 16.0, c.y + 58.0, c.w - 32.0, 58.0); let big: Vec<_> = some.iter().filter(|a| (a.1 / w.whole) as f32 * strip.w >= 84.0).take(12).collect(); let small = some.len() - big.len(); let rest: f64 = some.iter().map(|a| a.1).sum::<f64>() - big.iter().map(|a| a.1).sum::<f64>();
            let mut parts: Vec<(String, f64, Option<&Sum>, bool)> = big.iter().map(|a| (a.0.title.clone(), a.1, Some(&a.0), false)).collect(); if small > 0 { parts.push((format!("{small} small ones"), rest, None, false)); }
            if let Some((v, other, free)) = w.left { let o = (v - own).max(0.0); let f = (w.whole - v.max(own)).max(0.0); if o / w.whole > 0.004 { parts.push((other.into(), o, None, false)); } if f / w.whole > 0.004 { parts.push((free.into(), f, None, true)); } }
            let whole: f64 = parts.iter().map(|p| p.1).sum(); let room = strip.w - 3.0 * (parts.len() as f32 - 1.0); let mut x = strip.x;
            for (name, v, a, free) in &parts {
                let c = r(x, strip.y, ((v / whole) as f32 * room).max(1.0), strip.h); x += c.w + 3.0; let fill = if *free { 0 } else if a.is_some() { t.raise } else { t.grid };
                if let Some(a) = a { if ui.spot(id("who part", &a.app), c, name, 7.0, fill, t.hair2).click { cx.open = Some(a.app.clone()); } } else { ui.rect(c, fill, if *free { t.hair2 } else { 0 }, 7.0); if ui.hit_as(id("who rest", name), c, 0).over { ui.tip(&[(name.clone(), 0, false), ((w.show)(*v), 0, true)]); } }
                let mut i = c.inset(10.0, 0.0); if let Some(a) = a { if c.w > 110.0 { cx.icon(ui, &a.path, i.x, c.mid(), 24.0); i.cut_left(33.0); } } if c.w > 60.0 { ui.word(r(i.x, c.y + 10.0, i.w, 19.0), name, 13.0, if a.is_some() { t.ink } else { t.soft }); ui.text(r(i.x, c.y + 30.0, i.w, 17.0), &(w.show)(*v), 12.0, t.soft, N, AL); }
            }
            let most = some[0].1; for (i, a) in some.iter().take(12).enumerate() { let c = r(c.x + 8.0, c.y + 126.0, c.w - 16.0, 46.0).col(i % cols, cols, 6.0); self.row(ui, cx, r(c.x, c.y + (i / cols) as f32 * 46.0, c.w, 44.0), &a.0, a.1, &w, most); }
        }
    }
    /// Everything that is seen now, as a table for other programs.
    fn table(&self, cx: &mut Cx, s: &Snapshot) {
        let (a, b) = self.time.sel.unwrap_or(self.time.view()); let l: Vec<&Point> = self.time.points.iter().filter(|p| p.ts >= a && p.ts <= b).collect(); let mut keys: Vec<&String> = cx.past.long.keys().filter(|k| !["cpu", "ram", "gpu", "net", "heats"].contains(&k.as_str())).collect(); keys.sort();
        let name = |k: &str| { let n = k.trim_start_matches(|c: char| c.is_ascii_lowercase()); let what = &k[..k.len() - n.len()]; let of = n.parse::<usize>().map_or(String::new(), |i| if ["disk", "busy", "warm"].contains(&what) { format!(" {}", letters(s, i as u32)) } else { format!(" {}", i + 1) }); let two = |a: &str| format!("\"{a}{of}\""); match what { "disk" => format!("{},{}", two("Read from disk"), two("Written to disk")), "busy" => two("Disk busy %"), "warm" => two("Disk temperature"), "load" => two("Card %"), "vram" => two("Card memory"), "heat" => two("Card temperature"), "watts" => two("Card power"), "fan" => two("Card fan"), "level" => two("Battery %"), _ => two("Battery watts") } };
        let mut out = format!("Time,Processor %,Memory,Graphics %,Read,Written,Received,Sent{}\n", keys.iter().map(|k| format!(",{}", name(k))).collect::<String>());
        let far = cx.past.each().max(1.0) + 1.0; let more: Vec<(bool, Vec<Point>)> = keys.iter().map(|k| (k.starts_with("disk"), cx.past.line(k, (a, b)))).collect();
        for p in l { out += &format!("{},{:.1},{:.0},{:.1},{:.0},{:.0},{:.0},{:.0}", second_and_day(p.ts), p.cpu, p.ram, p.gpu, p.read, p.write, p.rx, p.tx); for (two, m) in &more { let i = m.partition_point(|x| x.ts <= p.ts + 0.5); let v = i.checked_sub(1).map(|i| &m[i]).filter(|x| p.ts - x.ts <= far).map(|x| [x.rx, x.tx]); out += &match v { Some(v) if *two => format!(",{:.0},{:.0}", v[0], v[1]), Some(v) => format!(",{:.1}", v[0]), None if *two => ",,".into(), None => ",".into() }; } out.push('\n'); }
        cx.job("system", "table", Job::Csv(format!("PcPiper {}.csv", second_and_day(b).replace(':', ".")), out));
    }
    /// All apps, over the page. It can stand still so that it can be read.
    fn list(&mut self, ui: &mut Ui, cx: &mut Cx, s: &Snapshot, room: R, near: R) {
        let t = ui.t; let shot = self.held.clone().unwrap_or_else(|| s.clone()); let w = self.who(cx, &shot); let some: Vec<_> = w.l.iter().filter(|a| a.1 > 0.0).collect();
        let more = if self.part == Part::All { 42.0 } else { 0.0 }; let h = (some.len() as f32 * 46.0 + 76.0 + more).min(600.0).min(room.h - 20.0); let at = r(near.right() - 640.0, if near.h == 0.0 { near.y } else { near.y - h - 8.0 }.clamp(room.y, (room.low() - h).max(room.y)), 640.0, h);
        // It belongs to the page, so the page stays clear behind it.
        ui.layer(r(0.0, 0.0, ui.size.0, ui.size.1)); if ui.cover(id("who out", 0), r(0.0, 0.0, ui.size.0, ui.size.1)).click || ui.esc { self.open = false; self.held = None; } ui.cover(id("who box", 0), at); ui.sheet(at);
        let mut b = r(at.x + 16.0, at.y + 8.0, at.w - 26.0, 44.0); let c = b.cut_right(34.0); if ui.spot(id("who close", 0), r(c.x, c.mid() - 16.0, 32.0, 32.0), "Close", 7.0, 0, t.raise).click { self.open = false; self.held = None; } ui.sign("close", c.x + 8.0, c.mid() - 8.0, 16.0, t.soft); b.cut_right(6.0);
        if self.then.is_none() { let still = self.held.is_some(); if ui.press_r(id("who stop", 0), &mut b, if still { "Resume" } else { "Stop" }, if still { "play" } else { "pause" }, if still { How::Red } else { How::Plain }) { self.held = if still { None } else { Some(s.clone()) }; } }
        if ui.press_r(id("who fields", 0), &mut b, "Usage map", "apps", How::Plain) { cx.fields = Some(self.what); self.open = false; self.held = None; }
        ui.title(b, WHAT[self.what].0, ""); let x = wide(WHAT[self.what].0, 14.0, B) + 12.0; let about = if self.then.is_some() { format!("{} apps", some.len()) } else if self.held.is_some() { format!("Stopped at {}. Recording goes on.", second(shot.ts as f64)) } else { format!("{} apps, live", some.len()) }; ui.word(r(b.x + x, b.y, b.w - x, b.h), &about, 13.0, t.soft);
        if more > 0.0 { let mut b = r(at.x + 14.0, at.y + 52.0, at.w - 28.0, 38.0); if let Some(i) = ui.pick_l("who of", &mut b, &WHAT.map(|w| w.0), self.what) { self.what = i; } } let list = r(at.x + 8.0, at.y + 58.0 + more, at.w - 12.0, at.h - 68.0 - more); if some.is_empty() { ui.none(list, "No app used any of it."); }
        else { let most = some[0].1; ui.scroll(id("who list", 0), list, some.len() as f32 * 46.0, |ui, p| for (i, a) in some.iter().enumerate() { let c = r(p.x, p.y + i as f32 * 46.0, p.w - 12.0, 44.0); if ui.seen(c) { self.row(ui, cx, c, &a.0, a.1, &w, most); } }); }
        ui.close();
    }
}
/// What can be looked at.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part { All, Cpu, Ram, Gpu(usize), Disk(u32), Net, Battery }
/// What the system itself takes, and what several apps have together.
pub const SHARED: &str = if cfg!(windows) { "Windows and shared" } else { "System and shared" };
/// The name of a card: a number only where there are several of its kind.
fn called(h: &Host, i: usize) -> String {
    let npu = h.cards.get(i).is_some_and(|c| c.npu); let word = if npu { "NPU" } else { "Graphics" };
    if h.cards.iter().filter(|c| c.npu == npu).count() < 2 { return word.into(); } format!("{word} {}", h.cards.iter().take(i + 1).filter(|c| c.npu == npu).count())
}
impl Part { fn sign(&self, h: &Host) -> &'static str { match self { Part::All => "all", Part::Cpu => "system", Part::Ram => "ram", Part::Gpu(_) => "gpu", Part::Disk(n) => if h.disks.iter().any(|d| d.number == *n && d.solid == Some(true)) { "ssd" } else { "drive" }, Part::Net => "map", Part::Battery => "battery" } } }
fn watts(v: f64) -> String { if v < 10.0 { format!("{v:.1} W") } else { format!("{v:.0} W") } }
fn rpm(v: f64) -> String { format!("{v:.0} rpm") }
fn second_or_day(ts: f64, span: f64) -> String { if span <= 86400.0 { second(ts) } else if span < 2.6e7 { day(ts) } else { format!("{} {}", day(ts).split(',').next().unwrap_or(""), &second_and_day(ts)[..4]) } }
/// 2026-12-26 14:03:07, as tables want it.
fn second_and_day(ts: f64) -> String {
    let s = ts as i64 + zone(); let (d, s) = (s.div_euclid(86400) + 719468, s.rem_euclid(86400)); let era = d.div_euclid(146097); let doe = d.rem_euclid(146097); let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{}-{m:02}-{:02} {:02}:{:02}:{:02}", yoe + era * 400 + i64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1, s / 3600, s % 3600 / 60, s % 60)
}
#[test]
fn writes_the_day() { crate::text::set_zone(0); assert_eq!((second_and_day(0.0), second_and_day(1_798_293_787.0)), ("1970-01-01 00:00:00".into(), "2026-12-26 14:03:07".into())); }
/// The letters of the volumes on a disk.
fn letters(s: &Snapshot, n: u32) -> String { let l: Vec<&str> = s.volumes.iter().filter(|v| v.disk == Some(n)).map(|v| v.name.as_str()).collect(); if l.is_empty() { (n + 1).to_string() } else { l.join(" ") } }
/// A few things in words, beside each other.
fn facts(ui: &mut Ui, p: &mut R, l: &[(&str, String)]) { let t = ui.t; let c = p.cut_top(62.0); p.cut_top(GAP); ui.panel(c); let i = c.inset(16.0, 0.0); for (k, (n, v)) in l.iter().enumerate() { let c = i.col(k, l.len(), 14.0); ui.word(r(c.x, c.y + 11.0, c.w, 19.0), n, 13.0, t.soft); ui.text(r(c.x, c.y + 31.0, c.w, 20.0), v, 13.5, t.ink, N, AL); } }
/// So many beside each other that no row has a hole.
fn grid(n: usize, w: f32, least: f32) -> (usize, usize) { let max = (((w + 12.0) / (least + 12.0)) as usize).max(1); let rows = n.div_ceil(max).max(1); (n.div_ceil(rows).max(1), rows) }
/// Every thread by its number, small.
fn threads(ui: &mut Ui, cx: &Cx, p: &mut R, h: &Host) {
    if h.cores.is_empty() { return; } let was = ui.dye(look::CPU); let t = ui.t; let (n, rows) = grid(h.cores.len(), p.w - 24.0, 118.0); let c = p.cut_top(rows as f32 * 40.0 + 14.0); p.cut_top(GAP); ui.panel(c); let at = c.inset(14.0, 8.0);
    for (i, v) in h.cores.iter().enumerate() { let c = r(at.x, at.y + (i / n) as f32 * 40.0, at.w, 36.0).col(i % n, n, 14.0); ui.text(r(c.x, c.y, 24.0, c.h), &(i + 1).to_string(), 11.5, t.faint, N, AL); ui.spark(id("core", i), r(c.x + 22.0, c.y + 7.0, c.w - 62.0, 22.0), cx.past.cores.iter().map(|l| l.get(i).copied().unwrap_or(0.0)), Some(100.0), t.rx); ui.num(r(c.right() - 40.0, c.y, 40.0, c.h), &format!("{v:.0}%"), 12.0, if *v >= 80.0 { t.tx } else { t.ink }); } ui.t = was;
}
/// Real disks with their volumes: two letters on one disk share its speed.
pub fn hardware(s: &Snapshot) -> Vec<(Option<&Drive>, Vec<&Volume>)> {
    let mut l: Vec<(Option<&Drive>, Vec<&Volume>)> = s.host.disks.iter().map(|d| (Some(d), s.volumes.iter().filter(|v| v.disk == Some(d.number)).collect::<Vec<_>>())).filter(|d| !d.1.is_empty()).collect();
    for v in &s.volumes { if !l.iter().any(|d| d.1.iter().any(|o| o.name == v.name)) { l.push((None, vec![v])); } } l.sort_by(|a, b| a.1[0].name.cmp(&b.1[0].name)); l
}
/// How full the volumes of one disk are.
fn drives(ui: &mut Ui, p: &mut R, s: &Snapshot, n: u32) {
    let was = ui.dye(look::DISK); let t = ui.t; ui.t = was; let l: Vec<&Volume> = s.volumes.iter().filter(|v| v.disk == Some(n)).collect(); if l.is_empty() { return; } let c = p.cut_top(82.0); p.cut_top(GAP); ui.panel(c); let i = c.inset(16.0, 12.0);
    for (k, v) in l.iter().enumerate() { let q = i.col(k, l.len(), 26.0); let full = v.used as f64 / v.total.max(1) as f64; ui.text(r(q.x, q.y, 30.0, 20.0), &v.name, 14.0, t.ink, B, AL); ui.word(r(q.x + 30.0, q.y, q.w - 90.0, 20.0), if v.label.is_empty() { "Local disk" } else { &v.label }, 13.0, t.soft); ui.num(r(q.right() - 60.0, q.y, 60.0, 20.0), &percent(full * 100.0), 13.0, t.ink); ui.meter(r(q.x, q.y + 27.0, q.w, 6.0), full, if full > 0.9 { t.bad } else { t.rx }); ui.text(r(q.x, q.y + 38.0, q.w, 18.0), &format!("{} free of {}", bytes((v.total - v.used) as f64), bytes(v.total as f64)), 12.0, t.soft, N, AL); }
}
