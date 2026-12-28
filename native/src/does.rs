//! What the pages ask for, done away from the windows, so they never wait.
use crate::{desk::{ask_file, copy, save_as, show}, *};
use pcpiper_ui::{kit::decode, shell::{Answer, Job, Tag}};
use std::{collections::VecDeque, sync::{Condvar, OnceLock}};
use whoisthere_core::win::{perf, process};

type Todo = (slint::Weak<BigWindow>, Tag, Job);
fn queue() -> &'static (Mutex<VecDeque<Todo>>, Condvar) {
    static Q: OnceLock<(Mutex<VecDeque<Todo>>, Condvar)> = OnceLock::new();
    Q.get_or_init(|| { for _ in 0..4 { std::thread::spawn(|| loop {
        let (m, c) = queue(); let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
        let t = loop { match g.pop_front() { Some(t) => break t, None => g = c.wait(g).unwrap_or_else(|e| e.into_inner()) } };
        drop(g); one(t);
    }); } Default::default() })
}
pub fn it(w: slint::Weak<BigWindow>, tag: Tag, job: Job) {
    // These can take long, so they get a thread of their own.
    if matches!(job, Job::Ways(_) | Job::Disk(_) | Job::Count | Job::File(_) | Job::Program | Job::End(..) | Job::Closer(..) | Job::Owner(_) | Job::Csv(..) | Job::Tool(_)) { std::thread::spawn(move || one((w, tag, job))); return; }
    let (m, c) = queue(); {
        // Pictures of programs come by the hundred when a page opens, so they wait behind what the pages ask.
        let mut l = m.lock().unwrap_or_else(|e| e.into_inner()); if matches!(job, Job::Icon(_)) { l.push_back((w, tag, job)); } else { let i = l.iter().position(|t| matches!(t.2, Job::Icon(_))).unwrap_or(l.len()); l.insert(i, (w, tag, job)); }
    } c.notify_one();
}
/// A mistake in one answer is written down, and the page hears of it instead of waiting for ever.
fn one((w, tag, job): Todo) {
    let from = std::time::Instant::now(); let a = report::safely(|| answer(job)).unwrap_or_else(|| Answer::Bad("Something went wrong inside of PcPiper. The report button in the bar sends it to its developer.".into()));
    if let Answer::Bad(e) | Answer::Reply(Reply::Error(e)) = &a { report::note("failed", &format!("{}: {e}", tag.to)); } if from.elapsed() > Duration::from_secs(5) && tag.to == "shell" { report::note("slow", &format!("shell {} took {} s", tag.what, from.elapsed().as_secs())); }
    let me = w.clone(); let _ = w.upgrade_in_event_loop(move |_| big::answer(&me, tag, a)); }
