// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Processes: what the kernel counts about each, and who they are.
use super::line;
use std::{collections::HashMap, ffi::CStr, fs, os::unix::fs::MetadataExt, sync::{Mutex, OnceLock}, time::Instant};

pub fn me() -> (String, bool) { let id = unsafe { libc::geteuid() }; (id.to_string(), id == 0) }

/// Counters as the kernel keeps them: they only grow.
#[derive(Clone, Debug)]
pub struct Raw { pub pid: u32, pub parent: u32, pub name: String, /** Units of 100 ns since 1601, as on Windows. */ pub created: i64, /** Processor time in units of 100 ns. */ pub cpu: i64, pub ram: u64, pub read: u64, pub write: u64, pub threads: u32, pub handles: u32 }
const SINCE_1601: i64 = 116_444_736_000_000_000;
fn tick() -> i64 { static T: OnceLock<i64> = OnceLock::new(); *T.get_or_init(|| 10_000_000 / (unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).max(1) as i64) }
/// When the computer started. Asked once: the kernel moves it when the clock is set, and every process would seem to be a new one.
fn boot() -> i64 { static B: OnceLock<i64> = OnceLock::new(); *B.get_or_init(|| fs::read_to_string("/proc/stat").unwrap_or_default().lines().find_map(|l| l.strip_prefix("btime ")?.trim().parse::<i64>().ok()).unwrap_or(0) * 10_000_000 + SINCE_1601) }

