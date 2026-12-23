mod search;
mod taste;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use mukke_api::Id;
use mukke_api::discover::{Suggestion, Suggestions};
use mukke_api::ingest::{CreateIngestJob, IngestJob, IngestKind, IngestSource};
use sqlx::Connection;
use tokio::sync::Notify;
use tokio::time::sleep;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::UserAuth;
use crate::error::ApiError;
use crate::ingest::{self, user_id};
use crate::media::file;
use crate::similar::analyser::Analyser;
use crate::similar::index::Index;
use crate::similar::random::Random;
use crate::time::now_ms;
use search::{Pick, Search, find, preview_key, preview_path};
use taste::Taste;

const REFRESH_AFTER_MS: i64 = 24 * 60 * 60 * 1000;
const ACTIVE_WITHIN_MS: i64 = 14 * REFRESH_AFTER_MS;
const CHECK_INTERVAL: Duration = Duration::from_secs(10 * 60);

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(suggestions))
        .routes(routes!(refresh_suggestions))
        .routes(routes!(add_suggestion))
        .routes(routes!(dismiss_suggestion))
        .routes(routes!(preview_suggestion))
}

fn wake_up(state: &AppState) -> Arc<Notify> {
    static WAKE: OnceLock<Mutex<HashMap<std::path::PathBuf, Arc<Notify>>>> = OnceLock::new();
    let mut wake = WAKE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("discover lock");
    Arc::clone(wake.entry(state.paths.data.clone()).or_default())
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    tokio::fs::create_dir_all(state.paths.previews()).await?;
    if let Some(url) = &state.config.analyser_url {
        tokio::spawn(work(state.clone(), Analyser::new(url)));
    }
    Ok(())
}

async fn work(state: AppState, analyser: Analyser) {
    let wake = wake_up(&state);
    loop {
        match due_users(&state).await {
            Ok(users) => {
                for user_id in users {
                    if let Err(error) = refresh(&state, &analyser, user_id).await {
                        tracing::warn!(%error, "looking for new music failed");
                    }
                }
            }
            Err(error) => tracing::warn!(%error, "listing users to discover music for failed"),
        }
        tokio::select! {
            () = wake.notified() => {}
            () = sleep(CHECK_INTERVAL) => {}
        }
    }
}

async fn due_users(state: &AppState) -> anyhow::Result<Vec<Id>> {
    let now = now_ms();
    let (overdue, active) = (now - REFRESH_AFTER_MS, now - ACTIVE_WITHIN_MS);
    Ok(sqlx::query_scalar!(
        r#"SELECT u.id AS "id!: Id" FROM users u
           LEFT JOIN suggestion_runs r ON r.user_id = u.id
           WHERE COALESCE(r.finished_at, 0) < ?
             AND EXISTS (SELECT 1 FROM devices d WHERE d.user_id = u.id AND d.last_seen_at > ?)
             AND EXISTS (SELECT 1 FROM track_embeddings)"#,
        overdue,
        active
    )
    .fetch_all(&state.db.reader)
    .await?)
}

async fn refresh(state: &AppState, analyser: &Analyser, user_id: Id) -> anyhow::Result<()> {
    let model = analyser.model().await?;
    let index = Index::load(state).await?;
    let taste = Taste::load(state, &index, user_id).await?;
    let search = Search {
        state,
        analyser,
        index: &index,
        taste: &taste,
        model: &model,
    };
    let picks = search.run(user_id, &mut Random::new()).await?;
    let picks = resolve(state, picks).await;
    store(state, user_id, &picks).await?;
    drop_unused_previews(state).await
}

async fn resolve(state: &AppState, picks: Vec<Pick>) -> Vec<Pick> {
    let clients = ingest::clients(state);
    let mut resolved = Vec::new();
    for mut pick in picks {
        if pick.song.source_id.is_empty() {
            let Ok(Some(song)) = find(&clients, &pick.song.title, &pick.song.artists).await else {
                continue;
            };
            pick.song.source_id = song.source_id;
            pick.song.album = song.album;
            pick.song.year = song.year;
            pick.song.duration_ms = song.duration_ms;
            pick.song.thumbnail_url = song.thumbnail_url;
        }
        resolved.push(pick);
    }
    resolved
}

