// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Questions and answers between the window and the background service: one line of JSON each, over a
//! named pipe that only people signed in at this computer can open.
use crate::{engine::Engine, model::*, win::wide, Res};
use std::{fs::File, io::{BufRead, BufReader, Read, Write}, os::windows::{fs::OpenOptionsExt, io::FromRawHandle}, ptr::null_mut, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc}, time::Duration};
use windows_sys::Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*, System::Pipes::*};

/// A build for testing has its own, so it does not talk to the program somebody uses.
pub const PIPE: &str = if cfg!(debug_assertions) { r"\\.\pipe\WhoIsThere-dev" } else { r"\\.\pipe\WhoIsThere" };
/// Windows itself and administrators may do everything, people at this computer may ask. Nobody else.
const WHO: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)";
const LONGEST: u64 = 64 * 1024;
const AT_ONCE: usize = 16;
/// Before a question: the answer may be packed. Before an answer: it is, and its length follows.
const SMALL: u8 = b'~';

/// Answers until the process ends.
pub fn serve(pipe: &str, engine: Arc<Engine>) -> Res<()> {
    let busy = Arc::new(AtomicUsize::new(0));
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(WHO).as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) } == 0 { return Err(std::io::Error::last_os_error().into()); }
    let rights = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
    let door = |first: u32| { let h = unsafe { CreateNamedPipeW(wide(pipe).as_ptr(), PIPE_ACCESS_DUPLEX | first, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 256 * 1024, 16 * 1024, 0, &rights) }; if h == INVALID_HANDLE_VALUE { Err(std::io::Error::last_os_error()) } else { Ok(h) } };
    let mut h = door(FILE_FLAG_FIRST_PIPE_INSTANCE)?; // fails when another program already took the name
    loop {
        while busy.load(SeqCst) >= AT_ONCE { std::thread::sleep(Duration::from_millis(50)); }
        let ready = unsafe { ConnectNamedPipe(h, null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED };
        // The next door is open before this one is used, so there is never a moment in which nobody seems to be here.
        let next = door(0)?; let f = unsafe { File::from_raw_handle(std::mem::replace(&mut h, next)) };
        if !ready { continue; }
        let (engine, n) = (engine.clone(), busy.clone());
        n.fetch_add(1, SeqCst);
        std::thread::spawn(move || { let _ = talk(f, &engine); n.fetch_sub(1, SeqCst); });
    }
}

/// Is the other end this same program?
fn ours(f: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    let mut pid = 0;
    let ok = unsafe { GetNamedPipeClientProcessId(f.as_raw_handle() as _, &mut pid) } != 0;
    ok && std::env::current_exe().is_ok_and(|me| me.to_string_lossy().eq_ignore_ascii_case(&crate::win::process::path(pid)))
}
fn changes(q: &Request) -> bool { matches!(q, Request::Set { .. } | Request::KeepWhose { .. } | Request::Block { .. } | Request::Pause { .. } | Request::AskFirst { .. } | Request::Limit { .. } | Request::Ads { .. } | Request::Site { .. } | Request::Remember { .. } | Request::VpnProfile { .. } | Request::VpnApps { .. } | Request::VpnRun { .. } | Request::OvpnRun { .. } | Request::Fit { .. } | Request::Carried { .. }) }
fn talk(f: File, engine: &Engine) -> Res<()> {
    let (mut from, mut to) = (BufReader::new(f.try_clone()?), f);
    loop {
        let mut line = String::new();
        if from.by_ref().take(LONGEST).read_line(&mut line)? == 0 { return Ok(()); }
        // The window asks for the answer in a packed form: each second it gets all processes and connections.
        let small = line.starts_with(SMALL as char); let answer = match serde_json::from_str(line.trim_start_matches(SMALL as char)) {
            // What is inside the packets of others is only for administrators: this program shows it to the one who allowed it.
            Ok(Request::Packets { on: true, .. } | Request::Record { .. } | Request::Tries { .. } | Request::Tests { .. }) if !ours(&to) => Reply::Error("only PcPiper itself may see packets".into()),
            // The rights stay for as long as the computer runs, so nobody else may use them to change anything.
            Ok(q) if changes(&q) && !ours(&to) => Reply::Error("only PcPiper itself may change this".into()),
            Ok(q) => engine.answer(q), Err(e) => Reply::Error(format!("not a question I know: {e}")) };
        let mut out = serde_json::to_vec(&answer)?;
        if small { let b = crate::pack(&out); to.write_all(&[&[SMALL][..], &(b.len() as u32).to_le_bytes(), &b].concat())?; continue; }
        out.push(b'\n');
        to.write_all(&out)?;
        if !line.ends_with('\n') { return Ok(()); }
    }
}

