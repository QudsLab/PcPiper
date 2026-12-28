// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Keeping apps off the network. Not on this system yet, and PcPiper says so instead of pretending.
use std::{collections::HashSet, net::IpAddr};
pub struct Stopped { pub filter: u64, pub path: String, pub ip: IpAddr, pub port: u16, pub udp: bool }
#[derive(Debug)]
pub enum Refused { NeedsAdmin, Other(String) }
pub struct Wall(());
fn no<T>() -> Result<T, Refused> { Err(Refused::Other("PcPiper can not block apps on this system yet.".into())) }
impl Wall {
    pub fn open() -> Result<Wall, Refused> { no() }
    pub fn block(&mut self, _: &str, _: &str) -> Result<(), Refused> { no() }
    pub fn guard(&mut self, _: &HashSet<String>) -> Result<(), Refused> { no() }
    pub fn last(&mut self, _: &[String]) -> Result<(), Refused> { no() }
    pub fn guarded(&self) -> usize { 0 }
    pub fn free(&mut self, _: &str) {}
    pub fn block_all(&mut self, _: bool) -> Result<(), Refused> { no() }
    pub fn stopped(&self) -> Vec<Stopped> { vec![] }
}
pub fn forget() -> Result<(), Refused> { Ok(()) }
