// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The programs of others that a VPN needs. All of them come at the first start, one after another, each checked, and
//! what is there already is not fetched. The part with administrator rights installs what goes into Windows, so no window
//! of an installer opens. Whoever does not want one takes it away in the settings, and it stays away.
use crate::backend;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::{Mutex, MutexGuard}, time::Duration};
use whoisthere_core::{fyre, model::{Reply, Request}, parts::{self, Fit, Id}, Res};

#[derive(Deserialize, Debug)]
pub enum Do { State, /** The person agreed that they are fetched. */ Go, /** The page is closed, and the rest goes on without it. */ Leave, /** Takes one away for good. */ Away(Id), /** Fetches one, also one that was taken away. */ Back(Id) }
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
struct Kept { agreed: bool, left: bool, gone: Vec<Id>, /** What was put into Windows for PcPiper, so it may be taken out again. */ ours: Vec<Fit> }
#[derive(Default)]
struct Now { kept: Kept, runs: bool, /** What is done just now. */ at: Option<(Id, parts::Work)>, errors: HashMap<Id, String>, /** Something was missing since the window opened, so the page is shown. */ shown: bool, /** Try again at once. */ again: bool }
static NOW: Mutex<Option<Now>> = Mutex::new(None);
fn all() -> MutexGuard<'static, Option<Now>> { NOW.lock().unwrap_or_else(|e| e.into_inner()) }
fn with<T>(f: impl FnOnce(&mut Now) -> T) -> T { f(all().get_or_insert_default()) }
const KEY: &str = "ready";
const NO_RIGHTS: &str = "Windows only lets an administrator";
const ORDER: [Id; 4] = [Id::Wire, Id::Ovpn, Id::Fyre, Id::Tor];

fn here(id: Id) -> bool { parts::found(id).is_some() && (id != Id::Fyre || fyre::runtime()) }
fn missing(gone: &[Id]) -> Vec<Id> { ORDER.into_iter().filter(|i| parts::is_official(*i) && !gone.contains(i) && !here(*i)).collect() }
fn keep(k: &Kept) -> Res<()> { match backend::ask(&Request::Set { key: KEY.into(), value: serde_json::to_string(k)? })? { Reply::Error(e) => Err(e.into()), _ => Ok(()) } }
/// What was decided is read once. Without an answer nothing is known, so nobody is asked anything.
fn read() -> Res<()> {
    if all().is_some() { return Ok(()); }
    let kept: Kept = match backend::ask(&Request::Setting { key: KEY.into() })? { Reply::Setting(s) => s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(), Reply::Error(e) => return Err(e.into()), _ => Kept::default() };
    let mut g = all(); if g.is_none() { let shown = !kept.left && !missing(&kept.gone).is_empty(); *g = Some(Now { shown, kept, ..Default::default() }); } Ok(())
}
fn at(id: Id, says: &str, done: u64, total: u64) { with(|n| n.at = Some((id, parts::Work { says: says.into(), done, total }))); }

