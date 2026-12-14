use std::collections::{HashMap, HashSet};

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use mukke_api::entities::{Like, LikeKind, Playlist, PlaylistItem};
use mukke_api::playlists::{
    AddPlaylistItems, CreatePlaylist, HistoryItem, HistoryPage, MovePlaylistItems, PlayReport,
    RemovePlaylistItems, StatsRange, TopKind, TopStat, UpdatePlaylist,
};
use serde::Deserialize;
use sqlx::{Connection, SqliteConnection};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::UserAuth;
use crate::changes;
use crate::error::ApiError;
use crate::id::Id;
use crate::time::now_ms;

mod fractional;

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 500;
const DAY_MS: i64 = 86_400_000;

#[derive(sqlx::FromRow)]
struct ItemRow {
    id: Id,
    playlist_id: Id,
    track_id: Id,
    position: String,
    added_at: i64,
}

impl ItemRow {
    fn into_dto(self) -> PlaylistItem {
        PlaylistItem {
            id: self.id,
            playlist_id: self.playlist_id,
            track_id: self.track_id,
            position: self.position,
            added_at: self.added_at,
        }
    }
}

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

fn user_id(auth: &UserAuth) -> Result<Id, ApiError> {
    auth.0.user_id.ok_or(ApiError::Unauthorized)
}

fn require_v7(id: Id) -> Result<(), ApiError> {
    if id.0.get_version_num() != 7 {
        return Err(ApiError::bad_request("Id must be a UUIDv7"));
    }
    Ok(())
}

fn like_kind_str(kind: LikeKind) -> &'static str {
    match kind {
        LikeKind::Track => "track",
        LikeKind::Album => "album",
        LikeKind::Artist => "artist",
    }
}

async fn require_owner(
    tx: &mut SqliteConnection,
    playlist_id: Id,
    owner: Id,
) -> Result<(), ApiError> {
    let found = sqlx::query_scalar!(
        r#"SELECT owner_id AS "owner_id!: Id" FROM playlists WHERE id = ?"#,
        playlist_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    match found {
        Some(found) if found == owner => Ok(()),
        _ => Err(ApiError::not_found("Playlist not found")),
    }
}

async fn fetch_items(
    tx: &mut SqliteConnection,
    playlist_id: Id,
) -> Result<Vec<PlaylistItem>, sqlx::Error> {
    let rows = sqlx::query_as!(
        ItemRow,
        r#"SELECT id AS "id!: Id", playlist_id AS "playlist_id!: Id",
                  track_id AS "track_id!: Id", position AS "position!: String",
                  added_at AS "added_at!: i64"
           FROM playlist_items WHERE playlist_id = ? ORDER BY position ASC"#,
        playlist_id
    )
    .fetch_all(&mut *tx)
    .await?;
    Ok(rows.into_iter().map(ItemRow::into_dto).collect())
}

async fn existing_ids(
    tx: &mut SqliteConnection,
    table: &str,
    ids: &[Id],
) -> Result<HashSet<Id>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    let mut query = sqlx::QueryBuilder::new(format!("SELECT id FROM {table} WHERE id IN ("));
    {
        let mut separated = query.separated(", ");
        for id in ids {
            separated.push_bind(*id);
        }
    }
    query.push(")");
    let rows: Vec<Id> = query.build_query_scalar().fetch_all(&mut *tx).await?;
    Ok(rows.into_iter().collect())
}

async fn insert_items(
    tx: &mut SqliteConnection,
    items: &[PlaylistItem],
) -> Result<(), sqlx::Error> {
    for chunk in items.chunks(500) {
        let mut query = sqlx::QueryBuilder::new(
            "INSERT INTO playlist_items (id, playlist_id, track_id, position, added_at) ",
        );
        query.push_values(chunk, |mut row, item| {
            row.push_bind(item.id)
                .push_bind(item.playlist_id)
                .push_bind(item.track_id)
                .push_bind(item.position.clone())
                .push_bind(item.added_at);
        });
        query.build().execute(&mut *tx).await?;
    }
    Ok(())
}

fn is_foreign_key(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Database(database) => database.code().as_deref() == Some("787"),
        _ => false,
    }
}