struct Stat { name: String, parent: u32, cpu: i64, threads: u32, created: i64, nice: i64 }
fn stat(pid: u32) -> Option<Stat> {
    // "12 (a name (with) brackets) S 1 ..."
    let t = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?; let (a, b) = (t.find('(')?, t.rfind(')')?); let w: Vec<&str> = t[b + 1..].split_whitespace().collect(); let n = |i: usize| w.get(i - 3).and_then(|v| v.parse::<i64>().ok());
    Some(Stat { name: t[a + 1..b].into(), parent: n(4)? as u32, cpu: (n(14)? + n(15)?) * tick(), nice: n(19)?, threads: n(20)? as u32, created: boot() + n(22)? * tick() })
}
pub fn list() -> Vec<Raw> {
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(1) as u64;
    fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| {
        let pid: u32 = e.file_name().to_str()?.parse().ok()?; let s = stat(pid)?; let part = |f: &str| fs::read_to_string(format!("/proc/{pid}/{f}")).unwrap_or_default();
        // The threads of the kernel are not programs. They stand together as one.
        if pid == 2 || s.parent == 2 { return Some(Raw { pid, parent: s.parent, name: "kernel".into(), created: s.created, cpu: s.cpu, ram: 0, read: 0, write: 0, threads: s.threads, handles: 0 }); }
        let m: Vec<u64> = part("statm").split_whitespace().filter_map(|v| v.parse().ok()).collect(); let io = part("io"); let io = |k: &str| io.lines().find_map(|l| l.strip_prefix(k)?.trim().parse().ok()).unwrap_or(0);
        Some(Raw { pid, parent: s.parent, name: s.name, created: s.created, cpu: s.cpu, ram: m.get(1).unwrap_or(&0).saturating_sub(*m.get(2).unwrap_or(&0)) * page, read: io("read_bytes:"), write: io("write_bytes:"), threads: s.threads, handles: fs::read_dir(format!("/proc/{pid}/fd")).map_or(0, |d| d.count() as u32) })
    }).collect()
}
fn command(pid: u32) -> Vec<String> { fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default().split(|b| *b == 0).filter(|w| !w.is_empty()).map(|w| String::from_utf8_lossy(w).into_owned()).collect() }
/// Only the owner may ask where the program of a process is. For others its first word tells, when it is a whole path.
pub fn path(pid: u32) -> String {
    if let Ok(p) = fs::read_link(format!("/proc/{pid}/exe")) { let p = p.to_string_lossy(); return p.strip_suffix(" (deleted)").unwrap_or(&p).into(); }
    command(pid).into_iter().next().and_then(|w| w.split(' ').next().map(String::from)).filter(|w| w.starts_with('/') && fs::metadata(w).is_ok_and(|m| m.is_file())).unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named { pub title: String, pub publisher: String, pub version: String }
/// Programs with a window have a small file for the menu (.desktop) with their name.
pub fn named(path: &str) -> Named {
    type Names = Option<(HashMap<String, String>, Instant)>; static NAMES: Mutex<Names> = Mutex::new(None); let mut g = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().is_none_or(|n| n.1.elapsed().as_secs() > 300) { *g = Some((super::apps::entries().into_iter().filter(|e| !e.path.is_empty()).map(|e| (e.path, e.name)).collect(), Instant::now())); }
    let n = &g.as_ref().unwrap().0; let title = n.get(path).cloned().or_else(|| { let own = path.rsplit('/').next()?; let dir = &path[..path.len() - own.len()]; (dir.contains("/opt/") || dir.contains("/lib")).then(|| n.iter().find(|(p, _)| p.starts_with(dir) && dir.len() > 9 && dir.matches('/').count() > 3).map(|(_, t)| t.clone())).flatten() });
    Named { title: title.or_else(|| path.rsplit('/').next().map(Into::into)).unwrap_or_default(), ..Default::default() }
}

/// What is only asked for the one process somebody looks at. What the system keeps to itself stays empty.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq)]
pub struct Closer { pub command: String, pub user: String, pub admin: Option<bool>, pub cpu_secs: f64, pub peak_ram: u64, pub priority: String }
fn user(id: u32) -> String { let p = unsafe { libc::getpwuid(id) }; if p.is_null() { id.to_string() } else { unsafe { CStr::from_ptr((*p).pw_name) }.to_string_lossy().into() } }
pub fn closer(pid: u32, created: i64) -> Result<Closer, String> {
    let s = stat(pid).filter(|s| same_moment(s.created, created)).ok_or("This process has already ended.")?; let st = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default(); let get = |k: &str| st.lines().find_map(|l| l.strip_prefix(k)?.split_whitespace().nth(if k == "Uid:" { 1 } else { 0 })?.parse::<u64>().ok()); let id = get("Uid:").or(fs::metadata(format!("/proc/{pid}")).ok().map(|m| m.uid() as u64));
    Ok(Closer { command: command(pid).join(" "), user: id.map_or(String::new(), |i| user(i as u32)), admin: id.map(|i| i == 0), cpu_secs: s.cpu as f64 / 1e7, peak_ram: get("VmHWM:").unwrap_or(0) * 1024, priority: match s.nice { 0 => "Normal", 1..=9 => "Below normal", 10.. => "Lowest", -9..=-1 => "Above normal", _ => "High" }.into() })
}
/// Which window is in front is not told to programs by every desktop, so nobody is asked.
pub fn front() -> Option<u32> { None }
pub fn idle_secs() -> u64 { 0 }
pub fn services() -> HashMap<u32, Vec<(String, String)>> { HashMap::new() }
/// The page keeps numbers this large only to about 16 units of 100 ns. No pid is given out twice in that time.
fn same_moment(a: i64, b: i64) -> bool { (a - b).abs() <= 32 }
/// Ends a process, but only the very one that was meant: a pid can be given out again.
pub fn end(pid: u32, created: i64) -> Result<(), String> {
    if pid < 2 || !stat(pid).is_some_and(|s| same_moment(s.created, created)) { return Err("This process has already ended.".into()); }
    if unsafe { libc::kill(pid as i32, libc::SIGKILL) } == 0 { return Ok(()); }
    Err(match std::io::Error::last_os_error().raw_os_error() { Some(libc::EPERM) => "This process belongs to somebody else, so the system does not let you end it.".into(), _ => "This process has already ended.".into() })
}
/// The name of this Linux, for the settings.
pub fn system() -> String { fs::read_to_string("/etc/os-release").unwrap_or_default().lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|n| n.trim_matches('"').to_string())).unwrap_or_else(|| line("/proc/sys/kernel/ostype")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_itself() {
        let me = list().into_iter().find(|p| p.pid == std::process::id()).expect("this test is a process"); assert!(me.ram > 100_000 && me.threads > 0 && me.handles > 0 && me.created > SINCE_1601); assert_eq!(std::env::current_exe().unwrap().to_string_lossy(), path(me.pid));
        let c = closer(me.pid, me.created as f64 as i64).unwrap(); assert!(c.command.contains("whoisthere") && !c.user.is_empty() && c.peak_ram > 1 << 20 && c.priority == "Normal", "{c:?}"); assert!(closer(me.pid, me.created + 1000).is_err()); assert!(!system().is_empty());
    }
    #[test]
    fn ends_only_what_was_meant() {
        let mut c = std::process::Command::new("sleep").arg("60").spawn().unwrap(); let p = list().into_iter().find(|p| p.pid == c.id()).unwrap(); assert!(end(p.pid, p.created + 10_000_000).is_err()); assert!(c.try_wait().unwrap().is_none()); end(p.pid, p.created).unwrap(); assert!(!c.wait().unwrap().success());
    }
}
