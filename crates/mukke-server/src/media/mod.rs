use axum::extract::Path;
use axum::response::Response;
use mukke_api::Id;
use mukke_api::media::TranscodeProfile;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::Viewer;
use crate::error::ApiError;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(original))
        .routes(routes!(transcode))
        .routes(routes!(artwork))
}

#[utoipa::path(
    get,
    path = "/media/tracks/{id}/original",
    params(("id" = Id, Path), ("h" = Option<String>, Query)),
    responses((status = 200, description = "Audio bytes", body = Vec<u8>, content_type = "application/octet-stream")),
    tag = "media"
)]
async fn original(_viewer: Viewer, _id: Path<Id>) -> Result<Response, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/media/tracks/{id}/transcode",
    params(("id" = Id, Path), ("profile" = Option<TranscodeProfile>, Query)),
    responses((status = 200, description = "Ogg Opus", body = Vec<u8>, content_type = "audio/ogg")),
    tag = "media"
)]
async fn transcode(_viewer: Viewer, _id: Path<Id>) -> Result<Response, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/media/artwork/{id}",
    params(("id" = Id, Path), ("size" = Option<u32>, Query)),
    responses((status = 200, description = "WebP artwork", body = Vec<u8>, content_type = "image/webp")),
    tag = "media"
)]
async fn artwork(_viewer: Viewer, _id: Path<Id>) -> Result<Response, ApiError> {
    Err(ApiError::NotImplemented)
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
