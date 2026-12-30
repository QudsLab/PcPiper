// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Why an app talked to an address: who asked for its name, what started the app, and whose address it is.
use crate::{kit::*, packs::Packs, scene::*, shell::{Answer, Cx, Job}, text::*};
use serde_json::{json, Value};
use whoisthere_model::*;

pub struct Because { talk: Talk, why: Option<Why>, bad: String, closer: Option<Value>, asked: Option<(u32, i64)>, owner: Option<Result<Value, String>>, sought: bool, /** When the rest of a half answer is asked for. */ rest: Option<f64>, told: bool, list: Packs }
pub(crate) fn says(v: &Value, k: &str) -> Option<String> { v[k].as_str().filter(|s| !s.is_empty()).map(String::from) }
pub(crate) fn kind(v: &Value) -> Option<&'static str> { Some(match v["kind"].as_str()? { "hosting" => "Hosting, a rented server", "isp" => "Internet provider", "mobile" => "Mobile network", "business" => "Company", "education" => "School or university", "government" => "Government", _ => return None }) }
pub(crate) fn flags(v: &Value) -> String { v["flags"].as_array().into_iter().flatten().filter_map(|f| Some(match f.as_str()? { "vpn" => "VPN", "proxy" => "Proxy", "tor" => "Tor", "anycast" => "Answers from many places", "abuse" => "Reported for abuse", _ => return None })).collect::<Vec<_>>().join(", ") }
/// Everything the server told about an address, two facts in a row. Gives back how high it is.
fn known(ui: &mut Ui, q: R, v: &Value, land: &str, at: i64) -> f32 {
    let t = ui.t; let mut c = q; let words = |k: &str| v[k].as_array().into_iter().flatten().filter_map(|s| s.as_str()).map(String::from).collect::<Vec<_>>();
    ui.text(c.cut_top(28.0), &says(v, "owner").or(says(v, "network")).unwrap_or("The owner is not known".into()), 17.0, ui.t.ink, B, AL); let mut l: Vec<(&str, String)> = vec![];
    let net = [v["asn"].as_u64().map(|n| format!("AS{n}")), says(v, "network")].into_iter().flatten().collect::<Vec<_>>().join(", "); if !net.is_empty() { l.push(("Network", net)); }
    let mut place: Vec<String> = [says(v, "city"), says(v, "region"), Some(name_of(&says(v, "country").unwrap_or(land.into()).to_uppercase()).to_string())].into_iter().flatten().filter(|s| !s.is_empty()).collect(); place.dedup(); if !place.is_empty() { l.push(("Place", place.join(", "))); }
    if let Some(k) = kind(v) { l.push(("Kind", k.into())); } if let Some(h) = says(v, "host") { l.push(("Host name", h)); } if let Some(z) = says(v, "timezone") { l.push(("Time zone", z.replace('_', " "))); }
    let flags = flags(v); if !flags.is_empty() { l.push(("Known as", flags)); }
    if let Some((a, b)) = says(v, "from").zip(says(v, "to")) { l.push(("Range", format!("{a} – {b}"))); } if let Some(a) = says(v, "abuse") { l.push(("Report abuse to", a)); } if let Some(n) = v["first_seen"].as_i64().filter(|n| *n > 0) { l.push(("Known to our server since", day(n as f64))); }
    c.cut_top(6.0); for two in l.chunks(2) { let row = c.cut_top(46.0); for (i, (n, s)) in two.iter().enumerate() { let b = row.col(i, 2, 16.0); ui.word(r(b.x, b.y, b.w, 18.0), n, 12.0, t.soft); ui.word(r(b.x, b.y + 19.0, b.w, 20.0), s, 13.5, if *n == "Known as" && s.contains("abuse") { t.bad } else { t.ink }); } }
    let from = words("sources"); if at > 0 { ui.word(c.cut_top(20.0), &format!("Looked up {}{}", day(at as f64), if from.is_empty() { String::new() } else { format!(", from {}", from.join(", ")) }), 12.0, t.faint); } c.y - q.y
}
impl Because {
    pub fn new(talk: Talk) -> Because { Because { talk, why: None, bad: String::new(), closer: None, asked: None, owner: None, sought: false, rest: None, told: false, list: Packs::default() } }
    pub fn got(&mut self, what: &str, a: Answer) {
        match (what, a) { ("why", Answer::Reply(Reply::Why(w))) => self.why = Some(w), ("why", Answer::Bad(e)) => self.bad = e, ("on", _) => { self.sought = false; self.told = true; } ("closer", Answer::Json(v)) => self.closer = Some(v), ("owner", Answer::Json(v)) => self.owner = Some(Ok(v)), ("owner", Answer::Bad(e)) => if !matches!(&self.owner, Some(Ok(v)) if v["data"].is_object()) { self.owner = Some(Err(e)) }, ("packets", a) => self.list.got(a), _ => {} }
    }
    /// True: it is closed.
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) -> bool {
        let t = ui.t; let k = self.talk.clone(); let (app, ip) = (k.app.clone(), k.ip.clone()); cx.every("why", "why", 3.0, || Job::Ask(Request::Why { app, ip }));
        let mut p = at.inset(20.0, 16.0); let mut head = p.cut_top(54.0); let x = head.cut_right(36.0); let shut = ui.spot(id("why close", 0), r(x.x + 2.0, x.y, 34.0, 34.0), "Close", 8.0, 0, t.raise).click; ui.sign("close", x.x + 11.0, x.y + 9.0, 16.0, t.soft);
        cx.icon(ui, &k.path, head.x, head.y + 20.0, 38.0); head.cut_left(52.0); ui.text(r(head.x, head.y - 2.0, head.w, 24.0), &format!("Why did {} connect here?", k.title), 17.0, t.ink, B, AL); ui.text(r(head.x, head.y + 22.0, head.w, 18.0), &if k.remote == k.ip { k.ip.clone() } else { format!("{}  {}", k.remote, k.ip) }, 12.5, t.soft, N, AL);
        let body = r(p.x - 4.0, p.y, p.w + 18.0, p.h + 8.0);
        ui.flow(id("why body", &k.ip), body, |ui, q| {
            let top = q.y; let mut q = r(q.x + 4.0, q.y, p.w, 1e6); let w = self.why.clone().unwrap_or_default();
            // What is known, in one sentence.
            if self.why.is_none() && self.bad.is_empty() { ui.loads(r(q.x, q.y, q.w, 200.0), "Looking why"); return 200.0; }
            let line = if self.why.is_none() { self.bad.clone() } else if let Some(a) = w.asked.iter().max_by_key(|a| a.ts) { if a.title == k.title { format!("{} asked for the name {} {}, and this is the address it got.", k.title, a.name, ago(a.ts as f64, cx.now)) } else { format!("{} asked for the name {} {}, and this is the address it got.", a.title, a.name, ago(a.ts as f64, cx.now)) } } else { "No name was seen for this address. The app knew the address already, or looked the name up by itself with encryption, as browsers do.".into() };
            let h = ui.para(r(q.x + 14.0, q.y + 12.0, q.w - 28.0, 0.0), &line, 15.0, t.ink); ui.rect(r(q.x, q.y, q.w, h + 24.0), 0, t.hair2, 9.0); q.cut_top(h + 24.0 + 14.0);
            let c = q.cut_top(48.0); let first = w.first.map_or("Never before".into(), |f| day(f as f64)); for (i, (n, v)) in [("First time", first), ("On", format!("{} day{}", w.days, if w.days == 1 { "" } else { "s" })), ("Received", bytes(w.rx)), ("Sent", bytes(w.tx)), ("Through", if k.port > 0 { port(k.port, k.udp) } else { "Unknown".into() })].into_iter().enumerate() { let c = c.col(i, 5, 10.0); ui.word(r(c.x, c.y, c.w, 18.0), n, 12.0, t.soft); ui.word(r(c.x, c.y + 19.0, c.w, 20.0), &v, 13.5, t.ink); }
            if !w.asked.is_empty() { let c = q.cut_top(28.0); ui.title(c, "Names that led here", ""); for a in w.asked.iter().take(8) { let c = q.cut_top(28.0); ui.line(c.x, c.y, c.w); ui.text(r(c.x, c.y, 120.0, c.h), &day(a.ts as f64), 12.0, t.soft, N, AL); ui.word(r(c.x + 126.0, c.y, c.w - 290.0, c.h), &a.name, 13.0, t.ink); ui.text(r(c.right() - 158.0, c.y, 158.0, c.h), &a.title, 12.5, t.soft, W, AR); } q.cut_top(14.0); }
            // Where it stands, and whose it is.
            let c = q.cut_top(28.0); ui.title(c, "Whose address is it", ""); let c = q.cut_top(26.0); ui.place(&k.country, c.x, c.mid(), 24.0); ui.word(r(c.x + 34.0, c.y, c.w - 34.0, c.h), name_of(&k.country), 14.0, t.ink);
            if k.country.len() == 2 {
                let h = ui.para(r(q.x, q.y + 2.0, q.w, 0.0), "The country is where the computer with this address stands. Large services rent computers all over the world and answer from one that is near or free, so it says little about who you talk to.", 13.0, t.soft); q.cut_top(h + 10.0);
                // The server is asked only with the extra features.
                if self.told { self.told = false; cx.stale("tips", "guest"); } if !self.sought { self.sought = true; cx.job("why", "owner", Job::Owner(k.ip.clone(), false)); }
                if matches!(&self.owner, Some(Ok(v)) if v["half"] == true) { let now = cx.now; let at = *self.rest.get_or_insert(now + crate::addresses::REST); if now >= at { self.rest = Some(f64::INFINITY); cx.job("why", "owner", Job::Owner(k.ip.clone(), false)); } else if at.is_finite() { ui.again(1.0); } }
                match self.owner.clone() {
                    Some(Ok(v)) if v["data"].is_object() => { let h = known(ui, q, &v["data"], &k.country, v["at"].as_i64().unwrap_or(0)); q.cut_top(h + 12.0); }
                    Some(Ok(v)) if v["on"] != true => { let c = q.cut_top(44.0); let words = "See who this is"; let wide = Ui::press_width(words, ""); if ui.press(id("owner on", 0), r(c.x, c.y + 4.0, wide, 32.0), words, "", How::Main) { self.owner = None; cx.job("why", "on", Job::Tool(json!({ "guest": { "all": true } }))); } ui.word(r(c.x + wide + 12.0, c.y + 4.0, c.w - wide - 12.0, 32.0), "Uses your name, PC details and the servers your apps reach", 12.5, t.soft); }
                    None => { let c = q.cut_top(44.0); ui.word(c, "Looking it up", 13.0, t.soft); }
                    o => { let c = q.cut_top(44.0); let words = "Ask again"; let wide = Ui::press_width(words, ""); if ui.press(id("owner", 0), r(c.x, c.y + 4.0, wide, 32.0), words, "", How::Plain) { self.owner = None; cx.job("why", "owner", Job::Owner(k.ip.clone(), true)); } ui.word(r(c.x + wide + 12.0, c.y + 4.0, c.w - wide - 12.0, 32.0), &match &o { Some(Err(e)) => e.clone(), _ => "The server is still looking. Try again in a few minutes.".into() }, 12.5, t.soft); }
                }
            }
            // What runs, and what started it.
            if let Some(s) = cx.shot.clone() {
                let pid = s.conns.iter().find(|c| c.app == k.app && c.remote == k.ip).map(|c| c.pid).or(w.asked.iter().find(|a| s.procs.iter().any(|p| p.pid == a.pid && p.app == k.app)).map(|a| a.pid)); let me = pid.and_then(|p| s.procs.iter().find(|q| q.pid == p)).or(s.procs.iter().filter(|p| p.app == k.app).min_by_key(|p| p.created));
                if let Some(me) = me {
                    let key = (me.pid, me.created); if self.asked != Some(key) { self.asked = Some(key); self.closer = None; cx.job("why", "closer", Job::Closer(key.0, key.1)); } let c = q.cut_top(28.0); ui.title(c, "What started it", ""); let mut chain = vec![me]; while let Some(p) = chain.last().and_then(|c| s.procs.iter().find(|p| p.pid == c.parent && p.created <= c.created && p.pid != c.pid)) { chain.push(p); if chain.len() > 6 { break; } }
                    for (i, c1) in chain.iter().rev().enumerate() { let c = q.cut_top(26.0); let x = c.x + i as f32 * 18.0; if i > 0 { ui.sign("right", x - 14.0, c.mid() - 5.0, 10.0, t.faint); } cx.icon(ui, &c1.path, x, c.mid(), 18.0); ui.word(r(x + 26.0, c.y, c.right() - x - 26.0, c.h), &format!("{}, ID {}", c1.name, c1.pid), 13.0, if c1.pid == me.pid { t.ink } else { t.soft }); }
                    if let Some(l) = self.closer.as_ref().and_then(|c| says(c, "command")) { let h = ui.para(r(q.x, q.y + 6.0, q.w, 0.0), &l.chars().take(500).collect::<String>(), 12.5, t.soft); q.cut_top(h + 12.0); } q.cut_top(12.0);
                }
            }
            if !w.others.is_empty() { let h = ui.para(r(q.x, q.y, q.w, 0.0), &format!("Also talked to it: {}.", w.others.join(", ")), 13.5, t.body); q.cut_top(h + 16.0); }
            let c = q.cut_top(30.0); ui.title(c, "Its packets, as they come", ""); let c = q.cut_top(330.0); self.list.draw(ui, cx, "why", c, (k.app.clone(), k.ip.clone())); q.cut_top(10.0); q.y - top
        });
        shut
    }
}
