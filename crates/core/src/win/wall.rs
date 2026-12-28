// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Keeps apps off the network with the Windows Filtering Platform. No driver is needed for that.
//!
//! Every filter lives in a dynamic session: when this process ends, also by a crash, Windows takes the
//! filters away. So nobody is left without network because of this program. Only when the person wants it,
//! single blocked apps get a second filter that stays; those carry our mark, so all of them can be found again.
use super::wide;
use std::{collections::HashMap, ffi::c_void, net::{IpAddr, Ipv4Addr, Ipv6Addr}, ptr::{null, null_mut}, sync::Mutex};
use windows_sys::{core::GUID, Win32::{Foundation::*, NetworkManagement::WindowsFilteringPlatform::*}};

const OURS: GUID = GUID::from_u128(0x6f0c1d52_7a3e_4b0e_9d36_51c2a0b7e4d1);
/// The mark of the filters that stay, and the layer they stand in.
const MARK: GUID = GUID::from_u128(0x2b1f7c36_90d4_4a57_8a0e_3f4d6c15e8b2);
const STAYS: GUID = GUID::from_u128(0xc4e0a9f1_5d28_4c3b_b6f7_18a2d95b704e);
const LAYERS: [GUID; 4] = [FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6];
const BLOCK: u8 = 8;
const LET_THROUGH: u8 = 12;
/// Weaker than what the person blocked: an app that may not go around its tunnel still reaches the own network.
const GUARD: u8 = 4;
const GUARD_NEAR: u8 = 6;

/// Something Windows stopped. `path` is without the drive, as in `\windows\explorer.exe`.
#[derive(Clone, Debug, PartialEq)]
pub struct Stopped { pub filter: u64, pub path: String, pub ip: IpAddr, pub port: u16, pub udp: bool }
static STOPPED: Mutex<Vec<Stopped>> = Mutex::new(vec![]);

#[derive(Debug, PartialEq)]
pub enum Refused { NeedsAdmin, Other(String) }
fn check(code: u32) -> Result<(), Refused> {
    match code {
        0 => Ok(()),
        ERROR_ACCESS_DENIED => Err(Refused::NeedsAdmin),
        e => Err(Refused::Other(std::io::Error::from_raw_os_error(e as i32).to_string())),
    }
}

pub struct Wall { engine: isize, apps: HashMap<String, Vec<u64>>, all: Vec<u64>, guarded: HashMap<String, Vec<u64>>, /** Those that stay without us. */ stays: Vec<u64> }
impl Wall {
    pub fn open() -> Result<Wall, Refused> {
        unsafe {
            let (mut name, mut h) = (wide("WhoIsThere"), null_mut());
            let session = FWPM_SESSION0 { flags: FWPM_SESSION_FLAG_DYNAMIC, displayData: FWPM_DISPLAY_DATA0 { name: name.as_mut_ptr(), description: null_mut() }, ..std::mem::zeroed() };
            check(FwpmEngineOpen0(null(), 10, null(), &session, &mut h))?;
            let w = Wall { engine: h as isize, apps: HashMap::new(), all: vec![], guarded: HashMap::new(), stays: vec![] };
            let layer = FWPM_SUBLAYER0 { subLayerKey: OURS, displayData: session.displayData, weight: u16::MAX, ..std::mem::zeroed() };
            check(FwpmSubLayerAdd0(h, &layer, null_mut()))?;
            // Only for showing what was stopped: blocking works without it.
            let mut sub = null_mut();
            FwpmNetEventSubscribe0(h, &std::mem::zeroed(), Some(told), null(), &mut sub);
            Ok(w)
        }
    }

