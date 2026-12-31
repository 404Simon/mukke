use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use mukke_api::Id;
use mukke_api::entities::LikeKind;
use mukke_api::ingest::{IngestKind, IngestSource, IngestStatus};
use mukke_api::soundcloud::{ConnectSoundcloud, SoundcloudFailure, SoundcloudSync};
use serde::Deserialize;
use sqlx::Connection;
use tokio::time::sleep;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::UserAuth;
use crate::bus::Event;
use crate::error::ApiError;
use crate::library::matching::is_same_song;
use crate::playlists;
use crate::time::now_ms;

use super::cancel::Cancel;
use super::runner::{self, IngestRuntime};
use super::sites::SiteUrl;
use super::{pipeline, store, user_id};

const SYNC_INTERVAL_MS: i64 = 60 * 60 * 1000;
const RETRY_DELAY_MS: i64 = 6 * 60 * 60 * 1000;
const MAX_ATTEMPTS: i64 = 3;
const IDLE: Duration = Duration::from_secs(60);
const JOB_POLL: Duration = Duration::from_millis(500);
const NOT_AVAILABLE: &str = "SoundCloud doesn't offer the full song";

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(
            soundcloud_status,
            connect_soundcloud,
            disconnect_soundcloud
        ))
        .routes(routes!(sync_soundcloud))
}

#[derive(Deserialize)]
struct ListedLike {
    ie_key: Option<String>,
    id: String,
    url: String,
    title: Option<String>,
}

struct WaitingLike {
    user_id: Id,
    soundcloud_id: String,
    url: String,
    title: String,
    liked_at: i64,
    attempts: i64,
}

fn parse_profile(input: &str) -> Option<String> {
    let path = input
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .trim_start_matches("m.")
        .trim_start_matches("soundcloud.com/")
        .trim_start_matches('@');
    let name = path.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|char| char.is_ascii_alphanumeric() || matches!(char, '-' | '_'));
    valid.then_some(name)
}

async fn fetch_likes(runtime: &IngestRuntime, profile: &str) -> anyhow::Result<Vec<ListedLike>> {
    let url = SiteUrl::parse(&format!("https://soundcloud.com/{profile}/likes"))?;
    let output = runtime.clients.ytdlp.list(&url, &Cancel::new()).await?;
    let mut likes = output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(serde_json::from_str::<ListedLike>)
        .collect::<Result<Vec<_>, _>>()?;
    likes.retain(|like| like.ie_key.as_deref() == Some("Soundcloud"));
    Ok(likes)
}