async fn store(state: &AppState, user_id: Id, picks: &[Pick]) -> anyhow::Result<()> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    sqlx::query!(
        "DELETE FROM suggestions WHERE user_id = ? AND status = 'new'",
        user_id
    )
    .execute(&mut *tx)
    .await?;
    for (position, pick) in (0_i64..).zip(picks) {
        let id = Id::new();
        let song = &pick.song;
        let artists = serde_json::to_string(&song.artists)?;
        let preview = preview_key(song);
        sqlx::query!(
            "INSERT OR IGNORE INTO suggestions
               (id, user_id, source_id, title, artists, album, year, duration_ms, thumbnail_url,
                preview, because, position, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            id,
            user_id,
            song.source_id,
            song.title,
            artists,
            song.album,
            song.year,
            song.duration_ms,
            song.thumbnail_url,
            preview,
            pick.because,
            position,
            now
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query!(
        "INSERT OR REPLACE INTO suggestion_runs (user_id, finished_at) VALUES (?, ?)",
        user_id,
        now
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn drop_unused_previews(state: &AppState) -> anyhow::Result<()> {
    let used: HashSet<String> = sqlx::query_scalar!(
        r#"SELECT preview AS "preview!: String" FROM suggestions WHERE status = 'new'"#
    )
    .fetch_all(&state.db.reader)
    .await?
    .into_iter()
    .collect();
    let mut files = tokio::fs::read_dir(state.paths.previews()).await?;
    while let Some(entry) = files.next_entry().await? {
        let path = entry.path();
        let key = path.file_stem().and_then(|stem| stem.to_str());
        if !key.is_some_and(|key| used.contains(key)) {
            tokio::fs::remove_file(&path).await?;
        }
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/suggestions",
    responses((status = 200, description = "New music that fits the user's taste", body = Suggestions)),
    tag = "discover"
)]
async fn suggestions(
    State(state): State<AppState>,
    auth: UserAuth,
) -> Result<Json<Suggestions>, ApiError> {
    let owner = user_id(&auth)?;
    let refreshed_at = sqlx::query_scalar!(
        r#"SELECT finished_at AS "finished_at!: i64" FROM suggestion_runs WHERE user_id = ?"#,
        owner
    )
    .fetch_optional(&state.db.reader)
    .await?
    .filter(|finished_at| *finished_at > 0);
    let rows = sqlx::query!(
        r#"SELECT id AS "id!: Id", title AS "title!: String", artists AS "artists!: String",
                  album AS "album: String", year AS "year: i64", duration_ms AS "duration_ms: i64",
                  thumbnail_url AS "thumbnail_url: String", because AS "because!: Id"
           FROM suggestions WHERE user_id = ? AND status = 'new' ORDER BY position"#,
        owner
    )
    .fetch_all(&state.db.reader)
    .await?;
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(Suggestion {
                id: row.id,
                title: row.title,
                artists: serde_json::from_str(&row.artists)?,
                album: row.album,
                year: row.year,
                duration_ms: row.duration_ms,
                thumbnail_url: row.thumbnail_url,
                because: row.because,
            })
        })
        .collect::<Result<_, serde_json::Error>>()
        .map_err(|error| ApiError::internal(format!("stored artists: {error}")))?;
    Ok(Json(Suggestions {
        items,
        refreshed_at,
        working: refreshed_at.is_none(),
    }))
}

#[utoipa::path(
    post,
    path = "/suggestions/refresh",
    responses((status = 204)),
    tag = "discover"
)]
async fn refresh_suggestions(
    State(state): State<AppState>,
    auth: UserAuth,
) -> Result<StatusCode, ApiError> {
    let owner = user_id(&auth)?;
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "INSERT OR REPLACE INTO suggestion_runs (user_id, finished_at) VALUES (?, 0)",
        owner
    )
    .execute(&mut *writer)
    .await?;
    drop(writer);
    wake_up(&state).notify_one();
    Ok(StatusCode::NO_CONTENT)
}

struct Answered {
    source_id: String,
    preview: String,
}

async fn answer(state: &AppState, owner: Id, id: Id, status: &str) -> Result<Answered, ApiError> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query_as!(
        Answered,
        r#"UPDATE suggestions SET status = ? WHERE id = ? AND user_id = ?
           RETURNING source_id AS "source_id!: String", preview AS "preview!: String""#,
        status,
        id,
        owner
    )
    .fetch_optional(&mut *writer)
    .await?
    .ok_or_else(|| ApiError::not_found("Suggestion not found"))
}

#[utoipa::path(
    post,
    path = "/suggestions/{id}/add",
    params(("id" = Id, Path)),
    responses((status = 200, body = IngestJob), (status = 404)),
    tag = "discover"
)]
async fn add_suggestion(
    State(state): State<AppState>,
    auth: UserAuth,
    Path(id): Path<Id>,
) -> Result<Json<IngestJob>, ApiError> {
    let owner = user_id(&auth)?;
    let suggestion = answer(&state, owner, id, "added").await?;
    let job = CreateIngestJob {
        source: IngestSource::Ytmusic {
            kind: IngestKind::Song,
            source_id: suggestion.source_id,
            tracks: None,
        },
        playlist_id: None,
        force: None,
    };
    Ok(Json(ingest::enqueue(&state, owner, &job).await?))
}

#[utoipa::path(
    delete,
    path = "/suggestions/{id}",
    params(("id" = Id, Path)),
    responses((status = 204), (status = 404)),
    tag = "discover"
)]
async fn dismiss_suggestion(
    State(state): State<AppState>,
    auth: UserAuth,
    Path(id): Path<Id>,
) -> Result<StatusCode, ApiError> {
    let suggestion = answer(&state, user_id(&auth)?, id, "dismissed").await?;
    let _ =
        tokio::fs::remove_file(preview_path(&state.paths.previews(), &suggestion.preview)).await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/suggestions/{id}/preview",
    params(("id" = Id, Path)),
    responses((status = 200, description = "30 seconds of the song", body = Vec<u8>, content_type = "audio/mpeg"), (status = 404)),
    tag = "discover"
)]
async fn preview_suggestion(
    State(state): State<AppState>,
    auth: UserAuth,
    Path(id): Path<Id>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let owner = user_id(&auth)?;
    let key = sqlx::query_scalar!(
        r#"SELECT preview AS "preview!: String" FROM suggestions WHERE id = ? AND user_id = ?"#,
        id,
        owner
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("Suggestion not found"))?;
    file::serve(
        &preview_path(&state.paths.previews(), &key),
        "audio/mpeg",
        &format!("\"{key}\""),
        None,
        &headers,
    )
    .await
}
