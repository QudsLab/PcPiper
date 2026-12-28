// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Brightness, contrast and colours of each screen. The first way asks the screen itself (DDC/CI) or the panel of a laptop.
//! Warmth and extra dimming are done by Windows, so they work on every screen.
use super::told;
use crate::*;
use std::collections::HashMap;
use windows_sys::Win32::{Devices::Display::*, Foundation::*, Graphics::Gdi::*, Storage::FileSystem::*, System::IO::DeviceIoControl, UI::ColorSystem::*};
use whoisthere_core::win::{text, wide};

type Ramp = [[u16; 256]; 3];
/// The numbers of what a screen can be asked for.
const CODES: [(&str, u8); 8] = [("brightness", 0x10), ("contrast", 0x12), ("sharp", 0x87), ("colour", 0x8a), ("volume", 0x62), ("red", 0x16), ("green", 0x18), ("blue", 0x1a)];
const CHOICES: [(&str, u8); 3] = [("preset", 0x14), ("mode", 0xdc), ("input", 0x60)];
/// What a screen says it can do: each number, and for some the values it takes. It takes a second to ask, so once is enough.
type Able = Vec<(u8, Vec<u8>)>;
static ABLE: Mutex<Option<HashMap<String, Able>>> = Mutex::new(None);
fn able(id: &str, h: HANDLE) -> Able {
    if let Some(a) = ABLE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().get(id) { return a.clone(); }
    // What a screen can do does not change, but it takes seconds to tell. So it is written down.
    let mut a: Able = serde_json::from_value(setting("screensAble")[id].clone()).unwrap_or_default(); let known = !a.is_empty();
    for _ in 0..if known { 0 } else { 2 } { let mut n = 0; unsafe { if GetCapabilitiesStringLength(h, &mut n) != 0 && n > 0 && n < 65536 { let mut b = vec![0u8; n as usize]; if CapabilitiesRequestAndCapabilitiesReply(h, b.as_mut_ptr(), n) != 0 { a = parse(&String::from_utf8_lossy(&b)); break; } } } }
    if !a.is_empty() { ABLE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(id.into(), a.clone()); if !known { let mut v = setting("screensAble"); if !v.is_object() { v = json!({}); } v[id] = json!(a); keep("screensAble", &v); } } a
}
/// `…vcp(02 10 14(05 08 0B) 60(11 12))…`
fn parse(s: &str) -> Able {
    let low = s.to_lowercase(); let Some(at) = low.find("vcp(") else { return vec![] }; let (mut out, mut deep, mut word): (Able, _, _) = (vec![], 0, String::new());
    for c in low[at + 4..].chars() {
        if c.is_ascii_hexdigit() { word.push(c); if word.len() < 2 { continue; } }
        if let Ok(v) = u8::from_str_radix(&word, 16) { if deep == 0 { out.push((v, vec![])); } else if let Some(l) = out.last_mut() { l.1.push(v); } } word.clear();
        match c { '(' => deep += 1, ')' if deep == 0 => break, ')' => deep -= 1, _ => {} }
    } out
}
fn word(key: &str, v: u8) -> Option<&'static str> {
    Some(match (key, v) {
        ("preset", 1) => "sRGB", ("preset", 2) => "As the panel is", ("preset", 3) => "4000 K, very warm", ("preset", 4) => "5000 K, warm", ("preset", 5) => "6500 K, normal", ("preset", 6) => "7500 K, cool", ("preset", 7) => "8200 K, cool", ("preset", 8) => "9300 K, cold", ("preset", 9) => "10000 K, cold", ("preset", 10) => "11500 K, cold", ("preset", 11) => "Own colours 1", ("preset", 12) => "Own colours 2", ("preset", 13) => "Own colours 3",
        ("mode", 0) => "Standard", ("mode", 1) => "Work", ("mode", 2) => "Mixed", ("mode", 3) => "Film", ("mode", 4) => "Own", ("mode", 5) => "Games", ("mode", 6) => "Sport", ("mode", 7) => "Professional",
        ("input", 1) => "VGA 1", ("input", 2) => "VGA 2", ("input", 3) => "DVI 1", ("input", 4) => "DVI 2", ("input", 0x0f) => "DisplayPort 1", ("input", 0x10) => "DisplayPort 2", ("input", 0x11) => "HDMI 1", ("input", 0x12) => "HDMI 2", ("input", 0x1b) => "USB-C", _ => return None,
    })
}
struct Screen { id: String, name: String, device: String, at: RECT, hz: u32, main: bool, inside: bool, handle: HMONITOR }
/// Of each screen: warmth and dimming in parts of one, and how it was before us.
static SET: Mutex<Option<HashMap<String, ([f64; 2], Box<Ramp>)>>> = Mutex::new(None);
/// How warm the evening makes every screen now, in thousandths. What the person set for one screen counts when that is more.
static EVENING: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn evening_now() -> f64 { EVENING.load(Relaxed) as f64 / 1000.0 }
/// A screen takes one word at a time, but several screens can be asked together.
static TALK: [Mutex<()>; 8] = [const { Mutex::new(()) }; 8];
/// What each screen said the last time.
static SAID: Mutex<Option<HashMap<String, Value>>> = Mutex::new(None);

