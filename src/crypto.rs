//! Field-level encryption (AES-256-GCM). Temporary links live in `links.rs`.

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit};
use anyhow::{anyhow, Result};

use crate::util::random_bytes;

const NONCE_LEN: usize = 12;

pub struct Crypto {
    cipher: Aes256Gcm,
}

impl Crypto {
    pub fn new(encryption_key: &[u8], signing_key: &[u8]) -> Result<Self> {
        if encryption_key.len() != 32 {
            return Err(anyhow!("ENCRYPTION_KEY must decode to exactly 32 bytes"));
        }
        if signing_key.len() < 32 {
            return Err(anyhow!("SIGNING_KEY must decode to at least 32 bytes"));
        }
        let cipher = Aes256Gcm::new_from_slice(encryption_key).map_err(|e| anyhow!("bad encryption key: {e}"))?;
        Ok(Self { cipher })
    }

    /// Returns nonce || ciphertext.
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>> {
        let nonce_bytes: [u8; NONCE_LEN] = random_bytes();
        let nonce = aes_gcm::Nonce::try_from(&nonce_bytes[..]).map_err(|_| anyhow!("bad nonce"))?;
        let ct = self.cipher.encrypt(&nonce, plaintext).map_err(|_| anyhow!("encryption failed"))?;
        let mut out = nonce_bytes.to_vec();
        out.extend(ct);
        Ok(out)
    }

    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        if data.len() < NONCE_LEN + 16 {
            return Err(anyhow!("ciphertext too short"));
        }
        let (n, ct) = data.split_at(NONCE_LEN);
        let nonce = aes_gcm::Nonce::try_from(n).map_err(|_| anyhow!("bad nonce"))?;
        self.cipher.decrypt(&nonce, ct).map_err(|_| anyhow!("decryption failed (wrong key or corrupted data)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crypto() -> Crypto {
        Crypto::new(&[7u8; 32], &[9u8; 48]).unwrap()
    }

    #[test]
    fn encrypt_roundtrip_and_randomised() {
        let c = crypto();
        let a = c.encrypt(b"1850101123456").unwrap();
        let b = c.encrypt(b"1850101123456").unwrap();
        assert_ne!(a, b, "nonce must differ");
        assert_eq!(c.decrypt(&a).unwrap(), b"1850101123456");
    }

    #[test]
    fn decrypt_rejects_tampering_and_wrong_key() {
        let c = crypto();
        let mut ct = c.encrypt(b"secret").unwrap();
        let last = ct.len() - 1;
        ct[last] ^= 1;
        assert!(c.decrypt(&ct).is_err());
        let other = Crypto::new(&[1u8; 32], &[9u8; 48]).unwrap();
        assert!(other.decrypt(&c.encrypt(b"secret").unwrap()).is_err());
        assert!(c.decrypt(b"short").is_err());
    }

    #[test]
    fn key_lengths_are_validated() {
        assert!(Crypto::new(&[0u8; 16], &[0u8; 32]).is_err());
        assert!(Crypto::new(&[0u8; 32], &[0u8; 8]).is_err());
    }
}
