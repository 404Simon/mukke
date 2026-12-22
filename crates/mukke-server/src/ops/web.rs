use axum::Router;
use axum::extract::State;
#[cfg(feature = "embed-web")]
use axum::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY};
use axum::http::{Method, Uri};
use axum::response::{IntoResponse, Response};

use crate::app::AppState;
use crate::error::ApiError;

#[cfg(feature = "embed-web")]
const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; font-src 'self' data:; img-src 'self' data: blob: https://*.googleusercontent.com https://*.ggpht.com https://*.ytimg.com; media-src 'self' blob:; connect-src 'self'; worker-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'self'; form-action 'self'";
#[cfg(feature = "embed-web")]
const IMMUTABLE: &str = "public, max-age=31536000, immutable";

pub fn attach(router: Router<AppState>) -> Router<AppState> {
    router.fallback(fallback)
}

async fn fallback(State(_state): State<AppState>, method: Method, uri: Uri) -> Response {
    let path = uri.path();
    if path == "/api" || path.starts_with("/api/") {
        return ApiError::not_found("Not found").into_response();
    }
    if method != Method::GET && method != Method::HEAD {
        return ApiError::not_found("Not found").into_response();
    }
    #[cfg(feature = "embed-web")]
    {
        serve_web(path, method == Method::HEAD)
    }
    #[cfg(not(feature = "embed-web"))]
    {
        ApiError::not_found("Not found").into_response()
    }
}

#[cfg(feature = "embed-web")]
mod embedded {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "../../apps/web/dist"]
    pub(super) struct Assets;
}

#[cfg(feature = "embed-web")]
fn serve_web(path: &str, head: bool) -> Response {
    let key = path.trim_start_matches('/');
    let key = if key.is_empty() { "index.html" } else { key };
    let (name, asset) = match embedded::Assets::get(key) {
        Some(asset) => (key, asset),
        None => match embedded::Assets::get("index.html") {
            Some(asset) => ("index.html", asset),
            None => return ApiError::not_found("Not found").into_response(),
        },
    };
    let content_type = content_type(name);
    let cache = if name.starts_with("assets/") {
        IMMUTABLE
    } else {
        "no-cache"
    };
    let body = if head {
        axum::body::Body::empty()
    } else {
        axum::body::Body::from(asset.data.into_owned())
    };
    let mut builder = Response::builder()
        .status(200)
        .header(CONTENT_TYPE, content_type)
        .header(CACHE_CONTROL, cache)
        .header("x-content-type-options", "nosniff")
        .header(REFERRER_POLICY, "same-origin");
    if content_type.starts_with("text/html") {
        builder = builder.header(CONTENT_SECURITY_POLICY, CSP);
    }
    builder
        .body(body)
        .unwrap_or_else(|_| ApiError::internal("failed to build asset response").into_response())
}

#[cfg(feature = "embed-web")]
fn content_type(path: &str) -> &'static str {
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    match extension.as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
