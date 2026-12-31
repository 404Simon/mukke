use std::collections::HashSet;
use std::io::Cursor;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use common::TestApp;
use mukke_api::Id;
use mukke_api::entities::UserRole;
use mukke_api::media::EternalTrack;
use mukke_server::time::now_ms;
use reqwest::StatusCode;
use reqwest::header::{
    CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG, IF_NONE_MATCH, RANGE,
};
use sqlx::Connection;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::common;

struct TrackFixture {
    id: Id,
    hash: String,
    bytes: Vec<u8>,
}

async fn insert_track(app: &TestApp, path: &str, format: &str) -> TrackFixture {
    let bytes = std::fs::read(common::fixture(path)).expect("read fixture");
    let name = path.rsplit('/').next().expect("file name");
    let relative = format!("tracks/{}-{name}", Id::new());
    let absolute = app.state.paths.music.join(&relative);
    if let Some(parent) = absolute.parent() {
        std::fs::create_dir_all(parent).expect("music parent");
    }
    std::fs::write(&absolute, &bytes).expect("write fixture");
    insert_track_bytes(app, &relative, format, &bytes).await
}

async fn insert_track_bytes(
    app: &TestApp,
    relative: &str,
    format: &str,
    bytes: &[u8],
) -> TrackFixture {
    std::fs::create_dir_all(&app.state.paths.music).expect("music dir");
    let absolute = app.state.paths.music.join(relative);
    if let Some(parent) = absolute.parent() {
        std::fs::create_dir_all(parent).expect("music parent");
    }
    if !absolute.exists() {
        std::fs::write(&absolute, bytes).expect("write track");
    }
    let content_hash = blake3::hash(bytes).as_bytes().to_vec();
    let hash = blake3::hash(bytes).to_hex().to_string();
    let now = now_ms();
    let artist_id = Id::new();
    let album_id = Id::new();
    let track_id = Id::new();
    let artist_key = artist_id.to_string();
    let album_key = album_id.to_string();
    let size = i64::try_from(bytes.len()).expect("size");
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    sqlx::query!(
        "INSERT INTO artists (id, name, sort_name, match_key, created_at, updated_at)
         VALUES (?, 'Artist', 'Artist', ?, ?, ?)",
        artist_id,
        artist_key,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert artist");
    sqlx::query!(
        "INSERT INTO albums (id, title, sort_title, artist_id, match_key, created_at, updated_at)
         VALUES (?, 'Album', 'Album', ?, ?, ?, ?)",
        album_id,
        artist_id,
        album_key,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert album");
    sqlx::query!(
        "INSERT INTO tracks (id, album_id, title, sort_title, duration_ms, path, size, mtime,
                             content_hash, format, sample_rate, channels, added_at, updated_at)
         VALUES (?, ?, 'Title', 'Title', 1000, ?, ?, ?, ?, ?, 44100, 2, ?, ?)",
        track_id,
        album_id,
        relative,
        size,
        now,
        content_hash,
        format,
        now,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert track");
    tx.commit().await.expect("commit");
    TrackFixture {
        id: track_id,
        hash,
        bytes: bytes.to_vec(),
    }
}

async fn insert_artwork(app: &TestApp, width: u32, height: u32) -> (Id, String) {
    let image = image::RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([
            u8::try_from(x % 256).unwrap_or(0),
            u8::try_from(y % 256).unwrap_or(0),
            128,
            255,
        ])
    });
    let mut cursor = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .expect("encode png");
    let bytes = cursor.into_inner();
    let hash_bytes = blake3::hash(&bytes).as_bytes().to_vec();
    let hash = blake3::hash(&bytes).to_hex().to_string();
    std::fs::create_dir_all(app.state.paths.artwork()).expect("artwork dir");
    std::fs::write(
        app.state.paths.artwork().join(format!("{hash}.png")),
        &bytes,
    )
    .expect("write artwork");
    let id = Id::new();
    let now = now_ms();
    let width = i64::from(width);
    let height = i64::from(height);
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    sqlx::query!(
        "INSERT INTO artwork (id, hash, mime, width, height, created_at)
         VALUES (?, ?, 'image/png', ?, ?, ?)",
        id,
        hash_bytes,
        width,
        height,
        now
    )
    .execute(&mut *tx)
    .await
    .expect("insert artwork");
    tx.commit().await.expect("commit");
    (id, hash)
}

