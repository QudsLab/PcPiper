// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The cards of the settings: what PcPiper does, where it is, AI access, the account, and new versions of it.
use crate::{kit::*, scene::*, shell::{Answer, Cx, Job}, text::*, world};
use serde_json::{json, Value};
use whoisthere_model::*;

/// A name with a line below it, and `room` for what is set at its right end.
pub fn row(ui: &mut Ui, p: &mut R, name: &str, about: &str, can: bool, room: f32) -> R { let t = ui.t; let c = p.cut_top(58.0); ui.line(c.x, c.y, c.w); let w = c.w - room - 12.0; ui.word(r(c.x, c.y + 9.0, w, 20.0), name, 14.0, if can { t.ink } else { t.soft }); ui.word(r(c.x, c.y + 30.0, w, 18.0), about, 12.5, t.soft); c }
pub fn head(ui: &mut Ui, p: &mut R, sign: &str, text: &str) -> R { let t = ui.t; let mut c = p.cut_top(42.0); ui.sign(sign, c.x, c.y + 5.0, 20.0, t.rx); c.h = 30.0; ui.text(r(c.x + 32.0, c.y, c.w - 32.0, 30.0), text, 17.0, t.ink, B, AL); c }
/// A panel that is as high as what is in it. Gives back how high it is.
pub fn card(ui: &mut Ui, key: &str, x: f32, y: f32, w: f32, f: impl FnOnce(&mut Ui, &mut R)) -> f32 {
    let key = id("card", key); let h = ui.tall(key, 240.0); ui.panel(r(x, y, w, h)); let mut p = r(x + 22.0, y + 17.0, w - 44.0, 1e6); f(ui, &mut p); let h = (p.y - y + 16.0).ceil(); ui.set_tall(key, h); h
}

/// Programs with an AI may ask what this one knows.
#[derive(Default)]
pub struct Ai { v: Value }
impl Ai {
    pub fn got(&mut self, cx: &mut Cx, a: Answer) { match a { Answer::Json(v) => self.v = v, Answer::Bad(e) => cx.say(e), _ => {} } }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        cx.every("ai", "state", 2.0, || Job::Ai(Value::Null)); ui.again(1.0); let t = ui.t; let v = self.v.clone(); let on = v["on"] == true;
        head(ui, p, "ai", "AI access"); let h = ui.para(r(p.x, p.y, p.w, 0.0), "Claude, Codex, Cursor and others can ask PcPiper what makes your computer slow. What they may do is up to you, and only programs on this computer get in.", 13.0, t.soft); p.cut_top(h + 10.0);
        for (i, (name, about, now, key, can)) in [("Let AI programs ask", "With a key that only you have.", on, "on", true), ("They may see the network", "Which app talked to which server, and why.", v["network"] == true, "network", on), ("They may change things", "Block an app, keep packets, performance mode. Never delete anything.", v["acts"] == true, "acts", on)].into_iter().enumerate() { let c = row(ui, p, name, about, can, 50.0); if ui.toggle(id("ai set", i), c.right(), c.mid(), now, can, name) { self.v[key] = json!(!now); cx.job("ai", "set", Job::Ai(json!({ key: !now }))); } }
        if !on { return; }
        let (port, key, exe) = (v["port"].as_u64().unwrap_or(0), v["key"].as_str().unwrap_or("").to_string(), v["exe"].as_str().unwrap_or("").to_string());
        for (i, (name, about, text)) in [("Claude Code", "One line for the terminal", format!("claude mcp add --transport http pcpiper http://127.0.0.1:{port}/mcp --header \"Authorization: Bearer {key}\"")), ("Other AI programs", "The part for their MCP settings", serde_json::to_string_pretty(&json!({ "mcpServers": { "pcpiper": { "command": exe, "args": ["mcp"] } } })).unwrap_or_default()), ("Your own programs", "The same as a plain local API", format!("curl -H \"Authorization: Bearer {key}\" http://127.0.0.1:{port}/api/now"))].into_iter().enumerate() {
            let mut c = row(ui, p, name, about, true, 90.0); if ui.press_r(id("ai copy", i), &mut c, "Copy", "copy", How::Plain) { cx.job("", "", Job::Copy(text)); cx.say(if i == 1 { "Copied." } else { "Copied. It has the key in it, so keep it to yourself." }); }
        }
        let n = v["count"].as_u64().unwrap_or(0); let last = v["last"].as_i64().unwrap_or(0); let says = if n == 0 { "Nobody asked yet.".to_string() } else { format!("Asked {n} times, last {}: {}", ago(last as f64, cx.now), v["what"].as_str().unwrap_or("")) };
        let mut c = row(ui, p, "The key", &says, true, 100.0); if ui.press_r(id("ai renew", 0), &mut c, "New key", "", How::Plain) { cx.job("ai", "set", Job::Ai(json!("renew"))); }
    }
}