async fn store_likes(
    state: &AppState,
    owner: Id,
    profile: &str,
    likes: &[ListedLike],
) -> anyhow::Result<()> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    sqlx::query!(
        "INSERT INTO soundcloud_accounts (user_id, profile, synced_at) VALUES (?, ?, ?)
         ON CONFLICT(user_id) DO UPDATE SET
           profile = excluded.profile, synced_at = excluded.synced_at, error = NULL",
        owner,
        profile,
        now
    )
    .execute(&mut *tx)
    .await?;
    for (age, like) in (0_i64..).zip(likes) {
        let title = like.title.as_deref().unwrap_or(&like.url);
        let liked_at = now - age;
        sqlx::query!(
            "INSERT OR IGNORE INTO soundcloud_likes (user_id, soundcloud_id, url, title, liked_at)
             VALUES (?, ?, ?, ?, ?)",
            owner,
            like.id,
            like.url,
            title,
            liked_at
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn load_status(state: &AppState, owner: Id) -> Result<SoundcloudSync, ApiError> {
    let account = sqlx::query!(
        r#"SELECT profile AS "profile!: String", synced_at AS "synced_at!: i64",
                  error AS "error: String"
           FROM soundcloud_accounts WHERE user_id = ?"#,
        owner
    )
    .fetch_optional(&state.db.reader)
    .await?;
    let counts = sqlx::query!(
        r#"SELECT COALESCE(SUM(status = 'imported'), 0) AS "imported!: i64",
                  COALESCE(SUM(status = 'waiting'), 0) AS "waiting!: i64"
           FROM soundcloud_likes WHERE user_id = ?"#,
        owner
    )
    .fetch_one(&state.db.reader)
    .await?;
    let failed = sqlx::query_as!(
        SoundcloudFailure,
        r#"SELECT title AS "title!: String", url AS "url!: String", COALESCE(error, '') AS "error!: String"
           FROM soundcloud_likes WHERE user_id = ? AND status = 'failed'
           ORDER BY liked_at DESC"#,
        owner
    )
    .fetch_all(&state.db.reader)
    .await?;
    let (profile, synced_at, error) = account.map_or((None, None, None), |account| {
        (
            Some(account.profile),
            Some(account.synced_at),
            account.error,
        )
    });
    Ok(SoundcloudSync {
        profile,
        synced_at,
        error,
        imported: counts.imported,
        waiting: counts.waiting,
        failed,
    })
}

#[utoipa::path(
    get,
    path = "/soundcloud",
    responses((status = 200, body = SoundcloudSync)),
    tag = "ingest"
)]
async fn soundcloud_status(
    State(state): State<AppState>,
    auth: UserAuth,
) -> Result<Json<SoundcloudSync>, ApiError> {
    Ok(Json(load_status(&state, user_id(&auth)?).await?))
}

#[utoipa::path(
    put,
    path = "/soundcloud",
    request_body = ConnectSoundcloud,
    responses((status = 200, body = SoundcloudSync), (status = 400)),
    tag = "ingest"
)]
async fn connect_soundcloud(
    State(state): State<AppState>,
    auth: UserAuth,
    Json(body): Json<ConnectSoundcloud>,
) -> Result<Json<SoundcloudSync>, ApiError> {
    let owner = user_id(&auth)?;
    let profile = parse_profile(&body.profile)
        .ok_or_else(|| ApiError::bad_request("Enter your SoundCloud profile link or name"))?;
    let runtime = runner::runtime(&state);
    let likes = fetch_likes(&runtime, &profile).await.map_err(|error| {
        tracing::warn!(%error, profile, "listing SoundCloud likes failed");
        ApiError::bad_request("Couldn't read the likes of this profile. Are they public?")
    })?;
    forget_waiting(&state, owner).await?;
    store_likes(&state, owner, &profile, &likes).await?;
    runtime.soundcloud.notify_one();
    Ok(Json(load_status(&state, owner).await?))
}

