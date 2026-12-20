//! Short, opaque temporary links.
//!
//! Every link the server hands out (owner PDF download, stamp/logo upload, customer share) is a
//! 10-character code stored in the `short_links` table together with its kind, the id it points
//! to and its expiry. Codes are short and use an alphabet without look-alike characters, so an
//! agent can copy them to the user without mistakes.

use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::util::random_bytes;

/// Crockford base32 (lowercase): no `i`, `l`, `o`, `u`.
const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
pub const CODE_LEN: usize = 10;

pub fn new_code() -> String {
    let bytes: [u8; CODE_LEN] = random_bytes();
    // 256 is a multiple of 32, so masking keeps the distribution uniform.
    bytes.iter().map(|b| ALPHABET[(b & 31) as usize] as char).collect()
}

/// Canonical form of a code typed or copied by a person: case-insensitive, `i`/`l` read as `1`,
/// `o` as `0`, dashes ignored. Returns `None` when it cannot be a code.
pub fn normalize(code: &str) -> Option<String> {
    let c: String = code
        .trim()
        .chars()
        .filter(|c| *c != '-')
        .map(|c| match c.to_ascii_lowercase() {
            'i' | 'l' => '1',
            'o' => '0',
            other => other,
        })
        .collect();
    (c.len() == CODE_LEN && c.bytes().all(|b| ALPHABET.contains(&b))).then_some(c)
}

/// Creates a link of `kind` pointing to `ref_id`, valid for `ttl`. Returns the code and its expiry.
pub async fn create(pool: &PgPool, kind: &str, ref_id: Uuid, ttl: Duration, created_by: &str) -> Result<(String, DateTime<Utc>), sqlx::Error> {
    let expires = Utc::now() + ttl;
    // Opportunistic cleanup: expired links are useless (not business data, hard delete is fine).
    sqlx::query("DELETE FROM short_links WHERE expires_at < now() - interval '1 day'").execute(pool).await?;
    loop {
        let code = new_code();
        let done = sqlx::query("INSERT INTO short_links (code, kind, ref_id, expires_at, created_by) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (code) DO NOTHING")
            .bind(&code)
            .bind(kind)
            .bind(ref_id)
            .bind(expires)
            .bind(created_by)
            .execute(pool)
            .await?;
        if done.rows_affected() == 1 {
            return Ok((code, expires));
        }
    }
}

/// Resolves a code of the given kind to the id it points to, if it exists and has not expired.
pub async fn resolve(pool: &PgPool, kind: &str, code: &str) -> Result<Option<Uuid>, sqlx::Error> {
    let Some(code) = normalize(code) else { return Ok(None) };
    sqlx::query_scalar("SELECT ref_id FROM short_links WHERE code = $1 AND kind = $2 AND expires_at > now()").bind(code).bind(kind).fetch_optional(pool).await
}

/// Validity requested by the user: `--days` and `--hours` add up; both absent gives the default.
pub fn ttl_from(days: Option<f64>, hours: Option<f64>, default: Duration) -> Result<Duration, String> {
    if days.is_none() && hours.is_none() {
        return Ok(default);
    }
    let secs = days.unwrap_or(0.0) * 86_400.0 + hours.unwrap_or(0.0) * 3_600.0;
    if !secs.is_finite() || secs < 3_600.0 {
        return Err("the link must be valid for at least 1 hour".into());
    }
    if secs > 365.0 * 86_400.0 {
        return Err("the link cannot be valid for more than 365 days".into());
    }
    Ok(Duration::seconds(secs as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_have_fixed_length_and_alphabet() {
        for _ in 0..200 {
            let c = new_code();
            assert_eq!(c.len(), CODE_LEN);
            assert!(c.bytes().all(|b| ALPHABET.contains(&b)), "{c}");
            assert_eq!(normalize(&c).as_deref(), Some(c.as_str()));
        }
        assert_ne!(new_code(), new_code());
    }

    #[test]
    fn normalize_forgives_case_lookalikes_and_dashes() {
        assert_eq!(normalize("K7Q2M9X4TZ").as_deref(), Some("k7q2m9x4tz"));
        assert_eq!(normalize("k7q2-m9x4-tz").as_deref(), Some("k7q2m9x4tz"));
        assert_eq!(normalize("OIl0OIl0OI").as_deref(), Some("0110011001"));
        assert_eq!(normalize(" k7q2m9x4tz ").as_deref(), Some("k7q2m9x4tz"));
    }

    #[test]
    fn normalize_rejects_garbage() {
        assert_eq!(normalize(""), None);
        assert_eq!(normalize("short"), None);
        assert_eq!(normalize("k7q2m9x4tzz"), None);
        assert_eq!(normalize("k7q2m9x4t!"), None);
        assert_eq!(normalize("k7q2m9x4tu"), None, "u is not in the alphabet");
    }

    #[test]
    fn ttl_defaults_adds_and_validates() {
        let d = Duration::days(30);
        assert_eq!(ttl_from(None, None, d).unwrap(), d);
        assert_eq!(ttl_from(Some(7.0), None, d).unwrap(), Duration::days(7));
        assert_eq!(ttl_from(None, Some(48.0), d).unwrap(), Duration::hours(48));
        assert_eq!(ttl_from(Some(1.0), Some(12.0), d).unwrap(), Duration::hours(36));
        assert!(ttl_from(None, Some(0.5), d).is_err());
        assert!(ttl_from(Some(-1.0), None, d).is_err());
        assert!(ttl_from(Some(400.0), None, d).is_err());
        assert!(ttl_from(Some(f64::NAN), None, d).is_err());
    }
}
