//! What the pages ask for, done away from the windows, so they never wait.
use crate::*;
use pcpiper_ui::{kit::decode, shell::{Answer, Job, Tag}};
use std::{collections::VecDeque, sync::{Condvar, OnceLock}};
use whoisthere_core::win::{perf, process, wide};

type Todo = (slint::Weak<BigWindow>, Tag, Job);
fn queue() -> &'static (Mutex<VecDeque<Todo>>, Condvar) {
    static Q: OnceLock<(Mutex<VecDeque<Todo>>, Condvar)> = OnceLock::new();
    // Three are enough: the collector answers one after the other anyway.
    Q.get_or_init(|| { for _ in 0..3 { std::thread::spawn(|| loop {
        let (m, c) = queue(); let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
        let t = loop { match g.pop_front() { Some(t) => break t, None => g = c.wait(g).unwrap_or_else(|e| e.into_inner()) } };
        drop(g); one(t);
    }); } Default::default() })
}
pub fn it(w: slint::Weak<BigWindow>, tag: Tag, job: Job) {
    // These can take long, so they get a thread of their own.
    if matches!(job, Job::Ways(_) | Job::Disk(_) | Job::Count | Job::File(_) | Job::End(..) | Job::Closer(..)) { std::thread::spawn(move || one((w, tag, job))); return; }
    let (m, c) = queue(); m.lock().unwrap_or_else(|e| e.into_inner()).push_back((w, tag, job)); c.notify_one();
}
fn one((w, tag, job): Todo) { let a = answer(job); let me = w.clone(); let _ = w.upgrade_in_event_loop(move |_| big::answer(&me, tag, a)); }
fn answer(job: Job) -> Answer {
    #[cfg(debug_assertions)]
    if demo::wanted() { if let Some(a) = demo::does(&job) { return a; } }
    let plain = |r: Result<(), String>| r.map_or_else(Answer::Bad, |_| Answer::Json(Value::Null));
    let value = |r: Result<Value, String>| r.map_or_else(Answer::Bad, Answer::Json);
    match job {
        Job::Ask(q) => ask(&q).map_or_else(|e| Answer::Bad(e.to_string()), Answer::Reply),
        Job::Ways(v) => value(serde_json::from_value(v).map_err(|e| e.to_string()).and_then(|d| tunnels::answer(d).map_err(|e| e.to_string()))),
        Job::Disk(v) => value(serde_json::from_value(v).map_err(|e| e.to_string()).and_then(space::answer)),
        Job::End(pid, created) => plain(process::end(pid, created)),
        Job::Closer(pid, created) => value(process::closer(pid, created).and_then(|c| serde_json::to_value(c).map_err(|e| e.to_string()))),
        Job::Count => plain(backend::count_traffic()),
        Job::Icon(path) => Answer::Icon(icon::png(&path).and_then(|b| decode(&b))),
        Job::Here => Answer::Json(json!({ "computer": perf::computer(), "country": backend::home_country(), "data": backend::data_dir() })),
        Job::File(ends) => value(choose(&ends)),
        Job::Copy(text) => plain(copy(&text)),
    }
}
/// Lets the person choose a small text file. Null: none was chosen.
fn choose(ends: &[&str]) -> Result<Value, String> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let kinds = ends.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
    let filter = wide(&format!("{kinds}\0{kinds}\0\0"));
    let mut file = vec![0u16; 4096];
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    (o.lpstrFilter, o.lpstrFile, o.nMaxFile) = (filter.as_ptr(), file.as_mut_ptr(), file.len() as u32);
    o.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_HIDEREADONLY;
    if unsafe { GetOpenFileNameW(&mut o) } == 0 { return Ok(Value::Null); }
    let path = std::path::PathBuf::from(whoisthere_core::win::text(&file));
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 28_000 { return Err("This file is too large for a VPN file.".into()); }
    let text = std::fs::read(&path).map_err(|e| e.to_string())?;
    Ok(json!({ "name": path.file_name().unwrap_or_default().to_string_lossy(), "text": String::from_utf8_lossy(&text) }))
}
fn copy(text: &str) -> Result<(), String> {
    use windows_sys::Win32::{Foundation::GlobalFree, System::{DataExchange::*, Memory::*}};
    let t = wide(text);
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 { return Err("Another program holds the clipboard. Try again.".into()); }
        EmptyClipboard();
        let m = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
        let to = if m.is_null() { std::ptr::null_mut() } else { GlobalLock(m) };
        let ok = !to.is_null() && { std::ptr::copy_nonoverlapping(t.as_ptr(), to.cast(), t.len()); GlobalUnlock(m); !SetClipboardData(13, m).is_null() }; // 13: text in Unicode; Windows owns it now
        if !ok && !m.is_null() { GlobalFree(m); }
        CloseClipboard();
        if ok { Ok(()) } else { Err("It could not be copied.".into()) }
    }
}
