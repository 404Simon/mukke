use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use mukke_api::Id;
use mukke_api::media::{EternalTrack, TranscodeProfile};
use serde::Deserialize;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::Viewer;
use crate::error::ApiError;
use crate::ops::eternal_core_version;

pub mod artwork;
pub mod eternal;
pub mod file;
pub(crate) mod pcm;
pub mod transcode;
pub mod waveform;

pub(crate) struct MediaManager {
    pub artwork_dir: PathBuf,
    pub artwork_cache: PathBuf,
    pub transcode_cache: PathBuf,
    pub waveform_cache: PathBuf,
    pub eternal_cache: PathBuf,
    pub transcode_limit: AtomicU64,
    pub jobs: Mutex<HashMap<String, Arc<transcode::TranscodeJob>>>,
    pub evict_lock: tokio::sync::Mutex<()>,
    pub transcode_slots: tokio::sync::Semaphore,
    pub render_limit: Arc<tokio::sync::Semaphore>,
    pub analysis_limit: Arc<tokio::sync::Semaphore>,
}

static MANAGERS: OnceLock<Mutex<HashMap<PathBuf, Arc<MediaManager>>>> = OnceLock::new();

pub(crate) fn manager(state: &AppState) -> Arc<MediaManager> {
    let managers = MANAGERS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut managers = managers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Arc::clone(managers.entry(state.paths.data.clone()).or_insert_with(|| {
        Arc::new(MediaManager {
            artwork_dir: state.paths.artwork(),
            artwork_cache: state.paths.artwork_cache(),
            transcode_cache: state.paths.transcode_cache(),
            waveform_cache: state.paths.waveform_cache(),
            eternal_cache: state.paths.eternal_cache(),
            transcode_limit: AtomicU64::new(limit_bytes(state)),
            jobs: Mutex::new(HashMap::new()),
            evict_lock: tokio::sync::Mutex::new(()),
            transcode_slots: tokio::sync::Semaphore::new(4),
            render_limit: Arc::new(tokio::sync::Semaphore::new(4)),
            analysis_limit: Arc::new(tokio::sync::Semaphore::new(1)),
        })
    }))
}

fn limit_bytes(state: &AppState) -> u64 {
    state
        .config
        .transcode_cache_gb
        .saturating_mul(1024 * 1024 * 1024)
}

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(original))
        .routes(routes!(transcode))
        .routes(routes!(artwork))
        .routes(routes!(waveform))
        .routes(routes!(eternal))
}

#[derive(Deserialize)]
struct HashQuery {
    h: Option<String>,
}

impl HashQuery {
    fn cache_control(&self, hash: &str) -> Option<&'static str> {
        self.h
            .as_deref()
            .is_some_and(|value| value.eq_ignore_ascii_case(hash))
            .then_some(file::IMMUTABLE)
    }
}

#[derive(Deserialize)]
struct TranscodeQuery {
    profile: Option<String>,
}

#[derive(Deserialize)]
struct EternalQuery {
    threshold: Option<f32>,
}

#[derive(Deserialize)]
struct ArtworkQuery {
    size: Option<String>,
}

#[utoipa::path(
    get,
    path = "/media/tracks/{id}/original",
    params(("id" = Id, Path), ("h" = Option<String>, Query)),
    responses((status = 200, description = "Audio bytes", body = Vec<u8>, content_type = "application/octet-stream")),
    tag = "media"
)]
async fn original(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
    Query(query): Query<HashQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let row = sqlx::query!(
        r#"SELECT path AS "path!: String", content_hash AS "content_hash!: Vec<u8>",
                  format AS "format!: String"
           FROM tracks WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("Track not found"))?;
    let hash = file::hex(&row.content_hash);
    let etag = format!("\"{hash}\"");
    let path = state.paths.music.join(&row.path);
    file::serve(
        &path,
        file::audio_content_type(&row.format),
        &etag,
        query.cache_control(&hash),
        &headers,
    )
    .await
}

