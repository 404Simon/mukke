use axum::Json;
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::StatusCode;
use mukke_api::catalog::{AlbumDetail, ArtistDetail, EternalAnalysis, Lyrics, SearchResult};
use mukke_api::entities::Track;
use utoipa_axum::router::{OpenApiRouter, UtoipaMethodRouterExt};
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::{UserAuth, Viewer};
use crate::error::ApiError;
use crate::id::Id;

pub mod search;

const ETERNAL_LIMIT: usize = 8 * 1024 * 1024;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_track))
        .routes(routes!(get_album))
        .routes(routes!(get_artist))
        .routes(routes!(search))
        .routes(routes!(get_lyrics))
        .routes(
            routes!(get_eternal, put_eternal)
                .map(|m| m.layer(axum::extract::DefaultBodyLimit::max(ETERNAL_LIMIT))),
        )
}

#[utoipa::path(
    get,
    path = "/tracks/{id}",
    params(("id" = Id, Path)),
    responses((status = 200, body = Track)),
    tag = "catalog"
)]
async fn get_track(_viewer: Viewer, _id: Path<Id>) -> Result<Json<Track>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/albums/{id}",
    params(("id" = Id, Path)),
    responses((status = 200, body = AlbumDetail)),
    tag = "catalog"
)]
async fn get_album(_viewer: Viewer, _id: Path<Id>) -> Result<Json<AlbumDetail>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/artists/{id}",
    params(("id" = Id, Path)),
    responses((status = 200, body = ArtistDetail)),
    tag = "catalog"
)]
async fn get_artist(_viewer: Viewer, _id: Path<Id>) -> Result<Json<ArtistDetail>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/search",
    params(("q" = String, Query), ("limit" = Option<u32>, Query)),
    responses((status = 200, body = SearchResult)),
    tag = "catalog"
)]
async fn search(_viewer: Viewer) -> Result<Json<SearchResult>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/tracks/{id}/lyrics",
    params(("id" = Id, Path)),
    responses((status = 200, body = Lyrics), (status = 404)),
    tag = "catalog"
)]
async fn get_lyrics(_viewer: Viewer, _id: Path<Id>) -> Result<Json<Lyrics>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/eternal/{contentHash}",
    params(("contentHash" = String, Path), ("key" = String, Query)),
    responses((status = 200, body = EternalAnalysis), (status = 404)),
    tag = "catalog"
)]
async fn get_eternal(_viewer: Viewer) -> Result<Json<EternalAnalysis>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    put,
    path = "/eternal/{contentHash}",
    params(("contentHash" = String, Path), ("key" = String, Query)),
    request_body = EternalAnalysis,
    responses((status = 204)),
    tag = "catalog"
)]
async fn put_eternal(_auth: UserAuth, _body: Bytes) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
