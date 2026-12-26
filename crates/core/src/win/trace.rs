//! Counts the bytes of each app by listening to Windows' own event stream (ETW): one event for each packet
//! that is sent or received, with the process it belongs to. Nothing is slowed down or changed, and the
//! content is not in these events. Windows only lets administrators and services listen.
use super::{net::{own_addresses, plain}, text, wide};
use std::{collections::{HashMap, HashSet}, net::{IpAddr, Ipv4Addr, Ipv6Addr}, sync::Mutex, time::Instant};
use windows_sys::{core::GUID, Win32::{Foundation::*, System::Diagnostics::Etw::*}};

const SESSION: &str = "WhoIsThere";
const NETWORK: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88); // Microsoft-Windows-Kernel-Network
const DNS: GUID = GUID::from_u128(0x1c95126e_7eea_49a9_a3fe_a378b03ddb4d); // Microsoft-Windows-DNS-Client
const MAX_NAMES: usize = 20_000;
const MAX_FLOWS: usize = 50_000;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Flow { pub pid: u32, pub udp: bool, pub ip: IpAddr, pub port: u16 }

#[derive(Default)]
struct State {
    /// Received and sent since the last look.
    flows: HashMap<Flow, (u64, u64)>,
    names: HashMap<IpAddr, String>,
    own: HashSet<IpAddr>,
    asked_own: Option<Instant>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
fn with<T>(f: impl FnOnce(&mut State) -> T) -> T { f(STATE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }

/// What came in since the last look.
pub fn take() -> HashMap<Flow, (u64, u64)> { with(|s| std::mem::take(&mut s.flows)) }
pub fn name_of(ip: &IpAddr) -> Option<String> { with(|s| s.names.get(ip).cloned()) }

struct Packet { pid: u32, size: u32, udp: bool, received: bool, a: (IpAddr, u16), b: (IpAddr, u16) }

/// The start of the network events: pid, size, two addresses, two ports.
fn packet(id: u16, d: &[u8]) -> Option<Packet> {
    let (udp, received, six) = match id { 10 => (false, false, false), 11 => (false, true, false), 26 => (false, false, true), 27 => (false, true, true), 42 => (true, false, false), 43 => (true, true, false), 58 => (true, false, true), 59 => (true, true, true), _ => return None };
    let u4 = |o: usize| Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?));
    let port = |o: usize| Some(u16::from_be_bytes(d.get(o..o + 2)?.try_into().ok()?));
    let ip = |o: usize| -> Option<IpAddr> { Some(if six { plain(Ipv6Addr::from(<[u8; 16]>::try_from(d.get(o..o + 16)?).ok()?).into()) } else { Ipv4Addr::from(<[u8; 4]>::try_from(d.get(o..o + 4)?).ok()?).into() }) };
    let n = if six { 16 } else { 4 };
    Some(Packet { pid: u4(0)?, size: u4(4)?, udp, received, a: (ip(8)?, port(8 + 2 * n)?), b: (ip(8 + n)?, port(10 + 2 * n)?) })
}

impl State {
    fn count(&mut self, p: Packet) {
        if self.asked_own.is_none_or(|t| t.elapsed().as_secs() > 10) { self.own = own_addresses(); self.asked_own = Some(Instant::now()); }
        // Which of the two is the other side is not the same for every kind of event, so look for ours.
        let (ip, port) = if self.own.contains(&p.a.0) && !self.own.contains(&p.b.0) { p.b } else { p.a };
        if ip.is_loopback() || self.own.contains(&ip) { return; } // stays inside this computer
        let mut key = Flow { pid: p.pid, udp: p.udp, ip, port };
        if self.flows.len() >= MAX_FLOWS && !self.flows.contains_key(&key) { key = Flow { pid: p.pid, udp: p.udp, ip: Ipv4Addr::UNSPECIFIED.into(), port: 0 }; }
        let f = self.flows.entry(key).or_default();
        if p.received { f.0 += p.size as u64 } else { f.1 += p.size as u64 }
    }
    fn learn(&mut self, name: &str, answer: &str) {
        if name.is_empty() { return; }
        if self.names.len() > MAX_NAMES { self.names.clear(); }
        for ip in answer.split(';').filter_map(|a| a.trim().parse::<IpAddr>().ok()) { self.names.insert(plain(ip), name.trim_end_matches('.').to_lowercase()); }
    }
}

/// Event 3008, "a lookup has finished": name, type (4), options (8), status (4), answer.
fn lookup(d: &[u8]) -> Option<(String, String)> {
    let w: Vec<u16> = d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let end = w.iter().position(|c| *c == 0)?;
    let rest = w.get(end + 1..)?;
    (rest.get(6)? | rest.get(7)? == 0).then(|| Some((text(&w[..end]), text(rest.get(8..)?))))?
}

unsafe extern "system" fn heard(e: *mut EVENT_RECORD) {
    let e = &*e;
    if e.UserData.is_null() { return; }
    let (id, data) = (e.EventHeader.EventDescriptor.Id, std::slice::from_raw_parts(e.UserData as *const u8, e.UserDataLength as usize));
    if e.EventHeader.ProviderId.data1 == NETWORK.data1 { if let Some(p) = packet(id, data) { with(|s| s.count(p)); } }
    else if id == 3008 { if let Some((n, a)) = lookup(data) { with(|s| s.learn(&n, &a)); } }
}

