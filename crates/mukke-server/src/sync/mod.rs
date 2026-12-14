use std::collections::HashMap;
use std::fmt::Write as _;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures_core::Stream;
use mukke_api::Id;
use mukke_api::entities::{
    Album, Artist, Like, LikeKind, Playlist, PlaylistItem, ReplayGain, Track,
};
use mukke_api::sync::{Change, ChangeData, ChangeEntity, ChangeOp, SyncResponse};
use serde::Deserialize;
use sqlx::{Connection, SqlitePool};
use tokio::sync::mpsc;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::Viewer;
use crate::error::ApiError;
use crate::time::now_ms;

const DEFAULT_LIMIT: i64 = 5_000;
const MAX_LIMIT: i64 = 10_000;
const TOMBSTONE_TTL_MS: i64 = 90 * 24 * 60 * 60 * 1000;
const ENTITY_NAMES: [&str; 6] = [
    "artist",
    "album",
    "track",
    "playlist",
    "playlistItem",
    "like",
];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(sync))
}

#[derive(Deserialize)]
struct SyncQuery {
    since: Option<String>,
    limit: Option<String>,
}

#[utoipa::path(
    get,
    path = "/sync",
    params(("since" = i64, Query), ("limit" = Option<i64>, Query)),
    responses((status = 200, body = SyncResponse)),
    tag = "sync"
)]
async fn sync(
    viewer: Viewer,
    State(state): State<AppState>,
    Query(query): Query<SyncQuery>,
) -> Result<Response, ApiError> {
    let since = query
        .since
        .ok_or_else(|| ApiError::bad_request("Missing since"))?
        .parse::<i64>()
        .map_err(|_| ApiError::bad_request("Invalid since"))?
        .max(0);
    let limit = match query.limit.as_deref() {
        None => DEFAULT_LIMIT,
        Some(value) => {
            let parsed = value
                .parse::<i64>()
                .map_err(|_| ApiError::bad_request("Invalid limit"))?;
            if parsed <= 0 {
                return Err(ApiError::bad_request("Invalid limit"));
            }
            parsed.min(MAX_LIMIT)
        }
    };
    let meta = sqlx::query!(
        r#"SELECT (SELECT COALESCE(MAX(seq), 0) FROM changes) AS "server_seq!: i64",
                  COALESCE(
                      (SELECT CAST(value AS INTEGER) FROM settings WHERE key = 'sync_min_seq'),
                      0
                  ) AS "min_seq!: i64""#
    )
    .fetch_one(&state.db.reader)
    .await?;
    if since > 0 && since < meta.min_seq {
        return Ok(Json(SyncResponse {
            reset: true,
            changes: Vec::new(),
            next_since: 0,
            has_more: false,
            server_seq: meta.server_seq,
        })
        .into_response());
    }
    let server_seq = meta.server_seq;
    let pool = state.db.reader.clone();
    let user_id = viewer.user_id;
    let (tx, rx) = mpsc::channel::<Result<Vec<u8>, std::io::Error>>(16);
    let error_tx = tx.clone();
    tokio::spawn(async move {
        if let Err(error) = stream_sync(pool, user_id, since, limit, server_seq, tx).await {
            let _ = error_tx
                .send(Err(std::io::Error::other(error.to_string())))
                .await;
        }
    });
    Response::builder()
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from_stream(BodyStream(rx)))
        .map_err(|error| ApiError::internal(format!("response: {error}")))
}

