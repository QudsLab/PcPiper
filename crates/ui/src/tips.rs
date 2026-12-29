// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What this guest wants to be called, and what goes to the server for it: the first page of the window until it is
//! answered, and later a card in the corner to change it. Another card there says that something could be set better on this computer. Nothing changes until its button is pressed.
use crate::{kit::How, scene::*, shell::{Answer, Cx, Job}};
use serde_json::{json, Value};
use whoisthere_model::Request;

#[derive(Default)]
pub struct Tips { tip: Value, /** The name that was chosen. Empty: nobody agreed. */ pub name: String, /** The name of the person in the system. */ you: String, /** Once a day that it runs. */ pub hello: bool, /** Nobody answered yet, so nothing else is shown. */ asks: bool, /** The extra features, and what they need. */ extra: bool, /** The person opened it. */ again: bool, filled: bool, goes: bool }
const WIDE: f32 = 372.0; /** The card with the name. */ const LARGE: f32 = 420.0;
const NAME: &str = "guest name";
/// One switch for all of it: what it is good for, and what it needs.
pub const EXTRA: (&str, &str) = ("Server details and tips", "Uses your name, PC details and the servers your apps reach.");
const FIRST: &str = "Server details and tips use your name and PC details. Settings can turn them off.";
pub const TERMS: &str = "Terms and conditions";
/// Opens them on the website.
pub fn terms(ui: &mut Ui, cx: &mut Cx, x: f32, y: f32) { if ui.link(id("terms", 0), x, y, TERMS) { cx.job("tips", "terms", Job::Tool(json!({ "account": "terms" }))); } }
impl Tips {
    pub fn got(&mut self, cx: &mut Cx, ui: &mut Ui, what: &str, a: Answer) {
        match (what, a) {
            ("advice", Answer::Json(v)) => self.tip = v,
            ("answer", Answer::Json(v)) => { self.goes = false; self.tip = Value::Null; match v["key"].as_str() { Some(k @ ("saving" | "sampleSecs")) => { cx.ask("shell", k, Request::Setting { key: k.into() }); cx.say("Done. You can change it back in the settings."); } Some(k) if !k.is_empty() => { cx.stale("general", "record"); cx.say("Done. You can change it back in the settings."); } _ => {} } }
            ("guest" | "name", Answer::Json(v)) => {
                self.goes = false; self.name = if v["agreed"] == true { v["name"].as_str().unwrap_or("").into() } else { String::new() }; self.you = v["you"].as_str().unwrap_or("").chars().take(32).collect();
                if matches!(what, "name" | "all") { self.again = false; self.hello = v["hello"] == true; } if v["ask"] != true || !self.asks { self.extra = v["all"] == true; } self.asks = v["ask"] == true; if (self.asks || self.again) && !self.filled { self.filled = true; let n = if self.name.is_empty() { self.you.clone() } else { self.name.clone() }; ui.put(id(NAME, 0), &n); }
            }
            (_, Answer::Bad(e)) => { self.goes = false; cx.say(e); } _ => {}
        }
    }
    fn does(&mut self, cx: &mut Cx, what: &str, v: Value) { self.goes = true; cx.job("tips", what, Job::Tool(v)); }
    /// In the corner above everything else on the page. Gives back where it is.
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, right: f32, low: f32) -> Option<R> {
        cx.every("tips", "advice", 120.0, || Job::Tool(json!({ "advice": null })));
        let guest = self.again; if !guest && self.tip["id"].as_str().is_none() { return None; }
        let wide = if guest { LARGE.min(ui.size.0 - right - 40.0) } else { WIDE }; let key = id("tip high", guest); let h = ui.tall(key, if guest { 160.0 } else { 150.0 }).min(ui.size.1 - 40.0); let at = r(ui.size.0 - wide - right - 28.0, (low - h - 28.0).max(12.0), wide, h); let t = ui.t;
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
        let t = ui.t; ui.text(p.cut_top(40.0), "What should PcPiper call you?", 20.0, t.ink, B, AL); let key = id(NAME, 0); let name = ui.typed(key); let ready = !name.trim().is_empty() && !self.goes; let mut c = p.cut_top(36.0);
        if ui.press_r(id("guest yes", 0), &mut c, "Continue", "", if ready { How::Main } else { How::Off }) { self.filled = false; self.does(cx, "name", json!({ "guest": { "name": name.trim() } })); }
        ui.field(key, c, "Your name", false);
    }
    /// The card for the name was opened, and stands in the corner. A click beside it closes it.
    pub fn opened(&self) -> bool { self.again }
    pub fn close(&mut self) { self.again = false; self.filled = false; }
    /// Whether the name is still to be asked. Then the window shows only `first`.
    pub fn asks(&mut self, cx: &mut Cx) -> bool { cx.every("tips", "guest", 60.0, || Job::Tool(json!({ "guest": null }))); self.asks }
    /// The page before all others: only the name. The extra features begin with it, and one quiet line says what they use and where they end.
    pub fn first(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let t = ui.t; let (ww, wh) = ui.size; let w = 520f32.min(ww - 100.0); let key = id("first high", 0); let h = ui.tall(key, 380.0); let logo = if wh > h + 190.0 { 132.0 } else { 0.0 }; let mut p = r((ww - w) / 2.0, ((wh - h - logo) / 2.0).max(48.0), w, 1e6); let g = p.y; ui.panel(r(p.x - 36.0, g - 24.0, p.w + 72.0, h + logo + 36.0)); if logo > 0.0 { ui.greets(ww / 2.0, p.y, 124.0); p.cut_top(logo); } let top = p.y;
        ui.text(p.cut_top(48.0), "What should PcPiper call you?", 28.0, t.ink, B, AC); ui.text(p.cut_top(26.0), "No account needed", 14.5, t.soft, W, AC); p.cut_top(16.0);
        let c = p.cut_top(46.0); let name = id(NAME, 0); ui.field(name, c, "Your name", false); p.cut_top(18.0);
        let c = p.cut_top(44.0); terms(ui, cx, c.x + 4.0, c.y + 12.0); let text = ui.typed(name); let ready = !text.trim().is_empty() && !self.goes;
        if ui.press(id("guest yes", 0), r(c.right() - 148.0, c.y, 148.0, 44.0), "Continue", "", if ready { How::Main } else { How::Off }) && ready { self.filled = false; self.does(cx, "name", json!({ "guest": { "name": text.trim(), "all": true } })); } p.cut_top(8.0); ui.text(p.cut_top(20.0), FIRST, 12.0, t.faint, W, AC); ui.set_tall(key, (p.y - top + 12.0).ceil());
    }
    /// In the settings: the same one tick. `at`: the right end of its line.
    pub fn share(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) { if ui.toggle(id("extra", 0), at.right(), at.mid(), self.extra, !self.goes, EXTRA.0) { self.extra = !self.extra; let on = self.extra; self.does(cx, "all", json!({ "guest": { "all": on } })); } }
    /// In the card of the account: the name, and the way out again.
    pub fn row(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; let c = p.cut_top(58.0); ui.line(c.x, c.y, c.w); let has = !self.name.is_empty(); ui.word(r(c.x, c.y + 9.0, c.w - 230.0, 20.0), if has { &self.name } else { "Your name as a guest" }, 14.0, t.ink); ui.word(r(c.x, c.y + 30.0, c.w - 230.0, 18.0), if has { "The name PcPiper calls you" } else { "Any name you like" }, 12.5, t.soft);
        let mut b = r(c.x, c.mid() - 17.0, c.w, 34.0); if ui.press_r(id("guest change", 0), &mut b, if has { "Change" } else { "Choose a name" }, "", How::Plain) { self.again = true; self.filled = false; cx.stale("tips", "guest"); } if has && ui.press_r(id("guest forget", 0), &mut b, "Remove", "", How::Plain) { self.does(cx, "name", json!({ "guest": "forget" })); }
    }
}
