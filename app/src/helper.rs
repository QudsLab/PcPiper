// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The same program without a window: measures with the rights Windows asks for, keeps the history, and answers
//! the window.
//!
//! `install` copies this program to Program Files first. A service that starts from a folder everybody can
//! write to would let any program on the computer take it over.
use std::{ffi::OsString, path::{Path, PathBuf}, sync::{mpsc, Arc}, time::{Duration, Instant}};
use whoisthere_core::{engine::Engine, ipc, win::wide, Res};
use windows_service::{define_windows_service, service::*, service_control_handler::{self, ServiceControlHandlerResult}, service_dispatcher, service_manager::{ServiceManager, ServiceManagerAccess}};
use windows_sys::Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*, System::Threading::*};

const NAME: &str = "WhoIsThere";
const EXE: &str = "whoisthere.exe";
const HELP: &str = "whoisthere                     open the window
whoisthere install             put the background service on this computer and start it
whoisthere uninstall           stop and remove it; add --history to delete the history too
whoisthere collect <folder> <process id>
                               measure without a window, keep the history in the folder, and end
                               together with that process";

/// Does what the first word asks for. None: no word, so the window is wanted.
pub fn run() -> Option<i32> {
    let arg = std::env::args().nth(1)?;
    unsafe { windows_sys::Win32::System::Console::AttachConsole(u32::MAX); } // says something when it was started from a terminal
    let r = match arg.as_str() {
        "install" => install(),
        "uninstall" => uninstall(std::env::args().any(|a| a == "--history")),
        "collect" => collect(),
        "run" => service_dispatcher::start(NAME, ffi_service_main).map_err(Into::into), // Windows starts it this way
        _ => { println!("{HELP}"); Ok(()) }
    };
    Some(match r { Ok(()) => 0, Err(e) => { whoisthere_core::note(&format!("{e}")); 1 } })
}

/// Program Files\WhoIsThere.
fn home() -> Res<PathBuf> { Ok(whoisthere_core::win::program_files().ok_or("Windows did not say where Program Files is")?.join(NAME)) }
fn data() -> Res<PathBuf> { Ok(home()?.join("data")) }

/// The history shows what everybody on this computer did, so its folder is only for Windows and administrators.
fn private_dir(dir: &Path) -> Res<()> {
    if dir.exists() { return Ok(()); }
    unsafe {
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(wide("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)").as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) == 0 { return Err(std::io::Error::last_os_error().into()); }
        let rights = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
        let made = CreateDirectoryW(wide(&dir.to_string_lossy()).as_ptr(), &rights) != 0;
        let why = std::io::Error::last_os_error();
        LocalFree(sd);
        if !made { return Err(why.into()); }
    }
    Ok(())
}

fn install() -> Res<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE).map_err(admin)?;
    let (home, me) = (home()?, std::env::current_exe()?);
    std::fs::create_dir_all(&home)?;
    let exe = home.join(EXE);
    let access = ServiceAccess::QUERY_STATUS | ServiceAccess::START | ServiceAccess::STOP | ServiceAccess::CHANGE_CONFIG;
    let old = manager.open_service(NAME, access).ok();
    if let Some(s) = &old { stop(s)?; }
    if me != exe {
        // A stopped service needs a moment before Windows lets go of its file.
        let mut left = 20;
        while let Err(e) = std::fs::copy(&me, &exe) { left -= 1; if left == 0 { return Err(e.into()); } std::thread::sleep(Duration::from_millis(250)); }
    }
    private_dir(&data()?)?;
    let info = ServiceInfo {
        name: NAME.into(), display_name: "PcPiper".into(), service_type: ServiceType::OWN_PROCESS, start_type: ServiceStartType::AutoStart, error_control: ServiceErrorControl::Normal,
        executable_path: exe, launch_arguments: vec!["run".into()], dependencies: vec![], account_name: None, account_password: None,
    };
    let s = match old { Some(s) => { s.change_config(&info)?; s } None => manager.create_service(&info, access)? };
    s.set_description("Measures what every app uses and how much it sends and receives. The numbers stay on this computer.")?;
    s.start::<OsString>(&[])?;
    println!("The background service is installed and running.");
    Ok(())
}

fn uninstall(history: bool) -> Res<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(admin)?;
    let s = manager.open_service(NAME, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE).map_err(admin)?;
    stop(&s)?;
    s.delete()?;
    if history { let d = data()?; if d.exists() { std::fs::remove_dir_all(d)?; } }
    let _ = std::fs::remove_file(home()?.join(EXE));
    let _ = std::fs::remove_dir(home()?); // stays when the history is still in it
    println!("The background service is removed.");
    Ok(())
}

