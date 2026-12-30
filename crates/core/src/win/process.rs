// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Processes, the services inside them, and what a program calls itself.
use super::{text, text_at, wide};
use std::{collections::HashMap, ffi::c_void, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Services::*, Threading::*}};

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(class: i32, buf: *mut c_void, len: u32, need: *mut u32) -> i32;
    fn NtQueryInformationProcess(process: HANDLE, class: i32, buf: *mut c_void, len: u32, need: *mut u32) -> i32;
}

/// Who runs this program, as Windows numbers people, and whether with administrator rights.
pub fn me() -> (String, bool) {
    use windows_sys::Win32::Security::{Authorization::ConvertSidToStringSidW, *};
    let (mut token, mut up, mut n, mut who, mut name): (HANDLE, u32, u32, [u64; 32], *mut u16) = (null_mut(), 0, 0, [0; 32], null_mut());
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 { return Default::default(); }
        GetTokenInformation(token, TokenElevation, (&mut up as *mut u32).cast(), 4, &mut n);
        let ok = GetTokenInformation(token, TokenUser, who.as_mut_ptr().cast(), 256, &mut n) != 0 && ConvertSidToStringSidW((*(who.as_ptr() as *const TOKEN_USER)).User.Sid, &mut name) != 0;
        CloseHandle(token); let sid = if ok { text_at(name) } else { String::new() }; if ok { LocalFree(name.cast()); } (sid, up != 0)
    }
}

/// Counters as Windows keeps them: they only grow.
#[derive(Clone, Debug)]
pub struct Raw {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub created: i64,
    /// Processor time in units of 100 ns.
    pub cpu: i64,
    pub ram: u64,
    pub read: u64,
    pub write: u64,
    pub threads: u32,
    pub handles: u32,
}

/// The names of all programs that run now, in small letters.
pub fn names() -> std::collections::HashSet<String> { list().into_iter().map(|p| p.name.to_lowercase()).collect() }
/// Every process in one question. Works without administrator rights, also for other people's processes.
pub fn list() -> Vec<Raw> {
    // The full list also says what went to a disk. Without administrator rights there is only the short one, which
    // counts everything a program reads and writes, also what it says to another program.
    static KIND: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(148);
    use std::sync::atomic::Ordering::Relaxed; let kind = KIND.load(Relaxed); let full = kind == 148;
    const TOO_SMALL: i32 = 0xC000_0004u32 as i32;
    let mut buf: Vec<u64> = vec![0; 128 * 1024];
    let filled = loop {
        let mut need = 0;
        let r = unsafe { NtQuerySystemInformation(kind, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need) };
        if r == TOO_SMALL && buf.len() < 16 << 20 { buf.resize((need as usize / 8 + 16 * 1024).max(buf.len() * 2), 0); continue; }
        if r < 0 { if full { KIND.store(5, Relaxed); return list(); } return vec![]; }
        break need as usize;
    };
    let (base, mut at, mut out) = (buf.as_ptr() as *const u8, 0usize, Vec::with_capacity(400));
    // SYSTEM_PROCESS_INFORMATION on 64-bit Windows, 256 bytes before the list of threads.
    while at + 256 <= filled.min(buf.len() * 8) {
        unsafe {
            let p = base.add(at);
            let u4 = |o: usize| (p.add(o) as *const u32).read_unaligned();
            let u8_ = |o: usize| (p.add(o) as *const u64).read_unaligned();
            let (len, name) = ((p.add(56) as *const u16).read_unaligned() as usize / 2, (p.add(64) as *const *const u16).read_unaligned());
            let pid = u8_(80) as u32;
            let name = if name.is_null() { if pid == 0 { "Idle".into() } else { "System".into() } } else { String::from_utf16_lossy(std::slice::from_raw_parts(name, len)) };
            // 256 bytes, 136 for each thread, then the counters of the disks, and where the owner stands.
            let more = 256 + u4(4) as usize * 136; let end = if u4(0) == 0 { filled - at } else { u4(0) as usize };
            if full && pid == std::process::id() { let sid = if more + 56 <= end { u4(more + 52) as usize } else { 0 }; if sid < more || sid + 8 > end || *p.add(sid) != 1 || *p.add(sid + 1) > 15 { KIND.store(5, Relaxed); return list(); } }
            let (read, write) = if full && more + 16 <= end { (u8_(more), u8_(more + 8)) } else { (u8_(232), u8_(240)) };
            out.push(Raw { pid, parent: u8_(88) as u32, name, created: u8_(32) as i64, cpu: (u8_(40) + u8_(48)) as i64, ram: u8_(8), read, write, threads: u4(4), handles: u4(96) });
            match u4(0) { 0 => break, next => at += next as usize }
        }
    }
    out
}