fn make_long_flac(path: &Path) {
    let status = Command::new("ffmpeg")
        .env_remove("LD_LIBRARY_PATH")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=20",
            "-ac",
            "2",
            "-c:a",
            "flac",
        ])
        .arg(path)
        .status()
        .expect("spawn ffmpeg");
    assert!(status.success(), "generate long fixture");
}

fn part_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "part")
        })
        .collect()
}

fn cache_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "opus")
        })
        .collect()
}

fn ffmpeg_pids(needle: &str) -> HashSet<u32> {
    let mut found = HashSet::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return found;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let cmdline = String::from_utf8_lossy(&cmdline);
        if cmdline.contains(needle) && cmdline.contains("ffmpeg") {
            found.insert(pid);
        }
    }
    found
}

async fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if condition() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn original_serves_ranges_etag_and_immutable_cache() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let track = insert_track(
        &app,
        "The Testers/First Light (2024)/01 - Morning.mp3",
        "mp3",
    )
    .await;
    let url = app.url(&format!("/api/v1/media/tracks/{}/original", track.id));

    let full = client.get(&url).send().await.expect("full request");
    assert_eq!(full.status(), StatusCode::OK);
    assert_eq!(full.headers()[CONTENT_TYPE], "audio/mpeg");
    assert_eq!(full.headers()["accept-ranges"], "bytes");
    assert_eq!(
        full.headers()[CONTENT_LENGTH],
        track.bytes.len().to_string().as_str()
    );
    let etag = format!("\"{}\"", track.hash);
    assert_eq!(full.headers()[ETAG], etag.as_str());
    assert!(!full.headers().contains_key(CACHE_CONTROL));
    assert_eq!(full.bytes().await.expect("full body").as_ref(), track.bytes);

    let middle = client
        .get(&url)
        .header(RANGE, "bytes=100-199")
        .send()
        .await
        .expect("middle range");
    assert_eq!(middle.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        middle.headers()[CONTENT_RANGE],
        format!("bytes 100-199/{}", track.bytes.len()).as_str()
    );
    assert_eq!(middle.headers()[CONTENT_LENGTH], "100");
    assert_eq!(
        middle.bytes().await.expect("middle body").as_ref(),
        &track.bytes[100..200]
    );

    let open = client
        .get(&url)
        .header(RANGE, "bytes=1000-")
        .send()
        .await
        .expect("open range");
    assert_eq!(open.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        open.headers()[CONTENT_RANGE],
        format!("bytes 1000-{}/{}", track.bytes.len() - 1, track.bytes.len()).as_str()
    );
    assert_eq!(
        open.bytes().await.expect("open body").as_ref(),
        &track.bytes[1000..]
    );

    let suffix = client
        .get(&url)
        .header(RANGE, "bytes=-64")
        .send()
        .await
        .expect("suffix range");
    assert_eq!(suffix.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        suffix.bytes().await.expect("suffix body").as_ref(),
        &track.bytes[track.bytes.len() - 64..]
    );

    let bad = client
        .get(&url)
        .header(RANGE, "bytes=999999-")
        .send()
        .await
        .expect("bad range");
    assert_eq!(bad.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(
        bad.headers()[CONTENT_RANGE],
        format!("bytes */{}", track.bytes.len()).as_str()
    );

    let cached = client
        .get(&url)
        .header(IF_NONE_MATCH, &etag)
        .send()
        .await
        .expect("conditional");
    assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);
    assert!(cached.bytes().await.expect("empty body").is_empty());

    let immutable = client
        .get(format!("{url}?h={}", track.hash))
        .send()
        .await
        .expect("immutable");
    assert_eq!(immutable.status(), StatusCode::OK);
    let cache_control = immutable.headers()[CACHE_CONTROL]
        .to_str()
        .expect("cache control")
        .to_owned();
    assert!(cache_control.contains("immutable"));
    assert!(cache_control.contains("private"));
    assert!(cache_control.contains("max-age=31536000"));
    let mismatch = client
        .get(format!("{url}?h={}", "0".repeat(64)))
        .send()
        .await
        .expect("mismatch");
    assert!(!mismatch.headers().contains_key(CACHE_CONTROL));

    let missing = client
        .get(app.url(&format!("/api/v1/media/tracks/{}/original", Id::new())))
        .send()
        .await
        .expect("missing track");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn transcodes_each_fixture_format_with_each_profile() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let fixtures = [
        (
            "The Testers/First Light (2024)/01 - Morning.mp3",
            "mp3",
            "opus-64",
        ),
        (
            "The Testers/First Light (2024)/02 - Noon.flac",
            "flac",
            "opus-128",
        ),
        (
            "The Testers/First Light (2024)/03 - Evening.opus",
            "opus",
            "opus-192",
        ),
        (
            "The Testers/Second Wind (2025)/1-01 - Dawn.m4a",
            "m4a",
            "opus-64",
        ),
    ];
    for (fixture, format, profile) in fixtures {
        let track = insert_track(&app, fixture, format).await;
        let url = app.url(&format!(
            "/api/v1/media/tracks/{}/transcode?profile={profile}",
            track.id
        ));
        let response = client.get(&url).send().await.expect("transcode");
        assert_eq!(response.status(), StatusCode::OK, "{format}");
        assert_eq!(response.headers()[CONTENT_TYPE], "audio/ogg");
        let body = response.bytes().await.expect("transcode body");
        assert!(body.starts_with(b"OggS"), "{format}");
        let cached = app
            .state
            .paths
            .transcode_cache()
            .join(format!("{}-{profile}.opus", track.hash));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::fs::read(&cached).ok().as_deref() != Some(body.as_ref()) {
            assert!(
                std::time::Instant::now() < deadline,
                "{format}: cache file never matched"
            );
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        let probe = Command::new("ffprobe")
            .env_remove("LD_LIBRARY_PATH")
            .args([
                "-v",
                "error",
                "-select_streams",
                "a:0",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "default=nw=1:nk=1",
            ])
            .arg(&cached)
            .output()
            .expect("ffprobe");
        assert!(probe.status.success());
        assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), "opus");

        let ranged = client
            .get(&url)
            .header(RANGE, "bytes=0-63")
            .send()
            .await
            .expect("cached range");
        assert_eq!(ranged.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(ranged.headers()[CONTENT_TYPE], "audio/ogg");
        assert_eq!(ranged.headers()[CONTENT_LENGTH], "64");
        assert_eq!(
            ranged.headers()[CONTENT_RANGE],
            format!("bytes 0-63/{}", body.len()).as_str()
        );
        assert_eq!(
            ranged.bytes().await.expect("cached range body").as_ref(),
            &body[..64]
        );
    }
    let invalid = client
        .get(app.url(&format!(
            "/api/v1/media/tracks/{}/transcode?profile=opus-256",
            Id::new()
        )))
        .send()
        .await
        .expect("invalid profile");
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn concurrent_transcodes_share_one_ffmpeg_process() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let long_path = app.directory().join("long.flac");
    make_long_flac(&long_path);
    let bytes = std::fs::read(&long_path).expect("read long");
    let relative = "long.flac";
    std::fs::copy(&long_path, app.state.paths.music.join(relative)).expect("copy long");
    let track = insert_track_bytes(&app, relative, "flac", &bytes).await;
    let input_path = app.state.paths.music.join(relative);
    let needle = input_path.to_string_lossy().into_owned();
    let seen = Arc::new(Mutex::new(HashSet::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let monitor = {
        let seen = Arc::clone(&seen);
        let stop = Arc::clone(&stop);
        let needle = needle.clone();
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                let pids = ffmpeg_pids(&needle);
                seen.lock().expect("seen lock").extend(pids);
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };
    let url = app.url(&format!(
        "/api/v1/media/tracks/{}/transcode?profile=opus-128",
        track.id
    ));
    let first_client = app.client(&token);
    let first_url = url.clone();
    let first = tokio::spawn(async move {
        first_client
            .get(&first_url)
            .send()
            .await
            .expect("first transcode")
            .bytes()
            .await
            .expect("first body")
    });
    let cache_dir = app.state.paths.transcode_cache().clone();
    assert!(
        wait_until(
            || !part_files(&cache_dir).is_empty(),
            Duration::from_secs(5)
        )
        .await,
        "transcode did not start"
    );
    let second_client = app.client(&token);
    let second = tokio::spawn(async move {
        second_client
            .get(&url)
            .send()
            .await
            .expect("second transcode")
            .bytes()
            .await
            .expect("second body")
    });
    let first_body = first.await.expect("join first");
    let second_body = second.await.expect("join second");
    stop.store(true, Ordering::SeqCst);
    monitor.join().expect("monitor join");
    assert_eq!(first_body, second_body);
    assert!(first_body.starts_with(b"OggS"));
    let pids = seen.lock().expect("seen lock").clone();
    assert!(pids.len() <= 1, "ffmpeg processes observed: {pids:?}");
    assert_eq!(cache_files(&cache_dir).len(), 1);
}

#[tokio::test]
async fn aborting_client_kills_transcode_and_leaves_no_cache_file() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let long_path = app.directory().join("cancel.flac");
    make_long_flac(&long_path);
    let bytes = std::fs::read(&long_path).expect("read long");
    let relative = "cancel.flac";
    std::fs::copy(&long_path, app.state.paths.music.join(relative)).expect("copy long");
    let track = insert_track_bytes(&app, relative, "flac", &bytes).await;
    let input_path = app.state.paths.music.join(relative);
    let needle = input_path.to_string_lossy().into_owned();
    let address = app
        .base_url
        .strip_prefix("http://")
        .expect("http base")
        .parse::<std::net::SocketAddr>()
        .expect("addr");
    let mut stream = tokio::net::TcpStream::connect(address)
        .await
        .expect("connect");
    let request = format!(
        "GET /api/v1/media/tracks/{}/transcode?profile=opus-128 HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n",
        track.id
    );
    stream
        .write_all(request.as_bytes())
        .await
        .expect("write request");
    let cache_dir = app.state.paths.transcode_cache().clone();
    assert!(
        wait_until(
            || !part_files(&cache_dir).is_empty(),
            Duration::from_secs(5)
        )
        .await,
        "transcode did not start"
    );
    let mut response_head = [0u8; 4096];
    let read = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut response_head))
        .await
        .expect("header timeout")
        .expect("read header");
    assert!(read > 0);
    assert!(String::from_utf8_lossy(&response_head[..read]).starts_with("HTTP/1.1 200"));
    drop(stream);
    assert!(
        wait_until(
            || {
                ffmpeg_pids(&needle).is_empty()
                    && part_files(&cache_dir).is_empty()
                    && cache_files(&cache_dir).is_empty()
            },
            Duration::from_secs(5)
        )
        .await,
        "ffmpeg or temp files still present"
    );
}

