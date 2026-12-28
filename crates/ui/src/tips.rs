//! What this guest wants to be called, and what goes to the server for it: the first page of the window until it is
//! answered, and later a card in the corner to change it. Another card there says that something could be set better on this computer. Nothing changes until its button is pressed.
use crate::{kit::How, scene::*, shell::{Answer, Cx, Job}};
use serde_json::{json, Value};
use whoisthere_model::Request;

#[derive(Default)]
pub struct Tips { tip: Value, /** The name that was chosen. Empty: nobody agreed. */ pub name: String, /** The name of the person in the system. */ you: String, /** Once a day that it runs. */ pub hello: bool, /** Nobody answered yet, so nothing else is shown. */ asks: bool, /** The extra features, and what they need. On the first page: as it is ticked there. */ extra: bool, /** The person opened it. */ again: bool, filled: bool, goes: bool, /** All that is sent, when somebody wants to see it. */ text: Option<Vec<String>>, shows: bool }
const WIDE: f32 = 372.0; /** The card with the name has more to say. */ const LARGE: f32 = 558.0;
const NAME: &str = "guest name";
/// One tick for all of it: what it is good for, and what it needs.
const EXTRA: (&str, &str) = ("See who your apps talk to, updates and tips", "Uses your name, PC details and the servers your apps reach");
/// All in one frame, one below the other: a small tick with its name, and beside it what it is good for or what goes out with it. The one that was pressed.
fn parts(ui: &mut Ui, p: &mut R, key: &str, l: &[(&str, bool, bool, &str)]) -> Option<usize> {
    let t = ui.t; let at = p.cut_top(l.len() as f32 * 28.0 + 8.0); ui.rect(at, 0, t.hair2, 10.0); let from = l.iter().map(|x| wide(x.0, 13.0, W)).fold(0.0, f32::max).ceil() + 52.0; let mut out = None;
    for (i, (name, on, can, about)) in l.iter().enumerate() {
        let c = r(at.x + 4.0, at.y + 4.0 + i as f32 * 28.0, at.w - 8.0, 28.0); let hit = if *can { ui.spot_on(id(key, i), c, name, 7.0, 0, t.raise, *on) } else { Touch::default() };
        let lit = *on && *can; let s = r(c.x + 10.0, c.y + 8.0, 12.0, 12.0); ui.rect(s, if lit { t.rx } else { 0 }, if lit { t.rx } else { t.soft }, 3.0); if lit { ui.sign("check", s.x + 2.0, s.y + 2.0, 8.0, t.on_rx()); }
        ui.text(r(c.x + 32.0, c.y, from - 38.0, c.h), name, 13.0, if *can { t.ink } else { t.faint }, W, AL); ui.word(r(c.x + from, c.y, c.w - from - 8.0, c.h), about, 12.0, if *can { t.soft } else { t.faint }); if hit.over { ui.tip(&[((*about).into(), 0, false)]); } if hit.click { out = Some(i); }
    } out
}
const TERMS: &str = "Terms and conditions";
/// Opens them on the website.
fn terms(ui: &mut Ui, cx: &mut Cx, x: f32, y: f32) { if ui.link(id("terms", 0), x, y, TERMS) { cx.job("tips", "terms", Job::Tool(json!({ "account": "terms" }))); } }
impl Tips {
    pub fn got(&mut self, cx: &mut Cx, ui: &mut Ui, what: &str, a: Answer) {
        match (what, a) {
            ("advice", Answer::Json(v)) => self.tip = v,
            ("answer", Answer::Json(v)) => { self.goes = false; self.tip = Value::Null; match v["key"].as_str() { Some(k @ ("saving" | "sampleSecs")) => { cx.ask("shell", k, Request::Setting { key: k.into() }); cx.say("Done. You can change it back in the settings."); } Some(k) if !k.is_empty() => { cx.stale("general", "record"); cx.say("Done. You can change it back in the settings."); } _ => {} } }
            ("random", Answer::Json(v)) => if let Some(n) = v["random"].as_str() { ui.put(id(NAME, 0), n); },
            ("show", Answer::Json(v)) => self.text = Some(v["text"].as_str().unwrap_or("").lines().map(String::from).collect()),
            ("guest" | "name", Answer::Json(v)) => {
                self.goes = false; self.name = if v["agreed"] == true { v["name"].as_str().unwrap_or("").into() } else { String::new() }; self.you = v["you"].as_str().unwrap_or("").chars().take(32).collect();
                if matches!(what, "name" | "all") { self.again = false; self.shows = false; self.text = None; self.hello = v["hello"] == true; } if v["ask"] != true || !self.asks { self.extra = v["all"] == true; } self.asks = v["ask"] == true; if (self.asks || self.again) && !self.filled { self.filled = true; let n = if self.name.is_empty() { self.you.clone() } else { self.name.clone() }; ui.put(id(NAME, 0), &n); }
            }
            (_, Answer::Bad(e)) => { self.goes = false; cx.say(e); } _ => {}
        }
    }
    fn does(&mut self, cx: &mut Cx, what: &str, v: Value) { self.goes = true; cx.job("tips", what, Job::Tool(v)); }
    /// In the corner above everything else on the page. Gives back where it is.
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, right: f32, low: f32) -> Option<R> {
        cx.every("tips", "advice", 120.0, || Job::Tool(json!({ "advice": null })));
        let guest = self.again; if !guest && self.tip["id"].as_str().is_none() { return None; }
        let wide = if guest { LARGE.min(ui.size.0 - right - 40.0) } else { WIDE }; let key = id("tip high", guest); let h = ui.tall(key, if guest { 380.0 } else { 150.0 }).min(ui.size.1 - 40.0); let at = r(ui.size.0 - wide - right - 28.0, (low - h - 28.0).max(12.0), wide, h); let t = ui.t;
        ui.layer(at); ui.rect(at, t.panel, t.hair2, 12.0); ui.cover(id("tip", 0), at); let mut p = if guest { at.inset(24.0, 20.0) } else { at.inset(16.0, 12.0) }; p.h = 1e6;
        if guest { self.guest(ui, cx, &mut p); } else { self.tip(ui, cx, &mut p); } ui.set_tall(key, (p.y - at.y + if guest { 22.0 } else { 14.0 }).ceil()); ui.close(); Some(at)
    }
    fn tip(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let v = self.tip.clone(); let s = |k: &str| v[k].as_str().unwrap_or("").to_string(); let c = p.cut_top(26.0); ui.text(c, &s("title"), 14.5, t.ink, B, AL); let h = ui.para(r(p.x, p.y, p.w, 0.0), &s("why"), 13.0, t.soft); p.cut_top(h + 12.0);
        let mut c = p.cut_top(34.0); let how = |h| if self.goes { How::Off } else { h }; let (a, b) = (how(How::Main), how(How::Plain));
        if ui.press_r(id("tip take", 0), &mut c, &s("does"), "", a) { self.does(cx, "answer", json!({ "advice": { "take": s("id") } })); } if ui.press_r(id("tip later", 0), &mut c, "Not now", "", b) { self.does(cx, "answer", json!({ "advice": { "later": s("id") } })); }
        if ui.press_l(id("tip never", 0), &mut c, "Never", "", b) { self.does(cx, "answer", json!({ "advice": { "never": s("id") } })); }
    }
    fn guest(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; ui.text(p.cut_top(40.0), "What should PcPiper call you?", 20.0, t.ink, B, AL); let mut c = p.cut_top(42.0); c.h = 36.0; let key = id(NAME, 0);
        if ui.press_r(id("guest random", 0), &mut c, "Random name", "", How::Plain) { cx.job("tips", "random", Job::Tool(json!({ "guest": "random" }))); } ui.field(key, r(c.x, c.y, c.w, 36.0), "Your name", false); p.cut_top(8.0);
        let h = ui.para(r(p.x, p.y, p.w, 0.0), "No sign-in needed. Your name goes along with the daily security update, and PcPiper can suggest what suits this PC. Your files are never sent.", 14.0, t.soft); p.cut_top(h + 14.0);
        self.list(ui, cx, p);
        let name = ui.typed(key); let ready = !name.trim().is_empty() && !self.goes; let mut c = p.cut_top(34.0);
        if ui.press_r(id("guest yes", 0), &mut c, "Continue", "", if ready { How::Main } else { How::Off }) { self.filled = false; self.does(cx, "name", json!({ "guest": { "name": name.trim() } })); }
        if ui.press_r(id("guest no", 0), &mut c, "Not now", "", How::Plain) { self.filled = false; self.again = false; }
    }
    /// Whether the name is still to be asked. Then the window shows only `first`.
    pub fn asks(&mut self, cx: &mut Cx) -> bool { cx.every("tips", "guest", 60.0, || Job::Tool(json!({ "guest": null }))); self.asks }
    /// The page before all others: the name, and one tick that says what it is good for and what it needs.
    pub fn first(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let t = ui.t; let (ww, wh) = ui.size; let w = 520f32.min(ww - 100.0); let key = id("first high", 0); let h = ui.tall(key, 380.0); let logo = if wh > h + 190.0 { 132.0 } else { 0.0 }; let mut p = r((ww - w) / 2.0, ((wh - h - logo) / 2.0).max(48.0), w, 1e6); let g = p.y; ui.panel(r(p.x - 36.0, g - 24.0, p.w + 72.0, h + logo + 36.0)); if logo > 0.0 { ui.greets(ww / 2.0, p.y, 124.0); p.cut_top(logo); } let top = p.y;
        ui.text(p.cut_top(48.0), "What should PcPiper call you?", 28.0, t.ink, B, AC); ui.text(p.cut_top(26.0), "No account needed", 14.5, t.soft, W, AC); p.cut_top(16.0);
        let mut c = p.cut_top(46.0); let name = id(NAME, 0); let b = c.cut_right(Ui::press_width("Random name", "")); c.cut_right(10.0); if ui.press(id("guest random", 0), b, "Random name", "", How::Plain) { cx.job("tips", "random", Job::Tool(json!({ "guest": "random" }))); } ui.field(name, c, "Your name", false); p.cut_top(18.0);
        let c = p.cut_top(50.0); let on = self.extra; let hit = ui.spot_on(id("first extra", 0), r(c.x - 8.0, c.y, c.w + 16.0, 46.0), EXTRA.0, 9.0, 0, t.raise, on); let s = r(c.x + 4.0, c.y + 8.0, 14.0, 14.0); ui.rect(s, if on { t.rx } else { 0 }, if on { t.rx } else { t.soft }, 4.0); if on { ui.sign("check", s.x + 2.5, s.y + 2.5, 9.0, t.on_rx()); }
        ui.word(r(c.x + 30.0, c.y + 4.0, c.w - 30.0, 20.0), EXTRA.0, 14.5, t.ink); ui.word(r(c.x + 30.0, c.y + 24.0, c.w - 30.0, 18.0), EXTRA.1, 12.5, t.soft); if hit.click { self.extra = !on; } p.cut_top(12.0);
        let c = p.cut_top(44.0); terms(ui, cx, c.x + 4.0, c.y + 12.0); let text = ui.typed(name); let ready = !text.trim().is_empty() && !self.goes;
        if ui.press(id("guest yes", 0), r(c.right() - 148.0, c.y, 148.0, 44.0), "Continue", "", if ready { How::Main } else { How::Off }) && ready { self.filled = false; self.does(cx, "name", json!({ "guest": { "name": text.trim(), "all": self.extra } })); } ui.set_tall(key, (p.y - top + 12.0).ceil());
    }
    /// In the settings: each thing that may go to the server, with a small tick of its own.
    pub fn share(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, report: &mut crate::report::Report) {
        let t = ui.t; ui.line(p.x, p.y, p.w); p.cut_top(9.0); let c = p.cut_top(20.0); ui.word(c, "Help make PcPiper better", 14.0, t.ink); terms(ui, cx, c.right() - wide(TERMS, 13.0, W) - 2.0, c.y - 3.0); let h = ui.para(r(p.x, p.y, p.w, 0.0), "Extra features use your name, PC details and the servers your apps reach. Your files are never sent.", 12.5, t.soft); p.cut_top(h + 2.0); p.cut_top(6.0);
        let l = [("Error reports", report.auto, true, "Sends what broke, without names, folders and addresses"), ("Extra features", self.extra, true, "Who your apps talk to, daily updates and tips")];
        match parts(ui, p, "share", &l) { Some(0) => { let on = !report.auto; report.set_auto(cx, on); } Some(_) => { self.extra = !self.extra; let on = self.extra; self.does(cx, "all", json!({ "guest": { "all": on } })); } None => {} } p.cut_top(8.0);
    }
    /// All of it, word for word.
    fn list(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let say = if self.shows { "Hide what is sent" } else { "See what is sent" }; let c = p.cut_top(34.0); let w = wide(say, 13.0, W) + 22.0; if ui.spot(id("guest show", 0), r(c.x - 6.0, c.y, w, 28.0), say, 7.0, 0, t.raise).click { self.shows = !self.shows; self.text = None; } ui.word(r(c.x + 4.0, c.y, w, 28.0), say, 13.0, t.soft); if !self.shows { return; }
        if self.text.is_none() { cx.every("tips", "show", 0.5, || Job::Tool(json!({ "guest": "show" }))); } let c = p.cut_top(188.0); let c = r(c.x, c.y, c.w, 178.0); ui.rect(c, t.bar, t.hair, 8.0); let c = c.inset(10.0, 6.0);
        let Some(l) = &self.text else { ui.loads(c, ""); return }; let each = ((c.w - 14.0) / wide("0", 11.0, N)).floor().max(8.0) as usize; let l: Vec<String> = l.iter().flat_map(|s| { let c: Vec<char> = s.chars().collect(); if c.is_empty() { vec![String::new()] } else { c.chunks(each).map(|c| c.iter().collect()).collect() } }).collect();
        let q = ui.open_list(id("guest text", 0), c, l.len() as f32 * 15.0); for (i, s) in l.iter().enumerate() { let b = r(q.x, q.y + i as f32 * 15.0, q.w - 10.0, 15.0); if ui.seen(b) { ui.text(b, s, 11.0, t.body, N, AL); } } ui.shut_list();
    }
    /// In the card of the account: the name, and the way out again.
    pub fn row(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let c = p.cut_top(58.0); ui.line(c.x, c.y, c.w); let has = !self.name.is_empty(); ui.word(r(c.x, c.y + 9.0, c.w - 230.0, 20.0), if has { &self.name } else { "Your name as a guest" }, 14.0, t.ink); ui.word(r(c.x, c.y + 30.0, c.w - 230.0, 18.0), if has { "Goes along once a day" } else { "Without one no name or number is sent" }, 12.5, t.soft);
        let mut b = r(c.x, c.mid() - 17.0, c.w, 34.0); if ui.press_r(id("guest change", 0), &mut b, if has { "Change" } else { "Choose a name" }, "", How::Plain) { self.again = true; self.filled = false; cx.stale("tips", "guest"); } if has && ui.press_r(id("guest forget", 0), &mut b, "Stop sending", "", How::Plain) { self.does(cx, "name", json!({ "guest": "forget" })); }
    }
}
