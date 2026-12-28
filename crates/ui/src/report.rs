// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The sheet that tells the developer what went wrong. Calm and green: whoever presses the button helps, and nothing about them goes along.
use crate::{kit::How, scene::*, shell::{Answer, Cx, Job}};
use serde_json::{json, Value};

/// What it is about: the word that is sent, and the one that is shown.
const TOPICS: [(&str, &str); 8] = [("closed", "It closed or froze"), ("looks", "Something looks wrong"), ("numbers", "Numbers are wrong"), ("slow", "It is slow"), ("network", "VPN, Tor or firewall"), ("install", "Install or update"), ("wish", "An idea"), ("other", "Something else")];
#[derive(Default, PartialEq)]
enum Stage { #[default] Ask, Going, Done(bool) }
#[derive(Default)]
pub struct Report { topic: Option<usize>, stage: Stage, /** Own mistakes that nobody has sent yet. */ pub new: u64, /** Exactly what goes along, when it was asked for. */ text: Option<Vec<String>>, shows: bool, /** Sending by itself. */ pub auto: bool }
impl Report {
    pub fn open(&mut self) { if self.stage != Stage::Going { *self = Report { new: self.new, auto: self.auto, ..Default::default() }; } }
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        match (what, a) {
            ("send", Answer::Json(v)) => { self.stage = Stage::Done(v["sent"] == true); self.new = 0; }
            ("send", Answer::Bad(e)) => { self.stage = Stage::Ask; cx.say(e); }
            ("show", Answer::Json(v)) => self.text = Some(v["text"].as_str().unwrap_or("").lines().map(String::from).collect()),
            ("state", Answer::Json(v)) => self.new = v["new"].as_u64().unwrap_or(0), _ => {}
        }
    }
    pub fn every(&mut self, cx: &mut Cx) { cx.every("report", "state", 60.0, || Job::Tool(json!({ "report": null }))); }
    pub fn set_auto(&mut self, cx: &mut Cx, on: bool) { self.auto = on; cx.save("reports", &json!(on)); }
    fn said(&self, ui: &Ui) -> Value { json!({ "topic": self.topic.map_or("", |i| TOPICS[i].0), "note": ui.typed(id("report words", 0)) }) }
    /// How high all of it is. True: it is done and can go away.
    pub fn sheet(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) -> (f32, bool) {
        let t = ui.t; let good = t.good; let mut p = at.inset(20.0, 16.0); p.h = 1e6; let top = at.y; let mut end = false;
        if let Stage::Done(sent) = self.stage {
            p.cut_top(10.0); let c = p.cut_top(52.0); let m = r(c.x + c.w / 2.0 - 24.0, c.y, 48.0, 48.0); ui.rect(m, thin(good, 0.16), good, 24.0); ui.sign("check", m.x + 12.0, m.y + 12.0, 24.0, good); p.cut_top(10.0);
            ui.text(p.cut_top(26.0), if sent { "Thank you. It is with the developers." } else { "Thank you. It is kept, and goes by itself." }, 15.5, t.ink, B, AC);
            ui.text(p.cut_top(22.0), if sent { "What you sent helps to fix it for everybody." } else { "The server could not be reached just now." }, 13.0, t.soft, W, AC); p.cut_top(12.0);
            let c = p.cut_top(34.0); let w = Ui::press_width("Close", ""); end = ui.press(id("report end", 0), r(c.x + (c.w - w) / 2.0, c.y, w, 32.0), "Close", "", How::Plain); return (p.y - top + 14.0, end);
        }
        let c = p.cut_top(26.0); ui.sign("report", c.x, c.y + 2.0, 20.0, good); ui.text(r(c.x + 30.0, c.y, c.w - 30.0, 24.0), "Tell the developers", 16.0, t.ink, B, AL);
        let say = match self.new { 0 => "What is it about?".into(), 1 => "PcPiper noticed a mistake of its own. What were you doing?".into(), n => format!("PcPiper noticed {n} mistakes of its own. What were you doing?") }; ui.word(p.cut_top(26.0), &say, 13.0, t.soft); p.cut_top(4.0);
        let (mut x, mut y) = (p.x, p.y);
        for (i, (_, name)) in TOPICS.iter().enumerate() {
            let w = (wide(name, 13.0, W) + 24.0).ceil(); if x + w > p.right() + 1.0 { x = p.x; y += 36.0; } let on = self.topic == Some(i); let c = r(x, y, w, 30.0);
            if ui.spot_on(id("report topic", i), c, name, 15.0, if on { thin(good, 0.2) } else { 0 }, if on { thin(good, 0.2) } else { t.raise }, on).click { self.topic = Some(i); self.text = None; } ui.rect(c, 0, if on { good } else { t.hair2 }, 15.0); ui.text(c, name, 13.0, if on { t.ink } else { t.body }, W, AC); x += w + 6.0;
        }
        p.cut_top(y - p.y + 42.0); let key = id("report words", 0); let c = p.cut_top(48.0); ui.field(key, r(c.x, c.y, c.w, 38.0), "What happened? You can leave this empty", false);
        // What the button does, said before it is pressed.
        let words = "This will be sent to the developers so they can fix it."; let more = "No personal data goes along: names, folders and addresses are taken out before."; let inner = p.w - 58.0; let c = r(p.x, p.y, p.w, 0.0); let high = ui.tall(id("report green", 0), 62.0); ui.rect(r(c.x, c.y, c.w, high), thin(good, if t.dark { 0.13 } else { 0.1 }), thin(good, 0.45), 10.0); ui.sign("check", c.x + 14.0, c.y + 12.0, 18.0, good);
        let a = ui.para(r(c.x + 44.0, c.y + 11.0, inner, 0.0), words, 13.5, t.ink); let b = ui.para(r(c.x + 44.0, c.y + 13.0 + a, inner, 0.0), more, 12.5, t.body); ui.set_tall(id("report green", 0), a + b + 24.0); p.cut_top(high + 8.0);
        let c = p.cut_top(32.0); let say = if self.shows { "Hide what is sent" } else { "See what is sent" }; let w = wide(say, 13.0, W) + 22.0; let hit = ui.spot(id("report show", 0), r(c.x - 6.0, c.y, w, 28.0), say, 7.0, 0, t.raise); ui.word(r(c.x + 4.0, c.y, w, 28.0), say, 13.0, t.soft); if hit.click { self.shows = !self.shows; self.text = None; }
        if self.shows {
            if self.text.is_none() { let v = self.said(ui); cx.every("report", "show", 0.5, move || Job::Tool(json!({ "report": { "show": v } }))); }
            let c = p.cut_top(190.0); let c = r(c.x, c.y, c.w, 182.0); ui.rect(c, t.bar, t.hair, 8.0); let c = c.inset(10.0, 6.0);
            match &self.text { None => { ui.loads(c, ""); } Some(l) => {
                let each = ((c.w - 14.0) / wide("0", 11.0, N)).floor().max(8.0) as usize; let l: Vec<String> = l.iter().flat_map(|s| { let c: Vec<char> = s.chars().collect(); if c.is_empty() { vec![String::new()] } else { c.chunks(each).map(|c| c.iter().collect()).collect() } }).collect();
                let q = ui.open_list(id("report text", 0), c, l.len() as f32 * 15.0); for (i, s) in l.iter().enumerate() { let b = r(q.x, q.y + i as f32 * 15.0, q.w - 10.0, 15.0); if ui.seen(b) { ui.text(b, s, 11.0, t.body, N, AL); } } ui.shut_list();
            } }
        }
        let c = p.cut_top(40.0); ui.line(c.x, c.y + 2.0, c.w); ui.word(r(c.x, c.y + 8.0, c.w - 50.0, 28.0), "Send mistakes by itself from now on", 13.0, t.ink); if ui.toggle(id("report auto", 0), c.right(), c.y + 22.0, self.auto, true, "Send mistakes by itself") { let on = !self.auto; self.set_auto(cx, on); }
        p.cut_top(8.0); let mut c = p.cut_top(34.0); let going = self.stage == Stage::Going;
        if ui.press_r(id("report yes", 0), &mut c, if going { "Sending…" } else { "Yes, send it" }, if going { "" } else { "check" }, if going { How::Off } else { How::Good }) { let v = self.said(ui); ui.put(key, ""); self.stage = Stage::Going; self.shows = false; cx.job("report", "send", Job::Tool(json!({ "report": { "send": v } }))); }
        if !going && ui.press_r(id("report no", 0), &mut c, "Not now", "", How::Plain) { end = true; }
        (p.y - top + 14.0, end)
    }
}