#[tokio::test]
async fn transcode_cache_lru_evicts_oldest_after_new_file() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let cache_dir = app.state.paths.transcode_cache().clone();
    std::fs::create_dir_all(&cache_dir).expect("cache dir");
    let old = cache_dir.join("legacy-old.opus");
    let recent = cache_dir.join("legacy-recent.opus");
    for (path, age_hours) in [(&old, 2), (&recent, 1)] {
        let file = std::fs::File::create(path).expect("create sparse");
        file.set_len(15 * 1024 * 1024 * 1024).expect("sparse len");
        let accessed = SystemTime::now() - Duration::from_secs(age_hours * 3600);
        file.set_times(std::fs::FileTimes::new().set_accessed(accessed))
            .expect("set access time");
    }
    let track = insert_track(
        &app,
        "The Testers/First Light (2024)/01 - Morning.mp3",
        "mp3",
    )
    .await;
    let url = app.url(&format!(
        "/api/v1/media/tracks/{}/transcode?profile=opus-64",
        track.id
    ));
    let body = client
        .get(&url)
        .send()
        .await
        .expect("transcode")
        .bytes()
        .await
        .expect("body");
    assert!(body.starts_with(b"OggS"));
    assert!(!old.exists(), "oldest cache entry should be evicted");
    assert!(recent.exists(), "recent cache entry should remain");
    assert!(
        cache_dir
            .join(format!("{}-opus-64.opus", track.hash))
            .exists()
    );
    common::expect_metrics(
        &app.state,
        &[
            "mukke_transcode_requests_total{cache=\"miss\"} 1",
            "mukke_transcode_duration_seconds_count{outcome=\"done\"} 1",
            &format!(
                "mukke_media_sent_bytes_total{{content_type=\"audio/ogg\"}} {}",
                body.len()
            ),
        ],
    )
    .await;
}

