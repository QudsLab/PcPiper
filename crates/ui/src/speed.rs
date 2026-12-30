// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! How fast the internet is: three places measure it one after another, and the middle of them counts.
use crate::{chart, kit::*, scene::*, shell::{Answer, Cx, Job}, text::*};
use serde_json::{json, Value};

const PLACES: [(&str, &str, &str); 3] = [("cloudflare", "Cloudflare", "In more than 300 cities"), ("speedtest", "Speedtest", "The server that is nearest, by Ookla"), ("fast", "Fast", "Where films of Netflix come from")];
/// As many points as one place gives when it is done.
const EACH: usize = 40;
#[derive(Default)]
pub struct Speed { v: Value, /** One of the places. None: all of them. */ pub only: Option<usize>, /** In megabytes, not in megabits. */ mega: bool, /** The tests from before are shown, not the test. */ past: bool, /** It begins as soon as the page is opened, once until the page is left. */ auto: bool, came: f64, bad: String, asks: bool, /** What each place said in a test from before, by its time. */ had: std::collections::HashMap<i64, Value>, /** The test that is open among them. None: nobody chose, so the newest. */ open: Option<i64> }

/// Bits in a second, the way lines are sold.
pub fn bits(v: f64) -> String { let m = v / 1e6; if m >= 1000.0 { format!("{:.2} Gbit/s", m / 1000.0) } else if m >= 100.0 { format!("{m:.0} Mbit/s") } else if m > 0.0 { format!("{m:.1} Mbit/s") } else { "0 Mbit/s".into() } }
/// Or in bytes, the way files are counted: eight bits are one.
fn told(v: f64, mega: bool) -> String { if !mega { return bits(v); } let m = v / 8e6; if m >= 1000.0 { format!("{:.2} GB/s", m / 1000.0) } else if m >= 100.0 { format!("{m:.0} MB/s") } else if m > 0.0 { format!("{m:.1} MB/s") } else { "0 MB/s".into() } }
const UNITS: [&str; 2] = ["Mbit/s", "MB/s"];
/// The next round number above it. So a scale stays the same while a line gets a little faster.
fn roof(v: f64) -> f64 { let ten = 10f64.powf(v.max(1.0).log10().floor()); [1.0, 1.2, 1.6, 2.0, 2.4, 3.2, 4.0, 5.0, 6.4, 8.0].into_iter().map(|k| k * ten).find(|r| *r >= v).unwrap_or(10.0 * ten) }
fn share(v: f64) -> String { if v <= 0.0 { "0%".into() } else { format!("{:.1}%", v * 100.0) } }
fn millis(v: f64) -> String { if v < 10.0 { format!("{v:.1} ms") } else { format!("{v:.0} ms") } }

