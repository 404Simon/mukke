use crate::common;

use std::collections::HashSet;
use std::time::Instant;

use common::TestApp;
use mukke_api::Id;
use mukke_api::entities::{Like, LikeKind, Playlist, PlaylistItem, UserRole};
use mukke_api::playlists::{HistoryPage, TopStat};
use mukke_server::playlists::append_tracks;
use mukke_server::time::now_ms;
use reqwest::StatusCode;
use sqlx::Connection;

const DURATION_MS: i64 = 10_000;

struct Seed {
    artist1: Id,
    artist2: Id,
    album1: Id,
    album2: Id,
    tracks: [Id; 4],
}

async fn insert_artist(tx: &mut sqlx::SqliteConnection, id: Id, name: &str) {
    let now = now_ms();
    sqlx::query!(
        "INSERT INTO artists (id, name, sort_name, match_key, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        id,
        name,
        name,
        name,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("artist");
}

async fn insert_album(tx: &mut sqlx::SqliteConnection, id: Id, title: &str, artist: Id) {
    let now = now_ms();
    sqlx::query!(
        "INSERT INTO albums (id, title, sort_title, artist_id, match_key, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        id,
        title,
        title,
        artist,
        title,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("album");
}

async fn insert_track(
    tx: &mut sqlx::SqliteConnection,
    id: Id,
    album: Id,
    title: &str,
    hash_byte: u8,
    artists: &[Id],
) {
    let now = now_ms();
    let path = format!("{id}.mp3");
    let hash = vec![hash_byte; 32];
    sqlx::query!(
        "INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no, duration_ms,
                             path, size, mtime, content_hash, format, sample_rate, channels,
                             added_at, updated_at)
         VALUES (?, ?, ?, ?, 1, 1, ?, ?, 1, 1, ?, 'mp3', 44100, 2, ?, ?)",
        id,
        album,
        title,
        title,
        DURATION_MS,
        path,
        hash,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("track");
    for (position, artist) in artists.iter().enumerate() {
        let position = i64::try_from(position).expect("position");
        sqlx::query!(
            "INSERT INTO track_artists (track_id, artist_id, position) VALUES (?, ?, ?)",
            id,
            *artist,
            position
        )
        .execute(&mut *tx)
        .await
        .expect("track artist");
    }
}

async fn seed(app: &TestApp) -> Seed {
    let artist1 = Id::new();
    let artist2 = Id::new();
    let album1 = Id::new();
    let album2 = Id::new();
    let tracks = [Id::new(), Id::new(), Id::new(), Id::new()];
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    insert_artist(&mut tx, artist1, "Artist One").await;
    insert_artist(&mut tx, artist2, "Artist Two").await;
    insert_album(&mut tx, album1, "Album One", artist1).await;
    insert_album(&mut tx, album2, "Album Two", artist2).await;
    insert_track(
        &mut tx,
        tracks[0],
        album1,
        "Track One",
        1,
        &[artist1, artist2],
    )
    .await;
    insert_track(&mut tx, tracks[1], album1, "Track Two", 2, &[artist1]).await;
    insert_track(&mut tx, tracks[2], album2, "Track Three", 3, &[artist2]).await;
    insert_track(&mut tx, tracks[3], album2, "Track Four", 4, &[artist2]).await;
    tx.commit().await.expect("commit");
    Seed {
        artist1,
        artist2,
        album1,
        album2,
        tracks,
    }
}

async fn create_playlist(
    client: &reqwest::Client,
    app: &TestApp,
    body: serde_json::Value,
) -> Playlist {
    let response = client
        .post(app.url("/api/v1/playlists"))
        .json(&body)
        .send()
        .await
        .expect("create playlist");
    assert_eq!(
        response.status(),
        StatusCode::OK,
        "{}",
        response.text().await.unwrap_or_default()
    );
    response.json().await.expect("playlist body")
}

async fn add_items(
    client: &reqwest::Client,
    app: &TestApp,
    playlist: Id,
    body: serde_json::Value,
) -> Vec<PlaylistItem> {
    let response = client
        .post(app.url(&format!("/api/v1/playlists/{playlist}/items")))
        .json(&body)
        .send()
        .await
        .expect("add items");
    assert_eq!(
        response.status(),
        StatusCode::OK,
        "{}",
        response.text().await.unwrap_or_default()
    );
    response.json().await.expect("items body")
}

async fn playlist_tracks(app: &TestApp, playlist: Id) -> Vec<Id> {
    sqlx::query_scalar!(
        r#"SELECT track_id AS "track_id!: Id" FROM playlist_items
           WHERE playlist_id = ? ORDER BY position ASC"#,
        playlist
    )
    .fetch_all(&app.state.db.reader)
    .await
    .expect("playlist tracks")
}

async fn playlist_items(app: &TestApp, playlist: Id) -> Vec<PlaylistItem> {
    let rows = sqlx::query!(
        r#"SELECT id AS "id!: Id", playlist_id AS "playlist_id!: Id",
                  track_id AS "track_id!: Id", position AS "position!: String",
                  added_at AS "added_at!: i64"
           FROM playlist_items WHERE playlist_id = ? ORDER BY position ASC"#,
        playlist
    )
    .fetch_all(&app.state.db.reader)
    .await
    .expect("playlist items");
    rows.into_iter()
        .map(|row| PlaylistItem {
            id: row.id,
            playlist_id: row.playlist_id,
            track_id: row.track_id,
            position: row.position,
            added_at: row.added_at,
        })
        .collect()
}

async fn change_row(app: &TestApp, entity: &str, entity_id: &str) -> Option<(String, Option<Id>)> {
    let row = sqlx::query!(
        r#"SELECT op AS "op!: String", user_id AS "user_id: Id"
           FROM changes WHERE entity = ? AND entity_id = ? ORDER BY seq DESC LIMIT 1"#,
        entity,
        entity_id
    )
    .fetch_optional(&app.state.db.reader)
    .await
    .expect("change row");
    row.map(|row| (row.op, row.user_id))
}

#[tokio::test]
async fn playlist_crud_and_client_ids() {
    let app = TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let (_, other_token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let other = app.client(&other_token);

    let client_id = Id::new();
    let body = serde_json::json!({
        "id": client_id,
        "name": "My list",
        "description": "first"
    });
    let playlist = create_playlist(&client, &app, body.clone()).await;
    assert_eq!(playlist.id, client_id);
    assert_eq!(playlist.name, "My list");
    assert_eq!(playlist.description, "first");
    assert_eq!(
        change_row(&app, "playlist", &client_id.to_string()).await,
        Some(("upsert".to_owned(), Some(user.id)))
    );

    let duplicate = client
        .post(app.url("/api/v1/playlists"))
        .json(&body)
        .send()
        .await
        .expect("duplicate");
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);

    let not_v7 = "550e8400-e29b-41d4-a716-446655440000";
    let invalid = client
        .post(app.url("/api/v1/playlists"))
        .json(&serde_json::json!({ "id": not_v7, "name": "bad id" }))
        .send()
        .await
        .expect("invalid id");
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);

    let generated =
        create_playlist(&client, &app, serde_json::json!({ "name": "Generated" })).await;
    assert_eq!(generated.description, "");

    let patch = client
        .patch(app.url(&format!("/api/v1/playlists/{}", playlist.id)))
        .json(&serde_json::json!({ "name": "Renamed", "description": "second" }))
        .send()
        .await
        .expect("patch");
    assert_eq!(patch.status(), StatusCode::OK);
    let updated: Playlist = patch.json().await.expect("updated playlist");
    assert_eq!(updated.name, "Renamed");
    assert_eq!(updated.description, "second");
    assert!(updated.updated_at >= playlist.updated_at);

    let other_patch = other
        .patch(app.url(&format!("/api/v1/playlists/{}", playlist.id)))
        .json(&serde_json::json!({ "name": "Stolen" }))
        .send()
        .await
        .expect("other patch");
    assert_eq!(other_patch.status(), StatusCode::NOT_FOUND);
    let other_delete = other
        .delete(app.url(&format!("/api/v1/playlists/{}", playlist.id)))
        .send()
        .await
        .expect("other delete");
    assert_eq!(other_delete.status(), StatusCode::NOT_FOUND);
    let other_patch_generated = other
        .patch(app.url(&format!("/api/v1/playlists/{}", generated.id)))
        .json(&serde_json::json!({ "name": "Stolen" }))
        .send()
        .await
        .expect("other patch generated");
    assert_eq!(other_patch_generated.status(), StatusCode::NOT_FOUND);

    let delete = client
        .delete(app.url(&format!("/api/v1/playlists/{}", playlist.id)))
        .send()
        .await
        .expect("delete");
    assert_eq!(delete.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        change_row(&app, "playlist", &playlist.id.to_string()).await,
        Some(("delete".to_owned(), Some(user.id)))
    );
    let missing = client
        .delete(app.url(&format!("/api/v1/playlists/{}", playlist.id)))
        .send()
        .await
        .expect("delete again");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    let remaining: i64 = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM playlists WHERE id = ?"#,
        playlist.id
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("count");
    assert_eq!(remaining, 0);
}

#[tokio::test]
async fn playlist_items_add_move_remove() {
    let app = TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let (_, other_token) = app.create_user(UserRole::User).await;
    let seeded = seed(&app).await;
    let client = app.client(&token);
    let other = app.client(&other_token);
    let playlist = create_playlist(&client, &app, serde_json::json!({ "name": "Items" })).await;
    let playlist_id = playlist.id;

    for response in [
        other
            .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items")))
            .json(&serde_json::json!({ "trackIds": [seeded.tracks[0]] }))
            .send()
            .await
            .expect("other add"),
        other
            .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/move")))
            .json(&serde_json::json!({ "itemIds": [Id::new()], "afterItemId": null }))
            .send()
            .await
            .expect("other move"),
        other
            .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/remove")))
            .json(&serde_json::json!({ "itemIds": [Id::new()] }))
            .send()
            .await
            .expect("other remove"),
    ] {
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    let item_ids = [Id::new(), Id::new()];
    let added = add_items(
        &client,
        &app,
        playlist_id,
        serde_json::json!({
            "trackIds": [seeded.tracks[0], seeded.tracks[1]],
            "itemIds": item_ids
        }),
    )
    .await;
    assert_eq!(added.len(), 2);
    assert_eq!(added[0].id, item_ids[0]);
    assert_eq!(added[1].id, item_ids[1]);
    assert_eq!(
        playlist_tracks(&app, playlist_id).await,
        vec![seeded.tracks[0], seeded.tracks[1]]
    );
    for item in &added {
        assert_eq!(
            change_row(&app, "playlistItem", &item.id.to_string()).await,
            Some(("upsert".to_owned(), Some(user.id)))
        );
    }

    let conflict = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items")))
        .json(&serde_json::json!({
            "trackIds": [seeded.tracks[2]],
            "itemIds": [item_ids[0]]
        }))
        .send()
        .await
        .expect("conflict");
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    let not_v7 = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items")))
        .json(&serde_json::json!({
            "trackIds": [seeded.tracks[2]],
            "itemIds": ["550e8400-e29b-41d4-a716-446655440000"]
        }))
        .send()
        .await
        .expect("not v7");
    assert_eq!(not_v7.status(), StatusCode::BAD_REQUEST);
    let bad_length = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items")))
        .json(&serde_json::json!({
            "trackIds": [seeded.tracks[2]],
            "itemIds": [Id::new(), Id::new()]
        }))
        .send()
        .await
        .expect("bad length");
    assert_eq!(bad_length.status(), StatusCode::BAD_REQUEST);
    let missing_track = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items")))
        .json(&serde_json::json!({ "trackIds": [seeded.tracks[2], Id::new()] }))
        .send()
        .await
        .expect("missing track");
    assert_eq!(missing_track.status(), StatusCode::NOT_FOUND);
    assert_eq!(playlist_tracks(&app, playlist_id).await.len(), 2);

    let first = add_items(
        &client,
        &app,
        playlist_id,
        serde_json::json!({ "trackIds": [seeded.tracks[2]], "afterItemId": null }),
    )
    .await;
    assert_eq!(
        playlist_tracks(&app, playlist_id).await,
        vec![seeded.tracks[2], seeded.tracks[0], seeded.tracks[1]]
    );
    let after_first = add_items(
        &client,
        &app,
        playlist_id,
        serde_json::json!({ "trackIds": [seeded.tracks[3]], "afterItemId": item_ids[0] }),
    )
    .await;
    assert_eq!(
        playlist_tracks(&app, playlist_id).await,
        vec![
            seeded.tracks[2],
            seeded.tracks[0],
            seeded.tracks[3],
            seeded.tracks[1]
        ]
    );
    let missing_anchor = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items")))
        .json(&serde_json::json!({
            "trackIds": [seeded.tracks[2]],
            "afterItemId": Id::new()
        }))
        .send()
        .await
        .expect("missing anchor");
    assert_eq!(missing_anchor.status(), StatusCode::NOT_FOUND);
    let appended = add_items(
        &client,
        &app,
        playlist_id,
        serde_json::json!({ "trackIds": [seeded.tracks[1]] }),
    )
    .await;
    let order = playlist_items(&app, playlist_id).await;
    assert_eq!(
        order.iter().map(|item| item.track_id).collect::<Vec<_>>(),
        vec![
            seeded.tracks[2],
            seeded.tracks[0],
            seeded.tracks[3],
            seeded.tracks[1],
            seeded.tracks[1]
        ]
    );

    let t2_item = first[0].id;
    let moved = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/move")))
        .json(&serde_json::json!({
            "itemIds": [after_first[0].id, t2_item],
            "afterItemId": null
        }))
        .send()
        .await
        .expect("move first");
    assert_eq!(moved.status(), StatusCode::OK);
    let moved_items: Vec<PlaylistItem> = moved.json().await.expect("moved body");
    assert_eq!(moved_items.len(), 2);
    assert_eq!(moved_items[0].id, after_first[0].id);
    assert_eq!(moved_items[1].id, t2_item);
    assert!(moved_items[0].position < moved_items[1].position);
    assert_eq!(
        playlist_tracks(&app, playlist_id).await,
        vec![
            seeded.tracks[3],
            seeded.tracks[2],
            seeded.tracks[0],
            seeded.tracks[1],
            seeded.tracks[1]
        ]
    );

    let moved_after = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/move")))
        .json(&serde_json::json!({
            "itemIds": [t2_item, after_first[0].id],
            "afterItemId": item_ids[1]
        }))
        .send()
        .await
        .expect("move after");
    assert_eq!(moved_after.status(), StatusCode::OK);
    assert_eq!(
        playlist_tracks(&app, playlist_id).await,
        vec![
            seeded.tracks[0],
            seeded.tracks[1],
            seeded.tracks[2],
            seeded.tracks[3],
            seeded.tracks[1]
        ]
    );

    let bad_anchor = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/move")))
        .json(&serde_json::json!({
            "itemIds": [t2_item],
            "afterItemId": t2_item
        }))
        .send()
        .await
        .expect("bad anchor");
    assert_eq!(bad_anchor.status(), StatusCode::BAD_REQUEST);
    let missing_item = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/move")))
        .json(&serde_json::json!({
            "itemIds": [Id::new()],
            "afterItemId": null
        }))
        .send()
        .await
        .expect("missing item");
    assert_eq!(missing_item.status(), StatusCode::NOT_FOUND);
    let missing_move_anchor = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/move")))
        .json(&serde_json::json!({
            "itemIds": [t2_item],
            "afterItemId": Id::new()
        }))
        .send()
        .await
        .expect("missing move anchor");
    assert_eq!(missing_move_anchor.status(), StatusCode::NOT_FOUND);
    let missing_after = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/move")))
        .json(&serde_json::json!({ "itemIds": [t2_item] }))
        .send()
        .await
        .expect("missing after");
    assert_eq!(missing_after.status(), StatusCode::BAD_REQUEST);

    let remove = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/remove")))
        .json(&serde_json::json!({ "itemIds": [t2_item, appended[0].id] }))
        .send()
        .await
        .expect("remove");
    assert_eq!(remove.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        change_row(&app, "playlistItem", &t2_item.to_string()).await,
        Some(("delete".to_owned(), Some(user.id)))
    );
    assert_eq!(
        change_row(&app, "playlist", &playlist_id.to_string()).await,
        Some(("upsert".to_owned(), Some(user.id)))
    );
    let remove_again = client
        .post(app.url(&format!("/api/v1/playlists/{playlist_id}/items/remove")))
        .json(&serde_json::json!({ "itemIds": [t2_item] }))
        .send()
        .await
        .expect("remove again");
    assert_eq!(remove_again.status(), StatusCode::NO_CONTENT);
    assert_eq!(playlist_tracks(&app, playlist_id).await.len(), 3);
}

#[tokio::test]
async fn delete_track_cascades_with_delete_changes() {
    let app = TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let seeded = seed(&app).await;
    let client = app.client(&token);
    let playlist = create_playlist(&client, &app, serde_json::json!({ "name": "Cascade" })).await;
    let items = add_items(
        &client,
        &app,
        playlist.id,
        serde_json::json!({ "trackIds": [seeded.tracks[0], seeded.tracks[1]] }),
    )
    .await;

    let mut writer = app.state.db.writer.lock().await;
    sqlx::query!("DELETE FROM tracks WHERE id = ?", seeded.tracks[0])
        .execute(&mut *writer)
        .await
        .expect("delete track");
    drop(writer);

    assert_eq!(
        playlist_tracks(&app, playlist.id).await,
        vec![seeded.tracks[1]]
    );
    assert_eq!(
        change_row(&app, "playlistItem", &items[0].id.to_string()).await,
        Some(("delete".to_owned(), Some(user.id)))
    );
}

#[tokio::test]
async fn append_tracks_helper() {
    let app = TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let seeded = seed(&app).await;
    let client = app.client(&token);
    let playlist = create_playlist(&client, &app, serde_json::json!({ "name": "Append" })).await;
    add_items(
        &client,
        &app,
        playlist.id,
        serde_json::json!({ "trackIds": [seeded.tracks[0]] }),
    )
    .await;

    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    let appended = append_tracks(
        &mut tx,
        user.id,
        playlist.id,
        &[seeded.tracks[1], seeded.tracks[2]],
    )
    .await
    .expect("append");
    tx.commit().await.expect("commit");
    drop(writer);

    assert_eq!(appended.len(), 2);
    assert_eq!(
        playlist_tracks(&app, playlist.id).await,
        vec![seeded.tracks[0], seeded.tracks[1], seeded.tracks[2]]
    );
    for item in &appended {
        assert_eq!(
            change_row(&app, "playlistItem", &item.id.to_string()).await,
            Some(("upsert".to_owned(), Some(user.id)))
        );
    }
}

#[tokio::test]
async fn long_keys_rebalance_playlist() {
    let app = TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let seeded = seed(&app).await;
    let client = app.client(&token);
    let playlist = create_playlist(&client, &app, serde_json::json!({ "name": "Rebalance" })).await;
    let items = add_items(
        &client,
        &app,
        playlist.id,
        serde_json::json!({ "trackIds": [seeded.tracks[0], seeded.tracks[1], seeded.tracks[2]] }),
    )
    .await;
    let long = "0".repeat(64);
    let mut writer = app.state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE playlist_items SET position = ? WHERE id = ?",
        long,
        items[0].id
    )
    .execute(&mut *writer)
    .await
    .expect("force long key");
    drop(writer);

    add_items(
        &client,
        &app,
        playlist.id,
        serde_json::json!({ "trackIds": [seeded.tracks[3]] }),
    )
    .await;

    let after = playlist_items(&app, playlist.id).await;
    assert_eq!(after.len(), 4);
    for item in &after {
        assert!(
            item.position.len() <= 60,
            "position still long: {}",
            item.position.len()
        );
        assert_eq!(
            change_row(&app, "playlistItem", &item.id.to_string()).await,
            Some(("upsert".to_owned(), Some(user.id)))
        );
    }
    assert_eq!(
        after.iter().map(|item| item.track_id).collect::<Vec<_>>(),
        vec![
            seeded.tracks[0],
            seeded.tracks[1],
            seeded.tracks[2],
            seeded.tracks[3]
        ]
    );
}

#[tokio::test]
async fn likes_are_idempotent_and_change() {
    let app = TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let (_, other_token) = app.create_user(UserRole::User).await;
    let seeded = seed(&app).await;
    let client = app.client(&token);
    let other = app.client(&other_token);
    let track = seeded.tracks[0];

    let put = client
        .put(app.url(&format!("/api/v1/likes/track/{track}")))
        .send()
        .await
        .expect("put like");
    assert_eq!(put.status(), StatusCode::OK);
    let like: Like = put.json().await.expect("like body");
    assert_eq!(like.kind, LikeKind::Track);
    assert_eq!(like.item_id, track);
    let again = client
        .put(app.url(&format!("/api/v1/likes/track/{track}")))
        .send()
        .await
        .expect("put like again");
    assert_eq!(again.status(), StatusCode::OK);
    let like_again: Like = again.json().await.expect("like again");
    assert_eq!(like_again.created_at, like.created_at);
    let count: i64 = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM likes WHERE user_id = ?"#,
        user.id
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("like count");
    assert_eq!(count, 1);
    let key = format!("track:{track}");
    assert_eq!(
        change_row(&app, "like", &key).await,
        Some(("upsert".to_owned(), Some(user.id)))
    );

    for kind in ["album", "artist"] {
        let id = if kind == "album" {
            seeded.album1
        } else {
            seeded.artist1
        };
        let response = client
            .put(app.url(&format!("/api/v1/likes/{kind}/{id}")))
            .send()
            .await
            .expect("put other like");
        assert_eq!(response.status(), StatusCode::OK);
    }

    let other_like = other
        .put(app.url(&format!("/api/v1/likes/track/{track}")))
        .send()
        .await
        .expect("other like");
    assert_eq!(other_like.status(), StatusCode::OK);

    let delete = client
        .delete(app.url(&format!("/api/v1/likes/track/{track}")))
        .send()
        .await
        .expect("delete like");
    assert_eq!(delete.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        change_row(&app, "like", &key).await,
        Some(("delete".to_owned(), Some(user.id)))
    );
    let delete_again = client
        .delete(app.url(&format!("/api/v1/likes/track/{track}")))
        .send()
        .await
        .expect("delete like again");
    assert_eq!(delete_again.status(), StatusCode::NO_CONTENT);
    let other_count: i64 = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM likes WHERE user_id != ?"#,
        user.id
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("other count");
    assert_eq!(other_count, 1);
}

#[tokio::test]
async fn plays_history_paging_and_stats() {
    let app = TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let (other_user, other_token) = app.create_user(UserRole::User).await;
    let seeded = seed(&app).await;
    let client = app.client(&token);
    let other = app.client(&other_token);

    let missing = client
        .post(app.url("/api/v1/plays"))
        .json(&serde_json::json!({
            "trackId": Id::new(),
            "startedAt": 1,
            "playedMs": 1000,
            "completed": true
        }))
        .send()
        .await
        .expect("missing track play");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    let too_long = client
        .post(app.url("/api/v1/plays"))
        .json(&serde_json::json!({
            "trackId": seeded.tracks[0],
            "startedAt": 1,
            "playedMs": DURATION_MS + 5001,
            "completed": true
        }))
        .send()
        .await
        .expect("too long play");
    assert_eq!(too_long.status(), StatusCode::BAD_REQUEST);
    let negative = client
        .post(app.url("/api/v1/plays"))
        .json(&serde_json::json!({
            "trackId": seeded.tracks[0],
            "startedAt": 1,
            "playedMs": -1,
            "completed": false
        }))
        .send()
        .await
        .expect("negative play");
    assert_eq!(negative.status(), StatusCode::BAD_REQUEST);
    let valid = client
        .post(app.url("/api/v1/plays"))
        .json(&serde_json::json!({
            "trackId": seeded.tracks[0],
            "startedAt": 1000,
            "playedMs": 1000,
            "completed": true
        }))
        .send()
        .await
        .expect("valid play");
    assert_eq!(valid.status(), StatusCode::NO_CONTENT);
    let play_row = sqlx::query!(
        r#"SELECT user_id AS "user_id!: Id", track_id AS "track_id!: Id",
                  started_at AS "started_at!: i64", played_ms AS "played_ms!: i64",
                  completed AS "completed!: i64", device_id AS "device_id: Id"
           FROM plays WHERE user_id = ?"#,
        user.id
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("play row");
    assert_eq!(play_row.track_id, seeded.tracks[0]);
    assert_eq!(play_row.started_at, 1000);
    assert_eq!(play_row.played_ms, 1000);
    assert_eq!(play_row.completed, 1);
    common::expect_metrics(
        &app.base_url,
        &[
            "mukke_plays_total{completed=\"true\"} 1",
            "mukke_played_milliseconds_total 1000",
        ],
    )
    .await;
    assert!(play_row.device_id.is_some());

    let timestamps = [2000_i64, 3000, 3000, 4000, 4000, 5000];
    for timestamp in timestamps {
        let response = client
            .post(app.url("/api/v1/plays"))
            .json(&serde_json::json!({
                "trackId": seeded.tracks[1],
                "startedAt": timestamp,
                "playedMs": 500,
                "completed": false
            }))
            .send()
            .await
            .expect("seed history play");
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }

    let mut seen = HashSet::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0;
    loop {
        let url = match &cursor {
            Some(cursor) => app.url(&format!("/api/v1/history?limit=3&before={cursor}")),
            None => app.url("/api/v1/history?limit=3"),
        };
        let response = client.get(url).send().await.expect("history");
        assert_eq!(response.status(), StatusCode::OK);
        let page: HistoryPage = response.json().await.expect("history page");
        pages += 1;
        for item in &page.items {
            assert!(seen.insert(item.id), "duplicate history item");
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(seen.len(), 7);
    assert_eq!(pages, 3);
    let before = client
        .get(app.url("/api/v1/history?before=3000"))
        .send()
        .await
        .expect("before history");
    let old_page: HistoryPage = before.json().await.expect("old page");
    assert!(old_page.items.iter().all(|item| item.started_at < 3000));

    let other_play = other
        .post(app.url("/api/v1/plays"))
        .json(&serde_json::json!({
            "trackId": seeded.tracks[0],
            "startedAt": now_ms(),
            "playedMs": 7000,
            "completed": true
        }))
        .send()
        .await
        .expect("other play");
    assert_eq!(other_play.status(), StatusCode::NO_CONTENT);

    let now = now_ms();
    let day = 86_400_000_i64;
    for (track, started_at, played_ms) in [
        (seeded.tracks[0], now - 1_000, 1000_i64),
        (seeded.tracks[0], now - day, 500),
        (seeded.tracks[1], now - 1_000, 2000),
        (seeded.tracks[2], now - 10 * day, 3000),
        (seeded.tracks[2], now - 100 * day, 4000),
    ] {
        let response = client
            .post(app.url("/api/v1/plays"))
            .json(&serde_json::json!({
                "trackId": track,
                "startedAt": started_at,
                "playedMs": played_ms,
                "completed": true
            }))
            .send()
            .await
            .expect("stats play");
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
    let other_recent = other
        .post(app.url("/api/v1/plays"))
        .json(&serde_json::json!({
            "trackId": seeded.tracks[1],
            "startedAt": now - 1000,
            "playedMs": 2000,
            "completed": true
        }))
        .send()
        .await
        .expect("other recent");
    assert_eq!(other_recent.status(), StatusCode::NO_CONTENT);
    let _ = other_user;

    let top_tracks: Vec<TopStat> = client
        .get(app.url("/api/v1/stats/top?kind=track&range=7d"))
        .send()
        .await
        .expect("track stats")
        .json()
        .await
        .expect("track stats body");
    assert_eq!(top_tracks.len(), 2);
    assert_eq!(top_tracks[0].id, seeded.tracks[0]);
    assert_eq!(top_tracks[0].plays, 2);
    assert_eq!(top_tracks[0].played_ms, 1500);
    assert_eq!(top_tracks[1].id, seeded.tracks[1]);
    assert_eq!(top_tracks[1].plays, 1);
    assert_eq!(top_tracks[1].played_ms, 2000);

    let top_albums: Vec<TopStat> = client
        .get(app.url("/api/v1/stats/top?kind=album&range=7d"))
        .send()
        .await
        .expect("album stats")
        .json()
        .await
        .expect("album stats body");
    assert_eq!(top_albums.len(), 1);
    assert_eq!(top_albums[0].id, seeded.album1);
    assert_eq!(top_albums[0].plays, 3);
    assert_eq!(top_albums[0].played_ms, 3500);

    let top_artists: Vec<TopStat> = client
        .get(app.url("/api/v1/stats/top?kind=artist&range=7d"))
        .send()
        .await
        .expect("artist stats")
        .json()
        .await
        .expect("artist stats body");
    assert_eq!(top_artists.len(), 2);
    assert_eq!(top_artists[0].id, seeded.artist1);
    assert_eq!(top_artists[0].plays, 3);
    assert_eq!(top_artists[0].played_ms, 3500);
    assert_eq!(top_artists[1].id, seeded.artist2);
    assert_eq!(top_artists[1].plays, 2);
    assert_eq!(top_artists[1].played_ms, 1500);

    let month_tracks: Vec<TopStat> = client
        .get(app.url("/api/v1/stats/top?kind=track&range=30d"))
        .send()
        .await
        .expect("month stats")
        .json()
        .await
        .expect("month stats body");
    assert_eq!(month_tracks.len(), 3);
    assert_eq!(month_tracks[0].id, seeded.tracks[0]);
    assert_eq!(month_tracks[1].id, seeded.tracks[2]);
    assert_eq!(month_tracks[1].plays, 1);
    assert_eq!(month_tracks[1].played_ms, 3000);
    assert_eq!(month_tracks[2].id, seeded.tracks[1]);
    assert_eq!(month_tracks[2].plays, 1);
    assert_eq!(month_tracks[2].played_ms, 2000);

    let all_tracks: Vec<TopStat> = client
        .get(app.url("/api/v1/stats/top?kind=track&range=all"))
        .send()
        .await
        .expect("all stats")
        .json()
        .await
        .expect("all stats body");
    assert_eq!(all_tracks.len(), 3);
    assert_eq!(all_tracks[0].id, seeded.tracks[1]);
    assert_eq!(all_tracks[0].plays, 7);
    assert_eq!(all_tracks[0].played_ms, 5000);
    assert_eq!(all_tracks[1].id, seeded.tracks[0]);
    assert_eq!(all_tracks[1].plays, 3);
    assert_eq!(all_tracks[1].played_ms, 2500);
    assert_eq!(all_tracks[2].id, seeded.tracks[2]);
    assert_eq!(all_tracks[2].plays, 2);
    assert_eq!(all_tracks[2].played_ms, 7000);

    let month_albums: Vec<TopStat> = client
        .get(app.url("/api/v1/stats/top?kind=album&range=30d"))
        .send()
        .await
        .expect("month album stats")
        .json()
        .await
        .expect("month album stats body");
    assert_eq!(month_albums.len(), 2);
    assert_eq!(month_albums[0].id, seeded.album1);
    assert_eq!(month_albums[1].id, seeded.album2);

    let limited: Vec<TopStat> = client
        .get(app.url("/api/v1/stats/top?kind=track&range=7d&limit=1"))
        .send()
        .await
        .expect("limited stats")
        .json()
        .await
        .expect("limited stats body");
    assert_eq!(limited.len(), 1);
    let bad_kind = client
        .get(app.url("/api/v1/stats/top?kind=nope&range=7d"))
        .send()
        .await
        .expect("bad kind");
    assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);
    let bad_range = client
        .get(app.url("/api/v1/stats/top?kind=track&range=nope"))
        .send()
        .await
        .expect("bad range");
    assert_eq!(bad_range.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn budget_adding_500_tracks() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let seeded = seed(&app).await;
    let client = app.client(&token);
    let playlist = create_playlist(&client, &app, serde_json::json!({ "name": "Big" })).await;

    let mut track_ids = Vec::with_capacity(500);
    let now = now_ms();
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    for index in 0..500 {
        let id = Id::new();
        track_ids.push(id);
        let title = format!("Bulk {index}");
        let path = format!("bulk-{index}.mp3");
        let hash = vec![u8::try_from(index % 256).unwrap_or(0); 32];
        sqlx::query!(
            "INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no, duration_ms,
                                 path, size, mtime, content_hash, format, sample_rate, channels,
                                 added_at, updated_at)
             VALUES (?, ?, ?, ?, 1, ?, ?, ?, 1, 1, ?, 'mp3', 44100, 2, ?, ?)",
            id,
            seeded.album1,
            title,
            title,
            index,
            DURATION_MS,
            path,
            hash,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("bulk track");
        sqlx::query!(
            "INSERT INTO track_artists (track_id, artist_id, position) VALUES (?, ?, 0)",
            id,
            seeded.artist1
        )
        .execute(&mut *tx)
        .await
        .expect("bulk track artist");
    }
    tx.commit().await.expect("commit");
    drop(writer);

    let mut timings = Vec::new();
    for _ in 0..3 {
        let started = Instant::now();
        let response = client
            .post(app.url(&format!("/api/v1/playlists/{}/items", playlist.id)))
            .json(&serde_json::json!({ "trackIds": track_ids }))
            .send()
            .await
            .expect("add 500");
        timings.push(started.elapsed());
        assert_eq!(response.status(), StatusCode::OK);
        let items: Vec<PlaylistItem> = response.json().await.expect("500 items");
        assert_eq!(items.len(), 500);
    }
    let best = timings.iter().min().expect("timings");
    println!("adding 500 tracks took {timings:?}");
    assert!(best.as_millis() < 50, "adding 500 tracks took {timings:?}");
}