async fn stream_sync(
    pool: SqlitePool,
    user_id: Option<Id>,
    since: i64,
    limit: i64,
    server_seq: i64,
    tx: mpsc::Sender<Result<Vec<u8>, std::io::Error>>,
) -> Result<(), ApiError> {
    if tx
        .send(Ok(b"{\"reset\":false,\"changes\":[".to_vec()))
        .await
        .is_err()
    {
        return Ok(());
    }
    let fetch_limit = limit + 1;
    let rows = sqlx::query!(
        r#"SELECT seq AS "seq!: i64", entity AS "entity!: String",
                  op AS "op!: String", entity_id AS "entity_id!: String"
           FROM changes
           WHERE seq > ? AND (user_id IS NULL OR user_id = ?)
           ORDER BY seq
           LIMIT ?"#,
        since,
        user_id,
        fetch_limit
    )
    .fetch_all(&pool)
    .await?;
    let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
    let has_more = rows.len() > limit_usize;
    let page = &rows[..rows.len().min(limit_usize)];
    let mut parsed = Vec::with_capacity(page.len());
    let mut groups: [Vec<String>; 6] = std::array::from_fn(|_| Vec::new());
    for row in page {
        let entity = parse_entity(&row.entity)
            .ok_or_else(|| ApiError::internal(format!("unknown change entity {}", row.entity)))?;
        let op = parse_op(&row.op)
            .ok_or_else(|| ApiError::internal(format!("unknown change op {}", row.op)))?;
        if op == ChangeOp::Upsert {
            groups[entity_index(entity)].push(row.entity_id.clone());
        }
        parsed.push((row.seq, entity, op, row.entity_id.clone()));
    }
    let mut loaded: [HashMap<String, ChangeData>; 6] = std::array::from_fn(|_| HashMap::new());
    for (index, ids) in groups.iter().enumerate() {
        if ids.is_empty() {
            continue;
        }
        let changes = load_entities_for(&pool, ENTITY_NAMES[index], ids, user_id).await?;
        for change in changes {
            if let Some(data) = change.data {
                loaded[index].insert(change.id, data);
            }
        }
    }
    let next_since = parsed.last().map_or(since, |last| last.0);
    let mut buf = Vec::with_capacity(32 * 1024);
    let mut first = true;
    for (seq, entity, op, id) in parsed {
        let data = if op == ChangeOp::Upsert {
            loaded[entity_index(entity)].remove(&id)
        } else {
            None
        };
        let change = Change {
            seq,
            entity,
            op,
            id,
            data,
        };
        if first {
            first = false;
        } else {
            buf.push(b',');
        }
        if let Err(error) = serde_json::to_writer(&mut buf, &change) {
            let _ = tx.send(Err(std::io::Error::other(error))).await;
            return Ok(());
        }
        if buf.len() >= 32 * 1024 {
            if tx.send(Ok(std::mem::take(&mut buf))).await.is_err() {
                return Ok(());
            }
            tokio::task::yield_now().await;
        }
    }
    let footer =
        format!("],\"nextSince\":{next_since},\"hasMore\":{has_more},\"serverSeq\":{server_seq}}}");
    buf.extend_from_slice(footer.as_bytes());
    let _ = tx.send(Ok(buf)).await;
    Ok(())
}

struct BodyStream(mpsc::Receiver<Result<Vec<u8>, std::io::Error>>);

impl Stream for BodyStream {
    type Item = Result<Vec<u8>, std::io::Error>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.get_mut().0.poll_recv(cx)
    }
}

fn parse_entity(value: &str) -> Option<ChangeEntity> {
    match value {
        "artist" => Some(ChangeEntity::Artist),
        "album" => Some(ChangeEntity::Album),
        "track" => Some(ChangeEntity::Track),
        "playlist" => Some(ChangeEntity::Playlist),
        "playlistItem" => Some(ChangeEntity::PlaylistItem),
        "like" => Some(ChangeEntity::Like),
        _ => None,
    }
}

fn parse_op(value: &str) -> Option<ChangeOp> {
    match value {
        "upsert" => Some(ChangeOp::Upsert),
        "delete" => Some(ChangeOp::Delete),
        _ => None,
    }
}

fn entity_index(entity: ChangeEntity) -> usize {
    match entity {
        ChangeEntity::Artist => 0,
        ChangeEntity::Album => 1,
        ChangeEntity::Track => 2,
        ChangeEntity::Playlist => 3,
        ChangeEntity::PlaylistItem => 4,
        ChangeEntity::Like => 5,
    }
}

fn hex_keys(ids: &[String]) -> String {
    let keys = ids
        .iter()
        .map(|id| id.replace('-', "").to_ascii_lowercase())
        .collect::<Vec<_>>();
    serde_json::to_string(&keys).unwrap_or_else(|_| "[]".to_owned())
}

fn like_keys(ids: &[String]) -> String {
    let keys = ids
        .iter()
        .map(|id| match id.split_once(':') {
            Some((kind, item)) => {
                format!("{kind}:{}", item.replace('-', "").to_ascii_lowercase())
            }
            None => id.replace('-', "").to_ascii_lowercase(),
        })
        .collect::<Vec<_>>();
    serde_json::to_string(&keys).unwrap_or_else(|_| "[]".to_owned())
}

fn like_kind_name(kind: LikeKind) -> &'static str {
    match kind {
        LikeKind::Track => "track",
        LikeKind::Album => "album",
        LikeKind::Artist => "artist",
    }
}

