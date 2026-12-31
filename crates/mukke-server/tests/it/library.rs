use crate::common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{TestApp, copy_fixture, fixture};
use mukke_api::Id;
use mukke_api::entities::UserRole;
use mukke_api::library::{ActivityPeriod, ScanStatus, SongTotal, StorageUsage};
use mukke_server::library::scan;
use mukke_server::time::{DAY_MS, now_ms};
use reqwest::StatusCode;

fn copy_tree(source: &Path, destination: &Path) {
    std::fs::create_dir_all(destination).expect("destination");
    for entry in std::fs::read_dir(source).expect("read fixtures") {
        let entry = entry.expect("fixture entry");
        let target = destination.join(entry.file_name());
        if entry.file_type().expect("fixture type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy fixture");
        }
    }
}

async fn admin(app: &TestApp) -> (reqwest::Client, String) {
    let (user, token) = app.create_user(UserRole::Admin).await;
    (app.client(&token), user.id.to_string())
}

async fn wait_scan(client: &reqwest::Client, app: &TestApp) -> ScanStatus {
    let started = Instant::now();
    loop {
        let response = client
            .get(app.url("/api/v1/admin/scan"))
            .send()
            .await
            .expect("scan status");
        assert_eq!(response.status(), StatusCode::OK);
        let status: ScanStatus = response.json().await.expect("scan status json");
        if !status.running {
            return status;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "scan timed out"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn start_scan(client: &reqwest::Client, app: &TestApp, full: bool) -> ScanStatus {
    let response = client
        .post(app.url("/api/v1/admin/scan"))
        .json(&serde_json::json!({ "full": full }))
        .send()
        .await
        .expect("start scan");
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let status: ScanStatus = response.json().await.expect("start scan json");
    assert!(status.running);
    wait_scan(client, app).await
}

async fn count(app: &TestApp, sql: &'static str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql)
        .fetch_one(&app.state.db.reader)
        .await
        .expect("count query")
}

#[tokio::test]
async fn scan_fixtures_imports_everything_and_second_scan_is_noop() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    wait_scan(&client, &app).await;
    copy_tree(&fixture(""), &app.state.config.music_dir);
    let status = start_scan(&client, &app, true).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    assert_eq!(status.files_seen, 6);
    assert_eq!(status.files_changed, 6);
    let formats: Vec<(String, String)> =
        sqlx::query_as("SELECT title, format FROM tracks ORDER BY title")
            .fetch_all(&app.state.db.reader)
            .await
            .expect("formats");
    assert_eq!(
        formats,
        vec![
            ("Dawn".to_owned(), "m4a".to_owned()),
            ("Dusk".to_owned(), "m4a".to_owned()),
            ("Evening".to_owned(), "opus".to_owned()),
            ("Morning".to_owned(), "mp3".to_owned()),
            ("Night".to_owned(), "mp3".to_owned()),
            ("Noon".to_owned(), "flac".to_owned())
        ]
    );
    let morning: (i64, i64, i64, i64, Option<i64>, String) = sqlx::query_as(
        "SELECT duration_ms, sample_rate, channels, disc_no, track_no, genre FROM tracks WHERE title = 'Morning'",
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("morning fields");
    assert_eq!(morning, (2000, 44100, 1, 1, Some(1), "Test".to_owned()));
    let dusk: (i64, i64) =
        sqlx::query_as("SELECT disc_no, track_no FROM tracks WHERE title = 'Dusk'")
            .fetch_one(&app.state.db.reader)
            .await
            .expect("dusk disc");
    assert_eq!(dusk, (2, 1));
    let album_types: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT title, release_type FROM albums ORDER BY title")
            .fetch_all(&app.state.db.reader)
            .await
            .expect("album types");
    assert_eq!(
        album_types,
        vec![
            ("First Light".to_owned(), Some("album".to_owned())),
            ("Second Wind".to_owned(), Some("album".to_owned()))
        ]
    );
    assert_eq!(count(&app, "SELECT COUNT(*) FROM artists").await, 1);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM albums").await, 2);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM tracks").await, 6);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM artwork").await, 1);
    let artist: String = sqlx::query_scalar("SELECT name FROM artists")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("artist name");
    assert_eq!(artist, "The Testers");
    let albums: Vec<(String, Option<i64>)> =
        sqlx::query_as("SELECT title, year FROM albums ORDER BY title")
            .fetch_all(&app.state.db.reader)
            .await
            .expect("albums");
    assert_eq!(
        albums,
        vec![
            ("First Light".to_owned(), Some(2024)),
            ("Second Wind".to_owned(), Some(2025))
        ]
    );
    let night: (Vec<u8>, i64, Vec<u8>) = sqlx::query_as(
        "SELECT t.id, t.has_lyrics, t.artwork_id FROM tracks t WHERE t.title = 'Night'",
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("night track");
    assert_eq!(night.1, 1);
    assert_eq!(night.2.len(), 16);
    let lyrics: (i64, String, String) =
        sqlx::query_as("SELECT synced, body, source FROM lyrics WHERE track_id = ?")
            .bind(&night.0)
            .fetch_one(&app.state.db.reader)
            .await
            .expect("lyrics");
    assert_eq!(lyrics.0, 1);
    assert_eq!(lyrics.2, "sidecar");
    assert!(lyrics.1.contains("Night falls"));
    let album_artwork: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT artwork_id FROM albums WHERE title = 'Second Wind'")
            .fetch_one(&app.state.db.reader)
            .await
            .expect("album artwork");
    assert_eq!(album_artwork.as_deref(), Some(night.2.as_slice()));
    let artwork_files: usize = std::fs::read_dir(app.state.paths.artwork())
        .expect("artwork dir")
        .count();
    assert_eq!(artwork_files, 1);

    let changes_before = count(&app, "SELECT COUNT(*) FROM changes").await;
    let max_before: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(seq), 0) FROM changes")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("max seq");
    assert_eq!(changes_before, 9);
    let status = start_scan(&client, &app, false).await;
    assert_eq!(status.files_seen, 6);
    assert_eq!(status.files_changed, 0);
    let status = start_scan(&client, &app, true).await;
    assert_eq!(status.files_changed, 0);
    assert_eq!(
        count(&app, "SELECT COUNT(*) FROM changes").await,
        changes_before
    );
    let max_after: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(seq), 0) FROM changes")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("max seq after");
    assert_eq!(max_after, max_before);
}

