//! How fast the internet is: three places measure it one after another, and the middle of them counts.
use crate::{chart::{self, Kind}, kit::*, scene::*, shell::{Answer, Cx, Job}, text::*};
use serde_json::{json, Value};

const PLACES: [(&str, &str, &str); 3] = [("cloudflare", "Cloudflare", "In more than 300 cities"), ("speedtest", "Speedtest", "The server that is nearest, by Ookla"), ("fast", "Fast", "Where films of Netflix come from")];
/// As many points as one place gives when it is done.
const EACH: usize = 65;
#[derive(Default)]
pub struct Speed { v: Value, /** One of the places. None: all of them. */ pub only: Option<usize>, bad: String, asks: bool }

/// Bits in a second, the way lines are sold.
pub fn bits(v: f64) -> String { let m = v / 1e6; if m >= 1000.0 { format!("{:.2} Gbit/s", m / 1000.0) } else if m >= 100.0 { format!("{m:.0} Mbit/s") } else if m > 0.0 { format!("{m:.1} Mbit/s") } else { "0 Mbit/s".into() } }
fn share(v: f64) -> String { if v <= 0.0 { "0%".into() } else { format!("{:.1}%", v * 100.0) } }
fn millis(v: f64) -> String { if v < 10.0 { format!("{v:.1} ms") } else { format!("{v:.0} ms") } }

