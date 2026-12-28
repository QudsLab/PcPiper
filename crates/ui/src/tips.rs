//! Two small cards in the corner. One asks what this guest wants to be called, and says what goes to the server for it.
//! The other says that something could be set better on this computer. Nothing changes until its button is pressed.
use crate::{kit::How, scene::*, shell::{Answer, Cx, Job}};
use serde_json::{json, Value};
use whoisthere_model::Request;

#[derive(Default)]
pub struct Tips { tip: Value, /** The name that was chosen. Empty: nobody agreed. */ pub name: String, computer: String, /** What goes along with it: numbers, computer, settings. */ parts: [bool; 3], /** Once a day that it runs. */ pub hello: bool, /** The card with the name is there. */ asks: bool, /** The person opened it. */ again: bool, filled: bool, goes: bool, /** All that is sent, when somebody wants to see it. */ text: Option<Vec<String>>, shows: bool }
const WIDE: f32 = 372.0;
const NAME: &str = "guest name";
/// Each kind of thing that may go along, in a few words, and what exactly it is.
const PARTS: [(&str, &str, &str); 3] = [("id", "This PC's number", "Made from its hardware IDs, so the server knows this PC again"), ("computer", "PC model", "Processor, graphics, memory, size of the drives"), ("use", "Settings and load", "Performance mode, what is kept, how busy the PC is")];
/// A row of small ticks, on to the next line when it is full. The one that was pressed.
fn ticks(ui: &mut Ui, p: &mut R, key: &str, l: &[(&str, bool, bool, &str)]) -> Option<usize> {
    let (mut x, mut y, mut out) = (p.x, p.y, None);
    for (i, (name, on, can, about)) in l.iter().enumerate() { let w = wide(name, 12.5, W).ceil() + 24.0; if x + w > p.right() + 1.0 && x > p.x { x = p.x; y += 26.0; } let (w, hit) = ui.tick(id(key, i), x, y, *on, *can, name); if hit.over { ui.tip(&[((*about).into(), 0, false)]); } if hit.click { out = Some(i); } x += w + 18.0; }
    p.cut_top(y - p.y + 26.0); out
}
impl Tips {
    pub fn got(&mut self, cx: &mut Cx, ui: &mut Ui, what: &str, a: Answer) {
        match (what, a) {
            ("advice", Answer::Json(v)) => self.tip = v,
            ("answer", Answer::Json(v)) => { self.goes = false; self.tip = Value::Null; match v["key"].as_str() { Some(k @ ("saving" | "sampleSecs")) => { cx.ask("shell", k, Request::Setting { key: k.into() }); cx.say("Done. You can change it back in the settings."); } Some(k) if !k.is_empty() => { cx.stale("general", "record"); cx.say("Done. You can change it back in the settings."); } _ => {} } }
            ("random", Answer::Json(v)) => if let Some(n) = v["random"].as_str() { ui.put(id(NAME, 0), n); },
            ("show", Answer::Json(v)) => self.text = Some(v["text"].as_str().unwrap_or("").lines().map(String::from).collect()),
            ("guest" | "name", Answer::Json(v)) => {
                for (i, on) in self.parts.iter_mut().enumerate() { *on = v["parts"][i] != false; } self.goes = false; self.name = if v["agreed"] == true { v["name"].as_str().unwrap_or("").into() } else { String::new() }; self.computer = v["computer"].as_str().unwrap_or("").chars().take(32).collect();
                if what == "name" { self.again = false; self.shows = false; self.text = None; } self.asks = v["ask"] == true; if (self.asks || self.again) && !self.filled { self.filled = true; let n = if self.name.is_empty() { self.computer.clone() } else { self.name.clone() }; ui.put(id(NAME, 0), &n); }
            }
            (_, Answer::Bad(e)) => { self.goes = false; cx.say(e); } _ => {}
        }
    }
    fn does(&mut self, cx: &mut Cx, what: &str, v: Value) { self.goes = true; cx.job("tips", what, Job::Tool(v)); }
    /// In the corner above everything else on the page. Gives back where it is.
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, right: f32, low: f32) -> Option<R> {
        cx.every("tips", "guest", 60.0, || Job::Tool(json!({ "guest": null }))); cx.every("tips", "advice", 120.0, || Job::Tool(json!({ "advice": null })));
        let guest = self.asks || self.again; if !guest && self.tip["id"].as_str().is_none() { return None; }
        let key = id("tip high", guest); let h = ui.tall(key, if guest { 300.0 } else { 150.0 }).min(ui.size.1 - 40.0); let at = r(ui.size.0 - WIDE - right - 28.0, (low - h - 28.0).max(12.0), WIDE, h); let t = ui.t;
        ui.layer(at); ui.rect(at, t.panel, t.hair2, 12.0); ui.cover(id("tip", 0), at); let mut p = at.inset(16.0, 12.0); p.h = 1e6;
        if guest { self.guest(ui, cx, &mut p); } else { self.tip(ui, cx, &mut p); } ui.set_tall(key, (p.y - at.y + 14.0).ceil()); ui.close(); Some(at)
    }
    fn tip(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let v = self.tip.clone(); let s = |k: &str| v[k].as_str().unwrap_or("").to_string(); let c = p.cut_top(26.0); ui.text(c, &s("title"), 14.5, t.ink, B, AL); let h = ui.para(r(p.x, p.y, p.w, 0.0), &s("why"), 13.0, t.soft); p.cut_top(h + 12.0);
        let mut c = p.cut_top(34.0); let how = |h| if self.goes { How::Off } else { h }; let (a, b) = (how(How::Main), how(How::Plain));
        if ui.press_r(id("tip take", 0), &mut c, &s("does"), "", a) { self.does(cx, "answer", json!({ "advice": { "take": s("id") } })); } if ui.press_r(id("tip later", 0), &mut c, "Not now", "", b) { self.does(cx, "answer", json!({ "advice": { "later": s("id") } })); }
        if ui.press_l(id("tip never", 0), &mut c, "Never", "", b) { self.does(cx, "answer", json!({ "advice": { "never": s("id") } })); }
    }
    fn guest(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; ui.text(p.cut_top(26.0), "What should PcPiper call you?", 14.5, t.ink, B, AL); let mut c = p.cut_top(42.0); c.h = 36.0; let key = id(NAME, 0);
        if ui.press_r(id("guest random", 0), &mut c, "Random name", "", How::Plain) { cx.job("tips", "random", Job::Tool(json!({ "guest": "random" }))); } ui.field(key, r(c.x, c.y, c.w, 36.0), "Your name", false); p.cut_top(4.0);
        let h = ui.para(r(p.x, p.y, p.w, 0.0), "No sign-in needed. With a name PcPiper says hello once a day and can suggest what suits this PC. Choose what goes along. Never your files, apps or visited sites.", 13.0, t.soft); p.cut_top(h + 8.0);
        let l: Vec<_> = PARTS.iter().zip(self.parts).map(|(x, on)| (x.1, on, true, x.2)).collect(); if let Some(i) = ticks(ui, p, "guest part", &l) { self.parts[i] = !self.parts[i]; self.text = None; cx.stale("tips", "show"); } p.cut_top(4.0); self.list(ui, cx, p);
        let name = ui.typed(key); let ready = !name.trim().is_empty() && !self.goes; let mut c = p.cut_top(34.0);
        if ui.press_r(id("guest yes", 0), &mut c, "Continue", "", if ready { How::Main } else { How::Off }) { self.filled = false; self.does(cx, "name", json!({ "guest": { "name": name.trim(), "parts": self.chosen() } })); }
        if ui.press_r(id("guest no", 0), &mut c, "Not now", "", How::Plain) { self.filled = false; if self.asks { self.does(cx, "name", json!({ "guest": "later" })); } self.asks = false; self.again = false; }
    }
    fn chosen(&self) -> Value { PARTS.iter().zip(self.parts).map(|(x, on)| (x.0.to_string(), json!(on))).collect::<serde_json::Map<_, _>>().into() }
    /// In the settings: each thing that may go to the server, with a small tick of its own.
    pub fn share(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, report: &mut crate::report::Report) {
        let t = ui.t; ui.line(p.x, p.y, p.w); p.cut_top(9.0); ui.word(p.cut_top(20.0), "Help make PcPiper better", 14.0, t.ink); ui.word(p.cut_top(20.0), "Tick what you like to share. Never your files, apps or visited sites.", 12.5, t.soft); p.cut_top(6.0);
        let can = self.hello; let mut l = vec![("Error reports", report.auto, true, "What broke inside PcPiper. Names, folders and addresses are taken out"), ("Daily hello", self.hello, true, "Once a day: version and system")]; if !self.name.is_empty() { l.extend(PARTS.iter().zip(self.parts).map(|(x, on)| (x.1, on, can, x.2))); }
        match ticks(ui, p, "share", &l) { Some(0) => { let on = !report.auto; report.set_auto(cx, on); } Some(1) => { self.hello = !self.hello; cx.save("hello", &json!(self.hello)); } Some(i) => { self.parts[i - 2] = !self.parts[i - 2]; self.text = None; let v = self.chosen(); cx.job("tips", "parts", Job::Tool(json!({ "guest": { "parts": v } }))); } None => {} } p.cut_top(8.0);
    }
    /// All of it, word for word.
    fn list(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let say = if self.shows { "Hide what is sent" } else { "See what is sent" }; let c = p.cut_top(34.0); let w = wide(say, 13.0, W) + 22.0; if ui.spot(id("guest show", 0), r(c.x - 6.0, c.y, w, 28.0), say, 7.0, 0, t.raise).click { self.shows = !self.shows; self.text = None; } ui.word(r(c.x + 4.0, c.y, w, 28.0), say, 13.0, t.soft); if !self.shows { return; }
        let chosen = self.chosen(); if self.text.is_none() { cx.every("tips", "show", 0.5, || Job::Tool(json!({ "guest": { "show": chosen } }))); } let c = p.cut_top(188.0); let c = r(c.x, c.y, c.w, 178.0); ui.rect(c, t.bar, t.hair, 8.0); let c = c.inset(10.0, 6.0);
        let Some(l) = &self.text else { ui.loads(c, ""); return }; let each = ((c.w - 14.0) / wide("0", 11.0, N)).floor().max(8.0) as usize; let l: Vec<String> = l.iter().flat_map(|s| { let c: Vec<char> = s.chars().collect(); if c.is_empty() { vec![String::new()] } else { c.chunks(each).map(|c| c.iter().collect()).collect() } }).collect();
        let q = ui.open_list(id("guest text", 0), c, l.len() as f32 * 15.0); for (i, s) in l.iter().enumerate() { let b = r(q.x, q.y + i as f32 * 15.0, q.w - 10.0, 15.0); if ui.seen(b) { ui.text(b, s, 11.0, t.body, N, AL); } } ui.shut_list();
    }
    /// In the card of the account: the name, and the way out again.
    pub fn row(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let c = p.cut_top(58.0); ui.line(c.x, c.y, c.w); let has = !self.name.is_empty(); ui.word(r(c.x, c.y + 9.0, c.w - 230.0, 20.0), if has { &self.name } else { "Your name as a guest" }, 14.0, t.ink); ui.word(r(c.x, c.y + 30.0, c.w - 230.0, 18.0), if has { "Sent once a day with this PC" } else { "Without one no name or number is sent" }, 12.5, t.soft);
        let mut b = r(c.x, c.mid() - 17.0, c.w, 34.0); if ui.press_r(id("guest change", 0), &mut b, if has { "Change" } else { "Choose a name" }, "", How::Plain) { self.again = true; self.filled = false; cx.stale("tips", "guest"); } if has && ui.press_r(id("guest forget", 0), &mut b, "Stop sending", "", How::Plain) { self.does(cx, "name", json!({ "guest": "forget" })); }
    }
}
