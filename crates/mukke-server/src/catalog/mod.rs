use std::collections::HashMap;
use std::fmt::Write as _;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use mukke_api::catalog::{
    AlbumDetail, ArtistDetail, EternalAnalysis, LyricLine, Lyrics, LyricsSource, SearchResult,
};
use mukke_api::entities::{Album, Artist, ReplayGain, Track};
use serde::Deserialize;
use sqlx::SqlitePool;
use utoipa_axum::router::{OpenApiRouter, UtoipaMethodRouterExt};
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::{UserAuth, Viewer};
use crate::error::ApiError;
use crate::id::Id;
use crate::time::now_ms;

pub mod eternal;
pub mod lyrics;
pub mod search;

const ETERNAL_LIMIT: usize = 8 * 1024 * 1024;

#[derive(sqlx::FromRow)]
pub(crate) struct ArtistRow {
    id: Id,
    name: String,
    sort_name: String,
    mbid: Option<String>,
    artwork_id: Option<Id>,
    created_at: i64,
    updated_at: i64,
}

impl ArtistRow {
    pub(crate) fn into_dto(self) -> Artist {
        Artist {
            id: self.id,
            name: self.name,
            sort_name: self.sort_name,
            mbid: self.mbid,
            artwork_id: self.artwork_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(crate) struct AlbumRow {
    id: Id,
    title: String,
    sort_title: String,
    artist_id: Id,
    year: Option<i64>,
    release_type: Option<String>,
    mbid: Option<String>,
    artwork_id: Option<Id>,
    created_at: i64,
    updated_at: i64,
}

impl AlbumRow {
    pub(crate) fn into_dto(self) -> Album {
        Album {
            id: self.id,
            title: self.title,
            sort_title: self.sort_title,
            artist_id: self.artist_id,
            year: self.year,
            release_type: self.release_type,
            mbid: self.mbid,
            artwork_id: self.artwork_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(crate) struct TrackRow {
    pub(crate) id: Id,
    album_id: Id,
    title: String,
    sort_title: String,
    disc_no: i64,
    track_no: Option<i64>,
    duration_ms: i64,
    format: String,
    sample_rate: i64,
    channels: i64,
    bitrate: Option<i64>,
    content_hash: Vec<u8>,
    artwork_id: Option<Id>,
    has_lyrics: i64,
    rg_track_gain: Option<f64>,
    rg_track_peak: Option<f64>,
    rg_album_gain: Option<f64>,
    rg_album_peak: Option<f64>,
    mbid: Option<String>,
    isrc: Option<String>,
    genre: Option<String>,
    added_at: i64,
    updated_at: i64,
}

impl TrackRow {
    pub(crate) fn into_dto(self, artist_ids: Vec<Id>) -> Track {
        Track {
            id: self.id,
            album_id: self.album_id,
            artist_ids,
            title: self.title,
            sort_title: self.sort_title,
            disc_no: self.disc_no,
            track_no: self.track_no,
            duration_ms: self.duration_ms,
            format: self.format,
            sample_rate: self.sample_rate,
            channels: self.channels,
            bitrate: self.bitrate,
            content_hash: hex_encode(&self.content_hash),
            artwork_id: self.artwork_id,
            has_lyrics: self.has_lyrics != 0,
            replay_gain: ReplayGain {
                track_gain: self.rg_track_gain,
                track_peak: self.rg_track_peak,
                album_gain: self.rg_album_gain,
                album_peak: self.rg_album_peak,
            },
            mbid: self.mbid,
            isrc: self.isrc,
            genre: self.genre,
            added_at: self.added_at,
            updated_at: self.updated_at,
        }
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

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
async fn get_track(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> Result<Json<Track>, ApiError> {
    let pool = &state.db.reader;
    let row = fetch_track(pool, id).await?;
    let artist_rows = sqlx::query!(
        r#"SELECT artist_id AS "artist_id!: Id"
           FROM track_artists WHERE track_id = ? ORDER BY position"#,
        id
    )
    .fetch_all(pool)
    .await?;
    let artist_ids = artist_rows.into_iter().map(|row| row.artist_id).collect();
    Ok(Json(row.into_dto(artist_ids)))
}

#[utoipa::path(
    get,
    path = "/albums/{id}",
    params(("id" = Id, Path)),
    responses((status = 200, body = AlbumDetail)),
    tag = "catalog"
)]
async fn get_album(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> Result<Json<AlbumDetail>, ApiError> {
    let pool = &state.db.reader;
    let album = fetch_album(pool, id).await?;
    let artist = fetch_artist(pool, album.artist_id).await?;
    let track_rows = sqlx::query_as!(
        TrackRow,
        r#"SELECT t.id AS "id!: Id", t.album_id AS "album_id!: Id",
                  t.title AS "title!: String", t.sort_title AS "sort_title!: String",
                  t.disc_no AS "disc_no!: i64", t.track_no AS "track_no: i64",
                  t.duration_ms AS "duration_ms!: i64", t.format AS "format!: String",
                  t.sample_rate AS "sample_rate!: i64", t.channels AS "channels!: i64",
                  t.bitrate AS "bitrate: i64", t.content_hash AS "content_hash!: Vec<u8>",
                  t.artwork_id AS "artwork_id: Id", t.has_lyrics AS "has_lyrics!: i64",
                  t.rg_track_gain AS "rg_track_gain: f64",
                  t.rg_track_peak AS "rg_track_peak: f64",
                  t.rg_album_gain AS "rg_album_gain: f64",
                  t.rg_album_peak AS "rg_album_peak: f64", t.mbid AS "mbid: String",
                  t.isrc AS "isrc: String", t.genre AS "genre: String",
                  t.added_at AS "added_at!: i64", t.updated_at AS "updated_at!: i64"
           FROM tracks t WHERE t.album_id = ?
           ORDER BY t.disc_no, t.track_no IS NULL, t.track_no, t.sort_title, t.id"#,
        id
    )
    .fetch_all(pool)
    .await?;
    let artist_rows = sqlx::query!(
        r#"SELECT ta.track_id AS "track_id!: Id", ta.artist_id AS "artist_id!: Id"
           FROM track_artists ta JOIN tracks t ON t.id = ta.track_id
           WHERE t.album_id = ? ORDER BY ta.track_id, ta.position"#,
        id
    )
    .fetch_all(pool)
    .await?;
    let mut artist_ids: HashMap<Id, Vec<Id>> = HashMap::new();
    for row in artist_rows {
        artist_ids
            .entry(row.track_id)
            .or_default()
            .push(row.artist_id);
    }
    let tracks = track_rows
        .into_iter()
        .map(|row| {
            let ids = artist_ids.remove(&row.id).unwrap_or_default();
            row.into_dto(ids)
        })
        .collect();
    Ok(Json(AlbumDetail {
        album: album.into_dto(),
        artist: artist.into_dto(),
        tracks,
    }))
}

#[utoipa::path(
    get,
    path = "/artists/{id}",
    params(("id" = Id, Path)),
    responses((status = 200, body = ArtistDetail)),
    tag = "catalog"
)]
async fn get_artist(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> Result<Json<ArtistDetail>, ApiError> {
    let pool = &state.db.reader;
    let artist = fetch_artist(pool, id).await?;
    let albums = sqlx::query_as!(
        AlbumRow,
        r#"SELECT a.id AS "id!: Id", a.title AS "title!: String",
                  a.sort_title AS "sort_title!: String", a.artist_id AS "artist_id!: Id",
                  a.year AS "year: i64", a.release_type AS "release_type: String",
                  a.mbid AS "mbid: String", a.artwork_id AS "artwork_id: Id",
                  a.created_at AS "created_at!: i64", a.updated_at AS "updated_at!: i64"
           FROM albums a WHERE a.artist_id = ? ORDER BY a.sort_title, a.id"#,
        id
    )
    .fetch_all(pool)
    .await?;
    let appears_on = sqlx::query_as!(
        AlbumRow,
        r#"SELECT DISTINCT al.id AS "id!: Id", al.title AS "title!: String",
                  al.sort_title AS "sort_title!: String", al.artist_id AS "artist_id!: Id",
                  al.year AS "year: i64", al.release_type AS "release_type: String",
                  al.mbid AS "mbid: String", al.artwork_id AS "artwork_id: Id",
                  al.created_at AS "created_at!: i64", al.updated_at AS "updated_at!: i64"
           FROM albums al
           JOIN tracks t ON t.album_id = al.id
           JOIN track_artists ta ON ta.track_id = t.id
           WHERE ta.artist_id = ? AND al.artist_id != ?
           ORDER BY al.sort_title, al.id"#,
        id,
        id
    )
    .fetch_all(pool)
    .await?;
    Ok(Json(ArtistDetail {
        artist: artist.into_dto(),
        albums: albums.into_iter().map(AlbumRow::into_dto).collect(),
        appears_on: appears_on.into_iter().map(AlbumRow::into_dto).collect(),
    }))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    limit: Option<String>,
}

#[utoipa::path(
    get,
    path = "/search",
    params(("q" = String, Query), ("limit" = Option<u32>, Query)),
    responses((status = 200, body = SearchResult)),
    tag = "catalog"
)]
async fn search(
    _viewer: Viewer,
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<SearchResult>, ApiError> {
    let q = query.q.ok_or_else(|| ApiError::bad_request("Missing q"))?;
    let limit = match query.limit.as_deref() {
        None => 20,
        Some(value) => value
            .parse::<u32>()
            .map_err(|_| ApiError::bad_request("Invalid limit"))?
            .min(500),
    };
    let result = search::search(&state.db.reader, &q, limit).await?;
    Ok(Json(result))
}

#[utoipa::path(
    get,
    path = "/tracks/{id}/lyrics",
    params(("id" = Id, Path)),
    responses((status = 200, body = Lyrics), (status = 404)),
    tag = "catalog"
)]
async fn get_lyrics(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> Result<Json<Lyrics>, ApiError> {
    let row = sqlx::query!(
        r#"SELECT synced AS "synced!: i64", body AS "body!: String",
                  source AS "source!: String"
           FROM lyrics WHERE track_id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("Lyrics not found"))?;
    let synced = row.synced != 0;
    let source = parse_source(&row.source)?;
    let lines: Vec<LyricLine> = lyrics::parse(&row.body, synced);
    Ok(Json(Lyrics {
        synced,
        lines,
        source,
    }))
}

fn parse_source(source: &str) -> Result<LyricsSource, ApiError> {
    match source {
        "sidecar" => Ok(LyricsSource::Sidecar),
        "embedded" => Ok(LyricsSource::Embedded),
        "lrclib" => Ok(LyricsSource::Lrclib),
        other => Err(ApiError::internal(format!("unknown lyrics source {other}"))),
    }
}

#[derive(Deserialize)]
struct EternalQuery {
    key: Option<String>,
}

#[utoipa::path(
    get,
    path = "/eternal/{contentHash}",
    params(("contentHash" = String, Path), ("key" = String, Query)),
    responses((status = 200, body = EternalAnalysis), (status = 404)),
    tag = "catalog"
)]
async fn get_eternal(
    _viewer: Viewer,
    State(state): State<AppState>,
    Path(content_hash): Path<String>,
    Query(query): Query<EternalQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let hash = eternal::parse_hash(&content_hash)?;
    let key = query
        .key
        .ok_or_else(|| ApiError::bad_request("Missing key"))?;
    eternal::validate_key(&key)?;
    require_track_hash(&state.db.reader, &hash).await?;
    let hash_bytes = hash.to_vec();
    let row = sqlx::query!(
        r#"SELECT data AS "data!: Vec<u8>" FROM eternal_analyses
           WHERE content_hash = ? AND analysis_key = ?"#,
        hash_bytes,
        key
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("Analysis not found"))?;
    if eternal::accepts_zstd(&headers) {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::CONTENT_ENCODING, "zstd")
            .body(Body::from(row.data))
            .map_err(|error| ApiError::internal(format!("response: {error}")));
    }
    let compressed = row.data;
    let data = tokio::task::spawn_blocking(move || zstd::stream::decode_all(&compressed[..]))
        .await
        .map_err(|error| ApiError::internal(format!("decompress task: {error}")))?
        .map_err(|error| ApiError::internal(format!("zstd: {error}")))?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(data))
        .map_err(|error| ApiError::internal(format!("response: {error}")))
}

#[utoipa::path(
    put,
    path = "/eternal/{contentHash}",
    params(("contentHash" = String, Path), ("key" = String, Query)),
    request_body = EternalAnalysis,
    responses((status = 204)),
    tag = "catalog"
)]
async fn put_eternal(
    auth: UserAuth,
    State(state): State<AppState>,
    Path(content_hash): Path<String>,
    Query(query): Query<EternalQuery>,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    if body.len() > ETERNAL_LIMIT {
        return Err(ApiError::PayloadTooLarge);
    }
    let hash = eternal::parse_hash(&content_hash)?;
    let key = query
        .key
        .ok_or_else(|| ApiError::bad_request("Missing key"))?;
    eternal::validate_key(&key)?;
    require_track_hash(&state.db.reader, &hash).await?;
    let (compressed, size) =
        tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, i64), ApiError> {
            serde_json::from_slice::<serde_json::Value>(&body)
                .map_err(|_| ApiError::bad_request("Invalid JSON"))?;
            let compressed = zstd::stream::encode_all(&body[..], 9)
                .map_err(|error| ApiError::internal(format!("zstd: {error}")))?;
            let size = i64::try_from(body.len()).unwrap_or(i64::MAX);
            Ok((compressed, size))
        })
        .await
        .map_err(|error| ApiError::internal(format!("compress task: {error}")))??;
    let now = now_ms();
    let uploaded_by = auth.0.user_id;
    let hash_bytes = hash.to_vec();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "INSERT OR IGNORE INTO eternal_analyses
         (content_hash, analysis_key, data, size, uploaded_by, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        hash_bytes,
        key,
        compressed,
        size,
        uploaded_by,
        now
    )
    .execute(&mut *writer)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn require_track_hash(pool: &SqlitePool, hash: &[u8; 32]) -> Result<(), ApiError> {
    let hash_bytes = hash.to_vec();
    let row = sqlx::query!(
        r#"SELECT id AS "id!: Id" FROM tracks WHERE content_hash = ? LIMIT 1"#,
        hash_bytes
    )
    .fetch_optional(pool)
    .await?;
    row.map(|_| ())
        .ok_or_else(|| ApiError::not_found("Track not found"))
}

