// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Every app that runs, as a table: what it uses now, and its last minute.
use crate::{kit::*, scene::*, shell::{together, Answer, Cx, Job}, text::*};
use std::collections::HashMap;
use whoisthere_model::{Reply, Request};

const COLS: [(&str, f32); 10] = [("App", 0.0), ("Traffic, last minute", 130.0), ("Receiving", 92.0), ("Sending", 92.0), ("CPU", 64.0), ("Memory", 84.0), ("GPU", 64.0), ("VRAM", 84.0), ("Disk", 92.0), ("Open", 56.0)];
#[derive(Default)]
pub struct Apps { order: Option<usize>, turned: bool, map: bool, usage: crate::usage::Usage, waves: HashMap<String, Vec<[f64; 2]>> }
pub fn waves_of(m: HashMap<String, Vec<[f32; 2]>>) -> HashMap<String, Vec<[f64; 2]>> { m.into_iter().map(|(k, v)| (k, v.into_iter().map(|p| p.map(f64::from)).collect())).collect() }
/// Too little to matter is written as zero.
pub fn some(v: f64, least: f64, f: fn(f64) -> String) -> String { f(if v < least { 0.0 } else { v }) }
impl Apps {
    pub fn got(&mut self, what: &str, a: Answer) { match a { Answer::Reply(Reply::Waves(m)) => self.waves = waves_of(m), a => self.usage.got(what, a) } }
    /// The usage map as it is now. `what` as the page System counts it.
    pub fn fields(&mut self, what: usize) { self.map = true; self.usage.show([1, 0, 2, 3, 4, 5].get(what).copied().unwrap_or(0)); }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; ui.panel(at); let counted = cx.counted(); if counted { cx.every("apps", "waves", 2.0, || Job::Ask(Request::Waves { secs: 60, lines: false, app: None })); }
        let mut bar = r(at.x + 18.0, at.y + 10.0, at.w - 36.0, 44.0); if let Some(i) = ui.pick_l("apps view", &mut bar, &["List", "Usage map"], self.map as usize) { self.map = i == 1; } if self.map { return self.usage.draw(ui, cx, r(at.x, at.y + 54.0, at.w, at.h - 54.0), &mut bar); } let find = bar.cut_left(300.0); let q = ui.field(id("apps find", 0), r(find.x, find.y + 5.0, find.w, 34.0), "Find an app or process", false).trim().to_lowercase();
        let Some(s) = &cx.shot else { return };
        let mut open = HashMap::<&str, usize>::new(); for c in s.conns.iter().filter(|c| !c.remote.is_empty()) { *open.entry(&c.app).or_default() += 1; }
        let named: std::collections::HashSet<&str> = if q.is_empty() { Default::default() } else { s.procs.iter().filter(|p| p.name.to_lowercase().contains(&q) || p.pid.to_string() == q).map(|p| p.app.as_str()).collect() };
        let mut all: Vec<_> = together(s).into_iter().filter(|a| q.is_empty() || a.title.to_lowercase().contains(&q) || named.contains(a.app.as_str())).map(|a| { let n = open.get(a.app.as_str()).copied().unwrap_or(0); (a, n) }).collect();
        let order = self.order.unwrap_or(4); let value = |a: &(crate::shell::Sum, usize)| match order { 1 => a.0.v[5], 2 => a.0.rx, 3 => a.0.tx, 4 => a.0.v[0], 5 => a.0.v[1], 6 => a.0.v[2], 7 => a.0.v[3], 8 => a.0.v[4], _ => a.1 as f64 };
        all.sort_by(|a, b| { let o = if order == 0 { a.0.title.to_lowercase().cmp(&b.0.title.to_lowercase()) } else { value(b).total_cmp(&value(a)).then(b.0.v[1].total_cmp(&a.0.v[1])) }; if self.turned { o.reverse() } else { o } });
        ui.num(bar.cut_right(110.0), &{ let n = all.len(); format!("{n} app{}", if n == 1 { "" } else { "s" }) }, 13.0, t.soft); bar.cut_right(10.0); if !counted && ui.press_r(id("apps count", 0), &mut bar, "Show traffic of each app", "", How::Plain) { cx.count(); }
        // The name takes what the numbers leave.
        let inner = r(at.x + 26.0, at.y + 60.0, at.w - 52.0, at.h - 66.0); // In a narrow window the name matters most, so what is asked for least goes first.
        let mut there = [true; 10]; let room = |there: &[bool; 10]| inner.w - COLS.iter().zip(there).filter(|c| *c.1).map(|c| c.0.1 + 18.0).sum::<f32>() + 18.0; for i in [7, 1, 9, 6] { if room(&there) >= 190.0 { break; } there[i] = false; }
        let first = room(&there); let extra = ((first - 360.0).max(0.0) * 0.6).floor(); let widths = COLS.map(|c| if c.1 == 0.0 { first - extra } else if c.0 == "Traffic, last minute" { c.1 + extra } else { c.1 });
        let mut x = inner.x; let mut xs = [0.0; 10]; for (i, w) in widths.iter().enumerate() { if there[i] { xs[i] = x; x += w + 18.0; } }
        for (i, (n, _)) in COLS.iter().enumerate().filter(|c| there[c.0]) {
            let n = if i == 1 && !counted { "CPU, last minute" } else { *n };
            let c = r(xs[i], inner.y, widths[i], 34.0); let hit = ui.spot(id("apps head", i), c, n, 6.0, 0, 0); let on = order == i; let ink = if on || hit.over { t.ink } else { t.soft };
            let up = on && (self.turned != (i == 0)); let label = if on { format!("{n} {}", if up { "↑" } else { "↓" }) } else { n.to_string() }; ui.text(c, &label, 13.0, ink, if on { B } else { W }, if i < 2 { AL } else { AR });
            if i == 1 && hit.over { ui.tip(&if counted { vec![("What the app received and sent in the last 60 seconds.".into(), 0, false), ("Left is a minute ago, right is now.".into(), 0, false), ("Received".into(), t.rx, false), ("Sent".into(), t.tx, false)] } else { vec![("The processor over the last 60 seconds.".into(), 0, false), ("Traffic of each app needs administrator access.".into(), 0, false)] }); }
            if hit.click { if on { self.turned = !self.turned; } else { self.order = Some(i); self.turned = false; } }
        }
        ui.rect(r(at.x + 1.0, inner.y + 36.0, at.w - 2.0, 1.0), t.hair2, 0, 0.0); let list = r(at.x + 1.0, inner.y + 37.0, at.w - 2.0, at.low() - inner.y - 38.0);
        if all.is_empty() { ui.none(r(inner.x, list.y + 10.0, 400.0, 40.0), "No app has this name."); return; }
        let mut go = None; let small = ui.small;
        ui.scroll(id("apps list", 0), list, all.len() as f32 * 56.0, |ui, p| for (i, (a, n)) in all.iter().enumerate() {
            let c = r(p.x, p.y + i as f32 * 56.0, p.w, 56.0); if !ui.seen(c) { continue; }
            let hit = ui.spot(id("app", &a.app), c, &a.title, 0.0, 0, t.raise); if hit.click { go = Some(a.app.clone()); } if hit.right { let m = cx.app_items(&a.app, &a.title, &a.path); cx.menu(ui.mouse, m); } ui.line(c.x, c.low() - 1.0, c.w);
            cx.icon(ui, &a.path, xs[0], c.mid(), 28.0); ui.text(r(xs[0] + 42.0, c.y + 9.0, widths[0] - 46.0, 20.0), &a.title, 14.0, t.ink, W, AL); ui.word(r(xs[0] + 42.0, c.y + 29.0, widths[0] - 46.0, 18.0), &if a.n == 1 { "1 process".into() } else { format!("{} processes", a.n) }, 12.0, t.soft);
            let w = r(xs[1], c.y + 11.0, widths[1], 34.0); if !there[1] {} else if counted { match self.waves.get(&a.app).filter(|v| v.iter().any(|p| p[0] + p[1] > 0.0)) { Some(v) => ui.wave(id("apps wave", &a.app), w, v, small), None => ui.word(w, "Quiet", 12.5, t.faint) } } else if let Some(l) = cx.past.apps.get(&a.app) { let top = l.iter().map(|v| v[0]).fold(3.0, f64::max) * 1.15; let was = ui.dye(crate::look::CPU); let ink = ui.t.rx; ui.spark(id("apps cpu", &a.app), w, l.iter().map(|v| v[0]), Some(top), ink); ui.t = was; }
            for (k, s) in [some(a.rx, 1.0, rate), some(a.tx, 1.0, rate), some(a.v[0], 0.05, percent), bytes(a.v[1]), some(a.v[2], 0.1, percent), bytes(a.v[3]), some(a.v[4], 1.0, rate), n.to_string()].into_iter().enumerate().filter(|c| there[c.0 + 2]) { let none = s == "0" || s.starts_with("0 ") || s == "0%"; ui.num(r(xs[k + 2] - 14.0, c.y, widths[k + 2] + 14.0, c.h), &s, 13.0, if none { t.faint } else if k + 2 == order { t.ink } else { t.soft }); }
        });
        if let Some(a) = go { cx.open = Some(a); }
    }
}