#[utoipa::path(
    delete,
    path = "/soundcloud",
    responses((status = 204)),
    tag = "ingest"
)]
async fn disconnect_soundcloud(
    State(state): State<AppState>,
    auth: UserAuth,
) -> Result<StatusCode, ApiError> {
    let owner = user_id(&auth)?;
    forget_waiting(&state, owner).await?;
    let mut writer = state.db.writer.lock().await;
    sqlx::query!("DELETE FROM soundcloud_accounts WHERE user_id = ?", owner)
        .execute(&mut *writer)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/soundcloud/sync",
    responses((status = 200, body = SoundcloudSync)),
    tag = "ingest"
)]
async fn sync_soundcloud(
    State(state): State<AppState>,
    auth: UserAuth,
) -> Result<Json<SoundcloudSync>, ApiError> {
    let owner = user_id(&auth)?;
    {
        let mut writer = state.db.writer.lock().await;
        let mut tx = writer.begin().await?;
        sqlx::query!(
            "UPDATE soundcloud_likes SET status = 'waiting', attempts = 0, retry_at = 0
             WHERE user_id = ? AND status != 'imported'",
            owner
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "UPDATE soundcloud_accounts SET synced_at = 0 WHERE user_id = ?",
            owner
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }
    runner::runtime(&state).soundcloud.notify_one();
    Ok(Json(load_status(&state, owner).await?))
}

async fn forget_waiting(state: &AppState, owner: Id) -> anyhow::Result<()> {
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "DELETE FROM soundcloud_likes WHERE user_id = ? AND status != 'imported'",
        owner
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

pub(super) async fn run(state: AppState, runtime: Arc<IngestRuntime>) {
    while !crate::ops::shutdown_requested() {
        let worked = async {
            refresh_due(&state, &runtime).await?;
            import_next(&state, &runtime).await
        }
        .await
        .unwrap_or_else(|error: anyhow::Error| {
            tracing::warn!(%error, "SoundCloud sync failed");
            false
        });
        if !worked {
            tokio::select! {
                () = runtime.soundcloud.notified() => {}
                () = sleep(IDLE) => {}
                () = crate::ops::shutdown_requested_future() => return,
            }
        }
    }
}

async fn refresh_due(state: &AppState, runtime: &IngestRuntime) -> anyhow::Result<()> {
    let due = now_ms() - SYNC_INTERVAL_MS;
    let accounts = sqlx::query!(
        r#"SELECT user_id AS "user_id!: Id", profile AS "profile!: String"
           FROM soundcloud_accounts WHERE synced_at <= ?"#,
        due
    )
    .fetch_all(&state.db.reader)
    .await?;
    for account in accounts {
        match fetch_likes(runtime, &account.profile).await {
            Ok(likes) => store_likes(state, account.user_id, &account.profile, &likes).await?,
            Err(error) => {
                let (now, error) = (now_ms(), error.to_string());
                let mut writer = state.db.writer.lock().await;
                sqlx::query!(
                    "UPDATE soundcloud_accounts SET synced_at = ?, error = ? WHERE user_id = ?",
                    now,
                    error,
                    account.user_id
                )
                .execute(&mut *writer)
                .await?;
            }
        }
    }
    Ok(())
}

async fn import_next(state: &AppState, runtime: &IngestRuntime) -> anyhow::Result<bool> {
    let now = now_ms();
    let Some(like) = sqlx::query_as!(
        WaitingLike,
        r#"SELECT user_id AS "user_id!: Id", soundcloud_id AS "soundcloud_id!: String",
                  url AS "url!: String", title AS "title!: String",
                  liked_at AS "liked_at!: i64", attempts AS "attempts!: i64"
           FROM soundcloud_likes WHERE status = 'waiting' AND retry_at <= ?
           ORDER BY attempts, liked_at DESC LIMIT 1"#,
        now
    )
    .fetch_optional(&state.db.reader)
    .await?
    else {
        return Ok(false);
    };
    let known = sqlx::query_scalar!(
        r#"SELECT track_id AS "track_id!: Id" FROM soundcloud_likes
           WHERE soundcloud_id = ? AND track_id IS NOT NULL LIMIT 1"#,
        like.soundcloud_id
    )
    .fetch_optional(&state.db.reader)
    .await?;
    let result = match known {
        Some(track_id) => Ok(track_id),
        None => import(state, runtime, &like).await,
    };
    match result {
        Ok(track_id) => finish(state, &like, track_id).await?,
        Err(error) if !crate::ops::shutdown_requested() => {
            postpone(state, &like, &error.to_string()).await?;
        }
        Err(_) => {}
    }
    Ok(true)
}

async fn import(
    state: &AppState,
    runtime: &IngestRuntime,
    like: &WaitingLike,
) -> anyhow::Result<Id> {
    let source = IngestSource::Url {
        url: like.url.clone(),
    };
    let failure = match run_job(state, runtime, like, &source).await {
        Ok(track_id) => return Ok(track_id),
        Err(error) => error,
    };
    let Some(source_id) = find_on_ytmusic(runtime, &like.url).await else {
        return Err(failure);
    };
    let source = IngestSource::Ytmusic {
        kind: IngestKind::Song,
        source_id,
        tracks: None,
    };
    run_job(state, runtime, like, &source).await
}

async fn run_job(
    state: &AppState,
    runtime: &IngestRuntime,
    like: &WaitingLike,
    source: &IngestSource,
) -> anyhow::Result<Id> {
    let job_id = Id::new();
    let owner = like.user_id;
    store::insert_job(state, job_id, owner, source, None, false, &like.title, &[]).await?;
    runner::publish_job(state, runtime, owner, job_id, true).await;
    runner::wake(runtime);
    let job = loop {
        tokio::select! {
            () = sleep(JOB_POLL) => {}
            () = crate::ops::shutdown_requested_future() => {}
        }
        let Some(job) = store::load_job(state, job_id).await? else {
            anyhow::bail!("The import was removed");
        };
        if crate::ops::shutdown_requested()
            || !matches!(job.status, IngestStatus::Queued | IngestStatus::Running)
        {
            break job;
        }
    };
    store::delete_job(state, job_id).await?;
    let _ = tokio::fs::remove_dir_all(runner::job_directory(state, job_id)).await;
    state.bus.publish(Event::JobRemoved {
        user_id: owner,
        id: job_id,
    });
    let track_id = job
        .items
        .first()
        .and_then(|item| item.track_id.or(item.duplicate_of));
    track_id.ok_or_else(|| anyhow::anyhow!(describe(job.status, job.error)))
}

fn describe(status: IngestStatus, error: Option<String>) -> String {
    match error {
        Some(error) if error.contains("format is not available") || error.contains("DRM") => {
            NOT_AVAILABLE.to_owned()
        }
        Some(error) => error,
        None if status == IngestStatus::Cancelled => "Cancelled".to_owned(),
        None => "The import failed".to_owned(),
    }
}

async fn find_on_ytmusic(runtime: &IngestRuntime, url: &str) -> Option<String> {
    let cancel = Cancel::new();
    let link = SiteUrl::parse(url).ok()?;
    let dump = runtime.clients.ytdlp.dump(&link, &cancel).await.ok()?;
    let tags = pipeline::describe_download(&serde_json::from_str(dump.trim()).ok()?, url);
    let query = format!("{} {}", tags.artists.join(" "), tags.title);
    let songs = runtime.clients.ytmusic.search_songs(&query).await.ok()?;
    songs
        .into_iter()
        .find(|song| is_same_song(&tags.title, &tags.artists, &song.title, &song.artists))
        .map(|song| song.source_id)
}

async fn finish(state: &AppState, like: &WaitingLike, track_id: Id) -> anyhow::Result<()> {
    playlists::like(
        state,
        like.user_id,
        LikeKind::Track,
        track_id,
        like.liked_at,
    )
    .await?;
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE soundcloud_likes SET status = 'imported', track_id = ?, error = NULL
         WHERE user_id = ? AND soundcloud_id = ?",
        track_id,
        like.user_id,
        like.soundcloud_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

async fn postpone(state: &AppState, like: &WaitingLike, error: &str) -> anyhow::Result<()> {
    let attempts = like.attempts + 1;
    let status = if attempts >= MAX_ATTEMPTS || error == NOT_AVAILABLE {
        "failed"
    } else {
        "waiting"
    };
    let retry_at = now_ms() + RETRY_DELAY_MS;
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE soundcloud_likes SET status = ?, attempts = ?, retry_at = ?, error = ?
         WHERE user_id = ? AND soundcloud_id = ?",
        status,
        attempts,
        retry_at,
        error,
        like.user_id,
        like.soundcloud_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_come_from_links_and_names() {
        for input in [
            "forss",
            "@Forss",
            "soundcloud.com/forss",
            "https://soundcloud.com/forss/likes",
            " https://m.soundcloud.com/forss?si=abc ",
        ] {
            assert_eq!(parse_profile(input).as_deref(), Some("forss"), "{input}");
        }
        assert_eq!(parse_profile("https://example.org/forss"), None);
        assert_eq!(parse_profile("  "), None);
    }
}
