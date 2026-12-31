pub(crate) mod cancel;
mod clients;
mod musicbrainz;
mod pipeline;
mod quota;
mod runner;
mod sites;
mod soundcloud;
mod store;
mod tag;

use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Multipart, Path as AxumPath, Query, State};
use axum::http::StatusCode;
use mukke_api::entities::UserRole;
use mukke_api::ingest::{
    CreateIngestJob, InLibrary, IngestAlbumTrack, IngestJob, IngestJobsPage, IngestKind,
    IngestSearchResult, IngestSource, IngestStatus, RetryIngestJob,
};
use serde::Deserialize;
use utoipa_axum::router::{OpenApiRouter, UtoipaMethodRouterExt};
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::UserAuth;
use crate::bus::Event;
use crate::error::ApiError;
use crate::id::Id;
use crate::library::matching;

pub(crate) use clients::Clients;
pub use clients::{ClientConfig, configure_clients_for_test};
use quota::UploadMeter;
use sites::SiteUrl;

pub const UPLOAD_LIMIT: usize = 2 * 1024 * 1024 * 1024;
const ALLOWED_UPLOAD_EXTENSIONS: [&str; 5] = ["mp3", "opus", "ogg", "flac", "m4a"];
const MAX_TEXT_FIELD_BYTES: usize = 1024;
const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 500;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(search))
        .routes(routes!(search_album))
        .routes(routes!(create_job))
        .routes(
            routes!(upload).map(|m| m.layer(axum::extract::DefaultBodyLimit::max(UPLOAD_LIMIT))),
        )
        .routes(routes!(list_jobs, clear_finished_jobs))
        .routes(routes!(get_job))
        .routes(routes!(retry_job))
        .routes(routes!(cancel_job))
        .merge(soundcloud::router())
}

pub(crate) fn clients(state: &AppState) -> Clients {
    runner::runtime(state).clients.clone()
}

pub(crate) fn user_id(auth: &UserAuth) -> Result<Id, ApiError> {
    auth.0.user_id.ok_or(ApiError::Unauthorized)
}

fn is_admin(auth: &UserAuth) -> bool {
    auth.0.role == UserRole::Admin
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    kind: Option<IngestKind>,
}

#[utoipa::path(
    get,
    path = "/ingest/search",
    params(("q" = String, Query), ("kind" = Option<IngestKind>, Query)),
    responses((status = 200, body = Vec<IngestSearchResult>)),
    tag = "ingest"
)]
async fn search(
    State(state): State<AppState>,
    _auth: UserAuth,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<IngestSearchResult>>, ApiError> {
    let q = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::bad_request("Missing q"))?
        .to_owned();
    let runtime = runner::runtime(&state);
    let mut results = match query.kind.unwrap_or(IngestKind::Song) {
        IngestKind::Song => runtime.clients.ytmusic.search_songs(&q).await?,
        IngestKind::Album => runtime.clients.ytmusic.search_albums(&q).await?,
    };
    mark_in_library(&state, &mut results).await?;
    Ok(Json(results))
}

#[utoipa::path(
    get,
    path = "/ingest/albums/{sourceId}",
    params(("sourceId" = String, Path)),
    responses((status = 200, body = Vec<IngestAlbumTrack>)),
    tag = "ingest"
)]
async fn search_album(
    State(state): State<AppState>,
    _auth: UserAuth,
    AxumPath(source_id): AxumPath<String>,
) -> Result<Json<Vec<IngestAlbumTrack>>, ApiError> {
    let source_id = source_id.trim();
    if source_id.is_empty() {
        return Err(ApiError::bad_request("Missing sourceId"));
    }
    let runtime = runner::runtime(&state);
    let album = runtime
        .clients
        .ytmusic
        .album(source_id, &cancel::Cancel::new())
        .await?;
    let tracks = album
        .tracks
        .into_iter()
        .map(|track| IngestAlbumTrack {
            source_id: track.source_id,
            title: track.title,
            artists: if track.artists.is_empty() {
                album.artists.clone()
            } else {
                track.artists
            },
            duration_ms: track.duration_ms,
            track_number: track.track_number,
        })
        .collect();
    Ok(Json(tracks))
}