#[tokio::test]
async fn move_keeps_track_id_and_delete_records_tombstone() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    wait_scan(&client, &app).await;
    copy_tree(&fixture(""), &app.state.config.music_dir);
    let status = start_scan(&client, &app, true).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    let (id, path): (Id, String) =
        sqlx::query_as("SELECT id, path FROM tracks WHERE title = 'Morning'")
            .fetch_one(&app.state.db.reader)
            .await
            .expect("morning");
    let music_dir = &app.state.config.music_dir;
    let old_path = music_dir.join(&path);
    let new_rel = "The Testers/First Light (2024)/01 - Morning Moved.mp3";
    std::fs::rename(&old_path, music_dir.join(new_rel)).expect("rename");
    let status = start_scan(&client, &app, false).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    assert_eq!(status.files_changed, 1);
    let moved: (Id, String) = sqlx::query_as("SELECT id, path FROM tracks WHERE title = 'Morning'")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("moved");
    assert_eq!(moved.0, id);
    assert_eq!(moved.1, new_rel);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM tracks").await, 6);
    std::fs::remove_file(music_dir.join(new_rel)).expect("remove");
    let status = start_scan(&client, &app, false).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    assert_eq!(status.files_changed, 1);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM tracks").await, 5);
    let row: (String, String, String) = sqlx::query_as(
        "SELECT entity, entity_id, op FROM changes WHERE entity = 'track' AND op = 'delete'",
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("tombstone");
    assert_eq!(
        row,
        ("track".to_owned(), id.to_string(), "delete".to_owned())
    );
}