unsafe extern "system" fn found(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> i32 {
    let mut i: MONITORINFOEXW = std::mem::zeroed(); i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(h, (&mut i as *mut MONITORINFOEXW).cast()) != 0 {
        let device = text(&i.szDevice); let mut m: DEVMODEW = std::mem::zeroed(); m.dmSize = size_of::<DEVMODEW>() as u16;
        EnumDisplaySettingsW(i.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut m);
        (*(l as *mut Vec<Screen>)).push(Screen { id: device.clone(), name: String::new(), device, at: i.monitorInfo.rcMonitor, hz: m.dmDisplayFrequency, main: i.monitorInfo.dwFlags & 1 != 0, inside: false, handle: h });
    }
    1
}
fn all() -> Vec<Screen> {
    let mut l: Vec<Screen> = vec![];
    unsafe {
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(found), &mut l as *mut Vec<Screen> as LPARAM);
        // Their names, and which of them is built in.
        let (mut a, mut b) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut a, &mut b) != 0 { return l; }
        let (mut paths, mut modes) = (vec![std::mem::zeroed::<DISPLAYCONFIG_PATH_INFO>(); a as usize], vec![std::mem::zeroed::<DISPLAYCONFIG_MODE_INFO>(); b as usize]);
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut a, paths.as_mut_ptr(), &mut b, modes.as_mut_ptr(), std::ptr::null_mut()) != 0 { return l; }
        for p in &paths[..a as usize] {
            let mut from = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default(); from.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME; from.header.size = size_of_val(&from) as u32; (from.header.adapterId, from.header.id) = (p.sourceInfo.adapterId, p.sourceInfo.id);
            let mut to = DISPLAYCONFIG_TARGET_DEVICE_NAME::default(); to.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME; to.header.size = size_of_val(&to) as u32; (to.header.adapterId, to.header.id) = (p.targetInfo.adapterId, p.targetInfo.id);
            if DisplayConfigGetDeviceInfo(&mut from.header) != 0 || DisplayConfigGetDeviceInfo(&mut to.header) != 0 { continue; }
            let device = text(&from.viewGdiDeviceName);
            if let Some(s) = l.iter_mut().find(|s| s.device == device && s.name.is_empty()) {
                s.inside = matches!(to.outputTechnology, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS);
                s.name = text(&to.monitorFriendlyDeviceName); if s.name.is_empty() { s.name = if s.inside { "Built-in screen" } else { "Screen" }.into(); }
                let path = text(&to.monitorDevicePath); if !path.is_empty() { s.id = path; }
            }
        }
    }
    l.sort_by_key(|s| (s.at.left, s.at.top)); l
}

