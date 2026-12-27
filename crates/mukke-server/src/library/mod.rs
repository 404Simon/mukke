use std::path::Path;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use mukke_api::library::{ActivityPeriod, ScanRequest, ScanStatus, StorageUsage, UserStorage};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::{AdminAuth, UserAuth};
use crate::error::ApiError;
use crate::id::Id;
use crate::time::{DAY_MS, now_ms};

mod activity;
pub mod artwork;
pub mod hash;
pub mod layout;
pub mod matching;
pub mod probe;
pub mod scan;
pub mod watcher;

const RECENT_PLAYS_MS: i64 = 30 * DAY_MS;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(scan_now, scan_status))
        .routes(routes!(storage_usage))
        .routes(routes!(own_activity))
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
    get,
    path = "/admin/storage",
    responses((status = 200, body = StorageUsage)),
    tag = "library"
)]
async fn storage_usage(
    State(state): State<AppState>,
    _admin: AdminAuth,
) -> Result<Json<StorageUsage>, ApiError> {
    let bytes =
        sqlx::query_scalar!(r#"SELECT COALESCE(SUM(size), 0) AS "bytes!: i64" FROM tracks"#)
            .fetch_one(&state.db.reader)
            .await?;
    let recent = now_ms() - RECENT_PLAYS_MS;
    let used = sqlx::query!(
        r#"SELECT u.id AS "user_id!: Id", COALESCE(SUM(t.size), 0) AS "bytes!: i64"
           FROM users u
           LEFT JOIN (
             SELECT l.user_id, t.id AS track_id FROM likes l
             JOIN tracks t ON t.id = l.item_id WHERE l.kind = 'track'
             UNION
             SELECT l.user_id, t.id AS track_id FROM likes l
             JOIN tracks t ON t.album_id = l.item_id WHERE l.kind = 'album'
             UNION
             SELECT p.owner_id, i.track_id FROM playlist_items i
             JOIN playlists p ON p.id = i.playlist_id
             UNION
             SELECT user_id, track_id FROM plays WHERE started_at >= ?
           ) used ON used.user_id = u.id
           LEFT JOIN tracks t ON t.id = used.track_id
           GROUP BY u.id"#,
        recent
    )
    .fetch_all(&state.db.reader)
    .await?;
    let mut activity = activity::load(&state, None).await?;
    let users = used
        .into_iter()
        .map(|row| UserStorage {
            user_id: row.user_id,
            bytes: row.bytes,
            activity: activity.remove(&row.user_id).unwrap_or_default(),
        })
        .collect();
    Ok(Json(StorageUsage { bytes, users }))
}

#[utoipa::path(
    get,
    path = "/stats/activity",
    responses((status = 200, body = Vec<ActivityPeriod>)),
    tag = "library"
)]
async fn own_activity(
    State(state): State<AppState>,
    auth: UserAuth,
) -> Result<Json<Vec<ActivityPeriod>>, ApiError> {
    let user_id = auth.0.user_id.ok_or(ApiError::Unauthorized)?;
    let mut activity = activity::load(&state, Some(user_id)).await?;
    Ok(Json(activity.remove(&user_id).unwrap_or_default()))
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
pub async fn import_file(state: &AppState, path: &Path, added_by: Id) -> anyhow::Result<Id> {
    scan::import_file(state, path, added_by).await
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    scan::start(state).await
}