/// The part with the rights installs it. False: there are none here.
fn quietly(id: Id, w: Fit, away: bool) -> Res<bool> {
    if w.here() != away { return Ok(true); }
    loop {
        match backend::ask(&Request::Fit { what: format!("{w:?}"), away })? { Reply::Error(e) if e.starts_with(NO_RIGHTS) => return Ok(false), Reply::Error(e) if e.starts_with("One download") => std::thread::sleep(Duration::from_secs(1)), Reply::Error(e) => return Err(e.into()), _ => break }
    }
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let Reply::Fits(f) = backend::ask(&Request::Fits)? else { return Err("The part in the background did not say how far it is.".into()) };
        if f.busy { at(id, &f.says, f.done, f.total); continue; }
        if !f.error.is_empty() { return Err(f.error.into()); }
        if w.here() == away { return Err(if away { "It is still there. Restart the computer once." } else { "It was installed, but it is not where it should be. Restart the computer once." }.into()); }
        with(|n| { n.kept.ours.retain(|o| *o != w); if !away && w != Fit::Runtime { n.kept.ours.push(w); } }); return Ok(true);
    }
}
/// This program fetches it for the person, without more rights, or Windows asks.
fn here_by(id: Id) -> Res<()> {
    parts::take(id)?;
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let Some(l) = parts::list().into_iter().find(|l| l.about.id == id) else { return Ok(()) };
        if let Some(w) = l.work { at(id, &w.says, w.done, w.total); continue; }
        return if l.error.is_empty() { Ok(()) } else { Err(l.error.into()) };
    }
}
fn one(id: Id) -> Res<()> {
    at(id, "Starting", 0, 0);
    let fits: &[Fit] = match id { Id::Ovpn => &[Fit::Ovpn], Id::Wire => &[Fit::Wire], Id::Fyre => &[Fit::Runtime, Fit::Driver], _ => &[] };
    for f in fits { if !quietly(id, *f, false)? { here_by(id)?; with(|n| for f in fits.iter().filter(|f| **f != Fit::Runtime) { if !n.kept.ours.contains(f) { n.kept.ours.push(*f); } }); return Ok(()); } }
    if here(id) { Ok(()) } else { here_by(id) }
}
/// One after another. What did not work is tried again, later and later, as long as the window is open.
fn go() {
    with(|n| n.again = true); if with(|n| std::mem::replace(&mut n.runs, true)) { return; }
    std::thread::spawn(|| {
        let mut rest = 20;
        loop {
            with(|n| n.again = false);
            for id in missing(&with(|n| n.kept.gone.clone())) {
                if with(|n| n.kept.gone.contains(&id)) { continue; }
                let r = one(id); let k = with(|n| { n.at = None; match r { Ok(()) => { n.errors.remove(&id); } Err(e) => { n.errors.insert(id, e.to_string()); } } n.kept.clone() }); let _ = keep(&k);
            }
            // Whoever said no to Windows is not asked again and again.
            let refused = with(|n| n.errors.values().any(|e| e.contains("not allow")));
            let mut left = rest; while left > 0 && !with(|n| n.again) { if with(|n| { let end = refused || missing(&n.kept.gone).is_empty(); if end { n.runs = false; } end }) { return; } std::thread::sleep(Duration::from_secs(1)); left -= 1; }
            rest = (rest * 2).min(600);
        }
    });
}
fn away(id: Id) {
    with(|n| { if !n.kept.gone.contains(&id) { n.kept.gone.push(id); } n.errors.remove(&id); n.at = Some((id, parts::Work { says: "Taking it away".into(), ..Default::default() })); });
    std::thread::spawn(move || {
        let ours = with(|n| n.kept.ours.clone()); let mut r = if parts::folder(id).is_some_and(|d| d.is_dir()) { parts::remove(id) } else { Ok(()) };
        for w in [Fit::Ovpn, Fit::Wire, Fit::Driver] { if r.is_ok() && ours.contains(&w) && w.id() == id { r = quietly(id, w, true).and_then(|ok| if ok { Ok(()) } else { Err("Take it away in the settings of Windows, under Installed apps.".into()) }); } }
        let k = with(|n| { n.at = None; if let Err(e) = r { n.kept.gone.retain(|g| *g != id); n.errors.insert(id, e.to_string()); } n.kept.clone() }); let _ = keep(&k);
    });
}
pub fn answer(d: Do, used: impl Fn(Id) -> bool) -> Res<Value> {
    read()?;
    match d {
        Do::State => {}
        Do::Go => { let k = with(|n| { n.kept.agreed = true; n.kept.clone() }); keep(&k)?; go(); }
        Do::Leave => { let k = with(|n| { (n.shown, n.kept.left) = (false, true); n.kept.clone() }); keep(&k)?; }
        Do::Away(id) => {
            if with(|n| n.at.is_some()) { return Err("Wait until the other one is done.".into()); }
            if used(id) { return Err("Disconnect its profiles first.".into()); }
            let ours = with(|n| n.kept.ours.iter().any(|w| w.id() == id)) || parts::folder(id).is_some_and(|d| d.is_dir()); if !ours { return Err("You installed it yourself, so PcPiper leaves it alone. Remove it in the settings of Windows, under Installed apps.".into()); }
            away(id);
        }
        Do::Back(id) => { let k = with(|n| { n.kept.agreed = true; n.kept.gone.retain(|g| *g != id); n.errors.remove(&id); n.kept.clone() }); keep(&k)?; go(); }
    }
    let list = parts::list(); let mut g = all(); let n = g.get_or_insert_default(); let left = missing(&n.kept.gone);
    if n.kept.agreed && !n.runs && !left.is_empty() && n.errors.is_empty() && n.at.is_none() { drop(g); go(); g = all(); }
    let n = g.get_or_insert_default();
    let rows: Vec<Value> = ORDER.iter().filter_map(|id| list.iter().find(|l| l.about.id == *id)).filter(|l| l.official).map(|l| { let id = l.about.id; let now = n.at.as_ref().filter(|a| a.0 == id).map(|a| &a.1); let here = l.here && !left.contains(&id); json!({ "id": id, "name": l.about.name, "maker": l.about.maker, "what": l.about.what, "licence": l.about.licence, "size": l.about.size, "from": l.about.from, "here": here, "gone": n.kept.gone.contains(&id), "ours": l.ours || n.kept.ours.iter().any(|w| w.id() == id), "proof": l.proof, "version": l.version, "work": now, "error": n.errors.get(&id) }) }).collect();
    Ok(json!({ "ask": n.shown && !n.kept.agreed, "page": n.shown, "done": left.is_empty() && n.at.is_none(), "rows": rows }))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// One press, and all of them are here with their proof. One that is taken away stays away until it is wanted again.
    #[test]
    #[ignore = "changes the system, only in CI"]
    fn everything_comes() {
        if std::env::var_os("GITHUB_ACTIONS").is_none() { return; }
        parts::keep_in(backend::data_dir().join("programs")); let ask = |d| answer(d, |_| false).unwrap();
        let wait = |what: &dyn Fn(&Value) -> bool| { let t = std::time::Instant::now(); loop { let v = ask(Do::State); if what(&v) { return v; } assert!(t.elapsed().as_secs() < 400, "{v:#}"); std::thread::sleep(Duration::from_millis(500)); } };
        let v = ask(Do::State); assert!(v["ask"] == true && v["done"] == false, "{v:#}"); ask(Do::Go);
        let v = wait(&|v| v["done"] == true); println!("{v:#}"); for r in v["rows"].as_array().unwrap() { assert!(r["here"] == true && r["ours"] == true && !r["proof"].as_str().unwrap().is_empty(), "{r:#}"); }
        ask(Do::Away(Id::Wire)); let row = |v: &Value| v["rows"].as_array().unwrap().iter().find(|r| r["id"] == "Wire").unwrap().clone();
        let v = wait(&|v| row(v)["work"].is_null()); assert!(row(&v)["here"] == false && row(&v)["gone"] == true && v["done"] == true, "{v:#}");
        ask(Do::Back(Id::Wire)); wait(&|v| row(v)["here"] == true && v["done"] == true); ask(Do::Leave); assert_eq!(ask(Do::State)["page"], false);
    }
}