fn upsert(entity: ChangeEntity, id: String, data: ChangeData) -> Change {
    Change {
        seq: 0,
        entity,
        op: ChangeOp::Upsert,
        id,
        data: Some(data),
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub async fn load_entities(
    db: &SqlitePool,
    entity: &str,
    ids: &[String],
) -> Result<Vec<Change>, sqlx::Error> {
    load_entities_for(db, entity, ids, None).await
}

async fn load_entities_for(
    db: &SqlitePool,
    entity: &str,
    ids: &[String],
    user_id: Option<Id>,
) -> Result<Vec<Change>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let keys = match entity {
        "like" => like_keys(ids),
        _ => hex_keys(ids),
    };
    match entity {
        "artist" => {
            let rows = sqlx::query!(
                r#"SELECT a.id AS "id!: Id", a.name AS "name!: String",
                          a.sort_name AS "sort_name!: String", a.mbid AS "mbid: String",
                          a.artwork_id AS "artwork_id: Id",
                          a.created_at AS "created_at!: i64",
                          a.updated_at AS "updated_at!: i64"
                   FROM artists a
                   WHERE a.id IN (SELECT unhex(value) FROM json_each(?))"#,
                keys
            )
            .fetch_all(db)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    let id = row.id.to_string();
                    let dto = Artist {
                        id: row.id,
                        name: row.name,
                        sort_name: row.sort_name,
                        mbid: row.mbid,
                        artwork_id: row.artwork_id,
                        created_at: row.created_at,
                        updated_at: row.updated_at,
                    };
                    upsert(ChangeEntity::Artist, id, ChangeData::Artist(dto))
                })
                .collect())
        }
        "album" => {
            let rows = sqlx::query!(
                r#"SELECT a.id AS "id!: Id", a.title AS "title!: String",
                          a.sort_title AS "sort_title!: String",
                          a.artist_id AS "artist_id!: Id", a.year AS "year: i64",
                          a.release_type AS "release_type: String",
                          a.mbid AS "mbid: String", a.artwork_id AS "artwork_id: Id",
                          a.created_at AS "created_at!: i64",
                          a.updated_at AS "updated_at!: i64"
                   FROM albums a
                   WHERE a.id IN (SELECT unhex(value) FROM json_each(?))"#,
                keys
            )
            .fetch_all(db)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    let id = row.id.to_string();
                    let dto = Album {
                        id: row.id,
                        title: row.title,
                        sort_title: row.sort_title,
                        artist_id: row.artist_id,
                        year: row.year,
                        release_type: row.release_type,
                        mbid: row.mbid,
                        artwork_id: row.artwork_id,
                        created_at: row.created_at,
                        updated_at: row.updated_at,
                    };
                    upsert(ChangeEntity::Album, id, ChangeData::Album(dto))
                })
                .collect())
        }
        "track" => {
            let rows = sqlx::query!(
                r#"SELECT t.id AS "id!: Id", t.album_id AS "album_id!: Id",
                          t.title AS "title!: String", t.sort_title AS "sort_title!: String",
                          t.disc_no AS "disc_no!: i64", t.track_no AS "track_no: i64",
                          t.duration_ms AS "duration_ms!: i64",
                          t.format AS "format!: String", t.sample_rate AS "sample_rate!: i64",
                          t.channels AS "channels!: i64", t.bitrate AS "bitrate: i64",
                          t.content_hash AS "content_hash!: Vec<u8>",
                          t.artwork_id AS "artwork_id: Id", t.has_lyrics AS "has_lyrics!: i64",
                          t.rg_track_gain AS "rg_track_gain: f64",
                          t.rg_track_peak AS "rg_track_peak: f64",
                          t.rg_album_gain AS "rg_album_gain: f64",
                          t.rg_album_peak AS "rg_album_peak: f64",
                          t.mbid AS "mbid: String", t.isrc AS "isrc: String",
                          t.genre AS "genre: String", t.added_at AS "added_at!: i64",
                          t.updated_at AS "updated_at!: i64"
                   FROM tracks t
                   WHERE t.id IN (SELECT unhex(value) FROM json_each(?))"#,
                keys
            )
            .fetch_all(db)
            .await?;
            let artist_rows = sqlx::query!(
                r#"SELECT ta.track_id AS "track_id!: Id",
                          ta.artist_id AS "artist_id!: Id"
                   FROM track_artists ta
                   WHERE ta.track_id IN (SELECT unhex(value) FROM json_each(?))
                   ORDER BY ta.track_id, ta.position"#,
                keys
            )
            .fetch_all(db)
            .await?;
            let mut artist_ids: HashMap<Id, Vec<Id>> = HashMap::new();
            for row in artist_rows {
                artist_ids
                    .entry(row.track_id)
                    .or_default()
                    .push(row.artist_id);
            }
            Ok(rows
                .into_iter()
                .map(|row| {
                    let id = row.id;
                    let dto = Track {
                        id,
                        album_id: row.album_id,
                        artist_ids: artist_ids.remove(&id).unwrap_or_default(),
                        title: row.title,
                        sort_title: row.sort_title,
                        disc_no: row.disc_no,
                        track_no: row.track_no,
                        duration_ms: row.duration_ms,
                        format: row.format,
                        sample_rate: row.sample_rate,
                        channels: row.channels,
                        bitrate: row.bitrate,
                        content_hash: hex_encode(&row.content_hash),
                        artwork_id: row.artwork_id,
                        has_lyrics: row.has_lyrics != 0,
                        replay_gain: ReplayGain {
                            track_gain: row.rg_track_gain,
                            track_peak: row.rg_track_peak,
                            album_gain: row.rg_album_gain,
                            album_peak: row.rg_album_peak,
                        },
                        mbid: row.mbid,
                        isrc: row.isrc,
                        genre: row.genre,
                        added_at: row.added_at,
                        updated_at: row.updated_at,
                    };
                    upsert(ChangeEntity::Track, id.to_string(), ChangeData::Track(dto))
                })
                .collect())
        }
        "playlist" => {
            let rows = sqlx::query!(
                r#"SELECT id AS "id!: Id", name AS "name!: String",
                          description AS "description!: String",
                          created_at AS "created_at!: i64", updated_at AS "updated_at!: i64"
                   FROM playlists
                   WHERE id IN (SELECT unhex(value) FROM json_each(?))"#,
                keys
            )
            .fetch_all(db)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    let id = row.id.to_string();
                    let dto = Playlist {
                        id: row.id,
                        name: row.name,
                        description: row.description,
                        created_at: row.created_at,
                        updated_at: row.updated_at,
                    };
                    upsert(ChangeEntity::Playlist, id, ChangeData::Playlist(dto))
                })
                .collect())
        }
        "playlistItem" => {
            let rows = sqlx::query!(
                r#"SELECT id AS "id!: Id", playlist_id AS "playlist_id!: Id",
                          track_id AS "track_id!: Id", position AS "position!: String",
                          added_at AS "added_at!: i64"
                   FROM playlist_items
                   WHERE id IN (SELECT unhex(value) FROM json_each(?))"#,
                keys
            )
            .fetch_all(db)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    let id = row.id.to_string();
                    let dto = PlaylistItem {
                        id: row.id,
                        playlist_id: row.playlist_id,
                        track_id: row.track_id,
                        position: row.position,
                        added_at: row.added_at,
                    };
                    upsert(
                        ChangeEntity::PlaylistItem,
                        id,
                        ChangeData::PlaylistItem(dto),
                    )
                })
                .collect())
        }
        "like" => {
            let rows = sqlx::query!(
                r#"SELECT kind AS "kind!: LikeKind", item_id AS "item_id!: Id",
                          created_at AS "created_at!: i64"
                   FROM likes
                   WHERE (? IS NULL OR user_id = ?)
                     AND (kind || ':' || lower(hex(item_id)))
                         IN (SELECT value FROM json_each(?))"#,
                user_id,
                user_id,
                keys
            )
            .fetch_all(db)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    let id = format!("{}:{}", like_kind_name(row.kind), row.item_id);
                    let dto = Like {
                        kind: row.kind,
                        item_id: row.item_id,
                        created_at: row.created_at,
                    };
                    upsert(ChangeEntity::Like, id, ChangeData::Like(dto))
                })
                .collect())
        }
        _ => Ok(Vec::new()),
    }
}

pub async fn compact(state: &AppState) -> anyhow::Result<()> {
    let cutoff = now_ms() - TOMBSTONE_TTL_MS;
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    sqlx::query!("DELETE FROM changes WHERE op = 'delete' AND at < ?", cutoff)
        .execute(&mut *tx)
        .await?;
    let min_seq: i64 = sqlx::query_scalar!(
        r#"SELECT COALESCE(
                      MIN(seq),
                      (SELECT seq FROM sqlite_sequence WHERE name = 'changes'),
                      0
                  ) AS "min_seq!: i64"
           FROM changes"#
    )
    .fetch_one(&mut *tx)
    .await?;
    let min_seq_text = min_seq.to_string();
    sqlx::query!(
        "INSERT INTO settings (key, value) VALUES ('sync_min_seq', ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        min_seq_text
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    compact(state).await?;
    let state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(24 * 60 * 60));
        interval.tick().await;
        loop {
            interval.tick().await;
            if let Err(error) = compact(&state).await {
                tracing::warn!(%error, "sync compaction failed");
            }
        }
    });
    Ok(())
}
