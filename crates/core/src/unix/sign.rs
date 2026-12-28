// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Signs with a key of its own: ECDSA on P-256 with SHA-256. Whoever has the public half sees that two words come from the same installation, and nobody else can write in its name.
use ring::{rand::SystemRandom, signature::*};

/// A new key. Only this module reads it.
pub fn make() -> Option<Vec<u8>> { Some(EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).ok()?.as_ref().to_vec()) }
/// The public half (X and Y) and the signature (r and s), 64 bytes each.
pub fn sign(key: &[u8], text: &[u8]) -> Option<([u8; 64], [u8; 64])> {
    let r = SystemRandom::new(); let k = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, key, &r).ok()?;
    Some((k.public_key().as_ref().get(1..)?.try_into().ok()?, k.sign(&r, text).ok()?.as_ref().try_into().ok()?))
}
pub fn fits(public: &[u8], text: &[u8], sign: &[u8]) -> bool { UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, [&[4], public].concat()).verify(text, sign).is_ok() }
#[path = "../sign_tests.rs"]
#[cfg(test)]
mod tests;