#[tokio::test]
async fn artwork_sizes_and_cache_hits() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let (id, hash) = insert_artwork(&app, 600, 400).await;
    let expected_heights = [(96u32, 64u32), (256, 171), (512, 341), (1024, 683)];
    for (size, expected_height) in expected_heights {
        let response = client
            .get(app.url(&format!("/api/v1/media/artwork/{id}?size={size}")))
            .send()
            .await
            .expect("artwork");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], "image/webp");
        assert!(
            response.headers()[CACHE_CONTROL]
                .to_str()
                .expect("cache control")
                .contains("immutable")
        );
        let body = response.bytes().await.expect("artwork body");
        assert_eq!(&body[..4], b"RIFF");
        assert_eq!(&body[8..12], b"WEBP");
        let decoded = image::load_from_memory(&body).expect("decode webp");
        assert_eq!(decoded.width(), size);
        assert_eq!(decoded.height(), expected_height);
        assert!(
            app.state
                .paths
                .artwork_cache()
                .join(format!("{hash}-{size}.webp"))
                .exists()
        );
    }
    let original = app.state.paths.artwork().join(format!("{hash}.png"));
    std::fs::remove_file(&original).expect("remove original");
    let first = client
        .get(app.url(&format!("/api/v1/media/artwork/{id}?size=256")))
        .send()
        .await
        .expect("cached first")
        .bytes()
        .await
        .expect("cached first body");
    let second = client
        .get(app.url(&format!("/api/v1/media/artwork/{id}?size=256")))
        .send()
        .await
        .expect("cached second")
        .bytes()
        .await
        .expect("cached second body");
    assert_eq!(first, second);
    assert!(first.starts_with(b"RIFF"));
    for bad in ["100", "0", "abc"] {
        let response = client
            .get(app.url(&format!("/api/v1/media/artwork/{id}?size={bad}")))
            .send()
            .await
            .expect("bad size");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{bad}");
    }
    let missing = client
        .get(app.url(&format!("/api/v1/media/artwork/{}?size=96", Id::new())))
        .send()
        .await
        .expect("missing artwork");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn guests_can_stream_transcode_and_fetch_artwork() {
    let app = TestApp::spawn().await;
    let guest = app.create_guest().await;
    let client = app.client(&guest);
    let track = insert_track(
        &app,
        "The Testers/First Light (2024)/01 - Morning.mp3",
        "mp3",
    )
    .await;
    let (artwork_id, _) = insert_artwork(&app, 300, 300).await;
    let original = client
        .get(app.url(&format!("/api/v1/media/tracks/{}/original", track.id)))
        .send()
        .await
        .expect("original");
    assert_eq!(original.status(), StatusCode::OK);
    let transcode = client
        .get(app.url(&format!(
            "/api/v1/media/tracks/{}/transcode?profile=opus-64",
            track.id
        )))
        .send()
        .await
        .expect("transcode");
    assert_eq!(transcode.status(), StatusCode::OK);
    let artwork = client
        .get(app.url(&format!("/api/v1/media/artwork/{artwork_id}?size=96")))
        .send()
        .await
        .expect("artwork");
    assert_eq!(artwork.status(), StatusCode::OK);
}

