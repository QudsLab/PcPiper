// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Firewall, with the devices of the own network beside it. Apps stand as tiles, so many of them fit in one look.
use crate::{sorts, kit::*, scene::*, shell::{Answer, Cx, Job}, text::*};
use std::collections::{HashMap, HashSet};
use whoisthere_model::*;

#[derive(Clone, Debug, Default)]
pub struct Some1 { pub app: String, pub title: String, pub path: String, pub online: bool, pub idle: bool, pub rank: u8, /** Installed, or put here by the person. */ pub known: bool, /** One of `sorts`. */ pub sort: u8 }
/// Every app that has a program of its own, also those that do not run: browsers, games, the ones that are online, the rest.
pub fn everyone(cx: &Cx) -> Vec<Some1> {
    let mut m: HashMap<&str, Some1> = cx.known.iter().map(|k| (k.app.as_str(), Some1 { app: k.app.clone(), title: k.title.clone(), path: k.path.clone(), online: false, idle: true, rank: match k.kind.as_str() { "browser" => 0, "game" => 1, _ => 2 }, known: true, sort: sorts::of(&k.title, &k.path, true, &k.kind) })).collect();
    for a in &cx.met { m.entry(&a.app).or_insert_with(|| Some1 { app: a.app.clone(), title: a.title.clone(), path: a.path.clone(), online: false, idle: true, rank: 2, known: true, sort: sorts::of(&a.title, &a.path, true, "") }); }
    if let Some(s) = &cx.shot {
        for p in s.procs.iter().filter(|p| !p.path.is_empty() && !p.app.starts_with("svc:") && p.app != "svchost.exe") { m.entry(&p.app).or_insert_with(|| Some1 { app: p.app.clone(), title: p.title.clone(), path: p.path.clone(), rank: 2, sort: sorts::of(&p.title, &p.path, false, ""), ..Default::default() }).idle = false; }
        for c in s.conns.iter().filter(|c| !c.remote.is_empty()) { if let Some(a) = m.get_mut(c.app.as_str()) { a.online = true; } }
    }
    let mut l: Vec<_> = m.into_values().collect(); sorts::tidy(&mut l); l.sort_by_cached_key(|a| (a.rank, !a.online, a.title.to_lowercase(), a.app.clone())); l
}
pub fn fits(a: &Some1, q: &str) -> bool { q.is_empty() || a.title.to_lowercase().contains(q) || a.path.to_lowercase().contains(q) }
/// The one that was added just now comes first; all others stay.
fn front(mut l: Vec<Some1>, added: Option<&str>) -> Vec<Some1> { l.sort_by_key(|a| Some(a.app.as_str()) != added); l }
pub const TILE: f32 = 62.0;
/// So many tiles beside each other that the row is full.
pub fn cols(w: f32) -> usize { ((w + 10.0) / 270.0).floor().max(1.0) as usize }
pub fn tile(p: R, i: usize, n: usize) -> R { r(p.x, p.y + (i / n) as f32 * (TILE + 10.0), p.w, TILE).col(i % n, n, 10.0) }
/// Says why something can not work yet, with the button that changes it.
pub fn needs(ui: &mut Ui, cx: &mut Cx, p: &mut R, text: &str) { let t = ui.t; let c = p.cut_top(52.0); p.cut_top(12.0); ui.rect(c, t.inner(), t.hair2, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); if ui.press_r(id("needs", text), &mut b, "Allow as administrator", "", How::Main) { cx.count(); } ui.word(b, text, 14.0, t.ink); }

