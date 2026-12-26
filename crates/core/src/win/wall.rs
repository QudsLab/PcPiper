//! Keeps apps off the network with the Windows Filtering Platform. No driver is needed for that.
//!
//! Every filter lives in a dynamic session: when this process ends, also by a crash, Windows takes the
//! filters away. So nobody is left without network because of this program.
use super::wide;
use std::{collections::HashMap, ffi::c_void, net::{IpAddr, Ipv4Addr, Ipv6Addr}, ptr::{null, null_mut}, sync::Mutex};
use windows_sys::{core::GUID, Win32::{Foundation::*, NetworkManagement::WindowsFilteringPlatform::*}};

const OURS: GUID = GUID::from_u128(0x6f0c1d52_7a3e_4b0e_9d36_51c2a0b7e4d1);
const LAYERS: [GUID; 4] = [FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6];
const BLOCK: u8 = 8;
const LET_THROUGH: u8 = 12;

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

pub struct Wall { engine: isize, apps: HashMap<String, Vec<u64>>, all: Vec<u64> }
impl Wall {
    pub fn open() -> Result<Wall, Refused> {
        unsafe {
            let (mut name, mut h) = (wide("WhoIsThere"), null_mut());
            let session = FWPM_SESSION0 { flags: FWPM_SESSION_FLAG_DYNAMIC, displayData: FWPM_DISPLAY_DATA0 { name: name.as_mut_ptr(), description: null_mut() }, ..std::mem::zeroed() };
            check(FwpmEngineOpen0(null(), 10, null(), &session, &mut h))?;
            let w = Wall { engine: h as isize, apps: HashMap::new(), all: vec![] };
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
    fn add(&self, conditions: &mut [FWPM_FILTER_CONDITION0], action: u32, weight: u8) -> Result<Vec<u64>, Refused> {
        let (mut ids, mut name) = (vec![], wide("WhoIsThere"));
        for layer in LAYERS {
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
        let ours: std::collections::HashSet<u64> = self.apps.values().flatten().chain(&self.all).copied().collect();
        std::mem::take(&mut *STOPPED.lock().unwrap_or_else(|e| e.into_inner())).into_iter().filter(|s| ours.contains(&s.filter)).collect()
    }
}
impl Drop for Wall { fn drop(&mut self) { unsafe { FwpmEngineClose0(self.engine as HANDLE); } } }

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
    }
}
