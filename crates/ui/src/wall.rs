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
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, app: &str, to: &'static str, name: &str, all: &[Limit], can: bool) {
        const GB: f64 = (1u64 << 30) as f64; let t = ui.t; let now = all.iter().find(|l| l.app == app); let field = id("limit", app); ui.rect(c, t.inner(), t.hair, 9.0); let mut bar = r(c.x + 16.0, c.y, c.w - 28.0, c.h);
        if let Some((month, block)) = self.open {
            if ui.press_r(id("limit no", app), &mut bar, "Cancel", "", How::Plain) { self.open = None; }
            let set = ui.press_r(id("limit yes", app), &mut bar, "Save", "", How::Main); let mut send = |bytes: f64, say: String| cx.ask(to, say, Request::Limit { app: app.into(), bytes, month, block });
            if now.is_some() && ui.press_r(id("limit off", app), &mut bar, "No limit", "", How::Plain) { send(0.0, "The limit is gone.".into()); self.open = None; return; }
            if can { let x = bar.right(); let on = ui.toggle(id("limit block", app), x, bar.mid(), block, true, "Block when it is reached"); let w = wide("Then block it", 13.0, W); ui.word(r(x - 48.0 - w, bar.y, w + 4.0, bar.h), "Then block it", 13.0, t.soft); bar.cut_right(64.0 + w); if on { self.open = Some((month, !block)); } }
            let text = ui.field(field, r(bar.x, bar.mid() - 17.0, 84.0, 34.0), "50", false); bar.cut_left(92.0); ui.word(r(bar.x, bar.y, 30.0, bar.h), "GB", 13.0, t.soft); bar.cut_left(34.0); if let Some(i) = ui.pick_l(&format!("limit time {app}"), &mut bar, &["Each day", "Each month"], month as usize) { self.open = Some((i == 1, block)); }
            if set { match text.trim().replace(',', ".").parse::<f64>() { Ok(n) if n > 0.0 && n < 1e6 => { let mut send = |bytes: f64, say: String| cx.ask(to, say, Request::Limit { app: app.into(), bytes, month, block }); send(n * GB, format!("The limit is {n} GB {}.", if month { "a month" } else { "a day" })); self.open = None; } _ => cx.say("Write how many GB, such as 50.") } } return;
        }
        if ui.press_r(id("limit set", app), &mut bar, if now.is_some() { "Change" } else { "Set a limit" }, "", How::Plain) { self.open = Some(now.map_or((true, can), |l| (l.month, l.block && can))); ui.put(field, &now.map_or(String::new(), |l| format!("{}", (l.bytes / GB * 100.0).round() / 100.0))); }
        let full = now.is_some_and(|l| l.used >= l.bytes);
        let say = match now { None => "Tells you when it is reached, and can block then.".to_string(), Some(l) => format!("{} of {} {}{}", bytes(l.used), bytes(l.bytes), if l.month { "this month" } else { "today" }, if l.closed { ". Blocked until it begins again" } else if full { ". Reached" } else if l.block { ", then it is blocked" } else { "" }) };
        said(ui, r(bar.x, c.y, bar.w, c.h), name, &say, full); if let Some(l) = now { ui.meter(r(c.x + 16.0, c.low() - 6.0, c.w - 32.0, 3.0), (l.used / l.bytes).min(1.0), if full { t.bad } else { t.rx }); }
    }
}
/// A name and up to two short lines about it, in the middle of the height.
fn said(ui: &mut Ui, c: R, name: &str, about: &str, bad: bool) {
    let t = ui.t; let two = wide(about, 13.0, W) > c.w; let y = c.mid() - if two { 29.0 } else { 20.0 }; ui.text(r(c.x, y, c.w, 20.0), name, 14.0, t.ink, B, AL); let ink = if bad { t.bad } else { t.soft };
    if !two { return ui.word(r(c.x, y + 21.0, c.w, 19.0), about, 13.0, ink); }
    let mut first = String::new(); let mut rest = about.split(' ').peekable(); while let Some(w) = rest.peek() { if !first.is_empty() && wide(&format!("{first} {w}"), 13.0, W) > c.w { break; } if !first.is_empty() { first.push(' '); } first.push_str(w); rest.next(); }
    ui.word(r(c.x, y + 21.0, c.w, 19.0), &first, 13.0, ink); ui.word(r(c.x, y + 39.0, c.w, 19.0), &rest.collect::<Vec<_>>().join(" "), 13.0, ink);
}
/// Browsers that are open since before a page was blocked. Those like Chrome read the list again after a quarter of an hour at most, Firefox only when it starts.
fn behind(cx: &Cx, state: &WallState) -> (bool, bool) {
    let Some(s) = cx.shot.as_ref() else { return (false, false) }; let Some(last) = state.sites.iter().filter(|s| s.0.contains('/')).map(|s| s.1).max() else { return (false, false) };
    let open = |l: &[&str]| s.procs.iter().any(|p| l.iter().any(|n| p.name.eq_ignore_ascii_case(n)) && p.created / 10_000_000 - 11_644_473_600 < last as i64);
    (s.ts as i64 - (last as i64) < 900 && open(&["chrome.exe", "msedge.exe", "brave.exe", "vivaldi.exe", "chromium.exe", "chrome", "chromium", "Google Chrome"]), open(&["firefox.exe", "firefox"]))
}
#[derive(Default)]
pub struct Wall { /** 0 apps, 1 websites, 2 the own network. */ part: usize, cap: Cap, /** A name for a new profile is asked. */ naming: bool, /** The profile goes when it is pressed again. */ sure: Option<String>, state: Option<WallState>, devices: Option<Devices>, /** When each device was there. */ stays: Option<Stays>, /** The history of the devices is shown: one of `SPANS`. */ past: Option<usize>, /** Its hardware address. */ opened: String, /** The device that is looked at. */ one: Option<crate::device::Sheet>, /** What was switched and is not told back yet. */ hopes: HashMap<String, bool>, /** Was added just now, so it stands first. Nothing is searched for it: that would hide all the others. */ added: Option<String>, /** What was searched before goes. */ clear: bool, /** Which kind of app is shown. */ tab: Option<usize> }
impl Wall {
    pub fn show_net(&mut self) { self.part = 2; }
    pub fn show_sites(&mut self) { self.part = 1; }
    /// Two things that count for all apps, and the profiles.
    fn rules(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, state: &WallState) {
        // Small cards beside each other: a switch stands next to what it is for. Those with more in them get two places.
        let t = ui.t; const H: f32 = 78.0; let n = if p.w > 1500.0 { 6 } else if p.w > 820.0 { 3 } else { 2 }; let spans = [1, 1, 1, if self.cap.open.is_some() { 2 } else { 1 }, 2]; let (mut x, mut y) = (0, 0); let mut at = [r(0.0, 0.0, 0.0, 0.0); 5];
        for (i, s) in spans.into_iter().enumerate() { if x + s > n { x = 0; y += 1; } let one = r(p.x, p.y + y as f32 * (H + 10.0), p.w, H).col(x, n, 10.0); at[i] = r(one.x, one.y, one.w * s as f32 + 10.0 * (s as f32 - 1.0), H); x += s; } p.cut_top((y + 1) as f32 * (H + 10.0) + 6.0);
        self.cap.draw(ui, cx, at[3], "", "wall", "Data limit", &state.limits, true);
        let ads = self.hopes.get("\u{3}").copied().unwrap_or(state.ads.is_some()); let busy = self.hopes.contains_key("\u{3}");
        let say = match state.ads { _ if busy => if ads { "Getting the list…".into() } else { "Taking it away…".to_string() }, Some((n, _)) => format!("{} servers lead nowhere. New ones come each week.", count(n as u64)), None => "For every app and browser.".into() };
        let all = [("", "Ask before new apps go online", "Blocked until you allow it.", state.ask), ("\u{1}", "Keep blocking without PcPiper", "Also after you close it.", state.lasts), ("\u{3}", "Block ads and trackers", &say, ads)];
        for (i, (key, name, about, on)) in all.into_iter().enumerate() {
            let c = at[i]; ui.rect(c, t.inner(), t.hair, 9.0); said(ui, r(c.x + 16.0, c.y, c.w - 78.0, c.h), name, about, false);
            let on = self.hopes.get(key).copied().unwrap_or(on); if ui.toggle(id("wall rule", i), c.right() - 16.0, c.mid(), on, if i == 2 { state.ready && !busy } else { state.ready || on }, name) { self.hopes.insert(key.into(), !on); match i {
                0 => cx.ask("wall", if on { "New apps may go online." } else { "New apps now wait for you." }, Request::AskFirst { on: !on }), 1 => cx.ask("wall", if on { "Apps are free again when PcPiper ends." } else { "Blocked apps now stay blocked by themselves." }, Request::Lasting { on: !on }),
                _ => cx.ask("wall", if on { "Ads and trackers may come again." } else { ADS_ON }, Request::Ads { on: !on }) } }
        }
        let c = at[4]; ui.rect(c, t.inner(), t.hair, 9.0); let mut bar = r(c.x + 16.0, c.y, c.w - 28.0, c.h); let key = id("wall profile name", 0);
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
        said(ui, bar, if self.naming { "New profile" } else { "Profiles" }, if self.naming { "Begins with what is blocked now." } else { "Each has its own blocked apps." }, false);
    }
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        match (what, a) {
            ("state", Answer::Reply(Reply::Wall(w))) => { cx.paused = w.paused; self.state = Some(w); let ads = self.hopes.remove("\u{3}").filter(|_| cx.runs("wall", "Ads and trackers may come again.") || cx.runs("wall", ADS_ON)); self.hopes.clear(); if let Some(a) = ads { self.hopes.insert("\u{3}".into(), a); } }
            ("devices", Answer::Reply(Reply::Devices(d))) => { self.hopes.remove("\u{2}"); self.devices = Some(d); } ("find", _) => cx.stale("wall", "devices"),
            ("stays", Answer::Reply(Reply::Stays(s))) => self.stays = Some(s), ("one stays" | "one talks", a @ Answer::Reply(_)) => if let Some(o) = &mut self.one { o.got(what, a); }, ("looked at", Answer::Reply(Reply::Done)) => cx.stale("wall", "devices"), ("stays" | "one stays" | "one talks", _) => {}
            ("add", Answer::Json(v)) => if let Some(t) = v["title"].as_str() { cx.say(format!("{t} is in the list now.")); self.added = Some(v["app"].as_str().unwrap_or("").into()); self.clear = true; cx.stale("shell", "met"); },
            (w, Answer::Bad(e)) => { self.hopes.clear(); if w != "devices" { cx.say(e); } cx.stale("wall", "state"); }
            (w, _) => { if !w.is_empty() { cx.say(w); } cx.stale("wall", "state"); cx.stale("wall", "devices"); }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        ui.panel(at); let mut bar = r(at.x + 18.0, at.y + 10.0, at.w - 36.0, 44.0); if let Some(i) = ui.pick_l("wall part", &mut bar, &["Apps", "Websites", "Own network"], self.part) { self.part = i; }
        let body = r(at.x + 1.0, at.y + 62.0, at.w - 2.0, at.h - 63.0); if self.part == 2 { return self.network(ui, cx, bar, body); }
        cx.every("wall", "state", 3.0, || Job::Ask(Request::Wall)); let Some(state) = self.state.clone() else { return ui.loads(at, "Asking the firewall") }; if self.part == 1 { return self.sites(ui, cx, bar, body, &state); } let t = ui.t;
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
    /// Single domains and single pages.
    fn sites(&mut self, ui: &mut Ui, cx: &mut Cx, bar: R, body: R, state: &WallState) {
        let t = ui.t; let field = id("wall site", 0); let mut bar = bar; let find = ui.find_r(id("wall site find", 0), &mut bar, "Find a website", 260.0);
        ui.flow(id("sites", 0), body, |ui, p| {
            let top = p.y; let mut p = r(p.x + 18.0, p.y + 4.0, p.w - 38.0, 1e6);
            if !state.ready { needs(ui, cx, &mut p, if state.why.is_empty() { "Blocking does not work here." } else { &state.why }); }
            let c = p.cut_top(130.0); p.cut_top(16.0); let c = r(c.x, c.y, c.w.min(620.0), c.h); ui.rect(c, t.inner(), t.hair, 9.0); ui.text(r(c.x + 16.0, c.y + 12.0, c.w - 32.0, 20.0), "Block a domain or a page", 14.0, t.ink, B, AL);
            let mut b = r(c.x + 16.0, c.y + 38.0, c.w - 32.0, 34.0); let text = ui.typed(field); let what = site(&text); let go = ui.press_r(id("site add", 0), &mut b, "Block", "blocked", if state.ready && what.is_ok() { How::Main } else { How::Off }); let text = ui.field(field, b, "example.com or example.com/page", false); let what = if text.trim().is_empty() { None } else { Some(site(&text)) };
            let (say, bad) = match &what { None => ("A domain is blocked for every app, its subdomains stay open. A page is blocked in browsers, the rest of its website stays open.".to_string(), false), Some(Err(e)) => (e.clone(), true), Some(Ok(s)) => (match s.split_once('/') { Some((h, _)) => format!("Browsers refuse every address that begins with {s}. The rest of {h} stays open."), None => match s.strip_prefix("www.") { Some(d) => format!("Only {s} is blocked, for every app. {d} stays open."), None => format!("Only {s} is blocked, for every app. www.{s} and all others stay open.") } }, false) };
            ui.para(r(c.x + 16.0, c.y + 81.0, c.w - 32.0, 40.0), &say, 13.0, if bad { t.fresh } else { t.soft });
            if let Some(Ok(s)) = &what { if (go || ui.enter) && state.ready { if state.sites.iter().any(|x| x.0 == *s) { cx.say(format!("{s} is blocked already.")); } else { cx.ask("wall", if s.contains('/') { format!("{s} is blocked. An open browser needs up to 15 minutes to know it.") } else { format!("{s} is blocked.") }, Request::Site { name: s.clone(), on: true }); } ui.put(field, ""); } }
            let (slow, fox) = behind(cx, state); if slow || fox {
                let c = p.cut_top(60.0); p.cut_top(16.0); let c = r(c.x, c.y, c.w.min(620.0), c.h); ui.rect(c, t.inner(), t.hair2, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 28.0, c.h);
                if slow && ui.press_r(id("policy", 0), &mut b, "Copy address", "copy", How::Plain) { cx.job("", "", Job::Copy("chrome://policy".into())); cx.say("Copied. Paste it in the browser and press \u{201c}Reload policies\u{201d}."); }
                said(ui, b, if slow { "Your open browser does not know it yet" } else { "Firefox does not know it yet" }, if slow { "It will within 15 minutes, or at once at chrome://policy with “Reload policies”." } else { "Close Firefox and open it again." }, false);
            }
            let l: Vec<_> = state.sites.iter().filter(|s| find.is_empty() || s.0.to_lowercase().contains(&find)).collect(); let n = ((p.w + 10.0) / 400.0).floor().max(1.0) as usize; let h = p.cut_top(34.0); ui.title(h, "Blocked", &state.sites.len().to_string());
            if l.is_empty() { let h = ui.para(r(p.x, p.y + 2.0, p.w, 0.0), if find.is_empty() { "Nothing is blocked. The right mouse button on a connection in the Log blocks its domain too." } else { "No blocked website has this name." }, 14.0, t.soft); p.cut_top(h + 12.0); }
            for (i, (name, since)) in l.iter().enumerate() {
                let c = tile(p, i, n); if !ui.seen(c) { continue; } let page = name.contains('/'); ui.rect(c, t.inner(), t.hair, 9.0); ui.rect(r(c.x + 14.0, c.mid() - 16.0, 32.0, 32.0), t.raise, 0, 8.0); ui.sign(if page { "file" } else { "browser" }, c.x + 20.0, c.mid() - 10.0, 20.0, t.ink);
                let mut b = r(c.x + 58.0, c.y, c.w - 70.0, c.h); if ui.press_r(id("site off", name), &mut b, "Allow", "", if state.ready { How::Plain } else { How::Off }) { cx.ask("wall", format!("{name} is open again."), Request::Site { name: name.clone(), on: false }); }
                ui.word(r(b.x, c.y + 11.0, b.w, 20.0), name, 14.0, t.ink); ui.word(r(b.x, c.y + 32.0, b.w, 18.0), &format!("{}, since {}", if page { "This page, in browsers" } else { "This domain, for every app" }, day(*since as f64).split(',').next().unwrap_or("")), 12.0, t.soft); if ui.hit_as(id("site", name), r(c.x, c.y, b.right() - c.x, c.h), 0).over { ui.tip(&[(name.clone(), 0, true)]); }
            }
            p.cut_top(l.len().div_ceil(n) as f32 * (TILE + 10.0) + 8.0); p.y - top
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
        let span = self.past.map_or(SPANS[0].1, |i| SPANS[i].1); cx.every("wall", "stays", 15.0, || Job::Ask(Request::Stays { secs: span, mac: None })); if let Some(i) = ui.pick_r("devices as", &mut bar, &["Devices", "History"], usize::from(self.past.is_some())) { self.past = (i == 1).then_some(0); self.stays = None; cx.stale("wall", "stays"); } let mut opens = None;
        let number = |a: &str| a.split('.').map(|p| p.parse::<u32>().unwrap_or(999)).collect::<Vec<_>>(); let mut all: Vec<&Device> = d.all.iter().collect(); all.sort_by_key(|x| (!x.router, !x.new, number(&x.ip))); let now = cx.now; let (here, gone): (Vec<_>, Vec<_>) = all.into_iter().partition(|x| now - (x.last as f64) < 600.0);
        ui.flow(id("devices", 0), body, |ui, p| {
            let top = p.y; let mut p = r(p.x + 18.0, p.y + 4.0, p.w - 38.0, 1e6); let n = cols(p.w);
            if let Some(k) = self.past { let mut c = p.cut_top(44.0); if let Some(i) = ui.pick_r("devices span", &mut c, &SPANS.map(|s| s.0), k) { self.past = Some(i); self.stays = None; cx.stale("wall", "stays"); } ui.title(c, "When each device was there", &d.all.len().to_string()); match &self.stays { None => ui.loads(p.cut_top(220.0), "Reading the history"), Some(s) => { let l: Vec<&Device> = here.iter().chain(&gone).copied().collect(); let h = p; opens = crate::device::history(ui, &l, s, &mut p, now); if s.all.is_empty() && p.y - h.y < 60.0 { ui.none(p, "Nothing is written down yet. It begins now, as long as PcPiper runs."); p.cut_top(56.0); } } } p.cut_top(14.0); return p.y - top; }
            for w in &d.warns { let c = p.cut_top(60.0); p.cut_top(12.0); ui.rect(c, thin(t.bad, 0.12), t.bad, 9.0); let mut b = r(c.x + 16.0, c.y, c.w - 26.0, c.h); if ui.press_r(id("trust", w), &mut b, "This is fine", "", How::Plain) { cx.ask("wall", "It counts as right from now on.", Request::Trust); } ui.sign("router", b.x, c.mid() - 11.0, 22.0, t.bad); let b = r(b.x + 34.0, b.y, b.w - 34.0, b.h); ui.word(r(b.x, c.y + 10.0, b.w, 20.0), &format!("{w}."), 14.0, t.ink); ui.word(r(b.x, c.y + 31.0, b.w, 19.0), "Until you know why, better do not sign in anywhere on this network.", 13.0, t.soft); }
            let c = p.cut_top(60.0); p.cut_top(16.0); ui.rect(c, t.inner(), t.hair, 9.0); ui.text(r(c.x + 16.0, c.y + 10.0, c.w - 90.0, 20.0), "Watch for copies of your Wi-Fi", 14.0, t.ink, B, AL); let sad = d.wifi && !d.wifi_error.is_empty(); ui.word(r(c.x + 16.0, c.y + 31.0, c.w - 90.0, 19.0), if sad { &d.wifi_error } else { "Your router is always watched. For Wi-Fi, Windows may count this as knowing your location." }, 13.0, if sad { t.fresh } else { t.soft });
            let on = self.hopes.get("\u{2}").copied().unwrap_or(d.wifi); if ui.toggle(id("wifi watch", 0), c.right() - 16.0, c.mid(), on, true, "Watch for copies of your Wi-Fi") { self.hopes.insert("\u{2}".into(), !on); cx.ask("wall", "", Request::WatchWifi { on: !on }); }
            for (name, l) in [("In your network now", &here), ("Not seen lately", &gone)] {
                if l.is_empty() && name.starts_with("Not") { continue; } let h = p.cut_top(34.0); ui.title(h, name, &l.len().to_string()); if l.is_empty() { ui.none(p, if d.me.is_empty() { "This computer is not in a local network now." } else { "No other device so far. Look for devices asks every address of your network." }); p.cut_top(56.0); continue; }
                for (i, x) in l.iter().enumerate() {
                    let c = r(p.x, p.y + (i / n) as f32 * (HIGH + 10.0), p.w, HIGH).col(i % n, n, 10.0); if !ui.seen(c) { continue; } if ui.spot(id("device", &x.mac), c, &crate::device::name(x), 9.0, 0, 0).click { opens = Some(x.mac.clone()); } let over = ui.is_over(id("device", &x.mac)); ui.rect(c, if over { t.raise } else { t.inner() }, if x.new { t.fresh } else { t.hair }, 9.0); ui.rect(r(c.x + 14.0, c.y + 14.0, 34.0, 34.0), t.raise, 0, 8.0); ui.sign(crate::device::sign_of(x), c.x + 21.0, c.y + 21.0, 20.0, t.ink); let title = crate::device::name(x); let random = crate::device::random(&x.mac); let made = [&x.told.maker, &x.told.model].into_iter().find(|s| !s.is_empty() && **s != title); let about = if x.new { "new today".into() } else if let Some(m) = made { m.clone() } else if x.router && title != "Router" { "router".into() } else if random { "random address".into() } else { format!("since {}", day(x.first as f64).split(',').next().unwrap_or("")) };
                    ui.word(r(c.x + 60.0, c.y + 12.0, c.w - 70.0, 20.0), &title, 14.0, t.ink); ui.word(r(c.x + 60.0, c.y + 32.0, c.w - 70.0, 18.0), &format!("{}, {about}", x.ip), 12.0, t.soft);
                    if let Some(s) = &self.stays { crate::device::strip(ui, r(c.x + 14.0, c.low() - 18.0, c.w - 28.0, 6.0), s.to - 86400, s.to, &s.watched, &crate::device::times(s, &x.mac)); } if over { ui.tip(&[(x.mac.clone(), 0, true), (format!("Seen {}", ago(x.last as f64, now)), 0, false), ("The line is its last 24 hours".into(), 0, false)]); }
                }
                p.cut_top(l.len().div_ceil(n) as f32 * (HIGH + 10.0) + 10.0);
            }
            p.y - top
        });
        if let Some(m) = opens { self.one = Some(crate::device::Sheet::new(&m)); self.opened = m; }
        if let Some(x) = d.all.iter().find(|x| x.mac == self.opened) { if let Some(o) = &mut self.one { if o.draw(ui, cx, x) { self.one = None; } } }
    }
    /// Opens one device, for pictures.
    pub fn show_one(&mut self) { self.part = 2; if let Some(x) = self.devices.as_ref().and_then(|d| d.all.get(1)) { self.opened = x.mac.clone(); self.one = Some(crate::device::Sheet::new(&x.mac)); } }
    pub fn show_past(&mut self) { self.part = 2; self.past = Some(1); self.stays = None; }
}
const HIGH: f32 = 84.0;
const SPANS: [(&str, i64); 3] = [("24 hours", 86400), ("Week", 7 * 86400), ("Month", 30 * 86400)];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_added_app_hides_no_other() {
        let l = || ["a", "b", "c"].map(|n| Some1 { app: n.into(), title: n.into(), ..Default::default() }).to_vec(); let names = |l: Vec<Some1>| l.into_iter().map(|a| a.app).collect::<String>();
        assert_eq!(names(front(l(), Some("c"))), "cab"); assert_eq!(names(front(l(), None)), "abc"); assert_eq!(names(front(l(), Some("gone"))), "abc");
    }
}
