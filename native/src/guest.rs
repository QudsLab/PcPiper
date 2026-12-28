//! Who this computer is for the server: a guest with a name that the person chose, and numbers that stand for the
//! computer. Nothing of it goes before the person agreed in the window, and all of it can be read there.
//!
//! The server signs what it knows into a record and gives it to us. We bring it along the next day, so the server sees
//! whether the same computer comes back, or one with other parts, and signs a new one when it has to.
use crate::*;
use std::sync::OnceLock;
use whoisthere_core::{ids, now, win::{fetch, perf}};

fn state() -> Value { let s = setting("guest"); if s.is_object() { s } else { json!({}) } }
fn agreed(s: &Value) -> bool { s["agreed"] == true }
/// What goes along with the name, each with a tick of its own: the numbers, the computer, and how PcPiper is set and what it uses.
const PARTS: [&str; 3] = ["id", "computer", "use"];
fn goes(s: &Value, part: &str) -> bool { s["parts"][part] != false }
fn choose(s: &mut Value, to: &Value) { for k in PARTS { if let Some(on) = to[k].as_bool() { if !s["parts"].is_object() { s["parts"] = json!({}); } s["parts"][k] = json!(on); } } }
/// A name as it may be sent: one short line.
fn neat(n: &str) -> String { n.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(32).collect() }
fn random() -> String {
    const HOW: [&str; 24] = ["Amber", "Brave", "Calm", "Clever", "Copper", "Dusty", "Early", "Gentle", "Golden", "Happy", "Hidden", "Jolly", "Lucky", "Mellow", "Misty", "Nimble", "Quiet", "Rapid", "Silver", "Sunny", "Swift", "Tidy", "Warm", "Wild"];
    const WHO: [&str; 24] = ["Badger", "Beaver", "Crane", "Dolphin", "Falcon", "Fox", "Gecko", "Hare", "Heron", "Ibis", "Koala", "Lynx", "Marten", "Mushroom", "Newt", "Otter", "Owl", "Panda", "Puffin", "Raven", "Robin", "Seal", "Tiger", "Wren"];
    let b = fetch::random::<4>().unwrap_or([0; 4]); format!("{} {} {}", HOW[b[0] as usize % 24], WHO[b[1] as usize % 24], 10 + (b[2] as u32 * 256 + b[3] as u32) % 90)
}
fn numbers() -> &'static Value { static N: OnceLock<Value> = OnceLock::new(); N.get_or_init(|| json!(ids::all())) }

/// What is added to the daily word. None: the person did not agree.
pub fn told() -> Option<Value> {
    let mut s = state(); if !agreed(&s) { return None; }
    // The server ties the number to the key. Without the old key, this is a new guest of the same name.
    if goes(&s, "id") && sealed::renewed() { s["id"] = number()?; s["since"] = json!(now()); s["record"] = Value::Null; keep("guest", &s); }
    Some(all(&s))
}
/// The numbers of this computer, when they may go along.
pub fn id() -> Option<Value> { let s = state(); (agreed(&s) && goes(&s, "id")).then(|| all(&s)["id"].clone()) }
fn number() -> Option<Value> { Some(json!(fetch::random::<16>()?.iter().map(|b| format!("{b:02x}")).collect::<String>())) }
fn all(s: &Value) -> Value {
    let mut id = numbers().clone(); id["install"] = s["id"].clone(); id["since"] = s["since"].clone();
    let f = advice::facts(); let room = f.drives as f64 / 1e9;
    let mut v = json!({ "name": s["name"], "id": id, "record": s["record"],
        "computer": { "processor": ids::processor(), "threads": perf::processors(), "memory_gb": (perf::memory().1 as f64 / (1u64 << 30) as f64).round(), "disk_gb": room.round(), "graphics": f.graphics, "battery": perf::battery().is_some() },
        "mode": { "saving": f.saving, "light": f.light, "by": f.by, "sample_secs": f.secs, "sample_days": f.days, "keep_days": f.keeps, "packets": f.record, "packet_minutes": f.minutes, "packet_gb": f.room, "packet_short": f.short },
        "use": { "own_processor": round(f.own), "own_memory_mb": (f.own_ram / 1048576.0).round(), "processor": round(f.cpu), "memory": round(f.ram) } });
    let o = v.as_object_mut().unwrap(); for (part, keys) in PARTS.into_iter().zip([&["id", "record"][..], &["computer"], &["mode", "use"]]) { if !goes(s, part) { for k in keys { o.remove(*k); } } } v
}
fn round(v: f64) -> f64 { (v * 10.0).round() / 10.0 + 0.0 }
/// What the server answers: its record of this computer, and what helped on others like it.
pub fn heard(a: &Value) {
    if let Some(r) = a["record"].as_str().filter(|r| !r.is_empty() && r.len() <= 2048 && r.bytes().all(|b| b.is_ascii_graphic())) { let mut s = state(); if agreed(&s) && s["record"] != r { s["record"] = json!(r); keep("guest", &s); } }
    advice::heard(&a["advice"]);
}