    pub fn block(&mut self, app: &str, path: &str) -> Result<(), Refused> {
        if self.apps.contains_key(app) { return Ok(()); }
        unsafe {
            let mut id: *mut FWP_BYTE_BLOB = null_mut();
            check(FwpmGetAppIdFromFileName0(wide(path).as_ptr(), &mut id))?;
            let it = FWPM_FILTER_CONDITION0 { fieldKey: FWPM_CONDITION_ALE_APP_ID, matchType: FWP_MATCH_EQUAL, conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_BYTE_BLOB_TYPE, Anonymous: FWP_CONDITION_VALUE0_0 { byteBlob: id } } };
            let r = self.add(&mut [it, not_loopback()], FWP_ACTION_BLOCK, BLOCK);
            FwpmFreeMemory0((&mut id as *mut *mut FWP_BYTE_BLOB).cast());
            self.apps.insert(app.into(), r?);
        }
        Ok(())
    }
    /// Only these programs may not get out by themselves. Inside this computer, where the relay is, and in the own network they may.
    pub fn guard(&mut self, paths: &std::collections::HashSet<String>) -> Result<(), Refused> {
        let gone: Vec<String> = self.guarded.keys().filter(|k| !paths.contains(*k)).cloned().collect();
        for k in gone { for id in self.guarded.remove(&k).unwrap_or_default() { self.remove(id); } }
        for p in paths {
            if self.guarded.contains_key(p) { continue; }
            unsafe {
                let mut id: *mut FWP_BYTE_BLOB = null_mut();
                if FwpmGetAppIdFromFileName0(wide(p).as_ptr(), &mut id) != 0 { continue; }
                let it = || FWPM_FILTER_CONDITION0 { fieldKey: FWPM_CONDITION_ALE_APP_ID, matchType: FWP_MATCH_EQUAL, conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_BYTE_BLOB_TYPE, Anonymous: FWP_CONDITION_VALUE0_0 { byteBlob: id } } };
                let mut four = NEAR4.map(|(a, m)| FWP_V4_ADDR_AND_MASK { addr: u32::from_be_bytes(a), mask: u32::MAX << (32 - m) });
                let mut six = NEAR6.map(|(a, n)| { let mut b = [0u8; 16]; b[..2].copy_from_slice(&a); FWP_V6_ADDR_AND_MASK { addr: b, prefixLength: n } });
                let near = |r#type, v| FWPM_FILTER_CONDITION0 { fieldKey: FWPM_CONDITION_IP_REMOTE_ADDRESS, matchType: FWP_MATCH_EQUAL, conditionValue: FWP_CONDITION_VALUE0 { r#type, Anonymous: v } };
                let mut a: Vec<_> = four.iter_mut().map(|m| near(FWP_V4_ADDR_MASK, FWP_CONDITION_VALUE0_0 { v4AddrMask: m })).chain([it()]).collect();
                let mut b: Vec<_> = six.iter_mut().map(|m| near(FWP_V6_ADDR_MASK, FWP_CONDITION_VALUE0_0 { v6AddrMask: m })).chain([it()]).collect();
                let r = (|| {
                    let mut ids = self.add_to(&[LAYERS[0], LAYERS[2]], &mut a, FWP_ACTION_PERMIT, GUARD_NEAR)?;
                    for r in [self.add_to(&[LAYERS[1], LAYERS[3]], &mut b, FWP_ACTION_PERMIT, GUARD_NEAR), self.add(&mut [it(), not_loopback()], FWP_ACTION_BLOCK, GUARD)] { match r { Ok(l) => ids.extend(l), Err(e) => { for id in ids { self.remove(id); } return Err(e); } } }
                    Ok(ids)
                })();
                FwpmFreeMemory0((&mut id as *mut *mut FWP_BYTE_BLOB).cast());
                self.guarded.insert(p.clone(), r?);
            }
        }
        Ok(())
    }
    /// Exactly these programs stay blocked when this process has ended. None of them: everything of that kind goes.
    pub fn last(&mut self, paths: &[String]) -> Result<(), Refused> { self.stays = lasting(paths)?; Ok(()) }
    pub fn guarded(&self) -> usize { self.guarded.len() }
    pub fn free(&mut self, app: &str) { for id in self.apps.remove(app).unwrap_or_default() { self.remove(id); } }

    /// Nothing gets in or out, except inside this computer and what keeps its address in the network.
    pub fn block_all(&mut self, on: bool) -> Result<(), Refused> {
        if on == !self.all.is_empty() { return Ok(()); }
        if !on { for id in std::mem::take(&mut self.all) { self.remove(id); } return Ok(()); }
        let port = |p: u16| FWPM_FILTER_CONDITION0 { fieldKey: FWPM_CONDITION_IP_REMOTE_PORT, matchType: FWP_MATCH_EQUAL, conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_UINT16, Anonymous: FWP_CONDITION_VALUE0_0 { uint16: p } } };
        let udp = FWPM_FILTER_CONDITION0 { fieldKey: FWPM_CONDITION_IP_PROTOCOL, matchType: FWP_MATCH_EQUAL, conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_UINT8, Anonymous: FWP_CONDITION_VALUE0_0 { uint8: 17 } } };
        self.all = self.add(&mut [port(67), port(547), udp], FWP_ACTION_PERMIT, LET_THROUGH)?; // conditions on the same field are alternatives
        match self.add(&mut [not_loopback()], FWP_ACTION_BLOCK, BLOCK) {
            Ok(ids) => { self.all.extend(ids); Ok(()) }
            Err(e) => { for id in std::mem::take(&mut self.all) { self.remove(id); } Err(e) }
        }
    }

    /// All four layers or none.
    fn add(&self, conditions: &mut [FWPM_FILTER_CONDITION0], action: u32, weight: u8) -> Result<Vec<u64>, Refused> { self.add_to(&LAYERS, conditions, action, weight) }
    fn add_to(&self, layers: &[GUID], conditions: &mut [FWPM_FILTER_CONDITION0], action: u32, weight: u8) -> Result<Vec<u64>, Refused> {
        let (mut ids, mut name) = (vec![], wide("WhoIsThere"));
        for &layer in layers {
            let mut id = 0;
            let r = unsafe {
                let f = FWPM_FILTER0 {
                    displayData: FWPM_DISPLAY_DATA0 { name: name.as_mut_ptr(), description: null_mut() }, layerKey: layer, subLayerKey: OURS,
                    // Without the right to change it, no other firewall can allow what is blocked here.
                    flags: if action == FWP_ACTION_BLOCK { FWPM_FILTER_FLAG_CLEAR_ACTION_RIGHT } else { 0 },
                    weight: FWP_VALUE0 { r#type: FWP_UINT8, Anonymous: FWP_VALUE0_0 { uint8: weight } },
                    numFilterConditions: conditions.len() as u32, filterCondition: conditions.as_mut_ptr(),
                    action: FWPM_ACTION0 { r#type: action, ..std::mem::zeroed() }, ..std::mem::zeroed()
                };
                check(FwpmFilterAdd0(self.engine as HANDLE, &f, null_mut(), &mut id))
            };
            if let Err(e) = r { for id in ids { self.remove(id); } return Err(e); }
            ids.push(id);
        }
        Ok(ids)
    }
    fn remove(&self, id: u64) { unsafe { FwpmFilterDeleteById0(self.engine as HANDLE, id); } }

    /// What our filters stopped since the last question.
    pub fn stopped(&self) -> Vec<Stopped> {
        let ours: std::collections::HashSet<u64> = self.apps.values().flatten().chain(&self.all).chain(&self.stays).copied().collect();
        std::mem::take(&mut *STOPPED.lock().unwrap_or_else(|e| e.into_inner())).into_iter().filter(|s| ours.contains(&s.filter)).collect()
    }
}
impl Drop for Wall { fn drop(&mut self) { unsafe { FwpmEngineClose0(self.engine as HANDLE); } } }

/// Takes away all filters that stay. For the uninstaller.
pub fn forget() -> Result<(), Refused> { lasting(&[]).map(|_| ()) }
/// All of it happens or nothing. Before it counts, the filters are looked up by their mark, so there is never one that could not be removed.
fn lasting(paths: &[String]) -> Result<Vec<u64>, Refused> {
    struct Open(HANDLE); impl Drop for Open { fn drop(&mut self) { unsafe { FwpmEngineClose0(self.0); } } }
    unsafe {
        let (mut name, mut h, mut mark) = (wide("PcPiper"), null_mut(), MARK); check(FwpmEngineOpen0(null(), 10, null(), null(), &mut h))?; let o = Open(h); let shown = FWPM_DISPLAY_DATA0 { name: name.as_mut_ptr(), description: null_mut() };
        // Closing without an end undoes everything.
        check(FwpmTransactionBegin0(o.0, 0))?;
        for id in marked(o.0)? { check(FwpmFilterDeleteById0(o.0, id))?; }
        for e in [FwpmSubLayerDeleteByKey0(o.0, &STAYS), FwpmProviderDeleteByKey0(o.0, &MARK)] { if e != FWP_E_SUBLAYER_NOT_FOUND as u32 && e != FWP_E_PROVIDER_NOT_FOUND as u32 { check(e)?; } }
        let mut ids = vec![];
        if !paths.is_empty() {
            check(FwpmProviderAdd0(o.0, &FWPM_PROVIDER0 { providerKey: MARK, displayData: shown, flags: FWPM_PROVIDER_FLAG_PERSISTENT, ..std::mem::zeroed() }, null_mut()))?;
            check(FwpmSubLayerAdd0(o.0, &FWPM_SUBLAYER0 { subLayerKey: STAYS, displayData: shown, flags: FWPM_SUBLAYER_FLAG_PERSISTENT, providerKey: &mut mark, weight: u16::MAX - 1, ..std::mem::zeroed() }, null_mut()))?;
            for p in paths {
                // A program that is gone needs no filter.
                let mut app: *mut FWP_BYTE_BLOB = null_mut(); if FwpmGetAppIdFromFileName0(wide(p).as_ptr(), &mut app) != 0 { continue; }
                let mut when = [FWPM_FILTER_CONDITION0 { fieldKey: FWPM_CONDITION_ALE_APP_ID, matchType: FWP_MATCH_EQUAL, conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_BYTE_BLOB_TYPE, Anonymous: FWP_CONDITION_VALUE0_0 { byteBlob: app } } }, not_loopback()];
                let r = LAYERS.iter().try_for_each(|layer| { let mut id = 0; let f = FWPM_FILTER0 { displayData: shown, layerKey: *layer, subLayerKey: STAYS, providerKey: &mut mark, flags: FWPM_FILTER_FLAG_PERSISTENT | FWPM_FILTER_FLAG_CLEAR_ACTION_RIGHT, weight: FWP_VALUE0 { r#type: FWP_UINT8, Anonymous: FWP_VALUE0_0 { uint8: BLOCK } }, numFilterConditions: 2, filterCondition: when.as_mut_ptr(), action: FWPM_ACTION0 { r#type: FWP_ACTION_BLOCK, ..std::mem::zeroed() }, ..std::mem::zeroed() }; check(FwpmFilterAdd0(o.0, &f, null_mut(), &mut id))?; ids.push(id); Ok(()) });
                FwpmFreeMemory0((&mut app as *mut *mut FWP_BYTE_BLOB).cast()); r?;
            }
        }
        let mut found = marked(o.0)?; found.sort_unstable(); let mut want = ids.clone(); want.sort_unstable(); if found != want { return Err(Refused::Other("Windows did not show the new rules again, so they were not kept.".into())); }
        check(FwpmTransactionCommit0(o.0))?; Ok(ids)
    }
}
/// The filters with our mark.
unsafe fn marked(h: HANDLE) -> Result<Vec<u64>, Refused> {
    let (mut mark, mut out) = (MARK, vec![]);
    for layer in LAYERS {
        let t = FWPM_FILTER_ENUM_TEMPLATE0 { providerKey: &mut mark, layerKey: layer, enumType: FWP_FILTER_ENUM_OVERLAPPING, flags: FWP_FILTER_ENUM_FLAG_INCLUDE_DISABLED, actionMask: u32::MAX, ..std::mem::zeroed() }; let mut e = null_mut(); let r = FwpmFilterCreateEnumHandle0(h, &t, &mut e); if r == FWP_E_PROVIDER_NOT_FOUND as u32 { continue; } check(r)?;
        loop { let (mut l, mut n) = (null_mut(), 0u32); let r = check(FwpmFilterEnum0(h, e, 256, &mut l, &mut n)); if r.is_ok() { for f in std::slice::from_raw_parts(l, if l.is_null() { 0 } else { n as usize }) { let k = (**f).providerKey; if !k.is_null() && guid(&*k) == guid(&MARK) { out.push((**f).filterId); } } FwpmFreeMemory0((&mut l as *mut *mut *mut FWPM_FILTER0).cast()); } if r.is_err() || n < 256 { FwpmFilterDestroyEnumHandle0(h, e); r?; break; } }
    }
    Ok(out)
}
fn guid(g: &GUID) -> (u32, u16, u16, [u8; 8]) { (g.data1, g.data2, g.data3, g.data4) }

const NEAR4: [([u8; 4], u32); 5] = [([10, 0, 0, 0], 8), ([172, 16, 0, 0], 12), ([192, 168, 0, 0], 16), ([169, 254, 0, 0], 16), ([224, 0, 0, 0], 4)];
const NEAR6: [([u8; 2], u8); 3] = [([0xfe, 0x80], 10), ([0xfc, 0], 7), ([0xff, 0], 8)];
fn not_loopback() -> FWPM_FILTER_CONDITION0 { FWPM_FILTER_CONDITION0 { fieldKey: FWPM_CONDITION_FLAGS, matchType: FWP_MATCH_FLAGS_NONE_SET, conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_UINT32, Anonymous: FWP_CONDITION_VALUE0_0 { uint32: FWP_CONDITION_FLAG_IS_LOOPBACK } } } }

/// `\device\harddiskvolume3\windows\explorer.exe` -> `\windows\explorer.exe`
fn without_volume(p: &str) -> String { let p = p.to_lowercase(); p.match_indices('\\').nth(2).map_or(String::new(), |(i, _)| p[i..].into()) }

unsafe extern "system" fn told(_: *mut c_void, e: *const FWPM_NET_EVENT1) {
    if e.is_null() || (*e).r#type != FWPM_NET_EVENT_TYPE_CLASSIFY_DROP || (*e).Anonymous.classifyDrop.is_null() { return; }
    let (h, drop) = (&(*e).header, &*(*e).Anonymous.classifyDrop);
    let ip: IpAddr = if h.ipVersion == FWP_IP_VERSION_V4 { Ipv4Addr::from(h.Anonymous2.remoteAddrV4).into() } else { Ipv6Addr::from(h.Anonymous2.remoteAddrV6.byteArray16).into() };
    let path = if h.appId.data.is_null() { String::new() } else { let b = std::slice::from_raw_parts(h.appId.data, h.appId.size as usize); without_volume(&super::text(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())) };
    let mut all = STOPPED.lock().unwrap_or_else(|e| e.into_inner());
    if all.len() < 10_000 { all.push(Stopped { filter: drop.filterId, path, ip, port: h.remotePort, udp: h.ipProtocol == 17 }); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volumes() {
        assert_eq!(without_volume(r"\device\harddiskvolume3\Windows\Explorer.exe"), r"\windows\explorer.exe");
        assert_eq!(without_volume("System"), "");
    }
    /// For an administrator: `cargo test -p whoisthere-core stays_blocked -- --ignored`. It takes the rule away again, and those of an installed PcPiper with it.
    #[test]
    #[ignore]
    fn stays_blocked_and_is_free_again() {
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned(); let send = || std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.send_to(b"x", "192.0.2.1:9")).is_ok(); let before = send();
        assert_eq!(lasting(&[me.clone(), r"C:\not there.exe".into()]).unwrap().len(), 4); let held = !send(); let again = lasting(&[me]).map(|l| l.len()); let r = forget(); assert!(held); assert_eq!((again, r, send()), (Ok(4), Ok(()), before)); let mut h = null_mut(); unsafe { FwpmEngineOpen0(null(), 10, null(), null(), &mut h); assert!(marked(h).unwrap().is_empty()); FwpmEngineClose0(h); }
    }
    /// Blocks only this test program, for a moment. Without administrator rights it can only check that it is told so.
    #[test]
    fn blocks_one_program() {
        let mut w = match Wall::open() { Ok(w) => w, Err(Refused::NeedsAdmin) => { println!("SKIPPED: needs administrator rights"); return } Err(e) => panic!("{e:?}") };
        let me = std::env::current_exe().unwrap();
        let send = || std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.send_to(b"x", "192.0.2.1:9")).is_ok(); // an address that belongs to nobody
        let before = send();
        w.block("me", &me.to_string_lossy()).unwrap();
        assert!(!send(), "still gets out");
        assert!(std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| std::net::TcpStream::connect(l.local_addr()?)).is_ok(), "this computer itself must stay reachable");
        w.free("me");
        assert_eq!(send(), before);
        w.guard(&[me.to_string_lossy().into_owned()].into()).unwrap();
        assert!(!send() && std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.send_to(b"x", "192.168.254.253:9")).is_ok(), "only the own network");
        w.guard(&Default::default()).unwrap();
        assert_eq!((send(), w.guarded()), (before, 0));
    }
}
