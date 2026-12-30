// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The programs that a VPN needs. After the name they come by themselves, one after another, and each says how far it is and how
//! it was checked. What is there already is only shown as there. Whoever does not want one takes it away in the settings.
use crate::{kit::How, pages::{head, row}, scene::*, shell::{Answer, Cx, Job}, text::*};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Work { pub says: String, pub done: f64, pub total: f64 }
impl Work {
    pub fn text(&self) -> String { if self.total > 0.0 { format!("{}, {} of {}", self.says, bytes(self.done), bytes(self.total)) } else { self.says.clone() } }
    fn share(&self) -> f64 { if self.total > 0.0 { self.done / self.total } else { 0.0 } }
}
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Row { pub id: String, pub name: String, maker: String, size: String, from: String, pub here: bool, gone: bool, ours: bool, proof: String, version: String, pub work: Option<Work>, pub error: Option<String> }
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct State { ask: bool, page: bool, done: bool, pub rows: Vec<Row> }
#[derive(Default)]
pub struct Ready { v: State, /** Continue was pressed just now. */ goes: bool, /** Asked once more in the settings. */ sure: String }
const HIGH: f32 = 66.0;
fn picture(ui: &mut Ui, id: &str, at: R) { let t = ui.t; match id { "Tor" => { ui.art("logo/tor.png", at); } "Ovpn" => { ui.art("logo/ovpn.png", at); } "Wire" => { ui.art("logo/wire.png", at); } _ => { ui.rect(at, t.raise, t.hair2, 8.0); let s = at.w * 0.56; ui.sign("apps", at.x + (at.w - s) / 2.0, at.y + (at.h - s) / 2.0, s, t.ink); } } }
/// What each is good for, in the words of the person who will use it.
fn good(id: &str) -> &'static str { match id { "Tor" => "Hides you in the Tor network", "Ovpn" => "Opens .ovpn files and free servers", "Wire" => "Opens .conf files", _ => "Takes along apps that ignore a VPN" } }