async fn fetch_track(pool: &SqlitePool, id: Id) -> Result<TrackRow, ApiError> {
    sqlx::query_as!(
        TrackRow,
        r#"SELECT t.id AS "id!: Id", t.album_id AS "album_id!: Id",
                  t.title AS "title!: String", t.sort_title AS "sort_title!: String",
                  t.disc_no AS "disc_no!: i64", t.track_no AS "track_no: i64",
                  t.duration_ms AS "duration_ms!: i64", t.format AS "format!: String",
                  t.sample_rate AS "sample_rate!: i64", t.channels AS "channels!: i64",
                  t.bitrate AS "bitrate: i64", t.content_hash AS "content_hash!: Vec<u8>",
                  t.artwork_id AS "artwork_id: Id", t.has_lyrics AS "has_lyrics!: i64",
                  t.rg_track_gain AS "rg_track_gain: f64",
                  t.rg_track_peak AS "rg_track_peak: f64",
                  t.rg_album_gain AS "rg_album_gain: f64",
                  t.rg_album_peak AS "rg_album_peak: f64", t.mbid AS "mbid: String",
                  t.isrc AS "isrc: String", t.genre AS "genre: String",
                  t.added_at AS "added_at!: i64", t.updated_at AS "updated_at!: i64"
           FROM tracks t WHERE t.id = ?"#,
        id
    )
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Track not found"))
}

async fn fetch_album(pool: &SqlitePool, id: Id) -> Result<AlbumRow, ApiError> {
    sqlx::query_as!(
        AlbumRow,
        r#"SELECT a.id AS "id!: Id", a.title AS "title!: String",
                  a.sort_title AS "sort_title!: String", a.artist_id AS "artist_id!: Id",
                  a.year AS "year: i64", a.release_type AS "release_type: String",
                  a.mbid AS "mbid: String", a.artwork_id AS "artwork_id: Id",
                  a.created_at AS "created_at!: i64", a.updated_at AS "updated_at!: i64"
           FROM albums a WHERE a.id = ?"#,
        id
    )
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Album not found"))
}

async fn fetch_artist(pool: &SqlitePool, id: Id) -> Result<ArtistRow, ApiError> {
    sqlx::query_as!(
        ArtistRow,
        r#"SELECT a.id AS "id!: Id", a.name AS "name!: String",
                  a.sort_name AS "sort_name!: String", a.mbid AS "mbid: String",
                  a.artwork_id AS "artwork_id: Id", a.created_at AS "created_at!: i64",
                  a.updated_at AS "updated_at!: i64"
           FROM artists a WHERE a.id = ?"#,
        id
    )
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Artist not found"))
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
