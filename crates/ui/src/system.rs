//! What the computer does: processor, memory, graphics, disk and network over the time, who it is, and the parts themselves.
use crate::{band::{self, Def, Time}, kit::*, scene::*, shell::{ranges, together, Answer, Cx, Sum}, text::*};
use whoisthere_model::*;

/// Name, and how it is written.
const WHAT: [(&str, fn(f64) -> String); 6] = [("Processor", percent), ("Memory", bytes), ("Graphics", percent), ("Graphics memory", bytes), ("Disk", rate), ("Network", rate)];
const GAP: f32 = 14.0;
pub struct System { time: Time, what: usize, then: Option<((f64, f64), Vec<AppUse>)>, open: bool, held: Option<Snapshot> }
impl Default for System { fn default() -> System { System { time: Time::new("system", None), what: 0, then: None, open: false, held: None } } }
fn opened(v: f64) -> String { format!("{v:.0}×") }

struct Who { l: Vec<(Sum, f64)>, show: fn(f64) -> String, /** Counted, not measured. */ opened: bool, about: &'static str, whole: f64, /** What is used in all, and the words for the rest. */ left: Option<(f64, &'static str, &'static str)> }
impl System {
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        match (what, a) {
            ("time", a) => self.time.got(a),
            ("who", Answer::Reply(Reply::Apps(l))) => if let Some(s) = self.time.sel { self.then = Some((s, l)); },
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
        let avg = |now: f64, of: fn(&Point) -> f64| self.then.as_ref().map_or(now, |t| self.time.mean(t.0, of)); let cards: u64 = h.cards.iter().map(|c| c.ram_total).sum();
        let (top, left) = match i { 0 => (100.0, Some((avg(h.cpu, |p| p.cpu), "Everything else", "Idle"))), 1 => (h.ram_total as f64, Some((avg(h.ram_used as f64, |p| p.ram), "Windows and shared", "Free"))), 2 => (100.0, Some((avg(h.gpu.unwrap_or(0.0), |p| p.gpu), "Everything else", "Idle"))), 3 => (if cards > 0 { cards } else { h.gpu_ram } as f64, Some((h.gpu_ram as f64, "Windows and shared", "Free"))), _ => (0.0, None) };
        Who { whole: own.max(top).max(1e-9), opened: i == 5 && self.then.is_none() && !cx.counted(), l, show, about, left }
    }
    fn row(&self, ui: &mut Ui, cx: &mut Cx, at: R, a: &Sum, v: f64, w: &Who, most: f64) {
        let t = ui.t; if ui.spot(id("who", (&a.app, self.open, at.y as i32 > 0)), at, &a.title, 8.0, 0, t.raise).click { cx.open = Some(a.app.clone()); }
        cx.icon(ui, &a.path, at.x + 10.0, at.mid(), 26.0); let part = !matches!(self.what, 0 | 2); let right = at.right() - 12.0; let num = 86.0; let pc = if part { 52.0 } else { 0.0 };
        ui.num(r(right - pc - num, at.y, num, at.h), &(w.show)(v), 13.0, t.ink); if part { ui.num(r(right - pc, at.y, pc, at.h), &percent(v / w.whole * 100.0), 12.0, t.soft); }
        let mut x = right - pc - num - 14.0; let room = x - at.x - 48.0; let chart = self.then.is_none() && self.held.is_none() && !w.opened && room > 250.0;
        let bar = (room * 0.24).clamp(50.0, 150.0); ui.meter(r(x - bar, at.mid() - 2.5, bar, 5.0), v / most, t.rx); x -= bar + 14.0;
        if chart { let i = self.what; if let Some(p) = cx.past.apps.get(&a.app) { ui.spark(id("who line", (&a.app, i)), r(x - 84.0, at.mid() - 12.0, 84.0, 24.0), p.iter().map(|x| x[i]), None, t.rx); } x -= 98.0; }
        let name = r(at.x + 46.0, at.y, x - at.x - 48.0, at.h); if a.n == 0 { ui.word(name, &a.title, 14.0, t.ink); } else { ui.word(r(name.x, at.mid() - 19.0, name.w, 20.0), &a.title, 14.0, t.ink); ui.word(r(name.x, at.mid() + 1.0, name.w, 17.0), &if a.n == 1 { "1 process".into() } else { format!("{} processes", a.n) }, 12.0, t.soft); }
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; self.time.begin(ui); self.time.work(cx); let mut at = at; let mut bar = at.cut_top(44.0); at.cut_top(6.0); bar.cut_right(0.0);
        if let Some(i) = ui.pick_r("system range", &mut bar, &ranges(), self.time.range) { self.time.set_range(cx, i); self.then = None; } if self.time.go_on(ui, cx, &mut bar) { self.then = None; }
        let hint = match self.time.sel { Some((a, b)) => format!("Stopped at {} – {}", when(a, self.time.secs() as f64), when(b, self.time.secs() as f64)), None => "Click a chart to see who it was".into() }; let c = bar.cut_right(wide(&hint, 13.0, W) + 14.0); ui.word(c, &hint, 13.0, t.soft); ui.word(r(bar.x + 4.0, bar.y, bar.w - 10.0, bar.h), &cx.here.0.clone(), 13.0, t.soft);
        let Some(s) = cx.shot.clone() else { return }; let mut all = false; let mut face = R::default();
        ui.flow(id("system", 0), r(at.x, at.y, at.w + 12.0, at.h), |ui, p| {
            let mut p = r(p.x, p.y, at.w, 1e6); let top = p.y; let h = &s.host;
            let c = p.cut_top(66.0); p.cut_top(GAP); ui.panel(c); let mut i = c.inset(16.0, 11.0); let n = i.cut_left(190.0); ui.text(r(n.x, n.y + 1.0, n.w, 20.0), "Processor and graphics", 14.0, t.ink, B, AL); ui.word(r(n.x, n.y + 22.0, n.w, 18.0), "Pull the ends to look closer", 12.0, t.soft);
            let (a, b) = self.time.view(); let span = self.time.secs() as f64; let edges = format!("{} – {}", when(a, span), when(b, span)); let e = i.cut_right(wide(&edges, 12.0, N) + 16.0); ui.num(e, &edges, 12.0, t.soft); i.cut_left(6.0); self.time.strip(ui, cx, i, [|p| p.cpu, |p| p.gpu], Some(100.0));
            let card = h.cards.first(); let defs: [Def; 5] = [Def { note: format!("{} threads, running for {}", h.cores.len(), lasting(h.up_secs as f64)), ..band::cpu() }, Def { note: format!("of {}", bytes(h.ram_total as f64)), ..band::ram(h.ram_total as f64) }, Def { note: if h.gpu.is_none() { "Not measured here".into() } else { format!("{}{} in use", card.map_or(String::new(), |c| format!("{}, ", c.name)), bytes(h.gpu_ram as f64)) }, ..band::gpu() }, band::disk(), band::net()];
            let mut chosen = false; for (n, l) in [(3, &defs[..3]), (2, &defs[3..])] { let c = p.cut_top(248.0); p.cut_top(GAP); for (i, d) in l.iter().enumerate() { chosen |= self.time.band(ui, c.col(i, n, GAP), d, true, false); } }
            if chosen { if let Some((a, b)) = self.time.sel { self.then = None; self.open = false; cx.ask("system", "who", Request::Apps { from: a.floor() as i64, to: b.ceil() as i64 }); } }
            // Who it is
            let w = self.who(cx, &s); let some: Vec<_> = w.l.iter().filter(|a| a.1 > 0.0).collect(); let cols = if p.w > 1500.0 { 3 } else { 2 }; let many = some.len().min(12); let rows = many.div_ceil(cols);
            let tall = if many == 0 { 116.0 } else { 58.0 + 74.0 + rows as f32 * 46.0 + 12.0 }; let c = p.cut_top(tall); p.cut_top(GAP); ui.panel(c); face = c;
            let mut b = r(c.x + 16.0, c.y + 8.0, c.w - 32.0, 44.0); let head = b.cut_left(112.0); ui.text(head, if self.then.is_some() { "Who used it" } else { "Who uses it" }, 14.0, t.ink, B, AL); if let Some(i) = ui.pick_l("who what", &mut b, &WHAT.map(|w| w.0), self.what) { self.what = i; }
            if let Some(((a, e), _)) = &self.then { let s = format!("{} – {}", when(*a, 0.0), when(*e, 0.0)); let c = b.cut_left(wide(&s, 12.0, N) + 10.0); ui.text(c, &s, 12.0, t.soft, N, AL); }
            all = many > 0 && ui.press_r(id("who all", 0), &mut b, if self.open { "Close list" } else { "Show all" }, "", How::Plain);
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
            heats(ui, cx, &mut p, h); cores(ui, cx, &mut p, h); drives(ui, cx, &mut p, &s);
            p.y - top
        });
        if all { self.open = !self.open; self.held = None; ui.again(0.008); return; }
        if self.open { self.list(ui, cx, &s, at, face); }
    }
    /// All apps, over the page. It can stand still so that it can be read.
    fn list(&mut self, ui: &mut Ui, cx: &mut Cx, s: &Snapshot, room: R, near: R) {
        let t = ui.t; let shot = self.held.clone().unwrap_or_else(|| s.clone()); let w = self.who(cx, &shot); let some: Vec<_> = w.l.iter().filter(|a| a.1 > 0.0).collect();
        let h = (some.len() as f32 * 46.0 + 76.0).min(560.0).min(room.h - 20.0); let at = r(near.right() - 640.0, (near.y - h - 8.0).clamp(room.y, (room.low() - h).max(room.y)), 640.0, h);
        ui.layer(r(0.0, 0.0, ui.size.0, ui.size.1)); if ui.cover(id("who out", 0), r(0.0, 0.0, ui.size.0, ui.size.1)).click || ui.esc { self.open = false; self.held = None; } ui.cover(id("who box", 0), at); ui.panel(at);
        let mut b = r(at.x + 16.0, at.y + 8.0, at.w - 26.0, 44.0); let c = b.cut_right(34.0); if ui.spot(id("who close", 0), r(c.x, c.mid() - 16.0, 32.0, 32.0), "Close", 7.0, 0, t.raise).click { self.open = false; self.held = None; } ui.sign("close", c.x + 8.0, c.mid() - 8.0, 16.0, t.soft); b.cut_right(6.0);
        if self.then.is_none() { let still = self.held.is_some(); if ui.press_r(id("who stop", 0), &mut b, if still { "Resume" } else { "Stop" }, if still { "play" } else { "pause" }, if still { How::Red } else { How::Plain }) { self.held = if still { None } else { Some(s.clone()) }; } }
        ui.title(b, WHAT[self.what].0, ""); let x = wide(WHAT[self.what].0, 14.0, B) + 12.0; let about = if self.then.is_some() { format!("{} apps", some.len()) } else if self.held.is_some() { format!("Stopped at {}. Recording goes on.", second(shot.ts as f64)) } else { format!("{} apps, live", some.len()) }; ui.word(r(b.x + x, b.y, b.w - x, b.h), &about, 13.0, t.soft);
        let list = r(at.x + 8.0, at.y + 58.0, at.w - 12.0, at.h - 68.0); if some.is_empty() { ui.none(list, "No app used any of it."); }
        else { let most = some[0].1; ui.scroll(id("who list", 0), list, some.len() as f32 * 46.0, |ui, p| for (i, a) in some.iter().enumerate() { let c = r(p.x, p.y + i as f32 * 46.0, p.w - 12.0, 44.0); if ui.seen(c) { self.row(ui, cx, c, &a.0, a.1, &w, most); } }); }
        ui.close();
    }
}
/// A part of the page with a name, `tall` high inside.
fn part(ui: &mut Ui, p: &mut R, name: &str, tall: f32) -> R { let c = p.cut_top(tall + 60.0); p.cut_top(GAP); ui.panel(c); let i = ui.t.ink; ui.text(r(c.x + 16.0, c.y + 12.0, c.w - 32.0, 22.0), name, 14.0, i, B, AL); r(c.x + 16.0, c.y + 44.0, c.w - 32.0, tall) }
/// So many beside each other that no row has a hole.
fn grid(n: usize, w: f32, least: f32) -> (usize, usize) { let max = (((w + 12.0) / (least + 12.0)) as usize).max(1); let rows = n.div_ceil(max).max(1); (n.div_ceil(rows).max(1), rows) }

fn heats(ui: &mut Ui, cx: &Cx, p: &mut R, h: &Host) {
    struct One { name: String, what: &'static str, v: String, sub: String, /** Percent of the most. */ n: Option<f64>, past: Option<String>, top: Option<f64>, hot: bool }
    let mut l: Vec<One> = vec![]; let one = |name: &str, what, v: String, n: Option<f64>| One { name: name.into(), what, v, sub: String::new(), n, past: None, top: None, hot: false };
    for c in &h.cards {
        if let Some(d) = c.heat { l.push(One { past: Some(c.name.clone()), top: Some(100.0), hot: d >= 85.0, ..one(&c.name, "Temperature", degrees(d), Some(d)) }); }
        if c.ram_total > 0 { l.push(One { sub: format!("of {}", bytes(c.ram_total as f64)), ..one(&c.name, "Graphics memory", bytes(c.ram_used as f64), Some(c.ram_used as f64 / c.ram_total as f64 * 100.0)) }); }
        if let Some(w) = c.watts { l.push(One { past: Some(format!("{} W", c.name)), ..one(&c.name, "Power", format!("{w:.0} W"), None) }); } else if let Some(w) = c.power { l.push(one(&c.name, "Power, of the most it may take", percent(w), Some(w))); }
        if let Some(v) = c.load.filter(|_| h.cards.len() > 1) { l.push(one(&c.name, "Load", percent(v), Some(v))); }
        if let Some(f) = c.fan { l.push(one(&c.name, "Fan", percent(f), Some(f))); } else if let Some(f) = c.rpm { l.push(one(&c.name, "Fan", format!("{f:.0} rpm"), None)); }
    }
    for d in &h.heat { l.push(One { past: Some(d.name.clone()), top: Some(100.0), hot: d.heat >= 70.0, ..one(&d.name, if d.name == "Mainboard" { "Temperature" } else { "Disk" }, degrees(d.heat), Some(d.heat)) }); }
    let t = ui.t; let board = h.heat.iter().any(|h| h.name == "Mainboard"); let (n, rows) = grid(l.len().max(1), p.w - 32.0, 200.0); let note = if board { 0.0 } else { 26.0 };
    let at = part(ui, p, "Temperatures and graphics card", rows as f32 * 118.0 - 12.0 + note); if l.is_empty() { ui.none(at, "No part of this computer tells its temperature."); }
    for (i, x) in l.iter().enumerate() {
        let c = r(at.x, at.y + (i / n) as f32 * 118.0, at.w, 106.0).col(i % n, n, 12.0); ui.rect(c, t.bar, t.hair, 9.0); let c = c.inset(12.0, 9.0); let ink = if x.hot { t.bad } else { t.ink };
        let w = wide(&x.v, 15.0, N) + 8.0; ui.num(r(c.right() - 120.0, c.y, 120.0, 20.0), &x.v, 15.0, ink); ui.word(r(c.x, c.y, c.w - w, 20.0), &x.name, 13.0, t.ink); ui.word(r(c.x, c.y + 19.0, c.w - 60.0, 18.0), x.what, 12.0, t.soft); if !x.sub.is_empty() { ui.num(r(c.right() - 100.0, c.y + 19.0, 100.0, 18.0), &x.sub, 11.0, t.soft); }
        let low = r(c.x, c.low() - 38.0, c.w, 38.0); if let Some(p) = x.past.as_ref().and_then(|k| cx.past.heat.get(k)) { ui.spark(id("heat", (&x.name, x.what)), low, p.iter().map(|v| v[0]), x.top, if x.hot { t.bad } else { t.rx }); } else if let Some(n) = x.n { ui.meter(r(low.x, low.low() - 8.0, low.w, 6.0), n / 100.0, t.rx); }
    }
    if !board { ui.word(r(at.x, at.low() - 18.0, at.w, 20.0), "Windows does not tell the temperature of the processor here. That would need a driver of its own.", 13.0, t.soft); }
}
fn cores(ui: &mut Ui, cx: &Cx, p: &mut R, h: &Host) {
    if h.cores.is_empty() { return; } let t = ui.t; let (n, rows) = grid(h.cores.len(), p.w - 32.0, 130.0); let at = part(ui, p, "Processor threads, last minute", rows as f32 * 76.0 - 10.0);
    for (i, v) in h.cores.iter().enumerate() { let c = r(at.x, at.y + (i / n) as f32 * 76.0, at.w, 66.0).col(i % n, n, 10.0); ui.rect(c, t.bar, t.hair, 8.0); ui.text(r(c.x + 10.0, c.y + 6.0, 40.0, 18.0), &(i + 1).to_string(), 12.0, t.soft, N, AL); ui.num(r(c.right() - 70.0, c.y + 6.0, 60.0, 18.0), &format!("{v:.0}%"), 13.0, if *v >= 80.0 { t.tx } else { t.ink }); ui.spark(id("core", i), r(c.x + 10.0, c.y + 28.0, c.w - 20.0, 30.0), cx.past.cores.iter().map(|l| l.get(i).copied().unwrap_or(0.0)), Some(100.0), t.rx); }
}
/// Real disks with their volumes: two letters on one disk share its speed.
pub fn hardware(s: &Snapshot) -> Vec<(Option<&Drive>, Vec<&Volume>)> {
    let mut l: Vec<(Option<&Drive>, Vec<&Volume>)> = s.host.disks.iter().map(|d| (Some(d), s.volumes.iter().filter(|v| v.disk == Some(d.number)).collect::<Vec<_>>())).filter(|d| !d.1.is_empty()).collect();
    for v in &s.volumes { if !l.iter().any(|d| d.1.iter().any(|o| o.name == v.name)) { l.push((None, vec![v])); } } l.sort_by(|a, b| a.1[0].name.cmp(&b.1[0].name)); l
}
fn drives(ui: &mut Ui, cx: &Cx, p: &mut R, s: &Snapshot) {
    let t = ui.t; let l = hardware(s); if l.is_empty() { return; } let cols = if p.w > 1100.0 && l.len() > 1 { 2 } else { 1 }; let tall = |d: &(Option<&Drive>, Vec<&Volume>)| 56.0 + (d.1.len() as f32 * 58.0).max(118.0) + 14.0;
    let rows: Vec<f32> = l.chunks(cols).map(|c| c.iter().map(tall).fold(0.0, f32::max)).collect(); let at = part(ui, p, "Drives", rows.iter().sum::<f32>() + 12.0 * (rows.len() as f32 - 1.0)); let mut y = at.y;
    for (k, row) in l.chunks(cols).enumerate() { for (i, (d, vols)) in row.iter().enumerate() {
        let c = r(at.x, y, at.w, rows[k]).col(i, row.len(), 12.0); ui.rect(c, t.bar, t.hair, 9.0); let mut c = c.inset(14.0, 10.0); let mut head = c.cut_top(46.0); let solid = d.and_then(|d| d.solid);
        ui.dial(head.x, head.y, 38.0, if solid == Some(true) { "ssd" } else { "drive" }, None); head.cut_left(50.0); ui.text(r(head.x, head.y, head.w, 20.0), d.map_or("Drive", |d| &d.name), 14.0, t.ink, B, AL);
        let mut about = vec![match solid { None => "Disk", Some(true) => "Solid state", _ => "Hard disk" }.to_string()]; if vols.len() > 1 { about.push(format!("{} volumes", vols.len())); } if let Some(h) = d.and_then(|d| d.heat) { about.push(degrees(h)); } ui.word(r(head.x, head.y + 20.0, head.w, 18.0), &about.join(", "), 12.0, t.soft);
        let mut pace = c.cut_left((c.w * 0.44).min(330.0)); c.cut_left(20.0); let none = Drive::default(); let d = d.unwrap_or(&none); let past = cx.past.heat.get(&format!("disk{}", d.number)); let top = past.map_or(1e5, |p| p.iter().flatten().copied().fold(1e5, f64::max)) * 1.1;
        for (n, v, ink, i) in [("Read", d.read, t.rx, 0), ("Write", d.write, t.tx, 1)] { let q = pace.cut_top(44.0); ui.dot(q.x + 3.5, q.y + 12.0, 7.0, ink); ui.word(r(q.x + 13.0, q.y + 2.0, 50.0, 20.0), n, 13.0, t.soft); ui.text(r(q.x, q.y + 20.0, 90.0, 18.0), &rate(v), 13.0, t.ink, N, AL); if let Some(p) = past { ui.spark(id("disk line", (d.number, i)), r(q.x + 92.0, q.y + 4.0, q.w - 92.0, 32.0), p.iter().map(|x| x[i]), Some(top), ink); } }
        let q = pace.cut_top(24.0); ui.word(r(q.x, q.y, 40.0, 24.0), "Busy", 13.0, t.soft); ui.meter(r(q.x + 44.0, q.mid() - 2.5, q.w - 100.0, 5.0), d.busy / 100.0, if d.busy > 90.0 { t.bad } else { t.rx }); ui.num(r(q.right() - 50.0, q.y, 50.0, 24.0), &percent(d.busy), 13.0, t.ink);
        for v in vols { let q = c.cut_top(58.0); let full = v.used as f64 / v.total.max(1) as f64; ui.text(r(q.x, q.y + 1.0, 30.0, 20.0), &v.name, 14.0, t.ink, B, AL); ui.word(r(q.x + 30.0, q.y + 1.0, q.w - 90.0, 20.0), if v.label.is_empty() { "Local disk" } else { &v.label }, 13.0, t.soft); ui.num(r(q.right() - 60.0, q.y + 1.0, 60.0, 20.0), &percent(full * 100.0), 13.0, t.ink); ui.meter(r(q.x, q.y + 25.0, q.w, 6.0), full, if full > 0.9 { t.bad } else { t.rx }); ui.text(r(q.x, q.y + 34.0, q.w, 17.0), &format!("{} free of {}", bytes((v.total - v.used) as f64), bytes(v.total as f64)), 12.0, t.soft, N, AL); }
    } y += rows[k] + 12.0; }
}
