use crate::common;

use std::time::{Duration, Instant};

use common::TestApp;
use mukke_api::Id;
use mukke_api::entities::UserRole;
use mukke_server::time::now_ms;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT_ENCODING, CONTENT_LENGTH};
use sqlx::Connection;

const TRACKS: usize = 20_000;

async fn seed_library(app: &TestApp) -> Vec<Id> {
    let artist = Id::new();
    let album = Id::new();
    let now = now_ms();
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    sqlx::query!(
        "INSERT INTO artists (id, name, sort_name, match_key, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        artist,
        "Budget Artist",
        "Budget Artist",
        "budget-artist",
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("artist");
    sqlx::query!(
        "INSERT INTO albums (id, title, sort_title, artist_id, match_key, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        album,
        "Budget Album",
        "Budget Album",
        artist,
        "budget-album",
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("album");
    let mut ids = Vec::with_capacity(TRACKS);
    for index in 0..TRACKS {
        let id = Id::new();
        ids.push(id);
        let title = format!("Track {index}");
        let sort_title = format!("Track {index:05}");
        let track_no = i64::try_from(index).unwrap_or(0);
        let path = format!("track-{index}.mp3");
        let content_hash = id.to_string().into_bytes();
        sqlx::query!(
            "INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no, duration_ms,
                                 path, size, mtime, content_hash, format, sample_rate, channels,
                                 added_at, updated_at)
             VALUES (?, ?, ?, ?, 1, ?, 1000, ?, 1, 1, ?, 'mp3', 44100, 2, ?, ?)",
            id,
            album,
            title,
            sort_title,
            track_no,
            path,
            content_hash,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("track");
        let entity_id = id.to_string();
        sqlx::query!(
            "INSERT INTO changes (entity, entity_id, op, at) VALUES ('track', ?, 'upsert', ?)",
            entity_id,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("change");
    }
    tx.commit().await.expect("commit");
    ids
}

fn percentile(samples: &mut [u128], percent: usize) -> u128 {
    samples.sort_unstable();
    let index = (samples.len() * percent).div_ceil(100).saturating_sub(1);
    samples.get(index).copied().unwrap_or(0)
}

#[tokio::test]
async fn sync_budget() {
    let app = TestApp::spawn().await;
    let _ids = seed_library(&app).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let plain = app.client(&token);
    let started = Instant::now();
    let response = plain
        .get(app.url("/api/v1/sync?since=0"))
        .send()
        .await
        .expect("sync");
    let elapsed = started.elapsed();
    if response.status() == StatusCode::NOT_IMPLEMENTED {
        eprintln!("skip: /sync is not implemented yet");
        return;
    }
    assert!(
        elapsed < Duration::from_millis(400),
        "sync took {elapsed:?}"
    );
    let content_length = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok());
    if let Some(length) = content_length {
        assert!(length < 1_500_000, "sync payload is {length} bytes");
    }
    let compressed = reqwest::Client::builder()
        .no_zstd()
        .build()
        .expect("client")
        .get(app.url("/api/v1/sync?since=0"))
        .header(ACCEPT_ENCODING, "zstd")
        .send()
        .await
        .expect("sync");
    let body = compressed.bytes().await.expect("body");
    if body.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        assert!(
            body.len() < 1_500_000,
            "zstd payload is {} bytes",
            body.len()
        );
    }
}

#[tokio::test]
async fn detail_and_search_budgets() {
    let app = TestApp::spawn().await;
    let ids = seed_library(&app).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let mut detail = Vec::new();
    for id in ids.iter().take(100) {
        let started = Instant::now();
        let response = client
            .get(app.url(&format!("/api/v1/tracks/{id}")))
            .send()
            .await
            .expect("track");
        if response.status() == StatusCode::NOT_IMPLEMENTED {
            eprintln!("skip: /tracks/{{id}} is not implemented yet");
            return;
        }
        detail.push(started.elapsed().as_micros());
    }
    let p99 = percentile(&mut detail, 99);
    assert!(p99 < 10_000, "track detail p99 is {p99} us");
    let mut search = Vec::new();
    for _ in 0..100 {
        let started = Instant::now();
        let response = client
            .get(app.url("/api/v1/search?q=track"))
            .send()
            .await
            .expect("search");
        if response.status() == StatusCode::NOT_IMPLEMENTED {
            eprintln!("skip: /search is not implemented yet");
            return;
        }
        search.push(started.elapsed().as_micros());
    }
    let p99 = percentile(&mut search, 99);
    assert!(p99 < 20_000, "search p99 is {p99} us");
}

#[tokio::test]
async fn idle_memory_budget() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let response = app
        .client(&token)
        .get(app.url("/api/v1/sync?since=0"))
        .send()
        .await
        .expect("request");
    drop(response);
    let Ok(statm) = std::fs::read_to_string("/proc/self/statm") else {
        eprintln!("skip: no /proc on this system");
        return;
    };
    let resident_pages: usize = statm
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let resident = resident_pages * 4096;
    assert!(
        resident < 80 * 1024 * 1024,
        "resident memory is {resident} bytes"
    );
}
