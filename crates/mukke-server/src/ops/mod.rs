use axum::Json;
use axum::response::Response;
use mukke_api::ops::VersionInfo;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::error::ApiError;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(healthz))
        .routes(routes!(metrics))
        .routes(routes!(version))
}

#[utoipa::path(
    get,
    path = "/healthz",
    responses((status = 200, description = "ok", body = String, content_type = "text/plain", example = json!("ok"))),
    tag = "ops"
)]
async fn healthz() -> Result<&'static str, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/metrics",
    responses((status = 200, description = "Prometheus metrics", body = String, content_type = "text/plain", example = json!("# mukke\n"))),
    tag = "ops"
)]
async fn metrics() -> Result<Response, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/version",
    responses((status = 200, body = VersionInfo)),
    tag = "ops"
)]
async fn version() -> Result<Json<VersionInfo>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