#[tokio::test]
async fn budget_rescan_two_thousand_unchanged_files() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    wait_scan(&client, &app).await;
    let source = fixture("The Testers/First Light (2024)/03 - Evening.opus");
    let music_dir = app.state.config.music_dir.clone();
    std::thread::spawn(move || {
        for index in 0..2000 {
            let folder = music_dir.join(format!("gen-{:02}", index / 50));
            std::fs::create_dir_all(&folder).expect("folder");
            std::fs::copy(&source, folder.join(format!("track-{index:04}.opus"))).expect("copy");
        }
    })
    .join()
    .expect("copy thread");
    let status = start_scan(&client, &app, false).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM tracks").await, 2000);
    let started = Instant::now();
    let response = client
        .post(app.url("/api/v1/admin/scan"))
        .json(&serde_json::json!({ "full": false }))
        .send()
        .await
        .expect("start rescan");
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let status = wait_scan(&client, &app).await;
    let elapsed = started.elapsed();
    assert_eq!(status.files_changed, 0);
    assert_eq!(status.files_seen, 2000);
    assert!(elapsed < Duration::from_secs(2), "rescan took {elapsed:?}");
}

#[tokio::test]
async fn corrupt_files_are_reported_and_do_not_stop_scan() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    wait_scan(&client, &app).await;
    copy_tree(&fixture(""), &app.state.config.music_dir);
    std::fs::write(
        app.state.config.music_dir.join("broken.mp3"),
        b"this is not an audio file",
    )
    .expect("write corrupt");
    let locked = app.state.config.music_dir.join("locked.mp3");
    std::fs::copy(
        fixture("The Testers/First Light (2024)/01 - Morning.mp3"),
        &locked,
    )
    .expect("copy locked");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mut permissions = std::fs::metadata(&locked)
            .expect("locked metadata")
            .permissions();
        permissions.set_mode(0o0);
        std::fs::set_permissions(&locked, permissions).expect("lock permissions");
    }
    let expect_locked_error = std::fs::File::open(&locked).is_err();
    if !expect_locked_error {
        std::fs::remove_file(&locked).expect("remove readable locked file");
    }
    let expected_seen = if expect_locked_error { 8 } else { 7 };
    let status = start_scan(&client, &app, true).await;
    assert_eq!(status.files_seen, expected_seen);
    assert_eq!(status.files_changed, 6);
    assert!(
        status
            .errors
            .iter()
            .any(|error| error.path == "broken.mp3" && !error.message.is_empty()),
        "{:?}",
        status.errors
    );
    if expect_locked_error {
        assert!(
            status
                .errors
                .iter()
                .any(|error| error.path == "locked.mp3" && !error.message.is_empty()),
            "{:?}",
            status.errors
        );
    }
    assert_eq!(count(&app, "SELECT COUNT(*) FROM tracks").await, 6);
}

#[tokio::test]
async fn import_file_returns_track_id_and_records_change() {
    let app = TestApp::spawn().await;
    let music_dir = &app.state.config.music_dir;
    let dest: PathBuf = music_dir.join("Single Artist/Single Title (2020)/01 - Single Title.mp3");
    std::fs::create_dir_all(dest.parent().unwrap()).expect("single dir");
    std::fs::copy(
        fixture("The Testers/First Light (2024)/01 - Morning.mp3"),
        &dest,
    )
    .expect("copy single");
    let (user, _) = app.create_user(UserRole::User).await;
    let id = mukke_server::library::import_file(&app.state, &dest, user.id)
        .await
        .expect("import");
    let stored: Id = sqlx::query_scalar("SELECT id FROM tracks WHERE path = ?")
        .bind("Single Artist/Single Title (2020)/01 - Single Title.mp3")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("imported");
    assert_eq!(stored, id);
    let change: (String, String) =
        sqlx::query_as("SELECT entity, op FROM changes WHERE entity = 'track' AND entity_id = ?")
            .bind(id.to_string())
            .fetch_one(&app.state.db.reader)
            .await
            .expect("change");
    assert_eq!(change, ("track".to_owned(), "upsert".to_owned()));
}

