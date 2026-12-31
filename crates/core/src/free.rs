// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Free proxies and VPN servers: from the website when an account is linked, where they were tried already, and else
//! from public lists on GitHub, tried here, a few at a time, until some work. Nothing is fetched before the person asks for it. Strangers run these servers, so each one has to prove
//! that it leaves encrypted connections alone.
use crate::{geo, now, ovpn, relay::{proves, Kind}, win::fetch, Res};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, net::Ipv4Addr, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, Mutex, MutexGuard}, time::Duration};

/// One repository in a line: its name, then the file of each kind.
const LIST: &str = include_str!("free.txt");
/// As many are tried at the same time, and at most so many of them all. A program that knocks at thousands of
/// addresses looks like one that does harm.
const AT_ONCE: usize = 16;
const MOST: usize = 600;
/// More good ones than this nobody needs.
const ENOUGH: usize = 24;
const LONGEST: usize = 4 * 1024 * 1024;
const FRESH: i64 = 1800;
/// How many the website gives at once, and how many are taken at most. How many somebody gets is up to the website.
pub const PAGE: usize = 500;
const MOST_SITE: usize = 100_000;

#[derive(Deserialize, Clone, Copy, Debug)]
pub enum Do { State, /** The list only when it is not this one any more. */ Since(u64), /** Fetches the lists and tries what is in them. */ Find, Stop }
#[derive(Serialize, Clone, Debug, Default)]
pub struct Source { pub repo: String, pub kinds: Vec<&'static str>, /** Addresses in it, once it was fetched. */ pub count: Option<usize>, pub error: String }
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Server { pub kind: Kind, pub host: String, pub port: u16, pub country: String, pub ms: u32, /** It comes with a file: OpenVPN. */ pub file: bool, /** The whole file. The window does not need it. */ #[serde(skip)] pub config: Option<String>, /** It did not work from this computer a short while ago. */ pub bad: bool }
#[derive(Serialize, Clone, Debug, Default)]
pub struct State { #[serde(skip)] pub sources: Vec<Source>, /** "site", "lists", "tests" or nothing. */ pub now: &'static str, pub found: usize, pub done: usize, pub total: usize, pub good: Vec<Server>, /** Another number for each other list. */ pub turn: u64, /** The list is the one that was named, so it is not here. */ pub same: bool, pub when: i64, /** Why the website gave no list. */ pub error: String }

type Key = (u8, Ipv4Addr, u16);
#[derive(Default)]
struct All { state: State, /** In how many lists each one is. */ seen: HashMap<Key, u16>, files: HashMap<Key, String>, fetched: i64, /** When the website was asked last. */ asked: i64, /** Did not work here, and when. */ bad: HashMap<(String, u16), i64>, /** What the website gave: only these are reported to it. */ given: HashMap<(String, u16), Kind>, /** Reported, and when. */ told: HashMap<(String, u16), i64> }
/// So long a server that failed stays marked, and is not reported again.
const MARKED: i64 = 1800;
static ALL: Mutex<Option<All>> = Mutex::new(None);
/// Where the list of the website is, and the key it is asked with, when an account is linked.
pub static SITE: Mutex<Option<(String, String)>> = Mutex::new(None);
/// Hears which addresses are tried next, so the monitor can say what these connections are.
pub static TELL: std::sync::OnceLock<fn(Vec<String>)> = std::sync::OnceLock::new();
static STOP: AtomicBool = AtomicBool::new(false);
fn all() -> MutexGuard<'static, Option<All>> { ALL.lock().unwrap_or_else(|e| e.into_inner()) }
fn with<T>(f: impl FnOnce(&mut All) -> T) -> T { f(all().get_or_insert_with(|| All { state: State { sources: lines().map(|(repo, l)| Source { repo: repo.into(), kinds: l.iter().map(|f| f.0).collect(), ..Default::default() }).collect(), ..Default::default() }, ..Default::default() })) }
fn lines() -> impl Iterator<Item = (&'static str, Vec<(&'static str, &'static str)>)> { LIST.lines().filter(|l| !l.is_empty()).map(|l| { let mut p = l.split('|'); (p.next().unwrap(), p.filter_map(|f| f.split_once('=')).collect()) }) }
const KINDS: [(&str, Kind); 4] = [("http", Kind::Http), ("socks4", Kind::Socks4), ("socks5", Kind::Socks), ("ovpn", Kind::Ovpn)];

pub fn answer(d: Do) -> State {
    match d {
        // Whoever looks at the page finds the list of the website there, without pressing anything.
        Do::State | Do::Since(_) => if with(|a| a.state.now.is_empty() && now() - a.asked >= AGAIN) { load(); },
        Do::Stop => STOP.store(true, Relaxed),
        // Only with an account: without one there is no list, and the page says so.
        Do::Find => if SITE.lock().unwrap_or_else(|e| e.into_inner()).is_some() && with(|a| { let free = a.state.now.is_empty(); if free { (a.state.now, a.state.done, a.state.total) = ("site", 0, 0); } free }) {
            STOP.store(false, Relaxed);
            std::thread::spawn(|| { find(); with(|a| { a.state.now = ""; a.state.when = now(); }); });
        },
    }
    with(|a| {
        // The window has it already: a long list is not copied every few seconds.
        if matches!(d, Do::Since(t) if t == a.state.turn && t > 0) { let good = std::mem::take(&mut a.state.good); let s = State { same: true, ..a.state.clone() }; a.state.good = good; return s; }
        a.state.clone()
    })
}
/// The first server that works now and leaves encrypted pages alone. What does not goes to the end of the list. `land`: only this country, or with
/// `else_any` the others after it. `not`: these are had already. `first`: this one before all others.
/// Proxies of the list come first, then proxies of public lists: both are tried to the end. An OpenVPN server only shows after connecting whether it
/// lets anything into the internet, and most free ones do not, so it is only taken when it was asked for.
pub fn pick(land: Option<&str>, else_any: bool, kind: Option<Kind>, not: &[String], first: Option<(&str, u16)>) -> Res<Server> {
    let fits = |s: &Server| kind.is_none_or(|k| k == s.kind) && !not.contains(&s.host) && (else_any || land.is_none_or(|c| c == s.country));
    let (tunnels, mut l): (Vec<Server>, Vec<Server>) = with(|a| a.state.good.iter().filter(|s| fits(s)).cloned().collect::<Vec<_>>()).into_iter().partition(|s| s.kind == Kind::Ovpn);
    let sort = |l: &mut Vec<Server>| l.sort_by_key(|s| (first != Some((s.host.as_str(), s.port)), s.bad, land.is_some_and(|c| c != s.country), s.ms)); sort(&mut l);
    let mut tried = 0; let weak = match race(l, &mut tried) { Some((s, true)) => return Ok(s), Some((s, _)) => Some(s), None => None };
    // Without internet nobody answers, and that is not the fault of the servers.
    if weak.is_none() && tried > 0 && crate::relay::reaches(None).is_err() { return Err("This computer has no internet just now.".into()); }
    if kind != Some(Kind::Ovpn) {
        let mut l: Vec<Server> = public().into_iter().filter(|s| fits(s)).collect(); l.sort_by_key(|s| land.is_some_and(|c| c != s.country));
        let found = race(l, &mut tried); if let (Some(s), false) = (&weak, found.as_ref().is_some_and(|f| f.1)) { return Ok(s.clone()); }
        if let Some((s, _)) = found { with(|a| { if !a.state.good.iter().any(|g| g.host == s.host && g.port == s.port) { a.state.good.push(s.clone()); a.state.turn += 1; } }); return Ok(s); }
    }
    if kind == Some(Kind::Ovpn) { let mut l = tunnels; sort(&mut l); if let Some((s, _)) = race(l, &mut tried) { return Ok(s); } }
    Err(if tried == 0 { "No server of this kind is in the list just now. Try another kind.".into() } else { format!("{tried} server{} tried and none lets safe pages through just now. Try another kind or country, or again in a few minutes.", if tried == 1 { " was" } else { "s were" }).into() })
}
/// Many at once, and the first that is steady is taken (true). When there is none a few seconds after the first that works at all, the best one.
fn race(mut l: Vec<Server>, tried: &mut usize) -> Option<(Server, bool)> {
    const LONG: Duration = Duration::from_secs(15); const TRIES: usize = 400; const ABREAST: usize = 32;
    l.truncate(TRIES); if l.is_empty() { return None; } if let Some(tell) = TELL.get() { tell(l.iter().map(|s| s.host.clone()).collect()); }
    let many = l.len(); let l = std::sync::Arc::new(l); let (next, over) = (std::sync::Arc::new(AtomicUsize::new(0)), std::sync::Arc::new(AtomicBool::new(false))); let (say, hear) = std::sync::mpsc::channel(); let from = std::time::Instant::now();
    for _ in 0..ABREAST.min(many) {
        let (l, next, over, say) = (l.clone(), next.clone(), over.clone(), say.clone());
        let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || while !over.load(Relaxed) { let i = next.fetch_add(1, Relaxed); let Some(s) = l.get(i) else { break }; let ok = marks(s); if say.send((i, ok)).is_err() { break; } });
    } drop(say);
    let (mut bad, mut good) = (HashMap::new(), None);
    let mut end = LONG; while let Ok((i, ok)) = hear.recv_timeout(end.saturating_sub(from.elapsed())) { let ok = match ok { Ok(n) => n, Err(why) => { bad.insert((l[i].host.clone(), l[i].port), why); continue; } }; { if good.as_ref().is_none_or(|g: &(usize, u8)| g.1 < ok) { good = Some((i, ok)); } if ok == STEADY { break; } end = end.min(from.elapsed() + Duration::from_secs(5)); } } over.store(true, Relaxed);
    *tried += bad.len(); if !bad.is_empty() { with(|a| { for s in &mut a.state.good { s.bad |= bad.contains_key(&(s.host.clone(), s.port)); } a.state.turn += 1; a.bad.extend(bad.keys().map(|b| (b.clone(), now()))); }); report(bad); }
    good.map(|(i, ok)| { let s = &l[i]; with(|a| if a.bad.remove(&(s.host.clone(), s.port)).is_some() { for g in &mut a.state.good { if g.host == s.host && g.port == s.port { g.bad = false; } } a.state.turn += 1; }); (Server { bad: false, ..s.clone() }, ok == STEADY) })
}
/// Proxies of the public lists that were tried shortly before by those who make them, the lists in turns. Of the long lists hardly one in two hundred
/// works, of these one in ten or twenty (measured on 31 December 2026).
fn public() -> Vec<Server> {
    const BEST: [(&str, u8, &str); 8] = [("stormsia/proxy-list", 2, "socks5.txt"), ("solproxy/sol-free-proxy-list", 0, "http.txt"), ("proxygenerator1/ProxyGenerator", 2, "Stable/socks5.txt"), ("proxmint/free-proxy-list", 2, "proxies/socks5.txt"), ("Thordata/awesome-free-proxy-list", 2, "proxies/socks5.txt"), ("NikolaiT/free-proxy-list", 2, "proxies/socks5_working.txt"), ("proxygenerator1/ProxyGenerator", 0, "Stable/http.txt"), ("6yyn/free-proxy-list", 0, "http.txt")];
    let (say, hear) = std::sync::mpsc::channel(); for (i, (repo, n, path)) in BEST.into_iter().enumerate() { let say = say.clone(); std::thread::spawn(move || { let l: Vec<Key> = text(&format!("https://raw.githubusercontent.com/{repo}/HEAD/{path}")).map(|t| t.lines().filter_map(|l| address(l, n)).collect()).unwrap_or_default(); let _ = say.send((i, l)); }); } drop(say);
    // A slow list is not waited for.
    let from = std::time::Instant::now(); let mut by: [Vec<Key>; 8] = Default::default(); while let Ok((i, l)) = hear.recv_timeout(Duration::from_secs(6).saturating_sub(from.elapsed())) { by[i] = l; }
    let bad = with(|a| a.bad.clone()); let mut seen = HashSet::new(); let most = by.iter().map(Vec::len).max().unwrap_or(0);
    (0..most).flat_map(|i| by.iter().filter_map(move |l| l.get(i))).filter(|k| k.0 < 3 && seen.insert((k.1, k.2)) && !bad.contains_key(&(k.1.to_string(), k.2))).map(|k| Server { kind: KINDS[k.0 as usize].1, host: k.1.to_string(), port: k.2, country: geo::country(k.1.into()).into(), ms: 999, file: false, config: None, bad: false }).collect()
}
/// Most answer once and then drop two of three connections (measured on 31 December 2026), and a page needs many at the same time.
const STEADY: u8 = 5;
/// 0: does not work, or only opens the page of the checks. `STEADY`: brings everything that is asked, also several at once.
fn marks(s: &Server) -> Result<u8, &'static str> {
    let Ok(ip) = s.host.parse::<Ipv4Addr>() else { return Err("silent") }; let ask = |page: Option<&str>| proves(s.kind, ip, s.port, page, Duration::from_secs(5)).is_ok();
    if s.kind != Kind::Ovpn { if !ask(None) { return Err("silent"); } let n = std::thread::scope(|t| crate::relay::PAGES.iter().map(|p| std::thread::Builder::new().stack_size(512 * 1024).spawn_scoped(t, move || ask(Some(p)))).collect::<Vec<_>>().into_iter().map(|h| h.is_ok_and(|h| h.join().unwrap_or(false)) as u8).sum::<u8>()); return if n < 2 { Err("some_sites") } else { Ok(1 + n) }; }
    if speaks_openvpn((ip, s.port).into(), s.config.as_ref().is_some_and(|f| f.lines().any(|l| l.trim().starts_with("proto udp")))).is_some() { Ok(STEADY) } else { Err("silent") }
}
/// A server that was connected brought nothing: it gets its mark, unless this computer itself has no internet.
pub fn lost(host: &str, port: u16, why: &'static str) {
    let key = (host.to_string(), port); std::thread::spawn(move || { if crate::relay::reaches(None).is_err() { return; }
        with(|a| { for s in &mut a.state.good { s.bad |= s.host == key.0 && s.port == key.1; } a.state.turn += 1; a.bad.insert(key.clone(), now()); }); report(HashMap::from([(key, why)])); });
}
/// The website hears which of its servers failed here, so that it can test them again and give others. Only the server and the reason go along,
/// never what somebody opened. Servers that somebody added by hand or that are from public lists are not reported.
fn report(bad: HashMap<(String, u16), &'static str>) {
    let Some((url, key)) = SITE.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return }; let t = now();
    let l: Vec<_> = with(|a| { a.told.retain(|_, at| t - *at < MARKED); bad.into_iter().filter_map(|(k, why)| { let kind = *a.given.get(&k)?; if a.told.contains_key(&k) { return None; } a.told.insert(k.clone(), t); let kind = match kind { Kind::Http => "http", Kind::Socks4 => "socks4", Kind::Ovpn => "openvpn", _ => "socks5" }; Some((k.clone(), serde_json::json!({ "kind": kind, "host": k.0, "port": k.1, "why": why }))) }).collect() }); if l.is_empty() { return; }
    std::thread::spawn(move || {
        // Without internet nobody answers, and that is not the fault of the servers.
        let gone = crate::relay::reaches(None).is_err(); let url = format!("{}/report", url.split('?').next().unwrap_or("")); let mut any = false;
        for part in l.chunks(50) { let ok = !gone && matches!(fetch::ask("POST", &url, &key, &serde_json::json!({ "servers": part.iter().map(|p| &p.1).collect::<Vec<_>>() }).to_string()), Ok((200..=299, _))); any |= ok; if !ok { with(|a| for p in part { a.told.remove(&p.0); }); } }
        // The website tests them now. Then the list is asked for again, with others in their place.
        if any { std::thread::sleep(Duration::from_secs(45)); with(|a| a.asked = 0); }
    });
}
/// The file of an OpenVPN server in the list.
pub fn file(host: &str, port: u16) -> Option<String> { with(|a| a.state.good.iter().find(|s| s.kind == Kind::Ovpn && s.port == port && s.host == host).and_then(|s| s.config.clone())) }

/// Works through a list with several threads. `each` says false when it is enough.
fn many<T: Send + Sync>(l: &[T], threads: usize, each: impl Fn(&T) -> bool + Sync) {
    let (next, over) = (AtomicUsize::new(0), AtomicBool::new(false));
    std::thread::scope(|s| for _ in 0..threads.min(l.len()) {
        let _ = std::thread::Builder::new().stack_size(256 * 1024).spawn_scoped(s, || while !over.load(Relaxed) && !STOP.load(Relaxed) { let Some(t) = l.get(next.fetch_add(1, Relaxed)) else { break }; if !each(t) { over.store(true, Relaxed); } });
    });
}
/// The list of the website is asked for again after so many seconds.
const AGAIN: i64 = 60;
/// Somebody signed in or out. The list is fetched at once, so it is there before the page is opened.
pub fn site(to: Option<(String, String)>) {
    { let mut s = SITE.lock().unwrap_or_else(|e| e.into_inner()); if *s == to { return; } *s = to.clone(); }
    with(|a| { a.asked = 0; a.given.clear(); a.told.clear(); a.state.good.clear(); a.state.turn += 1; a.state.when = 0; a.state.error.clear(); }); if to.is_some() { load(); }
}
/// Only the website, never the public lists: those are looked through when the person presses for it.
fn load() {
    if SITE.lock().unwrap_or_else(|e| e.into_inner()).is_none() || !with(|a| { let free = a.state.now.is_empty(); if free { a.state.now = "site"; a.asked = now(); } free }) { return; }
    // A search that was stopped before must not cut this list short.
    STOP.store(false, Relaxed); std::thread::spawn(|| { from_account(); with(|a| a.state.now = ""); });
}
/// Asks the website with the key of the account. True: its list is here.
fn from_account() -> bool {
    let site = || SITE.lock().unwrap_or_else(|e| e.into_inner()).clone(); let Some(was) = site() else { return false };
    let (mut l, mut why, mut seen, mut after) = (vec![], "The website has no servers at the moment.", HashSet::new(), String::new()); let mut broke = false;
    loop {
        let url = if after.is_empty() { was.0.clone() } else { format!("{}&after={after}", was.0) };
        match fetch::ask("GET", &url, &was.1, "") {
            Ok((200, t)) => { let (page, next) = from_site(&t); l.extend(page.into_iter().filter(|s| seen.insert((s.kind == Kind::Ovpn, s.host.clone(), s.port)))); with(|a| a.state.found = l.len()); if l.len() >= MOST_SITE || next.is_empty() || next == after || STOP.load(Relaxed) || site().as_ref() != Some(&was) { break; } after = next; }
            // What is here already is better than nothing.
            Ok((401, _)) => { why = "The website does not know this sign-in any more. Sign in again."; break; } _ => { (why, broke) = ("The website does not answer at the moment.", true); break; }
        }
    }
    // Half a list does not take the place of a whole one.
    if broke && with(|a| a.state.good.len() > l.len()) { with(|a| a.asked = now()); return true; }
    l.truncate(MOST_SITE); l.sort_by_key(|s| s.ms);
    // Meanwhile somebody signed out, or in as another one.
    if site().as_ref() != Some(&was) { with(|a| a.asked = 0); return false; }
    with(|a| { a.asked = now(); if l.is_empty() { a.state.error = why.into(); return false; } let t = now(); a.bad.retain(|_, at| t - *at < MARKED); a.given = l.iter().map(|s| ((s.host.clone(), s.port), s.kind)).collect(); let mut l = l; for s in &mut l { s.bad = a.bad.contains_key(&(s.host.clone(), s.port)); }
        a.state.error.clear(); (a.state.done, a.state.total, a.state.found) = (l.len(), l.len(), l.len()); if a.state.good != l { a.state.good = l; a.state.turn += 1; } a.state.when = now(); true })
}
/// Fetches the public lists.
fn gather() {
    static ONE: Mutex<()> = Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); if with(|a| now() - a.fetched <= FRESH && !a.seen.is_empty()) { return; }
    with(|a| { a.seen.clear(); a.files.clear(); a.state.found = 0; for s in &mut a.state.sources { (s.count, s.error) = (None, String::new()); } });
    let l: Vec<_> = lines().enumerate().collect();
    many(&l, 8, |(i, (repo, files))| {
        let (mut here, mut trouble) = (HashSet::new(), String::new());
        for (kind, path) in files {
            let n = KINDS.iter().position(|k| k.0 == *kind).unwrap() as u8;
            match text(&format!("https://raw.githubusercontent.com/{repo}/HEAD/{}", path.replace(' ', "%20"))) {
                Ok(t) if n == 3 => for (key, file) in t.lines().filter_map(gate) { with(|a| { a.files.entry(key).or_insert(file); }); here.insert(key); },
                Ok(t) => here.extend(t.lines().filter_map(|l| address(l, n))),
                Err(e) => trouble = e.to_string(),
            }
        }
        with(|a| { for k in &here { *a.seen.entry(*k).or_default() += 1; } a.state.found = a.seen.len(); let s = &mut a.state.sources[*i]; s.count = Some(here.len()); if here.is_empty() { s.error = if trouble.is_empty() { "Nothing useful in it".into() } else { trouble }; } });
        true
    });
    if !STOP.load(Relaxed) { with(|a| a.fetched = now()); }
}
fn find() {
    if from_account() { return; }
    with(|a| { a.state.now = "lists"; a.state.good.clear(); a.state.turn += 1; });
    if with(|a| now() - a.fetched > FRESH || a.seen.is_empty()) { gather(); if STOP.load(Relaxed) { return; } }
    // What many lists name is more likely to be there. The kinds take turns.
    let mut by: [Vec<(u16, Key)>; 4] = Default::default();
    with(|a| for (k, n) in &a.seen { by[k.0 as usize].push((*n, *k)); });
    for l in &mut by { l.sort_by(|a, b| b.cmp(a)); }
    by[3].truncate(80); // these also need OpenVPN and administrator rights: they must not crowd out the rest
    let longest = by.iter().map(Vec::len).max().unwrap_or(0);
    let todo: Vec<Key> = (0..longest).flat_map(|i| [2, 0, 1, 3].map(|k| by[k].get(i).map(|x| x.1))).flatten().take(MOST).collect();
    with(|a| (a.state.now, a.state.done, a.state.total) = ("tests", 0, todo.len()));
    if let Some(tell) = TELL.get() { tell(todo.iter().map(|k| k.1.to_string()).collect()); }
    many(&todo, AT_ONCE, |k| {
        let ms = try_one(*k);
        with(|a| {
            a.state.done += 1;
            if let Some(ms) = ms { if !STOP.load(Relaxed) {
                let s = Server { kind: KINDS[k.0 as usize].1, host: k.1.to_string(), port: k.2, country: geo::country(k.1.into()).into(), ms, file: k.0 == 3, config: a.files.get(k).cloned(), bad: false };
                let at = a.state.good.partition_point(|g| g.ms < ms); a.state.good.insert(at, s); a.state.turn += 1;
            } }
            a.state.good.len() < ENOUGH
        })
    });
}
/// The list of the website. It is looked through like any other: only addresses of the open internet, only clean files.
fn from_site(t: &str) -> (Vec<Server>, String) {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct One { kind: String, host: String, port: u16, ms: u32, config: Option<String> }
    let v: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
    let l: Vec<Server> = v["servers"].as_array().into_iter().flatten().filter_map(|s| {
        let s: One = serde_json::from_value(s.clone()).ok()?;
        let kind = match s.kind.as_str() { "http" | "https" => Kind::Http, "socks4" => Kind::Socks4, "socks5" => Kind::Socks, "openvpn" => Kind::Ovpn, _ => return None };
        let ip: Ipv4Addr = s.host.parse().ok()?;
        let config = if kind == Kind::Ovpn { Some(ovpn::clean(&s.config?).ok()?.0) } else { None };
        (is_public(ip) && port_ok(s.port)).then(|| Server { kind, host: s.host, port: s.port, country: geo::country(ip.into()).into(), ms: s.ms.max(1), file: config.is_some(), config, bad: false })
    }).collect();
    // Where the next page begins, in the words of the website.
    let next = v["next"].as_str().filter(|s| s.len() <= 200 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~".contains(&b))).unwrap_or("").to_string(); (l, next)
}
fn text(url: &str) -> Res<String> {
    let mut b = vec![];
    fetch::get(url, |p, _| { b.extend_from_slice(p); if b.len() > LONGEST { Err("The list is too long.".into()) } else { Ok(()) } })?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}

/// Only addresses of the open internet: a list of strangers must not lead into the own network.
fn is_public(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !matches!((a, b, c), (0 | 10 | 127, ..) | (100, 64..=127, _) | (169, 254, _) | (172, 16..=31, _) | (192, 0, 0 | 2) | (192, 88, 99) | (192, 168, _) | (198, 18 | 19, _) | (198, 51, 100) | (203, 0, 113) | (224..=255, ..))
}
/// No proxy lives where mail, files, remote desktops and databases do.
fn port_ok(p: u16) -> bool { !matches!(p, 0 | 7 | 19 | 21..=23 | 25 | 53 | 110 | 111 | 135..=139 | 143 | 389 | 445 | 465 | 587 | 636 | 993 | 995 | 1433 | 1521 | 3306 | 3389 | 5432 | 5900 | 6379 | 11211 | 27017) }
/// `1.2.3.4:80`, `socks5://1.2.3.4:1080` and the like. A kind in the line wins over the kind of the file.
fn address(l: &str, kind: u8) -> Option<Key> {
    let w = l.trim().split([' ', '\t', ',', '|', ';', '#']).next()?;
    let (kind, rest) = match w.split_once("://") { Some((s, r)) => (match s.to_ascii_lowercase().as_str() { "http" | "https" => 0, "socks4" | "socks4a" => 1, "socks5" | "socks5h" => 2, _ => return None }, r.trim_end_matches('/')), None => (kind, w) };
    let mut p = rest.split(':');
    let (ip, port) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    (is_public(ip) && port_ok(port)).then_some((kind, ip, port))
}
/// A line of VPN Gate: the last column is the OpenVPN file. What could start a program or lead elsewhere is taken out of it.
fn gate(l: &str) -> Option<(Key, String)> {
    if l.starts_with(['*', '#']) { return None; }
    let raw = String::from_utf8(plain64(l.rsplit(',').next()?.trim())?).ok()?;
    let text = ovpn::clean(&raw).ok()?.0;
    let mut r = text.lines().find_map(|l| l.trim().strip_prefix("remote "))?.split_whitespace();
    let (ip, port): (Ipv4Addr, u16) = (r.next()?.parse().ok()?, r.next()?.parse().ok()?);
    (is_public(ip) && port_ok(port)).then_some(((3, ip, port), text))
}
fn plain64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut have, mut bits) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    if s.len() < 40 || s.len() > 64 * 1024 { return None; }
    for c in s.trim_end_matches('=').bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        (have, bits) = (have << 6 | v as u32, bits + 6);
        if bits >= 8 { bits -= 8; out.push((have >> bits) as u8); }
    }
    Some(out)
}