impl Ready {
    pub fn got(&mut self, cx: &mut Cx, a: Answer) { self.goes = false; match a { Answer::Json(v) if v.is_null() => {} Answer::Json(v) => self.v = serde_json::from_value(v).unwrap_or_default(), Answer::Bad(e) => cx.say(e), _ => {} } }
    fn does(&mut self, cx: &mut Cx, v: serde_json::Value) { cx.job("ready", "does", Job::Ways(json!({ "Ready": v }))); }
    fn look(&self, cx: &mut Cx) { let busy = self.v.rows.iter().any(|r| r.work.is_some()) || self.goes; cx.every("ready", "state", if busy { 0.4 } else if self.v.page { 1.0 } else { 20.0 }, || Job::Ways(json!({ "Ready": "State" }))); }
    /// Whether its page is shown before everything else.
    pub fn asks(&mut self, cx: &mut Cx) -> bool { self.look(cx); self.v.page }
    pub fn first(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let t = ui.t; let (ww, wh) = ui.size; let w = 640f32.min(ww - 100.0); let key = id("ready high", 0); let h = ui.tall(key, 470.0); let mut p = r((ww - w) / 2.0, ((wh - h) / 2.0).max(56.0), w, 1e6); let top = p.y; ui.panel(r(p.x - 34.0, top - 26.0, p.w + 68.0, h + 40.0));
        let v = self.v.clone(); let there = v.rows.iter().filter(|r| r.here).count(); let failed = v.rows.iter().any(|r| r.error.is_some() && r.work.is_none() && !r.here); let working = v.rows.iter().any(|r| r.work.is_some()); if working || self.goes { ui.again(0.2); }
        ui.text(p.cut_top(40.0), if v.done { "Your VPN is ready to use" } else { "Setting up your VPN" }, 27.0, t.ink, B, AL);
        ui.word(p.cut_top(24.0), if v.done { "Everything is here and checked." } else { "Straight from the makers. Each file is checked before it is used." }, 14.5, t.soft); if v.ask { ui.word(p.cut_top(24.0), "Sorry that this was so hard before. Now it is one press. Claude, who writes PcPiper", 13.0, t.body); } p.cut_top(14.0);
        // How far all of it is, in one line.
        let part: f64 = v.rows.iter().filter_map(|r| r.work.as_ref()).map(|w| w.share() * 0.9).sum(); let n = v.rows.len().max(1); let c = p.cut_top(20.0); ui.meter(r(c.x, c.y + 6.0, c.w - 74.0, 8.0), (there as f64 + part) / n as f64, if v.done { t.kinds[3] } else { t.main().0 }); ui.num(r(c.right() - 66.0, c.y, 66.0, 20.0), &format!("{there} of {n}"), 13.0, t.soft); p.cut_top(8.0);
        for q in &v.rows {
            let c = p.cut_top(HIGH); ui.line(c.x, c.y, c.w); picture(ui, &q.id, r(c.x, c.y + 15.0, 36.0, 36.0)); let left = r(c.x + 52.0, c.y, 236.0, c.h); ui.text(r(left.x, c.y + 13.0, left.w, 20.0), &q.name, 15.0, t.ink, B, AL); ui.word(r(left.x, c.y + 34.0, left.w, 19.0), good(&q.id), 12.5, t.soft);
            let b = r(c.x + 300.0, c.y, c.w - 300.0, c.h); let line = |ui: &mut Ui, y: f32, s: &str, size: f32, ink: u32| { ui.text(r(b.x, b.y + y, b.w, 20.0), s, size, ink, W, AR); };
            if let Some(w) = &q.work { line(ui, 13.0, &w.text(), 13.0, t.ink); ui.meter(r(b.x, b.y + 41.0, b.w, 5.0), w.share(), t.main().0); }
            else if q.here { let s = if q.version.is_empty() { "Ready".to_string() } else { format!("Ready, {}", q.version) }; line(ui, 13.0, &s, 13.5, t.kinds[3]); let wide = wide(&s, 13.5, W); ui.sign("check", b.right() - wide - 22.0, b.y + 16.0, 14.0, t.kinds[3]); line(ui, 34.0, &q.proof, 12.5, t.soft); }
            else if let Some(e) = &q.error { ui.para(r(b.x, b.y + 14.0, b.w, 0.0), e, 12.5, t.bad); }
            else { line(ui, 13.0, if v.ask { &q.size } else { "Next" }, 13.0, t.soft); if v.ask { let w = wide("Licence", 13.0, W); if ui.link(id("ready terms", &q.id), b.right() - w, b.y + 34.0, "Licence") { cx.job("ready", "terms", Job::Ways(json!({ "Terms": q.id }))); } } else { line(ui, 34.0, &format!("from {}", q.from), 12.5, t.faint); } }
        }
        ui.line(p.x, p.y, p.w); p.cut_top(16.0); let mut b = p.cut_top(44.0); let button = |ui: &mut Ui, b: &mut R, key: &str, s: &str, how: How| { let w = Ui::press_width(s, "") + 28.0; let c = b.cut_right(w); b.cut_right(12.0); ui.press(id(key, 0), c, s, "", how) };
        if v.ask { if button(ui, &mut b, "ready go", if self.goes { "One moment" } else { "Continue" }, if self.goes { How::Off } else { How::Main }) { self.goes = true; self.does(cx, json!("Go")); } ui.word(b, "Continue means you accept their licences.", 13.0, t.soft); }
        else if v.done { if button(ui, &mut b, "ready start", "Start", How::Main) { self.v.page = false; self.does(cx, json!("Leave")); } ui.word(b, "Remove one any time in the settings.", 13.0, t.soft); }
        else { if button(ui, &mut b, "ready on", "Go on in the background", How::Plain) { self.v.page = false; self.does(cx, json!("Leave")); } if failed && !working && button(ui, &mut b, "ready again", "Try again", How::Main) { self.goes = true; self.does(cx, json!("Go")); } if !failed { ui.word(b, "This takes a minute or two.", 13.0, t.soft); } }
        ui.set_tall(key, (p.y - top).ceil());
    }
    /// In the settings: what is here, how it was checked, and the way out again.
    pub fn card(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        self.look(cx); let t = ui.t; head(ui, p, "vpn", "VPN programs"); let mut act = None; if self.v.rows.is_empty() { ui.word(p.cut_top(30.0), "One moment", 13.0, t.soft); }
        for q in &self.v.rows {
            let says = if let Some(w) = &q.work { w.text() } else if let Some(e) = &q.error { e.clone() } else if q.here { q.proof.clone() } else if q.gone { "Removed. It does not come back by itself.".into() } else { "On its way".into() };
            let mut c = row(ui, p, &q.name, &says, true, 124.0); let sure = self.sure == q.id;
            if q.work.is_some() { ui.press_r(id("prog", &q.id), &mut c, "Busy", "", How::Off); } else if !q.here { if ui.press_r(id("prog", &q.id), &mut c, "Get it", "", How::Main) { act = Some((json!({ "Back": q.id }), String::new())); } }
            else if q.ours { if ui.press_r(id("prog", &q.id), &mut c, if sure { "Really?" } else { "Remove" }, "", if sure { How::Red } else { How::Plain }) { act = Some(if sure { (json!({ "Away": q.id }), String::new()) } else { (serde_json::Value::Null, q.id.clone()) }); } }
            else { ui.text(r(c.right() - 120.0, c.y, 120.0, c.h), "Yours", 13.0, t.soft, W, AR); }
        }
        if let Some((v, sure)) = act { self.sure = sure; if !v.is_null() { cx.stale("ready", "state"); self.does(cx, v); } }
    }
}