#[tokio::test]
async fn deleting_every_track_prunes_album_and_artist() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    wait_scan(&client, &app).await;
    copy_tree(&fixture(""), &app.state.config.music_dir);
    let status = start_scan(&client, &app, true).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    let second = app
        .state
        .config
        .music_dir
        .join("The Testers/Second Wind (2025)");
    std::fs::remove_dir_all(second).expect("remove second wind");
    let status = start_scan(&client, &app, false).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    assert_eq!(status.files_changed, 3);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM tracks").await, 3);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM albums").await, 1);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM artists").await, 1);
    let first = app
        .state
        .config
        .music_dir
        .join("The Testers/First Light (2024)");
    std::fs::remove_dir_all(first).expect("remove first light");
    let status = start_scan(&client, &app, false).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    assert_eq!(status.files_changed, 3);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM tracks").await, 0);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM albums").await, 0);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM artists").await, 0);
    let deletes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM changes WHERE op = 'delete' AND entity IN ('artist', 'album')",
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("pruned changes");
    assert_eq!(deletes, 3);
}

#[tokio::test]
async fn reading_music_does_not_start_a_scan() {
    let song = "The Testers/First Light (2024)/01 - Morning.mp3";
    let app = TestApp::spawn_with(false, |config| {
        copy_fixture(song, &config.music_dir.join(song));
        config
    })
    .await;
    let scanned = scan::status(&app.state).await.finished_at;
    std::fs::read(app.state.paths.music.join(song)).expect("read song");
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(scan::status(&app.state).await.finished_at, scanned);
}

#[tokio::test]
async fn watcher_scans_new_files_after_debounce() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    wait_scan(&client, &app).await;
    let folder = app.state.config.music_dir.join("watched");
    std::fs::create_dir_all(&folder).expect("watch folder");
    std::fs::copy(
        fixture("The Testers/First Light (2024)/01 - Morning.mp3"),
        folder.join("01 - Morning.mp3"),
    )
    .expect("watch copy");
    let started = Instant::now();
    loop {
        let tracks = count(&app, "SELECT COUNT(*) FROM tracks").await;
        if tracks == 1 {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "watcher did not import file"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let status = wait_scan(&client, &app).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
}

#[tokio::test]
async fn artists_and_albums_split_by_musicbrainz_ids_are_merged() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    wait_scan(&client, &app).await;
    copy_tree(&fixture(""), &app.state.config.music_dir);
    start_scan(&client, &app, true).await;
    let artists = count(&app, "SELECT COUNT(*) FROM artists").await;
    let albums = count(&app, "SELECT COUNT(*) FROM albums").await;
    {
        let mut writer = app.state.db.writer.lock().await;
        for statement in [
            "UPDATE albums SET match_key = 'release-1', mbid = 'release-1'
             WHERE id = (SELECT id FROM albums ORDER BY title LIMIT 1)",
            "INSERT INTO artists (id, name, sort_name, match_key, mbid, created_at, updated_at)
             SELECT randomblob(16), name, name, 'artist-1', 'artist-1', 0, 0 FROM artists LIMIT 1",
            "UPDATE albums SET artist_id = (SELECT id FROM artists WHERE match_key = 'artist-1')
             WHERE id = (SELECT id FROM albums ORDER BY title DESC LIMIT 1)",
        ] {
            sqlx::query(statement)
                .execute(&mut *writer)
                .await
                .expect("split");
        }
    }
    assert_eq!(
        count(&app, "SELECT COUNT(*) FROM artists").await,
        artists + 1
    );
    let status = start_scan(&client, &app, true).await;
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM artists").await, artists);
    assert_eq!(count(&app, "SELECT COUNT(*) FROM albums").await, albums);
}

#[tokio::test]
async fn admins_can_delete_a_track_with_its_file() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    wait_scan(&client, &app).await;
    copy_tree(&fixture(""), &app.state.config.music_dir);
    start_scan(&client, &app, true).await;
    let (id, path): (Id, String) =
        sqlx::query_as("SELECT id, path FROM tracks WHERE title = 'Morning'")
            .fetch_one(&app.state.db.reader)
            .await
            .expect("morning");
    let url = app.url(&format!("/api/v1/tracks/{id}"));
    let (_, token) = app.create_user(UserRole::User).await;
    let denied = app.client(&token).delete(&url).send().await.expect("user");
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    let deleted = client.delete(&url).send().await.expect("admin");
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert!(!app.state.config.music_dir.join(path).exists());
    assert_eq!(count(&app, "SELECT COUNT(*) FROM tracks").await, 5);
    let again = client.delete(&url).send().await.expect("again");
    assert_eq!(again.status(), StatusCode::NOT_FOUND);
}