/// How much longer a small request waits while the line is full, as a word.
fn load(more: f64) -> (&'static str, bool) { if more < 5.0 { ("very good", true) } else if more < 30.0 { ("good", true) } else if more < 60.0 { ("fair", true) } else if more < 200.0 { ("poor", false) } else { ("bad", false) } }
/// What the line is good for: 0 no, 1 just so, 2 yes.
fn uses(down: f64, up: f64, ping: f64, jitter: f64, loss: f64) -> [(&'static str, u8); 4] {
    let of = |all: &[bool], some: &[bool]| if all.iter().all(|b| *b) { 2 } else if some.iter().all(|b| *b) { 1 } else { 0 };
    [("Films in 4K", of(&[down > 5e7], &[down > 2.5e7])), ("Video calls", of(&[down > 8e6, up > 4e6, ping < 80.0, jitter < 20.0, loss < 0.01], &[down > 2e6, up > 1.5e6, ping < 200.0, jitter < 50.0, loss < 0.03])),
     ("Online games", of(&[down > 1e7, ping < 45.0, jitter < 10.0, loss < 0.005], &[down > 3e6, ping < 100.0, jitter < 30.0, loss < 0.02])), ("Sending large files", of(&[up > 4e7], &[up > 1e7]))]
}

impl Speed {
    pub fn setting(&mut self, v: &Value) { self.only = PLACES.iter().position(|p| Some(p.0) == v.as_str()); }
    pub fn got(&mut self, cx: &mut Cx, a: Answer) { self.asks = false; match a { Answer::Json(v) => { self.bad.clear(); self.v = v; } Answer::Bad(e) => { self.bad = e; cx.stale("speed", "state"); } _ => {} } }
    fn does(&mut self, cx: &mut Cx, v: Value) { self.asks = true; cx.job("speed", "does", Job::Tool(json!({ "speed": v }))); }
    pub fn draw(&mut self, ui: &mut Ui, cx: &mut Cx, at: R) {
        let on = self.v["on"] == true; if !self.asks { cx.every("speed", "state", if on { 0.2 } else { 15.0 }, || Job::Tool(json!({ "speed": null }))); } if on || self.asks { ui.again(0.1); }
        let t = ui.t; let v = self.v.clone(); let mut at = at; let low = at.cut_low(if at.h > 800.0 { 196.0 } else { 172.0 }); at.cut_low(12.0);
        ui.panel(at); let mut p = at.inset(17.0, 14.0); let mut bar = p.cut_top(38.0);
        let mut names = vec!["All, one by one"]; names.extend(PLACES.iter().map(|p| p.1));
        if let Some(i) = ui.pick_l("speed at", &mut bar, &names, self.only.map_or(0, |i| i + 1)) { self.only = i.checked_sub(1); cx.save("speedAt", &json!(self.only.map_or("all", |i| PLACES[i].0))); }
        if on { if ui.press_r(id("speed stop", 0), &mut bar, "Stop", "pause", How::Red) { self.does(cx, json!("stop")); } }
        else if ui.press_r(id("speed go", 0), &mut bar, "Start", "play", if self.asks { How::Off } else { How::Main }) { let l: Vec<&str> = PLACES.iter().enumerate().filter(|(i, _)| self.only.is_none_or(|o| o == *i)).map(|p| p.1.0).collect(); self.does(cx, json!({ "start": l })); }
        if bar.w > 300.0 { let n = v["middle"]["n"].as_u64().unwrap_or(0); let say = if on { String::new() } else if n > 1 { format!("Your speed is the average of {n} places") } else { "On a fast line it takes up to 2 GB for each place.".to_string() }; ui.text(bar, &say, 13.0, t.soft, W, AR); }
        p.cut_top(14.0);

        // What it comes to. While it runs, what goes through just now.
        let (m, phase, now) = (&v["middle"], v["phase"].as_str().unwrap_or(""), v["now"].as_f64().unwrap_or(0.0)); let last = v["last"].as_array().cloned().unwrap_or_default(); let old = last.last().cloned().unwrap_or_default(); let fresh = on || m["n"].as_u64().unwrap_or(0) > 0;
        let get = |k: &str| if fresh { m[k].as_f64() } else { old[k].as_f64() }; let c = p.cut_top(66.0); let w = (c.w / 5.0).min(if c.w > 1080.0 { (c.w / 7.0).clamp(178.0, 250.0) } else { 220.0 });
        for (i, (name, k, ink)) in [("Download", "down", t.rx), ("Upload", "up", t.tx), ("Ping", "ping", 0), ("Jitter", "jitter", 0), ("Packets lost", "loss", 0)].into_iter().enumerate() {
            let q = r(c.x + i as f32 * w, c.y, w - 12.0, c.h); let live = on && phase == k; let x = if ink != 0 { ui.dot(q.x + 4.0, q.y + 10.0, 8.0, ink); 16.0 } else { 0.0 }; ui.word(r(q.x + x, q.y, q.w - x, 20.0), name, 13.0, t.soft);
            let n = if live { Some(now) } else { get(k) }; let text = match n { Some(n) if i < 2 => bits(n), Some(n) if i < 4 => millis(n), Some(n) => share(n), None if on && i == 4 => "Not yet".into(), None if i == 4 => if fresh { "Not told".into() } else { "0%".into() }, None if on && i < 2 => "Not yet".into(), None => if i < 2 { "0 Mbit/s".into() } else { "0 ms".into() } };
            ui.text(r(q.x, q.y + 21.0, q.w, 28.0), &text, 21.0, if n.is_none() { t.faint } else { t.ink }, N, AL); if i < 2 { if let Some(n) = n { ui.word(r(q.x, q.y + 48.0, q.w, 18.0), &format!("{} in a second", bytes(n / 8.0)), 12.0, t.faint); } } else { let more = match i { 2 => get("low").zip(get("high")).map(|(a, b)| format!("{} to {}", millis(a), millis(b))), 3 => Some("how much the ping varies".into()), _ => Some("of 40 for each place".into()) }; ui.word(r(q.x, q.y + 48.0, q.w, 18.0), &more.unwrap_or_default(), 12.0, t.faint); }
        }
        let mut c = c; c.cut_left(5.0 * w);
        if !on && c.w > 250.0 { if let (Some(down), Some(up), Some(ping)) = (get("down"), get("up"), get("ping")) {
            for (i, (name, n)) in uses(down, up, ping, get("jitter").unwrap_or(0.0), get("loss").unwrap_or(0.0)).into_iter().enumerate() { let q = r(c.x + (i / 2) as f32 * c.w / 2.0, c.y + 4.0 + (i % 2) as f32 * 30.0, c.w / 2.0 - 8.0, 24.0); ui.sign(["close", "min", "check"][n as usize], q.x, q.mid() - 7.0, 14.0, [t.bad, t.fresh, if t.dark { 0xff4cc38a } else { 0xff1c8a56 }][n as usize]); ui.word(r(q.x + 22.0, q.y, q.w - 22.0, q.h), name, 13.0, t.body); }
        } }
        let c = r(c.right() - 260.0, c.y, 260.0, 66.0);
        if on || !fresh && get("up").is_none() { let say = if on { "Measuring…".into() } else if !fresh && !old.is_null() { format!("Your last test, {}", ago(old["ts"].as_f64().unwrap_or(0.0), cx.now)) } else { String::new() }; ui.text(r(c.right() - 260.0, c.y, 260.0, 20.0), &say, 13.0, t.soft, W, AR); }
        p.cut_top(10.0);
        // The rest of it, small: what a page has to wait for, and what happens while the line is full.
        let more = |k: &str| get(k).and_then(|n| get("ping").map(|p| (n, (n - p).max(0.0)))); let ms = |k: &str| get(k).map(millis); let l: Vec<(&str, Option<String>, bool, &str)> = vec![
            ("Ping, line full down", more("ping_down").map(|(n, m)| format!("{}, {}", millis(n), load(m).0)), more("ping_down").is_some_and(|m| !load(m.1).1), "The ping while something downloads. Much more than without: calls and games stutter then."),
            ("Ping, line full up", more("ping_up").map(|(n, m)| format!("{}, {}", millis(n), load(m).0)), more("ping_up").is_some_and(|m| !load(m.1).1), "The ping while something is sent, such as a backup."),
            ("Best second down", get("peak_down").map(bits), false, "The fastest second of the download."), ("Best second up", get("peak_up").map(bits), false, "The fastest second of the upload."),
            ("Evenness", get("steady").map(|v| format!("{:.0}%", v * 100.0)), get("steady").is_some_and(|v| v < 0.6), "100% means the same speed in every second."),
            ("Finding a name", ms("dns"), get("dns").is_some_and(|v| v > 120.0), "How long the name server takes for an address it is asked for."), ("Opening a connection", ms("connect"), false, "Until the server says yes."), ("First answer", ms("ready"), false, "Name, connection, encryption and the first answer together: what a new page waits for."),
            ("Data used", get("used").filter(|v| *v > 0.0).map(bytes), false, "What this test sent and received."), ("Your provider", v["provider"].as_str().map(String::from), false, "Who the line belongs to, as the other end sees it.")];
        let l: Vec<_> = l.into_iter().filter(|x| x.1.is_some()).collect();
        if !l.is_empty() && p.h > 260.0 { let n = ((p.w / 172.0) as usize).clamp(2, l.len().max(2)); let n = n.min(l.len().div_ceil(2).max(4)); let rows = l.len().div_ceil(n).min(2); ui.line(p.x, p.y, p.w); let c = p.cut_top(10.0 + rows as f32 * 46.0); for (i, (name, v, bad, say)) in l.iter().take(n * rows).enumerate() { let q = r(c.x, c.y + 10.0 + (i / n) as f32 * 46.0, c.w, 40.0).col(i % n, n, 14.0); ui.word(r(q.x, q.y, q.w, 18.0), name, 12.0, t.soft); let v = v.as_deref().unwrap_or(""); ui.text(r(q.x, q.y + 18.0, q.w, 20.0), v, 13.5, if *bad { t.bad } else { t.ink }, if *name == "Your provider" { W } else { N }, AL); if q.has(ui.mouse) { ui.tip(&[(v.into(), 0, true), (say.to_string(), 0, false)]); } } ui.line(p.x, p.y, p.w); p.cut_top(10.0); }
        let names = p.cut_low(24.0); let g = p;

        // A field of dots. Each place has its own part of it, and what was tested before lies there until a new one begins.
        let list: Vec<String> = v["list"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect(); let curve = v["curve"].as_array().cloned().unwrap_or_default();
        let test = !list.is_empty() && !curve.is_empty() || on; let mut l: Vec<[f64; 2]>;
        if test {
            let n = list.len().max(1); l = vec![[0.0; 2]; n * EACH]; let mut had = vec![0usize; n];
            for c in &curve { let (i, up, v) = (c[0].as_u64().unwrap_or(0) as usize, c[1] == 1, c[2].as_f64().unwrap_or(0.0)); if i < n && had[i] < EACH { l[i * EACH + had[i]][up as usize] = v; had[i] += 1; } }
        } else { l = last.iter().rev().take(30).rev().map(|t| [t["down"].as_f64().unwrap_or(0.0), t["up"].as_f64().unwrap_or(0.0)]).collect(); while l.len() < 30 { l.insert(0, [0.0; 2]); } }
        if g.h > 40.0 {
            let stamp = id("", (l.iter().map(|p| ((p[0] / 1e5) as i64, (p[1] / 1e5) as i64)).collect::<Vec<_>>(), (t.rx, t.tx, t.grid, g.w as i32, g.h as i32, (ui.scale * 100.0) as i32)));
            // Twice as large as the dots of small charts.
            let pic = ui.kept(id("speed field", 0), stamp, |k| chart::wave(&l, (g.w / 2.0, g.h / 2.0), k * 2.0, Kind::Dots, t.pair())); ui.picture(g, pic, true, 0);
            if test { let n = list.len(); let w = g.w / n as f32; for (i, k) in list.iter().enumerate() { let x = g.x + i as f32 * w; if i > 0 { ui.rect(r(x.round(), g.y, 1.0, g.h + 24.0), t.hair2, 0, 0.0); } let name = PLACES.iter().find(|p| p.0 == k).map_or("", |p| p.1); let here = on && v["at"] == json!(k); ui.word(r(x + 10.0, names.y + 4.0, w - 20.0, 20.0), &if here { format!("{name}, {}", match phase { "down" => "download", "up" => "upload", _ => "ping" }) } else { name.into() }, 13.0, if here { t.ink } else { t.soft }); } }
            else {
                ui.word(r(names.x, names.y + 4.0, names.w, 20.0), if last.is_empty() { "Press Start. Every test is written down here." } else { "Your tests, the newest at the right" }, 13.0, t.soft);
                if g.has(ui.mouse) && !last.is_empty() { let i = ((ui.mouse.0 - g.x) / g.w * 30.0) as usize; let miss = 30usize.saturating_sub(last.len()); if i >= miss { if let Some(o) = last.get(last.len().saturating_sub(30) + i - miss) { let f = |k: &str| o[k].as_f64().unwrap_or(0.0); ui.tip(&[(day(f("ts")), 0, false), (format!("{} down", bits(f("down"))), t.rx, false), (format!("{} up", bits(f("up"))), t.tx, false), (format!("{} ping, {} jitter", millis(f("ping")), millis(f("jitter"))), 0, false), (format!("{} of the packets lost", share(f("loss"))), 0, false)]); } } }
            }
        }

        // What each place says, all of them on one scale.
        let most = PLACES.iter().filter_map(|p| v["results"][p.0]["down"].as_f64()).fold(1.0, f64::max).max(PLACES.iter().filter_map(|p| v["results"][p.0]["up"].as_f64()).fold(1.0, f64::max));
        for (i, (k, name, about)) in PLACES.into_iter().enumerate() {
            let c = low.col(i, 3, 12.0); ui.panel(c); let q = c.inset(17.0, 13.0); let x = &v["results"][k]; let here = on && v["at"] == json!(k); ui.text(r(q.x, q.y, q.w * 0.5, 22.0), name, 15.0, t.ink, B, AL);
            if let Some(n) = x["ping"].as_f64() { let mut s = millis(n); if let Some(j) = x["jitter"].as_f64() { s += &format!(" ±{}", millis(j)); } if let Some(l) = x["loss"].as_f64() { s += &format!(", {} lost", share(l)); } ui.num(r(q.right() - 220.0, q.y, 220.0, 22.0), &s, 12.5, t.soft); }
            let error = x["error"].as_str(); ui.word(r(q.x, q.y + 23.0, q.w, 18.0), x["server"].as_str().filter(|s| !s.is_empty()).unwrap_or(about), 12.5, t.soft);
            if let Some(e) = error { ui.para(r(q.x, q.y + 52.0, q.w, 0.0), e, 13.0, t.bad); continue; }
            for (j, (what, ink)) in [("down", t.rx), ("up", t.tx)].into_iter().enumerate() {
                let y = q.y + 54.0 + j as f32 * ((q.h - 54.0) / 2.0).min(48.0); let n = x[what].as_f64().or((here && phase == what).then_some(now)); ui.word(r(q.x, y, 100.0, 20.0), if j == 0 { "Download" } else { "Upload" }, 13.0, t.soft);
                ui.num(r(q.right() - 160.0, y, 160.0, 20.0), &n.map_or_else(|| if here { "Not yet".into() } else if x.is_object() { "Not told".into() } else { "0 Mbit/s".into() }, bits), 13.5, if n.is_some() { t.ink } else { t.faint }); ui.meter(r(q.x, y + 24.0, q.w, 5.0), n.unwrap_or(0.0) / most.max(now), ink);
            }
        }
        if !self.bad.is_empty() { let bad = std::mem::take(&mut self.bad); cx.say(bad); }
    }
}

#[test]
fn says_it_like_the_provider() { assert_eq!([bits(0.0), bits(9.44e6), bits(2.713e8), bits(1.236e9), millis(4.13), millis(38.2)], ["0 Mbit/s", "9.4 Mbit/s", "271 Mbit/s", "1.24 Gbit/s", "4.1 ms", "38 ms"]); }
#[test]
fn says_what_a_line_is_good_for() {
    assert_eq!(uses(3e8, 1e8, 5.0, 1.0, 0.0).map(|u| u.1), [2, 2, 2, 2]); assert_eq!(uses(3e8, 1e8, 90.0, 12.0, 0.0).map(|u| u.1), [2, 1, 1, 2]); assert_eq!(uses(1e6, 1e5, 400.0, 90.0, 0.2).map(|u| u.1), [0; 4]);
    assert_eq!((load(1.0).0, load(500.0), share(0.025), share(0.0)), ("very good", ("bad", false), "2.5%".into(), "0%".into()));
}