// Bulk equivalent of changes::record, one round trip per chunk for large playlists.
async fn record_many(
    tx: &mut SqliteConnection,
    entity: &str,
    entity_ids: &[String],
    op: &str,
    owner: Id,
    at: i64,
) -> Result<Option<i64>, sqlx::Error> {
    if entity_ids.is_empty() {
        return Ok(None);
    }
    for chunk in entity_ids.chunks(500) {
        let mut query = sqlx::QueryBuilder::new(
            "INSERT OR REPLACE INTO changes (entity, entity_id, op, user_id, at) ",
        );
        query.push_values(chunk, |mut row, id| {
            row.push_bind(entity)
                .push_bind(id.as_str())
                .push_bind(op)
                .push_bind(owner)
                .push_bind(at);
        });
        query.build().execute(&mut *tx).await?;
    }
    let seq = sqlx::query_scalar!(r#"SELECT last_insert_rowid() AS "seq!: i64""#)
        .fetch_one(&mut *tx)
        .await?;
    Ok(Some(seq))
}

async fn playlist_has_long_key(
    tx: &mut SqliteConnection,
    playlist_id: Id,
) -> Result<bool, sqlx::Error> {
    let max: Option<i64> = sqlx::query_scalar!(
        r#"SELECT MAX(length(position)) AS "max: i64" FROM playlist_items WHERE playlist_id = ?"#,
        playlist_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let limit = i64::try_from(fractional::MAX_KEY_LEN).unwrap_or(i64::MAX);
    Ok(max.is_some_and(|length| length > limit))
}

async fn rebalance_playlist(
    tx: &mut SqliteConnection,
    owner: Id,
    playlist_id: Id,
) -> Result<(HashMap<Id, String>, Vec<i64>), sqlx::Error> {
    let items = fetch_items(&mut *tx, playlist_id).await?;
    sqlx::query!(
        "UPDATE playlist_items SET position = 'temp:' || hex(id) WHERE playlist_id = ?",
        playlist_id
    )
    .execute(&mut *tx)
    .await?;
    let mut previous: Option<String> = None;
    let mut positions = HashMap::with_capacity(items.len());
    let mut ids = Vec::with_capacity(items.len());
    for item in &items {
        let position = fractional::between(previous.as_deref(), None);
        previous = Some(position.clone());
        sqlx::query!(
            "UPDATE playlist_items SET position = ? WHERE id = ?",
            position,
            item.id
        )
        .execute(&mut *tx)
        .await?;
        positions.insert(item.id, position);
        ids.push(item.id.to_string());
    }
    let seq = record_many(&mut *tx, "playlistItem", &ids, "upsert", owner, now_ms()).await?;
    let mut seqs = Vec::new();
    if let Some(seq) = seq {
        seqs.push(seq);
    }
    Ok((positions, seqs))
}

async fn touch_playlist(
    tx: &mut SqliteConnection,
    owner: Id,
    playlist_id: Id,
    now: i64,
) -> Result<i64, sqlx::Error> {
    sqlx::query!(
        "UPDATE playlists SET updated_at = ? WHERE id = ?",
        now,
        playlist_id
    )
    .execute(&mut *tx)
    .await?;
    changes::record(
        &mut *tx,
        "playlist",
        &playlist_id.to_string(),
        "upsert",
        Some(owner),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/playlists",
    request_body = CreatePlaylist,
    responses((status = 200, body = Playlist)),
    tag = "playlists"
)]
async fn create_playlist(
    State(state): State<AppState>,
    auth: UserAuth,
    Json(body): Json<CreatePlaylist>,
) -> Result<Json<Playlist>, ApiError> {
    let owner = user_id(&auth)?;
    let id = match body.id {
        Some(id) => {
            require_v7(id)?;
            id
        }
        None => Id::new(),
    };
    let now = now_ms();
    let description = body.description.unwrap_or_default();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    if body.id.is_some() {
        let exists =
            sqlx::query_scalar!(r#"SELECT id AS "id!: Id" FROM playlists WHERE id = ?"#, id)
                .fetch_optional(&mut *tx)
                .await?;
        if exists.is_some() {
            return Err(ApiError::conflict("Playlist id already exists"));
        }
    }
    sqlx::query!(
        "INSERT INTO playlists (id, owner_id, name, description, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        id,
        owner,
        body.name,
        description,
        now,
        now
    )
    .execute(&mut *tx)
    .await?;
    let seq = changes::record(&mut tx, "playlist", &id.to_string(), "upsert", Some(owner)).await?;
    tx.commit().await?;
    drop(writer);
    state.bus.changed(seq, Some(owner));
    Ok(Json(Playlist {
        id,
        name: body.name,
        description,
        created_at: now,
        updated_at: now,
    }))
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
    State(state): State<AppState>,
    auth: UserAuth,
    Path(id): Path<Id>,
    Json(body): Json<UpdatePlaylist>,
) -> Result<Json<Playlist>, ApiError> {
    let owner = user_id(&auth)?;
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    let existing = sqlx::query!(
        r#"SELECT name AS "name!: String", description AS "description!: String",
                  created_at AS "created_at!: i64"
           FROM playlists WHERE id = ? AND owner_id = ?"#,
        id,
        owner
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Playlist not found"))?;
    let name = body.name.unwrap_or(existing.name);
    let description = body.description.unwrap_or(existing.description);
    sqlx::query!(
        "UPDATE playlists SET name = ?, description = ?, updated_at = ? WHERE id = ?",
        name,
        description,
        now,
        id
    )
    .execute(&mut *tx)
    .await?;
    let seq = changes::record(&mut tx, "playlist", &id.to_string(), "upsert", Some(owner)).await?;
    tx.commit().await?;
    drop(writer);
    state.bus.changed(seq, Some(owner));
    Ok(Json(Playlist {
        id,
        name,
        description,
        created_at: existing.created_at,
        updated_at: now,
    }))
}

#[utoipa::path(
    delete,
    path = "/playlists/{id}",
    params(("id" = Id, Path)),
    responses((status = 204)),
    tag = "playlists"
)]
async fn delete_playlist(
    State(state): State<AppState>,
    auth: UserAuth,
    Path(id): Path<Id>,
) -> Result<StatusCode, ApiError> {
    let owner = user_id(&auth)?;
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    require_owner(&mut tx, id, owner).await?;
    let item_ids = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM playlist_items WHERE playlist_id = ?"#,
        id
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM playlists WHERE id = ? AND owner_id = ?",
        id,
        owner
    )
    .execute(&mut *tx)
    .await?;
    let item_ids: Vec<String> = item_ids.into_iter().map(|id| id.to_string()).collect();
    record_many(
        &mut tx,
        "playlistItem",
        &item_ids,
        "delete",
        owner,
        now_ms(),
    )
    .await?;
    let seq = changes::record(&mut tx, "playlist", &id.to_string(), "delete", Some(owner)).await?;
    tx.commit().await?;
    drop(writer);
    state.bus.changed(seq, Some(owner));
    Ok(StatusCode::NO_CONTENT)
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
    State(state): State<AppState>,
    auth: UserAuth,
    Path(playlist_id): Path<Id>,
    Json(body): Json<AddPlaylistItems>,
) -> Result<Json<Vec<PlaylistItem>>, ApiError> {
    let owner = user_id(&auth)?;
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    require_owner(&mut tx, playlist_id, owner).await?;
    if let Some(ids) = &body.item_ids
        && ids.len() != body.track_ids.len()
    {
        return Err(ApiError::bad_request("itemIds length must match trackIds"));
    }
    if body.track_ids.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let item_ids = match body.item_ids {
        Some(ids) => {
            let mut seen = HashSet::with_capacity(ids.len());
            for id in &ids {
                require_v7(*id)?;
                if !seen.insert(*id) {
                    return Err(ApiError::bad_request("Duplicate item id"));
                }
            }
            let existing = existing_ids(&mut tx, "playlist_items", &ids).await?;
            if !existing.is_empty() {
                return Err(ApiError::conflict("Item id already exists"));
            }
            ids
        }
        None => body.track_ids.iter().map(|_| Id::new()).collect(),
    };
    let count = body.track_ids.len();
    let mut positions = Vec::with_capacity(count);
    match body.after_item_id {
        None => {
            let last = sqlx::query_scalar!(
                r#"SELECT position AS "position!: String" FROM playlist_items
                   WHERE playlist_id = ? ORDER BY position DESC LIMIT 1"#,
                playlist_id
            )
            .fetch_optional(&mut *tx)
            .await?;
            let mut previous = last;
            for _ in 0..count {
                let key = fractional::between(previous.as_deref(), None);
                previous = Some(key.clone());
                positions.push(key);
            }
        }
        Some(None) => {
            let first = sqlx::query_scalar!(
                r#"SELECT position AS "position!: String" FROM playlist_items
                   WHERE playlist_id = ? ORDER BY position ASC LIMIT 1"#,
                playlist_id
            )
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(mut upper) = first {
                let mut generated = Vec::with_capacity(count);
                for _ in 0..count {
                    let key = fractional::between(None, Some(&upper));
                    upper.clone_from(&key);
                    generated.push(key);
                }
                generated.reverse();
                positions = generated;
            } else {
                let mut previous: Option<String> = None;
                for _ in 0..count {
                    let key = fractional::between(previous.as_deref(), None);
                    previous = Some(key.clone());
                    positions.push(key);
                }
            }
        }
        Some(Some(anchor_id)) => {
            let anchor = sqlx::query_scalar!(
                r#"SELECT position AS "position!: String" FROM playlist_items
                   WHERE id = ? AND playlist_id = ?"#,
                anchor_id,
                playlist_id
            )
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| ApiError::not_found("Playlist item not found"))?;
            let next = sqlx::query_scalar!(
                r#"SELECT position AS "position!: String" FROM playlist_items
                   WHERE playlist_id = ? AND position > ? ORDER BY position ASC LIMIT 1"#,
                playlist_id,
                anchor
            )
            .fetch_optional(&mut *tx)
            .await?;
            let mut previous = anchor;
            for _ in 0..count {
                let key = fractional::between(Some(&previous), next.as_deref());
                previous.clone_from(&key);
                positions.push(key);
            }
        }
    }
    let now = now_ms();
    let mut items: Vec<PlaylistItem> = body
        .track_ids
        .iter()
        .zip(item_ids)
        .zip(positions)
        .map(|((track_id, id), position)| PlaylistItem {
            id,
            playlist_id,
            track_id: *track_id,
            position,
            added_at: now,
        })
        .collect();
    if let Err(error) = insert_items(&mut tx, &items).await {
        if is_foreign_key(&error) {
            tx.rollback().await?;
            return Err(ApiError::not_found("Track not found"));
        }
        return Err(error.into());
    }
    let item_change_ids: Vec<String> = items.iter().map(|item| item.id.to_string()).collect();
    record_many(
        &mut tx,
        "playlistItem",
        &item_change_ids,
        "upsert",
        owner,
        now,
    )
    .await?;
    let mut seqs = vec![touch_playlist(&mut tx, owner, playlist_id, now).await?];
    if playlist_has_long_key(&mut tx, playlist_id).await? {
        let (new_positions, rebalance_seqs) =
            rebalance_playlist(&mut tx, owner, playlist_id).await?;
        seqs.extend(rebalance_seqs);
        for item in &mut items {
            if let Some(position) = new_positions.get(&item.id) {
                item.position = position.clone();
            }
        }
    }
    tx.commit().await?;
    drop(writer);
    if let Some(seq) = seqs.into_iter().max() {
        state.bus.changed(seq, Some(owner));
    }
    Ok(Json(items))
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
    State(state): State<AppState>,
    auth: UserAuth,
    Path(playlist_id): Path<Id>,
    Json(body): Json<MovePlaylistItems>,
) -> Result<Json<Vec<PlaylistItem>>, ApiError> {
    let owner = user_id(&auth)?;
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    require_owner(&mut tx, playlist_id, owner).await?;
    let after = body
        .after_item_id
        .ok_or_else(|| ApiError::bad_request("Missing afterItemId"))?;
    let moving_set: HashSet<Id> = body.item_ids.iter().copied().collect();
    if moving_set.len() != body.item_ids.len() {
        return Err(ApiError::bad_request("Duplicate item id"));
    }
    let all = fetch_items(&mut tx, playlist_id).await?;
    let existing: HashMap<Id, PlaylistItem> =
        all.iter().map(|item| (item.id, item.clone())).collect();
    for id in &body.item_ids {
        if !existing.contains_key(id) {
            return Err(ApiError::not_found("Playlist item not found"));
        }
    }
    if let Some(anchor_id) = after {
        if moving_set.contains(&anchor_id) {
            return Err(ApiError::bad_request("Cannot move items after themselves"));
        }
        if !existing.contains_key(&anchor_id) {
            return Err(ApiError::not_found("Playlist item not found"));
        }
    }
    if body.item_ids.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let remaining: Vec<PlaylistItem> = all
        .into_iter()
        .filter(|item| !moving_set.contains(&item.id))
        .collect();
    let insert_index = match after {
        None => 0,
        Some(anchor_id) => remaining
            .iter()
            .position(|item| item.id == anchor_id)
            .map_or(remaining.len(), |index| index + 1),
    };
    let next_bound = remaining
        .get(insert_index)
        .map(|item| item.position.clone());
    let mut previous = insert_index
        .checked_sub(1)
        .and_then(|index| remaining.get(index))
        .map(|item| item.position.clone());
    let mut moved: Vec<PlaylistItem> = body
        .item_ids
        .iter()
        .map(|id| existing.get(id).cloned().expect("checked above"))
        .collect();
    for item in &mut moved {
        let key = fractional::between(previous.as_deref(), next_bound.as_deref());
        item.position.clone_from(&key);
        previous = Some(key);
    }
    for item in &moved {
        sqlx::query!(
            "UPDATE playlist_items SET position = 'temp:' || hex(id)
             WHERE playlist_id = ? AND id = ?",
            playlist_id,
            item.id
        )
        .execute(&mut *tx)
        .await?;
    }
    for item in &moved {
        sqlx::query!(
            "UPDATE playlist_items SET position = ? WHERE id = ?",
            item.position,
            item.id
        )
        .execute(&mut *tx)
        .await?;
    }
    let now = now_ms();
    let item_change_ids: Vec<String> = moved.iter().map(|item| item.id.to_string()).collect();
    record_many(
        &mut tx,
        "playlistItem",
        &item_change_ids,
        "upsert",
        owner,
        now,
    )
    .await?;
    let mut seqs = vec![touch_playlist(&mut tx, owner, playlist_id, now).await?];
    if playlist_has_long_key(&mut tx, playlist_id).await? {
        let (new_positions, rebalance_seqs) =
            rebalance_playlist(&mut tx, owner, playlist_id).await?;
        seqs.extend(rebalance_seqs);
        for item in &mut moved {
            if let Some(position) = new_positions.get(&item.id) {
                item.position = position.clone();
            }
        }
    }
    tx.commit().await?;
    drop(writer);
    if let Some(seq) = seqs.into_iter().max() {
        state.bus.changed(seq, Some(owner));
    }
    Ok(Json(moved))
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
    State(state): State<AppState>,
    auth: UserAuth,
    Path(playlist_id): Path<Id>,
    Json(body): Json<RemovePlaylistItems>,
) -> Result<StatusCode, ApiError> {
    let owner = user_id(&auth)?;
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    require_owner(&mut tx, playlist_id, owner).await?;
    let mut removed = Vec::new();
    for item_id in body.item_ids {
        let result = sqlx::query!(
            "DELETE FROM playlist_items WHERE id = ? AND playlist_id = ?",
            item_id,
            playlist_id
        )
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() > 0 {
            removed.push(item_id.to_string());
        }
    }
    let mut seq = None;
    if !removed.is_empty() {
        let now = now_ms();
        record_many(&mut tx, "playlistItem", &removed, "delete", owner, now).await?;
        seq = Some(touch_playlist(&mut tx, owner, playlist_id, now).await?);
    }
    tx.commit().await?;
    drop(writer);
    if let Some(seq) = seq {
        state.bus.changed(seq, Some(owner));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/likes/{kind}/{itemId}",
    params(("kind" = LikeKind, Path), ("itemId" = Id, Path)),
    responses((status = 200, body = Like)),
    tag = "playlists"
)]
async fn put_like(
    State(state): State<AppState>,
    auth: UserAuth,
    Path((kind, item_id)): Path<(LikeKind, Id)>,
) -> Result<Json<Like>, ApiError> {
    let owner = user_id(&auth)?;
    let kind_str = like_kind_str(kind);
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    let inserted = sqlx::query!(
        "INSERT OR IGNORE INTO likes (user_id, kind, item_id, created_at) VALUES (?, ?, ?, ?)",
        owner,
        kind_str,
        item_id,
        now
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let created_at = if inserted > 0 {
        let seq = changes::record(
            &mut tx,
            "like",
            &format!("{kind_str}:{item_id}"),
            "upsert",
            Some(owner),
        )
        .await?;
        tx.commit().await?;
        drop(writer);
        state.bus.changed(seq, Some(owner));
        now
    } else {
        let created_at = sqlx::query_scalar!(
            r#"SELECT created_at AS "created_at!: i64" FROM likes
               WHERE user_id = ? AND kind = ? AND item_id = ?"#,
            owner,
            kind_str,
            item_id
        )
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        created_at
    };
    Ok(Json(Like {
        kind,
        item_id,
        created_at,
    }))
}

#[utoipa::path(
    delete,
    path = "/likes/{kind}/{itemId}",
    params(("kind" = LikeKind, Path), ("itemId" = Id, Path)),
    responses((status = 204)),
    tag = "playlists"
)]
async fn delete_like(
    State(state): State<AppState>,
    auth: UserAuth,
    Path((kind, item_id)): Path<(LikeKind, Id)>,
) -> Result<StatusCode, ApiError> {
    let owner = user_id(&auth)?;
    let kind_str = like_kind_str(kind);
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    let result = sqlx::query!(
        "DELETE FROM likes WHERE user_id = ? AND kind = ? AND item_id = ?",
        owner,
        kind_str,
        item_id
    )
    .execute(&mut *tx)
    .await?;
    let mut seq = None;
    if result.rows_affected() > 0 {
        seq = Some(
            changes::record(
                &mut tx,
                "like",
                &format!("{kind_str}:{item_id}"),
                "delete",
                Some(owner),
            )
            .await?,
        );
    }
    tx.commit().await?;
    drop(writer);
    if let Some(seq) = seq {
        state.bus.changed(seq, Some(owner));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/plays",
    request_body = PlayReport,
    responses((status = 204)),
    tag = "playlists"
)]
async fn report_play(
    State(state): State<AppState>,
    auth: UserAuth,
    Json(body): Json<PlayReport>,
) -> Result<StatusCode, ApiError> {
    let owner = user_id(&auth)?;
    if body.played_ms < 0 {
        return Err(ApiError::bad_request("playedMs must not be negative"));
    }
    let mut writer = state.db.writer.lock().await;
    let duration = sqlx::query_scalar!(
        r#"SELECT duration_ms AS "duration_ms!: i64" FROM tracks WHERE id = ?"#,
        body.track_id
    )
    .fetch_optional(&mut *writer)
    .await?
    .ok_or_else(|| ApiError::not_found("Track not found"))?;
    if body.played_ms > duration.saturating_add(5000) {
        return Err(ApiError::bad_request(
            "playedMs exceeds track duration by more than 5 s",
        ));
    }
    let play_id = Id::new();
    let completed = i64::from(body.completed);
    sqlx::query!(
        "INSERT INTO plays (id, user_id, track_id, device_id, started_at, played_ms, completed)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        play_id,
        owner,
        body.track_id,
        auth.0.device_id,
        body.started_at,
        body.played_ms,
        completed
    )
    .execute(&mut *writer)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct HistoryQuery {
    before: Option<String>,
    limit: Option<String>,
}

fn parse_limit(raw: Option<&str>) -> Result<u32, ApiError> {
    let Some(raw) = raw.filter(|value| !value.is_empty()) else {
        return Ok(DEFAULT_LIMIT);
    };
    raw.parse::<u32>()
        .map(|limit| limit.min(MAX_LIMIT))
        .map_err(|_| ApiError::bad_request("Invalid limit"))
}

fn parse_cursor(raw: &str) -> Result<(i64, Option<Id>), ApiError> {
    if let Some((timestamp, id)) = raw.split_once(':') {
        let timestamp = timestamp
            .parse::<i64>()
            .map_err(|_| ApiError::bad_request("Invalid cursor"))?;
        let id = id
            .parse::<Id>()
            .map_err(|_| ApiError::bad_request("Invalid cursor"))?;
        Ok((timestamp, Some(id)))
    } else {
        let timestamp = raw
            .parse::<i64>()
            .map_err(|_| ApiError::bad_request("Invalid cursor"))?;
        Ok((timestamp, None))
    }
}

#[derive(sqlx::FromRow)]
struct PlayRow {
    id: Id,
    track_id: Id,
    started_at: i64,
    played_ms: i64,
    completed: i64,
}

#[utoipa::path(
    get,
    path = "/history",
    params(("before" = Option<String>, Query), ("limit" = Option<u32>, Query)),
    responses((status = 200, body = HistoryPage)),
    tag = "playlists"
)]
async fn history(
    State(state): State<AppState>,
    auth: UserAuth,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<HistoryPage>, ApiError> {
    let owner = user_id(&auth)?;
    let limit = parse_limit(query.limit.as_deref())?;
    let fetch = i64::from(limit) + 1;
    let rows = match query.before.as_deref().filter(|value| !value.is_empty()) {
        None => {
            sqlx::query_as!(
                PlayRow,
                r#"SELECT id AS "id!: Id", track_id AS "track_id!: Id",
                          started_at AS "started_at!: i64", played_ms AS "played_ms!: i64",
                          completed AS "completed!: i64"
                   FROM plays WHERE user_id = ?
                   ORDER BY started_at DESC, id DESC LIMIT ?"#,
                owner,
                fetch
            )
            .fetch_all(&state.db.reader)
            .await?
        }
        Some(raw) => {
            let (timestamp, id) = parse_cursor(raw)?;
            if let Some(cursor_id) = id {
                sqlx::query_as!(
                    PlayRow,
                    r#"SELECT id AS "id!: Id", track_id AS "track_id!: Id",
                              started_at AS "started_at!: i64", played_ms AS "played_ms!: i64",
                              completed AS "completed!: i64"
                       FROM plays
                       WHERE user_id = ? AND (started_at < ? OR (started_at = ? AND id < ?))
                       ORDER BY started_at DESC, id DESC LIMIT ?"#,
                    owner,
                    timestamp,
                    timestamp,
                    cursor_id,
                    fetch
                )
                .fetch_all(&state.db.reader)
                .await?
            } else {
                sqlx::query_as!(
                    PlayRow,
                    r#"SELECT id AS "id!: Id", track_id AS "track_id!: Id",
                              started_at AS "started_at!: i64", played_ms AS "played_ms!: i64",
                              completed AS "completed!: i64"
                       FROM plays WHERE user_id = ? AND started_at < ?
                       ORDER BY started_at DESC, id DESC LIMIT ?"#,
                    owner,
                    timestamp,
                    fetch
                )
                .fetch_all(&state.db.reader)
                .await?
            }
        }
    };
    let mut items: Vec<HistoryItem> = rows
        .into_iter()
        .map(|row| HistoryItem {
            id: row.id,
            track_id: row.track_id,
            started_at: row.started_at,
            played_ms: row.played_ms,
            completed: row.completed != 0,
        })
        .collect();
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let has_more = items.len() > limit;
    if has_more {
        items.truncate(limit);
    }
    let next_cursor = if has_more {
        items
            .last()
            .map(|item| format!("{}:{}", item.started_at, item.id))
    } else {
        None
    };
    Ok(Json(HistoryPage { items, next_cursor }))
}

#[derive(Deserialize)]
struct TopQuery {
    kind: Option<String>,
    range: Option<String>,
    limit: Option<String>,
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
async fn top_stats(
    State(state): State<AppState>,
    auth: UserAuth,
    Query(query): Query<TopQuery>,
) -> Result<Json<Vec<TopStat>>, ApiError> {
    let owner = user_id(&auth)?;
    let kind = match query.kind.as_deref() {
        Some("track") => TopKind::Track,
        Some("album") => TopKind::Album,
        Some("artist") => TopKind::Artist,
        Some(other) => return Err(ApiError::bad_request(format!("Invalid kind: {other}"))),
        None => return Err(ApiError::bad_request("Missing kind")),
    };
    let range = match query.range.as_deref() {
        Some("7d") => StatsRange::Days7,
        Some("30d") => StatsRange::Days30,
        Some("365d") => StatsRange::Days365,
        Some("all") => StatsRange::All,
        Some(other) => return Err(ApiError::bad_request(format!("Invalid range: {other}"))),
        None => return Err(ApiError::bad_request("Missing range")),
    };
    let limit = parse_limit(query.limit.as_deref())?;
    let now = now_ms();
    let cutoff = match range {
        StatsRange::Days7 => Some(now - 7 * DAY_MS),
        StatsRange::Days30 => Some(now - 30 * DAY_MS),
        StatsRange::Days365 => Some(now - 365 * DAY_MS),
        StatsRange::All => None,
    };
    let fetch = i64::from(limit);
    let result = match kind {
        TopKind::Track => {
            let rows = sqlx::query!(
                r#"SELECT p.track_id AS "id!: Id", COUNT(*) AS "plays!: i64",
                          COALESCE(SUM(p.played_ms), 0) AS "played_ms!: i64"
                   FROM plays p
                   WHERE p.user_id = ? AND (? IS NULL OR p.started_at >= ?)
                   GROUP BY p.track_id
                   ORDER BY COUNT(*) DESC, played_ms DESC, p.track_id ASC LIMIT ?"#,
                owner,
                cutoff,
                cutoff,
                fetch
            )
            .fetch_all(&state.db.reader)
            .await?;
            rows.into_iter()
                .map(|row| TopStat {
                    id: row.id,
                    plays: row.plays,
                    played_ms: row.played_ms,
                })
                .collect::<Vec<_>>()
        }
        TopKind::Album => {
            let rows = sqlx::query!(
                r#"SELECT t.album_id AS "id!: Id", COUNT(*) AS "plays!: i64",
                          COALESCE(SUM(p.played_ms), 0) AS "played_ms!: i64"
                   FROM plays p JOIN tracks t ON t.id = p.track_id
                   WHERE p.user_id = ? AND (? IS NULL OR p.started_at >= ?)
                   GROUP BY t.album_id
                   ORDER BY COUNT(*) DESC, played_ms DESC, t.album_id ASC LIMIT ?"#,
                owner,
                cutoff,
                cutoff,
                fetch
            )
            .fetch_all(&state.db.reader)
            .await?;
            rows.into_iter()
                .map(|row| TopStat {
                    id: row.id,
                    plays: row.plays,
                    played_ms: row.played_ms,
                })
                .collect::<Vec<_>>()
        }
        TopKind::Artist => {
            let rows = sqlx::query!(
                r#"SELECT ta.artist_id AS "id!: Id", COUNT(*) AS "plays!: i64",
                          COALESCE(SUM(p.played_ms), 0) AS "played_ms!: i64"
                   FROM plays p
                   JOIN (SELECT DISTINCT track_id, artist_id FROM track_artists) ta
                     ON ta.track_id = p.track_id
                   WHERE p.user_id = ? AND (? IS NULL OR p.started_at >= ?)
                   GROUP BY ta.artist_id
                   ORDER BY COUNT(*) DESC, played_ms DESC, ta.artist_id ASC LIMIT ?"#,
                owner,
                cutoff,
                cutoff,
                fetch
            )
            .fetch_all(&state.db.reader)
            .await?;
            rows.into_iter()
                .map(|row| TopStat {
                    id: row.id,
                    plays: row.plays,
                    played_ms: row.played_ms,
                })
                .collect::<Vec<_>>()
        }
    };
    Ok(Json(result))
}

/// Append tracks to a playlist, owned by S6 and used by S8.
pub async fn append_tracks(
    tx: &mut SqliteConnection,
    user_id: Id,
    playlist_id: Id,
    track_ids: &[Id],
) -> Result<Vec<PlaylistItem>, sqlx::Error> {
    let owner = sqlx::query_scalar!(
        r#"SELECT owner_id AS "owner_id!: Id" FROM playlists WHERE id = ?"#,
        playlist_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    if owner != Some(user_id) {
        return Err(sqlx::Error::RowNotFound);
    }
    if track_ids.is_empty() {
        return Ok(Vec::new());
    }
    let last = sqlx::query_scalar!(
        r#"SELECT position AS "position!: String" FROM playlist_items
           WHERE playlist_id = ? ORDER BY position DESC LIMIT 1"#,
        playlist_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let mut previous = last;
    let now = now_ms();
    let mut items = Vec::with_capacity(track_ids.len());
    for &track_id in track_ids {
        let position = fractional::between(previous.as_deref(), None);
        previous = Some(position.clone());
        items.push(PlaylistItem {
            id: Id::new(),
            playlist_id,
            track_id,
            position,
            added_at: now,
        });
    }
    insert_items(&mut *tx, &items).await?;
    let item_change_ids: Vec<String> = items.iter().map(|item| item.id.to_string()).collect();
    record_many(
        &mut *tx,
        "playlistItem",
        &item_change_ids,
        "upsert",
        user_id,
        now,
    )
    .await?;
    sqlx::query!(
        "UPDATE playlists SET updated_at = ? WHERE id = ?",
        now,
        playlist_id
    )
    .execute(&mut *tx)
    .await?;
    changes::record(
        &mut *tx,
        "playlist",
        &playlist_id.to_string(),
        "upsert",
        Some(user_id),
    )
    .await?;
    if playlist_has_long_key(&mut *tx, playlist_id).await? {
        let (positions, _) = rebalance_playlist(&mut *tx, user_id, playlist_id).await?;
        for item in &mut items {
            if let Some(position) = positions.get(&item.id) {
                item.position = position.clone();
            }
        }
    }
    Ok(items)
}

#[allow(clippy::unused_async)]
pub async fn start(_state: &AppState) -> anyhow::Result<()> {
    Ok(())
}
