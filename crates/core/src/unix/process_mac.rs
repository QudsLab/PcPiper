// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Processes: what macOS counts about each, and who they are.
use super::{cf::{Device, Where}, told};
use std::{collections::HashMap, ffi::c_void, sync::{Mutex, OnceLock}, time::Instant};

pub fn me() -> (String, bool) { let id = unsafe { libc::geteuid() }; (id.to_string(), id == 0) }
/// Counters as macOS keeps them: they only grow.
#[derive(Clone, Debug)]
pub struct Raw { pub pid: u32, pub parent: u32, pub name: String, /** Units of 100 ns since 1601, as on Windows. */ pub created: i64, /** Processor time in units of 100 ns. */ pub cpu: i64, pub ram: u64, pub read: u64, pub write: u64, pub threads: u32, pub handles: u32 }
const SINCE_1601: i64 = 116_444_736_000_000_000;

pub(super) fn pids() -> Vec<u32> { let mut l = vec![0i32; 8192]; let n = unsafe { libc::proc_listallpids(l.as_mut_ptr().cast(), (l.len() * 4) as i32) }; l.truncate(n.max(0) as usize); l.into_iter().filter(|p| *p > 0).map(|p| p as u32).collect() }
fn about<T>(pid: u32, what: i32) -> Option<T> { let mut v = std::mem::MaybeUninit::<T>::zeroed(); let n = size_of::<T>() as i32; unsafe { (libc::proc_pidinfo(pid as i32, what, 0, v.as_mut_ptr().cast(), n) == n).then(|| v.assume_init()) } }
fn say(b: &[libc::c_char]) -> String { let b: Vec<u8> = b.iter().map(|c| *c as u8).take_while(|c| *c != 0).collect(); String::from_utf8_lossy(&b).into() }
/// The processors of Apple count time in steps of their own.
fn step() -> f64 { static S: OnceLock<f64> = OnceLock::new(); #[repr(C)] #[derive(Default)] struct Base { a: u32, b: u32 } extern "C" { fn mach_timebase_info(b: *mut Base) -> i32; } *S.get_or_init(|| { let mut b = Base::default(); unsafe { mach_timebase_info(&mut b); } if b.b == 0 { 1.0 } else { b.a as f64 / b.b as f64 } }) }
fn started(b: &libc::proc_bsdinfo) -> i64 { b.pbi_start_tvsec as i64 * 10_000_000 + b.pbi_start_tvusec as i64 * 10 + SINCE_1601 }
/// "1-02:03:04.50" or "3:04.50" in units of 100 ns
fn time(s: &str) -> i64 { let (d, t) = s.split_once('-').unwrap_or(("0", s)); let t = t.split(':').fold(0.0, |a, p| a * 60.0 + p.parse::<f64>().unwrap_or(0.0)); ((d.parse::<f64>().unwrap_or(0.0) * 86400.0 + t) * 1e7) as i64 }
/// Programs of others are only told about by `ps`, which may ask everything: memory and processor time.
fn others() -> HashMap<u32, (u64, i64, u32, String, i64)> {
    told("/bin/ps", &["-axo", "pid=,ppid=,rss=,time=,etime=,comm="]).lines().filter_map(|l| { let mut w = l.split_whitespace(); let (pid, up, ram, cpu, since) = (w.next()?.parse().ok()?, w.next()?.parse().ok()?, w.next()?.parse::<u64>().ok()?, time(w.next()?), time(w.next()?)); Some((pid, (ram * 1024, cpu, up, w.collect::<Vec<_>>().join(" "), since))) }).collect()
}
pub fn list() -> Vec<Raw> {
    // When those of others started is only known to a second, so the first answer stays.
    static BEGAN: Mutex<Option<HashMap<u32, i64>>> = Mutex::new(None); let mut g = BEGAN.lock().unwrap_or_else(|e| e.into_inner()); let began = g.get_or_insert_default(); let other = others(); began.retain(|p, _| other.contains_key(p)); let now = (crate::moment() * 1e7) as i64 + SINCE_1601;
    pids().into_iter().filter_map(|pid| {
        let more = other.get(&pid); let b = about::<libc::proc_bsdinfo>(pid, libc::PROC_PIDTBSDINFO); let t = about::<libc::proc_taskinfo>(pid, libc::PROC_PIDTASKINFO); let mut r: libc::rusage_info_v2 = unsafe { std::mem::zeroed() }; let known = unsafe { libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V2, (&mut r as *mut libc::rusage_info_v2).cast()) } == 0;
        let (name, parent, created, handles) = match &b { Some(b) => { let n = say(&b.pbi_name); (if n.is_empty() { say(&b.pbi_comm) } else { n }, b.pbi_ppid, started(b), b.pbi_nfiles) } None => { let m = more?; (m.3.rsplit('/').next()?.to_string(), m.2, *began.entry(pid).or_insert(now - m.4), 0) } };
        Some(Raw { pid, parent, name, created, cpu: t.as_ref().map(|t| ((t.pti_total_user + t.pti_total_system) as f64 * step() / 100.0) as i64).or(more.map(|m| m.1)).unwrap_or(0), ram: if known { r.ri_phys_footprint } else { more.map_or(0, |m| m.0) }, read: r.ri_diskio_bytesread, write: r.ri_diskio_byteswritten, threads: t.map_or(0, |t| t.pti_threadnum as u32), handles })
    }).collect()
}
pub fn path(pid: u32) -> String { let mut b = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize]; let n = unsafe { libc::proc_pidpath(pid as i32, b.as_mut_ptr().cast::<c_void>(), b.len() as u32) }; if n <= 0 { return String::new(); } String::from_utf8_lossy(&b[..n as usize]).into() }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named { pub title: String, pub publisher: String, pub version: String }
/// "/Applications/Safari.app/Contents/MacOS/Safari" belongs to Safari, and so do its helpers inside.
pub(super) fn bundle(path: &str) -> Option<&str> { path.find(".app/").map(|i| &path[..i + 4]) }
pub fn named(path: &str) -> Named {
    let Some(b) = bundle(path) else { return Named { title: path.rsplit('/').next().unwrap_or("").into(), ..Default::default() } };
    Named { title: b.rsplit('/').next().unwrap_or("").trim_end_matches(".app").into(), version: told("/usr/bin/plutil", &["-extract", "CFBundleShortVersionString", "raw", "-o", "-", &format!("{b}/Contents/Info.plist")]).trim().into(), publisher: if b.starts_with("/System/") { "Apple".into() } else { String::new() } }
}
/// What is only asked for the one process somebody looks at. What the system keeps to itself stays empty.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq)]
pub struct Closer { pub command: String, pub user: String, pub admin: Option<bool>, pub cpu_secs: f64, pub peak_ram: u64, pub priority: String }
fn same(pid: u32, created: i64) -> bool { match about::<libc::proc_bsdinfo>(pid, libc::PROC_PIDTBSDINFO) { Some(b) => same_moment(started(&b), created), None => list().iter().any(|p| p.pid == pid && same_moment(p.created, created)) } }
pub fn closer(pid: u32, created: i64) -> Result<Closer, String> {
    if !same(pid, created) { return Err("This process has already ended.".into()); }
    let id = pid.to_string(); let one = |what: &str| told("/bin/ps", &["-ww", "-o", what, "-p", &id]).trim().to_string(); let user = one("user="); let nice = one("nice=").parse().unwrap_or(0);
    Ok(Closer { command: one("command="), admin: (!user.is_empty()).then_some(user == "root"), user, cpu_secs: time(&one("time=")) as f64 / 1e7, peak_ram: { let mut r: libc::rusage_info_v4 = unsafe { std::mem::zeroed() }; if unsafe { libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V4, (&mut r as *mut libc::rusage_info_v4).cast()) } == 0 { r.ri_lifetime_max_phys_footprint } else { 0 } }, priority: level(nice).into() })
}
fn level(nice: i32) -> &'static str { match nice { 0 => "Normal", 1..=9 => "Below normal", 10.. => "Lowest", _ => "Above normal" } }
/// The program in front, asked at most each few seconds.
pub fn front() -> Option<u32> {
    static LAST: Mutex<Option<(Instant, Option<u32>)>> = Mutex::new(None); let mut g = LAST.lock().unwrap_or_else(|e| e.into_inner()); if let Some((t, p)) = *g { if t.elapsed().as_secs() < 4 { return p; } }
    let name = told("/usr/bin/lsappinfo", &["front"]); let p = (!name.trim().is_empty()).then(|| told("/usr/bin/lsappinfo", &["info", "-only", "pid", name.trim()])).and_then(|t| t.rsplit('=').next()?.trim().parse().ok()); *g = Some((Instant::now(), p)); p
}
pub fn idle_secs() -> u64 { Device::all("IOHIDSystem").first().and_then(|d| d.get("HIDIdleTime", Where::Here)?.number()).map_or(0, |n| (n / 1e9) as u64) }
pub fn services() -> HashMap<u32, Vec<(String, String)>> { HashMap::new() }
/// The page keeps numbers this large only to about 16 units of 100 ns. No pid is given out twice in that time.
fn same_moment(a: i64, b: i64) -> bool { (a - b).abs() <= 32 }
/// Ends a process, but only the very one that was meant: a pid can be given out again.
pub fn end(pid: u32, created: i64) -> Result<(), String> {
    if pid < 2 || !same(pid, created) { return Err("This process has already ended.".into()); } if unsafe { libc::kill(pid as i32, libc::SIGKILL) } == 0 { return Ok(()); }
    Err(match std::io::Error::last_os_error().raw_os_error() { Some(libc::EPERM) => "This process belongs to somebody else, so the system does not let you end it.".into(), _ => "This process has already ended.".into() })
}
pub fn system() -> String { format!("macOS {}", super::perf::sys_text(c"kern.osproductversion")) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Microseconds this program really worked, as the system counts them. A busy Mac gives it far less than the clock says.
    fn spent() -> i64 { let mut u: libc::rusage = unsafe { std::mem::zeroed() }; assert_eq!(unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) }, 0); [u.ru_utime, u.ru_stime].iter().map(|t| t.tv_sec * 1_000_000 + t.tv_usec as i64).sum() }
    #[test]
    fn finds_itself() {
        let all = list(); assert!(all.len() > 20); let me = all.into_iter().find(|p| p.pid == std::process::id()).expect("this test is a process"); assert!(me.ram > 100_000 && me.threads > 0 && me.created > SINCE_1601, "{me:?}"); assert_eq!(std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap().to_string_lossy(), path(me.pid));
        let c = closer(me.pid, me.created as f64 as i64).unwrap(); assert!(c.command.contains("whoisthere") && !c.user.is_empty() && c.peak_ram > 1 << 20, "{c:?}"); assert_eq!(c.priority, level(unsafe { libc::getpriority(libc::PRIO_PROCESS, 0) })); assert_eq!([0, 5, 15, -5].map(level), ["Normal", "Below normal", "Lowest", "Above normal"]); assert!(closer(me.pid, me.created + 1000).is_err());
        assert_eq!((time("1-02:03:04.50"), time("3:04.50")), (937_845_000_000, 1_845_000_000)); println!("{:?} {} {:?}", front(), idle_secs(), system());
        let before = list().into_iter().find(|p| p.pid == me.pid).unwrap().cpu; let (from, worked) = (Instant::now(), spent()); while spent() - worked < 400_000 && from.elapsed().as_secs() < 60 { std::hint::black_box(1); } let took = list().into_iter().find(|p| p.pid == me.pid).unwrap().cpu - before; assert!(took > 3_000_000, "{took}");
    }
    #[test]
    fn ends_only_what_was_meant() {
        let mut c = std::process::Command::new("sleep").arg("60").spawn().unwrap(); let p = list().into_iter().find(|p| p.pid == c.id()).unwrap(); assert!(end(p.pid, p.created + 10_000_000).is_err()); assert!(c.try_wait().unwrap().is_none()); end(p.pid, p.created).unwrap(); assert!(!c.wait().unwrap().success());
    }
}
