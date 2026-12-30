// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Tunnels: a program of this computer gets an address in the internet. New ones on the left, those there are on the right.
use crate::{kit::*, scene::*, shell::{Answer, Cx, Job}, text::*};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, Clone, Debug, Default)] #[serde(default)]
struct Work { says: String, done: f64, total: f64 }
#[derive(Deserialize, Clone, Debug, Default)] #[serde(default)]
struct Part { maker: String, licence: String, from: String, size: String, changes: String, here: bool, ours: bool, version: String, official: bool, work: Option<Work>, error: String }
#[derive(Deserialize, Clone, Debug, Default)] #[serde(default)]
struct Visit { ts: i64, how: String, path: String, code: u16, ip: String, country: String, agent: String }
#[derive(Deserialize, Clone, Debug, Default)] #[serde(default)]
struct Seen { urls: Vec<(String, String)>, ways: u32, asked: u64, failed: u64, visits: Vec<Visit>, line: Vec<f64>, pid: u32, since: i64 }
#[derive(Deserialize, Clone, Debug, Default)] #[serde(default)]
struct One { id: String, name: String, to: String, only: Vec<String>, on: bool, error: Option<String>, seen: Seen }
#[derive(Deserialize, Clone, Debug, Default)] #[serde(default)]
struct State { part: Part, all: Vec<One> }
#[derive(Default)]
pub struct Tunnels { state: Option<State>, /** With an account and a domain of one's own. */ own: bool, /** Only certain people may come in. */ closed: bool, chosen: String, /** What waits for an answer. */ busy: bool, sure: (String, f64) }

/// Programs here that wait for somebody on a port, as websites and servers do: port, title, path. Those of the system are left out.
fn waiting(cx: &Cx) -> Vec<(u16, String, String)> {
    let Some(s) = &cx.shot else { return vec![] }; let mut l: Vec<(u16, String, String)> = vec![];
    for c in s.conns.iter().filter(|c| c.remote.is_empty() && !c.udp) {
        let Some(port) = c.local.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()) else { continue }; let p = s.procs.iter().find(|p| p.pid == c.pid); let path = p.map_or(String::new(), |p| p.path.clone());
        let low = path.to_lowercase(); if matches!(port, 135 | 139 | 445 | 5040 | 5357 | 7680) || port >= 49152 || c.app.starts_with("svc:") || low.is_empty() || low.contains("\\windows\\") || low.contains("pcpiper") || low.contains("cloudflared") || l.iter().any(|x| x.0 == port) { continue; }
        l.push((port, if c.title.is_empty() { c.app.clone() } else { c.title.clone() }, path));
    } l.sort(); l
}