async fn mark_in_library(
    state: &AppState,
    results: &mut [IngestSearchResult],
) -> Result<(), ApiError> {
    if results.is_empty() {
        return Ok(());
    }
    let tracks = store::load_library_tracks(state).await?;
    let albums = store::load_library_albums(state).await?;
    for result in results {
        match result.kind {
            IngestKind::Song => {
                let found = tracks.iter().find(|track| {
                    let title_matches = matching::normalize_name(&track.title)
                        == matching::normalize_name(&result.title);
                    let artist_matches = result.artists.iter().any(|artist| {
                        let artist = matching::normalize_name(artist);
                        track
                            .artists
                            .iter()
                            .any(|other| matching::normalize_name(other) == artist)
                            || matching::normalize_name(&track.album_artist) == artist
                    });
                    let duration_matches = match result.duration_ms {
                        Some(duration) => (duration - track.duration_ms).abs() <= 2_000,
                        None => true,
                    };
                    let mbid_matches = track
                        .mbid
                        .as_deref()
                        .is_some_and(|mbid| mbid.eq_ignore_ascii_case(&result.source_id));
                    (title_matches && artist_matches && duration_matches) || mbid_matches
                });
                if let Some(track) = found {
                    result.in_library = Some(InLibrary {
                        track_id: Some(track.id),
                        album_id: None,
                    });
                }
            }
            IngestKind::Album => {
                let found = albums.iter().find(|album| {
                    matching::normalize_name(&album.title)
                        == matching::normalize_name(&result.title)
                        && result.artists.iter().any(|artist| {
                            matching::normalize_name(artist)
                                == matching::normalize_name(&album.artist)
                        })
                });
                if let Some(album) = found {
                    result.in_library = Some(InLibrary {
                        track_id: None,
                        album_id: Some(album.id),
                    });
                }
            }
        }
    }
    Ok(())
}

async fn require_playlist_owner(
    state: &AppState,
    playlist_id: Id,
    owner: Id,
) -> Result<(), ApiError> {
    let found = sqlx::query_scalar!(
        r#"SELECT owner_id AS "owner_id!: Id" FROM playlists WHERE id = ?"#,
        playlist_id
    )
    .fetch_optional(&state.db.reader)
    .await?;
    if found != Some(owner) {
        return Err(ApiError::not_found("Playlist not found"));
    }
    Ok(())
}

fn validate_source(source: &IngestSource) -> Result<(), ApiError> {
    match source {
        IngestSource::Ytmusic { source_id, .. } => {
            if source_id.trim().is_empty() {
                return Err(ApiError::bad_request("Missing sourceId"));
            }
        }
        IngestSource::Url { url } => {
            SiteUrl::parse(url).map_err(|error| ApiError::bad_request(error.to_string()))?;
        }
        IngestSource::Upload => {
            return Err(ApiError::bad_request("Use /ingest/uploads for uploads"));
        }
    }
    Ok(())
}

fn initial_title(source: &IngestSource) -> String {
    match source {
        IngestSource::Ytmusic {
            kind, source_id, ..
        } => match kind {
            IngestKind::Song => format!("Song {source_id}"),
            IngestKind::Album => format!("Album {source_id}"),
        },
        IngestSource::Url { url } => url.clone(),
        IngestSource::Upload => "Upload".to_owned(),
    }
}

#[utoipa::path(
    post,
    path = "/ingest/jobs",
    request_body = CreateIngestJob,
    responses((status = 200, body = IngestJob)),
    tag = "ingest"
)]
async fn create_job(
    State(state): State<AppState>,
    auth: UserAuth,
    Json(body): Json<CreateIngestJob>,
) -> Result<Json<IngestJob>, ApiError> {
    let owner = user_id(&auth)?;
    validate_source(&body.source)?;
    if let Some(playlist_id) = body.playlist_id {
        require_playlist_owner(&state, playlist_id, owner).await?;
    }
    Ok(Json(enqueue(&state, owner, &body).await?))
}

