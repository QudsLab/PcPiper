// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! On Windows a part with administrator rights measures and talks to the window over a pipe. Here the window measures itself.
use crate::{model::{Reply, Request}, Res};
pub const PIPE: &str = "";
pub struct Client(());
impl Client {
    pub fn open(_: &str) -> Option<Client> { None }
    pub fn ask(&mut self, _: &Request) -> Res<Reply> { Err("There is no other part on this system.".into()) }
}
