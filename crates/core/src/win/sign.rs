// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Signs with a key of its own: ECDSA on P-256 with SHA-256, by the part of Windows for encryption. Whoever has the public half sees that two words come from the same installation, and nobody else can write in its name.
use std::ptr::{null, null_mut};
use windows_sys::Win32::Security::Cryptography::*;

struct Key(BCRYPT_KEY_HANDLE);
impl Drop for Key { fn drop(&mut self) { unsafe { BCryptDestroyKey(self.0); } } }
fn head(magic: u32) -> Vec<u8> { [magic.to_le_bytes(), 32u32.to_le_bytes()].concat() }
fn load(kind: windows_sys::core::PCWSTR, blob: &[u8]) -> Option<Key> { let mut k = null_mut(); (unsafe { BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, null_mut(), kind, &mut k, blob.as_ptr(), blob.len() as u32, 0) } == 0).then_some(Key(k)) }
fn digest(text: &[u8]) -> [u8; 32] { let mut d = [0; 32]; unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, text.as_ptr(), text.len() as u32, d.as_mut_ptr(), 32); } d }

/// A new key. Only this module reads it.
pub fn make() -> Option<Vec<u8>> {
    unsafe {
        let mut k = null_mut(); if BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut k, 256, 0) != 0 { return None; } let k = Key(k); if BCryptFinalizeKeyPair(k.0, 0) != 0 { return None; }
        let (mut b, mut n) = (vec![0u8; 8 + 96], 0); (BCryptExportKey(k.0, null_mut(), BCRYPT_ECCPRIVATE_BLOB, b.as_mut_ptr(), b.len() as u32, &mut n, 0) == 0 && n == 104).then(|| b.split_off(8))
    }
}
/// The public half (X and Y) and the signature (r and s), 64 bytes each.
pub fn sign(key: &[u8], text: &[u8]) -> Option<([u8; 64], [u8; 64])> {
    let public = key.get(..64)?.try_into().ok()?; let k = load(BCRYPT_ECCPRIVATE_BLOB, &[head(BCRYPT_ECDSA_PRIVATE_P256_MAGIC), key.to_vec()].concat())?; let (d, mut s, mut n) = (digest(text), [0u8; 64], 0);
    (unsafe { BCryptSignHash(k.0, null(), d.as_ptr(), 32, s.as_mut_ptr(), 64, &mut n, 0) } == 0 && n == 64).then_some((public, s))
}
pub fn fits(public: &[u8], text: &[u8], sign: &[u8]) -> bool {
    let Some(k) = load(BCRYPT_ECCPUBLIC_BLOB, &[head(BCRYPT_ECDSA_PUBLIC_P256_MAGIC), public.to_vec()].concat()) else { return false }; let d = digest(text); unsafe { BCryptVerifySignature(k.0, null(), d.as_ptr(), 32, sign.as_ptr(), sign.len() as u32, 0) == 0 }
}
#[path = "../sign_tests.rs"]
#[cfg(test)]
mod tests;