fn try_one(k: Key) -> Option<u32> {
    let t = std::time::Instant::now();
    if k.0 < 3 { proves(KINDS[k.0 as usize].1, k.1, k.2, None, Duration::from_secs(4)).ok()?; } else {
        let udp = with(|a| a.files.get(&k).is_some_and(|f| f.lines().any(|l| l.trim().starts_with("proto udp"))));
        speaks_openvpn((k.1, k.2).into(), udp)?;
    }
    Some((t.elapsed().as_millis() as u32).max(1))
}
/// The first packet of OpenVPN, and whether the right one comes back. Nobody is signed in.
fn speaks_openvpn(to: std::net::SocketAddr, udp: bool) -> Option<()> {
    use std::io::{Read, Write};
    let wait = Some(Duration::from_secs(3));
    let mut hello = [0u8; 14];
    hello[0] = 7 << 3;
    hello[1..9].copy_from_slice(&fetch::random::<8>()?);
    let good = |b: &[u8]| (b.len() >= 14 && b[0] >> 3 == 8).then_some(());
    let mut b = [0u8; 2048];
    if udp {
        let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        s.set_read_timeout(wait).ok()?; s.connect(to).ok()?; s.send(&hello).ok()?;
        let n = s.recv(&mut b).ok()?;
        return good(&b[..n]);
    }
    let mut s = std::net::TcpStream::connect_timeout(&to, wait?).ok()?;
    s.set_read_timeout(wait).ok()?;
    s.write_all(&[&[0, 14][..], &hello].concat()).ok()?;
    let mut n = [0u8; 2]; s.read_exact(&mut n).ok()?;
    let n = (u16::from_be_bytes(n) as usize).min(2048);
    s.read_exact(&mut b[..n]).ok()?;
    good(&b[..n])
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Page after page until the website names no next one. A list the window has is not sent again, and half a list does not replace a whole one.
    #[test]
    fn long_lists_come_in_pages() {
        use std::io::{Read, Write}; static BAD: AtomicBool = AtomicBool::new(false); let host = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let url = format!("http://{}/api/v1/servers?limit={PAGE}", host.local_addr().unwrap());
        std::thread::spawn(move || for s in host.incoming() { let mut s = s.unwrap(); let mut b = [0; 4096]; let n = s.read(&mut b).unwrap(); let t = String::from_utf8_lossy(&b[..n]).into_owned(); let page: usize = t.split_once("&after=p").map_or(0, |x| x.1.split(' ').next().unwrap().parse().unwrap());
            let l: Vec<_> = (0..PAGE).map(|i| serde_json::json!({ "kind": "http", "host": format!("8.{}.{}.{}", page / 100 + 1, page % 100, i % 250), "port": 8000 + i / 250, "ms": 5000 - i })).collect(); let code = if BAD.load(Relaxed) && page == 3 { 500 } else { 200 };
            let a = serde_json::json!({ "servers": l, "next": if page < 200 { serde_json::json!(format!("p{}", page + 1)) } else { serde_json::Value::Null } }).to_string(); let _ = write!(s, "HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len()); });
        *SITE.lock().unwrap() = Some((url, "k".into())); let t = std::time::Instant::now(); assert!(from_account()); let a = answer(Do::State); println!("{} servers in {:?}", a.good.len(), t.elapsed()); assert!(a.good.len() == MOST_SITE && a.good.is_sorted_by_key(|s| s.ms) && !a.same);
        let t = std::time::Instant::now(); let b = answer(Do::Since(a.turn)); assert!(b.same && b.good.is_empty() && b.turn == a.turn && t.elapsed().as_millis() < 100); assert_eq!(answer(Do::Since(a.turn - 1)).good.len(), MOST_SITE);
        BAD.store(true, Relaxed); assert!(from_account() && answer(Do::State).good.len() == MOST_SITE); BAD.store(false, Relaxed);
        // A search that was stopped does not cut the next list short.
        answer(Do::Stop); with(|a| { a.asked = 0; a.state.good.clear(); }); answer(Do::State); let t = std::time::Instant::now(); while with(|a| !a.state.now.is_empty()) { assert!(t.elapsed().as_secs() < 30); std::thread::sleep(Duration::from_millis(50)); } assert_eq!(with(|a| a.state.good.len()), MOST_SITE); site(None); assert!(answer(Do::State).good.is_empty());
    }
    /// With real servers of public lists: how many let encrypted pages through, and that one of these is taken.
    #[test] #[ignore = "asks the internet"]
    fn picks_one_that_works() {
        let t = std::time::Instant::now(); let mut l: Vec<Server> = vec![]; let mut seen = HashSet::new();
        for (repo, files) in lines() { if l.len() > 400 || t.elapsed().as_secs() > 25 { break; } for (kind, path) in files { let n = KINDS.iter().position(|k| k.0 == kind).unwrap() as u8; if n == 3 { continue; } let Ok(t) = text(&format!("https://raw.githubusercontent.com/{repo}/HEAD/{}", path.replace(' ', "%20"))) else { continue }; l.extend(t.lines().filter_map(|x| address(x, n)).filter(|k| seen.insert(*k)).take(40).map(|k| Server { kind: KINDS[k.0 as usize].1, host: k.1.to_string(), port: k.2, country: geo::country(k.1.into()).into(), ms: 1, file: false, config: None, bad: false })); } }
        println!("{} from the lists in {:?}", l.len(), t.elapsed()); with(|a| { a.state.good = l; a.state.turn = 1; });
        for _ in 0..2 { let n = with(|a| a.state.good.len()); let t = std::time::Instant::now(); match pick(None, true, None, &[], None) { Ok(s) => { let r = crate::relay::Route { id: "x".into(), kind: s.kind, host: s.host.clone(), port: s.port, user: String::new(), password: String::new(), only: false, apps: Default::default(), places: Default::default() }; println!("{:?} {} after {:?}, {} dropped, reaches: {:?}", s.kind, s.country, t.elapsed(), n - with(|a| a.state.good.len()), crate::relay::reaches(Some(&r))); with(|a| a.state.good.retain(|g| g.host != s.host)); } Err(e) => println!("none after {:?}: {e}", t.elapsed()) } }
    }
    /// A server of the website that fails is marked and reported once. One that is not from it is never sent. A working mark goes away.
    #[test] #[ignore = "asks the internet"]
    fn failed_servers_are_reported() {
        use std::io::{Read, Write}; let host = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let url = format!("http://{}/api/v1/servers?limit={PAGE}", host.local_addr().unwrap()); let (say, hear) = std::sync::mpsc::channel();
        std::thread::spawn(move || for s in host.incoming() { let mut s = s.unwrap(); let _ = s.set_read_timeout(Some(Duration::from_millis(500))); let (mut t, mut b) = (String::new(), [0; 4096]); while let Ok(n @ 1..) = s.read(&mut b) { t += &String::from_utf8_lossy(&b[..n]); if t.starts_with("GET") || t.ends_with("]}") { break; } }
            let a = if t.starts_with("GET") { serde_json::json!({ "servers": [{ "kind": "http", "host": "9.9.9.9", "port": 8081, "ms": 5 }, { "kind": "socks5", "host": "9.9.9.9", "port": 8082, "ms": 6 }] }).to_string() } else { say.send(t).unwrap(); "{\"ok\":true}".into() }; let _ = write!(s, "HTTP/1.1 200 x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len()); });
        *SITE.lock().unwrap() = Some((url, "k".into())); assert!(from_account()); let own = Server { kind: Kind::Http, host: "9.9.9.9".into(), port: 8083, country: String::new(), ms: 9, file: false, config: None, bad: false }; with(|a| a.state.good.push(own));
        assert!(pick(None, true, Some(Kind::Http), &[], None).is_ok_and(|s| s.host != "9.9.9.9")); let t = hear.recv_timeout(Duration::from_secs(20)).unwrap(); println!("{t}");
        assert!(t.starts_with("POST /api/v1/servers/report ") && t.contains("8081") && t.contains("\"why\":\"silent\"") && !t.contains("8083") && !t.contains("8082")); let bad = |p: u16| with(|a| a.state.good.iter().find(|s| s.host == "9.9.9.9" && s.port == p).unwrap().bad); assert!(bad(8081) && bad(8083) && !bad(8082));
        lost("9.9.9.9", 8081, "no_internet"); lost("9.9.9.9", 8082, "no_internet"); let t = hear.recv_timeout(Duration::from_secs(20)).unwrap(); assert!(t.contains("8082") && t.contains("no_internet") && !t.contains("8081")); assert!(bad(8082) && hear.recv_timeout(Duration::from_secs(5)).is_err());
        assert!(from_account() && bad(8081)); // a new list does not wash the mark off
    }
    #[test]
    fn every_kind_of_the_website_is_taken() {
        let one = |k: &str| format!(r#"{{"kind":"{k}","host":"8.8.8.8","port":3128,"ms":9}}"#);
        let (l, _) = from_site(&format!(r#"{{"servers":[{}]}}"#, ["http", "https", "socks4", "socks5", "other"].map(one).join(",")));
        assert_eq!(l.iter().map(|s| s.kind).collect::<Vec<_>>(), [Kind::Http, Kind::Http, Kind::Socks4, Kind::Socks]);
    }
    #[test]
    fn the_list_is_sound() {
        let l: Vec<_> = lines().collect();
        assert!(l.len() == 50 && l.iter().all(|(r, f)| r.split('/').count() == 2 && !f.is_empty() && f.iter().all(|f| KINDS.iter().any(|k| k.0 == f.0))));
        assert_eq!(l.iter().map(|x| x.0).collect::<HashSet<_>>().len(), l.len());
    }
    #[test]
    fn reads_only_open_addresses() {
        let a = |l: &str| address(l, 0).map(|k| (k.0, k.1.to_string(), k.2));
        assert_eq!(a("8.8.4.4:3128"), Some((0, "8.8.4.4".into(), 3128)));
        assert_eq!(a("socks5://8.8.4.4:1080/"), Some((2, "8.8.4.4".into(), 1080)));
        assert_eq!(a("8.8.4.4:8080 US"), Some((0, "8.8.4.4".into(), 8080)));
        for l in ["", "# x", "10.0.0.1:80", "192.168.1.1:80", "127.0.0.1:80", "100.64.1.1:80", "8.8.4.4:25", "8.8.4.4:3389", "vmess://8.8.4.4:80", "a.example:80", "8.8.4.4"] { assert_eq!(a(l), None, "{l}"); }
    }
    #[test]
    fn reads_the_list_of_the_site() {
        let l = from_site(r#"{"updated":1,"servers":[{"kind":"socks5","host":"8.8.4.4","port":1080,"country":"US","ms":90},{"kind":"http","host":"8.8.8.8","port":3128,"ms":20},{"kind":"http","host":"192.168.1.1","port":80,"ms":1},{"kind":"http","host":"8.8.8.8","port":25,"ms":1},{"kind":"openvpn","host":"8.8.8.8","port":1194,"ms":3},{"kind":"odd","host":"8.8.8.8","port":80}]}"#);
        let mut l = l.0; l.sort_by_key(|s| s.ms); assert_eq!(l.iter().map(|s| (s.host.as_str(), s.ms)).collect::<Vec<_>>(), [("8.8.8.8", 20), ("8.8.4.4", 90)]); assert!(from_site("<html>").0.is_empty());
    }
    #[test]
    fn unpacks() { assert_eq!(plain64("VGhpcyBpcyBhIHRlc3Qgb2YgdGhlIHVucGFja2luZyBwYXJ0Lg==").unwrap(), b"This is a test of the unpacking part."); assert!(plain64("$$$$").is_none()); }
    /// Asks GitHub and strangers' servers for real: cargo test -p whoisthere-core free -- --ignored --nocapture
    #[test]
    #[ignore]
    fn finds_some() {
        answer(Do::Find);
        let t = std::time::Instant::now();
        loop { std::thread::sleep(Duration::from_secs(2)); let s = answer(Do::State); if s.good.len() >= 5 { answer(Do::Stop); } if s.now.is_empty() || t.elapsed().as_secs() > 100 { println!("{} lists, {} without anything, {} addresses, {} of {} tried, {:?}", s.sources.len(), s.sources.iter().filter(|s| !s.error.is_empty()).count(), s.found, s.done, s.total, s.good.iter().map(|g| (g.kind, &g.country, g.ms)).collect::<Vec<_>>()); for x in s.sources.iter().filter(|s| !s.error.is_empty()) { println!("  {} {}", x.repo, x.error); } assert!(!s.good.is_empty()); return; } }
    }
}