fn answer(job: Job) -> Answer {
    #[cfg(debug_assertions)]
    if demo::wanted() { if !matches!(job, Job::Ask(Request::Setting { .. })) { demo::slow(); } if let Some(a) = demo::does(&job) { return a; } }
    let plain = |r: Result<(), String>| r.map_or_else(Answer::Bad, |_| Answer::Json(Value::Null));
    let value = |r: Result<Value, String>| r.map_or_else(Answer::Bad, Answer::Json);
    match job {
        Job::Ask(q) => ask(&q).map_or_else(|e| Answer::Bad(e.to_string()), Answer::Reply),
        Job::Ways(v) => value(serde_json::from_value(v).map_err(|e| e.to_string()).and_then(|d| tunnels::answer(d).map_err(|e| e.to_string()))),
        // The person says first where the table goes.
        Job::Disk(v) if v["Table"].is_u64() => value(save_as(&format!("PcPiper {}.csv", v["name"].as_str().unwrap_or("drive").replace([':', '\\', '/', '*', '?', '"', '<', '>', '|'], "")), "Table (*.csv)", "csv").and_then(|p| p.map_or(Ok(Value::Null), |p| space::answer(space::Disk::Table(v["Table"].as_u64().unwrap_or(0) as u32, p.to_string_lossy().into_owned()))))),
        Job::Disk(v) => value(serde_json::from_value(v).map_err(|e| e.to_string()).and_then(space::answer)),
        Job::End(pid, created) => plain(process::end(pid, created)),
        Job::Closer(pid, created) => value(process::closer(pid, created).and_then(|c| serde_json::to_value(c).map_err(|e| e.to_string()))),
        Job::Count => plain(backend::count_traffic()),
        Job::Icon(path) => Answer::Icon(icon::png(&path).and_then(|b| decode(&b))),
        Job::Here => Answer::Json(json!({ "computer": perf::computer(), "country": backend::home_country(), "data": backend::data_dir() })),
        Job::Tool(v) => value(tools::answer(&v)),
        Job::Ai(v) => value(mcp::answer(&v)),
        Job::Owner(ip) => value(owner(&ip)),
        Job::Csv(name, text) => value(csv(&name, &text)),
        Job::File(ends) => value(choose(&ends)),
        Job::Program => value(program()),
        Job::Copy(text) => plain(copy(&text)),
        Job::Show(path) => plain(show(std::path::Path::new(&path))),
    }
}
/// Who has this address, from the public register of its part of the world. Only when the person asks for it.
fn owner(ip: &str) -> Result<Value, String> {
    let a: std::net::IpAddr = ip.parse().map_err(|_| "This is not an address.".to_string())?;
    let mut t = vec![];
    whoisthere_core::win::fetch::get(&format!("https://rdap.org/ip/{a}"), |b, _| { t.extend_from_slice(b); if t.len() > 1 << 20 { return Err("The answer is too long.".into()); } Ok(()) }).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&t).map_err(|_| "The register gave no usable answer.".to_string())?;
    // The name of the company stands in a card inside of a list of cards.
    let card = |e: &Value| e["vcardArray"][1].as_array().and_then(|l| l.iter().find(|x| x[0] == "fn")).and_then(|x| x[3].as_str()).map(String::from);
    let who = v["entities"].as_array().and_then(|l| l.iter().find(|e| e["roles"].as_array().is_some_and(|r| r.iter().any(|r| r == "registrant"))).or(l.first())).and_then(card);
    Ok(json!({ "who": who.unwrap_or_default(), "name": v["name"].as_str().unwrap_or(""), "from": v["startAddress"].as_str().unwrap_or(""), "to": v["endAddress"].as_str().unwrap_or(""), "country": v["country"].as_str().unwrap_or("") }))
}
/// Puts a table where the person says. Null: they changed their mind.
fn csv(name: &str, table: &str) -> Result<Value, String> {
    let Some(path) = save_as(name, "Table (*.csv)", "csv")? else { return Ok(Value::Null) };
    std::fs::write(&path, table).map_err(|e| e.to_string())?;
    Ok(json!(path))
}
/// Lets the person choose a program and remembers it, so it is there from now on.
fn program() -> Result<Value, String> {
    let Some(p) = ask_file("Programs", "*.exe;*.lnk")? else { return Ok(Value::Null) };
    match ask(&Request::Remember { path: p.to_string_lossy().into_owned() }).map_err(|e| e.to_string())? { Reply::Programs(l) => Ok(l.first().map_or(Value::Null, |a| json!({ "app": a.app, "title": a.title }))), Reply::Error(e) => Err(e), _ => Ok(Value::Null) }
}
/// Lets the person choose a small text file. Null: none was chosen.
fn choose(ends: &[&str]) -> Result<Value, String> {
    let kinds = ends.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
    let Some(path) = ask_file(&kinds, &kinds)? else { return Ok(Value::Null) };
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 28_000 { return Err("This file is too large for a VPN file.".into()); }
    let text = std::fs::read(&path).map_err(|e| e.to_string())?;
    Ok(json!({ "name": path.file_name().unwrap_or_default().to_string_lossy(), "text": String::from_utf8_lossy(&text) }))
}