/// A result to pass on.
fn line(v: &Value, mega: bool) -> String { let n = |k: &str| v[k].as_f64().unwrap_or(0.0); format!("Internet speed: {} down, {} up, ping {}, jitter {}. Measured with PcPiper, pcpiper.qudslab.com", told(n("down"), mega), told(n("up"), mega), millis(n("ping")), millis(n("jitter"))) }
/// How much longer a small request waits while the line is full, as a word.
fn load(more: f64) -> (&'static str, bool) { if more < 5.0 { ("very good", true) } else if more < 30.0 { ("good", true) } else if more < 60.0 { ("fair", true) } else if more < 200.0 { ("poor", false) } else { ("bad", false) } }
/// What the line is good for: 0 no, 1 just so, 2 yes.
fn uses(down: f64, up: f64, ping: f64, jitter: f64, loss: f64) -> [(&'static str, u8); 4] {
    let of = |all: &[bool], some: &[bool]| if all.iter().all(|b| *b) { 2 } else if some.iter().all(|b| *b) { 1 } else { 0 };
    [("Films in 4K", of(&[down > 5e7], &[down > 2.5e7])), ("Video calls", of(&[down > 8e6, up > 4e6, ping < 80.0, jitter < 20.0, loss < 0.01], &[down > 2e6, up > 1.5e6, ping < 200.0, jitter < 50.0, loss < 0.03])),
     ("Online games", of(&[down > 1e7, ping < 45.0, jitter < 10.0, loss < 0.005], &[down > 3e6, ping < 100.0, jitter < 30.0, loss < 0.02])), ("Sending large files", of(&[up > 4e7], &[up > 1e7]))]
}

impl Speed {
    pub fn setting(&mut self, key: &str, v: &Value) { if key == "speedUnit" { self.mega = v == "MB/s"; return; } if key == "speedAuto" { self.auto = v == true; return; } self.only = PLACES.iter().position(|p| Some(p.0) == v.as_str()); }
    pub fn got(&mut self, cx: &mut Cx, a: Answer) { self.asks = false; match a { Answer::Json(v) => { self.bad.clear(); if let Some(s) = v["said"].as_str() { cx.say(s); } for (k, p) in v["places"].as_object().into_iter().flatten() { if let Ok(ts) = k.parse() { self.had.insert(ts, p.clone()); } } self.v = v; } Answer::Bad(e) => { self.bad = e; cx.stale("speed", "state"); } _ => {} } }
    fn does(&mut self, cx: &mut Cx, v: Value) { self.asks = true; cx.job("speed", "does", Job::Tool(json!({ "speed": v }))); }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let on = self.v["on"] == true; if !self.asks { cx.every("speed", "state", if on { 0.2 } else { 15.0 }, || Job::Tool(json!({ "speed": null }))); } if on || self.asks { ui.again(0.1); }
        let away = cx.now - self.came > 3.0; self.came = cx.now; let all = |only: Option<usize>| PLACES.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)).map(|p| p.1.0).collect::<Vec<_>>(); if away && self.auto && !on && !self.asks { let l = all(self.only); self.does(cx, json!({ "start": l })); }
        if self.past && !on { return self.before(ui, cx, at); }
        let t = ui.t; let mega = self.mega; let bits = |v: f64| told(v, mega); let v = self.v.clone(); let mut at = at; let low = at.cut_low(if at.h > 800.0 { 196.0 } else { 172.0 }); at.cut_low(12.0);
        ui.panel(at); let mut p = at.inset(17.0, 14.0); let mut bar = p.cut_top(38.0);
        // Before each name there is room for its logo.
        let mut names = vec!["All, one by one".to_string()]; names.extend(PLACES.iter().map(|p| format!("      {}", p.1))); let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect(); let (mut x, y) = (bar.x + 3.0, bar.mid());
        if let Some(i) = ui.pick_l("speed at", &mut bar, &names, self.only.map_or(0, |i| i + 1)) { self.only = i.checked_sub(1); cx.save("speedAt", &json!(self.only.map_or("all", |i| PLACES[i].0))); }
        for (i, n) in names.iter().enumerate() { if i > 0 { ui.tester(PLACES[i - 1].0, r(x + 9.0, y - 8.0, 16.0, 16.0)); } x += (wide(n, 13.0, W) + 22.0).ceil() + 1.0; }
        self.unit(ui, cx, &mut bar);
        if on { if ui.press_r(id("speed stop", 0), &mut bar, "Stop", "pause", How::Red) { self.does(cx, json!("stop")); } }
        else if ui.press_r(id("speed go", 0), &mut bar, "Start", "play", if self.asks { How::Off } else { How::Main }) { let l = all(self.only); self.does(cx, json!({ "start": l })); }
        if !on && ui.press_r(id("speed past", 0), &mut bar, "Past tests", "log", How::Plain) { self.past = true; }
        let shown = if v["middle"]["n"].as_u64().unwrap_or(0) > 0 { v["middle"].clone() } else { v["last"].as_array().and_then(|l| l.last()).cloned().unwrap_or_default() }; if !on && shown["down"].is_f64() && ui.press_r(id("speed copy", 0), &mut bar, "Copy", "copy", How::Plain) { cx.job("", "", Job::Copy(line(&shown, mega))); cx.say("The result is copied."); }
        if bar.w > 330.0 { let n = v["middle"]["n"].as_u64().unwrap_or(0); let say = if on { String::new() } else if n > 1 { format!("Your speed is the average of {n} places") } else { "On a fast line it takes up to 2 GB for each place.".to_string() }; ui.text(bar, &say, 13.0, t.soft, W, AR); }
        p.cut_top(14.0);

        // What it comes to. While it runs, what goes through just now.
        let (m, phase, now) = (&v["middle"], v["phase"].as_str().unwrap_or(""), v["now"].as_f64().unwrap_or(0.0)); let last = v["last"].as_array().cloned().unwrap_or_default(); let old = last.last().cloned().unwrap_or_default(); let fresh = on || m["n"].as_u64().unwrap_or(0) > 0;
        let get = |k: &str| if fresh { m[k].as_f64() } else { old[k].as_f64() }; let or_now = |k: &str| v[k].as_f64().filter(|x| *x > 0.0).or(v["now"].as_f64()).unwrap_or(0.0); let (mean, peak) = (or_now("mean"), or_now("peak")); let c = p.cut_top(66.0); let w = (c.w / 5.0).min(if c.w > 1080.0 { (c.w / 7.0).clamp(178.0, 250.0) } else { 220.0 });
        for (i, (name, k, ink)) in [("Download", "down", t.rx), ("Upload", "up", t.tx), ("Ping", "ping", 0), ("Jitter", "jitter", 0), ("Packets lost", "loss", 0)].into_iter().enumerate() {
            let q = r(c.x + i as f32 * w, c.y, w - 12.0, c.h); let live = on && phase == k && i < 2; let x = if ink != 0 { ui.dot(q.x + 4.0, q.y + 10.0, 8.0, ink); 16.0 } else { 0.0 }; ui.word(r(q.x + x, q.y, q.w - x, 20.0), name, 13.0, t.soft);
            let n = if live { Some(now) } else { get(k) }; let text = match n { Some(n) if i < 2 => bits(n), Some(n) if i < 4 => millis(n), Some(n) => share(n), None if on && i == 4 => "Not yet".into(), None if i == 4 => if fresh { "Not told".into() } else { "0%".into() }, None if on => "Not yet".into(), None => if i < 2 { "0 Mbit/s".into() } else { "0 ms".into() } };
            ui.text(r(q.x, q.y + 21.0, q.w, 28.0), &text, 21.0, if n.is_none() { t.faint } else { t.ink }, N, AL); if i < 2 { let top = if live { Some(peak) } else { get(["peak_down", "peak_up"][i]) }; let say = match (live, top) { (true, _) => format!("average {}", bits(mean)), (_, Some(p)) => format!("peak {}", bits(p)), _ => String::new() }; ui.word(r(q.x, q.y + 48.0, q.w, 18.0), &say, 12.0, t.faint); } else { let more = match i { 2 => get("low").zip(get("high")).map(|(a, b)| format!("{} to {}", millis(a), millis(b))), 3 => Some("how much the ping varies".into()), _ => Some("of 40 for each place".into()) }; ui.word(r(q.x, q.y + 48.0, q.w, 18.0), &more.unwrap_or_default(), 12.0, t.faint); }
        }
        let mut c = c; c.cut_left(5.0 * w);
        if !on && c.w > 250.0 { if let (Some(down), Some(up), Some(ping)) = (get("down"), get("up"), get("ping")) {
            for (i, (name, n)) in uses(down, up, ping, get("jitter").unwrap_or(0.0), get("loss").unwrap_or(0.0)).into_iter().enumerate() { let q = r(c.x + (i / 2) as f32 * c.w / 2.0, c.y + 4.0 + (i % 2) as f32 * 30.0, c.w / 2.0 - 8.0, 24.0); ui.sign(["close", "min", "check"][n as usize], q.x, q.mid() - 7.0, 14.0, [t.bad, t.fresh, t.good][n as usize]); ui.word(r(q.x + 22.0, q.y, q.w - 22.0, q.h), name, 13.0, t.body); }
        } }
        let c = r(c.right() - 260.0, c.y, 260.0, 66.0);
        if on || !fresh && get("up").is_none() { let say = if on { "Measuring…".into() } else if !fresh && !old.is_null() { format!("Your last test, {}", ago(old["ts"].as_f64().unwrap_or(0.0), cx.now)) } else { String::new() }; ui.text(r(c.right() - 260.0, c.y, 260.0, 20.0), &say, 13.0, t.soft, W, AR); }
        p.cut_top(10.0);
        // The rest of it, small: what a page has to wait for, and what happens while the line is full.
        let more = |k: &str| get(k).and_then(|n| get("ping").map(|p| (n, (n - p).max(0.0)))); let ms = |k: &str| get(k).map(millis); let l: Vec<(&str, Option<String>, bool, &str)> = vec![
            ("Ping, line full down", more("ping_down").map(|(n, m)| format!("{}, {}", millis(n), load(m).0)), more("ping_down").is_some_and(|m| !load(m.1).1), "The ping while something downloads. Much more than without: calls and games stutter then."),
            ("Ping, line full up", more("ping_up").map(|(n, m)| format!("{}, {}", millis(n), load(m).0)), more("ping_up").is_some_and(|m| !load(m.1).1), "The ping while something is sent, such as a backup."),
            ("Evenness", get("steady").map(|v| format!("{:.0}%", v * 100.0)), get("steady").is_some_and(|v| v < 0.6), "100% means the same speed in every second."),
            ("Finding a name", ms("dns"), get("dns").is_some_and(|v| v > 120.0), "How long the name server takes for an address it is asked for."), ("Opening a connection", ms("connect"), false, "Until the server says yes."), ("First answer", ms("ready"), false, "Name, connection, encryption and the first answer together: what a new page waits for."),
            ("Data used", get("used").filter(|v| *v > 0.0).map(bytes), false, "What this test sent and received."), ("Your provider", v["provider"].as_str().map(String::from), false, "Who the line belongs to, as the other end sees it.")];
        // While it runs all of them have their place already, so nothing moves when they come.
        let l: Vec<_> = l.into_iter().filter(|x| on || x.1.is_some()).collect();
        if !l.is_empty() && p.h > 260.0 { let n = ((p.w / 172.0) as usize).clamp(2, l.len().max(2)); let n = n.min(l.len().div_ceil(2).max(4)); let rows = l.len().div_ceil(n).min(2); ui.line(p.x, p.y, p.w); let c = p.cut_top(10.0 + rows as f32 * 46.0); for (i, (name, v, bad, say)) in l.iter().take(n * rows).enumerate() { let q = r(c.x, c.y + 10.0 + (i / n) as f32 * 46.0, c.w, 40.0).col(i % n, n, 14.0); ui.word(r(q.x, q.y, q.w, 18.0), name, 12.0, t.soft); let none = v.is_none(); let v = v.as_deref().unwrap_or("Not yet"); ui.text(r(q.x, q.y + 18.0, q.w, 20.0), v, 13.5, if none { t.faint } else if *bad { t.bad } else { t.ink }, if *name == "Your provider" { W } else { N }, AL); if q.has(ui.mouse) { ui.tip(&[(v.into(), 0, true), (say.to_string(), 0, false)]); } } ui.line(p.x, p.y, p.w); p.cut_top(10.0); }
        let names = p.cut_low(24.0); let g = p;

        // A field of dots. Each place has its own part of it, and what was tested before lies there until a new one begins.
        let list: Vec<String> = v["list"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect(); let curve = v["curve"].as_array().cloned().unwrap_or_default();
        let test = !list.is_empty() && !curve.is_empty() || on; let mut l: Vec<[f64; 2]>;
        if test {
            let n = list.len().max(1); l = vec![[0.0; 2]; n * EACH]; let mut had = vec![0usize; n];
            for c in &curve { let (i, up, v) = (c[0].as_u64().unwrap_or(0) as usize, c[1] == 1, c[2].as_f64().unwrap_or(0.0)); if i < n && had[i] < EACH { l[i * EACH + had[i]][up as usize] = v; had[i] += 1; } }
        } else { l = last.iter().rev().take(30).rev().map(|t| [t["down"].as_f64().unwrap_or(0.0), t["up"].as_f64().unwrap_or(0.0)]).collect(); while l.len() < 30 { l.insert(0, [0.0; 2]); } }
        // One scale for both ways, all places, the field and the bars: the same speed is as high everywhere. While the test runs it already has room for what this line did before, so it seldom moves.
        let most = { let had = |k: &str| last.iter().rev().take(5).filter_map(|t| t[k].as_f64()).fold(0.0, f64::max); let field = if test { l.iter().map(|p| p[0].max(p[1])).fold(0.0, f64::max) } else { 0.0 }; roof(PLACES.iter().flat_map(|p| ["down", "up", "peak_down", "peak_up"].map(|k| v["results"][p.0][k].as_f64())).flatten().fold(field.max(if on { peak.max(now).max(had("peak_down")).max(had("peak_up")).max(had("down")) } else { 1.0 }), f64::max)) };
        if g.h > 40.0 {
            let most = if test { most } else { 1.0 };
            let stamp = id("", (most as i64, l.iter().map(|p| ((p[0] / 1e5) as i64, (p[1] / 1e5) as i64)).collect::<Vec<_>>(), (t.rx, t.tx, t.grid, g.w as i32, g.h as i32, (ui.scale * 100.0) as i32)));
            // Twice as large as the dots of small charts.
            let pic = ui.kept(id("speed field", 0), stamp, |k| chart::dots(&l, (g.w / 2.0, g.h / 2.0), k * 2.0, most, t.pair())); ui.picture(g, pic, true, 0);
            if test { let n = list.len(); let w = g.w / n as f32; for (i, k) in list.iter().enumerate() { let x = g.x + i as f32 * w; if i > 0 { ui.rect(r(x.round(), g.y, 1.0, g.h + 24.0), t.hair2, 0, 0.0); } let name = PLACES.iter().find(|p| p.0 == k).map_or("", |p| p.1); let here = on && v["at"] == json!(k); ui.tester(k, r(x + 10.0, names.y + 5.0, 18.0, 18.0)); ui.word(r(x + 35.0, names.y + 4.0, w - 45.0, 20.0), &if here { format!("{name}, {}", match phase { "down" => "download", "up" => "upload", _ => "ping" }) } else { name.into() }, 13.0, if here { t.ink } else { t.soft }); }
                for (k, y) in [(1.0, g.y + 4.0), (0.5, g.y + g.h / 2.0 - 10.0)] { let s = bits(most * k); let w = wide(&s, 12.0, N) + 14.0; let q = r(g.right() - w - 2.0, y, w, 20.0); ui.rect(q, t.panel | 0xff00_0000, t.hair, 6.0); ui.text(q, &s, 12.0, t.soft, N, AC); } }
            else {
                ui.word(r(names.x, names.y + 4.0, names.w, 20.0), if last.is_empty() { "Press Start. Every test is written down here." } else { "Your tests, the newest at the right" }, 13.0, t.soft);
                if g.has(ui.mouse) && !last.is_empty() { let i = ((ui.mouse.0 - g.x) / g.w * 30.0) as usize; let miss = 30usize.saturating_sub(last.len()); if i >= miss { if let Some(o) = last.get(last.len().saturating_sub(30) + i - miss) { let f = |k: &str| o[k].as_f64().unwrap_or(0.0); ui.tip(&[(day(f("ts")), 0, false), (format!("{} down", bits(f("down"))), t.rx, false), (format!("{} up", bits(f("up"))), t.tx, false), (format!("{} ping, {} jitter", millis(f("ping")), millis(f("jitter"))), 0, false), (format!("{} of the packets lost", share(f("loss"))), 0, false)]); } } }
            }
        }

        // What each place says.
        for (i, (k, name, about)) in PLACES.into_iter().enumerate() {
            let c = low.col(i, 3, 12.0); ui.panel(c); let q = c.inset(17.0, 13.0); let x = &v["results"][k]; let here = on && v["at"] == json!(k); let waits = on && !here && x.is_null() && v["list"].as_array().is_some_and(|l| l.contains(&json!(k))); ui.tester(k, r(q.x, q.y + 3.0, 34.0, 34.0)); let head = r(q.x + 45.0, q.y, q.w - 45.0, q.h); ui.text(r(head.x, q.y, q.w * 0.4, 22.0), name, 15.0, t.ink, B, AL);
            if let Some(n) = x["ping"].as_f64() { let mut s = millis(n); if let Some(j) = x["jitter"].as_f64() { s += &format!(" ±{}", millis(j)); } if let Some(l) = x["loss"].as_f64() { s += &format!(", {} lost", share(l)); } ui.num(r(q.right() - 220.0, q.y, 220.0, 22.0), &s, 12.5, t.soft); }
            let error = x["error"].as_str(); ui.word(r(head.x, q.y + 22.0, head.w, 18.0), x["server"].as_str().filter(|s| !s.is_empty()).unwrap_or(about), 12.5, t.soft);
            if let Some(e) = error { ui.para(r(q.x, q.y + 52.0, q.w, 0.0), e, 13.0, t.bad); continue; }
            for (j, (what, ink)) in [("down", t.rx), ("up", t.tx)].into_iter().enumerate() {
                let y = q.y + 54.0 + j as f32 * ((q.h - 54.0) / 2.0).min(48.0); let live = here && phase == what; let one = |k: &str, l: f64| if live { Some(l) } else { x[k].as_f64() }; let (avg, top) = (one(what, mean), one(["peak_down", "peak_up"][j], peak));
                let none = if here || waits { "Not yet" } else if x.is_object() { "Not told" } else { &bits(0.0) }; ui.word(r(q.x, y, 74.0, 20.0), if j == 0 { "Download" } else { "Upload" }, 13.0, if live { t.ink } else { t.soft }); let half = ((q.w - 74.0) / 2.0).min(210.0);
                for (n, (word, n_)) in [(if half > 156.0 { "average" } else { "avg" }, avg), ("peak", top)].into_iter().enumerate() { let right = q.right() - (1 - n) as f32 * half; let s = n_.map_or_else(|| none.to_string(), bits); let w = wide(&s, 12.5, N); ui.num(r(right - w - 4.0, y, w + 4.0, 20.0), &s, 12.5, if n_.is_none() { t.faint } else if n == 0 { t.ink } else { t.body }); ui.text(r(right - half + 4.0, y, half - w - 11.0, 20.0), word, 12.0, t.faint, W, AR); }
                let to = |v: Option<f64>| (v.unwrap_or(0.0) / most).clamp(0.0, 1.0) as f32; let at = r(q.x, y + 24.0, q.w, 5.0); let (a, b) = (ui.eased(id("speed avg", (i, j)), to(if live { Some(now) } else { avg })), ui.eased(id("speed top", (i, j)), to(top))); ui.meter(at, b as f64, thin(ink, 0.35)); let w = at.w * a; if w > 0.4 { ui.rect(r(at.x, at.y, w.max(2.0), at.h), ink, 0, 2.5); }
            }
        }
        if !self.bad.is_empty() { let bad = std::mem::take(&mut self.bad); cx.say(bad); }
    }
    fn unit(&mut self, ui: &mut Ui, cx: &mut Cx, bar: &mut R) { if let Some(i) = ui.pick_r("speed unit", bar, &UNITS, self.mega as usize) { self.mega = i == 1; cx.save("speedUnit", &json!(UNITS[i])); } }
    /// All tests that were made, here and on the server.
    fn before(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let t = ui.t; let mega = self.mega; let last = self.v["last"].as_array().cloned().unwrap_or_default(); ui.panel(at); let mut p = at.inset(17.0, 14.0); let mut bar = p.cut_top(38.0);
        if ui.press_l(id("speed back", 0), &mut bar, "Back", "back", How::Plain) { self.past = false; } self.unit(ui, cx, &mut bar);
        { let say = "Start when the page opens"; let w = wide(say, 13.0, W); let on = self.auto; if ui.toggle(id("speed auto", 0), bar.right(), bar.mid(), on, true, say) { self.auto = !on; cx.save("speedAuto", &json!(!on)); } ui.word(r(bar.right() - 48.0 - w, bar.y, w + 4.0, bar.h), say, 13.0, t.soft); bar.cut_right(66.0 + w); }
        let loads = cx.runs("speed", "load"); if ui.press_r(id("speed load", 0), &mut bar, if loads { "Loading…" } else { "Load from the server" }, "down", if loads { How::Off } else { How::Plain }) { cx.job("speed", "load", Job::Tool(json!({ "speed": "load" }))); }
        let keeps = self.v["keeps"] == true; let (_, hit) = ui.tick(id("speed keep", 0), bar.x + 8.0, bar.mid() - 12.0, keeps, !cx.runs("speed", "keep"), "Keep my tests on the server too"); if hit.over { ui.tip(&[("Then you can load them again later, without an account too.".into(), 0, false), ("What is sent is what stands in this list, signed by this computer.".into(), 0, false)]); }
        if hit.click { self.v["keeps"] = json!(!keeps); cx.job("speed", "keep", Job::Tool(json!({ "speed": { "keep": !keeps } }))); }
        p.cut_top(12.0); if last.is_empty() { ui.none(p, "No test was made yet. If the server has some of you, load them from there."); } else {
            // From the left, what matters less is missing where it is narrow.
            let f = |o: &Value, k: &str, say: &dyn Fn(f64) -> String| o[k].as_f64().map_or("0".to_string(), say); let speed = |v: f64| told(v, mega);
            let mut cols: Vec<(&str, f32, u32)> = vec![("When", 1.5, 0), ("Download, average", 1.2, t.rx), ("Peak", 1.0, 0), ("Upload, average", 1.2, t.tx), ("Peak", 1.0, 0), ("Ping", 0.7, 0)]; if p.w > 860.0 { cols.push(("Jitter", 0.7, 0)); cols.push(("Lost", 0.6, 0)); } if p.w > 1040.0 { cols.push(("Measured at", 1.9, 0)); }
            let sum: f32 = cols.iter().map(|c| c.1).sum(); let wide_all = p.w - 60.0; let mut xs = vec![]; let mut x = p.x + 10.0; for c in &cols { let w = c.1 / sum * wide_all; xs.push((x, w - 12.0)); x += w; }
            let head = p.cut_top(26.0); for ((name, _, ink), (x, w)) in cols.iter().zip(&xs) { let dx = if *ink != 0 { ui.dot(x + 4.0, head.mid(), 8.0, *ink); 14.0 } else { 0.0 }; ui.word(r(x + dx, head.y, w - dx, head.h), name, 12.5, t.soft); } ui.line(p.x, p.y, p.w); p.cut_top(4.0);
            // One of them is open and shows each place by itself.
            let stamp = |o: &Value| o["ts"].as_f64().unwrap_or(0.0) as i64; let open = self.open.unwrap_or_else(|| last.last().map_or(0, stamp));
            if open != 0 && !self.had.contains_key(&open) { self.had.insert(open, Value::Null); cx.job("speed", "does", Job::Tool(json!({ "speed": { "places": open } }))); }
            let said: Vec<(&str, &str, Value)> = PLACES.iter().filter_map(|p| self.had.get(&open).map(|h| h[p.0].clone()).filter(|v| v.is_object()).map(|v| (p.0, p.1, v))).collect(); const ONE: f32 = 88.0; let more = if open == 0 { 0.0 } else if said.is_empty() { 40.0 } else { said.len() as f32 * ONE + 8.0 }; let mut press = None;
            ui.scroll(id("speed tests", 0), p, last.len() as f32 * 40.0 + more, |ui, p| { let mut y = p.y; for o in last.iter().rev() {
                let ts = stamp(o); let here = ts == open; let c = r(p.x, y, p.w - 14.0, 38.0); y += 40.0; let under = r(c.x, y, c.w, more); if here { y += more; } if !ui.seen(r(c.x, c.y, c.w, if here { 40.0 + more } else { 38.0 })) { continue; } let when = day(ts as f64); let hit = ui.spot_on(id("speed test", ts), c, &when, 8.0, if here { t.lit() } else { 0 }, t.raise, here);
                let l = [when.clone(), f(o, "down", &speed), f(o, "peak_down", &speed), f(o, "up", &speed), f(o, "peak_up", &speed), f(o, "ping", &millis), f(o, "jitter", &millis), f(o, "loss", &share)];
                for (n, ((x, w), s)) in xs.iter().zip(&l).enumerate() { ui.text(r(*x, c.y, *w, c.h), s, if n == 0 { 13.5 } else { 13.0 }, if matches!(n, 0 | 1 | 3) { t.ink } else { t.body }, if n == 0 { W } else { N }, AL); }
                if let Some((x, _)) = xs.get(8) { for (i, k) in PLACES.iter().filter(|p| o["of"].as_array().is_some_and(|l| l.iter().any(|x| x == p.0))).enumerate() { let q = r(x + i as f32 * 28.0, c.mid() - 10.0, 20.0, 20.0); ui.tester(k.0, q); if q.has(ui.mouse) { ui.tip(&[(k.1.into(), 0, false)]); } } }
                let sent = o["sent"] == true; if sent { ui.sign("check", c.right() - 52.0, c.mid() - 7.0, 14.0, t.good); if hit.over && ui.mouse.0 > c.right() - 60.0 && ui.mouse.0 < c.right() - 32.0 { ui.tip(&[("On the server too".into(), 0, false)]); } } ui.sign(if here { "min" } else { "down" }, c.right() - 26.0, c.mid() - 7.0, 14.0, t.soft);
                if hit.click { press = Some(if here { 0 } else { ts }); } if hit.right { let mut s = format!("{}: {} down (peak {}), {} up (peak {}), {} ping", l[0], l[1], l[2], l[3], l[4], l[5]); if here { for (_, name, v) in &said { s += &format!("\n{name}: {} down (peak {}), {} up (peak {}), {} ping, {} jitter, {} lost", f(v, "down", &speed), f(v, "peak_down", &speed), f(v, "up", &speed), f(v, "peak_up", &speed), f(v, "ping", &millis), f(v, "jitter", &millis), f(v, "loss", &share)); } } cx.menu(ui.mouse, vec![crate::menu::item("copy", "Copy this test", crate::menu::Act::Copy(s))]); }
                if !here { continue; } if said.is_empty() { ui.word(r(under.x + 10.0, under.y, under.w, 32.0), "Of this test only the average was kept.", 13.0, t.soft); continue; }
                for (i, (k, name, v)) in said.iter().enumerate() {
                    // In the same columns as the average above, and below that the rest of it.
                    let q = r(under.x, under.y + 4.0 + i as f32 * ONE, under.w, ONE - 6.0); ui.rect(q, 0, t.hair, 9.0); let w = xs[0].1; ui.tester(k, r(q.x + 10.0, q.y + 10.0, 24.0, 24.0)); ui.text(r(q.x + 44.0, q.y + 4.0, w - 34.0, 18.0), name, 13.5, t.ink, B, AL); ui.word(r(q.x + 44.0, q.y + 21.0, w - 34.0, 17.0), v["server"].as_str().unwrap_or(""), 12.0, t.soft);
                    if let Some(e) = v["error"].as_str() { ui.word(r(xs[1].0, q.y + 6.0, q.right() - xs[1].0 - 10.0, 30.0), e, 13.0, t.bad); continue; }
                    let or = |k: &str, say: &dyn Fn(f64) -> String| v[k].as_f64().map_or("Not told".to_string(), say); let l = [or("down", &speed), or("peak_down", &speed), or("up", &speed), or("peak_up", &speed), or("ping", &millis), or("jitter", &millis), or("loss", &share)];
                    for (n, ((x, w), s)) in xs.iter().skip(1).zip(&l).enumerate() { ui.text(r(*x, q.y + 4.0, *w, 34.0), s, 13.0, if n == 0 || n == 2 { t.ink } else { t.body }, N, AL); }
                    let mut rest = vec![]; if xs.len() < 7 { rest.push(("Jitter", l[5].clone())); rest.push(("Lost", l[6].clone())); } let two = |a: &str, b: &str| v[a].as_f64().zip(v[b].as_f64()).map_or("Not told".to_string(), |(a, b)| format!("{} to {}", millis(a), millis(b)));
                    rest.extend([("Ping, from to", two("low", "high")), ("Line full down", or("ping_down", &millis)), ("Line full up", or("ping_up", &millis)), ("Evenness", or("steady", &|v| format!("{:.0}%", v * 100.0))), ("Finding a name", or("dns", &millis)), ("Connecting", or("connect", &millis)), ("First answer", or("ready", &millis)), ("Data used", or("used", &bytes))]);
                    let c = r(q.x + 44.0, q.y + 42.0, q.w - 54.0, 34.0); let n = rest.len().min((c.w / 92.0) as usize).max(1); for (i, (name, s)) in rest.iter().take(n).enumerate() { let q = c.col(i, n, 8.0); ui.word(r(q.x, q.y, q.w, 16.0), name, 11.5, t.soft); ui.text(r(q.x, q.y + 16.0, q.w, 18.0), s, 12.5, t.body, N, AL); }
                }
            } }); if let Some(ts) = press { self.open = Some(ts); }
        }
        if !self.bad.is_empty() { let bad = std::mem::take(&mut self.bad); cx.say(bad); }
    }
}

