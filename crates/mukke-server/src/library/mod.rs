use std::path::Path;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use mukke_api::library::{ScanRequest, ScanStatus};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::AdminAuth;
use crate::error::ApiError;
use crate::id::Id;

pub mod artwork;
pub mod hash;
pub mod layout;
pub mod matching;
pub mod probe;
pub mod scan;
pub mod watcher;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(scan_now, scan_status))
        .routes(routes!(delete_track))
}

#[utoipa::path(
    post,
    path = "/admin/scan",
    request_body = ScanRequest,
    responses((status = 202, body = ScanStatus)),
    tag = "library"
)]
async fn scan_now(
    State(state): State<AppState>,
    _admin: AdminAuth,
    body: Json<ScanRequest>,
) -> Result<(StatusCode, Json<ScanStatus>), ApiError> {
    let status = scan::request_scan(&state, body.full.unwrap_or(false)).await;
    Ok((StatusCode::ACCEPTED, Json(status)))
}

#[utoipa::path(
    get,
    path = "/admin/scan",
    responses((status = 200, body = ScanStatus)),
    tag = "library"
)]
async fn scan_status(
    State(state): State<AppState>,
    _admin: AdminAuth,
) -> Result<Json<ScanStatus>, ApiError> {
    Ok(Json(scan::status(&state).await))
}

#[utoipa::path(
    delete,
    path = "/tracks/{id}",
    params(("id" = Id, Path)),
    responses((status = 204), (status = 404)),
    tag = "library"
)]
async fn delete_track(
    State(state): State<AppState>,
    _admin: AdminAuth,
    AxumPath(id): AxumPath<Id>,
) -> Result<StatusCode, ApiError> {
    if scan::remove_track(&state, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::not_found("Track not found"))
    }
}

#[allow(clippy::unused_async)]
pub async fn import_file(state: &AppState, path: &Path) -> anyhow::Result<Id> {
    scan::import_file(state, path).await
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    scan::start(state).await
}
