//! Every word to our server is signed, so nobody else can write in the name of this computer, and the server can turn
//! away who only plays PcPiper. The text itself stays readable: it is exactly what "See what is sent" shows.
//!
//! Only a guest who agreed has a key that stays, kept locked for this person. Everything else is signed with a key that is made
//! for that one word and thrown away, so two reports still can not be told to come from the same computer.
use crate::*;
use whoisthere_core::{now, win::{fetch, locked_for_me, sign}};

fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect() }
/// The key that stays, when there is one.
fn kept() -> Option<Vec<u8>> { locked_for_me(&unhex(setting("signer").as_str()?), false) }
/// True: there was none that can be read, so there is a new one now. The guest needs a new number then, too.
pub fn renewed() -> bool { if kept().is_some() { return false; } let Some(k) = sign::make().and_then(|k| locked_for_me(&k, true)) else { return false }; keep("signer", &json!(hex(&k))); true }
pub fn forget() { keep("signer", &Value::Null); }

fn envelope(path: &str, data: &Value, stays: bool) -> Option<Value> {
    let key = if stays { kept() } else { None }.or_else(sign::make)?; let (time, once, data) = (now(), hex(&fetch::random::<16>()?), data.to_string());
    let (public, mark) = sign::sign(&key, format!("{path}\n{time}\n{once}\n{data}").as_bytes())?; Some(json!({ "v": 3, "key": hex(&public), "time": time, "once": once, "data": data, "sign": hex(&mark) }))
}
/// `token` is the one of the account, or nothing.
pub fn post(path: &str, token: &str, data: &Value, stays: bool) -> Result<Value, String> {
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
        let d = json!({ "text": "ä \"quoted\"\nline", "n": 1.5 }); let (a, b) = (envelope("/api/error", &d, false).unwrap(), envelope("/api/error", &d, false).unwrap());
        assert!(opened("/api/error", &a) == d && a["key"] != b["key"] && a["once"] != b["once"]); assert!(std::panic::catch_unwind(|| opened("/api/alive", &a)).is_err());
    }
}
