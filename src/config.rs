//! Runtime configuration, read from environment variables.

use anyhow::{anyhow, Context, Result};

use crate::util::b64_decode;

#[derive(Clone, Debug)]
pub struct Config {
    pub base_url: String,
    pub database_url: String,
    pub oidc_issuer: String,
    /// Optional in-cluster JWKS URL (for example http://rauthy:8080/auth/v1/oidc/certs) used instead of discovery.
    pub oidc_jwks_url: Option<String>,
    pub signing_key: Vec<u8>,
    pub encryption_key: Vec<u8>,
    pub static_dir: String,
    pub port: u16,
}

fn var(name: &str) -> Result<String> {
    std::env::var(name).map_err(|_| anyhow!("missing environment variable {name}"))
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            base_url: var("PERAMPA_BASE_URL")?.trim_end_matches('/').to_string(),
            database_url: var("DATABASE_URL")?,
            oidc_issuer: var("OIDC_ISSUER")?.trim_end_matches('/').to_string(),
            oidc_jwks_url: std::env::var("OIDC_JWKS_URL").ok().filter(|s| !s.trim().is_empty()),
            signing_key: b64_decode(&var("SIGNING_KEY")?).context("SIGNING_KEY must be base64")?,
            encryption_key: b64_decode(&var("ENCRYPTION_KEY")?).context("ENCRYPTION_KEY must be base64")?,
            static_dir: std::env::var("STATIC_DIR").unwrap_or_else(|_| "/app/static".into()),
            port: std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080),
        })
    }

    /// Host (and port) part of the base URL, used for the MCP Host header allow-list.
    pub fn host(&self) -> String {
        self.base_url.split("://").nth(1).unwrap_or(&self.base_url).split('/').next().unwrap_or("").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_is_extracted_from_base_url() {
        let mut c = Config {
            base_url: "https://perampa.alin.qoffice.ro".into(),
            database_url: String::new(),
            oidc_issuer: String::new(),
            oidc_jwks_url: None,
            signing_key: vec![],
            encryption_key: vec![],
            static_dir: String::new(),
            port: 8080,
        };
        assert_eq!(c.host(), "perampa.alin.qoffice.ro");
        c.base_url = "http://localhost:8080".into();
        assert_eq!(c.host(), "localhost:8080");
    }
}
