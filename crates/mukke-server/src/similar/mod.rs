pub mod analyser;
pub(crate) mod index;
mod radio;
pub(crate) mod random;

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use mukke_api::Id;
use mukke_api::similar::{RadioRequest, SimilarityStatus, TrackIds};
use serde::Deserialize;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::sleep;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::Viewer;
use crate::bus::Event;
use crate::error::ApiError;
use analyser::{Analyser, Embedding, write_floats};
use index::Index;
use random::Random;

const RETRY: Duration = Duration::from_secs(60);
const DEFAULT_LIMIT: usize = 25;
const MAX_LIMIT: usize = 100;
const MAX_SEEDS: usize = 50;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(similarity))
        .routes(routes!(similar))
        .routes(routes!(start_radio))
}

#[expect(clippy::unused_async)]
pub async fn start(state: &AppState) -> anyhow::Result<()> {
    if let Some(url) = &state.config.analyser_url {
        tokio::spawn(analyse_library(state.clone(), Analyser::new(url)));
    }
    Ok(())
}

struct Pending {
    track_id: Id,
    content_hash: Vec<u8>,
    path: PathBuf,
}

async fn analyse_library(state: AppState, analyser: Analyser) {
    let mut events = state.bus.subscribe();
    let mut attempted = HashSet::new();
    loop {
        let model = match analyser.model().await {
            Ok(model) => model,
            Err(error) => {
                tracing::warn!(%error, "the analyser can't be reached");
                sleep(RETRY).await;
                continue;
            }
        };
        events = events.resubscribe();
        while let Some(track) = next_pending(&state, &model, &attempted).await {
            match analyser.embed(&track.path).await {
                Ok(embedding) => {
                    if let Err(error) = store(&state, &track, &embedding).await {
                        tracing::warn!(%error, "storing an embedding failed");
                    }
                }
                Err(error) if analyser.model().await.is_ok() => {
                    tracing::warn!(path = %track.path.display(), %error, "analysis failed");
                }
                Err(_) => break,
            }
            attempted.insert(track.content_hash);
        }
        if analyser.model().await.is_err() {
            continue;
        }
        loop {
            match events.recv().await {
                Ok(Event::Changed { user_id: None, .. }) | Err(RecvError::Lagged(_)) => break,
                Ok(_) => {}
                Err(RecvError::Closed) => return,
            }
        }
    }
}

async fn next_pending(
    state: &AppState,
    model: &str,
    attempted: &HashSet<Vec<u8>>,
) -> Option<Pending> {
    let tracks = sqlx::query!(
        r#"SELECT t.id AS "id!: Id", t.path AS "path!: String",
                  t.content_hash AS "content_hash!: Vec<u8>"
           FROM tracks t
           LEFT JOIN track_embeddings e
             ON e.track_id = t.id AND e.content_hash = t.content_hash AND e.model = ?
           WHERE e.track_id IS NULL ORDER BY t.added_at DESC"#,
        model
    )
    .fetch_all(&state.db.reader)
    .await
    .inspect_err(|error| tracing::warn!(%error, "listing tracks to analyse failed"))
    .ok()?;
    tracks
        .into_iter()
        .find(|track| !attempted.contains(&track.content_hash))
        .map(|track| Pending {
            track_id: track.id,
            content_hash: track.content_hash,
            path: state.paths.music.join(track.path),
        })
}

async fn store(state: &AppState, track: &Pending, embedding: &Embedding) -> anyhow::Result<()> {
    let vector = write_floats(&embedding.vector);
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "INSERT OR REPLACE INTO track_embeddings (track_id, content_hash, model, vector)
         SELECT id, ?, ?, ? FROM tracks WHERE id = ?",
        track.content_hash,
        embedding.model,
        vector,
        track.track_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

#[utoipa::path(
    get,
    path = "/similarity",
    responses((status = 200, body = SimilarityStatus)),
    tag = "similar"
)]
async fn similarity(
    State(state): State<AppState>,
    _viewer: Viewer,
) -> Result<Json<SimilarityStatus>, ApiError> {
    let status = sqlx::query_as!(
        SimilarityStatus,
        r#"SELECT (SELECT COUNT(*) FROM track_embeddings) AS "analysed!: i64",
                  (SELECT COUNT(*) FROM tracks) AS "total!: i64""#
    )
    .fetch_one(&state.db.reader)
    .await?;
    Ok(Json(status))
}

#[derive(Deserialize)]
struct LimitQuery {
    limit: Option<usize>,
}

fn limit(requested: Option<usize>) -> usize {
    requested.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT)
}

#[utoipa::path(
    get,
    path = "/tracks/{id}/similar",
    params(("id" = Id, Path), ("limit" = Option<usize>, Query)),
    responses((status = 200, description = "Closest tracks first, empty when nothing is close", body = TrackIds)),
    tag = "similar"
)]
async fn similar(
    State(state): State<AppState>,
    _viewer: Viewer,
    Path(id): Path<Id>,
    Query(query): Query<LimitQuery>,
) -> Result<Json<TrackIds>, ApiError> {
    let index = Index::load(&state).await?;
    Ok(Json(TrackIds {
        track_ids: radio::closest(&index, id, limit(query.limit)),
    }))
}

#[utoipa::path(
    post,
    path = "/radio",
    request_body = RadioRequest,
    responses((status = 200, description = "A queue of close tracks, empty when nothing is close", body = TrackIds)),
    tag = "similar"
)]
async fn start_radio(
    State(state): State<AppState>,
    _viewer: Viewer,
    Json(request): Json<RadioRequest>,
) -> Result<Json<TrackIds>, ApiError> {
    let index = Index::load(&state).await?;
    let exclude = request.exclude.into_iter().collect();
    let mut seeds = request.seeds;
    let seeds = seeds.split_off(seeds.len().saturating_sub(MAX_SEEDS));
    Ok(Json(TrackIds {
        track_ids: radio::sequence(
            &index,
            &seeds,
            &exclude,
            limit(request.limit),
            &mut Random::new(),
        ),
    }))
}