/// Where the program is. Empty when Windows does not say.
pub fn path(pid: u32) -> String {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return String::new(); }
        let (mut buf, mut n) = (vec![0u16; 32768], 32768u32);
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n);
        CloseHandle(h);
        if ok == 0 { String::new() } else { String::from_utf16_lossy(&buf[..n as usize]) }
    }
}

/// What a program's own file says about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named { pub title: String, pub publisher: String, pub version: String }
pub fn named(path: &str) -> Named {
    unsafe {
        let w = wide(path);
        let n = GetFileVersionInfoSizeW(w.as_ptr(), null_mut());
        if n == 0 { return Named::default(); }
        let mut buf = vec![0u8; n as usize];
        if GetFileVersionInfoW(w.as_ptr(), 0, n, buf.as_mut_ptr().cast()) == 0 { return Named::default(); }
        let ask = |key: &str| -> Option<(*const u8, u32)> {
            let (mut p, mut len) = (null_mut::<c_void>(), 0u32);
            (VerQueryValueW(buf.as_ptr().cast(), wide(key).as_ptr(), &mut p, &mut len) != 0 && !p.is_null() && len > 0).then_some((p as *const u8, len))
        };
        let mut langs = vec![];
        if let Some((p, len)) = ask("\\VarFileInfo\\Translation") {
            for i in 0..len as usize / 4 { let q = p.add(i * 4) as *const u16; langs.push(format!("{:04x}{:04x}", q.read_unaligned(), q.add(1).read_unaligned())); }
        }
        langs.extend(["040904b0".into(), "040904e4".into()]);
        let say = |what: &str| langs.iter().find_map(|l| ask(&format!("\\StringFileInfo\\{l}\\{what}")).map(|(p, len)| text(std::slice::from_raw_parts(p as *const u16, len as usize)).trim().to_string()).filter(|s| !s.is_empty())).unwrap_or_default();
        Named { title: say("FileDescription"), publisher: say("CompanyName"), version: say("FileVersion") }
    }
}

