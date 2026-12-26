use auto_dj::Profile;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use mukke_api::Id;
use mukke_api::similar::TrackIds;

use super::eternal::Analysis;
use super::{MediaManager, Source, file, manager};
use crate::app::AppState;
use crate::auth::extract::Viewer;
use crate::error::ApiError;

const MOST_SONGS: usize = 200;

#[utoipa::path(
    get,
    path = "/media/tracks/{id}/mix",
    params(("id" = Id, Path)),
    responses((status = 200, description = "What a DJ needs to know about a track", body = Profile), (status = 400), (status = 404)),
    tag = "media"
)]
pub(super) async fn profile(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let source = Source::find(&state, id).await?;
    source.require_analysable()?;
    let manager = manager(&state);
    let analysis = Analysis::new(&manager, &source.hash, None);
    analysis
        .ensure(&manager, &source.path, &analysis.mix)
        .await?;
    file::serve(
        &analysis.mix,
        "application/json",
        &format!("\"mix-{}-{}\"", auto_dj::VERSION, analysis.name),
        None,
        &headers,
    )
    .await
}

#[utoipa::path(
    post,
    path = "/mix/order",
    request_body = TrackIds,
    responses((status = 200, description = "The same tracks after the first one, ordered so that neighbours mix well", body = TrackIds), (status = 400), (status = 404)),
    tag = "media"
)]
pub(super) async fn order(
    _viewer: Viewer,
    State(state): State<AppState>,
    Json(request): Json<TrackIds>,
) -> Result<Json<TrackIds>, ApiError> {
    if request.track_ids.len() > MOST_SONGS {
        return Err(ApiError::bad_request("Too many tracks to order"));
    }
    let manager = manager(&state);
    let mut songs = Vec::with_capacity(request.track_ids.len());
    for id in &request.track_ids {
        let source = Source::find(&state, *id).await?;
        songs.push(known_profile(&manager, &source).await);
    }
    Ok(Json(TrackIds {
        track_ids: auto_dj::order(&songs)
            .into_iter()
            .map(|index| request.track_ids[index])
            .collect(),
    }))
}

async fn known_profile(manager: &MediaManager, source: &Source) -> Option<Profile> {
    let path = Analysis::new(manager, &source.hash, None).mix;
    let json = tokio::fs::read(path).await.ok()?;
    serde_json::from_slice(&json).ok()
}