#[tokio::test]
async fn tiny_artwork_renders() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let (id, _hash) = insert_artwork(&app, 1, 1).await;
    let response = app
        .client(&token)
        .get(app.url(&format!("/api/v1/media/artwork/{id}?size=256")))
        .send()
        .await
        .expect("artwork");
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn waveform_is_computed_once_and_cached() {
    let app = TestApp::spawn().await;
    let guest = app.create_guest().await;
    let client = app.client(&guest);
    let track = insert_track(
        &app,
        "The Testers/First Light (2024)/01 - Morning.mp3",
        "mp3",
    )
    .await;
    let url = app.url(&format!(
        "/api/v1/media/tracks/{}/waveform?h={}",
        track.id, track.hash
    ));
    let response = client.get(&url).send().await.expect("waveform");
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response.headers()[CACHE_CONTROL]
            .to_str()
            .expect("cache control")
            .contains("immutable")
    );
    let first = response.bytes().await.expect("waveform body");
    assert_eq!(first.len(), 200);
    assert_eq!(first.iter().max(), Some(&255));
    assert!(app.state.paths.waveform_cache().join(&track.hash).exists());

    std::fs::remove_dir_all(app.state.paths.music.join("tracks")).expect("remove music");
    let second = client.get(&url).send().await.expect("cached waveform");
    assert_eq!(second.bytes().await.expect("cached body"), first);

    let missing = client
        .get(app.url(&format!("/api/v1/media/tracks/{}/waveform", Id::new())))
        .send()
        .await
        .expect("missing track");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

