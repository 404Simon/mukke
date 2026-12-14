use axum::Json;
use axum::extract::Path;
use axum::http::StatusCode;
use mukke_api::entities::{Like, LikeKind, Playlist, PlaylistItem};
use mukke_api::playlists::{
    AddPlaylistItems, CreatePlaylist, HistoryPage, MovePlaylistItems, PlayReport,
    RemovePlaylistItems, TopStat, UpdatePlaylist,
};
use sqlx::SqliteConnection;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::UserAuth;
use crate::error::ApiError;
use crate::id::Id;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_playlist))
        .routes(routes!(update_playlist, delete_playlist))
        .routes(routes!(add_items))
        .routes(routes!(move_items))
        .routes(routes!(remove_items))
        .routes(routes!(put_like, delete_like))
        .routes(routes!(report_play))
        .routes(routes!(history))
        .routes(routes!(top_stats))
}

#[utoipa::path(
    post,
    path = "/playlists",
    request_body = CreatePlaylist,
    responses((status = 200, body = Playlist)),
    tag = "playlists"
)]
async fn create_playlist(
    _auth: UserAuth,
    _body: Json<CreatePlaylist>,
) -> Result<Json<Playlist>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    patch,
    path = "/playlists/{id}",
    params(("id" = Id, Path)),
    request_body = UpdatePlaylist,
    responses((status = 200, body = Playlist)),
    tag = "playlists"
)]
async fn update_playlist(
    _auth: UserAuth,
    _id: Path<Id>,
    _body: Json<UpdatePlaylist>,
) -> Result<Json<Playlist>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    delete,
    path = "/playlists/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "playlists"
)]
async fn delete_playlist(_auth: UserAuth, _id: Path<Id>) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/playlists/{id}/items",
    params(("id" = Id, Path)),
    request_body = AddPlaylistItems,
    responses((status = 200, body = Vec<PlaylistItem>)),
    tag = "playlists"
)]
async fn add_items(
    _auth: UserAuth,
    _id: Path<Id>,
    _body: Json<AddPlaylistItems>,
) -> Result<Json<Vec<PlaylistItem>>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/playlists/{id}/items/move",
    params(("id" = Id, Path)),
    request_body = MovePlaylistItems,
    responses((status = 200, body = Vec<PlaylistItem>)),
    tag = "playlists"
)]
async fn move_items(
    _auth: UserAuth,
    _id: Path<Id>,
    _body: Json<MovePlaylistItems>,
) -> Result<Json<Vec<PlaylistItem>>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/playlists/{id}/items/remove",
    params(("id" = Id, Path)),
    request_body = RemovePlaylistItems,
    responses((status = 204)),
    tag = "playlists"
)]
async fn remove_items(
    _auth: UserAuth,
    _id: Path<Id>,
    _body: Json<RemovePlaylistItems>,
) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    put,
    path = "/likes/{kind}/{itemId}",
    params(("kind" = LikeKind, Path), ("itemId" = Id, Path)),
    responses((status = 200, body = Like)),
    tag = "playlists"
)]
async fn put_like(_auth: UserAuth, _path: Path<(LikeKind, Id)>) -> Result<Json<Like>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    delete,
    path = "/likes/{kind}/{itemId}",
    params(("kind" = LikeKind, Path), ("itemId" = Id, Path)),
    responses((status = 204)),
    tag = "playlists"
)]
async fn delete_like(_auth: UserAuth, _path: Path<(LikeKind, Id)>) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    post,
    path = "/plays",
    request_body = PlayReport,
    responses((status = 204)),
    tag = "playlists"
)]
async fn report_play(_auth: UserAuth, _body: Json<PlayReport>) -> Result<StatusCode, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/history",
    params(("before" = Option<i64>, Query), ("limit" = Option<u32>, Query)),
    responses((status = 200, body = HistoryPage)),
    tag = "playlists"
)]
async fn history(_auth: UserAuth) -> Result<Json<HistoryPage>, ApiError> {
    Err(ApiError::NotImplemented)
}

#[utoipa::path(
    get,
    path = "/stats/top",
    params(
        ("kind" = mukke_api::playlists::TopKind, Query),
        ("range" = mukke_api::playlists::StatsRange, Query),
        ("limit" = Option<u32>, Query)
    ),
    responses((status = 200, body = Vec<TopStat>)),
    tag = "playlists"
)]
async fn top_stats(_auth: UserAuth) -> Result<Json<Vec<TopStat>>, ApiError> {
    Err(ApiError::NotImplemented)
}

/// Append tracks to a playlist, owned by S6 and used by S8.
#[allow(clippy::unused_async)]
pub async fn append_tracks(
    _tx: &mut SqliteConnection,
    _user_id: Id,
    _playlist_id: Id,
    _track_ids: &[Id],
) -> Result<Vec<PlaylistItem>, sqlx::Error> {
    todo!()
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
