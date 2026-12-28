// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Looks whether PcPiper is set as this computer can bear it, and says so. It never changes anything by itself: there is
//! a small card, and only the person's press does what stands on it. The server may suggest something too, out of what
//! helped on computers like this one, but only the few settings that are listed here.
use crate::*;
use pcpiper_ui::{shell::WEAK, text::bytes};
use whoisthere_core::now;

const DAY: i64 = 86400;
/// What each sample takes.
const EACH: f64 = 32.0;

#[derive(Clone, Debug, Default)]
pub struct Facts { pub weak: bool, pub light: bool, pub saving: String, /** Who chose the mode. */ pub by: String, /** Percent of the whole processor, in the last hour: PcPiper, everything. */ pub own: f64, pub cpu: f64, pub own_ram: f64, /** Percent of the memory. */ pub ram: f64, /** Minutes that the numbers cover. */ pub measured: f64, pub free: u64, pub drives: u64, pub graphics: Vec<String>, pub secs: f64, pub days: i64, pub keeps: i64, pub record: bool, pub minutes: u32, pub room: u32, pub short: bool }
pub fn facts() -> Facts {
    let mut f = Facts { weak: WEAK.get().copied().unwrap_or(false), saving: setting("saving").as_str().unwrap_or("auto").into(), by: setting("savingBy").as_str().unwrap_or("").into(), secs: setting("sampleSecs").as_f64().unwrap_or(0.0), days: setting("sampleDays").as_i64().unwrap_or(2), keeps: setting("keepDays").as_i64().unwrap_or(0), ..Default::default() };
    f.light = match f.saving.as_str() { "on" => true, "off" => false, _ => f.weak }; let me = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase(); let t = now();
    if let Ok(Reply::Apps(l)) = ask(&Request::Apps { from: t - 3600, to: t }) { for a in l.iter().filter(|a| a.path.to_lowercase() == me) { f.own += a.cpu; f.own_ram += a.ram; } }
    let total = whoisthere_core::win::perf::memory().1.max(1) as f64;
    if let Ok(Reply::History(h)) = ask(&Request::History { secs: 3600, app: None }) { let n = h.points.len().max(1) as f64; f.measured = h.points.len() as f64 * h.step as f64 / 60.0; f.cpu = h.points.iter().map(|p| p.cpu).sum::<f64>() / n; f.ram = h.points.iter().map(|p| p.ram).sum::<f64>() / n / total * 100.0; }
    if let Ok(Reply::Now(s)) = ask(&Request::Now) {
        f.graphics = s.host.cards.iter().map(|c| c.name.clone()).collect(); f.drives = s.volumes.iter().map(|v| v.total).sum();
        // The drive that holds the history.
        let home = backend::data_dir().to_string_lossy().to_lowercase(); f.free = s.volumes.iter().filter(|v| home.starts_with(&v.name.to_lowercase())).max_by_key(|v| v.name.len()).map_or(u64::MAX, |v| v.total.saturating_sub(v.used));
    }
    if let Ok(Reply::Record(r)) = ask(&Request::Record { on: None, minutes: None, clear: false }) { (f.record, f.minutes, f.room, f.short) = (r.on, r.minutes, r.room, r.short); } f
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tip { pub id: String, pub title: String, pub why: String, pub does: String, pub key: String, pub value: Value, /** It belongs to what the person set just now, so it does not wait for another day. */ pub soon: bool }
fn tip(id: &str, title: &str, why: String, does: &str, key: &str, value: Value, soon: bool) -> Tip { Tip { id: id.into(), title: title.into(), why, does: does.into(), key: key.into(), value, soon } }
/// What all samples take when the time that was chosen is full.
pub fn size(days: i64, secs: f64) -> f64 { days as f64 * DAY as f64 * EACH / if secs < 1.0 { 0.5 } else { secs } }
fn own(f: &Facts) -> Vec<Tip> {
    let mut l = vec![];
    if f.saving == "off" && f.weak { l.push(tip("lag", "Your PC may lag with this", "It is a small computer, and now everything is shown whatever it costs. Automatic is lighter, and the numbers stay the same.".into(), "Use Automatic", "saving", json!("auto"), true)); }
    if f.record && f.free < u64::MAX && (f.room as f64) * 1073741824.0 > f.free as f64 * 0.5 && f.room > 1 { let to = ((f.free as f64 / 1073741824.0 * 0.25) as u32).clamp(1, f.room - 1); l.push(tip("room", "Kept packets could fill your drive", format!("They may take {} GB and only {} are free. With {to} GB the oldest are deleted earlier.", f.room, bytes(f.free as f64)), &format!("Use {to} GB"), "packetRoom", json!(to), true)); }
    if f.record && !f.short && f.minutes > 7 * 1440 { l.push(tip("short", "Make kept packets smaller", "You keep them for a long time. With only the beginning of each packet they last much longer in the same room, and you still see who, when and how much.".into(), "Keep beginnings", "packetShort", json!(true), true)); }
    if f.secs < 5.0 && (f.days >= 30 || size(f.days, f.secs) > f.free as f64 * 0.05) { l.push(tip("samples", "Save fewer samples", format!("{} days take about {} like this. One sample every 5 seconds takes {}, so it lasts long in your storage.", f.days, bytes(size(f.days, f.secs)), bytes(size(f.days, 5.0))), "Every 5 seconds", "sampleSecs", json!(5), true)); }
    if !f.light && f.measured >= 20.0 && f.own > 4.0 { l.push(tip("heavy", "PcPiper takes too much of your PC", format!("In the last hour it used {:.1} % of the processor. Performance mode needs much less.", f.own), "Turn it on", "saving", json!("on"), false)); }
    if f.weak && f.saving == "auto" && f.measured >= 50.0 && f.own < 1.0 && f.cpu < 35.0 && f.ram < 70.0 { l.push(tip("fine", "Your PC is faster than we thought", "Performance mode is on because it is small, but it has much to spare. You could show everything.".into(), "Show everything", "saving", json!("off"), false)); } l
}
/// Only these settings, only these values, and none that deletes something. The words on the button are always ours.
fn allowed(key: &str, v: &Value) -> Option<(&'static str, String)> {
    Some(match key {
        "saving" => match v.as_str()? { "on" => ("Turn on performance mode", "Turn it on".into()), "off" => ("Turn off performance mode", "Turn it off".into()), "auto" => ("Let performance mode decide by itself", "Use Automatic".into()), _ => return None },
        "sampleSecs" => { let n = v.as_i64().filter(|n| [0, 1, 5, 30].contains(n))?; ("Another number of samples", match n { 0 => "Two a second".into(), 1 => "One a second".into(), n => format!("Every {n} seconds") }) }
        "packetShort" => ("Another size of kept packets", if v.as_bool()? { "Keep beginnings".into() } else { "Keep all of them".into() }), _ => return None })
}
fn of_server(v: &Value, f: &Facts) -> Vec<Tip> {
    v.as_array().into_iter().flatten().take(5).filter_map(|a| { let (key, value) = (a["key"].as_str()?, &a["value"]); let (title, does) = allowed(key, value)?;
        let has = match key { "saving" => json!(f.saving), "sampleSecs" => json!(f.secs as i64), _ => json!(f.short) }; if has == *value || key == "packetShort" && !f.record { return None; }
        let why: String = a["why"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(180).collect(); let why = format!("The PcPiper server suggests it for computers like yours. {}", why.trim()); Some(tip(&format!("server {key} {value}"), title, why.trim().into(), &does, key, value.clone(), false)) }).collect()
}
/// What the server suggests is kept until the person decided.
pub fn heard(v: &Value) { if v.is_array() { keep("suggested", &json!(v.as_array().unwrap().iter().take(5).filter(|a| a["key"].as_str().is_some_and(|k| allowed(k, &a["value"]).is_some())).map(|a| json!({ "key": a["key"], "value": a["value"], "why": a["why"].as_str().unwrap_or("").chars().take(180).collect::<String>() })).collect::<Vec<_>>())); } }
/// The first that nobody put aside. One that is not about something just changed comes once a day at most.
fn next(l: Vec<Tip>, past: &Value, t: i64) -> Option<Tip> { l.into_iter().find(|x| past[&x.id].as_i64().unwrap_or(0) <= t && (x.soon || past["next"].as_i64().unwrap_or(0) <= t)) }
fn all(f: &Facts) -> Vec<Tip> { let mut l = own(f); l.extend(of_server(&setting("suggested"), f)); l }

/// The settings that somebody else than the person at the window may ask for, by name.
pub fn set(key: &str, v: &Value, by: &str) -> Result<(), String> {
    let done = |q: Request| match ask(&q) { Ok(Reply::Error(e)) => Err(e), Ok(_) => Ok(()), Err(e) => Err(e.to_string()) };
    match key {
        "saving" => { keep("savingBy", &json!(by)); done(Request::Set { key: key.into(), value: v.to_string() }) } "sampleSecs" => done(Request::Set { key: key.into(), value: v.to_string() }),
        "packetRoom" => done(Request::RecordRoom { room: v.as_u64().map(|n| n as u32), short: None }), "packetShort" => done(Request::RecordRoom { room: None, short: v.as_bool() }), _ => Err("There is no such setting.".into())
    }
}
/// null for what is suggested now, {"take" | "later" | "never": its id}.
pub fn answer(q: &Value) -> Result<Value, String> {
    let mut past = setting("tips"); if !past.is_object() { past = json!({}); } let (f, t) = (facts(), now());
    for (word, wait) in [("take", 30 * DAY), ("later", 14 * DAY), ("never", 100 * 366 * DAY)] {
        let Some(id) = q[word].as_str() else { continue }; let mut key = String::new();
        if word == "take" { let x = all(&f).into_iter().find(|x| x.id == id).ok_or("This is not needed any more.")?; set(&x.key, &x.value, if id.starts_with("server") { "server" } else { "advice" })?; key = x.key; if id == "fine" { past["lag"] = json!(t + 100 * 366 * DAY); } }
        past[id] = json!(t + wait); past["next"] = json!(t + DAY); keep("tips", &past); return Ok(json!({ "done": word, "key": key }));
    }
    Ok(match next(all(&f), &past, t) { Some(x) => json!({ "id": x.id, "title": x.title, "why": x.why, "does": x.does }), None => json!({}) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn strong() -> Facts { Facts { saving: "auto".into(), free: 500 << 30, days: 2, room: 2, minutes: 30, measured: 60.0, own: 0.5, cpu: 20.0, ram: 50.0, ..Default::default() } }
    fn ids(f: &Facts) -> Vec<String> { own(f).into_iter().map(|t| t.id).collect() }
    #[test]
    fn says_something_only_when_there_is_a_reason() {
        assert!(ids(&strong()).is_empty()); assert_eq!(ids(&Facts { weak: true, saving: "off".into(), ..strong() }), ["lag"]); assert_eq!(ids(&Facts { own: 6.0, ..strong() }), ["heavy"]); assert!(ids(&Facts { own: 6.0, light: true, ..strong() }).is_empty());
        assert_eq!(ids(&Facts { weak: true, light: true, ..strong() }), ["fine"]); assert!(ids(&Facts { weak: true, light: true, ram: 90.0, ..strong() }).is_empty()); assert!(ids(&Facts { own: 6.0, measured: 5.0, ..strong() }).is_empty(), "too early to tell");
        assert_eq!(ids(&Facts { days: 365, ..strong() }), ["samples"]); assert!(ids(&Facts { days: 365, secs: 5.0, ..strong() }).is_empty()); assert_eq!(ids(&Facts { record: true, minutes: 525_600, ..strong() }), ["short"]);
        let l = own(&Facts { record: true, room: 50, free: 20 << 30, short: true, ..strong() }); assert_eq!((l[0].id.as_str(), &l[0].value), ("room", &json!(5))); assert_eq!((size(365, 0.0) / 1e9).round(), 2.0);
    }
    #[test]
    fn the_server_may_only_suggest_what_is_listed() {
        let f = strong(); let l = of_server(&json!([{ "key": "saving", "value": "on", "why": "It ran\n better." }, { "key": "saving", "value": "auto" }, { "key": "keepDays", "value": 7 }, { "key": "ai", "value": { "on": true } }, { "key": "sampleSecs", "value": 7 }]), &f);
        assert_eq!(l.len(), 1); assert_eq!((l[0].key.as_str(), l[0].why.contains('\n'), l[0].soon), ("saving", false, false)); assert!(of_server(&json!("on"), &f).is_empty());
    }
    #[test]
    fn is_quiet_after_an_answer() {
        let l = || own(&Facts { own: 6.0, ..strong() }); assert!(next(l(), &json!({}), 100).is_some()); assert!(next(l(), &json!({ "heavy": 200 }), 100).is_none()); assert!(next(l(), &json!({ "next": 200 }), 100).is_none());
        let lag = || own(&Facts { weak: true, saving: "off".into(), ..strong() }); assert!(next(lag(), &json!({ "next": 200 }), 100).is_some(), "it is about what was set just now"); assert!(next(lag(), &json!({ "lag": 200 }), 100).is_none());
    }
}
