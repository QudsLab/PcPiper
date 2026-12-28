// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Getting something from an address. Encryption and the list of trusted signers come with the program.
use crate::Res;
use std::{fs::File, io::Read, path::{Path, PathBuf}, sync::OnceLock, time::{Duration, Instant}};

fn agent() -> &'static ureq::Agent { static A: OnceLock<ureq::Agent> = OnceLock::new(); A.get_or_init(fresh) }
fn fresh() -> ureq::Agent { ureq::AgentBuilder::new().user_agent("PcPiper").redirects(5).timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(20)).timeout_write(Duration::from_secs(20)).try_proxy_from_env(true).build() }
fn safe(url: &str) -> Res<()> { if url.starts_with("https://") || cfg!(debug_assertions) && url.starts_with("http://127.0.0.1") { Ok(()) } else { Err("Only encrypted addresses are asked.".into()) } }
fn why(e: ureq::Error) -> Box<dyn std::error::Error + Send + Sync> { match e { ureq::Error::Status(n, _) => format!("The server answered with {n}.").into(), ureq::Error::Transport(t) => format!("No connection: {t}").into() } }

/// Hands on each part as it comes, with the whole length or 0.
pub fn get(url: &str, mut each: impl FnMut(&[u8], u64) -> Res<()>) -> Res<()> {
    safe(url)?; let r = agent().get(url).call().map_err(why)?; let all = r.header("content-length").and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut from = r.into_reader(); let mut b = vec![0u8; 64 * 1024];
    loop { let n = from.read(&mut b)?; if n == 0 { return Ok(()); } each(&b[..n], all)?; }
}
/// How long the same small question takes, again and again over one open connection.
pub fn round_trips(url: &str, times: usize, on: impl Fn() -> bool) -> Res<Vec<f64>> {
    safe(url)?; let a = fresh(); let mut l = vec![];
    for i in 0..=times { if !on() { break; } let from = Instant::now(); let r = a.get(url).call().map_err(why)?; let took = from.elapsed().as_secs_f64() * 1000.0; std::io::copy(&mut r.into_reader(), &mut std::io::sink())?; if i > 0 { l.push(took); } }
    Ok(l)
}
struct Made<F>(usize, F);
impl<F: FnMut(usize) -> Res<()>> Read for Made<F> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = b.len().min(self.0); (self.1)(n).map_err(|e| std::io::Error::other(e.to_string()))?; b[..n].fill(b'0'); self.0 -= n; Ok(n) } }
/// Sends so many bytes that mean nothing.
pub fn send(url: &str, size: u32, each: impl FnMut(usize) -> Res<()>) -> Res<()> {
    safe(url)?; let r = agent().post(url).set("Content-Type", "application/octet-stream").set("Content-Length", &size.to_string()).send(Made(size as usize, each)).map_err(why)?; std::io::copy(&mut r.into_reader(), &mut std::io::sink())?; Ok(())
}
/// A question with an answer in text, whatever the server thinks of it. `key` says who asks.
pub fn ask(method: &str, url: &str, key: &str, body: &str) -> Res<(u32, String)> {
    safe(url)?; let mut q = agent().request(method, url).set("Accept", "application/json"); if !key.is_empty() { q = q.set("Authorization", &format!("Bearer {key}")); }
    let r = if body.is_empty() { q.call() } else { q.set("Content-Type", "application/json").send_string(body) };
    let r = match r { Ok(r) | Err(ureq::Error::Status(_, r)) => r, Err(e) => return Err(why(e)) }; let n = r.status() as u32;
    let mut t = vec![]; r.into_reader().take(4 << 20).read_to_end(&mut t)?; Ok((n, String::from_utf8_lossy(&t).into()))
}
pub fn sha256(data: &[u8]) -> String { ring::digest::digest(&ring::digest::SHA256, data).as_ref().iter().map(|b| format!("{b:02x}")).collect() }
pub fn random<const N: usize>() -> Option<[u8; N]> { let mut b = [0u8; N]; File::open("/dev/urandom").ok()?.read_exact(&mut b).ok()?; Some(b) }
/// Programs are not signed in the way of Windows here.
pub fn signer(_: &Path) -> Option<String> { None }
pub fn processor() -> &'static str { std::env::consts::ARCH }
pub fn system_folder() -> PathBuf { "/usr/bin".into() }
pub fn has_service(_: &str) -> bool { false }
pub fn install(_: &Path, _: &File, _: &str) -> Result<(), String> { Err("PcPiper does not install programs on this system.".into()) }
