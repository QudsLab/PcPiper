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

/// Answers until the process ends.
pub fn serve(pipe: &str, engine: Arc<Engine>) -> Res<()> {
    let busy = Arc::new(AtomicUsize::new(0));
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(WHO).as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) } == 0 { return Err(std::io::Error::last_os_error().into()); }
    let rights = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
    let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE; // fails when another program already took the name
    loop {
        while busy.load(SeqCst) >= AT_ONCE { std::thread::sleep(Duration::from_millis(50)); }
        let h = unsafe { CreateNamedPipeW(wide(pipe).as_ptr(), PIPE_ACCESS_DUPLEX | first, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 256 * 1024, 16 * 1024, 0, &rights) };
        if h == INVALID_HANDLE_VALUE { return Err(std::io::Error::last_os_error().into()); }
        first = 0;
        let ready = unsafe { ConnectNamedPipe(h, null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED };
        let f = unsafe { File::from_raw_handle(h) };
        if !ready { continue; }
        let (engine, n) = (engine.clone(), busy.clone());
        n.fetch_add(1, SeqCst);
        std::thread::spawn(move || { let _ = talk(f, &engine); n.fetch_sub(1, SeqCst); });
    }
}

fn talk(f: File, engine: &Engine) -> Res<()> {
    let (mut from, mut to) = (BufReader::new(f.try_clone()?), f);
    loop {
        let mut line = String::new();
        if from.by_ref().take(LONGEST).read_line(&mut line)? == 0 { return Ok(()); }
        let answer = match serde_json::from_str(&line) { Ok(q) => engine.answer(q), Err(e) => Reply::Error(format!("not a question I know: {e}")) };
        let mut out = serde_json::to_vec(&answer)?;
        out.push(b'\n');
        to.write_all(&out)?;
        if !line.ends_with('\n') { return Ok(()); }
    }
}

/// The window's end.
pub struct Client(BufReader<File>);
impl Client {
    /// None: the service does not run.
    pub fn open(pipe: &str) -> Option<Client> {
        // The other end may learn who we are, but not act for us.
        std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(pipe).ok().map(|f| Client(BufReader::new(f)))
    }
    pub fn ask(&mut self, q: &Request) -> Res<Reply> {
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
        // Somebody else may ask at the same time, and nonsense does not stop anything.
        let mut b = Client::open(&name).unwrap();
        b.0.get_mut().write_all(b"nonsense\n").unwrap();
        let mut t = String::new();
        b.0.read_line(&mut t).unwrap();
        assert!(t.contains("Error"));
        assert!(matches!(a.ask(&Request::Apps { from: 0, to: crate::now() }).unwrap(), Reply::Apps(_)));
        e.stop();
        let _ = std::fs::remove_dir_all(dir);
    }
}
