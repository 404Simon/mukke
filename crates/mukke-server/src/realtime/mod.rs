use axum::extract::WebSocketUpgrade;
use axum::response::Response;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::Viewer;
use crate::error::ApiError;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(connect))
}

#[utoipa::path(
    get,
    path = "/ws",
    responses((status = 101, description = "WebSocket upgrade")),
    tag = "realtime"
)]
async fn connect(_viewer: Viewer, _upgrade: WebSocketUpgrade) -> Result<Response, ApiError> {
    Err(ApiError::NotImplemented)
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
