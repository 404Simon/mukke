use std::path::Path;

use axum::Json;
use mukke_api::library::{ScanRequest, ScanStatus};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::AdminAuth;
use crate::error::ApiError;
use crate::id::Id;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(scan_now, scan_status))
}

#[utoipa::path(
    post,
    path = "/admin/scan",
    request_body = ScanRequest,
    responses((status = 202, body = ScanStatus)),
    tag = "library"
)]
async fn scan_now(
    _admin: AdminAuth,
    _body: Json<ScanRequest>,
) -> Result<Json<ScanStatus>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/admin/scan",
    responses((status = 200, body = ScanStatus)),
    tag = "library"
)]
async fn scan_status(_admin: AdminAuth) -> Result<Json<ScanStatus>, ApiError> {
    Err(ApiError::NotImplemented)
}

/// Import one file into the library, owned by S2 and used by S8.
#[allow(clippy::unused_async)]
pub async fn import_file(_state: &AppState, _path: &Path) -> anyhow::Result<Id> {
    todo!()
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