#[test]
fn says_it_like_the_provider() { assert_eq!([bits(0.0), bits(9.44e6), bits(2.713e8), bits(1.236e9), millis(4.13), millis(38.2)], ["0 Mbit/s", "9.4 Mbit/s", "271 Mbit/s", "1.24 Gbit/s", "4.1 ms", "38 ms"]); assert_eq!([told(0.0, true), told(2.713e8, true), told(1.2e10, true), told(9.44e6, false)], ["0 MB/s", "33.9 MB/s", "1.50 GB/s", "9.4 Mbit/s"]); }
#[test]
fn a_scale_is_round_and_above() { assert_eq!([roof(1.0), roof(2.71e8), roof(3.0e8), roof(8.1e6), roof(0.0)], [1.0, 3.2e8, 3.2e8, 1e7, 1.0]); }
#[test]
fn says_what_a_line_is_good_for() {
    assert_eq!(uses(3e8, 1e8, 5.0, 1.0, 0.0).map(|u| u.1), [2, 2, 2, 2]); assert_eq!(uses(3e8, 1e8, 90.0, 12.0, 0.0).map(|u| u.1), [2, 1, 1, 2]); assert_eq!(uses(1e6, 1e5, 400.0, 90.0, 0.2).map(|u| u.1), [0; 4]);
    assert_eq!((load(1.0).0, load(500.0), share(0.025), share(0.0)), ("very good", ("bad", false), "2.5%".into(), "0%".into()));
}
