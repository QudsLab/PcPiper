// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Every word to our server is signed, so nobody else can write in the name of this computer, and the server can turn
//! away who only plays PcPiper. The text itself stays readable: it is exactly what "See what is sent" shows.
//!
//! Only a guest who agreed has a key that stays, kept locked for this person. Everything else is signed with a key that is made
//! for that one word and thrown away, so two reports still can not be told to come from the same computer.
use crate::*;
use whoisthere_core::{now, win::{fetch, locked_for_me, sign}};

fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect() }
/// The key that stays, when there is one. There are two: of the guest, and of the speed tests that the server keeps.
fn kept(name: &str) -> Option<Vec<u8>> { locked_for_me(&unhex(setting(name).as_str()?), false) }
/// True: there was none that can be read, so there is a new one now. The guest needs a new number then, too.
pub fn renewed() -> bool { ready("signer") }
pub fn ready(name: &str) -> bool { if kept(name).is_some() { return false; } let Some(k) = sign::make().and_then(|k| locked_for_me(&k, true)) else { return false }; keep(name, &json!(hex(&k))); true }
pub fn forget() { keep("signer", &Value::Null); }

fn envelope(path: &str, data: &Value, stays: Option<&str>) -> Option<Value> {
    let key = stays.and_then(kept).or_else(sign::make)?; let (time, once, data) = (now(), hex(&fetch::random::<16>()?), data.to_string());
    let (public, mark) = sign::sign(&key, format!("{path}\n{time}\n{once}\n{data}").as_bytes())?; Some(json!({ "v": 3, "key": hex(&public), "time": time, "once": once, "data": data, "sign": hex(&mark) }))
}
/// `token` is the one of the account, or nothing.
pub fn post(path: &str, token: &str, data: &Value, stays: bool) -> Result<Value, String> { send(path, token, data, stays.then_some("signer")) }
pub fn send(path: &str, token: &str, data: &Value, stays: Option<&str>) -> Result<Value, String> {
    // A build for testing tells the website nothing, unless it has one of its own.
    if cfg!(debug_assertions) && std::env::var_os("PCPIPER_SITE").is_none() { return Err("This is a build for testing.".into()); }
    let e = envelope(path, data, stays).ok_or("The system could not sign it.")?;
    match fetch::ask("POST", &format!("{}{path}", account::site()), token, &e.to_string()) { Ok((200..=299, t)) => Ok(serde_json::from_str(&t).unwrap_or(Value::Null)), Ok((c, _)) => Err(format!("The server answered {c}.")), Err(e) => Err(e.to_string()) }
}
/// What the server does with it: the words inside, when the signature fits.
#[cfg(test)]
pub fn opened(path: &str, e: &Value) -> Value {
    let t = |k: &str| e[k].as_str().unwrap(); assert!(e["v"] == 3 && sign::fits(&unhex(t("key")), format!("{path}\n{}\n{}\n{}", e["time"], t("once"), t("data")).as_bytes(), &unhex(t("sign"))), "not signed"); serde_json::from_str(t("data")).unwrap()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_word_is_signed_and_the_key_is_new_each_time() {
        let d = json!({ "text": "ä \"quoted\"\nline", "n": 1.5 }); let (a, b) = (envelope("/api/error", &d, None).unwrap(), envelope("/api/error", &d, None).unwrap());
        assert!(opened("/api/error", &a) == d && a["key"] != b["key"] && a["once"] != b["once"]); assert!(std::panic::catch_unwind(|| opened("/api/alive", &a)).is_err());
    }
    /// Against the website itself, running on this computer with a database for throwing away. PCPIPER_TOKEN is that of a linked computer.
    /// PCPIPER_DATA=<empty folder> PCPIPER_SITE=http://127.0.0.1:<port> PCPIPER_TOKEN=<token> cargo test -p pcpiper-native -- --ignored the_website_understands
    #[test] #[ignore]
    fn the_website_understands() {
        assert!(std::env::var("PCPIPER_SITE").unwrap().starts_with("http://127.0.0.1:") && std::env::var_os("PCPIPER_DATA").is_some()); let token = std::env::var("PCPIPER_TOKEN").unwrap();
        post("/api/error", "", &json!({ "v": 1, "kind": "person", "topic": "test", "note": "ä test", "about": {}, "log": [] }), false).unwrap(); post("/api/alive", "", &report::alive(0), false).unwrap();
        // A guest, two days in a row, and somebody else who knows the number but not the key.
        guest::answer(&json!({ "name": "Quiet Otter 42" })).unwrap(); let v = report::alive(0); assert!(v["id"]["install"].is_string()); let a = post("/api/alive", "", &v, true).unwrap(); guest::heard(&a); let v = report::alive(0); println!("record: {}", v["record"].is_string()); post("/api/alive", "", &v, true).unwrap(); assert!(post("/api/alive", "", &v, false).unwrap_err().contains("403"));
        // The same word twice, a changed one, one without a signature.
        let say = |e: &Value| fetch::ask("POST", &format!("{}/api/error", account::site()), "", &e.to_string()).unwrap(); let e = envelope("/api/error", &json!({ "v": 1 }), None).unwrap(); assert_eq!(say(&e).0 / 100, 2); let no = say(&e); assert!(no.0 == 403 && no.1.contains("mood swing"), "{no:?}"); let mut e = envelope("/api/error", &json!({ "v": 1 }), None).unwrap(); e["data"] = json!("{\"v\":2}"); assert_eq!((say(&e).0, say(&json!({ "v": 1 })).0), (403, 403));
        let far = (0..50).find_map(|_| remote::now().or_else(|| { std::thread::sleep(Duration::from_millis(100)); None })).unwrap(); let a = post("/api/v1/remote", &token, &far, false).unwrap(); assert!(a["every"].as_u64() > Some(0)); assert!(post("/api/v1/remote", "nobody", &far, false).unwrap_err().contains("401"));
    }
}
