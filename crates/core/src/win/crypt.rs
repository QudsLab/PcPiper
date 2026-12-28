// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The sums and keys that Windows makes itself.
use windows_sys::Win32::Security::Cryptography::*;

pub fn mac(key: &[u8], data: &[u8]) -> Option<[u8; 32]> { let mut o = [0u8; 32]; (unsafe { BCryptHash(BCRYPT_HMAC_SHA256_ALG_HANDLE, key.as_ptr(), key.len() as u32, data.as_ptr(), data.len() as u32, o.as_mut_ptr(), 32) } == 0).then_some(o) }
pub struct Aes(BCRYPT_KEY_HANDLE);
impl Aes {
    pub fn new(key: &[u8]) -> Option<Aes> { let mut h = std::ptr::null_mut(); (unsafe { BCryptGenerateSymmetricKey(BCRYPT_AES_ECB_ALG_HANDLE, &mut h, std::ptr::null_mut(), 0, key.as_ptr(), key.len() as u32, 0) } == 0).then(|| Aes(h)) }
    pub fn block(&self, b: &[u8; 16]) -> Option<[u8; 16]> { let (mut o, mut n) = ([0u8; 16], 0); (unsafe { BCryptEncrypt(self.0, b.as_ptr(), 16, std::ptr::null(), std::ptr::null_mut(), 0, o.as_mut_ptr(), 16, &mut n, 0) } == 0).then_some(o) }
}
impl Drop for Aes { fn drop(&mut self) { unsafe { BCryptDestroyKey(self.0); } } }
/// A sum over a long file, part by part.
pub struct Sum(BCRYPT_HASH_HANDLE);
impl Sum {
    pub fn new() -> Option<Sum> { let mut h = std::ptr::null_mut(); (unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, std::ptr::null_mut(), 0, std::ptr::null(), 0, 0) } == 0).then(|| Sum(h)) }
    pub fn add(&self, b: &[u8]) -> bool { unsafe { BCryptHashData(self.0, b.as_ptr(), b.len() as u32, 0) == 0 } }
    pub fn end(self) -> Option<[u8; 32]> { let mut o = [0u8; 32]; (unsafe { BCryptFinishHash(self.0, o.as_mut_ptr(), 32, 0) } == 0).then_some(o) }
}
impl Drop for Sum { fn drop(&mut self) { unsafe { BCryptDestroyHash(self.0); } } }
