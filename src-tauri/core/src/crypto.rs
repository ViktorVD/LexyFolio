//! Low-level cryptographic building blocks.
//!
//! * Key derivation: Argon2id (memory-hard) followed by HKDF-SHA256.
//! * Encryption: XChaCha20-Poly1305 (authenticated, 192-bit random nonces).
//!
//! All secret material lives in [`SecretKey`], which is wiped from memory on drop.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::{Error, Result};

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 24;
pub const SALT_LEN: usize = 16;

/// A 256-bit secret key that is zeroed when dropped.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SecretKey([u8; KEY_LEN]);

impl SecretKey {
    pub fn random() -> Result<Self> {
        let mut k = [0u8; KEY_LEN];
        random_fill(&mut k)?;
        Ok(Self(k))
    }

    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(bytes)
    }

    pub fn try_from_slice(bytes: &[u8]) -> Result<Self> {
        let arr: [u8; KEY_LEN] = bytes.try_into().map_err(|_| Error::Corrupt("key length"))?;
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretKey(<redacted>)")
    }
}

/// Fill a buffer with bytes from the operating system's secure random generator.
pub fn random_fill(buf: &mut [u8]) -> Result<()> {
    getrandom::fill(buf).map_err(|_| Error::Random)
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    random_fill(&mut b)?;
    Ok(b)
}

/// Argon2id cost parameters. Stored (non-secret) in the vault header so they can
/// be raised in future versions without breaking existing vaults.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory in KiB.
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl KdfParams {
    /// Production defaults: 64 MiB, 3 passes. Roughly 0.3-0.8 s on a typical laptop.
    pub const DEFAULT: KdfParams = KdfParams { m_cost: 64 * 1024, t_cost: 3, p_cost: 1 };
    /// Cheap parameters, only for unit tests.
    pub const TEST: KdfParams = KdfParams { m_cost: 1024, t_cost: 1, p_cost: 1 };

    fn validate(&self) -> Result<()> {
        // Refuse absurd values from a tampered header (denial-of-service protection).
        if self.m_cost < 8 || self.m_cost > 1024 * 1024 || self.t_cost == 0 || self.t_cost > 20 || self.p_cost == 0 || self.p_cost > 8 {
            return Err(Error::Corrupt("kdf params"));
        }
        Ok(())
    }
}

/// Stretch a low-entropy secret (PIN / recovery code) with Argon2id.
pub fn argon2id(secret: &[u8], salt: &[u8], params: KdfParams) -> Result<SecretKey> {
    params.validate()?;
    let p = Params::new(params.m_cost, params.t_cost, params.p_cost, Some(KEY_LEN)).map_err(|_| Error::Corrupt("kdf params"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, p);
    let mut out = [0u8; KEY_LEN];
    argon.hash_password_into(secret, salt, &mut out).map_err(|_| Error::Crypto)?;
    Ok(SecretKey(out))
}

/// Combine several key inputs into one key with HKDF-SHA256 and a context label.
pub fn hkdf(inputs: &[&[u8]], info: &[u8]) -> Result<SecretKey> {
    let mut ikm = Vec::with_capacity(inputs.iter().map(|i| i.len()).sum());
    for i in inputs {
        ikm.extend_from_slice(i);
    }
    let hk = Hkdf::<Sha256>::new(None, &ikm);
    ikm.zeroize();
    let mut out = [0u8; KEY_LEN];
    hk.expand(info, &mut out).map_err(|_| Error::Crypto)?;
    Ok(SecretKey(out))
}

/// Encrypt `plaintext` with a fresh random nonce. `aad` is authenticated but not encrypted.
pub fn seal(key: &SecretKey, plaintext: &[u8], aad: &[u8]) -> Result<([u8; NONCE_LEN], Vec<u8>)> {
    let cipher = XChaCha20Poly1305::new_from_slice(key.as_bytes()).map_err(|_| Error::Crypto)?;
    let nonce_bytes = random_bytes::<NONCE_LEN>()?;
    let nonce = XNonce::from(nonce_bytes);
    let ct = cipher.encrypt(&nonce, Payload { msg: plaintext, aad }).map_err(|_| Error::Crypto)?;
    Ok((nonce_bytes, ct))
}

/// Decrypt and authenticate. Fails with [`Error::WrongKey`] if the key is wrong
/// or if the ciphertext / aad has been modified.
pub fn open(key: &SecretKey, nonce: &[u8], ciphertext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    let nonce: [u8; NONCE_LEN] = nonce.try_into().map_err(|_| Error::Corrupt("nonce length"))?;
    let cipher = XChaCha20Poly1305::new_from_slice(key.as_bytes()).map_err(|_| Error::Crypto)?;
    cipher
        .decrypt(&XNonce::from(nonce), Payload { msg: ciphertext, aad })
        .map_err(|_| Error::WrongKey)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_open_roundtrip() {
        let k = SecretKey::random().unwrap();
        let (n, ct) = seal(&k, b"hello", b"hdr").unwrap();
        assert_eq!(open(&k, &n, &ct, b"hdr").unwrap(), b"hello");
    }

    #[test]
    fn tampering_is_detected() {
        let k = SecretKey::random().unwrap();
        let (n, mut ct) = seal(&k, b"hello", b"hdr").unwrap();
        assert!(open(&k, &n, &ct, b"other").is_err());
        ct[0] ^= 1;
        assert!(open(&k, &n, &ct, b"hdr").is_err());
    }

    #[test]
    fn wrong_key_fails() {
        let (n, ct) = seal(&SecretKey::random().unwrap(), b"x", b"").unwrap();
        assert!(matches!(open(&SecretKey::random().unwrap(), &n, &ct, b""), Err(Error::WrongKey)));
    }

    #[test]
    fn argon2_is_deterministic_and_salted() {
        let a = argon2id(b"1234", b"saltsaltsaltsalt", KdfParams::TEST).unwrap();
        let b = argon2id(b"1234", b"saltsaltsaltsalt", KdfParams::TEST).unwrap();
        let c = argon2id(b"1234", b"othersaltothersa", KdfParams::TEST).unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
        assert_ne!(a.as_bytes(), c.as_bytes());
    }

    #[test]
    fn tampered_kdf_params_are_rejected() {
        let bad = KdfParams { m_cost: u32::MAX, t_cost: 1, p_cost: 1 };
        assert!(argon2id(b"x", b"saltsaltsaltsalt", bad).is_err());
    }
}
