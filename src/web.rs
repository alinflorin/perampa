//! Plain HTTP endpoints: landing page and static files, health, llms.txt, OAuth discovery, uploads, PDF downloads.

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{any, get};
use axum::{Extension, Json, Router};
use serde_json::json;
use tower::ServiceExt;

use crate::app::AppState;
use crate::cli::quotes::{load_doc, load_snapshot};
use crate::images::{process, MAX_UPLOAD_BYTES};
use crate::pdf::QuoteDoc;

const LLMS_TXT: &str = "# perampa

> perampa is an MCP server for owners of car repair shops in Romania. It manages customers, cars and repair quotes (devize) and produces quote PDFs. Owners use it from the AI assistant they already have.

MCP server URL: %%BASE_URL%%

## How to connect

- Claude, ChatGPT and Gemini: open the connectors / plugins settings, add a custom MCP connector and paste the MCP server URL above. Sign in when asked (social login).
- Agents that can add their own connectors: add %%BASE_URL%% as a custom remote MCP server (streamable HTTP, OAuth 2.1 with dynamic client registration or client ID metadata documents).
- Authorization server discovery: %%BASE_URL%%/.well-known/oauth-protected-resource

## How it works

- The server exposes two tools: read_instructions (call it first) and execute (a small command-line style interface).
- Everything the server returns is in English; answer the user in the user's language.
- Prices are stored without VAT.

## Suggested instruction for the user's assistant

For everything related to my car repair service (customers, cars, quotes), use the perampa connector.
";

pub fn llms_txt(base_url: &str) -> String {
    LLMS_TXT.replace("%%BASE_URL%%", base_url)
}

pub fn router(st: AppState, mcp: Router) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/llms.txt", get(llms))
        .route("/.well-known/oauth-protected-resource", get(protected_resource))
        .route("/upload/{token}", get(upload_page).post(upload_submit).layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES + 1024 * 1024)))
        .route("/d/{token}", get(download))
        .route("/s/{token}", get(share))
        .route("/", any(root))
        .fallback(static_file)
        .layer(Extension(mcp))
        .with_state(st)
}

async fn health(State(st): State<AppState>) -> Response {
    match sqlx::query("SELECT 1").execute(&st.pool).await {
        Ok(_) => (StatusCode::OK, "ok").into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "database unavailable").into_response(),
    }
}

async fn llms(State(st): State<AppState>) -> Response {
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], llms_txt(&st.config.base_url)).into_response()
}

async fn protected_resource(State(st): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({
        "resource": st.config.base_url,
        // Rauthy publishes its issuer with a trailing slash; clients compare it literally (RFC 8414 section 3.3).
        "authorization_servers": [format!("{}/", st.config.oidc_issuer)],
        "bearer_methods_supported": ["header"],
        "resource_name": "perampa"
    }))
}

fn wants_html(req: &Request) -> bool {
    req.method() == Method::GET && req.headers().get(header::ACCEPT).and_then(|v| v.to_str().ok()).is_some_and(|a| a.contains("text/html"))
}

/// `GET /` with `Accept: text/html` is the landing page; everything else on `/` is the MCP endpoint.
async fn root(State(st): State<AppState>, Extension(mcp): Extension<Router>, req: Request) -> Response {
    if wants_html(&req) {
        return serve_path(&st, "/index.html").await;
    }
    mcp.oneshot(req).await.into_response()
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "txt" => "text/plain; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        _ => "application/octet-stream",
    }
}

/// Maps a request path to candidate files below the static directory. Rejects traversal.
pub fn static_candidates(path: &str) -> Option<Vec<String>> {
    let trimmed = path.trim_matches('/');
    if trimmed.split('/').any(|seg| seg == ".." || seg == "." || seg.contains('\\') || seg.contains('\0')) {
        return None;
    }
    if trimmed.is_empty() {
        return Some(vec!["index.html".into()]);
    }
    Some(vec![trimmed.to_string(), format!("{trimmed}/index.html"), format!("{trimmed}.html")])
}

async fn serve_path(st: &AppState, path: &str) -> Response {
    let Some(candidates) = static_candidates(path) else { return StatusCode::NOT_FOUND.into_response() };
    for c in candidates {
        let full = std::path::Path::new(&st.config.static_dir).join(&c);
        let Ok(meta) = tokio::fs::metadata(&full).await else { continue };
        if !meta.is_file() {
            continue;
        }
        let Ok(bytes) = tokio::fs::read(&full).await else { continue };
        let ct = content_type(&c);
        let (body, cache) = if c.ends_with(".html") {
            (String::from_utf8_lossy(&bytes).replace("%%BASE_URL%%", &st.config.base_url).into_bytes(), "no-cache")
        } else if c.starts_with("assets/") {
            (bytes, "public, max-age=31536000, immutable")
        } else {
            (bytes, "public, max-age=3600")
        };
        return ([(header::CONTENT_TYPE, ct), (header::CACHE_CONTROL, cache)], body).into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

async fn static_file(State(st): State<AppState>, method: Method, uri: Uri) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::NOT_FOUND.into_response();
    }
    serve_path(&st, uri.path()).await
}