/// null for the state, {"name": …} agrees, "random" gives a name to choose, "later" asks another day, "forget" ends it, "show" is what is sent, {"show": parts} what would be, {"parts": …} changes what goes along.
pub fn answer(q: &Value) -> Result<Value, String> {
    let mut s = state();
    if q == "random" { return Ok(json!({ "random": random() })); }
    if q == "show" || q["show"].is_object() { let mut s = s.clone(); choose(&mut s, &q["show"]); if s["id"].is_null() { s["id"] = json!("made when you agree"); } let mut v = report::alive(0); for k in ["name", "id", "record", "computer", "mode", "use"] { v.as_object_mut().unwrap().remove(k); } { v["v"] = json!(2); for (k, x) in all(&s).as_object().into_iter().flatten() { v[k] = x.clone(); } } return Ok(json!({ "text": serde_json::to_string_pretty(&v).unwrap_or_default() })); }
    if q["parts"].is_object() { choose(&mut s, &q["parts"]); keep("guest", &s); }
    if let Some(n) = q["name"].as_str() {
        let n = neat(n); if n.is_empty() { return Err("Write a name, or take a random one.".into()); }
        if s["id"].as_str().is_none() { s["id"] = number().ok_or("The system gave no random number.")?; s["since"] = json!(now()); }
        s["name"] = json!(n); s["agreed"] = json!(true); keep("guest", &s); keep("hello", &json!(true)); report::again(); report::SOON.store(true, Relaxed);
    }
    if q == "later" { s["ask"] = json!(now() + 14 * 86400); keep("guest", &s); }
    // The numbers go, and the record with them. Whoever agrees again later begins anew.
    if q == "forget" { s = json!({ "ask": now() + 366 * 86400, "parts": s["parts"] }); keep("guest", &s); sealed::forget(); }
    let ask = !agreed(&s) && s["ask"].as_i64().unwrap_or(0) <= now() && report::hello();
    Ok(json!({ "agreed": agreed(&s), "name": s["name"], "computer": perf::computer(), "ask": ask, "parts": PARTS.map(|p| goes(&s, p)) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_name_is_one_short_line() { assert_eq!(neat("  My\n PC \t"), "My PC"); assert_eq!(neat(&"x".repeat(99)).len(), 32); assert!(neat(" \u{7}\n").is_empty()); let r = random(); assert_eq!(r.split(' ').count(), 3); assert_eq!(neat(&r), r); }
    /// The whole way against a server of its own on this computer. The test prints none of the numbers.
    /// PCPIPER_DATA=<empty folder> PCPIPER_SITE=http://127.0.0.1:<port> cargo test -p pcpiper-native -- --ignored a_guest_is_known_again
    #[test] #[ignore]
    fn a_guest_is_known_again() {
        use std::{io::{Read, Write}, net::TcpListener, sync::Arc}; let site = std::env::var("PCPIPER_SITE").unwrap(); assert!(std::env::var_os("PCPIPER_DATA").is_some()); let host = TcpListener::bind(site.trim_start_matches("http://")).unwrap(); let got: Arc<Mutex<Vec<(Value, Value)>>> = Default::default();
        { let got = got.clone(); std::thread::spawn(move || for s in host.incoming() { let mut s = s.unwrap(); let (mut b, mut c) = (vec![], [0; 65536]); let v: Value = loop { let n = s.read(&mut c).unwrap(); b.extend(&c[..n]); if n == 0 { break Value::Null; } if let Some(v) = String::from_utf8_lossy(&b).split_once("\r\n\r\n").and_then(|x| serde_json::from_str(x.1).ok()) { break v; } }; got.lock().unwrap().push((v["key"].clone(), sealed::opened("/api/alive", &v)));
            let a = json!({ "record": "signed.one", "advice": [{ "key": "saving", "value": "on", "why": "It ran better on others." }, { "key": "keepDays", "value": 7 }] }).to_string(); write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len()).unwrap(); }); }
        let signed = || { report::again(); report::round(); let mut l = std::mem::take(&mut *got.lock().unwrap()); assert_eq!(l.len(), 1); l.remove(0) }; let day = || signed().1;
        // Only the switch: the version and the system, and a key that nobody sees twice.
        keep("reports", &json!(true)); assert_ne!(signed().0, signed().0);
        keep("reports", &json!(true)); let v = day(); assert!(v["v"] == 1 && v["id"].is_null() && v["name"].is_null() && v["computer"].is_null()); assert!(state()["record"].is_null()); assert_eq!(answer(&Value::Null).unwrap()["ask"], true); assert_eq!(answer(&json!("later")).unwrap()["ask"], false);
        // With a name: everything, and the record comes along from then on.
        assert!(answer(&json!({ "name": "  " })).is_err()); assert_eq!(answer(&json!({ "name": "Quiet Otter 42" })).unwrap()["agreed"], true); let v = day(); assert!(v["v"] == 2 && v["name"] == "Quiet Otter 42" && v["record"].is_null() && v["computer"]["threads"].as_u64() > Some(0) && v["computer"]["memory_gb"].as_f64() > Some(0.0) && v["mode"]["saving"] == "auto", "without the numbers: {} {}", v["computer"], v["mode"]);
        println!("{:#}\n{:#}\n{:#}", v["computer"], v["mode"], v["use"]); println!("{:?}", v["id"].as_object().unwrap().iter().map(|(k, l)| (k, l.as_array().map_or(1, Vec::len))).collect::<Vec<_>>());
        let first = v["id"].clone(); assert!(first["install"].as_str().unwrap().len() == 32 && first["machine"][0].as_str().unwrap().len() == 32); let v = day(); assert!(v["record"] == "signed.one" && v["id"] == first);
        // The same key each day. When it is lost, the guest gets a new number with the new key.
        let (a, b) = (signed(), signed()); assert!(a.0 == b.0 && a.1["id"] == b.1["id"]); sealed::forget(); let c = signed(); assert!(c.0 != a.0 && c.1["id"]["install"] != a.1["id"]["install"] && c.1["record"].is_null()); assert_eq!(signed().0, c.0);
        // Each part has its own tick, and without the numbers the key does not stay either.
        answer(&json!({ "parts": { "computer": false } })).unwrap(); let v = day(); assert!(v["computer"].is_null() && v["id"].is_object() && v["mode"].is_object()); answer(&json!({ "parts": { "id": false, "use": false } })).unwrap(); let (a, b) = (signed(), signed()); assert!(a.0 != b.0 && a.1["id"].is_null() && a.1["record"].is_null() && a.1["mode"].is_null() && a.1["use"].is_null() && a.1["name"] == "Quiet Otter 42"); answer(&json!({ "parts": { "id": true, "computer": true, "use": true } })).unwrap();
        // A suggestion waits for the person and changes nothing by itself.
        let t = advice::answer(&Value::Null).unwrap(); assert!(t["id"].as_str().unwrap().starts_with("server saving"), "{t}"); assert!(setting("saving").is_null()); advice::answer(&json!({ "take": t["id"] })).unwrap(); assert!(setting("saving") == "on" && setting("savingBy") == "server"); assert_eq!(advice::answer(&Value::Null).unwrap(), json!({})); assert_eq!(day()["mode"]["by"], "server");
        assert_eq!(answer(&json!("forget")).unwrap()["agreed"], false); let v = day(); assert!(v["v"] == 1 && v["id"].is_null()); assert!(state()["record"].is_null() && state()["id"].is_null());
    }
}