async fn storage_usage(client: &reqwest::Client, app: &TestApp) -> StorageUsage {
    client
        .get(app.url("/api/v1/admin/storage"))
        .send()
        .await
        .expect("storage")
        .json()
        .await
        .expect("storage json")
}

fn used(usage: &StorageUsage, user: Id) -> Option<i64> {
    let mut users = usage.users.iter();
    users
        .find(|entry| entry.user_id == user)
        .map(|entry| entry.bytes)
}

#[tokio::test]
async fn storage_counts_every_liked_song_once_per_user() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    copy_tree(&fixture("The Testers"), &app.state.paths.music);
    start_scan(&client, &app, true).await;
    let (alice, alice_token) = app.create_user(UserRole::User).await;
    let (bob, bob_token) = app.create_user(UserRole::User).await;
    let (idle, _) = app.create_user(UserRole::User).await;
    let tracks: Vec<(Id, Id, i64)> =
        sqlx::query_as("SELECT id, album_id, size FROM tracks ORDER BY album_id")
            .fetch_all(&app.state.db.reader)
            .await
            .expect("tracks");
    let (track, album, _) = tracks[0];
    let (other_track, other_album, other_size) = tracks[tracks.len() - 1];
    assert_ne!(album, other_album);
    for (token, liked) in [
        (&alice_token, format!("album/{album}")),
        (&alice_token, format!("track/{track}")),
        (&bob_token, format!("album/{album}")),
        (&bob_token, format!("track/{other_track}")),
    ] {
        let response = app
            .client(token)
            .put(app.url(&format!("/api/v1/likes/{liked}")))
            .send()
            .await
            .expect("like");
        assert!(response.status().is_success());
    }

    let usage = storage_usage(&client, &app).await;
    let album_size: i64 = tracks
        .iter()
        .filter(|(_, in_album, _)| *in_album == album)
        .map(|(.., size)| size)
        .sum();
    assert_eq!(
        usage.bytes,
        tracks.iter().map(|(.., size)| size).sum::<i64>()
    );
    assert_eq!(used(&usage, alice.id), Some(album_size));
    assert_eq!(used(&usage, bob.id), Some(album_size + other_size));
    assert_eq!(used(&usage, idle.id), Some(0));

    let refused = app
        .client(&alice_token)
        .get(app.url("/api/v1/admin/storage"))
        .send()
        .await
        .expect("refused");
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn storage_counts_own_playlists_and_recent_plays() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    copy_tree(&fixture("The Testers"), &app.state.paths.music);
    start_scan(&client, &app, true).await;
    let (alice, _) = app.create_user(UserRole::User).await;
    let (bob, _) = app.create_user(UserRole::User).await;
    let tracks: Vec<(Id, i64)> = sqlx::query_as("SELECT id, size FROM tracks ORDER BY id LIMIT 2")
        .fetch_all(&app.state.db.reader)
        .await
        .expect("tracks");
    let [(listed, listed_size), (played, played_size)] = tracks[..] else {
        panic!("two tracks expected");
    };
    let playlist = Id::new();
    let now = now_ms();
    let mut writer = app.state.db.writer.lock().await;
    sqlx::query(
        "INSERT INTO playlists (id, owner_id, name, created_at, updated_at) VALUES (?, ?, 'Mix', 0, 0)",
    )
    .bind(playlist)
    .bind(alice.id)
    .execute(&mut *writer)
    .await
    .expect("playlist");
    sqlx::query(
        "INSERT INTO playlist_items (id, playlist_id, track_id, position, added_at) VALUES (?, ?, ?, 'a', 0)",
    )
    .bind(Id::new())
    .bind(playlist)
    .bind(listed)
    .execute(&mut *writer)
    .await
    .expect("playlist item");
    for (user, track, days_ago) in [
        (alice.id, listed, 1),
        (alice.id, played, 29),
        (bob.id, listed, 31),
        (bob.id, played, 1),
        (bob.id, played, 2),
    ] {
        sqlx::query(
            "INSERT INTO plays (id, user_id, track_id, started_at, played_ms, completed) VALUES (?, ?, ?, ?, 1000, 1)",
        )
        .bind(Id::new())
        .bind(user)
        .bind(track)
        .bind(now - days_ago * DAY_MS)
        .execute(&mut *writer)
        .await
        .expect("play");
    }
    drop(writer);

    let usage = storage_usage(&client, &app).await;
    assert_eq!(used(&usage, alice.id), Some(listed_size + played_size));
    assert_eq!(used(&usage, bob.id), Some(played_size));
}