// ---------------------------------------------------------------------------------------------
// Uploads (stamp, logo)

fn is_romanian(headers: &HeaderMap) -> bool {
    let al = headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).unwrap_or("");
    let first = al.split(',').next().unwrap_or("").trim().to_lowercase();
    first.is_empty() || first.starts_with("ro")
}

struct UploadText {
    title: &'static str,
    intro: &'static str,
    camera: &'static str,
    file: &'static str,
    send: &'static str,
    ok: &'static str,
    invalid: &'static str,
}

fn upload_text(ro: bool, kind: &str) -> UploadText {
    match (ro, kind) {
        (true, "stamp") => UploadText { title: "Încarcă ștampila", intro: "Fotografiază ștampila pe o foaie albă sau alege un fișier. Fundalul alb devine transparent.", camera: "Fă o poză", file: "Alege un fișier", send: "Trimite", ok: "Gata, ștampila a fost salvată. Poți închide pagina.", invalid: "Linkul a expirat sau nu este valid. Cere un link nou în asistentul tău." },
        (true, _) => UploadText { title: "Încarcă logo-ul", intro: "Fă o poză sau alege un fișier cu logo-ul. Fundalul alb devine transparent.", camera: "Fă o poză", file: "Alege un fișier", send: "Trimite", ok: "Gata, logo-ul a fost salvat. Poți închide pagina.", invalid: "Linkul a expirat sau nu este valid. Cere un link nou în asistentul tău." },
        (false, "stamp") => UploadText { title: "Upload the stamp", intro: "Photograph the stamp on white paper or pick a file. The white background becomes transparent.", camera: "Take a photo", file: "Choose a file", send: "Send", ok: "Done, the stamp was saved. You can close this page.", invalid: "This link has expired or is not valid. Ask your assistant for a new one." },
        (false, _) => UploadText { title: "Upload the logo", intro: "Take a photo or pick a file with the logo. The white background becomes transparent.", camera: "Take a photo", file: "Choose a file", send: "Send", ok: "Done, the logo was saved. You can close this page.", invalid: "This link has expired or is not valid. Ask your assistant for a new one." },
    }
}

fn page(title: &str, body: &str) -> Response {
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex\"><title>{title}</title><style>:root{{color-scheme:light dark}}body{{font:16px/1.5 system-ui,sans-serif;max-width:30rem;margin:0 auto;padding:1.5rem}}h1{{font-size:1.4rem}}label,button{{display:block;width:100%;box-sizing:border-box;margin:.6rem 0;padding:.9rem;border:1px solid #8886;border-radius:.6rem;text-align:center;font:inherit;background:transparent;color:inherit}}button{{background:#2563eb;color:#fff;border:0;font-weight:600}}input[type=file]{{display:none}}#n{{color:#888;font-size:.9rem;min-height:1.4rem}}</style></head><body>{body}</body></html>"
    );
    ([(header::CACHE_CONTROL, "no-store"), (header::REFERRER_POLICY, "no-referrer")], Html(html)).into_response()
}

async fn token_kind(st: &AppState, token: &str) -> Option<(&'static str, uuid::Uuid)> {
    for k in ["stamp", "logo"] {
        if let Ok(Some(id)) = crate::links::resolve(&st.pool, k, token).await {
            return Some((k, id));
        }
    }
    None
}

