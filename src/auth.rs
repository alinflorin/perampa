//! OAuth resource-server side: validates Rauthy access tokens (JWT, JWKS) and resolves the caller's verified email.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{decode, decode_header, DecodingKey, Validation};
use serde::Deserialize;
use tokio::sync::{Mutex, OnceCell, RwLock};

use crate::util::norm_email;

#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub sub: String,
    /// Lower-cased, verified email address.
    pub email: String,
}

#[derive(Debug, Deserialize)]
struct Claims {
    sub: String,
    email: Option<String>,
    email_verified: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct Discovery {
    jwks_uri: String,
    userinfo_endpoint: Option<String>,
}

#[derive(Debug)]
pub enum AuthError {
    Unauthorized(String),
    Forbidden(String),
}

pub struct Authenticator {
    issuer: String,
    /// In-cluster JWKS URL; when set, keys and userinfo are fetched from there instead of the discovery document.
    internal_jwks_url: Option<String>,
    http: reqwest::Client,
    discovery: OnceCell<Discovery>,
    jwks: RwLock<Option<JwkSet>>,
    userinfo_cache: Mutex<HashMap<String, (Instant, Identity)>>,
}

/// Derives the in-cluster userinfo URL from the in-cluster JWKS URL (`.../oidc/certs` becomes `.../oidc/userinfo`).
fn userinfo_from_jwks_url(jwks: Option<&str>) -> Option<String> {
    jwks?.strip_suffix("/oidc/certs").map(|base| format!("{base}/oidc/userinfo"))
}

/// Extracts the token from an `Authorization: Bearer ...` header value.
pub fn bearer_token(header_value: &str) -> Option<&str> {
    let (scheme, token) = header_value.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim())
}

/// Builds an identity from claims, requiring a verified email.
fn identity_from_parts(sub: &str, email: Option<&str>, verified: Option<bool>) -> Result<Identity, AuthError> {
    match (email, verified) {
        (Some(e), Some(true)) if !e.trim().is_empty() => Ok(Identity { sub: sub.to_string(), email: norm_email(e) }),
        (Some(_), _) => Err(AuthError::Forbidden("the email address of this account is not verified".into())),
        (None, _) => Err(AuthError::Forbidden("the access token carries no email address".into())),
    }
}

impl Authenticator {
    pub fn new(issuer: &str, internal_jwks_url: Option<String>) -> Self {
        Self {
            issuer: issuer.trim_end_matches('/').to_string(),
            internal_jwks_url,
            http: reqwest::Client::builder().timeout(Duration::from_secs(10)).build().expect("http client"),
            discovery: OnceCell::new(),
            jwks: RwLock::new(None),
            userinfo_cache: Mutex::new(HashMap::new()),
        }
    }

    async fn discovery(&self) -> Result<&Discovery> {
        self.discovery
            .get_or_try_init(|| async {
                let url = format!("{}/.well-known/openid-configuration", self.issuer);
                Ok::<_, anyhow::Error>(self.http.get(url).send().await?.error_for_status()?.json::<Discovery>().await?)
            })
            .await
    }

    async fn refresh_jwks(&self) -> Result<()> {
        let uri = match &self.internal_jwks_url {
            Some(u) => u.clone(),
            None => self.discovery().await?.jwks_uri.clone(),
        };
        let set: JwkSet = self.http.get(uri).send().await?.error_for_status()?.json().await?;
        *self.jwks.write().await = Some(set);
        Ok(())
    }

    async fn find_key(&self, kid: &str) -> Result<DecodingKey> {
        for attempt in 0..2 {
            if attempt == 1 || self.jwks.read().await.is_none() {
                self.refresh_jwks().await?;
            }
            if let Some(set) = self.jwks.read().await.as_ref() {
                if let Some(jwk) = set.find(kid) {
                    return Ok(DecodingKey::from_jwk(jwk)?);
                }
            }
        }
        Err(anyhow!("unknown signing key"))
    }