/// Talks to the screen behind the cable.
fn wire<T>(h: HMONITOR, f: impl FnOnce(HANDLE) -> T) -> Option<T> {
    let mut n = 0; let _one = TALK[(h as usize >> 1) % TALK.len()].lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        if GetNumberOfPhysicalMonitorsFromHMONITOR(h, &mut n) == 0 || n == 0 { return None; }
        let mut l = vec![PHYSICAL_MONITOR::default(); n as usize]; if GetPhysicalMonitorsFromHMONITOR(h, n, l.as_mut_ptr()) == 0 { return None; }
        let first = l[0].hPhysicalMonitor; let out = f(first); DestroyPhysicalMonitors(n, l.as_ptr()); Some(out)
    }
}
/// Now and at most. Screens now and then miss a question.
fn read(h: HANDLE, code: u8) -> Option<[u32; 2]> { for _ in 0..3 { let (mut v, mut most) = (0, 0); if unsafe { GetVCPFeatureAndVCPFeatureReply(h, code, std::ptr::null_mut(), &mut v, &mut most) } != 0 { return (most > 0).then_some([v.min(most), most]); } std::thread::sleep(Duration::from_millis(40)); } None }
struct Panel(HANDLE);
impl Panel {
    fn open() -> Option<Panel> { let h = unsafe { CreateFileW(wide("\\\\.\\LCD").as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()) }; (h != INVALID_HANDLE_VALUE).then(|| Panel(h)) }
    fn ask(&self, code: u32, give: &[u8], take: &mut [u8]) -> Option<usize> { let mut n = 0; (unsafe { DeviceIoControl(self.0, code, give.as_ptr().cast(), give.len() as u32, take.as_mut_ptr().cast(), take.len() as u32, &mut n, std::ptr::null_mut()) } != 0).then_some(n as usize) }
    fn read(&self) -> Option<[u32; 2]> { let mut b = [0u8; 3]; self.ask(IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS, &[], &mut b)?; Some([b[if b[0] == 1 { 1 } else { 2 }] as u32, 100]) }
    fn set(&self, v: u8) -> bool {
        // It knows only some steps.
        let mut b = [0u8; 256]; let n = self.ask(IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS, &[], &mut b).unwrap_or(0); let v = b[..n].iter().copied().min_by_key(|x| x.abs_diff(v)).unwrap_or(v);
        self.ask(IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS, &[3, v, v], &mut []).is_some()
    }
}
impl Drop for Panel { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }

fn with_dc<T>(device: &str, f: impl FnOnce(HDC) -> T) -> Option<T> { unsafe { let n = wide(device); let dc = CreateDCW(n.as_ptr(), n.as_ptr(), std::ptr::null(), std::ptr::null()); if dc.is_null() { return None; } let out = f(dc); DeleteDC(dc); Some(out) } }
fn straight() -> Box<Ramp> { Box::new([std::array::from_fn(|i| (i * 257) as u16); 3]) }
/// Windows refuses what is more than half away from the plain one.
fn tint(base: &Ramp, [warm, dim]: [f64; 2]) -> Ramp {
    let k = [1.0, 1.0 - 0.22 * warm, 1.0 - 0.5 * warm]; std::array::from_fn(|c| { let part = (k[c] * (1.0 - 0.5 * dim)).max(0.505); std::array::from_fn(|i| (base[c][i] as f64 * part) as u16) })
}
fn paint(s: &Screen, to: [f64; 2]) -> Result<(), String> {
    let mut g = SET.lock().unwrap_or_else(|e| e.into_inner()); let m = g.get_or_insert_default(); let all = [to[0].max(evening_now()), to[1]];
    if !m.contains_key(&s.id) { if all == [0.0; 2] { return Ok(()); } let mut base = straight(); let mut was = straight(); if setting("screensOn") != true && with_dc(&s.device, |dc| unsafe { GetDeviceGammaRamp(dc, was.as_mut_ptr().cast()) } != 0) == Some(true) { base = was; } m.insert(s.id.clone(), ([0.0; 2], base)); }
    let e = m.get_mut(&s.id).unwrap(); let ramp = if all == [0.0; 2] { *e.1 } else { tint(&e.1, all) };
    if with_dc(&s.device, |dc| unsafe { SetDeviceGammaRamp(dc, ramp.as_ptr().cast()) } != 0) != Some(true) { return Err("Windows does not let the colours of this screen be changed. HDR may be on.".into()); }
    e.0 = to; Ok(())
}
fn soft(id: &str) -> [f64; 2] { SET.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(id)).map_or([0.0; 2], |e| e.0) }
fn save() { let l: serde_json::Map<String, Value> = SET.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().filter(|(_, v)| v.0 != [0.0; 2]).map(|(k, v)| (k.clone(), json!(v.0))).collect(); keep("screensOn", &json!(!l.is_empty() || evening_now() > 0.0)); keep("screens", &Value::Object(l)); }

