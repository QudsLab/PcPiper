// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What the right button of the mouse offers. A page says what can be done with the thing under the pointer; the shell shows and does it.
use crate::{scene::*, shell::{there, Cx, Job, Tag, FIREWALL, PACKETS}, SEP};
use whoisthere_model::*;

/// What a line of the menu does.
#[derive(Clone, Debug)]
pub enum Act { /** The sheet of an app. */ Open(String), Why(Talk), Copy(String), /** In the program of the system for files. */ Show(String), Block(String, String, bool), /** Number, when it began, name. */ End(u32, i64, String), Land(String), /** App and address. */ Packets(String, String), /** What the page of the packets does itself. */ Pack(&'static str, String), Work(&'static str, String, Job), Page(usize), /** The own place on the map. */ Home(Option<String>) }
#[derive(Clone, Debug)]
pub struct Item { pub sign: &'static str, pub text: String, pub act: Act, /** Can not be taken back, so it is asked once more. */ pub sure: bool, /** A line stands above it. */ pub apart: bool }
pub fn item(sign: &'static str, text: impl Into<String>, act: Act) -> Item { Item { sign, text: text.into(), act, sure: false, apart: false } }
impl Item { pub fn sure(mut self) -> Item { self.sure = true; self } pub fn apart(mut self) -> Item { self.apart = true; self } }
#[derive(Clone, Debug, Default)]
pub struct Menu { pub at: (f32, f32), pub items: Vec<Item>, /** This one was pressed and waits for a second time. */ pub asked: Option<usize> }

const EACH: f32 = 33.0;
impl Cx {
    pub fn menu(&mut self, at: (f32, f32), items: Vec<Item>) { if !items.is_empty() { self.menu = Some(Menu { at, items, asked: None }); } }
    /// What can be done with an app, wherever it is seen.
    pub fn app_items(&self, app: &str, title: &str, path: &str) -> Vec<Item> {
        let mut l = vec![item("apps", "Open details", Act::Open(app.into()))]; if there(PACKETS) { l.push(item("packets", "See its packets", Act::Packets(app.into(), String::new()))); }
        let real = path.contains('\\') || path.contains('/');
        if real { l.push(item("folder", "Show the program in its folder", Act::Show(path.into())).apart()); l.push(item("copy", "Copy path", Act::Copy(path.into()))); }
        l.push(item("copy", "Copy name", Act::Copy(title.into())));
        // Windows itself and its services are left alone.
        if there(FIREWALL) && app.contains(SEP) && !app.starts_with("svc:") { let off = self.blocked.contains(app); l.push(item(if off { "check" } else { "blocked" }, if off { "Let it use the network again" } else { "Block its network" }, Act::Block(app.into(), title.into(), !off)).apart()); }
        l
    }
    /// And with a connection.
    pub fn talk_items(&self, t: &Talk) -> Vec<Item> {
        let mut l = vec![]; if !t.ip.is_empty() { l.push(item("why", "Why this connection?", Act::Why(t.clone()))); if there(PACKETS) { l.push(item("packets", "See its packets", Act::Packets(t.app.clone(), t.ip.clone()))); } }
        if t.country.len() == 2 { l.push(item("map", "See the country on the map", Act::Land(t.country.clone()))); }
        if t.remote != "others" { let mut one = item("copy", "Copy server", Act::Copy(t.remote.clone())); one.apart = !l.is_empty(); l.push(one); } if !t.ip.is_empty() && t.ip != t.remote { l.push(item("copy", "Copy address", Act::Copy(t.ip.clone()))); }
        let mut a = self.app_items(&t.app, &t.title, &t.path); a.retain(|i| matches!(i.act, Act::Open(_) | Act::Block(..))); if let Some(i) = a.first_mut() { i.apart = true; i.text = format!("Open {}", t.title); } if let Some(i) = a.get_mut(1) { i.apart = false; } l.extend(a);
        if there(FIREWALL) && t.remote != "others" && site(&t.remote).is_ok_and(|s| s == t.remote.to_lowercase()) { l.push(item("browser", format!("Block {}", t.remote), Act::Work("wall", format!("{} is blocked. Other subdomains stay open.", t.remote), Job::Ask(Request::Site { name: t.remote.clone(), on: true })))); } l
    }
    pub fn path_items(&self, path: &str, folder: bool) -> Vec<Item> { vec![item("folder", match (cfg!(windows), folder) { (true, true) => "Open in File Explorer", (true, false) => "Show in File Explorer", (_, true) => "Open folder", _ => "Show in its folder" }, Act::Show(path.into())), item("copy", "Copy path", Act::Copy(path.into())), item("copy", "Copy name", Act::Copy(path.rsplit(['\\', '/']).next().unwrap_or(path).into()))] }
}
/// Draws the open menu. Gives back what was chosen.
pub fn draw(ui: &mut Ui, cx: &mut Cx) -> Option<Act> {
    let mut m = cx.menu.take()?; let t = ui.t; let (ww, wh) = ui.size;
    let name = |i: usize, l: &Item| if m.asked == Some(i) { "Really? Press again".to_string() } else { l.text.clone() };
    let w = m.items.iter().map(|l| wide(&l.text, 13.5, W)).fold(150.0, f32::max).min(420.0) + 58.0; let h = m.items.iter().map(|l| EACH + if l.apart { 9.0 } else { 0.0 }).sum::<f32>() + 10.0;
    let at = r((m.at.0 + 2.0).min(ww - w - 8.0).max(8.0).round(), if m.at.1 + h + 8.0 > wh { (m.at.1 - h).max(8.0) } else { m.at.1 }.round(), w.ceil(), h);
    ui.still_fields(0); ui.layer(r(0.0, 0.0, ww, wh)); let out = ui.cover(id("menu out", 0), r(0.0, 0.0, ww, wh)); let mut shut = out.click || out.right || ui.esc;
    ui.rect(at, t.raise, t.hair2, 10.0); ui.cover(id("menu", 0), at); let mut p = at.inset(5.0, 5.0); let mut act = None; let mut ask = None;
    for (i, l) in m.items.iter().enumerate() {
        if l.apart { let c = p.cut_top(9.0); ui.rect(r(c.x + 7.0, c.y + 4.0, c.w - 14.0, 1.0), t.hair2, 0, 0.0); } let c = p.cut_top(EACH); let red = l.sure; let say = name(i, l);
        let hit = ui.spot(id("menu line", (i, &l.text)), c, &say, 7.0, 0, t.chosen); let ink = if red { t.bad } else { t.ink }; ui.sign(l.sign, c.x + 11.0, (c.mid() - 8.0).round(), 16.0, if red { t.bad } else if hit.over { t.ink } else { t.soft }); ui.word(r(c.x + 38.0, c.y, c.w - 44.0, c.h), &say, 13.5, ink);
        if hit.click { if l.sure && m.asked != Some(i) { ask = Some(i); } else { act = Some(l.act.clone()); shut = true; } }
    }
    ui.close(); if ask.is_some() { m.asked = ask; } if !shut { cx.menu = Some(m); } act
}
/// A job whose answer only matters when it went wrong.
pub fn quiet(cx: &mut Cx, job: Job) { cx.jobs.push((Tag { to: "", what: "menu".into() }, job)); }