fn stop(s: &Service) -> Res<()> {
    if s.query_status()?.current_state == ServiceState::Stopped { return Ok(()); }
    let _ = s.stop();
    let until = Instant::now() + Duration::from_secs(20);
    while s.query_status()?.current_state != ServiceState::Stopped {
        if Instant::now() > until { return Err("The service did not stop.".into()); }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}
fn admin(e: windows_service::Error) -> String {
    match &e {
        windows_service::Error::Winapi(w) if w.raw_os_error() == Some(5) => "This needs administrator rights.".into(),
        windows_service::Error::Winapi(w) if w.raw_os_error() == Some(1060) => "The background service is not installed.".into(),
        _ => e.to_string(),
    }
}

/// Windows starts this when the person signs in, or the window does. It counts on without the window when that is wanted.
/// `close` is the name of an event that ends it.
#[allow(dead_code)]
pub fn background(dir: &Path, close: &str, window: impl Fn() -> bool) -> Res<bool> {
    let mut alone = false; if !whoisthere_core::win::process::me().1 && !cfg!(debug_assertions) { return Ok(false); }
    let e = Arc::new(Engine::start(dir)?);
    let on = |k: &str| !matches!(e.answer(whoisthere_core::model::Request::Setting { key: k.into() }), whoisthere_core::model::Reply::Setting(Some(s)) if s == "false");
    let mut seen = window(); let mut gone = 0;
    if seen || on("background") && on("startup") {
        let s = e.clone(); std::thread::spawn(move || if let Err(e) = ipc::serve(ipc::PIPE, s) { whoisthere_core::note(&format!("{e}")); std::process::exit(1); });
        let end = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(close).as_ptr()) };
        while unsafe { WaitForSingleObject(end, 1000) } == WAIT_TIMEOUT {
            let now = window(); if seen && !now { e.alone(); } seen = now;
            gone = if now { 0 } else { gone + 1 }; if gone > 3 && !on("background") { alone = true; break; }
        }
    }
    e.stop(); Ok(alone)
}

/// Makes the task of the installer anew, for the person with this number.
pub static MEND: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();
/// Without the task of the installer: the window starts this with administrator rights, and it ends with the window.
fn collect() -> Res<()> {
    let a: Vec<String> = std::env::args().skip(2).collect();
    let (dir, pid) = match &a[..] { [d, p, ..] => (PathBuf::from(d), p.parse::<u32>()?), _ => return Err(HELP.into()) };
    if let (Some(who), Some(mend)) = (a.get(2), MEND.get()) { mend(who); }
    let window = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if window.is_null() { return Err("This process does not run.".into()); }
    let e = Arc::new(Engine::start(&dir)?);
    let s = e.clone();
    std::thread::spawn(move || if let Err(e) = ipc::serve(ipc::PIPE, s) { whoisthere_core::note(&format!("{e}")); std::process::exit(1); });
    unsafe { WaitForSingleObject(window, INFINITE); CloseHandle(window); }
    e.stop();
    Ok(())
}

define_windows_service!(ffi_service_main, service_main);
fn service_main(_: Vec<OsString>) {
    let (tell, told) = mpsc::channel();
    let end = tell.clone();
    let Ok(status) = service_control_handler::register(NAME, move |c| match c {
        ServiceControl::Stop | ServiceControl::Shutdown => { let _ = tell.send(Ok(())); ServiceControlHandlerResult::NoError }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    }) else { return };
    let say = |state, code| { let _ = status.set_service_status(ServiceStatus { service_type: ServiceType::OWN_PROCESS, current_state: state,
        controls_accepted: if state == ServiceState::Running { ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN } else { ServiceControlAccept::empty() },
        exit_code: ServiceExitCode::Win32(code), checkpoint: 0, wait_hint: Duration::from_secs(15), process_id: None }); };
    say(ServiceState::StartPending, 0);
    let work = || -> Res<()> {
        let e = Arc::new(Engine::start(&data()?)?);
        let s = e.clone();
        std::thread::spawn(move || { let r = ipc::serve(ipc::PIPE, s); let _ = end.send(r); });
        say(ServiceState::Running, 0);
        let r = told.recv()?;
        say(ServiceState::StopPending, 0);
        e.stop();
        r
    };
    let code = work().is_err() as u32;
    say(ServiceState::Stopped, code);
}