/// What is only asked for the one process somebody looks at. What Windows keeps to itself stays empty.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq)]
pub struct Closer { pub command: String, pub user: String, pub admin: Option<bool>, pub cpu_secs: f64, pub peak_ram: u64, pub priority: String }
pub fn closer(pid: u32, created: i64) -> Result<Closer, String> {
    use windows_sys::Win32::{Security::*, System::ProcessStatus::*};
    const COMMAND_LINE: i32 = 60;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return Err("Windows keeps the details of this process to itself.".into()); }
        let mut out = Closer::default();
        let whole = |t: &FILETIME| (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64;
        let mut t: [FILETIME; 4] = std::mem::zeroed();
        if GetProcessTimes(h, &mut t[0], &mut t[1], &mut t[2], &mut t[3]) == 0 || !same_moment(whole(&t[0]), created) { CloseHandle(h); return Err("This process has already ended.".into()); }
        out.cpu_secs = (whole(&t[2]) + whole(&t[3])) as f64 / 1e7;
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        if GetProcessMemoryInfo(h, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32) != 0 { out.peak_ram = m.PeakWorkingSetSize as u64; }
        out.priority = match GetPriorityClass(h) { IDLE_PRIORITY_CLASS => "Lowest", BELOW_NORMAL_PRIORITY_CLASS => "Below normal", NORMAL_PRIORITY_CLASS => "Normal", ABOVE_NORMAL_PRIORITY_CLASS => "Above normal", HIGH_PRIORITY_CLASS => "High", REALTIME_PRIORITY_CLASS => "Highest", _ => "" }.into();
        // A UNICODE_STRING, and its text behind it in the same buffer.
        let (mut buf, mut need) = (vec![0u64; 9000], 0u32);
        if NtQueryInformationProcess(h, COMMAND_LINE, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need) >= 0 {
            let p = buf.as_ptr() as *const u8;
            let (len, at) = (*(p as *const u16) as usize / 2, *(p.add(8) as *const *const u16));
            if !at.is_null() { out.command = String::from_utf16_lossy(std::slice::from_raw_parts(at, len)); }
        }
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(h, TOKEN_QUERY, &mut token) != 0 {
            let (mut up, mut n) = (0u32, 0u32);
            if GetTokenInformation(token, TokenElevation, (&mut up as *mut u32).cast(), 4, &mut n) != 0 { out.admin = Some(up != 0); }
            let mut who = [0u64; 32];
            if GetTokenInformation(token, TokenUser, who.as_mut_ptr().cast(), 256, &mut n) != 0 {
                let (mut name, mut domain, mut a, mut b, mut kind) = ([0u16; 256], [0u16; 256], 256u32, 256u32, 0);
                if LookupAccountSidW(null(), (*(who.as_ptr() as *const TOKEN_USER)).User.Sid, name.as_mut_ptr(), &mut a, domain.as_mut_ptr(), &mut b, &mut kind) != 0 { out.user = text(&name); }
            }
            CloseHandle(token);
        }
        CloseHandle(h);
        Ok(out)
    }
}

/// The process whose window is in front. Store apps are shown in a frame that belongs to Windows: the app inside counts.
pub fn front() -> Option<u32> {
    use windows_sys::{core::BOOL, Win32::UI::WindowsAndMessaging::*};
    unsafe extern "system" fn other(h: HWND, to: isize) -> BOOL {
        let (to, mut pid) = (&mut *(to as *mut (u32, u32)), 0);
        GetWindowThreadProcessId(h, &mut pid);
        if pid != 0 && pid != to.0 { to.1 = pid; 0 } else { 1 }
    }
    unsafe {
        let (h, mut pid) = (GetForegroundWindow(), 0);
        if h.is_null() || IsIconic(h) != 0 { return None; }
        GetWindowThreadProcessId(h, &mut pid);
        if pid == 0 { return None; }
        if path(pid).to_lowercase().ends_with("\\applicationframehost.exe") { let mut two = (pid, 0u32); EnumChildWindows(h, Some(other), &mut two as *mut _ as isize); if two.1 != 0 { return Some(two.1); } }
        Some(pid)
    }
}

/// How long nobody touched the mouse or the keyboard.
pub fn idle_secs() -> u64 {
    use windows_sys::Win32::{System::SystemInformation::GetTickCount, UI::Input::KeyboardAndMouse::*};
    unsafe {
        let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut i) == 0 { return 0; }
        (GetTickCount().wrapping_sub(i.dwTime) / 1000) as u64
    }
}

