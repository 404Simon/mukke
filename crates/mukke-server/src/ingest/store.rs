use anyhow::Context;
use mukke_api::Id;
use mukke_api::ingest::{IngestJob, IngestJobItem, IngestSource, IngestStage, IngestStatus};
use sqlx::{Connection, SqliteConnection};

use crate::app::AppState;
use crate::time::now_ms;

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct JobRow {
    pub id: Id,
    pub user_id: Id,
    pub source: String,
    pub playlist_id: Option<Id>,
    pub status: IngestStatus,
    pub stage: Option<IngestStage>,
    pub progress: f64,
    pub title: String,
    pub error: Option<String>,
    pub force: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ItemRecord {
    pub id: Id,
    pub title: String,
    pub status: IngestStatus,
    pub track_id: Option<Id>,
    pub duplicate_of: Option<Id>,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ClaimedJob {
    pub id: Id,
    pub user_id: Id,
    pub source: IngestSource,
    pub playlist_id: Option<Id>,
    pub force: bool,
    pub title: String,
}

#[derive(Clone, Debug)]
pub struct LibraryTrack {
    pub id: Id,
    pub title: String,
    pub duration_ms: i64,
    pub mbid: Option<String>,
    pub content_hash: Vec<u8>,
    pub album_artist: String,
    pub artists: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct LibraryAlbum {
    pub id: Id,
    pub title: String,
    pub artist: String,
}

pub fn status_str(status: IngestStatus) -> &'static str {
    match status {
        IngestStatus::Queued => "queued",
        IngestStatus::Running => "running",
        IngestStatus::Done => "done",
        IngestStatus::Failed => "failed",
        IngestStatus::Duplicate => "duplicate",
        IngestStatus::Cancelled => "cancelled",
    }
}

async fn load_items(state: &AppState, job_id: Id) -> anyhow::Result<Vec<ItemRecord>> {
    let rows = sqlx::query_as!(
        ItemRecord,
        r#"SELECT id AS "id!: Id",
                  title AS "title!: String", status AS "status!: IngestStatus",
                  track_id AS "track_id: Id", duplicate_of AS "duplicate_of: Id",
                  error AS "error: String"
           FROM ingest_job_items WHERE job_id = ? ORDER BY position ASC, id ASC"#,
        job_id
    )
    .fetch_all(&state.db.reader)
    .await?;
    Ok(rows)
}

async fn hydrate(state: &AppState, row: JobRow) -> anyhow::Result<IngestJob> {
    let items = load_items(state, row.id).await?;
    let source: IngestSource =
        serde_json::from_str(&row.source).context("parse stored ingest source")?;
    Ok(IngestJob {
        id: row.id,
        source,
        title: row.title,
        status: row.status,
        stage: row.stage,
        progress: row.progress,
        error: row.error,
        playlist_id: row.playlist_id,
        items: items
            .into_iter()
            .map(|item| IngestJobItem {
                id: item.id,
                title: item.title,
                status: item.status,
                track_id: item.track_id,
                duplicate_of: item.duplicate_of,
                error: item.error,
            })
            .collect(),
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

async fn fetch_row(state: &AppState, id: Id) -> anyhow::Result<Option<JobRow>> {
    let row = sqlx::query_as!(
        JobRow,
        r#"SELECT id AS "id!: Id", user_id AS "user_id!: Id", source AS "source!: String",
                  playlist_id AS "playlist_id: Id", status AS "status!: IngestStatus",
                  stage AS "stage: IngestStage", progress AS "progress!: f64",
                  title AS "title!: String", error AS "error: String",
                  force AS "force!: i64", created_at AS "created_at!: i64",
                  updated_at AS "updated_at!: i64"
           FROM ingest_jobs WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?;
    Ok(row)
}

pub async fn load_job(state: &AppState, id: Id) -> anyhow::Result<Option<IngestJob>> {
    let Some(row) = fetch_row(state, id).await? else {
        return Ok(None);
    };
    Ok(Some(hydrate(state, row).await?))
}

pub async fn load_job_with_owner(
    state: &AppState,
    id: Id,
) -> anyhow::Result<Option<(Id, IngestJob)>> {
    let Some(row) = fetch_row(state, id).await? else {
        return Ok(None);
    };
    let user_id = row.user_id;
    let job = hydrate(state, row).await?;
    Ok(Some((user_id, job)))
}

#[expect(clippy::too_many_arguments)]
pub async fn insert_job(
    state: &AppState,
    id: Id,
    user_id: Id,
    source: &IngestSource,
    playlist_id: Option<Id>,
    force: bool,
    title: &str,
    item_titles: &[String],
) -> anyhow::Result<Id> {
    let source_json = serde_json::to_string(source)?;
    let now = now_ms();
    let force = i64::from(force);
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    sqlx::query!(
        "INSERT INTO ingest_jobs (id, user_id, source, playlist_id, status, stage, progress,
                                  title, error, attempts, force, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, NULL, 0, ?, NULL, 0, ?, ?, ?)",
        id,
        user_id,
        source_json,
        playlist_id,
        IngestStatus::Queued,
        title,
        force,
        now,
        now
    )
    .execute(&mut *tx)
    .await?;
    insert_item_rows(&mut tx, id, item_titles).await?;
    tx.commit().await?;
    Ok(id)
}

async fn insert_item_rows(
    tx: &mut SqliteConnection,
    job_id: Id,
    titles: &[String],
) -> anyhow::Result<Vec<ItemRecord>> {
    let mut records = Vec::with_capacity(titles.len());
    for (position, title) in titles.iter().enumerate() {
        let id = Id::new();
        let position = i64::try_from(position).unwrap_or(i64::MAX);
        sqlx::query!(
            "INSERT INTO ingest_job_items (id, job_id, position, title, status)
             VALUES (?, ?, ?, ?, ?)",
            id,
            job_id,
            position,
            title,
            IngestStatus::Queued
        )
        .execute(&mut *tx)
        .await?;
        records.push(ItemRecord {
            id,
            title: title.clone(),
            status: IngestStatus::Queued,
            track_id: None,
            duplicate_of: None,
            error: None,
        });
    }
    Ok(records)
}

pub async fn replace_job_items(
    state: &AppState,
    job_id: Id,
    titles: &[String],
) -> anyhow::Result<Vec<ItemRecord>> {
    let existing = load_items(state, job_id).await?;
    if existing.len() == titles.len()
        && existing
            .iter()
            .zip(titles)
            .all(|(row, title)| row.title == *title)
    {
        return Ok(existing);
    }
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    sqlx::query!("DELETE FROM ingest_job_items WHERE job_id = ?", job_id)
        .execute(&mut *tx)
        .await?;
    let records = insert_item_rows(&mut tx, job_id, titles).await?;
    tx.commit().await?;
    Ok(records)
}

pub async fn job_items(state: &AppState, job_id: Id) -> anyhow::Result<Vec<ItemRecord>> {
    load_items(state, job_id).await
}

pub async fn update_job_title(state: &AppState, job_id: Id, title: &str) -> anyhow::Result<()> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_jobs SET title = ?, updated_at = ? WHERE id = ?",
        title,
        now,
        job_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub async fn set_job_progress(
    state: &AppState,
    job_id: Id,
    job_stage: Option<IngestStage>,
    progress: f64,
    title: Option<&str>,
) -> anyhow::Result<()> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_jobs SET stage = ?, progress = ?, title = COALESCE(?, title),
                               updated_at = ? WHERE id = ?",
        job_stage,
        progress,
        title,
        now,
        job_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub async fn finish_job(
    state: &AppState,
    job_id: Id,
    status: IngestStatus,
    job_stage: Option<IngestStage>,
    progress: f64,
    error: Option<&str>,
) -> anyhow::Result<()> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_jobs SET status = ?, stage = ?, progress = ?, error = ?,
                               updated_at = ? WHERE id = ?",
        status,
        job_stage,
        progress,
        error,
        now,
        job_id
    )
    .execute(&mut *writer)
    .await?;
    metrics::counter!("mukke_ingest_jobs_finished_total", "status" => status.as_str()).increment(1);
    Ok(())
}

pub async fn reset_job_for_retry(
    state: &AppState,
    job_id: Id,
    force: Option<bool>,
) -> anyhow::Result<()> {
    let now = now_ms();
    let force_flag = force.map(i64::from);
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    sqlx::query!(
        "UPDATE ingest_jobs SET status = ?, stage = NULL, progress = 0, error = NULL,
                               force = COALESCE(?, force), updated_at = ? WHERE id = ?",
        IngestStatus::Queued,
        force_flag,
        now,
        job_id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE ingest_job_items SET status = ?, track_id = NULL, duplicate_of = NULL,
                                     error = NULL WHERE job_id = ?",
        IngestStatus::Queued,
        job_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn reset_running_jobs(state: &AppState) -> anyhow::Result<()> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    sqlx::query!(
        "UPDATE ingest_job_items SET status = ?, track_id = NULL, duplicate_of = NULL,
                                     error = NULL
         WHERE job_id IN (SELECT id FROM ingest_jobs WHERE status = ?)",
        IngestStatus::Queued,
        IngestStatus::Running
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE ingest_jobs SET status = ?, stage = NULL, progress = 0, error = NULL,
                               updated_at = ? WHERE status = ?",
        IngestStatus::Queued,
        now,
        IngestStatus::Running
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn claim_next_job(state: &AppState) -> anyhow::Result<Option<ClaimedJob>> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    let row = sqlx::query_as!(
        JobRow,
        r#"SELECT id AS "id!: Id", user_id AS "user_id!: Id", source AS "source!: String",
                  playlist_id AS "playlist_id: Id", status AS "status!: IngestStatus",
                  stage AS "stage: IngestStage", progress AS "progress!: f64",
                  title AS "title!: String", error AS "error: String",
                  force AS "force!: i64", created_at AS "created_at!: i64",
                  updated_at AS "updated_at!: i64"
           FROM ingest_jobs WHERE status = ?
           ORDER BY created_at ASC, id ASC LIMIT 1"#,
        IngestStatus::Queued
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(None);
    };
    sqlx::query!(
        "UPDATE ingest_jobs SET status = ?, stage = NULL, progress = 0, error = NULL,
                               attempts = attempts + 1, updated_at = ? WHERE id = ?",
        IngestStatus::Running,
        now,
        row.id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let source: IngestSource =
        serde_json::from_str(&row.source).context("parse stored ingest source")?;
    Ok(Some(ClaimedJob {
        id: row.id,
        user_id: row.user_id,
        source,
        playlist_id: row.playlist_id,
        force: row.force != 0,
        title: row.title,
    }))
}

pub async fn list_jobs(
    state: &AppState,
    owner: Option<Id>,
    status: Option<IngestStatus>,
    limit: u32,
    cursor: Option<(i64, Id)>,
) -> anyhow::Result<Vec<IngestJob>> {
    let fetch = i64::from(limit) + 1;
    let status_text = status.map(status_str);
    let rows = if let Some((created_at, id)) = cursor {
        sqlx::query_as!(
            JobRow,
            r#"SELECT id AS "id!: Id", user_id AS "user_id!: Id", source AS "source!: String",
                      playlist_id AS "playlist_id: Id", status AS "status!: IngestStatus",
                      stage AS "stage: IngestStage", progress AS "progress!: f64",
                      title AS "title!: String", error AS "error: String",
                      force AS "force!: i64", created_at AS "created_at!: i64",
                      updated_at AS "updated_at!: i64"
               FROM ingest_jobs
               WHERE (? IS NULL OR user_id = ?)
                 AND (? IS NULL OR status = ?)
                 AND (created_at < ? OR (created_at = ? AND id < ?))
               ORDER BY created_at DESC, id DESC LIMIT ?"#,
            owner,
            owner,
            status_text,
            status_text,
            created_at,
            created_at,
            id,
            fetch
        )
        .fetch_all(&state.db.reader)
        .await?
    } else {
        sqlx::query_as!(
            JobRow,
            r#"SELECT id AS "id!: Id", user_id AS "user_id!: Id", source AS "source!: String",
                      playlist_id AS "playlist_id: Id", status AS "status!: IngestStatus",
                      stage AS "stage: IngestStage", progress AS "progress!: f64",
                      title AS "title!: String", error AS "error: String",
                      force AS "force!: i64", created_at AS "created_at!: i64",
                      updated_at AS "updated_at!: i64"
               FROM ingest_jobs
               WHERE (? IS NULL OR user_id = ?)
                 AND (? IS NULL OR status = ?)
               ORDER BY created_at DESC, id DESC LIMIT ?"#,
            owner,
            owner,
            status_text,
            status_text,
            fetch
        )
        .fetch_all(&state.db.reader)
        .await?
    };
    let mut jobs = Vec::with_capacity(rows.len());
    for row in rows {
        jobs.push(hydrate(state, row).await?);
    }
    Ok(jobs)
}

pub async fn mark_item_running(
    state: &AppState,
    item_id: Id,
    title: Option<&str>,
) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_job_items SET status = ?, error = NULL,
                                     title = COALESCE(?, title) WHERE id = ?",
        IngestStatus::Running,
        title,
        item_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub async fn finish_item_done(
    state: &AppState,
    item_id: Id,
    track_id: Id,
    title: Option<&str>,
) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_job_items SET status = ?, track_id = ?, duplicate_of = NULL,
                                     error = NULL, title = COALESCE(?, title) WHERE id = ?",
        IngestStatus::Done,
        track_id,
        title,
        item_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub async fn finish_item_duplicate(
    state: &AppState,
    item_id: Id,
    duplicate_of: Option<Id>,
) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_job_items SET status = ?, track_id = NULL, duplicate_of = ?,
                                     error = NULL WHERE id = ?",
        IngestStatus::Duplicate,
        duplicate_of,
        item_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub async fn set_item_duplicate_of(
    state: &AppState,
    item_id: Id,
    duplicate_of: Id,
) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_job_items SET duplicate_of = ? WHERE id = ?",
        duplicate_of,
        item_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub async fn finish_item_failed(state: &AppState, item_id: Id, error: &str) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_job_items SET status = ?, error = ? WHERE id = ?",
        IngestStatus::Failed,
        error,
        item_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub async fn cancel_open_items(state: &AppState, job_id: Id) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_job_items SET status = ? WHERE job_id = ? AND status IN (?, ?)",
        IngestStatus::Cancelled,
        job_id,
        IngestStatus::Queued,
        IngestStatus::Running
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub async fn delete_job(state: &AppState, job_id: Id) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!("DELETE FROM ingest_jobs WHERE id = ?", job_id)
        .execute(&mut *writer)
        .await?;
    Ok(())
}

pub async fn delete_finished_jobs(
    state: &AppState,
    owner: Option<Id>,
) -> anyhow::Result<Vec<(Id, Id)>> {
    let mut writer = state.db.writer.lock().await;
    let rows = sqlx::query!(
        r#"DELETE FROM ingest_jobs
           WHERE (? IS NULL OR user_id = ?) AND status NOT IN (?, ?)
           RETURNING id AS "id!: Id", user_id AS "user_id!: Id""#,
        owner,
        owner,
        IngestStatus::Queued,
        IngestStatus::Running
    )
    .fetch_all(&mut *writer)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.user_id)).collect())
}

pub async fn expired_failed_jobs(state: &AppState, cutoff: i64) -> anyhow::Result<Vec<Id>> {
    let ids = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM ingest_jobs
           WHERE status = ? AND updated_at < ?"#,
        IngestStatus::Failed,
        cutoff
    )
    .fetch_all(&state.db.reader)
    .await?;
    Ok(ids)
}

pub async fn load_library_tracks(state: &AppState) -> anyhow::Result<Vec<LibraryTrack>> {
    let rows = sqlx::query!(
        r#"SELECT t.id AS "id!: Id",
                  t.title AS "title!: String", t.duration_ms AS "duration_ms!: i64",
                  t.mbid AS "mbid: String", t.content_hash AS "content_hash!: Vec<u8>",
                  ar.name AS "album_artist!: String"
           FROM tracks t
           JOIN albums al ON al.id = t.album_id
           JOIN artists ar ON ar.id = al.artist_id"#
    )
    .fetch_all(&state.db.reader)
    .await?;
    let artist_rows = sqlx::query!(
        r#"SELECT ta.track_id AS "track_id!: Id", a.name AS "name!: String"
           FROM track_artists ta JOIN artists a ON a.id = ta.artist_id
           ORDER BY ta.track_id, ta.position"#
    )
    .fetch_all(&state.db.reader)
    .await?;
    let mut artists: std::collections::HashMap<Id, Vec<String>> = std::collections::HashMap::new();
    for row in artist_rows {
        artists.entry(row.track_id).or_default().push(row.name);
    }
    Ok(rows
        .into_iter()
        .map(|row| LibraryTrack {
            id: row.id,
            title: row.title,
            duration_ms: row.duration_ms,
            mbid: row.mbid,
            content_hash: row.content_hash,
            album_artist: row.album_artist,
            artists: artists.remove(&row.id).unwrap_or_default(),
        })
        .collect())
}

pub async fn load_library_albums(state: &AppState) -> anyhow::Result<Vec<LibraryAlbum>> {
    let rows = sqlx::query!(
        r#"SELECT al.id AS "id!: Id", al.title AS "title!: String",
                  ar.name AS "artist!: String"
           FROM albums al JOIN artists ar ON ar.id = al.artist_id"#
    )
    .fetch_all(&state.db.reader)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| LibraryAlbum {
            id: row.id,
            title: row.title,
            artist: row.artist,
        })
        .collect())
}

pub async fn max_user_change_seq(state: &AppState, user_id: Id) -> anyhow::Result<Option<i64>> {
    let seq = sqlx::query_scalar!(
        r#"SELECT MAX(seq) AS "seq: i64" FROM changes WHERE user_id = ?"#,
        user_id
    )
    .fetch_one(&state.db.reader)
    .await?;
    Ok(seq)
}

pub async fn fail_open_items(state: &AppState, job_id: Id, message: &str) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE ingest_job_items SET status = ?, error = ?
         WHERE job_id = ? AND status IN (?, ?)",
        IngestStatus::Failed,
        message,
        job_id,
        IngestStatus::Queued,
        IngestStatus::Running
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}
