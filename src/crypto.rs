//! Field-level encryption (AES-256-GCM) and HMAC-signed, stateless, non-revocable links.

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit};
use anyhow::{anyhow, Result};
use hmac::{Hmac, KeyInit as HmacKeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

use crate::util::{b64url, b64url_decode, now_unix, random_bytes};

const NONCE_LEN: usize = 12;

pub struct Crypto {
    cipher: Aes256Gcm,
    signing_key: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct LinkPayload {
    /// Link kind, so a token for one purpose cannot be used for another.
    k: String,
    id: Uuid,
    /// Expiry as a unix timestamp (UTC seconds).
    exp: i64,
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
        Ok(Self { cipher, signing_key: signing_key.to_vec() })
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

    fn mac(&self, data: &[u8]) -> Hmac<Sha256> {
        let mut mac = <Hmac<Sha256> as HmacKeyInit>::new_from_slice(&self.signing_key).expect("hmac accepts any key length");
        mac.update(data);
        mac
    }

    /// Creates a signed link token valid for `ttl_secs`.
    pub fn sign_link(&self, kind: &str, id: Uuid, ttl_secs: i64) -> String {
        self.sign_link_at(kind, id, now_unix() + ttl_secs)
    }

    pub fn sign_link_at(&self, kind: &str, id: Uuid, exp: i64) -> String {
        let payload = serde_json::to_vec(&LinkPayload { k: kind.to_string(), id, exp }).expect("payload serialises");
        let sig = self.mac(&payload).finalize().into_bytes();
        format!("{}.{}", b64url(&payload), b64url(&sig))
    }

    /// Verifies signature, kind and expiry; returns the id.
    pub fn verify_link(&self, token: &str, kind: &str) -> Option<Uuid> {
        self.verify_link_at(token, kind, now_unix())
    }

    pub fn verify_link_at(&self, token: &str, kind: &str, now: i64) -> Option<Uuid> {
        let (p, s) = token.split_once('.')?;
        let payload = b64url_decode(p).ok()?;
        let sig = b64url_decode(s).ok()?;
        self.mac(&payload).verify_slice(&sig).ok()?;
        let parsed: LinkPayload = serde_json::from_slice(&payload).ok()?;
        (parsed.k == kind && parsed.exp > now).then_some(parsed.id)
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

    #[test]
    fn link_roundtrip() {
        let c = crypto();
        let id = Uuid::new_v4();
        let t = c.sign_link("pdf", id, 900);
        assert_eq!(c.verify_link(&t, "pdf"), Some(id));
    }

    #[test]
    fn link_rejects_wrong_kind_expiry_and_forgery() {
        let c = crypto();
        let id = Uuid::new_v4();
        let t = c.sign_link_at("pdf", id, 1000);
        assert_eq!(c.verify_link_at(&t, "pdf", 999), Some(id));
        assert_eq!(c.verify_link_at(&t, "pdf", 1000), None, "expired");
        assert_eq!(c.verify_link_at(&t, "share", 999), None, "wrong kind");
        let other = Crypto::new(&[7u8; 32], &[1u8; 48]).unwrap();
        assert_eq!(other.verify_link_at(&t, "pdf", 999), None, "other signing key");
        assert_eq!(c.verify_link_at("garbage", "pdf", 0), None);
        let (p, _) = t.split_once('.').unwrap();
        assert_eq!(c.verify_link_at(&format!("{p}.AAAA"), "pdf", 0), None);
    }
}
