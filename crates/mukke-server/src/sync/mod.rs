use axum::Json;
use mukke_api::sync::{Change, SyncResponse};
use sqlx::SqlitePool;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::Viewer;
use crate::error::ApiError;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(sync))
}

#[utoipa::path(
    get,
    path = "/sync",
    params(("since" = i64, Query), ("limit" = Option<i64>, Query)),
    responses((status = 200, body = SyncResponse)),
    tag = "sync"
)]
async fn sync(_viewer: Viewer) -> Result<Json<SyncResponse>, ApiError> {
    Err(ApiError::NotImplemented)
}

/// Load the current data of changed entities, owned by S5.
#[allow(clippy::unused_async)]
pub async fn load_entities(
    _db: &SqlitePool,
    _entity: &str,
    _ids: &[String],
) -> Result<Vec<Change>, sqlx::Error> {
    todo!()
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
