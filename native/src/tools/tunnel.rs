// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The tunnels a person made: which program of this computer each leads to, and those that are open now. None opens by itself, and
//! all of them close with PcPiper.
use crate::*;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::MutexGuard};
use whoisthere_core::{cloud::{self, Tunnel, Way}, parts, win::{fetch, locked_for_me}};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct Kept { id: String, name: String, /** Empty: it is one of the person's own account. */ to: String, only: Vec<String> }
#[derive(Default)]
struct All { list: Vec<Kept>, open: HashMap<String, Tunnel>, errors: HashMap<String, String> }
static ALL: Mutex<Option<All>> = Mutex::new(None);
fn all() -> MutexGuard<'static, Option<All>> { let mut g = ALL.lock().unwrap_or_else(|e| e.into_inner()); if g.is_none() { *g = Some(All { list: serde_json::from_value(setting("tunnels")).unwrap_or_default(), ..Default::default() }); } g }
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect() }
fn key(id: &str) -> String { format!("tunnel.token.{id}") }
fn part() -> Value { parts::list().into_iter().find(|p| p.about.id == parts::Id::Cloud).and_then(|p| serde_json::to_value(p).ok()).unwrap_or_default() }
fn way(k: &Kept) -> Result<Way, String> {
    if !k.to.is_empty() { return Ok(Way::Quick(k.to.clone(), k.only.clone())); }
    setting(&key(&k.id)).as_str().and_then(|s| locked_for_me(&unhex(s), false)).and_then(|b| String::from_utf8(b).ok()).map(Way::Own).ok_or_else(|| "The token can not be read any more. Delete this tunnel and add it again.".into())
}
fn begin(a: &mut All, id: &str) {
    a.errors.remove(id); a.open.remove(id); let Some(k) = a.list.iter().find(|k| k.id == id) else { return }; let dir = backend::data_dir().join("tunnels");
    match way(k).and_then(|w| Tunnel::start(&dir, w).map_err(|e| e.to_string())) { Ok(t) => { a.open.insert(id.into(), t); } Err(e) => { a.errors.insert(id.into(), e); } }
}
pub fn answer(q: &Value) -> Result<Value, String> {
    let say = |e: Box<dyn std::error::Error + Send + Sync>| e.to_string(); let id = |v: &Value| v.as_str().unwrap_or("").to_string();
    match q.as_str() { Some("take") => { parts::take(parts::Id::Cloud).map_err(say)?; } Some("stop") => parts::stop(), Some("remove") => { all().as_mut().unwrap().open.clear(); parts::remove(parts::Id::Cloud).map_err(say)?; } Some("terms") => { if let Some(p) = parts::ALL.iter().find(|p| p.id == parts::Id::Cloud) { desk::browse(p.terms)?; } } _ => {} }
    let mut g = all(); let a = g.as_mut().unwrap();
    if q["make"].is_object() {
        let m = &q["make"]; if a.list.len() >= 20 { return Err("There are 20 tunnels already. Delete one first.".into()); } let new = hex(&fetch::random::<5>().ok_or("The system gave no random number.")?); let own = m["token"].as_str().filter(|t| !t.trim().is_empty());
        let k = match own { Some(_) => Kept { id: new.clone(), ..Default::default() }, None => Kept { id: new.clone(), to: cloud::target(m["to"].as_str().unwrap_or("")).map_err(say)?, only: cloud::guests(m["only"].as_str().unwrap_or("")).map_err(say)?, ..Default::default() } };
        if m["closed"] == true && k.only.is_empty() && own.is_none() { return Err("Write who may open it, or choose Everyone.".into()); }
        if let Some(t) = own { let t = cloud::token(t).map_err(say)?; keep(&key(&new), &json!(hex(&locked_for_me(t.as_bytes(), true).ok_or("The system could not lock the token.")?))); }
        let name: String = m["name"].as_str().unwrap_or("").trim().chars().take(40).collect(); let name = if !name.is_empty() { name } else if own.is_some() { "My domain".into() } else { k.to.split("://").nth(1).unwrap_or("").into() };
        // The same way once more takes the place of the old one.
        if !k.to.is_empty() { let old: Vec<String> = a.list.iter().filter(|o| o.to == k.to).map(|o| o.id.clone()).collect(); for o in old { a.open.remove(&o); a.errors.remove(&o); a.list.retain(|x| x.id != o); } }
        a.list.insert(0, Kept { name, ..k }); keep("tunnels", &json!(a.list)); begin(a, &new);
    }
    if q["run"].is_object() { let i = id(&q["run"]["id"]); if q["run"]["on"] == true { begin(a, &i); } else { a.open.remove(&i); a.errors.remove(&i); } }
    if q["drop"].is_string() { let i = id(&q["drop"]); a.open.remove(&i); a.errors.remove(&i); a.list.retain(|k| k.id != i); keep("tunnels", &json!(a.list)); if !setting(&key(&i)).is_null() { keep(&key(&i), &Value::Null); } }
    if q["open"].is_string() { let u = id(&q["open"]); if a.open.values().any(|t| t.seen().urls.iter().any(|x| x.0 == u)) { desk::browse(&u)?; } }
    // One that has ended says why, and stands as closed.
    let over: Vec<(String, String)> = a.open.iter().filter_map(|(i, t)| { let s = t.seen(); s.over.then(|| (i.clone(), s.error)) }).collect(); for (i, e) in over { a.open.remove(&i); a.errors.insert(i, e); }
    let list: Vec<Value> = a.list.iter().map(|k| { let mut v = json!({ "id": k.id, "name": k.name, "to": k.to, "only": k.only, "on": a.open.contains_key(&k.id), "error": a.errors.get(&k.id) }); if let Some(t) = a.open.get(&k.id) { let mut s = serde_json::to_value(t.seen()).unwrap_or_default(); v["error"] = s["error"].take(); v["seen"] = s; } v }).collect();
    drop(g); Ok(json!({ "part": part(), "all": list }))
}
pub fn close() { if let Some(a) = ALL.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { a.open.clear(); } }