fn beats_wav(seconds: usize) -> Vec<u8> {
    const RATE: usize = 44_100;
    const CLICK: usize = 2_000;
    let samples: Vec<i16> = (0..seconds * RATE)
        .map(|frame| match frame % (RATE / 2) {
            offset if offset < CLICK && offset % 100 < 50 => 8_000,
            offset if offset < CLICK => -8_000,
            _ => 0,
        })
        .collect();
    let size = u32::try_from(samples.len() * 2).expect("wav size");
    let rate = u32::try_from(RATE).expect("wav rate");
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&[1, 0, 1, 0]);
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes());
    wav.extend_from_slice(&[2, 0, 16, 0]);
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&size.to_le_bytes());
    wav.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    wav
}

async fn spawn_with_beats(seconds: usize) -> (TestApp, TrackFixture) {
    let relative = "tracks/beats.wav";
    let beats = beats_wav(seconds);
    let app = TestApp::spawn_with(false, |config| {
        let path = config.music_dir.join(relative);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("music parent");
        std::fs::write(path, &beats).expect("write track");
        config
    })
    .await;
    let track = insert_track_bytes(&app, relative, "wav", &beats).await;
    (app, track)
}

#[tokio::test]
async fn eternal_is_analysed_once_and_cached() {
    let (app, track) = spawn_with_beats(60).await;
    let guest = app.create_guest().await;
    let client = app.client(&guest);
    let url = app.url(&format!("/api/v1/media/tracks/{}/eternal", track.id));
    let response = client.get(&url).send().await.expect("eternal");
    assert_eq!(response.status(), StatusCode::OK);
    let etag = response.headers()[ETAG].clone();
    let eternal: EternalTrack = response.json().await.expect("eternal body");
    let beats = eternal.analysis.beats.len();
    assert!(beats > 8);
    assert_eq!(eternal.graph.branches.len(), beats);
    assert!(
        eternal
            .graph
            .branches
            .iter()
            .flatten()
            .all(|branch| branch.destination < beats)
    );
    assert!(eternal.graph.branches.iter().any(|jumps| !jumps.is_empty()));

    std::fs::remove_dir_all(app.state.paths.music.join("tracks")).expect("remove music");
    let cached = client
        .get(&url)
        .header(IF_NONE_MATCH, etag)
        .send()
        .await
        .expect("cached eternal");
    assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);
}

