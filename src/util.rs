//! Small shared helpers.

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;

pub fn b64(data: &[u8]) -> String {
    STANDARD.encode(data)
}

pub fn b64_decode(s: &str) -> anyhow::Result<Vec<u8>> {
    Ok(STANDARD.decode(s.trim())?)
}

pub fn b64url(data: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(data)
}

pub fn b64url_decode(s: &str) -> anyhow::Result<Vec<u8>> {
    Ok(URL_SAFE_NO_PAD.decode(s.trim())?)
}

/// Random bytes taken from v4 UUIDs (the OS random source).
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    let mut filled = 0;
    while filled < N {
        let chunk = uuid::Uuid::new_v4();
        let bytes = chunk.as_bytes();
        let take = (N - filled).min(bytes.len());
        out[filled..filled + take].copy_from_slice(&bytes[..take]);
        filled += take;
    }
    out
}

pub fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Lowercases and trims an email address.
pub fn norm_email(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Escapes LIKE wildcards so user text is matched literally.
pub fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip() {
        let data = b"perampa\x00\xff";
        assert_eq!(b64_decode(&b64(data)).unwrap(), data);
        assert_eq!(b64url_decode(&b64url(data)).unwrap(), data);
    }

    #[test]
    fn random_bytes_have_requested_length_and_differ() {
        let a: [u8; 40] = random_bytes();
        let b: [u8; 40] = random_bytes();
        assert_eq!(a.len(), 40);
        assert_ne!(a, b);
    }

    #[test]
    fn emails_are_normalised() {
        assert_eq!(norm_email("  Ion@Example.RO "), "ion@example.ro");
    }

    #[test]
    fn like_wildcards_are_escaped() {
        assert_eq!(escape_like("50%_a"), "50\\%\\_a");
    }
}
