// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Sums and keys. Windows brings these itself; here they come from well known libraries.
use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};

pub fn mac(key: &[u8], data: &[u8]) -> Option<[u8; 32]> { ring::hmac::sign(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key), data).as_ref().try_into().ok() }
pub struct Aes(aes::Aes128);
impl Aes {
    pub fn new(key: &[u8]) -> Option<Aes> { aes::Aes128::new_from_slice(key).ok().map(Aes) }
    pub fn block(&self, b: &[u8; 16]) -> Option<[u8; 16]> { let mut o = GenericArray::from(*b); self.0.encrypt_block(&mut o); Some(o.into()) }
}
/// A sum over a long file, part by part.
pub struct Sum(std::cell::RefCell<ring::digest::Context>);
impl Sum {
    pub fn new() -> Option<Sum> { Some(Sum(ring::digest::Context::new(&ring::digest::SHA256).into())) }
    pub fn add(&self, b: &[u8]) -> bool { self.0.borrow_mut().update(b); true }
    pub fn end(self) -> Option<[u8; 32]> { self.0.into_inner().finish().as_ref().try_into().ok() }
}
fn with(key: &[u8; 32]) -> Option<LessSafeKey> { Some(LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).ok()?)) }
/// Locks: twelve bytes that are never used twice, then what is locked.
pub fn shut(key: &[u8; 32], data: &[u8]) -> Option<Vec<u8>> {
    let n: [u8; 12] = super::fetch::random()?; let mut b = data.to_vec(); with(key)?.seal_in_place_append_tag(Nonce::assume_unique_for_key(n), Aad::empty(), &mut b).ok()?; Some([&n[..], &b].concat())
}
pub fn open(key: &[u8; 32], data: &[u8]) -> Option<Vec<u8>> {
    let (n, b) = data.split_at_checked(12)?; let mut b = b.to_vec(); let long = with(key)?.open_in_place(Nonce::try_assume_unique_for_key(n).ok()?, Aad::empty(), &mut b).ok()?.len(); b.truncate(long); Some(b)
}
