use crate::common;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use common::TestApp;
use mukke_api::Id;
use mukke_api::entities::{LikeKind, UserRole};
use mukke_api::sync::{Change, ChangeData, ChangeEntity, ChangeOp, SyncResponse};
use mukke_server::changes;
use mukke_server::time::now_ms;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT_ENCODING, AUTHORIZATION, CONTENT_ENCODING, CONTENT_LENGTH};
use sqlx::{Connection, SqliteConnection};

async fn insert_artist(tx: &mut SqliteConnection, id: Id, name: &str, key: &str) {
    let now = now_ms();
    sqlx::query!(
        "INSERT INTO artists (id, name, sort_name, match_key, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        id,
        name,
        name,
        key,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert artist");
}

async fn insert_album(tx: &mut SqliteConnection, id: Id, title: &str, artist: Id, key: &str) {
    let now = now_ms();
    sqlx::query!(
        "INSERT INTO albums (id, title, sort_title, artist_id, match_key, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        id,
        title,
        title,
        artist,
        key,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert album");
}

async fn insert_track(tx: &mut SqliteConnection, id: Id, album: Id, title: &str, artists: &[Id]) {
    let now = now_ms();
    let path = format!("{id}.mp3");
    let content_hash = id.to_string().into_bytes();
    sqlx::query!(
        "INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no, duration_ms,
                             path, size, mtime, content_hash, format, sample_rate, channels,
                             has_lyrics, added_at, updated_at)
         VALUES (?, ?, ?, ?, 1, 1, 1000, ?, 1, 1, ?, 'mp3', 44100, 2, 0, ?, ?)",
        id,
        album,
        title,
        title,
        path,
        content_hash,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert track");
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
        .expect("insert track artist");
    }
}

async fn insert_playlist(tx: &mut SqliteConnection, id: Id, owner: Id, name: &str) {
    let now = now_ms();
    sqlx::query!(
        "INSERT INTO playlists (id, owner_id, name, description, created_at, updated_at)
         VALUES (?, ?, ?, '', ?, ?)",
        id,
        owner,
        name,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert playlist");
}

async fn insert_playlist_item(
    tx: &mut SqliteConnection,
    id: Id,
    playlist: Id,
    track: Id,
    position: &str,
) {
    let now = now_ms();
    sqlx::query!(
        "INSERT INTO playlist_items (id, playlist_id, track_id, position, added_at)
         VALUES (?, ?, ?, ?, ?)",
        id,
        playlist,
        track,
        position,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert playlist item");
}

async fn insert_like(tx: &mut SqliteConnection, user: Id, kind: LikeKind, item: Id) {
    let now = now_ms();
    sqlx::query!(
        "INSERT INTO likes (user_id, kind, item_id, created_at) VALUES (?, ?, ?, ?)",
        user,
        kind,
        item,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert like");
}

async fn record(
    tx: &mut SqliteConnection,
    entity: &str,
    id: Id,
    op: &str,
    user_id: Option<Id>,
) -> i64 {
    let entity_id = id.to_string();
    changes::record(tx, entity, &entity_id, op, user_id)
        .await
        .expect("record change")
}

async fn sync_page(app: &TestApp, token: &str, query: &str) -> SyncResponse {
    let response = app
        .client(token)
        .get(app.url(&format!("/api/v1/sync?{query}")))
        .send()
        .await
        .expect("sync request");
    assert_eq!(response.status(), StatusCode::OK);
    response.json().await.expect("sync json")
}

struct LibraryIds {
    artist_a: Id,
    artist_b: Id,
    album: Id,
    track: Id,
}

async fn seed_library(app: &TestApp) -> LibraryIds {
    let artist_a = Id::new();
    let artist_b = Id::new();
    let album = Id::new();
    let track = Id::new();
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    insert_artist(&mut tx, artist_a, "Artist A", "artist-a").await;
    insert_artist(&mut tx, artist_b, "Artist B", "artist-b").await;
    insert_album(&mut tx, album, "Album", artist_a, "album").await;
    insert_track(&mut tx, track, album, "Track", &[artist_a, artist_b]).await;
    record(&mut tx, "artist", artist_a, "upsert", None).await;
    record(&mut tx, "artist", artist_b, "upsert", None).await;
    record(&mut tx, "album", album, "upsert", None).await;
    record(&mut tx, "track", track, "upsert", None).await;
    tx.commit().await.expect("commit");
    LibraryIds {
        artist_a,
        artist_b,
        album,
        track,
    }
}

#[tokio::test]
async fn guest_gets_library_and_users_only_their_own() {
    let app = TestApp::spawn().await;
    let (user_a, token_a) = app.create_user(UserRole::User).await;
    let (user_b, token_b) = app.create_user(UserRole::User).await;
    let guest = app.create_guest().await;
    let library = seed_library(&app).await;
    let playlist_a = Id::new();
    let item_a = Id::new();
    let playlist_b = Id::new();
    let item_b = Id::new();
    let track_like_key = format!("track:{}", library.track);
    let album_like_key = format!("album:{}", library.album);
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    insert_playlist(&mut tx, playlist_a, user_a.id, "A's playlist").await;
    insert_playlist_item(&mut tx, item_a, playlist_a, library.track, "a").await;
    insert_like(&mut tx, user_a.id, LikeKind::Track, library.track).await;
    insert_playlist(&mut tx, playlist_b, user_b.id, "B's playlist").await;
    insert_playlist_item(&mut tx, item_b, playlist_b, library.track, "b").await;
    insert_like(&mut tx, user_b.id, LikeKind::Album, library.album).await;
    record(&mut tx, "playlist", playlist_a, "upsert", Some(user_a.id)).await;
    record(&mut tx, "playlistItem", item_a, "upsert", Some(user_a.id)).await;
    let seq_like_a = changes::record(&mut tx, "like", &track_like_key, "upsert", Some(user_a.id))
        .await
        .expect("record like a");
    record(&mut tx, "playlist", playlist_b, "upsert", Some(user_b.id)).await;
    record(&mut tx, "playlistItem", item_b, "upsert", Some(user_b.id)).await;
    let seq_like_b = changes::record(&mut tx, "like", &album_like_key, "upsert", Some(user_b.id))
        .await
        .expect("record like b");
    tx.commit().await.expect("commit");
    drop(writer);

    let guest_response = sync_page(&app, &guest, "since=0").await;
    assert!(!guest_response.reset);
    assert!(!guest_response.has_more);
    assert_eq!(guest_response.changes.len(), 4);
    assert!(guest_response.changes.iter().all(|change| matches!(
        change.entity,
        ChangeEntity::Artist | ChangeEntity::Album | ChangeEntity::Track
    )));
    let guest_track = guest_response
        .changes
        .iter()
        .find(|change| change.id == library.track.to_string())
        .expect("library track change");
    let ChangeData::Track(track) = guest_track.data.as_ref().expect("track data") else {
        panic!("expected track data");
    };
    assert_eq!(track.title, "Track");
    assert_eq!(track.artist_ids, vec![library.artist_a, library.artist_b]);
    assert_eq!(guest_response.server_seq, seq_like_b);

    let loaded = mukke_server::sync::load_entities(
        &app.state.db.reader,
        "track",
        &[library.track.to_string()],
    )
    .await
    .expect("load track");
    assert_eq!(loaded.len(), 1);
    let Some(ChangeData::Track(track)) = loaded[0].data.as_ref() else {
        panic!("expected track data from load_entities");
    };
    assert_eq!(track.artist_ids, vec![library.artist_a, library.artist_b]);

    let response_a = sync_page(&app, &token_a, "since=0").await;
    let ids_a: HashSet<&str> = response_a
        .changes
        .iter()
        .map(|change| change.id.as_str())
        .collect();
    assert!(ids_a.contains(playlist_a.to_string().as_str()));
    assert!(ids_a.contains(item_a.to_string().as_str()));
    assert!(ids_a.contains(track_like_key.as_str()));
    assert!(!ids_a.contains(playlist_b.to_string().as_str()));
    assert!(!ids_a.contains(item_b.to_string().as_str()));
    assert!(!ids_a.contains(album_like_key.as_str()));
    assert!(response_a.changes.iter().any(|change| {
        change.id == track_like_key
            && matches!(
                change.data.as_ref(),
                Some(ChangeData::Like(like))
                    if like.kind == LikeKind::Track && like.item_id == library.track
            )
    }));
    assert_eq!(
        response_a.changes.iter().map(|change| change.seq).max(),
        Some(seq_like_a)
    );
    assert_eq!(response_a.server_seq, seq_like_b);

    let response_b = sync_page(&app, &token_b, "since=0").await;
    let ids_b: HashSet<&str> = response_b
        .changes
        .iter()
        .map(|change| change.id.as_str())
        .collect();
    assert!(ids_b.contains(playlist_b.to_string().as_str()));
    assert!(ids_b.contains(item_b.to_string().as_str()));
    assert!(ids_b.contains(album_like_key.as_str()));
    assert!(!ids_b.contains(playlist_a.to_string().as_str()));
    assert!(!ids_b.contains(item_a.to_string().as_str()));
    assert!(!ids_b.contains(track_like_key.as_str()));
    assert!(response_b.changes.iter().any(|change| {
        change.id == album_like_key
            && matches!(
                change.data.as_ref(),
                Some(ChangeData::Like(like))
                    if like.kind == LikeKind::Album && like.item_id == library.album
            )
    }));
}

#[tokio::test]
async fn delete_arrives_as_tombstone() {
    let app = TestApp::spawn().await;
    let guest = app.create_guest().await;
    let library = seed_library(&app).await;
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    sqlx::query!("DELETE FROM tracks WHERE id = ?", library.track)
        .execute(&mut *tx)
        .await
        .expect("delete track");
    let delete_seq = record(&mut tx, "track", library.track, "delete", None).await;
    tx.commit().await.expect("commit");
    drop(writer);

    let response = sync_page(&app, &guest, "since=0").await;
    let track_changes: Vec<&Change> = response
        .changes
        .iter()
        .filter(|change| change.id == library.track.to_string())
        .collect();
    assert_eq!(track_changes.len(), 1);
    assert_eq!(track_changes[0].op, ChangeOp::Delete);
    assert_eq!(track_changes[0].seq, delete_seq);
    assert!(track_changes[0].data.is_none());
}

#[tokio::test]
async fn paging_returns_every_change_exactly_once() {
    let app = TestApp::spawn().await;
    let guest = app.create_guest().await;
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    let mut expected = Vec::new();
    for index in 0..7 {
        let id = Id::new();
        let name = format!("Artist {index}");
        let key = format!("artist-{index}");
        insert_artist(&mut tx, id, &name, &key).await;
        expected.push(record(&mut tx, "artist", id, "upsert", None).await);
    }
    tx.commit().await.expect("commit");
    drop(writer);
    expected.sort_unstable();

    let mut since = 0;
    let mut seen = Vec::new();
    let mut pages = 0;
    loop {
        let page = sync_page(&app, &guest, &format!("since={since}&limit=3")).await;
        assert!(!page.reset);
        assert_eq!(page.server_seq, *expected.last().expect("expected"));
        assert!(page.changes.len() <= 3);
        for change in &page.changes {
            assert_eq!(change.op, ChangeOp::Upsert);
            assert!(matches!(change.data, Some(ChangeData::Artist(_))));
            seen.push(change.seq);
        }
        pages += 1;
        since = page.next_since;
        if !page.has_more {
            break;
        }
    }
    assert_eq!(pages, 3);
    assert_eq!(seen, expected);
    assert_eq!(
        seen.iter().copied().collect::<HashSet<_>>().len(),
        seen.len()
    );

    let empty = sync_page(&app, &guest, &format!("since={since}&limit=3")).await;
    assert!(!empty.reset);
    assert!(empty.changes.is_empty());
    assert!(!empty.has_more);
    assert_eq!(empty.next_since, since);
    assert_eq!(empty.server_seq, since);
}

#[tokio::test]
async fn compaction_prunes_old_tombstones_and_resets_stale_clients() {
    let app = TestApp::spawn().await;
    let guest = app.create_guest().await;
    let old_one = Id::new();
    let old_two = Id::new();
    let recent = Id::new();
    let live = Id::new();
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    insert_artist(&mut tx, live, "Live", "live").await;
    let seq_old_one = record(&mut tx, "track", old_one, "delete", None).await;
    let seq_old_two = record(&mut tx, "track", old_two, "delete", None).await;
    let seq_recent = record(&mut tx, "track", recent, "delete", None).await;
    let seq_live = record(&mut tx, "artist", live, "upsert", None).await;
    let old_at = now_ms() - 91 * 24 * 60 * 60 * 1000;
    for seq in [seq_old_one, seq_old_two] {
        sqlx::query!("UPDATE changes SET at = ? WHERE seq = ?", old_at, seq)
            .execute(&mut *tx)
            .await
            .expect("age tombstone");
    }
    tx.commit().await.expect("commit");
    drop(writer);

    mukke_server::sync::compact(&app.state)
        .await
        .expect("compact");
    let remaining: Vec<i64> =
        sqlx::query_scalar!(r#"SELECT seq AS "seq!: i64" FROM changes ORDER BY seq"#)
            .fetch_all(&app.state.db.reader)
            .await
            .expect("remaining changes");
    assert_eq!(remaining, vec![seq_recent, seq_live]);
    let min_seq: String =
        sqlx::query_scalar!("SELECT value FROM settings WHERE key = 'sync_min_seq'")
            .fetch_one(&app.state.db.reader)
            .await
            .expect("sync_min_seq");
    assert_eq!(min_seq, seq_recent.to_string());

    let stale = sync_page(&app, &guest, &format!("since={seq_old_one}")).await;
    assert!(stale.reset);
    assert!(stale.changes.is_empty());
    assert_eq!(stale.server_seq, seq_live);

    let fresh = sync_page(&app, &guest, "since=0").await;
    assert!(!fresh.reset);
    assert_eq!(fresh.changes.len(), 2);
    assert_eq!(fresh.changes[0].op, ChangeOp::Delete);
    assert!(fresh.changes[0].data.is_none());
    assert_eq!(fresh.changes[1].seq, seq_live);
    assert!(matches!(fresh.changes[1].data, Some(ChangeData::Artist(_))));

    let current = sync_page(&app, &guest, &format!("since={seq_recent}")).await;
    assert!(!current.reset);
    assert_eq!(current.changes.len(), 1);
    assert_eq!(current.changes[0].seq, seq_live);

    let caught_up = sync_page(&app, &guest, &format!("since={seq_live}")).await;
    assert!(!caught_up.reset);
    assert!(caught_up.changes.is_empty());
    assert_eq!(caught_up.next_since, seq_live);
    assert_eq!(caught_up.server_seq, seq_live);
}

#[tokio::test]
async fn sync_rejects_bad_query() {
    let app = TestApp::spawn().await;
    let guest = app.create_guest().await;
    let client = app.client(&guest);
    let missing = client
        .get(app.url("/api/v1/sync"))
        .send()
        .await
        .expect("missing since");
    assert_eq!(missing.status(), StatusCode::BAD_REQUEST);
    let bad = client
        .get(app.url("/api/v1/sync?since=abc"))
        .send()
        .await
        .expect("bad since");
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    let zero_limit = client
        .get(app.url("/api/v1/sync?since=0&limit=0"))
        .send()
        .await
        .expect("zero limit");
    assert_eq!(zero_limit.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
#[ignore = "benchmark of 20,000 tracks and user playlists"]
async fn sync_benchmark() {
    const ARTISTS: usize = 800;
    const ALBUMS: usize = 2_000;
    const TRACKS: usize = 20_000;
    const PLAYLISTS: usize = 50;
    const ITEMS: usize = 3_000;

    let app = TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let now = now_ms();
    let artists: Vec<Id> = (0..ARTISTS).map(|_| Id::new()).collect();
    let albums: Vec<Id> = (0..ALBUMS).map(|_| Id::new()).collect();
    let tracks: Vec<Id> = (0..TRACKS).map(|_| Id::new()).collect();
    let playlists: Vec<Id> = (0..PLAYLISTS).map(|_| Id::new()).collect();
    let items: Vec<Id> = (0..ITEMS).map(|_| Id::new()).collect();
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    for (index, id) in artists.iter().enumerate() {
        let name = format!("Artist {index}");
        let key = format!("artist-{index}");
        sqlx::query!(
            "INSERT INTO artists (id, name, sort_name, match_key, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            *id,
            name,
            name,
            key,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("artist");
    }
    for (index, id) in albums.iter().enumerate() {
        let title = format!("Album {index}");
        let key = format!("album-{index}");
        let artist = artists[index % ARTISTS];
        sqlx::query!(
            "INSERT INTO albums (id, title, sort_title, artist_id, match_key, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            *id,
            title,
            title,
            artist,
            key,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("album");
    }
    for (index, id) in tracks.iter().enumerate() {
        let title = format!("Track {index}");
        let sort_title = format!("Track {index:05}");
        let path = format!("track-{index}.mp3");
        let content_hash = id.to_string().into_bytes();
        let track_no = i64::try_from(index).unwrap_or(0);
        let album = albums[index % ALBUMS];
        let artist = artists[index % ARTISTS];
        sqlx::query!(
            "INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no, duration_ms,
                                 path, size, mtime, content_hash, format, sample_rate, channels,
                                 added_at, updated_at)
             VALUES (?, ?, ?, ?, 1, ?, 1000, ?, 1, 1, ?, 'mp3', 44100, 2, ?, ?)",
            *id,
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
        sqlx::query!(
            "INSERT INTO track_artists (track_id, artist_id, position) VALUES (?, ?, 0)",
            *id,
            artist
        )
        .execute(&mut *tx)
        .await
        .expect("track artist");
    }
    for (index, id) in playlists.iter().enumerate() {
        let name = format!("Playlist {index}");
        sqlx::query!(
            "INSERT INTO playlists (id, owner_id, name, description, created_at, updated_at)
             VALUES (?, ?, ?, '', ?, ?)",
            *id,
            user.id,
            name,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("playlist");
    }
    for (index, id) in items.iter().enumerate() {
        let playlist = playlists[index % PLAYLISTS];
        let track = tracks[index % TRACKS];
        let position = format!("{:05}", index / PLAYLISTS);
        sqlx::query!(
            "INSERT INTO playlist_items (id, playlist_id, track_id, position, added_at)
             VALUES (?, ?, ?, ?, ?)",
            *id,
            playlist,
            track,
            position,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("playlist item");
    }
    for id in &tracks {
        let entity_id = id.to_string();
        sqlx::query!(
            "INSERT INTO changes (entity, entity_id, op, user_id, at)
             VALUES ('track', ?, 'upsert', NULL, ?)",
            entity_id,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("track change");
    }
    for id in &albums {
        let entity_id = id.to_string();
        sqlx::query!(
            "INSERT INTO changes (entity, entity_id, op, user_id, at)
             VALUES ('album', ?, 'upsert', NULL, ?)",
            entity_id,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("album change");
    }
    for id in &artists {
        let entity_id = id.to_string();
        sqlx::query!(
            "INSERT INTO changes (entity, entity_id, op, user_id, at)
             VALUES ('artist', ?, 'upsert', NULL, ?)",
            entity_id,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("artist change");
    }
    let owner = Some(user.id);
    for id in &playlists {
        let entity_id = id.to_string();
        sqlx::query!(
            "INSERT INTO changes (entity, entity_id, op, user_id, at)
             VALUES ('playlist', ?, 'upsert', ?, ?)",
            entity_id,
            owner,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("playlist change");
    }
    for id in &items {
        let entity_id = id.to_string();
        sqlx::query!(
            "INSERT INTO changes (entity, entity_id, op, user_id, at)
             VALUES ('playlistItem', ?, 'upsert', ?, ?)",
            entity_id,
            owner,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("playlist item change");
    }
    tx.commit().await.expect("commit");
    drop(writer);

    let client = app.client(&token);
    let started = Instant::now();
    let response = client
        .get(app.url("/api/v1/sync?since=0"))
        .send()
        .await
        .expect("sync");
    let elapsed = started.elapsed();
    assert_eq!(response.status(), StatusCode::OK);
    let content_length = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok());
    let page: SyncResponse = response.json().await.expect("sync json");
    assert_eq!(page.changes.len(), 5_000);
    assert!(page.has_more);
    eprintln!(
        "benchmark sync since=0: {elapsed:?}, content-length {content_length:?}, serverSeq {}",
        page.server_seq
    );
    assert!(
        elapsed < Duration::from_millis(400),
        "benchmark sync took {elapsed:?}"
    );

    let raw = reqwest::Client::builder()
        .no_zstd()
        .build()
        .expect("client");
    let started = Instant::now();
    let compressed = raw
        .get(app.url("/api/v1/sync?since=0"))
        .header(ACCEPT_ENCODING, "zstd")
        .header(AUTHORIZATION, common::bearer(&token))
        .header("x-mukke", "1")
        .send()
        .await
        .expect("compressed sync");
    assert_eq!(compressed.status(), StatusCode::OK);
    let encoding = compressed
        .headers()
        .get(CONTENT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = compressed.bytes().await.expect("compressed body");
    eprintln!(
        "benchmark sync since=0 zstd: {encoding:?}, {} bytes in {:?}",
        body.len(),
        started.elapsed()
    );
    assert!(body.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]));
    assert!(
        body.len() < 1_500_000,
        "zstd payload is {} bytes",
        body.len()
    );

    let started = Instant::now();
    let response = client
        .get(app.url("/api/v1/sync?since=0&limit=10000"))
        .send()
        .await
        .expect("sync limit 10000");
    let elapsed = started.elapsed();
    assert_eq!(response.status(), StatusCode::OK);
    let page: SyncResponse = response.json().await.expect("sync json");
    assert_eq!(page.changes.len(), 10_000);
    eprintln!("benchmark sync since=0 limit=10000: {elapsed:?}");
}

#[tokio::test]
async fn lyrics_added_later_reach_sync() {
    let app = TestApp::spawn().await;
    let base = "The Testers/Second Wind (2025)/03 - Night";
    for ext in ["mp3", "lrc"] {
        let name = format!("{base}.{ext}");
        common::copy_fixture(&name, &app.state.paths.music.join(&name));
    }
    mukke_server::library::scan::request_scan(&app.state, true).await;
    while mukke_server::library::scan::status(&app.state)
        .await
        .running
    {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let (_user, token) = app.create_user(mukke_api::entities::UserRole::User).await;
    let body: serde_json::Value = app
        .client(&token)
        .get(app.url("/api/v1/sync?since=0"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let night = body["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|change| change["data"]["title"] == "Night")
        .expect("night track in sync");
    assert_eq!(night["data"]["hasLyrics"], true);
}

#[tokio::test]
async fn users_who_like_the_same_song_do_not_hide_each_others_likes() {
    let app = TestApp::spawn().await;
    let (_, first) = app.create_user(UserRole::User).await;
    let (_, second) = app.create_user(UserRole::User).await;
    let track = seed_library(&app).await.track;
    let url = app.url(&format!("/api/v1/likes/track/{track}"));
    let like_ops = async |token: &str| -> Vec<ChangeOp> {
        let page = sync_page(&app, token, "since=0").await;
        let likes = page
            .changes
            .into_iter()
            .filter(|change| change.entity == ChangeEntity::Like);
        likes.map(|change| change.op).collect()
    };

    for token in [&first, &second] {
        let response = app.client(token).put(&url).send().await.expect("like");
        assert_eq!(response.status(), StatusCode::OK);
    }
    assert_eq!(like_ops(&first).await, [ChangeOp::Upsert]);
    assert_eq!(like_ops(&second).await, [ChangeOp::Upsert]);

    let response = app.client(&second).delete(&url).send().await;
    assert_eq!(response.expect("unlike").status(), StatusCode::NO_CONTENT);
    assert_eq!(like_ops(&first).await, [ChangeOp::Upsert]);
    assert_eq!(like_ops(&second).await, [ChangeOp::Delete]);
}