#[utoipa::path(
    get,
    path = "/media/tracks/{id}/transcode",
    params(("id" = Id, Path), ("profile" = Option<TranscodeProfile>, Query)),
    responses((status = 200, description = "Ogg Opus", body = Vec<u8>, content_type = "audio/ogg")),
    tag = "media"
)]
async fn transcode(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
    Query(query): Query<TranscodeQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let profile = match query.profile.as_deref() {
        None | Some("opus-128") => TranscodeProfile::Opus128,
        Some("opus-64") => TranscodeProfile::Opus64,
        Some("opus-192") => TranscodeProfile::Opus192,
        Some(_) => return Err(ApiError::bad_request("Invalid transcode profile")),
    };
    let row = sqlx::query!(
        r#"SELECT path AS "path!: String", content_hash AS "content_hash!: Vec<u8>"
           FROM tracks WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("Track not found"))?;
    let hash = file::hex(&row.content_hash);
    let manager = manager(&state);
    let input = state.paths.music.join(&row.path);
    transcode::serve(&manager, &input, &hash, profile, &headers).await
}

#[utoipa::path(
    get,
    path = "/media/artwork/{id}",
    params(("id" = Id, Path), ("size" = Option<u32>, Query)),
    responses((status = 200, description = "WebP artwork", body = Vec<u8>, content_type = "image/webp")),
    tag = "media"
)]
async fn artwork(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
    Query(query): Query<ArtworkQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    artwork::serve(&state, id, query.size.as_deref(), &headers).await
}

#[utoipa::path(
    get,
    path = "/media/tracks/{id}/waveform",
    params(("id" = Id, Path), ("h" = Option<String>, Query)),
    responses((status = 200, description = "Loudness per slice of the track", body = Vec<u8>, content_type = "application/octet-stream")),
    tag = "media"
)]
async fn waveform(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
    Query(query): Query<HashQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let row = sqlx::query!(
        r#"SELECT path AS "path!: String", content_hash AS "content_hash!: Vec<u8>"
           FROM tracks WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("Track not found"))?;
    let hash = file::hex(&row.content_hash);
    let manager = manager(&state);
    let cached = manager.waveform_cache.join(&hash);
    waveform::ensure_cached(&manager, &state.paths.music.join(&row.path), &cached).await?;
    file::serve(
        &cached,
        "application/octet-stream",
        &format!("\"waveform-{hash}\""),
        query.cache_control(&hash),
        &headers,
    )
    .await
}

#[utoipa::path(
    get,
    path = "/media/tracks/{id}/eternal",
    params(("id" = Id, Path), ("threshold" = Option<f32>, Query)),
    responses((status = 200, description = "Beats and the jumps between them", body = EternalTrack), (status = 400), (status = 404)),
    tag = "media"
)]
async fn eternal(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
    Query(query): Query<EternalQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let row = sqlx::query!(
        r#"SELECT path AS "path!: String", content_hash AS "content_hash!: Vec<u8>",
                  duration_ms AS "duration_ms!: i64"
           FROM tracks WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("Track not found"))?;
    if row.duration_ms > eternal::MAX_DURATION_MS {
        return Err(ApiError::bad_request("Track is too long to loop"));
    }
    let threshold = query
        .threshold
        .map(|value| (value.clamp(0.0, 1.0) * 100.0).round() / 100.0);
    let name = eternal::cache_name(
        &file::hex(&row.content_hash),
        &eternal_core_version(),
        threshold,
    );
    let manager = manager(&state);
    let cached = manager.eternal_cache.join(&name);
    eternal::ensure_cached(
        &manager,
        &state.paths.music.join(&row.path),
        &cached,
        threshold,
    )
    .await?;
    file::serve(
        &cached,
        "application/json",
        &format!("\"eternal-{name}\""),
        None,
        &headers,
    )
    .await
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    tokio::fs::create_dir_all(state.paths.artwork()).await?;
    tokio::fs::create_dir_all(state.paths.artwork_cache()).await?;
    tokio::fs::create_dir_all(state.paths.transcode_cache()).await?;
    tokio::fs::create_dir_all(state.paths.waveform_cache()).await?;
    tokio::fs::create_dir_all(state.paths.eternal_cache()).await?;
    let manager = manager(state);
    manager
        .transcode_limit
        .store(limit_bytes(state), std::sync::atomic::Ordering::SeqCst);
    transcode::enforce_limit(&manager, true).await;
    tokio::spawn(eternal::analyse_library(state.clone(), manager));
    Ok(())
}