pub fn answer(q: &Value) -> Result<Value, String> {
    let l = all();
    if let Some(id) = q["id"].as_str() {
        let s = l.iter().find(|s| s.id == id).ok_or("This screen is not connected any more.")?;
        if q["normal"] == true { paint(s, [0.0; 2])?; save(); }
        for (i, k) in ["warm", "dim"].into_iter().enumerate() { if let Some(v) = q[k].as_f64() { let mut to = soft(id); to[i] = v.clamp(0.0, 1.0); paint(s, to)?; save(); } }
        if let (Some(k), Some(v)) = (q["choose"].as_str(), q["value"].as_u64()) {
            let code = CHOICES.iter().find(|c| c.0 == k).ok_or("There is no such setting.")?.1;
            // Only what the screen named itself.
            let ok = wire(s.handle, |h| able(id, h).iter().any(|a| a.0 == code && a.1.contains(&(v as u8))) && unsafe { SetVCPFeature(h, code, v as u32) } != 0); if ok != Some(true) { return Err("The screen did not take it.".into()); }
        }
        for (k, code) in CODES { if let Some(v) = q[k].as_f64() {
            let v = v.clamp(0.0, 1.0);
            if code == 0x10 && s.inside { if let Some(p) = Panel::open() { if p.set((v * 100.0) as u8) { continue; } return Err(told()); } }
            let ok = wire(s.handle, |h| read(h, code).is_some_and(|[_, most]| unsafe { SetVCPFeature(h, code, (v * most as f64).round() as u32) } != 0));
            if ok != Some(true) { return Err("The screen did not take it. Its own menu may have DDC/CI switched off.".into()); }
        } }
        return Ok(Value::Null);
    }
    // They answer slowly. Those that never did are shown at once by their name, and asked meanwhile.
    let said = |id: &str| SAID.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().get(id).cloned();
    if l.iter().all(|s| said(&s.id).is_some()) { return Ok(Value::Array(look(&l))); }
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !BUSY.swap(true, Relaxed) { std::thread::spawn(|| { look(&all()); BUSY.store(false, Relaxed); }); }
    Ok(Value::Array(l.iter().map(|s| said(&s.id).unwrap_or_else(|| { let mut v = plain(s); v["asked"] = json!(true); v })).collect()))
}
/// What is known without asking the screen.
fn plain(s: &Screen) -> Value {
    let [warm, dim] = soft(&s.id); json!({ "id": s.id, "name": s.name, "x": s.at.left, "y": s.at.top, "w": s.at.right - s.at.left, "h": s.at.bottom - s.at.top, "hz": s.hz, "main": s.main, "inside": s.inside, "warm": warm, "dim": dim })
}
/// Asks all of them, together.
fn look(l: &[Screen]) -> Vec<Value> {
    let one = |s: &Screen| { let v = ask_one(s); SAID.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(s.id.clone(), v.clone()); v };
    std::thread::scope(|t| { let all: Vec<_> = l.iter().map(|s| { let s = Sent(s); t.spawn(move || { let s = s; one(s.0) }) }).collect(); all.into_iter().filter_map(|t| t.join().ok()).collect() })
}
/// The handle of a screen is only a number, which any thread may use.
struct Sent<'a>(&'a Screen);
unsafe impl Send for Sent<'_> {}
fn ask_one(s: &Screen) -> Value {
        let mut v = plain(s);
        let share = |k: &str, a: [u32; 2]| json!([k, a[0] as f64 / a[1] as f64]); let (mut set, mut choose) = (vec![], vec![]);
        if s.inside { if let Some(b) = Panel::open().and_then(|p| p.read()) { v["set"] = json!([share("brightness", b)]); return v; } }
        wire(s.handle, |h| {
            let can = able(&s.id, h); let has = |c: u8| can.iter().find(|a| a.0 == c);
            // Some leave out what they take. A list without brightness is not believed, and each is asked for.
            let whole = has(0x10).is_some();
            for (k, code) in CODES { if whole && has(code).is_none() { continue; } match read(h, code) { Some(b) => set.push(share(k, b)), None if code == 0x10 && !whole => break, None => {} } }
            for (k, code) in CHOICES { let Some((_, l)) = has(code).filter(|a| a.1.len() > 1) else { continue }; let l: Vec<Value> = l.iter().filter_map(|v| word(k, *v).map(|n| json!([v, n]))).collect(); if l.len() < 2 { continue; } if let Some([now, _]) = read(h, code) { choose.push(json!({ "key": k, "value": now & 255, "options": l })); } }
        }); (v["set"], v["choose"]) = (json!(set), json!(choose)); v
}
/// The evening came nearer or went. `anew`: also when nothing changed, because Windows forgets the colours when a screen comes back.
pub fn evening(warm: f64, anew: bool) {
    let to = (warm.clamp(0.0, 1.0) * 1000.0) as u32; let was = EVENING.load(Relaxed); if to == was && !(anew && to > 0) { return; }
    // The colours that were there before us are read first; then it is written down that they are ours now.
    let l = all(); EVENING.store(to, Relaxed); for s in &l { let _ = paint(s, soft(&s.id)); } if (was > 0) != (to > 0) { save(); }
}
pub fn resume() { let v = setting("screens"); let Some(m) = v.as_object().filter(|m| !m.is_empty()) else { return }; for s in all() { if let Some(to) = m.get(&s.id).and_then(|v| Some([v[0].as_f64()?, v[1].as_f64()?])) { let _ = paint(&s, to); } } keep("screensOn", &json!(true)); }
pub fn close() {
    let shown = |v: &[f64; 2]| *v != [0.0; 2]; let warm = EVENING.swap(0, Relaxed) > 0;
    let on: Vec<String> = SET.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().filter(|(_, v)| warm || shown(&v.0)).map(|(k, _)| k.clone()).collect(); if on.is_empty() { return; }
    for s in all().iter().filter(|s| on.contains(&s.id)) { let _ = paint(s, [0.0; 2]); } keep("screensOn", &json!(false));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours_stay_within_what_windows_takes() {
        let b = straight();
        for w in [0.0, 0.5, 1.0] { for d in [0.0, 0.5, 1.0] { let t = tint(&b, [w, d]); for c in 0..3 { for i in 0..256 { assert!(b[c][i] - t[c][i] < 32768); if i > 0 { assert!(t[c][i] >= t[c][i - 1]); } } } assert!(t[2][255] <= t[0][255]); } }
    }
    /// Only looks: nothing on the screen changes.
    #[test]
    #[ignore]
    fn finds_the_screens() { for s in answer(&Value::Null).unwrap().as_array().unwrap() { println!("{} {}x{} {} Hz, {}, {}", s["name"], s["w"], s["h"], s["hz"], s["set"], s["choose"]); } }
    #[test]
    #[ignore = "asks the real screens"]
    fn tells_what_the_screens_say() {
        for s in all() { let r = wire(s.handle, |h| { let mut n = 0; let t = std::time::Instant::now(); let a = unsafe { GetCapabilitiesStringLength(h, &mut n) }; let mut b = vec![0u8; n as usize + 1]; let c = unsafe { CapabilitiesRequestAndCapabilitiesReply(h, b.as_mut_ptr(), n) }; let e = std::io::Error::last_os_error(); let text = String::from_utf8_lossy(&b).into_owned(); let first = read(h, 0x10); std::thread::sleep(Duration::from_millis(300)); format!("{a} {n} {c} {e} {:?} {text} then {first:?} {:?}", t.elapsed(), read(h, 0x10)) }); println!("{} {} {r:?}", s.name, s.id); }
    }
    #[test]
    fn reads_what_a_screen_can_do() {
        let a = parse("(prot(monitor)type(LCD)model(X)cmds(01 02 03)vcp(02 04 10 12 14(05 08 0B) 16 60(11 12 0F)DC(00 03) DF)mccs_ver(2.1))"); assert_eq!(a.iter().map(|x| x.0).collect::<Vec<_>>(), [2, 4, 0x10, 0x12, 0x14, 0x16, 0x60, 0xdc, 0xdf]); assert_eq!((a[4].1.clone(), a[6].1.clone(), a[7].1.clone()), (vec![5, 8, 11], vec![0x11, 0x12, 0x0f], vec![0, 3])); assert!(parse("").is_empty() && parse("vcp(").is_empty());
    }
    /// Sets what is there already, so nobody sees it.
    #[test]
    #[ignore]
    fn sets_the_same_again() {
        for s in all() {
            println!("{}: {:?}", s.name, wire(s.handle, |h| CODES.map(|(k, c)| (k, read(h, c), read(h, c).map(|[v, _]| unsafe { SetVCPFeature(h, c, v) } != 0)))));
            println!("ramp: {:?}", with_dc(&s.device, |dc| unsafe { let mut b = straight(); (GetDeviceGammaRamp(dc, b.as_mut_ptr().cast()), SetDeviceGammaRamp(dc, b.as_ptr().cast())) }));
        }
    }
}