pub(crate) async fn enqueue(
    state: &AppState,
    owner: Id,
    body: &CreateIngestJob,
) -> Result<IngestJob, ApiError> {
    quota::check_new_job(state, owner).await?;
    let force = body.force.unwrap_or(false);
    let title = initial_title(&body.source);
    let job_id = Id::new();
    store::insert_job(
        state,
        job_id,
        owner,
        &body.source,
        body.playlist_id,
        force,
        &title,
        &[],
    )
    .await?;
    let runtime = runner::runtime(state);
    let job = store::load_job(state, job_id)
        .await?
        .ok_or_else(|| ApiError::internal("missing job"))?;
    runner::publish_job(state, &runtime, owner, job_id, true).await;
    runner::wake(&runtime);
    Ok(job)
}

fn parse_bool_field(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

async fn read_text(field: &mut axum::extract::multipart::Field<'_>) -> Result<String, ApiError> {
    let mut text = Vec::new();
    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|error| ApiError::bad_request(format!("multipart: {error}")))?
    {
        if text.len() + chunk.len() > MAX_TEXT_FIELD_BYTES {
            return Err(ApiError::PayloadTooLarge);
        }
        text.extend_from_slice(&chunk);
    }
    String::from_utf8(text).map_err(|_| ApiError::bad_request("Text field is not UTF-8"))
}

async fn drain_field(field: &mut axum::extract::multipart::Field<'_>) -> Result<(), ApiError> {
    while let Some(_chunk) = field
        .chunk()
        .await
        .map_err(|error| ApiError::bad_request(format!("multipart: {error}")))?
    {}
    Ok(())
}

#[utoipa::path(
    post,
    path = "/ingest/uploads",
    request_body(content = String, content_type = "multipart/form-data"),
    responses((status = 200, body = IngestJob)),
    tag = "ingest"
)]
async fn upload(
    State(state): State<AppState>,
    auth: UserAuth,
    mut form: Multipart,
) -> Result<Json<IngestJob>, ApiError> {
    let owner = user_id(&auth)?;
    let runtime = runner::runtime(&state);
    let mut meter = UploadMeter::start(&state, Arc::clone(&runtime.uploads), owner).await?;
    let job_id = Id::new();
    let job_dir = runner::job_directory(&state, job_id);
    let input_dir = job_dir.join("input");
    std::fs::create_dir_all(&input_dir)?;
    let mut uploaded_titles: Vec<String> = Vec::new();
    let mut playlist_id: Option<Id> = None;
    let mut force = false;
    let result: Result<(), ApiError> = async {
        while let Some(mut field) = form
            .next_field()
            .await
            .map_err(|error| ApiError::bad_request(format!("multipart: {error}")))?
        {
            let name = field.name().unwrap_or_default().to_owned();
            match name.as_str() {
                "files[]" | "files" => {
                    let raw_name = field.file_name().unwrap_or("upload").to_owned();
                    let file_name = Path::new(&raw_name)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("upload")
                        .to_owned();
                    let extension = Path::new(&file_name)
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .map(str::to_ascii_lowercase)
                        .filter(|ext| ALLOWED_UPLOAD_EXTENSIONS.contains(&ext.as_str()))
                        .ok_or_else(|| ApiError::bad_request("Unsupported audio format"))?;
                    let index = uploaded_titles.len();
                    let title = Path::new(&file_name)
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .filter(|stem| !stem.trim().is_empty())
                        .unwrap_or("Upload")
                        .to_owned();
                    let destination = input_dir.join(format!("{index:04}.{extension}"));
                    let mut file = tokio::fs::File::create(&destination).await?;
                    let mut total = 0usize;
                    while let Some(chunk) = field
                        .chunk()
                        .await
                        .map_err(|error| ApiError::bad_request(format!("multipart: {error}")))?
                    {
                        meter.receive(chunk.len())?;
                        total += chunk.len();
                        if total > UPLOAD_LIMIT {
                            return Err(ApiError::PayloadTooLarge);
                        }
                        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await?;
                    }
                    tokio::io::AsyncWriteExt::flush(&mut file).await?;
                    drop(file);
                    if total == 0 {
                        return Err(ApiError::bad_request("Empty upload"));
                    }
                    uploaded_titles.push(title);
                }
                "playlistId" => {
                    let text = read_text(&mut field).await?;
                    let text = text.trim();
                    if !text.is_empty() {
                        playlist_id = Some(
                            text.parse::<Id>()
                                .map_err(|_| ApiError::bad_request("Invalid playlistId"))?,
                        );
                    }
                }
                "force" => {
                    let text = read_text(&mut field).await?;
                    if !text.trim().is_empty() {
                        force = parse_bool_field(&text)
                            .ok_or_else(|| ApiError::bad_request("Invalid force"))?;
                    }
                }
                _ => drain_field(&mut field).await?,
            }
        }
        if uploaded_titles.is_empty() {
            return Err(ApiError::bad_request("No files"));
        }
        if let Some(playlist_id) = playlist_id {
            require_playlist_owner(&state, playlist_id, owner).await?;
        }
        Ok(())
    }
    .await;
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(&job_dir);
        return Err(error);
    }
    let titles = uploaded_titles;
    let title = if titles.len() == 1 {
        titles[0].clone()
    } else {
        format!("{} files", titles.len())
    };
    if let Err(error) = store::insert_job(
        &state,
        job_id,
        owner,
        &IngestSource::Upload,
        playlist_id,
        force,
        &title,
        &titles,
    )
    .await
    {
        let _ = std::fs::remove_dir_all(&job_dir);
        return Err(ApiError::from(error));
    }
    let job = store::load_job(&state, job_id)
        .await?
        .ok_or_else(|| ApiError::internal("missing job"))?;
    runner::publish_job(&state, &runtime, owner, job_id, true).await;
    runner::wake(&runtime);
    Ok(Json(job))
}

