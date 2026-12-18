//! perampa: MCP server for Romanian car repair shop owners.

mod app;
mod auth;
mod cli;
mod config;
mod crypto;
mod images;
mod mcp;
mod money;
mod pdf;
mod util;
mod web;

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use axum::middleware::from_fn_with_state;
use axum::Router;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use sqlx::postgres::PgPoolOptions;

use crate::app::AppState;
use crate::config::Config;

async fn connect(url: &str) -> Result<sqlx::PgPool> {
    let mut last = None;
    for attempt in 1..=30 {
        let res = PgPoolOptions::new()
            .max_connections(10)
            .after_connect(|conn, _| {
                Box::pin(async move {
                    sqlx::query("SET TIME ZONE 'UTC'").execute(&mut *conn).await?;
                    Ok(())
                })
            })
            .connect(url)
            .await;
        match res {
            Ok(pool) => return Ok(pool),
            Err(e) => {
                tracing::warn!(attempt, error = %e, "database not ready yet");
                last = Some(e);
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
    Err(last.map(anyhow::Error::from).unwrap_or_else(|| anyhow::anyhow!("database connection failed")))
}

/// Debug logging for the MCP endpoint: one line when a request arrives (all request headers) and one when it completes
/// (status, response headers, duration). TEMPORARY, verbose on purpose (stg debugging); never logs request bodies.
async fn log_mcp_request(req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    let h = req.headers();
    let get = |n: &str| h.get(n).and_then(|v| v.to_str().ok()).unwrap_or("-").to_string();
    let (method, accept, ctype, proto, origin, ua) = (req.method().clone(), get("accept"), get("content-type"), get("mcp-protocol-version"), get("origin"), get("user-agent"));
    let session = h.contains_key("mcp-session-id");
    let started = std::time::Instant::now();
    // Logged before handling: a request that hangs or is cancelled by the client would otherwise leave no trace.
    tracing::info!(%method, uri = %req.uri(), version = ?req.version(), headers = ?req.headers(), "mcp request received");
    let res = next.run(req).await;
    tracing::info!(%method, status = res.status().as_u16(), %accept, content_type = %ctype, protocol = %proto, session, %origin, user_agent = %ua, response_headers = ?res.headers(), response_content_type = %res.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("-"), ms = started.elapsed().as_millis() as u64, "mcp request");
    res
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let config = Arc::new(Config::from_env()?);
    let pool = connect(&config.database_url).await.context("connecting to the database")?;
    sqlx::migrate!("./migrations").run(&pool).await.context("running migrations")?;

    let st = AppState {
        pool,
        crypto: Arc::new(crypto::Crypto::new(&config.encryption_key, &config.signing_key)?),
        pdf: Arc::new(pdf::PdfRenderer::new()),
        auth: Arc::new(auth::Authenticator::new(&config.oidc_issuer, config.oidc_jwks_url.clone())),
        config: config.clone(),
    };

    let mcp_state = st.clone();
    // Stateless: no `Mcp-Session-Id`, no server-side session state. Clients that cache a session id (Gemini) would otherwise
    // get 404 after every restart or deploy and never recover; it also lets the app run with several replicas.
    let mcp_config = StreamableHttpServerConfig::default()
        .with_allowed_hosts([config.host()])
        // No SSE priming event (empty `data:`): some clients (Gemini's Python MCP client) fail to parse it and drop the connection right after `initialize`.
        .with_sse_retry(None)
        .with_legacy_session_mode(false)
        .with_json_response(true);
    let mcp_service = StreamableHttpService::new(move || Ok(mcp::Perampa::new(mcp_state.clone())), Arc::new(NeverSessionManager::default()), mcp_config);
    let mcp_router = Router::new().route_service("/", mcp_service).layer(from_fn_with_state(st.clone(), auth::require_auth)).layer(axum::middleware::from_fn(log_mcp_request));

    let app = web::router(st, mcp_router);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.port)).await?;
    tracing::info!(port = config.port, base_url = %config.base_url, "perampa listening");
    axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await?;
    Ok(())
}