#[repr(C)]
struct Props { p: EVENT_TRACE_PROPERTIES, name: [u16; 64] }
fn props() -> Props {
    let mut x: Props = unsafe { std::mem::zeroed() };
    x.p.Wnode.BufferSize = size_of::<Props>() as u32;
    x.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    x.p.Wnode.ClientContext = 1;
    x.p.BufferSize = 64;
    x.p.MinimumBuffers = 8;
    x.p.MaximumBuffers = 64;
    x.p.FlushTimer = 1;
    x.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    x.p.LoggerNameOffset = std::mem::offset_of!(Props, name) as u32;
    x
}

pub enum Refused { NeedsAdmin, Other(String) }

/// The running event stream. Windows keeps it alive after a crash, so `start` first ends an old one.
pub struct Listener(CONTROLTRACE_HANDLE);
impl Listener {
    pub fn start() -> Result<Listener, Refused> {
        let why = |what: &str, code: u32| if code == ERROR_ACCESS_DENIED { Refused::NeedsAdmin } else { Refused::Other(format!("{what}: {}", std::io::Error::from_raw_os_error(code as i32))) };
        let mut name = wide(SESSION);
        unsafe {
            let mut h: CONTROLTRACE_HANDLE = std::mem::zeroed();
            let mut r = StartTraceW(&mut h, name.as_ptr(), &mut props().p);
            if r == ERROR_ALREADY_EXISTS {
                ControlTraceW(std::mem::zeroed(), name.as_ptr(), &mut props().p, EVENT_TRACE_CONTROL_STOP);
                r = StartTraceW(&mut h, name.as_ptr(), &mut props().p);
            }
            if r != 0 { return Err(why("Windows did not start the event stream", r)); }
            let me = Listener(h); // from here on, leaving early also ends the stream
            let r = EnableTraceEx2(h, &NETWORK, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_INFORMATION as u8, 0x30, 0, 0, std::ptr::null());
            if r != 0 { return Err(why("Windows did not turn on the network events", r)); }
            // Names of servers are a nice extra: without them the addresses are shown.
            EnableTraceEx2(h, &DNS, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_INFORMATION as u8, 0, 0, 0, std::ptr::null());
            let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
            log.LoggerName = name.as_mut_ptr();
            log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            log.Anonymous2.EventRecordCallback = Some(heard);
            let open = OpenTraceW(&mut log);
            if open.Value == u64::MAX { return Err(why("Windows did not open the event stream", GetLastError())); }
            let value = open.Value;
            std::thread::spawn(move || { let h = PROCESSTRACE_HANDLE { Value: value }; ProcessTrace(&h, 1, std::ptr::null(), std::ptr::null()); CloseTrace(h); });
            Ok(me)
        }
    }
}
impl Drop for Listener {
    fn drop(&mut self) { unsafe { ControlTraceW(self.0, std::ptr::null(), &mut props().p, EVENT_TRACE_CONTROL_STOP); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(pid: u32, size: u32, a: &[u8], b: &[u8], ap: u16, bp: u16) -> Vec<u8> {
        [&pid.to_le_bytes()[..], &size.to_le_bytes(), a, b, &ap.to_be_bytes(), &bp.to_be_bytes(), &[0; 16]].concat()
    }
    fn state() -> State { State { own: ["192.168.0.5".parse().unwrap(), "2001:db8::5".parse().unwrap()].into(), asked_own: Some(Instant::now()), ..Default::default() } }
    #[test]
    fn counts_both_ways_whatever_the_order() {
        let (mut s, me, there) = (state(), [192, 168, 0, 5], [1, 2, 3, 4]);
        s.count(packet(10, &event(7, 100, &there, &me, 443, 5000)).unwrap());
        s.count(packet(11, &event(7, 900, &there, &me, 443, 5000)).unwrap());
        s.count(packet(11, &event(7, 50, &me, &there, 5000, 443)).unwrap());
        assert_eq!(s.flows, HashMap::from([(Flow { pid: 7, udp: false, ip: "1.2.3.4".parse().unwrap(), port: 443 }, (950, 100))]));
    }
    #[test]
    fn six_and_udp() {
        let (mut s, me, there): (_, Ipv6Addr, Ipv6Addr) = (state(), "2001:db8::5".parse().unwrap(), "2001:db8::9".parse().unwrap());
        s.count(packet(59, &event(8, 1200, &there.octets(), &me.octets(), 443, 6000)).unwrap());
        assert_eq!(s.flows[&Flow { pid: 8, udp: true, ip: there.into(), port: 443 }], (1200, 0));
    }
    #[test]
    fn leaves_out_what_stays_here_and_what_is_broken() {
        let mut s = state();
        s.count(packet(10, &event(7, 100, &[127, 0, 0, 1], &[127, 0, 0, 1], 80, 81)).unwrap());
        s.count(packet(10, &event(7, 100, &[192, 168, 0, 5], &[192, 168, 0, 5], 80, 81)).unwrap());
        assert!(s.flows.is_empty() && packet(10, &[1, 2, 3]).is_none() && packet(12, &[0; 64]).is_none());
    }
    #[test]
    fn learns_names() {
        let z = |t: &str| wide(t).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>();
        let e = |status: u32| [z("Example.com"), 1u32.to_le_bytes().into(), 0u64.to_le_bytes().into(), status.to_le_bytes().into(), z("type:  5 a.example.net;::ffff:1.2.3.4;2001:db8::9;")].concat();
        let (n, a) = lookup(&e(0)).unwrap();
        let mut s = state();
        s.learn(&n, &a);
        assert_eq!(s.names[&"1.2.3.4".parse::<IpAddr>().unwrap()], "example.com");
        assert_eq!(s.names.len(), 2);
        assert!(lookup(&e(9003)).is_none() && lookup(&[1, 0]).is_none());
    }
}
