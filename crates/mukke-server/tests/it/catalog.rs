use crate::common;

use std::collections::HashSet;
use std::time::Instant;

use common::TestApp;
use mukke_api::Id;
use mukke_api::catalog::{AlbumDetail, ArtistDetail, Lyrics, SearchResult};
use mukke_api::entities::{Track, UserRole};
use mukke_server::catalog::search;
use mukke_server::time::now_ms;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT_ENCODING, AUTHORIZATION, CONTENT_ENCODING};
use sqlx::{Connection, SqliteConnection};

struct Seeded {
    arzte: Id,
    hosen: Id,
    album_a1: Id,
    album_a2: Id,
    album_hosen: Id,
    track_a1: Id,
    track_a2: Id,
    track_a3: Id,
    track_exact: Id,
    track_hosen: Id,
    hash_a1: String,
    hash_a2: String,
    hash_a3: String,
}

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

#[allow(clippy::too_many_arguments)]
async fn insert_track(
    tx: &mut SqliteConnection,
    id: Id,
    album: Id,
    title: &str,
    disc_no: i64,
    track_no: i64,
    content_hash: &[u8],
    has_lyrics: i64,
    artists: &[Id],
) {
    let now = now_ms();
    let path = format!("{id}.mp3");
    let hash = content_hash.to_vec();
    sqlx::query!(
        "INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no, duration_ms,
                             path, size, mtime, content_hash, format, sample_rate, channels,
                             has_lyrics, added_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, 1000, ?, 1, 1, ?, 'mp3', 44100, 2, ?, ?, ?)",
        id,
        album,
        title,
        title,
        disc_no,
        track_no,
        path,
        hash,
        has_lyrics,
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

async fn seed(app: &TestApp) -> Seeded {
    let arzte = Id::new();
    let hosen = Id::new();
    let album_a1 = Id::new();
    let album_a2 = Id::new();
    let album_hosen = Id::new();
    let track_a1 = Id::new();
    let track_a2 = Id::new();
    let track_a3 = Id::new();
    let track_exact = Id::new();
    let track_hosen = Id::new();
    let hash_a1 = "11".repeat(32);
    let hash_a2 = "22".repeat(32);
    let hash_a3 = "33".repeat(32);
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    insert_artist(&mut tx, arzte, "Die Ärzte", "arzte").await;
    insert_artist(&mut tx, hosen, "Die Toten Hosen", "hosen").await;
    insert_album(&mut tx, album_a1, "Nach uns die Sintflut", arzte, "a1").await;
    insert_album(&mut tx, album_a2, "Die Bestie", arzte, "a2").await;
    insert_album(&mut tx, album_hosen, "Ballast der Republik", hosen, "h1").await;
    insert_track(
        &mut tx,
        track_a2,
        album_a1,
        "Second",
        1,
        2,
        &[0x22; 32],
        0,
        &[arzte, hosen],
    )
    .await;
    insert_track(
        &mut tx,
        track_a1,
        album_a1,
        "First",
        1,
        1,
        &[0x11; 32],
        1,
        &[arzte],
    )
    .await;
    insert_track(
        &mut tx,
        track_a3,
        album_a1,
        "Disc Two",
        2,
        1,
        &[0x33; 32],
        1,
        &[arzte],
    )
    .await;
    insert_track(
        &mut tx,
        track_exact,
        album_a2,
        "Arzte",
        1,
        1,
        &[0x44; 32],
        0,
        &[arzte],
    )
    .await;
    insert_track(
        &mut tx,
        track_hosen,
        album_hosen,
        "Tage wie diese",
        1,
        1,
        &[0x55; 32],
        0,
        &[hosen],
    )
    .await;
    let now = now_ms();
    sqlx::query!(
        "INSERT INTO lyrics (track_id, synced, body, source, updated_at)
         VALUES (?, 1, ?, 'sidecar', ?)",
        track_a1,
        "[offset:500]\n[00:01.00]Hallo\n[00:02.00][00:03.00]Chorus",
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert synced lyrics");
    sqlx::query!(
        "INSERT INTO lyrics (track_id, synced, body, source, updated_at)
         VALUES (?, 0, ?, 'embedded', ?)",
        track_a3,
        "Line one\nLine two",
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert plain lyrics");
    for (kind, id, text) in [
        ("artist", arzte, "Die Ärzte"),
        ("artist", hosen, "Die Toten Hosen"),
        ("album", album_a1, "Nach uns die Sintflut Die Ärzte"),
        ("album", album_a2, "Die Bestie Die Ärzte"),
        ("album", album_hosen, "Ballast der Republik Die Toten Hosen"),
        ("track", track_a1, "First Die Ärzte Nach uns die Sintflut"),
        (
            "track",
            track_a2,
            "Second Die Ärzte Die Toten Hosen Nach uns die Sintflut",
        ),
        (
            "track",
            track_a3,
            "Disc Two Die Ärzte Nach uns die Sintflut",
        ),
        ("track", track_exact, "Arzte Die Ärzte Die Bestie"),
        (
            "track",
            track_hosen,
            "Tage wie diese Die Toten Hosen Ballast der Republik",
        ),
    ] {
        search::index_entity(&mut tx, kind, id, text)
            .await
            .expect("index entity");
    }
    tx.commit().await.expect("commit");
    Seeded {
        arzte,
        hosen,
        album_a1,
        album_a2,
        album_hosen,
        track_a1,
        track_a2,
        track_a3,
        track_exact,
        track_hosen,
        hash_a1,
        hash_a2,
        hash_a3,
    }
}

#[tokio::test]
async fn detail_endpoints() {
    let app = TestApp::spawn().await;
    let seeded = seed(&app).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);

    let track: Track = client
        .get(app.url(&format!("/api/v1/tracks/{}", seeded.track_a2)))
        .send()
        .await
        .expect("track request")
        .json()
        .await
        .expect("track json");
    assert_eq!(track.title, "Second");
    assert_eq!(track.content_hash, seeded.hash_a2);
    assert_eq!(track.artist_ids, vec![seeded.arzte, seeded.hosen]);
    assert!(!track.has_lyrics);
    assert_eq!(track.disc_no, 1);
    assert_eq!(track.track_no, Some(2));

    let album: AlbumDetail = client
        .get(app.url(&format!("/api/v1/albums/{}", seeded.album_a1)))
        .send()
        .await
        .expect("album request")
        .json()
        .await
        .expect("album json");
    assert_eq!(album.album.title, "Nach uns die Sintflut");
    assert_eq!(album.artist.id, seeded.arzte);
    let ids: Vec<Id> = album.tracks.iter().map(|track| track.id).collect();
    assert_eq!(ids, vec![seeded.track_a1, seeded.track_a2, seeded.track_a3]);

    let hosen: ArtistDetail = client
        .get(app.url(&format!("/api/v1/artists/{}", seeded.hosen)))
        .send()
        .await
        .expect("artist request")
        .json()
        .await
        .expect("artist json");
    assert_eq!(hosen.artist.name, "Die Toten Hosen");
    assert_eq!(hosen.albums.len(), 1);
    assert_eq!(hosen.albums[0].id, seeded.album_hosen);
    assert_eq!(hosen.appears_on.len(), 1);
    assert_eq!(hosen.appears_on[0].id, seeded.album_a1);

    let arzte: ArtistDetail = client
        .get(app.url(&format!("/api/v1/artists/{}", seeded.arzte)))
        .send()
        .await
        .expect("artist request")
        .json()
        .await
        .expect("artist json");
    let album_ids: HashSet<Id> = arzte.albums.iter().map(|album| album.id).collect();
    assert_eq!(album_ids, HashSet::from([seeded.album_a1, seeded.album_a2]));
    assert!(arzte.appears_on.is_empty());

    let missing = client
        .get(app.url(&format!("/api/v1/tracks/{}", Id::new())))
        .send()
        .await
        .expect("missing track");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    let missing = client
        .get(app.url(&format!("/api/v1/albums/{}", Id::new())))
        .send()
        .await
        .expect("missing album");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    let missing = client
        .get(app.url(&format!("/api/v1/artists/{}", Id::new())))
        .send()
        .await
        .expect("missing artist");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn search_finds_folded_prefixes_and_boosts_titles() {
    let app = TestApp::spawn().await;
    let seeded = seed(&app).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);

    let result: SearchResult = client
        .get(app.url("/api/v1/search?q=arzte"))
        .send()
        .await
        .expect("search")
        .json()
        .await
        .expect("search json");
    assert_eq!(result.artists.len(), 1);
    assert_eq!(result.artists[0].name, "Die Ärzte");
    assert!(
        result
            .albums
            .iter()
            .any(|album| album.id == seeded.album_a1)
    );
    assert!(!result.tracks.is_empty());
    assert_eq!(result.tracks[0].id, seeded.track_exact);

    let result: SearchResult = client
        .get(app.url("/api/v1/search?q=toten%20ho"))
        .send()
        .await
        .expect("search")
        .json()
        .await
        .expect("search json");
    assert_eq!(result.artists.len(), 1);
    assert_eq!(result.artists[0].name, "Die Toten Hosen");
    assert!(
        result
            .albums
            .iter()
            .any(|album| album.id == seeded.album_hosen)
    );
    assert!(
        result
            .tracks
            .iter()
            .any(|track| track.id == seeded.track_hosen)
    );

    let limited: SearchResult = client
        .get(app.url("/api/v1/search?q=arzte&limit=1"))
        .send()
        .await
        .expect("limited search")
        .json()
        .await
        .expect("limited json");
    assert_eq!(limited.artists.len(), 1);
    assert_eq!(limited.albums.len(), 1);
    assert_eq!(limited.tracks.len(), 1);

    let empty: SearchResult = client
        .get(app.url("/api/v1/search?q=%20%20"))
        .send()
        .await
        .expect("empty search")
        .json()
        .await
        .expect("empty json");
    assert!(empty.artists.is_empty() && empty.albums.is_empty() && empty.tracks.is_empty());
}

#[tokio::test]
async fn search_remove_entity() {
    let app = TestApp::spawn().await;
    let seeded = seed(&app).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let mut writer = app.state.db.writer.lock().await;
    search::remove_entity(&mut writer, "artist", seeded.arzte)
        .await
        .expect("remove");
    drop(writer);
    let result: SearchResult = client
        .get(app.url("/api/v1/search?q=arzte"))
        .send()
        .await
        .expect("search")
        .json()
        .await
        .expect("search json");
    assert!(result.artists.is_empty());
}

#[tokio::test]
async fn lyrics_endpoint() {
    let app = TestApp::spawn().await;
    let seeded = seed(&app).await;
    let guest = app.create_guest().await;
    let client = app.client(&guest);

    let synced: Lyrics = client
        .get(app.url(&format!("/api/v1/tracks/{}/lyrics", seeded.track_a1)))
        .send()
        .await
        .expect("lyrics request")
        .json()
        .await
        .expect("lyrics json");
    assert!(synced.synced);
    assert_eq!(
        synced
            .lines
            .iter()
            .map(|line| line.time_ms)
            .collect::<Vec<_>>(),
        vec![Some(500), Some(1500), Some(2500)]
    );
    assert_eq!(synced.lines[2].text, "Chorus");

    let plain: Lyrics = client
        .get(app.url(&format!("/api/v1/tracks/{}/lyrics", seeded.track_a3)))
        .send()
        .await
        .expect("lyrics request")
        .json()
        .await
        .expect("lyrics json");
    assert!(!plain.synced);
    assert_eq!(plain.lines.len(), 2);
    assert!(plain.lines.iter().all(|line| line.time_ms.is_none()));

    let missing = client
        .get(app.url(&format!("/api/v1/tracks/{}/lyrics", seeded.track_a2)))
        .send()
        .await
        .expect("missing lyrics");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn eternal_store() {
    let app = TestApp::spawn().await;
    let seeded = seed(&app).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let guest = app.create_guest().await;
    let client = app.client(&token);
    let guest_client = app.client(&guest);
    let key = "eternal-core@1.2.3;t=0.5;i=4";
    let url = app.url(&format!("/api/v1/eternal/{}?key={}", seeded.hash_a1, key));
    let first_body = br#"{"beats":[1,2,3],"name":"first"}"#;
    let second_body = br#"{"beats":[9],"name":"second"}"#;

    let forbidden = guest_client
        .put(&url)
        .body(first_body.to_vec())
        .send()
        .await
        .expect("guest put");
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    let created = client
        .put(&url)
        .body(first_body.to_vec())
        .send()
        .await
        .expect("put");
    assert_eq!(created.status(), StatusCode::NO_CONTENT);

    let hash_one = vec![0x11u8; 32];
    let stored = sqlx::query!(
        r#"SELECT data AS "data!: Vec<u8>", size AS "size!: i64",
                  uploaded_by AS "uploaded_by: Id"
           FROM eternal_analyses
           WHERE content_hash = ? AND analysis_key = ?"#,
        hash_one,
        key
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("stored row");
    assert_eq!(stored.size, i64::try_from(first_body.len()).unwrap());
    assert!(stored.data.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]));
    assert!(stored.uploaded_by.is_some());
    let decoded = zstd::stream::decode_all(&stored.data[..]).expect("decode");
    assert_eq!(decoded, first_body);

    let duplicate = client
        .put(&url)
        .body(second_body.to_vec())
        .send()
        .await
        .expect("duplicate put");
    assert_eq!(duplicate.status(), StatusCode::NO_CONTENT);
    let hash_two = vec![0x11u8; 32];
    let stored = sqlx::query!(
        r#"SELECT data AS "data!: Vec<u8>" FROM eternal_analyses
                               WHERE content_hash = ? AND analysis_key = ?"#,
        hash_two,
        key
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("stored row");
    let decoded = zstd::stream::decode_all(&stored.data[..]).expect("decode");
    assert_eq!(decoded, first_body);

    let plain = client
        .get(&url)
        .header(ACCEPT_ENCODING, "identity")
        .send()
        .await
        .expect("get plain");
    assert_eq!(plain.status(), StatusCode::OK);
    assert!(plain.headers().get(CONTENT_ENCODING).is_none());
    let value: serde_json::Value = plain.json().await.expect("plain json");
    assert_eq!(
        value,
        serde_json::from_slice::<serde_json::Value>(first_body).unwrap()
    );

    let raw_client = reqwest::Client::builder()
        .no_zstd()
        .build()
        .expect("client");
    let compressed = raw_client
        .get(&url)
        .header(AUTHORIZATION, common::bearer(&token))
        .header("x-mukke", "1")
        .header(ACCEPT_ENCODING, "zstd")
        .send()
        .await
        .expect("get compressed");
    assert_eq!(compressed.status(), StatusCode::OK);
    assert_eq!(
        compressed
            .headers()
            .get(CONTENT_ENCODING)
            .and_then(|value| value.to_str().ok()),
        Some("zstd")
    );
    let bytes = compressed.bytes().await.expect("compressed body");
    assert!(bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]));
    let decoded = zstd::stream::decode_all(&bytes[..]).expect("decode");
    assert_eq!(decoded, first_body);

    let bad_hash = client
        .get(app.url(&format!("/api/v1/eternal/abc?key={key}")))
        .send()
        .await
        .expect("bad hash");
    assert_eq!(bad_hash.status(), StatusCode::BAD_REQUEST);
    let unknown_hash = client
        .get(app.url(&format!("/api/v1/eternal/{}?key={key}", "00".repeat(32))))
        .send()
        .await
        .expect("unknown hash");
    assert_eq!(unknown_hash.status(), StatusCode::NOT_FOUND);
    let bad_key = client
        .put(app.url(&format!("/api/v1/eternal/{}?key=bad-key", seeded.hash_a1)))
        .body(first_body.to_vec())
        .send()
        .await
        .expect("bad key");
    assert_eq!(bad_key.status(), StatusCode::BAD_REQUEST);
    let long_key = format!("eternal-core@1.2.3;{}", "x".repeat(200));
    let long_key = client
        .put(app.url(&format!(
            "/api/v1/eternal/{}?key={long_key}",
            seeded.hash_a1
        )))
        .body(first_body.to_vec())
        .send()
        .await
        .expect("long key");
    assert_eq!(long_key.status(), StatusCode::BAD_REQUEST);
    let unknown_key = client
        .get(app.url(&format!(
            "/api/v1/eternal/{}?key=eternal-core@1.2.3;other",
            seeded.hash_a1
        )))
        .send()
        .await
        .expect("unknown key");
    assert_eq!(unknown_key.status(), StatusCode::NOT_FOUND);
    let invalid_json = client
        .put(&url)
        .body(b"not json".to_vec())
        .send()
        .await
        .expect("invalid json");
    assert_eq!(invalid_json.status(), StatusCode::BAD_REQUEST);
    let too_large = client
        .put(&url)
        .body(vec![b' '; 8 * 1024 * 1024 + 1])
        .send()
        .await
        .expect("too large");
    assert_eq!(too_large.status(), StatusCode::PAYLOAD_TOO_LARGE);

    let _ = (seeded.hash_a2, seeded.hash_a3, seeded.track_hosen);
}

fn percentile(samples: &mut [u128], percent: usize) -> u128 {
    samples.sort_unstable();
    let index = (samples.len() * percent).div_ceil(100).saturating_sub(1);
    samples.get(index).copied().unwrap_or(0)
}

#[tokio::test]
async fn search_and_detail_budgets() {
    let app = TestApp::spawn().await;
    let artist = Id::new();
    let album = Id::new();
    let mut ids = Vec::with_capacity(20_000);
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    insert_artist(&mut tx, artist, "Budget Artist", "budget-artist").await;
    insert_album(&mut tx, album, "Budget Album", artist, "budget-album").await;
    let now = now_ms();
    for index in 0..20_000usize {
        let id = Id::new();
        ids.push(id);
        let title = format!("Track {index}");
        let path = format!("budget-{index}.mp3");
        let hash = format!("{index:064x}");
        let hash_bytes = hex_bytes(&hash);
        let track_no = i64::try_from(index).unwrap_or(0);
        sqlx::query!(
            "INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no, duration_ms,
                                 path, size, mtime, content_hash, format, sample_rate, channels,
                                 has_lyrics, added_at, updated_at)
             VALUES (?, ?, ?, ?, 1, ?, 1000, ?, 1, 1, ?, 'mp3', 44100, 2, 0, ?, ?)",
            id,
            album,
            title,
            title,
            track_no,
            path,
            hash_bytes,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("track");
        sqlx::query!(
            "INSERT INTO track_artists (track_id, artist_id, position) VALUES (?, ?, 0)",
            id,
            artist
        )
        .execute(&mut *tx)
        .await
        .expect("track artist");
        let text = format!("{title} Budget Artist Budget Album");
        sqlx::query!(
            "INSERT INTO search_fts (kind, entity_id, text) VALUES ('track', ?, ?)",
            id,
            text
        )
        .execute(&mut *tx)
        .await
        .expect("fts");
    }
    tx.commit().await.expect("commit");
    drop(writer);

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
        assert_eq!(response.status(), StatusCode::OK);
        detail.push(started.elapsed().as_micros());
    }
    let detail_p99 = percentile(&mut detail, 99);
    eprintln!("track detail p99: {detail_p99} us");
    assert!(detail_p99 < 10_000, "track detail p99 is {detail_p99} us");

    let mut search_times = Vec::new();
    for _ in 0..100 {
        let started = Instant::now();
        let response = client
            .get(app.url("/api/v1/search?q=199"))
            .send()
            .await
            .expect("search");
        assert_eq!(response.status(), StatusCode::OK);
        let result: SearchResult = response.json().await.expect("search json");
        assert_eq!(result.tracks.len(), 20);
        search_times.push(started.elapsed().as_micros());
    }
    let search_p99 = percentile(&mut search_times, 99);
    eprintln!("search p99: {search_p99} us");
    assert!(search_p99 < 20_000, "search p99 is {search_p99} us");
}

fn hex_bytes(value: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    for pair in value.as_bytes().chunks(2) {
        let text = std::str::from_utf8(pair).expect("hex");
        out.push(u8::from_str_radix(text, 16).expect("hex byte"));
    }
    out
}