/// Whoever signs in on the website comes back through a link, for which the server gives this program a key. With it the services of the server are on, without one this is a guest.
#[derive(Default)]
pub struct Account { v: Value, bad: String, asks: bool, /** The code, for whoever signs in on another computer. */ code: bool }
impl Account {
    pub fn got(&mut self, _: &mut Cx, a: Answer) { self.asks = false; match a { Answer::Json(v) => { self.bad.clear(); self.v = v; } Answer::Bad(e) => self.bad = e, _ => {} } }
    fn does(&mut self, cx: &mut Cx, v: Value) { self.asks = true; self.bad.clear(); cx.job("account", "does", Job::Tool(json!({ "account": v }))); }
    /// The words on the button at the top of the window: the offer of an account, or whose it is. None: not known yet.
    pub fn button(&self, cx: &mut Cx, name: &str) -> Option<String> { cx.every("account", "state", 5.0, || Job::Tool(json!({ "account": null }))); if self.v["linked"] == false { return Some("Sign up".into()); } self.linked().then(|| { let n = if name.is_empty() { "Profile" } else { name }; if n.chars().count() > 18 { n.chars().take(17).collect::<String>() + "…" } else { n.into() } }) }
    pub fn linked(&self) -> bool { self.v["linked"] == true }
    pub fn begin(&mut self, cx: &mut Cx) { if self.v["waits"] != true && self.v["offer"].is_null() && !self.asks { self.code = false; self.does(cx, json!({ "link": "My computer" })); } }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, tips: &mut crate::tips::Tips) {
        let v = self.v.clone(); let waits = v["waits"] == true; cx.every("account", "state", if waits || v["checks"] == true { 1.0 } else { 5.0 }, || Job::Tool(json!({ "account": null }))); if waits { ui.again(0.5); }
        let t = ui.t; let linked = v["linked"] == true; let site = v["site"].as_str().unwrap_or("pcpiper.qudslab.com").to_string(); let mut c = head(ui, p, "account", if tips.name.is_empty() { "Your profile" } else { &tips.name });
        if linked { if ui.press_r(id("account out", 0), &mut c, "Sign out", "", How::Plain) { self.does(cx, json!("out")); } } else if !waits && ui.press_r(id("account in", 0), &mut c, if self.asks { "Asking the server…" } else { "Sign up or in" }, "open", if self.asks { How::Off } else { How::Main }) { self.does(cx, json!({ "link": "My computer" })); }
        let h = ui.para(r(p.x, p.y + 4.0, p.w, 0.0), &if linked { format!("{site} knows this computer as “{}”.", v["name"].as_str().unwrap_or("")) } else { "A free account gives you more:".into() }, 13.0, t.soft); p.cut_top(h + 12.0);
        if waits {
            let c = p.cut_top(64.0); ui.rect(c, t.inner(), t.hair2, 10.0); ui.waits(c.x + 30.0, c.mid(), 24.0); ui.text(r(c.x + 56.0, c.y + 11.0, c.w - 70.0, 21.0), "Go on in your browser", 14.5, t.ink, B, AL); ui.word(r(c.x + 56.0, c.y + 33.0, c.w - 70.0, 18.0), "PcPiper signs in by itself when you are done there.", 13.0, t.soft);
            if self.code { let c = p.cut_top(58.0); ui.text(r(c.x + 2.0, c.y + 10.0, c.w, 44.0), v["code"].as_str().unwrap_or(""), 28.0, t.ink, N, AL); }
            p.cut_top(10.0); let mut c = p.cut_top(42.0); if ui.press_l(id("account open", 0), &mut c, "Open the website", "open", How::Main) { self.does(cx, json!("open")); } if ui.press_l(id("account leave", 0), &mut c, "Cancel", "", How::Plain) { self.does(cx, json!("leave")); } if !self.code && ui.link(id("account code", 0), c.x + 4.0, c.mid() - 10.0, "Asked for a code?") { self.code = true; }
        }
        if v["checks"] == true { ui.word(p.cut_top(30.0), "Checking the link from the website…", 13.0, t.soft); ui.again(0.3); }
        if let Some(who) = v["offer"].as_str() {
            let c = p.cut_top(92.0); ui.rect(c, t.inner(), t.soft, 10.0); ui.text(r(c.x + 14.0, c.y + 8.0, c.w - 28.0, 22.0), &format!("Sign in as {who}?"), 14.5, t.ink, B, AL); ui.word(r(c.x + 14.0, c.y + 29.0, c.w - 28.0, 18.0), &format!("{site} asks for this. Say yes only when it was you."), 12.5, t.soft);
            let mut b = r(c.x + 14.0, c.y + 50.0, c.w - 28.0, 36.0); if ui.press_l(id("account yes", 0), &mut b, "Yes, it is me", "", How::Main) { self.does(cx, json!("yes")); } if ui.press_l(id("account no", 0), &mut b, "No", "", How::Plain) { self.does(cx, json!("no")); } p.cut_top(6.0);
        }
        for (sign, name, about, ready) in [("vpn", "Free VPN servers, already tested", "Ready on the VPN page, no searching.", true), ("ai", "Ask your PC from anywhere", "Through your AI app, encrypted from end to end.", false)] {
            let c = p.cut_top(50.0); ui.line(c.x, c.y, c.w); ui.sign(sign, c.x + 1.0, c.mid() - 8.0, 16.0, t.soft); ui.word(r(c.x + 32.0, c.y + 6.0, c.w - 90.0, 20.0), name, 13.5, t.ink); ui.word(r(c.x + 32.0, c.y + 26.0, c.w - 90.0, 18.0), about, 12.0, t.soft);
            // Before that nothing is on or off: these begin with the account.
            if !ready || linked { let b = r(c.right() - 56.0, c.mid() - 11.0, 56.0, 22.0); ui.rect(b, if ready { t.fill() } else { 0 }, if ready { 0 } else { t.hair2 }, 11.0); ui.text(b, if ready { "Active" } else { "Soon" }, 12.0, if ready { t.on_fill() } else { t.soft }, B, AC); }
        }
        tips.row(ui, cx, p);
        let e = if self.bad.is_empty() { v["error"].as_str().unwrap_or("").to_string() } else { self.bad.clone() }; if !e.is_empty() { p.cut_top(8.0); let h = ui.para(r(p.x, p.y, p.w, 0.0), &e, 13.0, t.bad); p.cut_top(h); }
    }
}