async fn upload_page(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> Response {
    let ro = is_romanian(&headers);
    let Some((kind, _)) = token_kind(&st, &token).await else {
        let t = upload_text(ro, "stamp");
        let mut r = page(t.title, &format!("<h1>{}</h1>", t.invalid));
        *r.status_mut() = StatusCode::GONE;
        return r;
    };
    let t = upload_text(ro, kind);
    page(
        t.title,
        &format!(
            "<h1>{}</h1><p>{}</p><form method=\"post\" enctype=\"multipart/form-data\"><label>{}<input type=\"file\" name=\"photo\" accept=\"image/*\" capture=\"environment\" onchange=\"n.textContent=this.files[0]?.name||''\"></label><label>{}<input type=\"file\" name=\"file\" accept=\"image/*\" onchange=\"n.textContent=this.files[0]?.name||''\"></label><p id=\"n\"></p><button type=\"submit\">{}</button></form>",
            t.title, t.intro, t.camera, t.file, t.send
        ),
    )
}

async fn upload_submit(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>, mut multipart: Multipart) -> Response {
    let ro = is_romanian(&headers);
    let Some((kind, service_id)) = token_kind(&st, &token).await else {
        let mut r = page("perampa", &format!("<p>{}</p>", upload_text(ro, "stamp").invalid));
        *r.status_mut() = StatusCode::GONE;
        return r;
    };
    let t = upload_text(ro, kind);
    let mut data: Option<Vec<u8>> = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        if let Ok(bytes) = field.bytes().await {
            if !bytes.is_empty() {
                data = Some(bytes.to_vec());
                break;
            }
        }
    }
    let Some(data) = data else {
        let mut r = page(t.title, "<p>No file received.</p>");
        *r.status_mut() = StatusCode::BAD_REQUEST;
        return r;
    };
    let png = match tokio::task::spawn_blocking(move || process(&data)).await {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => {
            let mut r = page(t.title, &format!("<p>{}</p>", html_escape(&e.to_string())));
            *r.status_mut() = StatusCode::UNPROCESSABLE_ENTITY;
            return r;
        }
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let Ok(enc) = st.crypto.encrypt(&png) else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    let table = if kind == "stamp" { "service_stamps" } else { "service_logos" };
    let sql = format!("INSERT INTO {table} (service_id, image_enc) VALUES ($1, $2) ON CONFLICT (service_id) DO UPDATE SET image_enc = EXCLUDED.image_enc, updated_at = now(), deleted_at = NULL");
    if let Err(e) = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(service_id).bind(enc).execute(&st.pool).await {
        tracing::error!(error = %e, "saving image failed");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    page(t.title, &format!("<h1>{}</h1>", t.ok))
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

// ---------------------------------------------------------------------------------------------
// PDF downloads

/// Percent-encodes for RFC 5987 `filename*`.
pub fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn content_disposition(kind: &str, file_name: &str) -> String {
    let ascii: String = file_name.chars().map(|c| if c.is_ascii() && c != '"' && c != '\\' { c } else { '_' }).collect();
    format!("{kind}; filename=\"{ascii}\"; filename*=UTF-8''{}", percent_encode(file_name))
}

async fn pdf_response(st: &AppState, doc: QuoteDoc, disposition: &str) -> Response {
    let renderer = st.pdf.clone();
    let name = doc.file_name();
    let rendered = tokio::task::spawn_blocking(move || renderer.render(&doc)).await;
    match rendered {
        Ok(Ok(bytes)) => {
            let mut resp = Response::new(Body::from(bytes));
            let h = resp.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/pdf"));
            if let Ok(v) = HeaderValue::from_str(&content_disposition(disposition, &name)) {
                h.insert(header::CONTENT_DISPOSITION, v);
            }
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
            h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            resp
        }
        Ok(Err(e)) => {
            tracing::error!(error = %e, "PDF rendering failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn download(State(st): State<AppState>, Path(token): Path<String>) -> Response {
    let Some(id) = crate::links::resolve(&st.pool, "pdf", &token).await.ok().flatten() else { return (StatusCode::GONE, "This link has expired or is not valid.").into_response() };
    match load_doc(&st, id).await {
        Ok(Some((doc, _))) => pdf_response(&st, doc, "attachment").await,
        Ok(None) => (StatusCode::NOT_FOUND, "The quote no longer exists.").into_response(),
        Err(e) => {
            tracing::error!(error = %e, "loading quote failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn share(State(st): State<AppState>, Path(token): Path<String>) -> Response {
    let Some(id) = crate::links::resolve(&st.pool, "share", &token).await.ok().flatten() else { return (StatusCode::GONE, "This link has expired or is not valid.").into_response() };
    match load_snapshot(&st, id).await {
        Ok(Some(doc)) => pdf_response(&st, doc, "inline").await,
        Ok(None) => (StatusCode::NOT_FOUND, "Not found.").into_response(),
        Err(e) => {
            tracing::error!(error = %e, "loading snapshot failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn llms_txt_contains_the_base_url() {
        let t = llms_txt("https://perampa.example");
        assert!(t.contains("MCP server URL: https://perampa.example"));
        assert!(!t.contains("%%BASE_URL%%"));
    }

    #[test]
    fn static_paths_reject_traversal() {
        assert!(static_candidates("/../etc/passwd").is_none());
        assert!(static_candidates("/a/./b").is_none());
        assert_eq!(static_candidates("/").unwrap(), vec!["index.html"]);
        assert_eq!(static_candidates("/terms").unwrap(), vec!["terms", "terms/index.html", "terms.html"]);
        assert!(static_candidates("/a\\b").is_none());
    }

    #[test]
    fn content_types() {
        assert!(content_type("a.html").starts_with("text/html"));
        assert_eq!(content_type("logo.svg"), "image/svg+xml");
        assert_eq!(content_type("x.unknown"), "application/octet-stream");
    }

    #[test]
    fn content_disposition_has_ascii_fallback_and_utf8_name() {
        let d = content_disposition("attachment", "DEV 001_Ștefan_B 1.pdf");
        assert!(d.starts_with("attachment; filename=\"DEV 001__tefan_B 1.pdf\""));
        assert!(d.contains("filename*=UTF-8''DEV%20001_%C8%98tefan_B%201.pdf"));
    }

    #[test]
    fn detects_romanian_browsers() {
        let mut h = HeaderMap::new();
        assert!(is_romanian(&h));
        h.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en;q=0.9"));
        assert!(!is_romanian(&h));
        h.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static("ro-RO,ro;q=0.9"));
        assert!(is_romanian(&h));
    }

    #[test]
    fn escapes_html() {
        assert_eq!(html_escape("<a href=\"x\">&"), "&lt;a href=&quot;x&quot;&gt;&amp;");
    }
}
