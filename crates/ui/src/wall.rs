//! Firewall, with the devices of the own network beside it. Apps stand as tiles, so many of them fit in one look.
use crate::{kit::*, scene::*, shell::{Answer, Cx, Job}, text::*};
use std::collections::{HashMap, HashSet};
use whoisthere_model::*;

#[derive(Clone, Debug, Default)]
pub struct Some1 { pub app: String, pub title: String, pub path: String, pub online: bool, pub idle: bool, pub rank: u8 }
/// Every app that has a program of its own, also those that do not run: browsers, games, the ones that are online, the rest.
pub fn everyone(cx: &Cx) -> Vec<Some1> {
    let mut m: HashMap<&str, Some1> = cx.known.iter().map(|k| (k.app.as_str(), Some1 { app: k.app.clone(), title: k.title.clone(), path: k.path.clone(), online: false, idle: true, rank: match k.kind.as_str() { "browser" => 0, "game" => 1, _ => 2 } })).collect();
    if let Some(s) = &cx.shot {
        for p in s.procs.iter().filter(|p| !p.path.is_empty() && !p.app.starts_with("svc:") && p.app != "svchost.exe") { m.entry(&p.app).or_insert_with(|| Some1 { app: p.app.clone(), title: p.title.clone(), path: p.path.clone(), rank: 2, ..Default::default() }).idle = false; }
        for c in s.conns.iter().filter(|c| !c.remote.is_empty()) { if let Some(a) = m.get_mut(c.app.as_str()) { a.online = true; } }
    }
    let mut l: Vec<_> = m.into_values().collect(); l.sort_by_cached_key(|a| (a.rank, !a.online, a.title.to_lowercase(), a.app.clone())); l
}
pub fn fits(a: &Some1, q: &str) -> bool { q.is_empty() || a.title.to_lowercase().contains(q) || a.path.to_lowercase().contains(q) }
pub const TILE: f32 = 62.0;
/// So many tiles beside each other that the row is full.
pub fn cols(w: f32) -> usize { ((w + 10.0) / 270.0).floor().max(1.0) as usize }
pub fn tile(p: R, i: usize, n: usize) -> R { r(p.x, p.y + (i / n) as f32 * (TILE + 10.0), p.w, TILE).col(i % n, n, 10.0) }
/// Says why something can not work yet, with the button that changes it.
pub fn needs(ui: &mut Ui, cx: &mut Cx, p: &mut R, text: &str) { let t = ui.t; let c = p.cut_top(52.0); p.cut_top(12.0); ui.rect(c, t.bar, t.hair2, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); if ui.press_r(id("needs", text), &mut b, "Allow as administrator", "", How::Main) { cx.count(); } ui.word(b, text, 14.0, t.ink); }