#[tokio::test]
async fn activity_counts_each_song_once_in_every_period_it_falls_into() {
    let app = TestApp::spawn().await;
    let (client, _) = admin(&app).await;
    copy_tree(&fixture("The Testers"), &app.state.paths.music);
    start_scan(&client, &app, true).await;
    let (alice, alice_token) = app.create_user(UserRole::User).await;
    let (bob, bob_token) = app.create_user(UserRole::User).await;
    let tracks: Vec<(Id, i64)> = sqlx::query_as("SELECT id, size FROM tracks ORDER BY id LIMIT 3")
        .fetch_all(&app.state.db.reader)
        .await
        .expect("tracks");
    let [
        (first, first_size),
        (second, second_size),
        (third, third_size),
    ] = tracks[..]
    else {
        panic!("three tracks expected");
    };
    let days_ago = |days: i64| now_ms() - days * DAY_MS;
    let mut writer = app.state.db.writer.lock().await;
    for (track, at) in [
        (first, days_ago(0)),
        (second, days_ago(60)),
        (third, days_ago(400)),
    ] {
        sqlx::query("INSERT INTO likes VALUES (?, 'track', ?, ?)")
            .bind(alice.id)
            .bind(track)
            .bind(at)
            .execute(&mut *writer)
            .await
            .expect("like");
    }
    for at in [days_ago(2), days_ago(3), days_ago(100)] {
        sqlx::query("INSERT INTO plays VALUES (?, ?, ?, NULL, ?, 1000, 1)")
            .bind(Id::new())
            .bind(alice.id)
            .bind(first)
            .bind(at)
            .execute(&mut *writer)
            .await
            .expect("play");
    }
    sqlx::query("UPDATE tracks SET added_by = ?, added_at = ? WHERE id = ?")
        .bind(alice.id)
        .bind(days_ago(20))
        .bind(third)
        .execute(&mut *writer)
        .await
        .expect("added");
    drop(writer);

    let total = |songs, bytes| SongTotal { songs, bytes };
    let none = total(0, 0);
    let both = total(2, first_size + second_size);
    let (one, played, added) = (
        total(1, first_size),
        total(1, first_size),
        total(1, third_size),
    );
    let expected: Vec<ActivityPeriod> = [
        (1, one, none, none),
        (7, one, played, none),
        (30, one, played, added),
        (90, both, played, added),
        (365, both, played, added),
    ]
    .into_iter()
    .map(|(days, liked, listened, added)| ActivityPeriod {
        days,
        liked,
        listened,
        added,
    })
    .collect();
    let own = async |token: &str| -> Vec<ActivityPeriod> {
        let url = app.url("/api/v1/stats/activity");
        let response = app.client(token).get(url).send().await.expect("activity");
        response.json().await.expect("activity json")
    };
    assert_eq!(own(&alice_token).await, expected);
    let idle = own(&bob_token).await;
    assert_eq!(idle.len(), expected.len());
    assert!(
        idle.iter()
            .all(|period| [period.liked, period.listened, period.added] == [none; 3])
    );

    let usage = storage_usage(&client, &app).await;
    for (user, activity) in [(alice.id, expected), (bob.id, idle)] {
        let shown = usage.users.iter().find(|entry| entry.user_id == user);
        assert_eq!(shown.expect("user").activity, activity);
    }

    let guest = app.client(&app.create_guest().await);
    let refused = guest.get(app.url("/api/v1/stats/activity")).send().await;
    assert_eq!(refused.expect("guest").status(), StatusCode::FORBIDDEN);
}