/// The profile and the light, which stand in the corner of the window at other times. True: the profile is wanted.
pub fn own(ui: &mut Ui, cx: &mut Cx, p: &mut R, account: &mut Account, name: &str) -> bool {
    head(ui, p, "account", "You"); let linked = account.linked(); let mut c = row(ui, p, if name.is_empty() { "Your profile" } else { name }, if linked { "You are signed in." } else { "An account is free, and takes a minute." }, true, 90.0); let go = ui.press_r(id("own profile", 0), &mut c, if linked { "Open" } else { "Sign up" }, "", How::Plain); if go && !linked { account.begin(cx); }
    let on = cx.look.is_dark; let c = row(ui, p, "Dark", "More colours are on the page Theme.", true, 50.0); if ui.toggle(id("own dark", 0), c.right(), c.mid(), on, true, "Dark") { cx.look.is_dark = !on; cx.save("look", &cx.look.json()); cx.wins.push(crate::shell::Win::Look); } go
}

/// New versions of the program itself.
#[derive(Default)]
pub struct Update { pub v: Value, /** Asked just now, and says what came of it. */ asks: bool, /** The button was pressed. */ goes: bool, /** The new version that was already said. */ told: Option<String>, /** New versions wait for a button. */ pub off: bool }
impl Update {
    pub fn got(&mut self, cx: &mut Cx, what: &str, a: Answer) {
        match a { Answer::Json(v) => self.v = v, Answer::Bad(e) => { cx.say(e); } _ => {} }
        if what == "check" { self.asks = false; if self.there().is_none() { let e = self.v["error"].as_str().unwrap_or(""); cx.say(if e.is_empty() { format!("PcPiper {} is the newest version.", self.mine()) } else { e.into() }); } }
    }
    pub fn mine(&self) -> &str { self.v["mine"].as_str().unwrap_or(env!("CARGO_PKG_VERSION")) }
    /// The version that waits.
    pub fn there(&self) -> Option<String> { self.v["new"].as_str().map(String::from) }
    pub fn phase(&self) -> &str { self.v["phase"].as_str().unwrap_or("") }
    pub fn every(&self, ui: &mut Ui, cx: &mut Cx) { let busy = !self.phase().is_empty(); cx.every("update", "state", if busy { 0.3 } else if self.there().is_none() { 2.0 } else { 10.0 }, || Job::Tool(json!({ "update": null }))); if busy { ui.again(0.1); } }
    pub fn check(&mut self, cx: &mut Cx) { if !std::mem::replace(&mut self.asks, true) { cx.job("update", "check", Job::Tool(json!({ "update": "check" }))); } }
    pub fn go(&mut self, cx: &mut Cx) { self.goes = true; self.v["phase"] = json!("get"); cx.job("update", "go", Job::Tool(json!({ "update": "go" }))); }
    /// A new version is said once by itself, as soon as it is known; after that the button stays.
    pub fn news(&mut self) -> bool { let new = self.there(); if new.is_none() || new == self.told || !self.phase().is_empty() { return false; } self.told = new; true }
    pub fn card(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) -> bool {
        let t = ui.t; let mut out = false; let new = self.there(); let mut c = head(ui, p, "update", &format!("PcPiper {}", self.mine()));
        if new.is_some() { if ui.press_r(id("set update", 0), &mut c, "See what is new", "", How::Main) { out = true; } } else if ui.press_r(id("set check", 0), &mut c, if self.asks { "Looking…" } else { "Look now" }, "", if self.asks { How::Off } else { How::Plain }) { self.check(cx); }
        ui.word(p.cut_top(22.0), &match new { Some(n) if self.v["alone"] == true && !self.off => format!("Version {n} installs when you close the window. Or take it now."), Some(n) => format!("Version {n} is ready{}.", if cfg!(windows) { "" } else { " on its page" }), None if self.v["asked"] == true => "You have the newest version.".into(), None => "Your history and settings stay with each update.".into() }, 13.0, t.soft); p.cut_top(8.0);
        // Elsewhere a package belongs to the system, which PcPiper cannot do itself.
        if cfg!(windows) { let on = !self.off; let c = row(ui, p, "Update automatically", "New versions install quietly. Your history and settings stay.", true, 50.0); if ui.toggle(id("set alone", 0), c.right(), c.mid(), on, true, "Update automatically") { self.off = on; cx.save("autoUpdate", &json!(!on)); } }
        ui.line(p.x, p.y, p.w); p.cut_top(8.0); ui.word(p.cut_top(22.0), "© 2026 QudsLab. Free and open under the GPL-3.0, without warranty.", 12.5, t.faint);
        let c = p.cut_top(28.0); if ui.link(id("license", 0), c.x, c.y + 3.0, "License and source code") { cx.job("tips", "license", Job::Tool(json!({ "account": "license" }))); } out
    }
    /// What is new in it, and how far it is. When this version is not safe any more, that comes first.
    pub fn sheet(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) -> f32 {
        let t = ui.t; let mut p = at.inset(22.0, 18.0); p.h = 1e6; let new = self.there().unwrap_or_default(); let unsafe_now = self.v["security"] == true;
        if unsafe_now {
            let c = p.cut_top(32.0); ui.sign("shield", c.x, c.y + 2.0, 24.0, t.bad); ui.text(r(c.x + 36.0, c.y, c.w - 36.0, 28.0), "Security update", 18.0, t.bad, B, AL); let mine = self.mine();
            let say = if self.v["all"] == true { format!("PcPiper {mine} and every version before it have a security problem.") } else { format!("PcPiper {mine} has a security problem.") }; let h = ui.para(r(p.x, p.y, p.w, 0.0), &say, 14.0, t.ink); p.cut_top(h + 4.0);
            let why = self.v["reason"].as_str().unwrap_or(""); if !why.is_empty() { let h = ui.para(r(p.x, p.y, p.w, 0.0), why, 13.5, t.soft); p.cut_top(h + 4.0); } let h = ui.para(r(p.x, p.y, p.w, 0.0), &format!("PcPiper {new} fixes it."), 13.5, t.soft); p.cut_top(h + 12.0); ui.line(p.x, p.y, p.w); p.cut_top(14.0);
        }
        let c = p.cut_top(34.0); if !unsafe_now { ui.logo(c.x - 5.0, c.y - 9.0, 44.0); } ui.text(r(c.x + if unsafe_now { 0.0 } else { 42.0 }, c.y, c.w - 42.0, 30.0), &format!("What is new in PcPiper {new}"), if unsafe_now { 15.0 } else { 18.0 }, t.ink, B, AL); p.cut_top(4.0);
        // All of the notes, as many as there are. A long list moves in its own place, so the button below stays in sight.
        let notes: Vec<String> = self.v["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(String::from)).collect(); let key = id("update notes", 0); let tall = ui.tall(key, 160.0); let view = tall.min((ui.size.1 - 390.0).clamp(80.0, 380.0)); let c = p.cut_top(view); let mut now = 0.0;
        ui.scroll(id("update list", 0), r(c.x, c.y, c.w + 10.0, c.h), tall, |ui, q| { let mut q = r(q.x, q.y, c.w - 6.0, 1e6); let y = q.y; for n in &notes { if let Some(h) = n.strip_prefix("# ") { if q.y > y { q.cut_top(8.0); } ui.text(q.cut_top(24.0), h, 13.0, t.soft, B, AL); continue; } ui.dot(q.x + 4.0, q.y + 10.0, 5.0, t.rx); let h = ui.para(r(q.x + 18.0, q.y, q.w - 18.0, 0.0), n, 13.5, t.body); q.cut_top(h + 6.0); } now = q.y - y; }); if (now - tall).abs() > 0.5 { ui.set_tall(key, now); }
        p.cut_top(12.0); let phase = self.phase().to_string(); let e = self.v["error"].as_str().unwrap_or("").to_string(); let part = self.v["part"].as_f64().unwrap_or(0.0);
        if !e.is_empty() { self.goes = false; }
        if phase.is_empty() && e.is_empty() && !self.goes {
            let mut c = p.cut_top(36.0); if ui.press_l(id("update now", 0), &mut c, if unsafe_now { "Install the fix now" } else { "Update now" }, "", How::Main) { self.go(cx); } ui.word(c, "Your history and settings stay.", 12.5, t.soft);
            if self.v["soon"] == true || (unsafe_now || self.v["must"] == true) && self.v["alone"] == true && !self.off { p.cut_top(4.0); ui.word(p.cut_top(20.0), "It also installs by itself in a few minutes.", 12.5, t.soft); }
        }
        else if phase.is_empty() && !e.is_empty() { let h = ui.para(r(p.x, p.y, p.w, 0.0), &e, 13.0, t.bad); p.cut_top(h + 10.0); let mut c = p.cut_top(34.0); if ui.press_l(id("update again", 0), &mut c, "Try again", "", How::Main) { self.go(cx); } }
        else {
            let done = phase == "wait" && part >= 0.98; let c = p.cut_top(20.0); ui.word(c, match phase.as_str() { _ if cfg!(unix) => "Opening the page of the new version…", "check" => "Checking the file…", "swap" => "Starting the new version…", _ if done => "Starting the new version…", _ => "Fetching it from GitHub…" }, 13.0, t.soft); ui.num(c, &percent(part * 100.0), 13.0, t.ink); p.cut_top(6.0); ui.meter(p.cut_top(6.0), part, t.rx); p.cut_top(10.0);
            ui.word(p.cut_top(18.0), if cfg!(windows) { "It starts again by itself. Your history and settings stay." } else { "Install it over this one. Your history and settings stay." }, 12.5, t.faint);
        }
        if unsafe_now || !e.is_empty() { p.cut_top(12.0); ui.line(p.x, p.y, p.w); p.cut_top(8.0); let c = p.cut_top(20.0); let say = "Uneasy about it? Ask us anything:"; let w = wide(say, 12.5, W); ui.word(c, say, 12.5, t.soft); if ui.link(id("ask us", 0), c.x + w + 6.0, c.y, MAIL) { cx.job("", "", Job::Copy(MAIL.into())); cx.say("Copied."); } }
        p.y - at.y + 16.0
    }
}
/// Where people ask.
const MAIL: &str = "QudsLab@proton.me";

/// What is set once and then forgotten.
#[derive(Default)]
pub struct General { rec: Recording, /** Seconds for each kept sample, 0 is two a second, and for how many days. */ pub secs: i64, pub days: i64, /** Fewer days of samples or minutes of packets are wanted, but the older ones would go. */ less: Option<(bool, i64)>, /** It goes on beside the clock when its windows are closed. */ tray: bool, /** Turned off under "Startup apps" of Windows itself. */ denied: bool, /** Counting on without the window, and starting with Windows. */ pub stays: [bool; 2], /** Days of history; 0 is for ever. */ pub keeps: i64, /** Fewer days are wanted, but the older ones would go. */ fewer: Option<i64>, /** What it asks the internet is shown. */ tells: bool }
/// How long the history stays. The person decides, and nothing goes by itself.
const KEEPS: [(i64, &str); 4] = [(30, "30 days"), (90, "90 days"), (365, "1 year"), (0, "Always")];
/// How long samples and packets stay, in minutes: one step after the other, up to a year.
const LONG: [(i64, &str); 16] = [(30, "30 min"), (60, "1 hour"), (180, "3 hours"), (720, "12 hours"), (1440, "1 day"), (2880, "2 days"), (4320, "3 days"), (10080, "7 days"), (20160, "14 days"), (43200, "30 days"), (86400, "60 days"), (129600, "90 days"), (172800, "120 days"), (259200, "180 days"), (388800, "270 days"), (525600, "1 year")];
const ROOMS: [u32; 9] = [1, 2, 5, 10, 20, 50, 100, 200, 500];
const RATES: [(i64, &str); 4] = [(0, "2 a second"), (1, "1 a second"), (5, "Every 5 s"), (30, "Every 30 s")];
/// The next one in a list, never past its ends.
fn step(l: &[i64], now: i64, by: i32) -> i64 { if by > 0 { l.iter().copied().find(|x| *x > now).unwrap_or(now) } else { l.iter().rev().copied().find(|x| *x < now).unwrap_or(now) } }
fn long(m: i64) -> String { LONG.iter().find(|l| l.0 == m).map_or_else(|| format!("{} days", m / 1440), |l| l.1.into()) }
const FROM: &str = if cfg!(windows) { "From Windows" } else { "From the system" };
const HOMES: [&str; 3] = [FROM, "Chosen", "Hidden"];
/// `UTC+06:00`
pub fn zone_name(z: i64) -> String { format!("UTC{}{:02}:{:02}", if z < 0 { "−" } else { "+" }, z.abs() / 3600, z.abs() / 60 % 60) }
impl General {
    pub fn got(&mut self, a: Answer) { match a { Answer::Reply(Reply::Record(s)) => self.rec = s, Answer::Json(v) if v["stays"].is_boolean() => { self.tray = v["stays"] == true; self.denied = v["denied"] == true; } _ => {} } }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R, report: &mut crate::report::Report, tips: &mut crate::tips::Tips) {
        head(ui, p, "settings", "General");
        // The installer has made it possible; without it there is nothing to choose.
        if cfg!(windows) { for (i, (key, name, about)) in [("background", "Run in the background", "It goes on counting when the window is closed."), ("startup", "Start with Windows", "Without a window, as soon as you sign in.")].into_iter().enumerate() {
            let can = i == 0 || self.stays[0]; let on = self.stays[i] && can && !(i == 1 && self.denied); let c = row(ui, p, name, about, can, 50.0); if ui.toggle(id("set stays", i), c.right(), c.mid(), on, can, name) { self.stays[i] = !on; if i == 1 { self.denied = false; } cx.save(key, &json!(!on)); cx.job("general", "tray", Job::Tool(json!({ "tray": { "startup": self.stays[0] && self.stays[1] } }))); }
        } }
        if cfg!(windows) { cx.every("general", "tray", 5.0, || Job::Tool(json!({ "tray": null }))); let on = self.tray; let c = row(ui, p, "Stay beside the clock", "For the light of your screens, also after a new start of Windows.", true, 50.0); if ui.toggle(id("set tray", 0), c.right(), c.mid(), on, true, "Stay beside the clock") { self.tray = !on; cx.job("general", "tray", Job::Tool(json!({ "tray": { "stays": !on } }))); } }
        if cfg!(windows) && !cx.counted() && cx.shot.is_some() { let mut c = row(ui, p, "Administrator access", "Shows how much each app sends and receives.", true, 90.0); if ui.press_r(id("set admin", 0), &mut c, "Allow", "", How::Main) { cx.count(); } }
        {
            const MODES: [(&str, &str); 3] = [("auto", "Automatic"), ("on", "On"), ("off", "Off")]; let names = MODES.map(|m| m.1); let now = MODES.iter().position(|m| m.0 == cx.saving).unwrap_or(0); let about = match (now, cx.light()) { (0, true) => "On, because it suits this computer.", (0, false) => "Your computer does not need it.", (1, _) => "Plain background, calm logo, less work for the processor.", _ => "The full look, always." };
            let mut c = row(ui, p, "Performance mode", about, true, Ui::pick_width(&names)); if let Some(i) = ui.pick_r("set saving", &mut c, &names, now) { cx.saving = MODES[i].0.into(); cx.save("savingBy", &json!("person")); cx.save("saving", &json!(MODES[i].0)); cx.stale("tips", "advice"); }
        }
        let data = cx.here.2.clone(); let mut c = row(ui, p, "Its folder", if data.is_empty() { "Everything it writes down" } else { &data }, true, 100.0); if !data.is_empty() && ui.press_r(id("set folder", 0), &mut c, "Open", "folder", How::Plain) { crate::menu::quiet(cx, Job::Show(data)); }
        let c = row(ui, p, "Error reports", "Helps us fix what broke. No names, folders or addresses.", true, 50.0); if ui.toggle(id("set errors", 0), c.right(), c.mid(), report.auto, true, "Error reports") { let on = !report.auto; report.set_auto(cx, on); }
        let c = row(ui, p, "Daily security update", "Checks for important fixes. Sends version and system.", true, 50.0); if ui.toggle(id("set hello", 0), c.right(), c.mid(), tips.hello, true, "Daily security update") { tips.hello = !tips.hello; cx.save("hello", &json!(tips.hello)); }
        let c = row(ui, p, crate::tips::EXTRA.0, crate::tips::EXTRA.1, true, 50.0); tips.share(ui, cx, c);
    }
    /// What stays on the disk, how fine, and for how long.
    pub fn storage(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        cx.every("general", "record", 3.0, || Job::Ask(Request::Record { on: None, minutes: None, clear: false })); head(ui, p, "disk", "What is kept");
        {
            let names = KEEPS.map(|k| k.1); let shown = self.fewer.unwrap_or(self.keeps); let now = KEEPS.iter().position(|k| k.0 == shown).unwrap_or(3); let mut c = row(ui, p, "Keep the history", if self.keeps == 0 { "Nothing is deleted by itself." } else { "Older days are deleted." }, true, Ui::pick_width(&names)); let far = |d: i64| if d == 0 { i64::MAX } else { d };
            if let Some(i) = ui.pick_r("set history", &mut c, &names, now) { let to = KEEPS[i].0; if far(to) < far(self.keeps) { self.fewer = Some(to); } else { self.fewer = None; if to != self.keeps { self.keeps = to; cx.save("keepDays", &json!(to)); } } }
            if let Some(to) = self.fewer { let mut c = p.cut_top(44.0); ui.word(r(c.x, c.y, c.w - 220.0, 34.0), &format!("Delete everything older than {}?", KEEPS.iter().find(|k| k.0 == to).map_or("", |k| k.1)), 13.0, ui.t.ink); c.h = 34.0; if ui.press_r(id("history yes", 0), &mut c, "Delete", "", How::Red) { self.keeps = to; self.fewer = None; cx.save("keepDays", &json!(to)); } if ui.press_r(id("history no", 0), &mut c, "Cancel", "", How::Plain) { self.fewer = None; } }
        }
        let rates = RATES.map(|r| r.1); let mut c = row(ui, p, "Detail", "How often a number is saved.", true, Ui::pick_width(&rates));
        if let Some(i) = ui.pick_r("set rate", &mut c, &rates, RATES.iter().position(|r| r.0 == self.secs).unwrap_or(9)) { self.secs = RATES[i].0; cx.save("sampleSecs", &json!(self.secs)); cx.stale("tips", "advice"); }
        let all: Vec<i64> = LONG.iter().map(|l| l.0).collect(); let days = if self.days < 1 { 2 } else { self.days }; let size = days as f64 * 86400.0 * 32.0 / if self.secs < 1 { 0.5 } else { self.secs as f64 };
        let c = row(ui, p, "Full detail stays for", &format!("Up to {} on your disk. Older days stay as averages.", bytes(size)), true, 118.0);
        let by = ui.steps("set samples", c.right(), c.mid(), &long(self.less.filter(|l| !l.0).map_or(days * 1440, |l| l.1))); if by != 0 { let now = self.less.filter(|l| !l.0).map_or(days * 1440, |l| l.1); let to = step(&all[4..], now, by); if to < days * 1440 { self.less = Some((false, to)); } else { self.less = None; self.days = to / 1440; cx.save("sampleDays", &json!(self.days)); cx.stale("tips", "advice"); } }
        if self.less.is_some_and(|l| !l.0) { self.sure(ui, cx, p); }
        if !crate::shell::there(crate::shell::PACKETS) { return; }
        let on = self.rec.on; let c = row(ui, p, "Keep packets", "To look into them later.", true, 50.0); if ui.toggle(id("set keep", 0), c.right(), c.mid(), on, cx.counted() || on, "Keep packets") { self.rec.on = !on; cx.ask("general", "record", Request::Record { on: Some(!on), minutes: None, clear: false }); cx.stale("tips", "advice"); }
        let kept = self.rec.minutes.max(5) as i64; let shown = self.less.filter(|l| l.0).map_or(kept, |l| l.1); let c = row(ui, p, "Packets stay for", "Then they are deleted.", true, 118.0); let by = ui.steps("set minutes", c.right(), c.mid(), &long(shown));
        if by != 0 { let to = step(&all, shown, by); if to < kept { self.less = Some((true, to)); } else { self.less = None; self.rec.minutes = to as u32; cx.ask("general", "record", Request::Record { on: None, minutes: Some(to as u32), clear: false }); cx.stale("tips", "advice"); } }
        if self.less.is_some_and(|l| l.0) { self.sure(ui, cx, p); }
        let room = self.rec.room.max(1); let c = row(ui, p, "Room for packets", "When it is full the oldest go first.", true, 118.0); let by = ui.steps("set room", c.right(), c.mid(), &format!("{room} GB")); if by != 0 { let to = step(&ROOMS.map(|r| r as i64), room as i64, by) as u32; self.rec.room = to; cx.ask("general", "record", Request::RecordRoom { room: Some(to), short: None }); cx.stale("tips", "advice"); }
        let short = self.rec.short; let c = row(ui, p, "Save space on packets", "Keeps the first part of each: who, when and how much.", true, 50.0); if ui.toggle(id("set short", 0), c.right(), c.mid(), short, true, "Save space on packets") { self.rec.short = !short; cx.ask("general", "record", Request::RecordRoom { room: None, short: Some(!short) }); }
    }
    /// Less time deletes something, so it is asked once.
    fn sure(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let Some((packets, to)) = self.less else { return }; let mut c = p.cut_top(44.0); ui.word(r(c.x, c.y, c.w - 220.0, 34.0), &format!("Delete {} older than {}?", if packets { "packets" } else { "details" }, long(to)), 13.0, ui.t.ink); c.h = 34.0;
        if ui.press_r(id("less yes", 0), &mut c, "Delete", "", How::Red) { self.less = None; if packets { self.rec.minutes = to as u32; cx.ask("general", "record", Request::Record { on: None, minutes: Some(to as u32), clear: false }); } else { self.days = to / 1440; cx.save("sampleDays", &json!(self.days)); } } if ui.press_r(id("less no", 0), &mut c, "Cancel", "", How::Plain) { self.less = None; }
    }
    /// Where the lines of the map begin, and which clock is shown.
    pub fn place(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; head(ui, p, "map", "Where you are"); let now = match cx.home.as_deref() { None => 0, Some("") => 2, _ => 1 }; let name = match cx.home() { "" => "The lines of the map come from its lower edge.".into(), c => format!("The lines of the map begin in {}.", name_of(c)) };
        let mut c = row(ui, p, "Your place on the map", &name, true, Ui::pick_width(&HOMES)); if let Some(i) = ui.pick_r("set home", &mut c, &HOMES, now) { let to = match i { 0 => None, 1 => Some(cx.here.1.clone()).filter(|c| !c.is_empty()).or(Some("US".into())), _ => Some(String::new()) }; cx.set_home(to); }
        if now == 1 {
            let key = id("set land", 0); let c = p.cut_top(44.0); let q = ui.field(key, r(c.x, c.y + 3.0, 200.0, 34.0), "Another country", false).trim().to_lowercase(); let mut x = c.x + 210.0;
            if q.is_empty() { ui.place(cx.home(), x, c.y + 20.0, 22.0); ui.word(r(x + 32.0, c.y + 3.0, 240.0, 34.0), name_of(cx.home()), 13.5, t.ink); }
            else { let mut l: Vec<&str> = world::lands().iter().map(|l| l.code).filter(|c| name_of(c).to_lowercase().contains(&q)).collect(); l.sort_by_key(|c| !name_of(c).to_lowercase().starts_with(&q)); let mut pick = None; if l.is_empty() { ui.word(r(x, c.y + 3.0, 200.0, 34.0), "No country has this name.", 13.0, t.soft); }
                for k in l { let w = wide(name_of(k), 13.0, W) + 46.0; if x + w > c.right() { break; } let b = r(x, c.y + 4.0, w, 32.0); ui.rect(b, 0, t.hair2, 8.0); if ui.spot(id("set land", k), b, name_of(k), 8.0, 0, t.raise).click { pick = Some(k); } ui.place(k, b.x + 9.0, b.mid(), 20.0); ui.word(r(b.x + 36.0, b.y, b.w, b.h), name_of(k), 13.0, t.ink); x += w + 7.0; } if let Some(k) = pick { ui.put(key, ""); cx.set_home(Some(k.into())); } }
        }
        let own = cx.zone.is_some(); let room = Ui::pick_width(&[FROM, "Own"]) + if own { 128.0 } else { 0.0 }; let mut c = row(ui, p, "Clock", &format!("All times are shown in {}.", zone_name(zone())), true, room);
        if let Some(i) = ui.pick_r("set zone", &mut c, &[FROM, "Own"], own as usize) { cx.set_zone(if i == 0 { None } else { Some(zone()) }); } if own { let by = ui.steps("set zone by", c.right(), c.mid(), &zone_name(zone())[3..]); if by != 0 { cx.set_zone(Some((zone() + by as i64 * 1800).clamp(-43200, 50400))); } }
    }
    pub fn asks(&mut self, ui: &mut Ui, cx: &mut Cx, p: &mut R) {
        let t = ui.t; head(ui, p, "lock", "Privacy"); let c = p.cut_top(30.0); let say = if self.tells { "Hide what goes out" } else { "What PcPiper asks the internet" }; if ui.link(id("asks", 0), c.x, c.y + 3.0, say) { self.tells = !self.tells; } crate::tips::terms(ui, cx, c.right() - wide(crate::tips::TERMS, 13.0, W) - 2.0, c.y + 3.0); if !self.tells { return; }
        for (a, b) in [("A new version", "Our server says if there is one, GitHub has the file. Only the version and system go along."), ("Free servers", "Only when you press Find."), ("Speed test", "Cloudflare, Speedtest and Fast, when you press Start. Our server too, if you tick it."), ("Tor and other parts", "From their makers, after you say yes."), ("Server details and tips", "Our server gets the addresses your apps reach, never which app."), ("", "Once a day also your name, numbers for this PC, its parts and its mode."), ("Error reports, security update", "What broke, the version and the system. Once a day that PcPiper runs.")] { if a.is_empty() { p.y -= 4.0; ui.word(p.cut_top(22.0), b, 12.5, t.soft); continue; } let c = p.cut_top(46.0); ui.line(c.x, c.y, c.w); ui.word(r(c.x, c.y + 5.0, c.w, 18.0), a, 13.0, t.ink); ui.word(r(c.x, c.y + 23.0, c.w, 18.0), b, 12.5, t.soft); }
    }
}
