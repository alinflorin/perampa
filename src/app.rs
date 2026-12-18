//! Shared application state.

use std::sync::Arc;

use sqlx::PgPool;

use crate::auth::Authenticator;
use crate::config::Config;
use crate::crypto::Crypto;
use crate::pdf::PdfRenderer;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub crypto: Arc<Crypto>,
    pub pdf: Arc<PdfRenderer>,
    pub auth: Arc<Authenticator>,
}