#[derive(Default)]
pub struct Wall { net: bool, state: Option<WallState>, devices: Option<Devices>, /** What was switched and is not told back yet. */ hopes: HashMap<String, bool> }
impl Wall {
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        match (what, a) {
            ("state", Answer::Reply(Reply::Wall(w))) => { cx.paused = w.paused; self.state = Some(w); self.hopes.clear(); }
            ("devices", Answer::Reply(Reply::Devices(d))) => self.devices = Some(d), ("find", _) => cx.stale("wall", "devices"),
            (w, Answer::Bad(e)) => { self.hopes.clear(); if w != "devices" { cx.say(e); } cx.stale("wall", "state"); }
            (w, _) => { if !w.is_empty() { cx.say(w); } cx.stale("wall", "state"); }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        ui.panel(at); let mut bar = r(at.x + 18.0, at.y + 10.0, at.w - 36.0, 44.0); if let Some(i) = ui.pick_l("wall part", &mut bar, &["Apps", "Own network"], self.net as usize) { self.net = i == 1; }
        let body = r(at.x + 1.0, at.y + 62.0, at.w - 2.0, at.h - 63.0); if self.net { return self.network(ui, cx, bar, body); }
        cx.every("wall", "state", 3.0, || Job::Ask(Request::Wall)); let Some(state) = self.state.clone() else { return }; let t = ui.t;
        if state.ready { let p = state.paused; if ui.press_r(id("pause", 0), &mut bar, if p { "Start traffic again" } else { "Stop all traffic" }, if p { "play" } else { "pause" }, if p { How::Red } else { How::Plain }) { cx.ask("wall", if p { "The network is open again." } else { "Nothing gets in or out now." }, Request::Pause { on: !p }); } } let q = ui.find_r(id("wall find", 0), &mut bar, "Find an app", 260.0);
        ui.flow(id("wall", 0), body, |ui, p| {
            let top = p.y; let mut p = r(p.x + 18.0, p.y + 4.0, p.w - 38.0, 1e6);
            if !state.ready { needs(ui, cx, &mut p, if state.why.is_empty() { "Blocking does not work here." } else { &state.why }); } else if state.paused { let c = p.cut_top(48.0); p.cut_top(12.0); ui.rect(c, thin(t.bad, 0.12), t.bad, 9.0); ui.word(c.inset(16.0, 0.0), "All traffic is stopped. No app can reach the network.", 14.0, t.ink); }
            let c = p.cut_top(60.0); p.cut_top(16.0); ui.rect(c, t.bar, t.hair, 9.0); ui.text(r(c.x + 16.0, c.y + 10.0, c.w - 90.0, 20.0), "Ask before a new app goes online", 14.0, t.ink, B, AL); ui.word(r(c.x + 16.0, c.y + 31.0, c.w - 90.0, 19.0), "It is blocked at its first connection, until you allow it. Parts of Windows are left alone.", 13.0, t.soft);
            let ask = self.hopes.get("").copied().unwrap_or(state.ask); if ui.toggle(id("ask first", 0), c.right() - 16.0, c.mid(), ask, state.ready || state.ask, "Ask before a new app goes online") { self.hopes.insert(String::new(), !ask); cx.ask("wall", if ask { "New apps may go online." } else { "New apps now wait for you." }, Request::AskFirst { on: !ask }); }
            let off: HashSet<&str> = state.apps.iter().map(|a| a.app.as_str()).collect(); let bad: Vec<_> = state.apps.iter().filter(|a| q.is_empty() || a.title.to_lowercase().contains(&q) || a.path.to_lowercase().contains(&q)).collect(); let good: Vec<_> = everyone(cx).into_iter().filter(|a| !off.contains(a.app.as_str()) && fits(a, &q)).collect(); let n = cols(p.w);
            let h = p.cut_top(34.0); ui.title(h, "Blocked", &state.apps.len().to_string());
            if bad.is_empty() { let h = ui.para(r(p.x, p.y + 2.0, p.w, 0.0), if q.is_empty() { "No app is blocked. Switch one off below and nothing gets in or out of it, as long as this program runs." } else { "No blocked app has this name." }, 14.0, t.soft); p.cut_top(h + 12.0); }
            else {
                for (i, a) in bad.iter().enumerate() {
                    let on = self.hopes.get(&a.app).copied().unwrap_or(false); let more = if !a.error.is_empty() { format!("Not blocked: {}", a.error) } else if !state.ready { "Blocked as soon as you allow it".into() } else if a.tries > 0 { format!("Tried {} times, {}", a.tries, ago(a.last.unwrap_or(0) as f64, cx.now)) } else { format!("Since {}", day(a.since as f64)) };
                    let c = tile(p, i, n); let hit = self.one(ui, cx, c, &a.app, &a.title, &a.path, &more, t.bad, on, true); if hit.over && !a.remote.is_empty() { ui.tip(&[(format!("Wanted to reach {}", a.remote), 0, false)]); }
                }
                p.cut_top(bad.len().div_ceil(n) as f32 * (TILE + 10.0) + 6.0);
            }
            let h = p.cut_top(34.0); ui.title(h, "Allowed", &good.len().to_string()); if good.is_empty() { ui.none(p, "No app has this name."); p.cut_top(50.0); }
            for (i, a) in good.iter().enumerate() { let c = tile(p, i, n); if ui.seen(c) { let on = self.hopes.get(&a.app).copied().unwrap_or(true); self.one(ui, cx, c, &a.app, &a.title, &a.path, if a.online { "Connected now" } else if a.idle { "Not running" } else { "Not connected" }, if a.online { t.rx } else { 0 }, on, state.ready); } }
            p.cut_top(good.len().div_ceil(n) as f32 * (TILE + 10.0) + 8.0); p.y - top
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn one(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, app: &str, title: &str, path: &str, more: &str, dot: u32, on: bool, can: bool) -> Touch {
        let t = ui.t; let hit = ui.spot(id("wall app", app), c, title, 9.0, t.bar, t.raise); ui.rect(c, 0, if hit.over { t.hair2 } else { t.hair }, 9.0); cx.icon(ui, path, c.x + 14.0, c.mid(), 30.0);
        ui.word(r(c.x + 56.0, c.y + 11.0, c.w - 112.0, 20.0), title, 14.0, t.ink); let d = if dot != 0 { ui.dot(c.x + 59.5, c.y + 41.0, 7.0, dot); 14.0 } else { 0.0 }; ui.word(r(c.x + 56.0 + d, c.y + 32.0, c.w - 112.0 - d, 18.0), more, 12.0, t.soft);
        if ui.toggle(id("wall switch", app), c.right() - 12.0, c.mid(), on, can, &format!("{title} may use the network")) { self.hopes.insert(app.into(), !on); cx.ask("wall", if on { format!("{title} is blocked.") } else { format!("{title} may use the network again.") }, Request::Block { app: app.into(), on }); }
        if hit.click { cx.open = Some(app.into()); } hit
    }
    fn network(&mut self, ui: &mut Ui, cx: &mut Cx, bar: R, body: R) {
        cx.every("wall", "devices", 2.0, || Job::Ask(Request::Devices)); let Some(d) = &self.devices else { return }; let t = ui.t; let mut bar = bar; if ui.press_r(id("find devices", 0), &mut bar, if d.looking { "Looking…" } else { "Look for devices" }, "", if d.looking { How::Off } else { How::Plain }) { cx.ask("wall", "find", Request::FindDevices); }
        let number = |a: &str| a.split('.').map(|p| p.parse::<u32>().unwrap_or(999)).collect::<Vec<_>>(); let mut all: Vec<&Device> = d.all.iter().collect(); all.sort_by_key(|x| (!x.router, !x.new, number(&x.ip))); let now = cx.now; let (here, gone): (Vec<_>, Vec<_>) = all.into_iter().partition(|x| now - (x.last as f64) < 600.0);
        ui.flow(id("devices", 0), body, |ui, p| {
            let top = p.y; let mut p = r(p.x + 18.0, p.y + 4.0, p.w - 38.0, 1e6); let n = cols(p.w);
            for (name, l) in [("In your network now", &here), ("Not seen lately", &gone)] {
                if l.is_empty() && name.starts_with("Not") { continue; } let h = p.cut_top(34.0); ui.title(h, name, &l.len().to_string()); if l.is_empty() { ui.none(p, if d.me.is_empty() { "This computer is not in a local network now." } else { "No other device so far. Look for devices asks every address of your network." }); p.cut_top(56.0); continue; }
                for (i, x) in l.iter().enumerate() {
                    let c = tile(p, i, n); if !ui.seen(c) { continue; } ui.rect(c, t.bar, if x.new { t.fresh } else { t.hair }, 9.0); ui.rect(r(c.x + 14.0, c.mid() - 16.0, 32.0, 32.0), t.raise, 0, 8.0); ui.sign(if x.router { "router" } else { "devices" }, c.x + 20.0, c.mid() - 10.0, 20.0, t.ink); let title = if !x.name.is_empty() { &x.name } else if x.router { "Router" } else { "Without a name" };
                    // An address that a phone makes up itself has one of these letters in the second place.
                    let random = x.mac.as_bytes().get(1).is_some_and(|b| b"26AEae".contains(b)); let about = if x.new { "new today".into() } else if x.router && !x.name.is_empty() { "router".into() } else if random { "random address".into() } else { format!("since {}", day(x.first as f64).split(',').next().unwrap_or("")) };
                    ui.word(r(c.x + 58.0, c.y + 11.0, c.w - 68.0, 20.0), title, 14.0, t.ink); ui.word(r(c.x + 58.0, c.y + 32.0, c.w - 68.0, 18.0), &format!("{}, {about}", x.ip), 12.0, t.soft); if ui.hit_as(id("device", &x.mac), c, 0).over { ui.tip(&[(x.mac.clone(), 0, true), (format!("Seen {}", ago(x.last as f64, now)), 0, false)]); }
                }
                p.cut_top(l.len().div_ceil(n) as f32 * (TILE + 10.0) + 10.0);
            }
            p.y - top
        });
    }
}
