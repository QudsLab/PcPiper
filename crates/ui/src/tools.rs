// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The light and colours of each screen.
use crate::{kit::*, scene::*, shell::{Answer, Cx, Job}};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Screen { id: String, name: String, x: f32, y: f32, w: f32, h: f32, hz: u32, main: bool, inside: bool, /** What this one can be told, from 0 to 1. */ set: Vec<(String, f64)>, choose: Vec<Choose>, warm: f64, dim: f64, /** It was asked just now and thinks. */ asked: bool }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Choose { key: String, value: u32, options: Vec<(u32, String)> }
/// What a screen may be able to do, and how it is called here.
const SETS: [(&str, &str, &str); 8] = [("brightness", "Brightness", "sun"), ("contrast", "Contrast", "look"), ("sharp", "Sharpness", "find"), ("colour", "Colour strength", "heat"), ("volume", "Loudspeaker", "sound"), ("red", "Red", "screen"), ("green", "Green", "screen"), ("blue", "Blue", "screen")];
#[derive(Default)]
pub struct Tools {
    evening: Value, stays: bool, screens: Option<Vec<Screen>>, bad: String, more: bool,
    /** What was moved and not sent yet, by screen and name. */ moved: Vec<(String, String, f64)>, sending: bool,
}
impl Tools {
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        if let ("evening" | "tray", Answer::Json(v)) = (what, &a) { if what == "tray" { self.stays = v["stays"] == true; } else { self.evening = v.clone(); } return; } if let ("evening" | "tray", Answer::Bad(e)) = (what, &a) { cx.say(e.clone()); return; }
        let end = what.split_once(' ').map_or("", |w| w.1);
        let v = match a { Answer::Json(v) => v, Answer::Bad(e) => { if end.is_empty() { self.bad = e; } else { cx.say(e); } self.sending = false; return cx.stale("tools", "screens") } _ => return }; self.bad.clear();
        if end.is_empty() { if !self.sending && self.moved.is_empty() { self.screens = serde_json::from_value(v).ok(); } } else { self.sending = false; if end == "normal" { cx.stale("tools", "screens"); } }
    }
    fn does(cx: &mut Cx, tool: &str, what: &str, v: Value) { cx.job("tools", format!("{tool} {what}"), Job::Tool(json!({ tool: v }))); }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) { ui.panel(at); let mut p = at.inset(17.0, 14.0); let bar = p.cut_top(38.0); p.cut_top(12.0); self.screens(ui, cx, bar, p) }

    /// Warmer light when the sun goes down, for all screens together.
    fn evening(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        cx.every("tools", "evening", 20.0, || Job::Tool(json!({ "evening": null }))); cx.every("tools", "tray", 30.0, || Job::Tool(json!({ "tray": null }))); let t = ui.t; let v = self.evening.clone(); let (on, sun) = (v["on"] == true, v["sun"] != false); let mut set = None; ui.panel(at); let mut p = at.inset(16.0, 12.0);
        let mut c = p.cut_left((p.w * 0.36).clamp(250.0, 420.0)); p.cut_left(20.0); ui.sign("moon", c.x, c.y + 3.0, 17.0, if on { t.rx } else { t.soft }); ui.text(r(c.x + 27.0, c.y, c.w - 80.0, 22.0), "Evening light", 14.5, t.ink, B, AL); if ui.toggle(id("evening on", 0), c.right(), c.y + 11.0, on, true, "Evening light") { set = Some(json!({ "on": !on })); }
        let clock = |k: &str| v[k].as_f64().map(|m| { let m = m.round() as i64 % 1440; format!("{:02}:{:02}", m / 60, m % 60) }); let says = match (clock("from"), clock("to")) { (Some(a), Some(b)) => format!("Warmer from {a}, normal at {b}{}", if on && v["now"].as_f64().unwrap_or(0.0) > 0.01 { ". On now" } else { "" }), _ => "The sun does not go down where you are".into() }; ui.word(r(c.x + 27.0, c.y + 23.0, c.w - 27.0, 18.0), &says, 12.5, t.soft);
        c.cut_top(50.0); let mut b = r(c.x, c.y, c.w, 36.0); if let Some(i) = ui.pick_l("evening by", &mut b, &["By the sun", "Own hours"], !sun as usize) { set = Some(json!({ "sun": i == 0 })); }
        let warm = v["warm"].as_f64().unwrap_or(0.55); let mut low = r(p.x, p.low() - 32.0, p.w, 32.0);
        if !sun { for (k, name) in [("to", "Until"), ("from", "From")] { let m = v[k].as_f64().unwrap_or(0.0); let by = ui.steps(&format!("evening {k}"), low.right(), low.mid(), &clock(k).unwrap_or_default()); low.cut_right(118.0); let c = low.cut_right(44.0); ui.word(c, name, 12.5, t.soft); low.cut_right(8.0); if by != 0 { set = Some(json!({ k: ((m / 15.0).round() * 15.0 + by as f64 * 15.0).rem_euclid(1440.0) })); } } }
        ui.word(r(low.x, low.y, 90.0, low.h), "How warm", 12.5, t.soft); ui.num(r(low.right() - 44.0, low.y, 44.0, low.h), &format!("{:.0}%", warm * 100.0), 12.5, t.ink); if let Some(to) = ui.slide(id("evening warm", 0), r(low.x + 68.0, low.y + 5.0, (low.w - 120.0).max(40.0), 22.0), warm, true, "How warm the evening is") { let to = ((to * 100.0).round() / 100.0).max(0.05); if to != warm { self.evening["warm"] = json!(to); set = Some(json!({ "warm": to })); } }
        // A day from midnight to midnight, with the hours that are warm lit.
        let day: Vec<[f64; 2]> = v["day"].as_array().into_iter().flatten().map(|x| [x.as_f64().unwrap_or(0.0) * warm, 0.0]).collect(); let g = r(p.x, p.y, p.w, p.h - 40.0); if day.len() == 48 && g.h > 14.0 { let mut l = day; l.push([0.0, 0.0]); ui.wave(id("evening day", 0), g, &l, crate::chart::Kind::Dots); let x = g.x + g.w * (v["minute"].as_f64().unwrap_or(0.0) / 1440.0) as f32; ui.rect(r(x, g.y, 1.0, g.h), t.ink, 0, 0.0); }
        if let Some(s) = set { for (k, x) in s.as_object().unwrap() { self.evening[k] = x.clone(); } cx.job("tools", "evening", Job::Tool(json!({ "evening": s }))); }
    }

    fn screens(&mut self, ui: &mut Ui, cx: &mut Cx, mut bar: R, mut p: R) {
        let t = ui.t; let quiet = !self.sending && self.moved.is_empty(); if quiet { let wait = self.screens.as_ref().is_some_and(|l| l.iter().any(|s| s.asked)); if wait { ui.again(0.1); } cx.every("tools", "screens", if wait { 0.4 } else { 15.0 }, || Job::Tool(json!({ "screens": null }))); }
        let Some(mut all) = self.screens.clone() else { if self.bad.is_empty() { ui.loads(p, "Looking for your screens"); } else { ui.none(p, &self.bad); } return }; if all.is_empty() { return ui.none(p, "No screen was found."); }
        ui.word(bar, "Only what a screen really takes is shown. Drag, and it follows.", 13.0, t.soft); let extra = |s: &Screen| s.set.iter().filter(|v| !matches!(v.0.as_str(), "brightness" | "contrast")).count() + s.choose.len(); if all.iter().any(|s| extra(s) > 0) && ui.press_r(id("screen more", 0), &mut bar, if self.more { "Less" } else { "More settings" }, if self.more { "up" } else { "down" }, How::Plain) { self.more = !self.more; } let more = self.more;
        // How they stand beside each other.
        let (a, b, c, d) = all.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |o, s| (o.0.min(s.x), o.1.min(s.y), o.2.max(s.x + s.w), o.3.max(s.y + s.h))); let tall = (p.h * 0.26).clamp(80.0, 190.0); let k = (tall / (d - b)).min(p.w * 0.8 / (c - a)); let room = p.cut_top(tall + 16.0); let (x0, y0) = (room.x + (room.w - (c - a) * k) / 2.0, room.y + (tall - (d - b) * k) / 2.0);
        for (i, s) in all.iter().enumerate() { let q = r(x0 + (s.x - a) * k, y0 + (s.y - b) * k, s.w * k, s.h * k).inset(3.0, 3.0); let v = s.set.iter().find(|v| v.0 == "brightness").map_or(1.0, |v| v.1) * (1.0 - s.dim * 0.5); ui.rect(q, t.raise, t.hair2, 6.0); ui.rect(q.inset(5.0, 5.0), thin(t.rx, 0.06 + 0.5 * v as f32), 0, 3.0); ui.text(q, &(i + 1).to_string(), (q.h * 0.34).min(34.0), t.ink, N, AC); }
        let n = all.len().min(if p.w > 1000.0 { 4 } else { 3 }); let rows = |s: &Screen| 2 + s.set.iter().filter(|v| more || matches!(v.0.as_str(), "brightness" | "contrast")).count() + if more { s.choose.len() } else { 0 }; let mute = |s: &Screen| !s.asked && !s.set.iter().any(|v| v.0 == "brightness"); let highs: Vec<f32> = all.iter().map(|s| 80.0 + rows(s) as f32 * 52.0 + if mute(s) { 62.0 } else if s.asked { 74.0 } else { 0.0 }).collect(); let high = highs.iter().copied().fold(0.0, f32::max); let lines = all.len().div_ceil(n) as f32; let mut out = vec![]; let mut normal = None;
        { let c = p.cut_top(118.0); p.cut_top(12.0); self.evening(ui, cx, c); if self.evening["on"] == true && !self.stays { let mut c = p.cut_top(44.0); p.cut_top(8.0); ui.rect(c, t.inner(), t.hair2, 9.0); c = c.inset(14.0, 0.0); if ui.press_r(id("evening stay", 0), &mut c, "Stay beside the clock", "", How::Main) { self.stays = true; cx.job("tools", "tray", Job::Tool(json!({ "tray": { "stays": true } }))); } ui.word(c, "The light goes back to normal when you close PcPiper, unless it stays beside the clock.", 13.0, t.body); } }
        ui.scroll(id("screens", 0), p, lines * (high + 12.0), |ui, p| for (i, s) in all.iter_mut().enumerate() {
            let quiet = mute(s); let c = r(p.x, p.y + (i / n) as f32 * (high + 12.0), p.w - 2.0, high).col(i % n, n, 12.0); ui.panel(c); let mut q = c.inset(16.0, 14.0); let mut h = q.cut_top(44.0); if ui.press_r(id("screen normal", i), &mut h, "Normal", "", if s.warm + s.dim > 0.0 { How::Plain } else { How::Off }) { normal = Some(s.id.clone()); (s.warm, s.dim) = (0.0, 0.0); }
            ui.text(r(h.x, h.y, 26.0, 40.0), &(i + 1).to_string(), 22.0, t.ink, N, AL); ui.word(r(h.x + 28.0, h.y, h.w - 28.0, 20.0), &s.name, 14.0, t.ink); ui.word(r(h.x + 28.0, h.y + 20.0, h.w - 28.0, 18.0), &format!("{} × {}, {} Hz{}", s.w, s.h, s.hz, if s.main { ", main" } else { "" }), 12.5, t.soft);
            if quiet { let c = q.cut_top(76.0); ui.para(r(c.x, c.y, c.w, 0.0), "This screen takes no orders for its brightness. Often “DDC/CI” is switched off in its own menu. Until then, use the two below: they work on every screen.", 12.5, t.soft); }
            if s.asked { let c = q.cut_top(74.0); ui.loads(c, ""); }
            let id_ = s.id.clone(); let mut one = |ui: &mut Ui, key: &str, name: &str, sign: &str, v: &mut f64| {
                let c = q.cut_top(52.0); ui.sign(sign, c.x, c.y + 7.0, 15.0, t.soft); ui.word(r(c.x + 23.0, c.y + 4.0, c.w - 70.0, 20.0), name, 13.0, t.ink);
                if let Some(to) = ui.slide(id(key, &id_), r(c.x - 8.0, c.y + 25.0, c.w + 16.0, 22.0), *v, true, name) { let to = (to * 100.0).round() / 100.0; if to != *v { *v = to; out.push((id_.clone(), key.to_string(), to)); } } ui.num(r(c.right() - 60.0, c.y + 4.0, 60.0, 20.0), &format!("{:.0}%", *v * 100.0), 13.0, t.ink);
            };
            for (key, name, sign) in SETS { let first = matches!(key, "brightness" | "contrast"); if key == "sharp" { one(ui, "warm", "Warmth, for the evening", "heat", &mut s.warm); one(ui, "dim", "Darker than the screen can", "moon", &mut s.dim); } if !first && !more { continue; } if let Some(v) = s.set.iter_mut().find(|v| v.0 == key) { one(ui, key, name, sign, &mut v.1); } }
            if more { for ch in &s.choose {
                let c = q.cut_top(52.0); let (name, sign) = match ch.key.as_str() { "preset" => ("Colour temperature", "heat"), "mode" => ("Picture mode", "look"), _ => ("Input", "link") }; ui.sign(sign, c.x, c.mid() - 8.0, 15.0, t.soft); let now = ch.options.iter().find(|o| o.0 == ch.value).map_or("Another one", |o| o.1.as_str()); let mut b = c; let hit = ui.press_r(id(&ch.key, &s.id), &mut b, now, "down", How::Plain); ui.word(r(c.x + 23.0, c.y, b.w - 23.0, c.h), name, 13.0, t.ink);
                // The other input shows another computer or nothing, so it is asked once more.
                if hit { let l = ch.options.iter().map(|(v, n)| { let i = crate::menu::item(if *v == ch.value { "check" } else { sign }, n.clone(), crate::menu::Act::Work("tools", "screens normal".into(), Job::Tool(json!({ "screens": { "id": s.id, "choose": ch.key, "value": v } })))); if ch.key == "input" && *v != ch.value { i.sure() } else { i } }).collect(); cx.menu(ui.mouse, l); }
            } }
        });
        self.screens = Some(all);
        for (s, k, v) in out { self.moved.retain(|m| !(m.0 == s && m.1 == k)); self.moved.push((s, k, v)); }
        if let Some(s) = normal { self.moved.retain(|m| m.0 != s); self.sending = true; Tools::does(cx, "screens", "normal", json!({ "id": s, "normal": true })); }
        // One word after the other: a screen is slow, and only the newest place of the pointer counts.
        if !self.sending && !self.moved.is_empty() { let (s, k, v) = self.moved.remove(0); self.sending = true; Tools::does(cx, "screens", "set", json!({ "id": s, k: v })); }
    }
}