#[derive(Deserialize)]
struct JobsQuery {
    status: Option<String>,
    limit: Option<u32>,
    cursor: Option<String>,
}

fn parse_cursor(raw: &str) -> Result<(i64, Id), ApiError> {
    let (timestamp, id) = raw
        .split_once(':')
        .ok_or_else(|| ApiError::bad_request("Invalid cursor"))?;
    let timestamp = timestamp
        .parse::<i64>()
        .map_err(|_| ApiError::bad_request("Invalid cursor"))?;
    let id = id
        .parse::<Id>()
        .map_err(|_| ApiError::bad_request("Invalid cursor"))?;
    Ok((timestamp, id))
}

fn parse_status(raw: Option<&str>) -> Result<Option<IngestStatus>, ApiError> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let status = match raw {
        "queued" => IngestStatus::Queued,
        "running" => IngestStatus::Running,
        "done" => IngestStatus::Done,
        "failed" => IngestStatus::Failed,
        "duplicate" => IngestStatus::Duplicate,
        "cancelled" => IngestStatus::Cancelled,
        _ => return Err(ApiError::bad_request("Invalid status")),
    };
    Ok(Some(status))
}

#[utoipa::path(
    get,
    path = "/ingest/jobs",
    params(
        ("status" = Option<mukke_api::ingest::IngestStatus>, Query),
        ("limit" = Option<u32>, Query),
        ("cursor" = Option<String>, Query)
    ),
    responses((status = 200, body = IngestJobsPage)),
    tag = "ingest"
)]
async fn list_jobs(
    State(state): State<AppState>,
    auth: UserAuth,
    Query(query): Query<JobsQuery>,
) -> Result<Json<IngestJobsPage>, ApiError> {
    let owner = user_id(&auth)?;
    let owner_filter = if is_admin(&auth) { None } else { Some(owner) };
    let status = parse_status(query.status.as_deref())?;
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let cursor = match query.cursor.as_deref().filter(|value| !value.is_empty()) {
        Some(raw) => Some(parse_cursor(raw)?),
        None => None,
    };
    let mut items = store::list_jobs(&state, owner_filter, status, limit, cursor).await?;
    let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
    let has_more = items.len() > limit_usize;
    if has_more {
        items.truncate(limit_usize);
    }
    let next_cursor = if has_more {
        items
            .last()
            .map(|job| format!("{}:{}", job.created_at, job.id))
    } else {
        None
    };
    Ok(Json(IngestJobsPage { items, next_cursor }))
}

async fn load_owned_job(
    state: &AppState,
    auth: &UserAuth,
    id: Id,
) -> Result<(Id, IngestJob), ApiError> {
    let owner = user_id(auth)?;
    let Some((job_owner, job)) = store::load_job_with_owner(state, id).await? else {
        return Err(ApiError::not_found("Job not found"));
    };
    if !is_admin(auth) && job_owner != owner {
        return Err(ApiError::not_found("Job not found"));
    }
    Ok((job_owner, job))
}