/// The window's end.
pub struct Client(BufReader<File>, /** Only plain answers. */ bool);
impl Client {
    /// None: the service does not run.
    pub fn open(pipe: &str) -> Option<Client> {
        // The other end may learn who we are, but not act for us.
        let until = std::time::Instant::now() + Duration::from_secs(4);
        while std::time::Instant::now() < until {
            match std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(pipe) {
                Ok(f) => return Some(Client(BufReader::new(f), false)),
                // It is there, but talks to somebody else just now.
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => unsafe { WaitNamedPipeW(wide(pipe).as_ptr(), 150); },
                Err(_) => return None,
            }
        }
        None
    }
    pub fn ask(&mut self, q: &Request) -> Res<Reply> {
        if !self.1 {
            self.0.get_mut().write_all(&[&[SMALL][..], &serde_json::to_vec(q)?, b"\n"].concat())?;
            if self.0.fill_buf()?.first() == Some(&SMALL) {
                let mut h = [0u8; 5]; self.0.read_exact(&mut h)?; let mut b = vec![0u8; u32::from_le_bytes([h[1], h[2], h[3], h[4]]) as usize]; self.0.read_exact(&mut b)?;
                return Ok(serde_json::from_slice(&crate::unpack(&b).ok_or("the answer was damaged")?)?);
            }
            // An older service, right after an update: it did not understand, and is asked in the plain way.
            self.1 = true; let mut no = String::new(); if self.0.read_line(&mut no)? == 0 { return Err("the service closed the connection".into()); }
        }
        let mut line = serde_json::to_vec(q)?;
        line.push(b'\n');
        self.0.get_mut().write_all(&line)?;
        let mut answer = String::new();
        if self.0.read_line(&mut answer)? == 0 { return Err("the service closed the connection".into()); }
        Ok(serde_json::from_str(&answer)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asks_and_answers() {
        let dir = std::env::temp_dir().join(format!("whoisthere-pipe-{}", std::process::id()));
        let e = Arc::new(Engine::start(&dir).unwrap());
        let name = format!("{PIPE}-test-{}", std::process::id());
        assert!(Client::open(&name).is_none());
        let (n, s) = (name.clone(), e.clone());
        std::thread::spawn(move || serve(&n, s).unwrap());
        let wait = |f: &mut dyn FnMut() -> bool| assert!((0..200).any(|_| f() || { std::thread::sleep(Duration::from_millis(50)); false }));
        let mut a = None;
        wait(&mut || { a = Client::open(&name); a.is_some() });
        let mut a = a.unwrap();
        wait(&mut || matches!(a.ask(&Request::Now).unwrap(), Reply::Now(s) if s.procs.len() > 10)); // the first look takes a moment
        let now = serde_json::to_vec(&a.ask(&Request::Now).unwrap()).unwrap(); let small = crate::pack(&now); println!("{} bytes, packed {}", now.len(), small.len()); assert!(small.len() * 3 < now.len());
        // Many at the same moment all get through: a window that is told "nobody there" would ask for rights again.
        std::thread::scope(|s| for _ in 0..12 { let name = &name; s.spawn(move || for _ in 0..25 { assert!(Client::open(name).is_some()); }); });
        // Somebody else may ask at the same time, and nonsense does not stop anything.
        let mut b = Client::open(&name).unwrap();
        b.0.get_mut().write_all(b"nonsense\n").unwrap();
        let mut t = String::new();
        b.0.read_line(&mut t).unwrap();
        assert!(t.contains("Error"));
        b.1 = true; assert!(matches!(b.ask(&Request::Now).unwrap(), Reply::Now(s) if s.procs.len() > 10));
        assert!(matches!(a.ask(&Request::Apps { from: 0, to: crate::now() }).unwrap(), Reply::Apps(_)));
        e.stop();
        let _ = std::fs::remove_dir_all(dir);
    }
}