#[tokio::test]
async fn nearly_equal_thresholds_share_one_analysis() {
    let (app, track) = spawn_with_beats(10).await;
    let guest = app.create_guest().await;
    let client = app.client(&guest);
    let mut etags = Vec::new();
    for threshold in ["0.5", "0.5001"] {
        let url = format!(
            "/api/v1/media/tracks/{}/eternal?threshold={threshold}",
            track.id
        );
        let response = client.get(app.url(&url)).send().await.expect("eternal");
        assert_eq!(response.status(), StatusCode::OK);
        etags.push(response.headers()[ETAG].clone());
    }
    assert_eq!(etags[0], etags[1]);
}

#[tokio::test]
async fn eternal_is_analysed_when_tracks_arrive() {
    let app = TestApp::spawn().await;
    insert_track_bytes(&app, "tracks/beats.wav", "wav", &beats_wav(10)).await;
    app.state.bus.changed(1, None);
    let cache = app.state.paths.eternal_cache();
    tokio::time::timeout(Duration::from_secs(20), async {
        while !std::fs::read_dir(&cache)
            .expect("eternal cache")
            .any(|entry| {
                entry
                    .expect("entry")
                    .path()
                    .extension()
                    .is_none_or(|part| part != "part")
            })
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("analysed in the background");
}

#[tokio::test]
async fn eternal_rejects_tracks_it_cannot_loop() {
    let app = TestApp::spawn().await;
    let guest = app.create_guest().await;
    let client = app.client(&guest);
    let short = insert_track_bytes(&app, "tracks/short.wav", "wav", &beats_wav(1)).await;
    let long = insert_track_bytes(&app, "tracks/long.wav", "wav", &beats_wav(3)).await;
    let duration_ms = 16 * 60 * 1000;
    sqlx::query("UPDATE tracks SET duration_ms = ? WHERE id = ?")
        .bind(duration_ms)
        .bind(long.id)
        .execute(&mut *app.state.db.writer.lock().await)
        .await
        .expect("lengthen track");
    for (id, expected) in [
        (short.id, StatusCode::BAD_REQUEST),
        (long.id, StatusCode::BAD_REQUEST),
        (Id::new(), StatusCode::NOT_FOUND),
    ] {
        let response = client
            .get(app.url(&format!("/api/v1/media/tracks/{id}/eternal")))
            .send()
            .await
            .expect("eternal");
        assert_eq!(response.status(), expected);
    }
}

#[tokio::test]
async fn very_tall_artwork_is_shortened() {
    let app = TestApp::spawn().await;
    let guest = app.client(&app.create_guest().await);
    let (id, _) = insert_artwork(&app, 1, 8192).await;
    let response = guest
        .get(app.url(&format!("/api/v1/media/artwork/{id}?size=96")))
        .send()
        .await
        .expect("artwork");
    assert_eq!(response.status(), StatusCode::OK);
    let image = image::load_from_memory(&response.bytes().await.expect("bytes")).expect("webp");
    assert_eq!((image.width(), image.height()), (96, 384));
}

#[tokio::test]
async fn few_transcodes_run_at_once() {
    let app = TestApp::spawn().await;
    let guest = app.client(&app.create_guest().await);
    let long_path = app.directory().join("long.flac");
    make_long_flac(&long_path);
    let bytes = std::fs::read(&long_path).expect("read long");
    let mut downloads = tokio::task::JoinSet::new();
    for number in 0..12_u8 {
        let unique = [bytes.as_slice(), &[number]].concat();
        let track = insert_track_bytes(&app, &format!("{number}.flac"), "flac", &unique).await;
        let request = guest.get(app.url(&format!("/api/v1/media/tracks/{}/transcode", track.id)));
        downloads.spawn(async move {
            let body = request.send().await.expect("transcode").bytes().await;
            assert!(body.expect("body").starts_with(b"OggS"));
        });
    }
    let needle = app.state.paths.music.to_string_lossy().into_owned();
    let mut most = 0;
    while !downloads.is_empty() {
        most = most.max(ffmpeg_pids(&needle).len());
        while let Some(download) = downloads.try_join_next() {
            download.expect("download");
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!((1..=4).contains(&most), "{most} at once");
}
