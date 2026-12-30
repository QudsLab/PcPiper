// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Records the screen with what is there already: the recorder of the graphics card, or the one of Windows. PcPiper presses its keys
//! and then looks whether a film really grows, so it never says that it records when nothing does.
use crate::*;
use std::{path::PathBuf, time::Instant};

/// A recorder that is ready, the keys it listens to, and where its films grow and end up.
#[derive(Clone, Debug, PartialEq)]
pub struct Recorder { pub name: &'static str, pub keys: Vec<u16>, pub folder: PathBuf, pub grows: Vec<PathBuf> }
#[derive(Default)]
struct State { since: Option<Instant>, busy: bool, error: String }
static STATE: Mutex<State> = Mutex::new(State { since: None, busy: false, error: String::new() });
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T { f(&mut STATE.lock().unwrap_or_else(|e| e.into_inner())) }

/// For how many seconds it records.
pub fn secs() -> Option<f64> { state(|s| s.since.map(|t| t.elapsed().as_secs_f64())) }
pub fn answer(q: &Value) -> Result<Value, String> {
    if q == "go" { go(); } if q == "folder" { if let Some(r) = find() { let _ = std::fs::create_dir_all(&r.folder); return desk::browse(&r.folder.to_string_lossy()).map(|_| Value::Null); } }
    let r = find(); let (on, busy, error) = state(|s| (s.since.is_some(), s.busy, s.error.clone()));
    Ok(json!({ "name": r.as_ref().map(|r| r.name), "keys": r.as_ref().map(|r| r.keys.iter().map(|k| key_name(*k)).collect::<Vec<_>>().join(" + ")), "folder": r.as_ref().map(|r| r.folder.to_string_lossy()), "on": on, "busy": busy, "error": error, "front": desk::front() }))
}
/// Starts, or stops.
pub fn go() {
    if state(|s| std::mem::replace(&mut s.busy, true)) { return; }
    std::thread::spawn(|| {
        let on = secs().is_some(); let say = |e: String| state(|s| { s.error = e; s.busy = false; });
        let Some(r) = find() else { return say(none().into()) }; let began = std::time::SystemTime::now(); press(&r.keys);
        if on { state(|s| s.since = None); return say(String::new()); }
        for _ in 0..16 { std::thread::sleep(Duration::from_millis(500)); if grows(&r, began) { state(|s| s.since = Some(Instant::now() - began.elapsed().unwrap_or_default())); return say(String::new()); } }
        say(format!("{} did not start. Look whether recording is on there; it listens to {}.", r.name, r.keys.iter().map(|k| key_name(*k)).collect::<Vec<_>>().join(" + ")));
    });
}
/// A film that was begun after this moment.
fn grows(r: &Recorder, since: std::time::SystemTime) -> bool {
    let film = |p: &std::path::Path| p.extension().is_some_and(|e| ["mp4", "mkv", "tmp"].iter().any(|x| e.eq_ignore_ascii_case(x))); let since = since - Duration::from_secs(1);
    let new = |f: &std::fs::DirEntry| film(&f.path()) && f.metadata().is_ok_and(|m| m.is_file() && m.created().is_ok_and(|c| c >= since));
    r.grows.iter().chain([&r.folder]).any(|d| std::fs::read_dir(d).into_iter().flatten().flatten().any(|f| new(&f) || f.file_type().is_ok_and(|t| t.is_dir()) && std::fs::read_dir(f.path()).into_iter().flatten().flatten().any(|f| new(&f))))
}
fn key_name(k: u16) -> String { match k { 16 => "Shift".into(), 17 => "Ctrl".into(), 18 => "Alt".into(), 91 => "Win".into(), 112..=135 => format!("F{}", k - 111), 48..=57 | 65..=90 => (k as u8 as char).to_string(), _ => format!("key {k}") } }

#[cfg(unix)]
fn none() -> &'static str { "Recording is only possible on Windows so far." }
#[cfg(unix)]
fn find() -> Option<Recorder> { None }
#[cfg(unix)]
fn press(_: &[u16]) {}

#[cfg(windows)]
fn none() -> &'static str { "No recorder is ready. Turn on the overlay in the NVIDIA App or AMD Software, or captures in the settings of Windows under Gaming." }
#[cfg(windows)]
fn find() -> Option<Recorder> {
    if example() { return Some(Recorder { name: "NVIDIA App", keys: vec![18, 120], folder: r"D:\Videos".into(), grows: vec![] }); }
    let runs: std::collections::HashSet<String> = whoisthere_core::win::process::names(); let has = |n: &str| runs.contains(n); let videos = || PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Videos");
    if has("nvidia overlay.exe") || has("nvidia share.exe") {
        const AT: &str = r"Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS"; let n = |k: &str| value(AT, k).and_then(|b| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?))); let path = |k: &str| value(AT, k).map(|b| whoisthere_core::win::text(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())).filter(|p| !p.is_empty()).map(PathBuf::from);
        let keys: Vec<u16> = (0..n("ManualHKeyCount").unwrap_or(0).min(4)).filter_map(|i| n(&format!("ManualHKey{i}"))).map(|k| k as u16).filter(|k| *k > 0).collect();
        return Some(Recorder { name: "NVIDIA App", keys: if keys.is_empty() { vec![18, 120] } else { keys }, folder: path("DefaultPathW").unwrap_or_else(videos), grows: path("TempFilePath").into_iter().collect() });
    }
    if has("radeonsoftware.exe") { return Some(Recorder { name: "AMD Software", keys: vec![17, 16, 69], folder: videos().join("Radeon ReLive"), grows: vec![] }); }
    let off = value(r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled").is_some_and(|b| b.first() == Some(&0)); let there = has_key(r"Software\Classes\ms-gamebar"); (there && !off).then(|| Recorder { name: "Xbox Game Bar", keys: vec![91, 18, 82], folder: videos().join("Captures"), grows: vec![] })
}
#[cfg(windows)]
fn has_key(at: &str) -> bool { use windows_sys::Win32::System::Registry::*; unsafe { let mut k = std::ptr::null_mut(); let r = RegOpenKeyExW(HKEY_CURRENT_USER, whoisthere_core::win::wide(at).as_ptr(), 0, KEY_READ, &mut k); if r == 0 { RegCloseKey(k); } r == 0 } }
#[cfg(windows)]
fn value(at: &str, name: &str) -> Option<Vec<u8>> {
    use windows_sys::Win32::System::Registry::*; use whoisthere_core::win::wide; let mut b = vec![0u8; 2048]; let mut n = b.len() as u32;
    (unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(at).as_ptr(), wide(name).as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) } == 0).then(|| { b.truncate(n as usize); b })
}
/// Down in this order, up in the other one. What was used before the overlay comes back to the front first: some record only that.
#[cfg(windows)]
fn press(keys: &[u16]) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*; desk::back_to_front(); std::thread::sleep(Duration::from_millis(200));
    let one = |k: u16, up: bool| unsafe { let mut i: INPUT = std::mem::zeroed(); i.r#type = INPUT_KEYBOARD; i.Anonymous.ki = KEYBDINPUT { wVk: k, wScan: MapVirtualKeyW(k as u32, MAPVK_VK_TO_VSC) as u16, dwFlags: (if up { KEYEVENTF_KEYUP } else { 0 }) | if k == 91 { KEYEVENTF_EXTENDEDKEY } else { 0 }, time: 0, dwExtraInfo: 0 }; SendInput(1, &i, size_of::<INPUT>() as i32); std::thread::sleep(Duration::from_millis(35)); };
    for k in keys { one(*k, false); } for k in keys.iter().rev() { one(*k, true); }
}

#[test]
fn sees_only_a_film_that_began_now() {
    let d = std::env::temp_dir().join(format!("pcpiper-film-{}", std::process::id())); std::fs::create_dir_all(d.join("Game")).unwrap(); let r = Recorder { name: "x", keys: vec![18, 120], folder: d.clone(), grows: vec![] }; let now = std::time::SystemTime::now();
    std::fs::write(d.join("a.txt"), "x").unwrap(); assert!(!grows(&r, now)); std::fs::write(d.join("Game").join("a.mp4"), "x").unwrap(); assert!(grows(&r, now)); assert!(!grows(&r, now + Duration::from_secs(60)));
    assert_eq!(r.keys.iter().map(|k| key_name(*k)).collect::<Vec<_>>(), ["Alt", "F9"]); std::fs::remove_dir_all(d).unwrap();
}