#[utoipa::path(
    get,
    path = "/ingest/jobs/{id}",
    params(("id" = Id, Path)),
    responses((status = 200, body = IngestJob)),
    tag = "ingest"
)]
async fn get_job(
    State(state): State<AppState>,
    auth: UserAuth,
    AxumPath(id): AxumPath<Id>,
) -> Result<Json<IngestJob>, ApiError> {
    let (_, job) = load_owned_job(&state, &auth, id).await?;
    Ok(Json(job))
}

#[utoipa::path(
    post,
    path = "/ingest/jobs/{id}/retry",
    params(("id" = Id, Path)),
    request_body = RetryIngestJob,
    responses((status = 200, body = IngestJob)),
    tag = "ingest"
)]
async fn retry_job(
    State(state): State<AppState>,
    auth: UserAuth,
    AxumPath(id): AxumPath<Id>,
    Json(body): Json<RetryIngestJob>,
) -> Result<Json<IngestJob>, ApiError> {
    let (owner, job) = load_owned_job(&state, &auth, id).await?;
    if !matches!(job.status, IngestStatus::Failed | IngestStatus::Cancelled) {
        return Err(ApiError::conflict("Job cannot be retried"));
    }
    quota::check_new_job(&state, owner).await?;
    store::reset_job_for_retry(&state, id, body.force).await?;
    let runtime = runner::runtime(&state);
    let job = store::load_job(&state, id)
        .await?
        .ok_or_else(|| ApiError::internal("missing job"))?;
    runner::publish_job(&state, &runtime, owner, id, true).await;
    runner::wake(&runtime);
    Ok(Json(job))
}

#[utoipa::path(
    delete,
    path = "/ingest/jobs/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "ingest"
)]
async fn cancel_job(
    State(state): State<AppState>,
    auth: UserAuth,
    AxumPath(id): AxumPath<Id>,
) -> Result<StatusCode, ApiError> {
    let (owner, job) = load_owned_job(&state, &auth, id).await?;
    match job.status {
        IngestStatus::Queued => {
            store::cancel_open_items(&state, id).await?;
            let dir = runner::job_directory(&state, id);
            let _ = std::fs::remove_dir_all(dir);
            store::finish_job(
                &state,
                id,
                IngestStatus::Cancelled,
                None,
                job.progress,
                None,
            )
            .await?;
            let runtime = runner::runtime(&state);
            if let Some(cancel) = runner::cancel_running(&runtime, id).await {
                cancel.cancel();
            }
            runner::publish_job(&state, &runtime, owner, id, true).await;
            Ok(StatusCode::NO_CONTENT)
        }
        IngestStatus::Running => {
            let runtime = runner::runtime(&state);
            if let Some(cancel) = runner::cancel_running(&runtime, id).await {
                cancel.cancel();
            } else {
                store::cancel_open_items(&state, id).await?;
                let dir = runner::job_directory(&state, id);
                let _ = std::fs::remove_dir_all(dir);
                store::finish_job(
                    &state,
                    id,
                    IngestStatus::Cancelled,
                    None,
                    job.progress,
                    None,
                )
                .await?;
                runner::publish_job(&state, &runtime, owner, id, true).await;
            }
            Ok(StatusCode::NO_CONTENT)
        }
        _ => {
            store::delete_job(&state, id).await?;
            remove_finished(&state, owner, id);
            Ok(StatusCode::NO_CONTENT)
        }
    }
}

fn remove_finished(state: &AppState, owner: Id, id: Id) {
    let _ = std::fs::remove_dir_all(runner::job_directory(state, id));
    state.bus.publish(Event::JobRemoved { user_id: owner, id });
}

#[utoipa::path(
    delete,
    path = "/ingest/jobs",
    responses((status = 204)),
    tag = "ingest"
)]
async fn clear_finished_jobs(
    State(state): State<AppState>,
    auth: UserAuth,
) -> Result<StatusCode, ApiError> {
    let owner = user_id(&auth)?;
    let owner_filter = if is_admin(&auth) { None } else { Some(owner) };
    for (id, job_owner) in store::delete_finished_jobs(&state, owner_filter).await? {
        remove_finished(&state, job_owner, id);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    runner::start(state).await
}