/// Process id -> the services in it, as (name, name for people).
pub fn services() -> HashMap<u32, Vec<(String, String)>> {
    let mut out: HashMap<u32, Vec<(String, String)>> = HashMap::new();
    unsafe {
        let m = OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE);
        if m.is_null() { return out; }
        let (mut need, mut n, mut resume) = (0u32, 0u32, 0u32);
        let mut buf: Vec<u64> = vec![0; 32 * 1024];
        loop {
            let ok = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need, &mut n, &mut resume, null());
            if ok == 0 && GetLastError() != ERROR_MORE_DATA { break; }
            for s in std::slice::from_raw_parts(buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) {
                let of_user = s.ServiceStatusProcess.dwServiceType & 0x80 != 0;
                let name = |p| { let t = text_at(p); if of_user { without_suffix(&t) } else { t } };
                out.entry(s.ServiceStatusProcess.dwProcessId).or_default().push((name(s.lpServiceName), name(s.lpDisplayName)));
            }
            if ok != 0 || n == 0 { break; }
        }
        CloseServiceHandle(m);
    }
    for v in out.values_mut() { v.sort(); }
    out
}
/// Services of one user carry a number that changes with every sign-in: "cbdhsvc_5a3b2".
fn without_suffix(s: &str) -> String {
    match s.rsplit_once('_') { Some((a, b)) if b.len() >= 4 && b.bytes().all(|c| c.is_ascii_hexdigit()) => a.into(), _ => s.into() }
}

/// The page keeps numbers this large only to about 16 units of 100 ns. No pid is given out twice in that time.
fn same_moment(a: i64, b: i64) -> bool { (a - b).abs() <= 32 }

/// Ends a process, but only the very one that was meant: a pid can be given out again.
pub fn end(pid: u32, created: i64) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return Err(if GetLastError() == ERROR_ACCESS_DENIED { "Windows does not let you end this process without administrator rights.".into() } else { "This process has already ended.".into() }); }
        let mut t: [FILETIME; 4] = std::mem::zeroed();
        let known = GetProcessTimes(h, &mut t[0], &mut t[1], &mut t[2], &mut t[3]) != 0;
        let same = known && same_moment((t[0].dwHighDateTime as i64) << 32 | t[0].dwLowDateTime as i64, created);
        let r = if !same { Err("This process has already ended.".to_string()) } else if TerminateProcess(h, 1) == 0 { Err(format!("Windows refused: {}", std::io::Error::last_os_error())) } else { Ok(()) };
        CloseHandle(h);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_itself() {
        let me = list().into_iter().find(|p| p.pid == std::process::id()).expect("this test is a process");
        assert!(me.ram > 100_000 && me.threads > 0 && me.handles > 0 && me.created > 0);
        assert!(std::env::current_exe().unwrap().to_string_lossy().eq_ignore_ascii_case(&path(me.pid)));
        assert!(path(me.pid).to_lowercase().ends_with(&me.name.to_lowercase()));
    }
    #[test]
    fn looks_closer() {
        let me = list().into_iter().find(|p| p.pid == std::process::id()).unwrap();
        let c = closer(me.pid, me.created as f64 as i64).unwrap(); // as it comes back from the page
        assert!(c.command.contains("whoisthere") && !c.user.is_empty() && c.admin.is_some() && c.peak_ram > 1 << 20 && !c.priority.is_empty(), "{c:?}");
        assert!(closer(me.pid, me.created + 1000).is_err());
    }
    #[test]
    fn names() {
        assert_eq!(without_suffix("cbdhsvc_5a3b2"), "cbdhsvc");
        assert_eq!(without_suffix("My_Service"), "My_Service");
        let n = named(r"C:\Windows\explorer.exe");
        assert!(!n.title.is_empty() && n.publisher.contains("Microsoft") && !n.version.is_empty());
        assert!(services().values().flatten().any(|s| s.0.eq_ignore_ascii_case("RpcSs")));
    }
    #[test]
    fn ends_only_the_one_that_was_meant() {
        let mut child = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let p = list().into_iter().find(|p| p.pid == child.id()).unwrap();
        assert!(end(p.pid, p.created + 1000).is_err());
        assert!(child.try_wait().unwrap().is_none());
        end(p.pid, p.created as f64 as i64).unwrap(); // as it comes back from the page
        assert_eq!(child.wait().unwrap().code(), Some(1));
    }
}