const ADS_ON: &str = "Ads and trackers lead nowhere now. A browser that is open may need a new start.";
/// How much data may be used, for one app or for everything: what it is now, and how it is changed.
#[derive(Default)]
pub struct Cap { /** Being changed: each month, and blocked then. */ open: Option<(bool, bool)> }
impl Cap {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, app: &str, to: &'static str, name: &str, all: &[Limit], can: bool) {
        const GB: f64 = (1u64 << 30) as f64; let t = ui.t; let now = all.iter().find(|l| l.app == app); let field = id("limit", app); let c = p.cut_top(60.0); p.cut_top(10.0); ui.rect(c, t.inner(), t.hair, 9.0); let mut bar = r(c.x + 16.0, c.y, c.w - 28.0, c.h);
        if let Some((month, block)) = self.open {
            if ui.press_r(id("limit no", app), &mut bar, "Cancel", "", How::Plain) { self.open = None; }
            let set = ui.press_r(id("limit yes", app), &mut bar, "Save", "", How::Main); let mut send = |bytes: f64, say: String| cx.ask(to, say, Request::Limit { app: app.into(), bytes, month, block });
            if now.is_some() && ui.press_r(id("limit off", app), &mut bar, "No limit", "", How::Plain) { send(0.0, "The limit is gone.".into()); self.open = None; return; }
            if can { let x = bar.right(); let on = ui.toggle(id("limit block", app), x, bar.mid(), block, true, "Block when it is reached"); let w = wide("Then block it", 13.0, W); ui.word(r(x - 48.0 - w, bar.y, w + 4.0, bar.h), "Then block it", 13.0, t.soft); bar.cut_right(64.0 + w); if on { self.open = Some((month, !block)); } }
            let text = ui.field(field, r(bar.x, bar.mid() - 17.0, 84.0, 34.0), "50", false); bar.cut_left(92.0); ui.word(r(bar.x, bar.y, 30.0, bar.h), "GB", 13.0, t.soft); bar.cut_left(34.0); if let Some(i) = ui.pick_l(&format!("limit time {app}"), &mut bar, &["Each day", "Each month"], month as usize) { self.open = Some((i == 1, block)); }
            if set { match text.trim().replace(',', ".").parse::<f64>() { Ok(n) if n > 0.0 && n < 1e6 => { let mut send = |bytes: f64, say: String| cx.ask(to, say, Request::Limit { app: app.into(), bytes, month, block }); send(n * GB, format!("The limit is {n} GB {}.", if month { "a month" } else { "a day" })); self.open = None; } _ => cx.say("Write how many GB, such as 50.") } } return;
        }
        if ui.press_r(id("limit set", app), &mut bar, if now.is_some() { "Change" } else { "Set a limit" }, "", How::Plain) { self.open = Some(now.map_or((true, can), |l| (l.month, l.block && can))); ui.put(field, &now.map_or(String::new(), |l| format!("{}", (l.bytes / GB * 100.0).round() / 100.0))); }
        ui.text(r(bar.x, c.y + 10.0, bar.w, 20.0), name, 14.0, t.ink, B, AL); let full = now.is_some_and(|l| l.used >= l.bytes);
        let say = match now { None => "PcPiper tells you when it is reached, and can block it then.".to_string(), Some(l) => format!("{} of {} {}{}", bytes(l.used), bytes(l.bytes), if l.month { "this month" } else { "today" }, if l.closed { ". Blocked until it begins again" } else if full { ". Reached" } else if l.block { ", then it is blocked" } else { "" }) };
        ui.word(r(bar.x, c.y + 31.0, bar.w, 19.0), &say, 13.0, if full { t.bad } else { t.soft }); if let Some(l) = now { ui.meter(r(c.x + 16.0, c.low() - 6.0, c.w - 32.0, 3.0), (l.used / l.bytes).min(1.0), if full { t.bad } else { t.rx }); }
    }
}
#[derive(Default)]
pub struct Wall { net: bool, cap: Cap, /** A name for a new profile is asked. */ naming: bool, /** The profile goes when it is pressed again. */ sure: Option<String>, state: Option<WallState>, devices: Option<Devices>, /** What was switched and is not told back yet. */ hopes: HashMap<String, bool>, /** Was added just now, so it stands first. Nothing is searched for it: that would hide all the others. */ added: Option<String>, /** What was searched before goes. */ clear: bool, /** Which kind of app is shown. */ tab: Option<usize> }
impl Wall {
    pub fn show_net(&mut self) { self.net = true; }
    /// Two things that count for all apps, and the profiles.
    fn rules(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, state: &WallState) {
        let t = ui.t; let two = p.w > 900.0; let c = p.cut_top(if two { 60.0 } else { 130.0 }); p.cut_top(10.0);
        self.cap.draw(ui, cx, p, "", "wall", "Data limit for this computer", &state.limits, true);
        let c0 = c; let c = p.cut_top(60.0); p.cut_top(10.0); ui.rect(c, t.inner(), t.hair, 9.0); let ads = self.hopes.get("\u{3}").copied().unwrap_or(state.ads.is_some()); let busy = self.hopes.contains_key("\u{3}"); ui.text(r(c.x + 16.0, c.y + 10.0, c.w - 90.0, 20.0), "Block ads and trackers", 14.0, t.ink, B, AL);
        let say = match state.ads { _ if busy => if ads { "Getting the list…".into() } else { "Taking it away…".to_string() }, Some((n, at)) => format!("{} servers lead nowhere, for every app. New ones come each week. The list is from {}.", count(n as u64), day(at as f64).split(',').next().unwrap_or("")), None => "For every app and browser, with the public list of Peter Lowe.".into() }; ui.word(r(c.x + 16.0, c.y + 31.0, c.w - 90.0, 19.0), &say, 13.0, t.soft);
        if ui.toggle(id("wall ads", 0), c.right() - 16.0, c.mid(), ads, state.ready && !busy, "Block ads and trackers") { self.hopes.insert("\u{3}".into(), !ads); cx.ask("wall", if ads { "Ads and trackers may come again." } else { ADS_ON }, Request::Ads { on: !ads }); } let c = c0;
        let all = [("", "Ask before a new app goes online", "It is blocked at its first connection, until you allow it.", state.ask), ("\u{1}", "Keep blocking without PcPiper", "Blocked apps stay blocked after you close it.", state.lasts)];
        for (i, (key, name, about, on)) in all.into_iter().enumerate() {
            let c = if two { c.col(i, 2, 10.0) } else { r(c.x, c.y + i as f32 * 70.0, c.w, 60.0) }; ui.rect(c, t.inner(), t.hair, 9.0); ui.text(r(c.x + 16.0, c.y + 10.0, c.w - 90.0, 20.0), name, 14.0, t.ink, B, AL); ui.word(r(c.x + 16.0, c.y + 31.0, c.w - 90.0, 19.0), about, 13.0, t.soft);
            let on = self.hopes.get(key).copied().unwrap_or(on); if ui.toggle(id("wall rule", i), c.right() - 16.0, c.mid(), on, state.ready || on, name) { self.hopes.insert(key.into(), !on); if i == 0 { cx.ask("wall", if on { "New apps may go online." } else { "New apps now wait for you." }, Request::AskFirst { on: !on }); } else { cx.ask("wall", if on { "Apps are free again when PcPiper ends." } else { "Blocked apps now stay blocked by themselves." }, Request::Lasting { on: !on }); } }
        }
        let c = p.cut_top(60.0); p.cut_top(16.0); ui.rect(c, t.inner(), t.hair, 9.0); let mut bar = r(c.x + 16.0, c.y, c.w - 28.0, c.h); let key = id("wall profile name", 0);
        if self.naming {
            if ui.press_r(id("profile no", 0), &mut bar, "Cancel", "", How::Plain) { self.naming = false; } let yes = ui.press_r(id("profile yes", 0), &mut bar, "Add", "", How::Main); let f = bar.cut_right(200.0); bar.cut_right(10.0); let name = ui.field(key, r(f.x, f.mid() - 17.0, f.w, 34.0), "Home, Café, Work", false);
            if yes && !name.trim().is_empty() { self.naming = false; let name = name.trim().to_string(); cx.ask("wall", format!("{name} is in use."), Request::Profile { name, what: "new".into() }); }
        } else if state.ready {
            if state.profiles.len() < 5 && ui.press_r(id("profile add", 0), &mut bar, if state.profiles.len() < 2 { "Add a profile" } else { "Add" }, "plus", How::Plain) { self.naming = true; ui.put(key, ""); }
            if state.profiles.len() > 1 {
                let sure = self.sure.as_ref() == Some(&state.profile); if ui.press_r(id("profile drop", 0), &mut bar, if sure { "Remove it now?" } else { "Remove" }, "", if sure { How::Red } else { How::Plain }) { if sure { self.sure = None; cx.ask("wall", format!("{} is gone.", state.profile), Request::Profile { name: state.profile.clone(), what: "drop".into() }); } else { self.sure = Some(state.profile.clone()); } }
                let l: Vec<&str> = state.profiles.iter().map(|p| p.as_str()).collect(); let now = l.iter().position(|p| *p == state.profile).unwrap_or(0); if let Some(i) = ui.pick_r("wall profile", &mut bar, &l, now) { self.sure = None; cx.ask("wall", format!("{} is in use.", l[i]), Request::Profile { name: l[i].into(), what: "use".into() }); }
            }
        }
        ui.text(r(bar.x, c.y + 10.0, bar.w, 20.0), if self.naming { "Name of the new profile" } else { "Profiles" }, 14.0, t.ink, B, AL); ui.word(r(bar.x, c.y + 31.0, bar.w, 19.0), if self.naming { "It begins with what is blocked now." } else { "Each has its own blocked apps." }, 13.0, t.soft);
    }
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        match (what, a) {
            ("state", Answer::Reply(Reply::Wall(w))) => { cx.paused = w.paused; self.state = Some(w); let ads = self.hopes.remove("\u{3}").filter(|_| cx.runs("wall", "Ads and trackers may come again.") || cx.runs("wall", ADS_ON)); self.hopes.clear(); if let Some(a) = ads { self.hopes.insert("\u{3}".into(), a); } }
            ("devices", Answer::Reply(Reply::Devices(d))) => { self.hopes.remove("\u{2}"); self.devices = Some(d); } ("find", _) => cx.stale("wall", "devices"),
            ("add", Answer::Json(v)) => if let Some(t) = v["title"].as_str() { cx.say(format!("{t} is in the list now.")); self.added = Some(v["app"].as_str().unwrap_or("").into()); self.clear = true; cx.stale("shell", "met"); },
            (w, Answer::Bad(e)) => { self.hopes.clear(); if w != "devices" { cx.say(e); } cx.stale("wall", "state"); }
            (w, _) => { if !w.is_empty() { cx.say(w); } cx.stale("wall", "state"); cx.stale("wall", "devices"); }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        ui.panel(at); let mut bar = r(at.x + 18.0, at.y + 10.0, at.w - 36.0, 44.0); if let Some(i) = ui.pick_l("wall part", &mut bar, &["Apps", "Own network"], self.net as usize) { self.net = i == 1; }
        let body = r(at.x + 1.0, at.y + 62.0, at.w - 2.0, at.h - 63.0); if self.net { return self.network(ui, cx, bar, body); }
        cx.every("wall", "state", 3.0, || Job::Ask(Request::Wall)); let Some(state) = self.state.clone() else { return ui.loads(at, "Asking the firewall") }; let t = ui.t;
        if state.ready { let p = state.paused; if ui.press_r(id("pause", 0), &mut bar, if p { "Start traffic again" } else { "Stop all traffic" }, if p { "play" } else { "pause" }, if p { How::Red } else { How::Plain }) { cx.ask("wall", if p { "The network is open again." } else { "Nothing gets in or out now." }, Request::Pause { on: !p }); } } let find = id("wall find", 0); if std::mem::take(&mut self.clear) { ui.put(find, ""); } if ui.press_r(id("wall add", 0), &mut bar, "Add an app", "plus", How::Plain) { cx.job("wall", "add", Job::Program); } let q = ui.find_r(find, &mut bar, "Find an app", 260.0);
        ui.flow(id("wall", 0), body, |ui, p| {
            let top = p.y; let mut p = r(p.x + 18.0, p.y + 4.0, p.w - 38.0, 1e6);
            if !state.ready { needs(ui, cx, &mut p, if state.why.is_empty() { "Blocking does not work here." } else { &state.why }); } else if state.paused { let c = p.cut_top(48.0); p.cut_top(12.0); ui.rect(c, thin(t.bad, 0.12), t.bad, 9.0); ui.word(c.inset(16.0, 0.0), "All traffic is stopped. No app can reach the network.", 14.0, t.ink); }
            self.rules(ui, cx, &mut p, &state);
            let off: HashSet<&str> = state.apps.iter().map(|a| a.app.as_str()).collect(); let bad: Vec<_> = state.apps.iter().filter(|a| q.is_empty() || a.title.to_lowercase().contains(&q) || a.path.to_lowercase().contains(&q)).collect(); let good: Vec<_> = everyone(cx).into_iter().filter(|a| !off.contains(a.app.as_str()) && fits(a, &q)).collect(); let n = cols(p.w);
            let h = p.cut_top(34.0); ui.title(h, "Blocked", &state.apps.len().to_string());
            if bad.is_empty() { let h = ui.para(r(p.x, p.y + 2.0, p.w, 0.0), if q.is_empty() { "No app is blocked. Switch one off below and nothing gets in or out of it." } else { "No blocked app has this name." }, 14.0, t.soft); p.cut_top(h + 12.0); }
            else {
                for (i, a) in bad.iter().enumerate() {
                    let on = self.hopes.get(&a.app).copied().unwrap_or(false); let more = if !a.error.is_empty() { format!("Not blocked: {}", a.error) } else if !state.ready { "Blocked as soon as you allow it".into() } else if a.tries > 0 { format!("Tried {} times, {}", a.tries, ago(a.last.unwrap_or(0) as f64, cx.now)) } else { format!("Since {}", day(a.since as f64)) };
                    let c = tile(p, i, n); let hit = self.one(ui, cx, c, &a.app, &a.title, &a.path, &more, t.bad, on, true); if hit.over && !a.remote.is_empty() { ui.tip(&[(format!("Wanted to reach {}", a.remote), 0, false)]); }
                }
                p.cut_top(bad.len().div_ceil(n) as f32 * (TILE + 10.0) + 6.0);
            }
            let h = p.cut_top(34.0); ui.title(h, "Allowed", &good.len().to_string()); let mut now = self.tab.unwrap_or(sorts::ALL); let tab = if q.is_empty() { let mut c = p.cut_top(40.0); p.cut_top(4.0); sorts::tabs(ui, "wall kinds", &mut c, &good, 0, &mut now) } else { sorts::ALL }; self.tab = Some(now); let good: Vec<_> = good.into_iter().filter(|a| sorts::fits(a, tab, false) || self.added.as_deref() == Some(&a.app)).collect(); let good = front(good, self.added.as_deref()); if good.is_empty() { ui.none(p, "No app has this name. “Add an app” takes any program from your drives."); p.cut_top(50.0); }
            for (i, a) in good.iter().enumerate() { let c = tile(p, i, n); if ui.seen(c) { let on = self.hopes.get(&a.app).copied().unwrap_or(true); self.one(ui, cx, c, &a.app, &a.title, &a.path, if self.added.as_deref() == Some(&a.app) { "Added just now" } else if a.online { "Connected now" } else if a.idle { "Not running" } else { "Not connected" }, if a.online { t.rx } else { 0 }, on, state.ready); } }
            p.cut_top(good.len().div_ceil(n) as f32 * (TILE + 10.0) + 8.0); p.y - top
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn one(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, app: &str, title: &str, path: &str, more: &str, dot: u32, on: bool, can: bool) -> Touch {
        let t = ui.t; let hit = ui.spot(id("wall app", app), c, title, 9.0, t.inner(), t.raise); ui.rect(c, 0, if hit.over { t.hair2 } else { t.hair }, 9.0); cx.icon(ui, path, c.x + 14.0, c.mid(), 30.0);
        ui.word(r(c.x + 56.0, c.y + 11.0, c.w - 112.0, 20.0), title, 14.0, t.ink); let d = if dot != 0 { ui.dot(c.x + 59.5, c.y + 41.0, 7.0, dot); 14.0 } else { 0.0 }; ui.word(r(c.x + 56.0 + d, c.y + 32.0, c.w - 112.0 - d, 18.0), more, 12.0, t.soft);
        if ui.toggle(id("wall switch", app), c.right() - 12.0, c.mid(), on, can, &format!("{title} may use the network")) { self.hopes.insert(app.into(), !on); cx.ask("wall", if on { format!("{title} is blocked.") } else { format!("{title} may use the network again.") }, Request::Block { app: app.into(), on }); }
        if hit.right { let m = cx.app_items(app, title, path); cx.menu(ui.mouse, m); } if hit.click { cx.open = Some(app.into()); } hit
    }
    fn network(&mut self, ui: &mut Ui, cx: &mut Cx, bar: R, body: R) {
        cx.every("wall", "devices", 2.0, || Job::Ask(Request::Devices)); let Some(d) = self.devices.clone() else { return ui.loads(body, "Looking for devices") }; let t = ui.t; let mut bar = bar; if ui.press_r(id("find devices", 0), &mut bar, if d.looking { "Looking…" } else { "Look for devices" }, "", if d.looking { How::Off } else { How::Plain }) { cx.ask("wall", "find", Request::FindDevices); }
        let number = |a: &str| a.split('.').map(|p| p.parse::<u32>().unwrap_or(999)).collect::<Vec<_>>(); let mut all: Vec<&Device> = d.all.iter().collect(); all.sort_by_key(|x| (!x.router, !x.new, number(&x.ip))); let now = cx.now; let (here, gone): (Vec<_>, Vec<_>) = all.into_iter().partition(|x| now - (x.last as f64) < 600.0);
        ui.flow(id("devices", 0), body, |ui, p| {
            let top = p.y; let mut p = r(p.x + 18.0, p.y + 4.0, p.w - 38.0, 1e6); let n = cols(p.w);
            for w in &d.warns { let c = p.cut_top(60.0); p.cut_top(12.0); ui.rect(c, thin(t.bad, 0.12), t.bad, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); if ui.press_r(id("trust", w), &mut b, "This is fine", "", How::Plain) { cx.ask("wall", "It counts as right from now on.", Request::Trust); } ui.sign("router", b.x, c.mid() - 11.0, 22.0, t.bad); let b = r(b.x + 34.0, b.y, b.w - 34.0, b.h); ui.word(r(b.x, c.y + 10.0, b.w, 20.0), &format!("{w}."), 14.0, t.ink); ui.word(r(b.x, c.y + 31.0, b.w, 19.0), "Until you know why, better do not sign in anywhere on this network.", 13.0, t.soft); }
            let c = p.cut_top(60.0); p.cut_top(16.0); ui.rect(c, t.inner(), t.hair, 9.0); ui.text(r(c.x + 16.0, c.y + 10.0, c.w - 90.0, 20.0), "Watch for copies of your Wi-Fi", 14.0, t.ink, B, AL); let sad = d.wifi && !d.wifi_error.is_empty(); ui.word(r(c.x + 16.0, c.y + 31.0, c.w - 90.0, 19.0), if sad { &d.wifi_error } else { "Your router is always watched. For Wi-Fi, Windows may count this as knowing your location." }, 13.0, if sad { t.fresh } else { t.soft });
            let on = self.hopes.get("\u{2}").copied().unwrap_or(d.wifi); if ui.toggle(id("wifi watch", 0), c.right() - 16.0, c.mid(), on, true, "Watch for copies of your Wi-Fi") { self.hopes.insert("\u{2}".into(), !on); cx.ask("wall", "", Request::WatchWifi { on: !on }); }
            for (name, l) in [("In your network now", &here), ("Not seen lately", &gone)] {
                if l.is_empty() && name.starts_with("Not") { continue; } let h = p.cut_top(34.0); ui.title(h, name, &l.len().to_string()); if l.is_empty() { ui.none(p, if d.me.is_empty() { "This computer is not in a local network now." } else { "No other device so far. Look for devices asks every address of your network." }); p.cut_top(56.0); continue; }
                for (i, x) in l.iter().enumerate() {
                    let c = tile(p, i, n); if !ui.seen(c) { continue; } ui.rect(c, t.inner(), if x.new { t.fresh } else { t.hair }, 9.0); ui.rect(r(c.x + 14.0, c.mid() - 16.0, 32.0, 32.0), t.raise, 0, 8.0); ui.sign(if x.router { "router" } else { "devices" }, c.x + 20.0, c.mid() - 10.0, 20.0, t.ink); let title = if !x.name.is_empty() { &x.name } else if x.router { "Router" } else { "Without a name" };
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_added_app_hides_no_other() {
        let l = || ["a", "b", "c"].map(|n| Some1 { app: n.into(), title: n.into(), ..Default::default() }).to_vec(); let names = |l: Vec<Some1>| l.into_iter().map(|a| a.app).collect::<String>();
        assert_eq!(names(front(l(), Some("c"))), "cab"); assert_eq!(names(front(l(), None)), "abc"); assert_eq!(names(front(l(), Some("gone"))), "abc");
    }
}