    async fn userinfo(&self, token: &str) -> Result<Identity, AuthError> {
        if let Some((at, id)) = self.userinfo_cache.lock().await.get(token) {
            if at.elapsed() < Duration::from_secs(300) {
                return Ok(id.clone());
            }
        }
        let endpoint = match userinfo_from_jwks_url(self.internal_jwks_url.as_deref()) {
            Some(e) => e,
            None => self
                .discovery()
                .await
                .map_err(|e| AuthError::Unauthorized(format!("identity provider unavailable: {e}")))?
                .userinfo_endpoint
                .clone()
                .ok_or_else(|| AuthError::Forbidden("the access token carries no email address".into()))?,
        };
        let claims: Claims = self
            .http
            .get(endpoint)
            .bearer_auth(token)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| AuthError::Unauthorized(format!("userinfo request failed: {e}")))?
            .json()
            .await
            .map_err(|e| AuthError::Unauthorized(format!("userinfo response invalid: {e}")))?;
        let id = identity_from_parts(&claims.sub, claims.email.as_deref(), claims.email_verified)?;
        let mut cache = self.userinfo_cache.lock().await;
        cache.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(300));
        cache.insert(token.to_string(), (Instant::now(), id.clone()));
        Ok(id)
    }

    pub async fn authenticate(&self, token: &str) -> Result<Identity, AuthError> {
        let bad = |m: &str| AuthError::Unauthorized(m.to_string());
        let header = decode_header(token).map_err(|_| bad("malformed token"))?;
        let kid = header.kid.clone().ok_or_else(|| bad("token has no key id"))?;
        let key = self.find_key(&kid).await.map_err(|e| AuthError::Unauthorized(e.to_string()))?;
        let mut validation = Validation::new(header.alg);
        // Rauthy puts the issuer in tokens with a trailing slash; accept both spellings.
        let with_slash = format!("{}/", self.issuer);
        validation.set_issuer(&[self.issuer.as_str(), with_slash.as_str()]);
        validation.validate_aud = false;
        let data = decode::<Claims>(token, &key, &validation).map_err(|e| AuthError::Unauthorized(format!("invalid token: {e}")))?;
        let c = data.claims;
        if c.email.is_some() {
            identity_from_parts(&c.sub, c.email.as_deref(), c.email_verified)
        } else {
            self.userinfo(token).await
        }
    }
}

/// Axum middleware: requires a valid bearer token and stores the [`Identity`] in the request extensions.
/// Unauthenticated requests get 401 with the OAuth discovery hint (`resource_metadata`).
pub async fn require_auth(State(st): State<crate::app::AppState>, mut req: Request, next: Next) -> Response {
    let challenge = format!("Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource\"", st.config.base_url);
    let unauthorized = |msg: &str| {
        (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, challenge.clone())], msg.to_string()).into_response()
    };
    let Some(token) = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(bearer_token) else {
        return unauthorized("authentication required");
    };
    match st.auth.authenticate(token).await {
        Ok(id) => {
            req.extensions_mut().insert(id);
            next.run(req).await
        }
        Err(AuthError::Unauthorized(m)) => {
            tracing::warn!(reason = %m, token = %token, "token rejected");
            unauthorized(&m)
        }
        Err(AuthError::Forbidden(m)) => {
            tracing::warn!(reason = %m, token = %token, "token forbidden");
            (StatusCode::FORBIDDEN, m).into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_bearer_tokens() {
        assert_eq!(bearer_token("Bearer abc.def"), Some("abc.def"));
        assert_eq!(bearer_token("bearer abc"), Some("abc"));
        assert_eq!(bearer_token("Basic abc"), None);
        assert_eq!(bearer_token("Bearer "), None);
        assert_eq!(bearer_token("abc"), None);
    }

    #[test]
    fn derives_internal_userinfo_url() {
        assert_eq!(userinfo_from_jwks_url(Some("http://rauthy:8080/auth/v1/oidc/certs")).as_deref(), Some("http://rauthy:8080/auth/v1/oidc/userinfo"));
        assert_eq!(userinfo_from_jwks_url(Some("http://x/keys")), None);
        assert_eq!(userinfo_from_jwks_url(None), None);
    }

    #[test]
    fn requires_a_verified_email() {
        let ok = identity_from_parts("s", Some(" Ion@Mail.RO "), Some(true)).unwrap();
        assert_eq!(ok.email, "ion@mail.ro");
        assert!(matches!(identity_from_parts("s", Some("a@b.ro"), Some(false)), Err(AuthError::Forbidden(_))));
        assert!(matches!(identity_from_parts("s", Some("a@b.ro"), None), Err(AuthError::Forbidden(_))));
        assert!(matches!(identity_from_parts("s", None, Some(true)), Err(AuthError::Forbidden(_))));
        assert!(matches!(identity_from_parts("s", Some(" "), Some(true)), Err(AuthError::Forbidden(_))));
    }
}
