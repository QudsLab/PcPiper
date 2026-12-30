// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Which app uses how much, as a map: the larger the field, the larger its share.
use crate::{apps::some, disk::{lay, ON}, kit::How, scene::*, shell::{together, Answer, Cx, Job}, text::*};
use whoisthere_model::*;

const WHAT: [&str; 7] = ["Memory", "Processor", "Graphics", "Graphics memory", "Disk", "Network", "Time open"];
const WHEN: [(&str, i64); 4] = [("Now", 0), ("Hour", 3600), ("24 hours", 86400), ("Week", 604_800)];
const SHOW: [fn(f64) -> String; 7] = [bytes, percent, percent, bytes, rate, rate, lasting];
#[derive(Clone, Default, PartialEq, Debug)]
struct Field { app: String, title: String, path: String, v: f64, /** Its processes: name and share. */ parts: Vec<(String, f64)>, kind: u8, /** What is together in this one. */ rest: Vec<Field> }
#[derive(Default)]
pub struct Usage { what: usize, when: usize, uses: Vec<AppUse>, times: Vec<AppTime>, l: Vec<Field>, at: f64, made: (usize, usize), /** In the order they came: each keeps its colour, and the largest have different ones. */ colours: Vec<String>, /** How often "smaller apps" was opened: 0 shows all of them. */ deep: usize }
/// The rest goes together, so nothing is too small to see.
fn few(mut l: Vec<Field>, whole: f64) -> Vec<Field> {
    l.retain(|f| f.v > 0.0); l.sort_by(|a, b| b.v.total_cmp(&a.v)); let keep = l.iter().take(34).take_while(|f| f.v > whole * 0.004).count().max(l.len().min(3)); let rest = l.split_off(keep);
    if rest.len() == 1 { l.extend(rest); } else if !rest.is_empty() { l.push(Field { title: format!("{} smaller apps", rest.len()), v: rest.iter().map(|f| f.v).sum(), kind: 1, rest, ..Default::default() }); } l
}
impl Usage {
    pub fn got(&mut self, what: &str, a: Answer) { match (what, a) { ("uses", Answer::Reply(Reply::Apps(l))) => self.uses = l, ("times", Answer::Reply(Reply::Times(l))) => self.times = l, _ => return } self.at = 0.0; }
    pub fn show(&mut self, what: usize) { (self.what, self.when, self.deep) = (what, 0, 0); }
    fn make(&mut self, s: &Snapshot) {
        let h = &s.host; let mut l: Vec<Field> = if self.what == 6 { self.times.iter().map(|t| Field { app: t.app.clone(), title: t.title.clone(), path: t.path.clone(), v: t.front, ..Default::default() }).collect() } else if self.when > 0 {
            self.uses.iter().map(|a| Field { app: a.app.clone(), title: a.title.clone(), path: a.path.clone(), v: match self.what { 0 => a.ram, 1 => a.cpu, 2 => a.gpu, 4 => a.read + a.write, 5 => a.rx + a.tx, _ => 0.0 }, ..Default::default() }).collect()
        } else {
            let of = |p: &Proc| match self.what { 0 => p.ram as f64, 1 => p.cpu, 2 => p.gpu, 3 => p.gpu_ram as f64, 4 => p.read + p.write, _ => p.rx + p.tx }; let at = [1, 0, 2, 3, 4, 5][self.what];
            together(s).into_iter().map(|a| { let mut parts: Vec<_> = s.procs.iter().filter(|p| p.app == a.app).map(|p| (p.name.clone(), of(p))).filter(|p| p.1 > 0.0).collect(); parts.sort_by(|a, b| b.1.total_cmp(&a.1)); Field { v: a.v[at], app: a.app, title: a.title, path: a.path, parts, ..Default::default() } }).collect()
        };
        let sum: f64 = l.iter().map(|f| f.v).sum(); // What is not used is a field too, so the map shows how much is left.
        let now = self.when == 0; let (used, all) = match self.what { 0 => (if now { h.ram_used as f64 } else { 0.0 }, h.ram_total as f64), 1 => (if now { h.cpu } else { 0.0 }, 100.0), 2 => (if now { h.gpu.unwrap_or(0.0) } else { 0.0 }, 100.0), 3 => (h.gpu_ram as f64, h.cards.iter().filter(|c| !c.npu).map(|c| c.ram_total).sum::<u64>() as f64), _ => (0.0, 0.0) }; l = few(l, all.max(sum));
        // Only the smaller ones, on a map of their own.
        for i in 0..self.deep { match l.iter_mut().find(|f| f.kind == 1) { Some(f) => { let rest = std::mem::take(&mut f.rest); let sum = rest.iter().map(|f| f.v).sum(); l = few(rest, sum); } None => { self.deep = i; break; } } }
        if all > 0.0 && self.deep == 0 { if used > sum { l.push(Field { title: if self.what.is_multiple_of(3) { crate::system::SHARED } else { "Everything else" }.into(), v: used - sum, kind: 2, ..Default::default() }); } let free = all - used.max(sum); if free > 0.0 { l.push(Field { title: if self.what.is_multiple_of(3) { "Free" } else { "Not used" }.into(), v: free, kind: 3, ..Default::default() }); } }
        l.sort_by(|a, b| (a.kind == 3).cmp(&(b.kind == 3)).then(b.v.total_cmp(&a.v))); for f in l.iter().filter(|f| f.kind == 0) { if !self.colours.contains(&f.app) { self.colours.push(f.app.clone()); } } self.l = l;
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, bar: &mut R) {
        let t = ui.t; if self.when == 0 && self.what == 6 { self.when = 2; }
        let when: Vec<&str> = WHEN.iter().map(|w| w.0).filter(|w| !(self.what == 6 && *w == "Now") && !(self.what == 3 && *w != "Now")).collect(); if self.what == 3 { self.when = 0; }
        let on = when.iter().position(|w| *w == WHEN[self.when].0).unwrap_or(0); if let Some(i) = ui.pick_r("usage when", bar, &when, on) { self.when = WHEN.iter().position(|w| w.0 == when[i]).unwrap_or(0); self.deep = 0; cx.stale("apps", "uses"); cx.stale("apps", "times"); }
        let mut at = at.inset(14.0, 0.0); let mut b = at.cut_top(44.0); if let Some(i) = ui.pick_l("usage what", &mut b, &WHAT, self.what) { (self.what, self.deep) = (i, 0); } if self.deep > 0 && ui.press_r(id("usage back", 0), &mut b, "All apps", "back", How::Main) { (self.deep, self.at) = (0, 0.0); }
        let to = cx.now as i64; let secs = if self.when == 0 { 86400 } else { WHEN[self.when].1 }; cx.every("apps", "times", 15.0, || Job::Ask(Request::Times { from: to - secs, to })); if self.when > 0 && self.what != 6 { cx.every("apps", "uses", 15.0, || Job::Ask(Request::Apps { from: to - secs, to })); }
        let Some(s) = cx.shot.clone() else { return }; let made = (self.what, self.when); if self.made != made || cx.now - self.at > 3.0 { self.make(&s); self.at = cx.now; self.made = made; } ui.again(1.0);
        at.cut_top(8.0); at.cut_low(14.0); let side = at.cut_right((at.w * 0.3).clamp(280.0, 420.0)); at.cut_right(14.0); let show = SHOW[self.what]; let sum: f64 = self.l.iter().map(|f| f.v).sum(); let share = |v: f64| percent(v / sum.max(1e-9) * 100.0);
        if self.l.is_empty() && (self.what == 6 && cx.waits("apps", "times") || self.when > 0 && self.what != 6 && cx.waits("apps", "uses")) { ui.loads(at, "Reading the history"); }
        else if self.l.is_empty() || sum <= 0.0 { ui.none(at, if self.what == 5 && !cx.counted() { "Bytes are not counted for each app yet." } else if self.what == 6 { "No time is written down yet. It counts from now on." } else { "No app uses it now." }); }
        let (mut open, mut deeper) = (None, false);
        for (f, c) in self.l.iter().zip(lay(&self.l.iter().map(|f| f.v).collect::<Vec<_>>(), at)) {
            let c = r(c.x.round() + 1.0, c.y.round() + 1.0, c.w - 2.0, c.h - 2.0); if c.w < 2.0 || c.h < 2.0 { continue; } let ink = t.kinds[1 + self.colours.iter().position(|a| *a == f.app).unwrap_or(0) % 6]; let split = f.parts.len() > 1 && c.w > 96.0 && c.h > 74.0; let plain = f.kind > 0; let round = 7f32.min(c.w / 3.0).min(c.h / 3.0);
            let hit = ui.spot(id("usage field", (&f.app, &f.title)), c, &f.title, round, match f.kind { 3 => 0, 0 if split => thin(ink, 0.2), 0 => ink, _ => t.raise }, match f.kind { 0 if split => thin(ink, 0.3), 0 => ink, 3 => 0, _ => t.raise }); if plain || split { ui.rect(c, 0, if plain { t.hair2 } else { thin(ink, 0.8) }, round); } if hit.click { if f.kind == 1 { deeper = true; } else if !f.app.is_empty() { open = Some(f.app.clone()); } } if hit.right && f.kind == 0 { let m = cx.app_items(&f.app, &f.title, &f.path); cx.menu(ui.mouse, m); }
            if split { let l: Vec<f64> = f.parts.iter().take(24).map(|p| p.1).collect(); let part = l.iter().sum::<f64>(); if part > 0.0 { let q = r(c.x + 5.0, c.y + 44.0, c.w - 10.0, c.h - 49.0); for (b, n) in lay(&l, q).into_iter().zip(&f.parts) { let b = r(b.x + 0.75, b.y + 0.75, b.w - 1.5, b.h - 1.5); if b.w < 1.5 || b.h < 1.5 { continue; } ui.rect(b, ink, 0, 4f32.min(b.w / 3.0).min(b.h / 3.0)); if b.w > 74.0 && b.h > 20.0 { ui.word(r(b.x + 6.0, b.y + 2.0, b.w - 10.0, 17.0), &n.0, 11.0, ON); if b.h > 38.0 { ui.text(r(b.x + 6.0, b.y + 17.0, b.w - 10.0, 16.0), &show(n.1), 11.0, ON, N, AL); } } } } }
            let (words, less) = if plain || split { (t.ink, t.soft) } else { (ON, ON) };
            if c.w > 54.0 && c.h > 24.0 { let pic = f.kind == 0 && c.w > 84.0 && c.h > 38.0; let x = c.x + 8.0; if pic { cx.icon(ui, &f.path, x, c.y + 22.0, 24.0); } let x = x + if pic { 32.0 } else { 0.0 }; ui.text(r(x, c.y + 4.0, c.right() - x - 5.0, 18.0), &f.title, 12.5, words, B, AL); if c.h > 42.0 { ui.text(r(x, c.y + 22.0, c.right() - x - 5.0, 17.0), &format!("{}  {}", show(f.v), share(f.v)), 11.5, less, N, AL); } }
            else if c.w > 24.0 && c.h > 24.0 && f.kind == 0 { let s = c.w.min(c.h).min(30.0) - 6.0; cx.icon(ui, &f.path, c.x + (c.w - s) / 2.0, c.mid(), s); }
            if hit.over { ui.rect(c, 0, t.ink, round); let mut tip = vec![(f.title.clone(), 0, false), (format!("{}  {}", show(f.v), share(f.v)), 0, true)]; if f.kind == 1 { tip.push(("Click to see them".into(), 0, false)); } if let Some(x) = self.times.iter().find(|x| x.app == f.app) { tip.push((format!("Open {}, in the background {}", lasting(x.front), lasting(x.back)), 0, false)); } ui.tip(&tip); }
        }
        // The same as a list, with the time next to it.
        ui.rect(side, t.inner(), t.hair2, 11.0); let mut p = side.inset(14.0, 10.0); let h = p.cut_top(24.0); ui.text(h, WHAT[self.what], 15.0, t.ink, B, AL); let used: f64 = self.l.iter().filter(|f| f.kind != 3).map(|f| f.v).sum(); let whole = self.l.iter().any(|f| f.kind == 3);
        if whole { let c = p.cut_top(40.0); let big = percent(used / sum * 100.0); ui.text(c, &big, 28.0, t.ink, N, AL); ui.num(r(c.x + 100.0, c.y + 11.0, c.w - 100.0, 20.0), &if self.what.is_multiple_of(3) { format!("{} of {}", show(used), show(sum)) } else { "of all of it".into() }, 12.5, t.soft); let c = p.cut_top(14.0); ui.meter(r(c.x, c.y + 3.0, c.w, 6.0), used / sum, t.rx); } else if self.what != 6 { ui.num(h, &show(used), 14.0, t.ink); } let h = p.cut_top(22.0); ui.word(h, &format!("Time open is of the last {}", match secs { 3600 => "hour", 86400 => "24 hours", _ => "week" }), 12.0, t.soft); p.cut_top(6.0);
        ui.scroll(id("usage list", 0), r(side.x + 6.0, p.y, side.w - 10.0, side.low() - p.y - 6.0), self.l.len() as f32 * 48.0, |ui, p| for (i, f) in self.l.iter().enumerate() {
            let c = r(p.x, p.y + i as f32 * 48.0, p.w - 8.0, 46.0); if !ui.seen(c) { continue; } if f.kind < 2 { let hit = ui.spot(id("usage row", (&f.app, f.kind)), c, &f.title, 8.0, 0, t.raise); if hit.click { if f.kind == 1 { deeper = true; } else { open = Some(f.app.clone()); } } if hit.right && f.kind == 0 { let m = cx.app_items(&f.app, &f.title, &f.path); cx.menu(ui.mouse, m); } } if f.kind == 0 { cx.icon(ui, &f.path, c.x + 9.0, c.mid(), 24.0); } else { ui.rect(r(c.x + 11.0, c.mid() - 10.0, 20.0, 20.0), if f.kind == 3 { 0 } else { t.raise }, t.hair2, 5.0); }
            let v = if self.what == 6 { lasting(f.v) } else { some(f.v, 0.0, show) }; let w = wide(&v, 13.0, N) + 8.0; ui.word(r(c.x + 43.0, c.y + 5.0, c.w - w - 52.0, 20.0), &f.title, 14.0, t.ink); ui.num(r(c.right() - w - 6.0, c.y + 5.0, w, 20.0), &v, 13.0, t.ink); ui.num(r(c.right() - 56.0, c.y + 25.0, 50.0, 17.0), &share(f.v), 12.0, t.soft);
            if let Some(x) = self.times.iter().find(|x| x.app == f.app && f.kind == 0) { ui.word(r(c.x + 43.0, c.y + 25.0, c.w - 100.0, 17.0), &format!("Open {}, background {}", lasting(x.front), lasting(x.back)), 12.0, t.soft); }
        });
        if deeper { (self.deep, self.at) = (self.deep + 1, 0.0); ui.again(0.01); } if open.is_some() { cx.open = open; }
    }
}
#[test]
fn small_ones_go_together() {
    let f = |v: f64| Field { app: v.to_string(), title: "x".into(), v, ..Default::default() }; let l = few(vec![f(1.0), f(500.0), f(400.0), f(0.0), f(300.0), f(2.0)], 1203.0);
    assert_eq!(l.iter().map(|f| f.v).collect::<Vec<_>>(), [500.0, 400.0, 300.0, 3.0]); assert_eq!((l[3].kind, l[3].title.as_str()), (1, "2 smaller apps")); assert_eq!(l[3].rest.iter().map(|f| f.v).collect::<Vec<_>>(), [2.0, 1.0]); let again = few(l[3].rest.clone(), 3.0); assert!(again.len() == 2 && again.iter().all(|f| f.kind == 0));
}