impl Tunnels {
    fn tool(cx: &mut Cx, what: &str, q: Value) { cx.job("tunnel", what, Job::Tool(json!({ "tunnel": q }))); }
    /** Shown at once, for pictures. */ pub fn show_own(&mut self) { self.own = true; }
    pub fn got(&mut self, cx: &mut Cx, ui: &mut Ui, what: &str, a: Answer) {
        if what != "state" { self.busy = false; }
        match a { Answer::Json(v) => { if let Ok(s) = serde_json::from_value::<State>(v) { if what == "make" { if let Some(n) = s.all.first() { self.chosen = n.id.clone(); } for k in ["to", "mail", "token"] { ui.put(id("tunnel", k), ""); } self.own = false; } self.state = Some(s); } } Answer::Bad(e) if what != "state" => { cx.say(e); }, _ => {} }
    }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let quick = self.state.as_ref().is_some_and(|s| s.part.work.is_some()); cx.every("tunnel", "state", if quick { 0.3 } else { 1.0 }, || Job::Tool(json!({ "tunnel": "state" }))); if quick { ui.again(0.2); }
        let Some(s) = self.state.clone() else { ui.panel(at); return ui.loads(at, "Looking for cloudflared") }; if !s.part.here || s.part.work.is_some() { return self.get(ui, cx, at, &s.part); }
        let wide = at.w >= 900.0; let (mut left, right) = if wide { let mut a = at; let l = a.cut_left(368.0); a.cut_left(14.0); (l, a) } else { let mut a = at; let l = a.cut_top((at.h * 0.5).round()); a.cut_top(14.0); (l, a) };
        ui.panel(left); left = left.inset(1.0, 1.0); self.make(ui, cx, left, &s);
        if s.all.is_empty() { ui.panel(right); return idea(ui, right, true); }
        if !s.all.iter().any(|o| o.id == self.chosen) { self.chosen = s.all.iter().find(|o| o.on).unwrap_or(&s.all[0]).id.clone(); }
        let mut a = right; let tall = |o: &One| if o.on { 142.0 } else { 86.0 }; let need = s.all.iter().map(|o| tall(o) + 14.0).sum::<f32>() + 15.0; let top = a.cut_top(need.min((right.h * 0.56).max(162.0)).min(right.h)); a.cut_top(14.0); ui.panel(top);
        ui.flow(id("tunnels", 0), top.inset(1.0, 1.0), |ui, p| { let y = p.y; let mut p = r(p.x + 13.0, p.y + 13.0, p.w - 28.0, 1e6); for o in &s.all { let c = p.cut_top(tall(o)); p.cut_top(14.0); self.one(ui, cx, c, o); } p.y - y });
        if a.h > 90.0 { ui.panel(a); if let Some(o) = s.all.iter().find(|o| o.id == self.chosen) { visits(ui, cx, a.inset(18.0, 8.0), o); } }
    }
    /// Nothing is fetched before the person has seen what it is.
    fn get(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, p: &Part) {
        let t = ui.t; ui.panel(at); let mut a = at; let pic = a.cut_top((at.h * 0.44).max(150.0)); idea(ui, pic, true); let c = r(a.x + (a.w - 560f32.min(a.w - 40.0)) / 2.0, a.y, 560f32.min(a.w - 40.0), a.h); let mut q = c; if !p.official { let h = ui.para(q, "Cloudflare publishes no cloudflared for this kind of computer, so there is no tunnel here.", 14.0, t.soft); q.cut_top(h); return; }
        for (n, v) in [("Needs", "cloudflared"), ("Made by", p.maker.as_str()), ("Licence", &p.licence), ("Comes from", &format!("{}, {}", p.from, p.size)), ("What changes", &p.changes)] { let l = q.cut_top(26.0); ui.word(r(l.x, l.y, 120.0, l.h), n, 13.0, t.soft); ui.word(r(l.x + 128.0, l.y, l.w - 128.0, l.h), v, 13.0, t.ink); if n == "Licence" && ui.link(id("tunnel terms", 0), l.x + 128.0 + wide(v, 13.0, W) + 14.0, l.y + 3.0, "Read it") { Self::tool(cx, "", json!("terms")); } }
        q.cut_top(14.0); if let Some(w) = &p.work { let l = q.cut_top(24.0); ui.word(l, &if w.total > 0.0 { format!("{}, {} of {}", w.says, bytes(w.done), bytes(w.total)) } else { w.says.clone() }, 13.0, t.ink); ui.meter(r(q.x, q.y + 4.0, q.w, 5.0), if w.total > 0.0 { w.done / w.total } else { 0.0 }, t.rx); q.cut_top(20.0); let mut b = q.cut_top(36.0); if ui.press_l(id("tunnel stop", 0), &mut b, "Stop", "", How::Plain) { Self::tool(cx, "", json!("stop")); } return; }
        if !p.error.is_empty() { let h = ui.para(q, &p.error, 13.0, t.bad); q.cut_top(h + 8.0); } let mut b = q.cut_top(36.0); if ui.press_l(id("tunnel take", 0), &mut b, if p.error.is_empty() { "Get cloudflared" } else { "Try again" }, "", How::Main) { Self::tool(cx, "", json!("take")); }
    }
    fn make(&mut self, ui: &mut Ui, cx: &mut Cx, at: R, s: &State) {
        let t = ui.t; let (to, mail, token) = (id("tunnel", "to"), id("tunnel", "mail"), id("tunnel", "token")); let mut a = at.inset(17.0, 12.0); let mut foot = a.cut_low(44.0); let mut bar = a.cut_top(44.0); if let Some(i) = ui.pick_l("tunnel how", &mut bar, &["Quick", "Your own domain"], usize::from(self.own)) { self.own = i == 1; } let mut go = false;
        let all = waiting(cx); let mut chosen = ui.typed(to); let mut used = 0.0f32;
        ui.flow(id("tunnel new", self.own), r(a.x - 4.0, a.y, a.w + 14.0, a.h), |ui, p| {
            let y = p.y; let mut p = r(p.x + 4.0, p.y + 6.0, a.w, 1e6);
            if self.own {
                let h = ui.para(p, "For an address that stays. Create a tunnel in your Cloudflare account, choose its hostname there, and paste its token here.", 13.0, t.soft); p.cut_top(h + 10.0); let l = p.cut_top(30.0); if ui.link(id("tunnel dash", 0), l.x, l.y + 3.0, "Open the Cloudflare dashboard") { cx.job("tunnel", "page", Job::Tool(json!({ "browse": "https://one.dash.cloudflare.com/" }))); }
                ui.word(p.cut_top(22.0), "Token", 13.0, t.soft); let c = p.cut_top(44.0); ui.field(token, r(c.x, c.y, c.w, 36.0), "eyJ…", true); let h = ui.para(p, "It is kept locked, for this person on this computer only.", 12.0, t.soft); p.cut_top(h + 6.0);
            } else {
                ui.title(p.cut_top(30.0), "What to show", ""); let c = p.cut_top(44.0); chosen = ui.field(to, r(c.x, c.y, c.w, 36.0), "Port, or localhost:3000", false);
                if all.is_empty() { let h = ui.para(p, "No program here waits on a port now. Start your website or server, and it appears here.", 13.0, t.soft); p.cut_top(h + 10.0); }
                for (port, title, path) in &all { let c = p.cut_top(42.0); let on = chosen.trim() == port.to_string(); if ui.spot_on(id("tunnel port", port), r(c.x, c.y, c.w, 38.0), title, 8.0, if on { t.lit() } else { t.inner() }, t.raise, on).click { chosen = port.to_string(); ui.put(to, &chosen); } cx.icon(ui, path, c.x + 9.0, c.y + 19.0, 22.0); ui.word(r(c.x + 42.0, c.y, c.w - 110.0, 38.0), title, 13.0, t.ink); ui.num(r(c.right() - 72.0, c.y, 60.0, 38.0), &port.to_string(), 13.0, t.ink); }
                p.cut_top(8.0); let mut c = p.cut_top(40.0); if let Some(i) = ui.pick_r("tunnel who", &mut c, &["Everyone", "Only these"], usize::from(self.closed)) { self.closed = i == 1; } ui.title(c, "Who may open it", "");
                if self.closed { let c = p.cut_top(44.0); ui.field(mail, r(c.x, c.y + 4.0, c.w, 36.0), "alex@example.com, *@example.org", false); let h = ui.para(p, "Each gets a code by e-mail from Cloudflare before the page opens.", 12.0, t.soft); p.cut_top(h + 6.0); } else { let h = ui.para(p, "Whoever has the address gets in. It is new and random each time.", 12.0, t.soft); p.cut_top(h + 6.0); }
            } used = p.y - y; used
        });
        if !s.all.is_empty() && a.h - used > 190.0 { idea(ui, r(a.x, a.y + used, a.w, a.h - used), false); }
        ui.line(at.x, foot.y - 4.0, at.w); foot.y += 4.0; let ready = !self.busy && if self.own { !ui.typed(token).trim().is_empty() } else { !chosen.trim().is_empty() }; go |= ui.press_r(id("tunnel go", 0), &mut foot, if self.busy { "Opening…" } else { "Open the tunnel" }, "", if ready { How::Main } else { How::Off }) && ready;
        if s.part.ours { ui.text(r(foot.x, foot.y, foot.w, foot.h), &format!("cloudflared {}", s.part.version), 11.0, t.faint, N, AL); }
        if go { self.busy = true; let name = all.iter().find(|x| x.0.to_string() == chosen.trim()).map(|x| x.1.clone()); let q = if self.own { json!({ "make": { "token": ui.typed(token) } }) } else { json!({ "make": { "to": chosen, "name": name, "closed": self.closed, "only": if self.closed { ui.typed(mail) } else { String::new() } } }) }; Self::tool(cx, "make", q); }
    }
    fn one(&mut self, ui: &mut Ui, cx: &mut Cx, c: R, o: &One) {
        let t = ui.t; let on = o.id == self.chosen; if ui.spot(id("tunnel one", &o.id), c, &o.name, 11.0, t.inner(), 0).click { self.chosen = o.id.clone(); } ui.rect(c, 0, if on { t.hair2 } else { t.hair }, 11.0); let e = o.error.as_deref().unwrap_or(""); let up = o.on && o.seen.ways > 0; let mut p = c.inset(16.0, 12.0);
        let mut head = p.cut_top(32.0); if ui.press_r(id("tunnel run", &o.id), &mut head, if o.on { "Close" } else { "Open" }, "", if o.on { How::Red } else { How::Main }) { Self::tool(cx, "run", json!({ "run": { "id": o.id, "on": !o.on } })); }
        if !o.on { let sure = self.sure.0 == o.id && self.sure.1 > cx.now; if ui.press_r(id("tunnel drop", &o.id), &mut head, if sure { "Delete it" } else { "Delete" }, "", if sure { How::Red } else { How::Plain }) { if sure { Self::tool(cx, "drop", json!({ "drop": o.id })); } else { self.sure = (o.id.clone(), cx.now + 4.0); } } }
        ui.dot(head.x + 4.0, head.mid(), 8.0, if up { t.good } else if o.on { t.fresh } else { t.faint }); ui.text(r(head.x + 16.0, head.y, head.w - 16.0, head.h), &o.name, 15.0, t.ink, B, AL); let w = wide(&o.name, 15.0, B); let what = match (&o.to, o.only.len()) { (t, _) if t.is_empty() => "Your own domain".into(), (t, 0) => format!("{}, for everyone", t.trim_start_matches("http://")), (t, n) => format!("{}, for {n} {}", t.trim_start_matches("http://"), if n == 1 { "address" } else { "addresses" }) }; ui.word(r(head.x + 30.0 + w, head.y + 1.0, head.w - 34.0 - w, head.h), &what, 13.0, t.soft);
        p.cut_top(if o.on { 6.0 } else { 0.0 }); let l = p.cut_top(36.0); if let Some((u, to)) = o.seen.urls.first().filter(|_| o.on) {
            let mut b = l; if ui.press_r(id("tunnel see", &o.id), &mut b, "Visit", "", How::Plain) { Self::tool(cx, "", json!({ "open": u })); } if ui.press_r(id("tunnel copy", &o.id), &mut b, "Copy", "copy", How::Plain) { cx.job("", "", Job::Copy(u.clone())); cx.say("The address is copied."); }
            let more = if o.seen.urls.len() > 1 { format!(" and {} more", o.seen.urls.len() - 1) } else { String::new() }; ui.text(r(b.x, b.y, b.w, b.h), &format!("{}{more}", u.trim_start_matches("https://")), 15.0, t.rx, N, AL); if ui.hit_as(id("tunnel url", &o.id), r(b.x, b.y, b.w, b.h), 0).over { let mut l: Vec<(String, u32, bool)> = o.seen.urls.iter().take(12).map(|x| (format!("{}  to  {}", x.0, x.1), 0, true)).collect(); if l.len() == 1 { l[0].0 = format!("{u}  to  {to}"); } ui.tip(&l); }
        } else { ui.word(l, if !e.is_empty() { e } else if o.on { if o.to.is_empty() { "Waiting for Cloudflare. Its hostnames are chosen in the dashboard." } else { "Cloudflare is making an address" } } else { if o.to.is_empty() { "Closed. Nobody gets in." } else { "Closed. Nobody gets in. It gets a new address when you open it." } }, 13.0, if e.is_empty() { t.soft } else { t.bad }); }
        if o.on { let pr = cx.shot.as_ref().and_then(|s| s.procs.iter().find(|p| p.pid == o.seen.pid)); let mut x = p.x; for (n, v, ink) in [("Requests", count(o.seen.asked), 0), ("Failed", count(o.seen.failed), 0), ("In", rate(pr.map_or(0.0, |p| p.rx)), t.rx), ("Out", rate(pr.map_or(0.0, |p| p.tx)), t.tx), ("Open for", lasting(cx.now - o.seen.since as f64), 0)] { if x + 92.0 > p.right() { break; } x += ui.figure(x, p.y + 2.0, n, &v, ink) + 22.0; } if p.right() - x > 90.0 { ui.spark(id("tunnel line", &o.id), r(x, p.y + 6.0, p.right() - x, 34.0), o.seen.line.iter().copied(), Some(o.seen.line.iter().copied().fold(3.0, f64::max) * 1.1), t.rx); } }
    }
}
/// Who opened what through one tunnel, the newest first.
fn visits(ui: &mut Ui, cx: &mut Cx, mut a: R, o: &One) {
    let t = ui.t; let e = o.error.as_deref().unwrap_or(""); let h = a.cut_top(34.0); ui.title(h, "Who opened it", &if o.seen.visits.is_empty() { String::new() } else { o.seen.visits.len().to_string() }); if o.on && !e.is_empty() { let x = 190.0; ui.text(r(h.x + x, h.y, h.w - x, h.h), e, 13.0, t.bad, W, AR); }
    if o.seen.visits.is_empty() { return ui.none(r(a.x - 8.0, a.y - 4.0, a.w, a.h), if o.on { "Nobody so far. Each request appears here as it comes, and is forgotten when the tunnel closes." } else { "The tunnel is closed." }); }
    ui.scroll(id("tunnel visits", &o.id), r(a.x - 4.0, a.y, a.w + 14.0, a.h), o.seen.visits.len() as f32 * 34.0, |ui, p| for (i, v) in o.seen.visits.iter().enumerate() { let c = r(p.x + 4.0, p.y + i as f32 * 34.0, a.w, 34.0); if !ui.seen(c) { continue; } ui.line(c.x, c.y, c.w); ui.text(r(c.x, c.y, 76.0, c.h), &second(v.ts as f64), 12.0, t.soft, N, AL);
        if !v.country.is_empty() { ui.place(&v.country, c.x + 78.0, c.mid(), 20.0); } ui.text(r(c.x + 106.0, c.y, 140.0, c.h), &v.ip, 12.0, t.ink, N, AL); let mid = (c.w * 0.2).clamp(90.0, 180.0); ui.word(r(c.x + 250.0, c.y, mid - 8.0, c.h), &v.agent, 12.0, t.soft); let x = 250.0 + mid; ui.text(r(c.x + x, c.y, c.w - x - 56.0, c.h), &format!("{} {}", v.how, v.path), 12.0, t.ink, N, AL); ui.num(r(c.right() - 50.0, c.y, 50.0, c.h), &if v.code == 0 { "…".into() } else { v.code.to_string() }, 12.0, if v.code >= 400 { t.bad } else { t.soft });
        if !v.country.is_empty() && ui.hit_as(id("visit land", i), r(c.x + 76.0, c.y, 26.0, c.h), 0).over { ui.tip(&[(name_of(&v.country).into(), 0, false)]); } }); let _ = cx;
}
/// What a tunnel does, in one picture: somebody far away, Cloudflare, this computer, and a light that runs between them.
fn idea(ui: &mut Ui, at: R, words: bool) {
    let t = ui.t; let one = (at.w * 0.15).clamp(64.0, 104.0).min(at.h * 0.3); let gap = (at.w * 0.12).clamp(30.0, 130.0); let w = 3.0 * one + 2.0 * gap; let (x, y) = (at.x + (at.w - w) / 2.0, at.y + (at.h - one) * 0.38);
    let step = if ui.moves { let n = (ui.clock * 10.0) as usize; ui.again(0.1); n } else { 0 };
    for (i, (sign, name)) in [("map", if words { "Anybody with the address" } else { "Anybody" }), ("tunnel", "Cloudflare"), ("home", "Your program")].into_iter().enumerate() {
        let b = r(x + i as f32 * (one + gap), y, one, one); ui.rect(b, t.inner(), t.hair2, one * 0.24); let s = (one * 0.42).round(); ui.sign(sign, (b.x + (one - s) / 2.0).round(), (b.y + (one - s) / 2.0).round(), s, if i == 1 { t.rx } else { t.ink }); ui.text(r(b.x - gap / 2.0, b.low() + 8.0, one + gap, 20.0), name, 13.0, t.soft, W, AC);
        if i < 2 { let n = ((gap - 16.0) / 9.0).max(2.0) as usize; for k in 0..n { let lit = (k + i * n + 2 * n - step % (2 * n)) % (2 * n); ui.dot(b.right() + 12.0 + k as f32 * 9.0, b.mid(), 4.0, if lit < 3 { t.rx } else { t.hair2 }); } }
    }
    if !words { return; } ui.text(r(at.x, y + one + 44.0, at.w, 26.0), "Show a program of this PC to somebody far away", 17.0, t.ink, B, AC); if at.h > one + 150.0 { ui.text(r(at.x, y + one + 72.0, at.w, 22.0), "Without opening your router. Close the tunnel, and nobody gets in.", 13.0, t.soft, W, AC); }
}
