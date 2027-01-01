use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::fakes::Fakes;
use mukke_api::Id;
use mukke_api::entities::UserRole;
use mukke_api::ingest::{IngestJob, IngestKind, IngestSource, IngestStatus};
use mukke_api::soundcloud::SoundcloudSync;
use mukke_api::sync::{ChangeData, ChangeEntity, SyncResponse};
use mukke_server::app::{self, AppState, Paths};
use mukke_server::auth::extract::issue_token;
use mukke_server::bus::{Bus, Event};
use mukke_server::config::Config;
use mukke_server::db::Db;
use mukke_server::ingest::{ClientConfig, configure_clients_for_test};
use mukke_server::time::now_ms;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::Connection;
use tempfile::TempDir;
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use crate::common;

struct IngestApp {
    base_url: String,
    state: AppState,
    _dir: TempDir,
    handle: tokio::task::JoinHandle<()>,
}

impl IngestApp {
    async fn spawn(clients: ClientConfig) -> Self {
        Self::spawn_with(clients, |config| config).await
    }

    async fn spawn_with(clients: ClientConfig, configure: impl FnOnce(Config) -> Config) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let config = configure(Config {
            data_dir: dir.path().join("data"),
            music_dir: dir.path().join("music"),
            cookie_secure: false,
            min_free_disk_gb: 0,
            ytdlp_auto_update: false,
            ingest_workers: 2,
            ..Config::default()
        });
        std::fs::create_dir_all(&config.data_dir).expect("data dir");
        std::fs::create_dir_all(&config.music_dir).expect("music dir");
        let paths = Paths::new(&config);
        let db = Db::connect(&paths.db()).await.expect("database");
        let state = AppState {
            config,
            db: Arc::new(db),
            bus: Bus::new(),
            paths,
        };
        configure_clients_for_test(&state.config.data_dir, clients);
        app::start(&state).await.expect("start");
        while mukke_server::library::scan::status(&state).await.running {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let router = app::router(state.clone(), false);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let address = listener.local_addr().expect("address");
        let handle = tokio::spawn(async move {
            axum::serve(
                listener,
                router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
            )
            .await
            .expect("serve");
        });
        Self {
            base_url: format!("http://{address}"),
            state,
            _dir: dir,
            handle,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    async fn create_user(&self, role: UserRole) -> (Id, String) {
        let username = format!("user-{}", Id::new());
        let (token, hash) = issue_token();
        let user_id = Id::new();
        let device_id = Id::new();
        let now = now_ms();
        let mut writer = self.state.db.writer.lock().await;
        let mut tx = writer.begin().await.expect("begin");
        sqlx::query(
            "INSERT INTO users (id, username, password_hash, role, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(username)
        .bind("unused")
        .bind(role)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await
        .expect("insert user");
        sqlx::query(
            "INSERT INTO devices (id, user_id, name, client, token_hash, created_at, last_seen_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(device_id)
        .bind(user_id)
        .bind("test device")
        .bind("web")
        .bind(hash)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await
        .expect("insert device");
        tx.commit().await.expect("commit");
        (user_id, token)
    }

    #[expect(clippy::unused_self)]
    fn client(&self, token: &str) -> reqwest::Client {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::AUTHORIZATION, common::bearer(token));
        headers.insert("x-mukke", reqwest::header::HeaderValue::from_static("1"));
        reqwest::Client::builder()
            .default_headers(headers)
            .build()
            .expect("client")
    }
}

impl Drop for IngestApp {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

struct FakeEnv {
    fakes: Fakes,
}

impl FakeEnv {
    async fn start() -> Self {
        Self {
            fakes: Fakes::start().await,
        }
    }

    fn clients(&self) -> ClientConfig {
        ClientConfig {
            musicbrainz_url: self.fakes.musicbrainz.clone(),
            cover_art_url: self.fakes.cover_art.clone(),
            lrclib_url: self.fakes.lrclib.clone(),
            bin_dir: Some(self.fakes.bin_dir().to_path_buf()),
            ..ClientConfig::default()
        }
    }

    fn write_script(&self, name: &str, body: &str) {
        let path = self.fakes.bin_dir().join(name);
        std::fs::write(&path, body).expect("write fake script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
            permissions.set_mode(0o755);
            std::fs::set_permissions(&path, permissions).expect("chmod");
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.fakes.bin_dir().join(name)
    }
}

async fn create_job(
    client: &reqwest::Client,
    app: &IngestApp,
    source: IngestSource,
    playlist_id: Option<Id>,
    force: Option<bool>,
) -> IngestJob {
    let response = client
        .post(app.url("/api/v1/ingest/jobs"))
        .json(&json!({
            "source": source,
            "playlistId": playlist_id,
            "force": force,
        }))
        .send()
        .await
        .expect("create job response");
    assert_eq!(response.status(), StatusCode::OK);
    response.json().await.expect("job json")
}

async fn get_job(client: &reqwest::Client, app: &IngestApp, id: Id) -> IngestJob {
    let response = client
        .get(app.url(&format!("/api/v1/ingest/jobs/{id}")))
        .send()
        .await
        .expect("get job");
    assert_eq!(response.status(), StatusCode::OK);
    response.json().await.expect("job json")
}

async fn wait_job(client: &reqwest::Client, app: &IngestApp, id: Id, seconds: u64) -> IngestJob {
    let started = Instant::now();
    loop {
        let job = get_job(client, app, id).await;
        if matches!(
            job.status,
            IngestStatus::Done
                | IngestStatus::Failed
                | IngestStatus::Duplicate
                | IngestStatus::Cancelled
        ) {
            return job;
        }
        assert!(
            started.elapsed() < Duration::from_secs(seconds),
            "job {id} timed out with status {:?}",
            job.status
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn album_ytm_script() -> String {
    let album_tracks: Vec<Value> = (1..=10)
        .map(|number| {
            json!({
                "sourceId": format!("song-{number}"),
                "title": format!("Track {number}"),
                "artists": ["The Testers"],
                "durationMs": 2000,
                "trackNumber": number
            })
        })
        .collect();
    let album = json!({
        "kind": "album",
        "sourceId": "MPREb_fake",
        "title": "First Light",
        "artists": ["The Testers"],
        "year": 2024,
        "thumbnailUrl": null,
        "tracks": album_tracks
    });
    let album_search = json!([{
        "kind": "album",
        "sourceId": "MPREb_fake",
        "title": "First Light",
        "artists": ["The Testers"],
        "album": null,
        "year": 2024,
        "durationMs": null,
        "trackCount": 10,
        "thumbnailUrl": null
    }]);
    format!(
        "#!/usr/bin/env bash\nset -euo pipefail\ncase \"${{1:-}}\" in\n  songs) echo '{}' ;;\n  albums) echo '{}' ;;\n  album) echo '{}' ;;\n  *) echo '[]' ;;\nesac\n",
        json!([{
            "kind": "song",
            "sourceId": "fake-song",
            "title": "Morning",
            "artists": ["The Testers"],
            "album": "First Light",
            "year": 2024,
            "durationMs": 2000,
            "trackCount": null,
            "thumbnailUrl": null
        }]),
        album_search,
        album
    )
}

fn failing_ytdlp_script(succeed: bool) -> String {
    let download = if succeed {
        r#"  out="${out//%(ext)s/opus}"
  mkdir -p "$(dirname "$out")"
  cp "$dir/sample.opus" "$out"
  exit 0"#
    } else {
        r#"  echo "ERROR: Unable to extract video data" >&2
  exit 1"#
    };
    format!(
        r#"#!/usr/bin/env bash
set -euo pipefail
dir="$(dirname "$0")"
out=""
dump=0
update=0
while [ $# -gt 0 ]; do
  case "$1" in
    -o|--output) out="$2"; shift 2 ;;
    -J|--dump-json) dump=1; shift ;;
    -U) update=1; shift ;;
    *) shift ;;
  esac
done
if [ "$dump" = "1" ]; then
  echo '{{"id":"fake-song","title":"Morning","duration":2,"artist":"The Testers","album":"First Light"}}'
  exit 0
fi
if [ "$update" = "1" ]; then
  echo update >> "$dir/update.log"
  exit 0
fi
if [ -n "$out" ]; then
  echo download >> "$dir/download.log"
{download}
fi
"#
    )
}

fn cancel_ytdlp_script() -> &'static str {
    r#"#!/usr/bin/env bash
set -euo pipefail
dir="$(dirname "$0")"
out=""
dump=0
while [ $# -gt 0 ]; do
  case "$1" in
    -o|--output) out="$2"; shift 2 ;;
    -J|--dump-json) dump=1; shift ;;
    *) shift ;;
  esac
done
if [ "$dump" = "1" ]; then
  echo '{"id":"fake-song","title":"Morning","duration":2,"artist":"The Testers","album":"First Light"}'
  exit 0
fi
if [ -n "$out" ]; then
  sleep 30 &
  echo $! > "$dir/sleeper.pid"
  echo $$ > "$dir/shell.pid"
  touch "$dir/started"
  wait
fi
"#
}

fn count_lines(path: &std::path::Path) -> usize {
    std::fs::read_to_string(path).map_or(0, |text| text.lines().count())
}

async fn track_count(app: &IngestApp) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM tracks")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("track count")
}

#[tokio::test]
async fn song_search_download_tags_lyrics_replaygain_and_changed() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let mut events = app.state.bus.subscribe();

    let response = client
        .get(app.url("/api/v1/ingest/search?q=morning&kind=song"))
        .send()
        .await
        .expect("search");
    assert_eq!(response.status(), StatusCode::OK);
    let results: Vec<mukke_api::ingest::IngestSearchResult> =
        response.json().await.expect("search json");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].title, "Morning");
    assert_eq!(results[0].source_id, "fake-song");
    assert_eq!(results[0].artists, vec!["The Testers".to_owned()]);
    assert!(results[0].in_library.is_none());

    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Song,
            source_id: "fake-song".to_owned(),
            tracks: None,
        },
        None,
        None,
    )
    .await;
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    assert_eq!(job.title, "Morning");
    assert_eq!(job.items.len(), 1);
    assert_eq!(job.items[0].status, IngestStatus::Done);
    let track_id = job.items[0].track_id.expect("track id");

    let changed = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match events.recv().await {
                Ok(Event::Changed { seq, user_id: None }) => return seq,
                Ok(_) => {}
                Err(error) => panic!("bus error: {error}"),
            }
        }
    })
    .await
    .expect("changed event");
    assert!(changed > 0);

    let row = sqlx::query_as::<_, (String, String, Option<String>, Option<String>, Option<String>, i64, Option<f64>, String)>(
        "SELECT title, format, mbid, (SELECT mbid FROM albums WHERE id = tracks.album_id),
                (SELECT mbid FROM artists WHERE id = (SELECT artist_id FROM albums WHERE id = tracks.album_id)),
                has_lyrics, rg_track_gain, path
         FROM tracks WHERE id = ?",
    )
    .bind(track_id)
    .fetch_one(&app.state.db.reader)
    .await
    .expect("track row");
    assert_eq!(row.0, "Morning");
    assert_eq!(row.1, "opus");
    assert_eq!(
        row.2.as_deref(),
        Some("6f1a7d64-6c1f-4f0a-9d0b-1f2a3b4c5d6e")
    );
    assert_eq!(
        row.3.as_deref(),
        Some("2d3e4f5a-6b7c-4d8e-9f0a-1b2c3d4e5f60")
    );
    assert_eq!(
        row.4.as_deref(),
        Some("1c2d3e4f-5a6b-4c7d-8e9f-0a1b2c3d4e5f")
    );
    assert_eq!(row.5, 1);
    assert!((row.6.expect("track gain") - -3.21).abs() < 0.001);
    assert_eq!(row.7, "The Testers/First Light (2024)/01 - Morning.opus");
    let final_path = app.state.config.music_dir.join(&row.7);
    assert!(final_path.exists());
    assert!(
        final_path
            .parent()
            .expect("parent")
            .join("cover.jpg")
            .exists()
    );
    let artwork_id: Option<Id> = sqlx::query_scalar("SELECT artwork_id FROM tracks WHERE id = ?")
        .bind(track_id)
        .fetch_one(&app.state.db.reader)
        .await
        .expect("artwork");
    assert!(artwork_id.is_some());
    let lyrics: (i64, String, String) =
        sqlx::query_as("SELECT synced, body, source FROM lyrics WHERE track_id = ?")
            .bind(track_id)
            .fetch_one(&app.state.db.reader)
            .await
            .expect("lyrics");
    assert_eq!(lyrics.0, 1);
    assert_eq!(lyrics.2, "sidecar");
    assert!(lyrics.1.contains("Testers rise"));
    assert!(!app.state.paths.ingest().join(job.id.to_string()).exists());

    let response = client
        .get(app.url("/api/v1/ingest/search?q=morning&kind=song"))
        .send()
        .await
        .expect("search again");
    let results: Vec<mukke_api::ingest::IngestSearchResult> =
        response.json().await.expect("search json");
    assert_eq!(
        results[0]
            .in_library
            .as_ref()
            .and_then(|item| item.track_id),
        Some(track_id)
    );

    let response = client
        .get(app.url("/api/v1/ingest/jobs?status=done"))
        .send()
        .await
        .expect("list jobs");
    assert_eq!(response.status(), StatusCode::OK);
    let page: mukke_api::ingest::IngestJobsPage = response.json().await.expect("jobs page");
    assert!(page.items.iter().any(|item| item.id == job.id));

    let (_other, other_token) = app.create_user(UserRole::User).await;
    let other = app.client(&other_token);
    let response = other
        .get(app.url("/api/v1/sync?since=0"))
        .send()
        .await
        .expect("sync");
    assert_eq!(response.status(), StatusCode::OK);
    let sync: SyncResponse = response.json().await.expect("sync json");
    assert!(sync.changes.iter().any(|change| {
        change.entity == ChangeEntity::Track
            && change.id == track_id.to_string()
            && matches!(change.data, Some(ChangeData::Track(_)))
    }));
}

#[tokio::test]
async fn album_preview_returns_tracks() {
    let fake = FakeEnv::start().await;
    fake.write_script("ytm-search", &album_ytm_script());
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let response = client
        .get(app.url("/api/v1/ingest/albums/MPREb_fake"))
        .send()
        .await
        .expect("album preview");
    assert_eq!(response.status(), StatusCode::OK);
    let tracks: Vec<Value> = response.json().await.expect("album tracks json");
    assert_eq!(tracks.len(), 10);
    assert_eq!(tracks[0]["sourceId"], "song-1");
    assert_eq!(tracks[0]["title"], "Track 1");
    assert_eq!(tracks[0]["artists"], json!(["The Testers"]));
    assert_eq!(tracks[0]["durationMs"], 2000);
    assert_eq!(tracks[0]["trackNumber"], 1);
    assert_eq!(tracks[9]["sourceId"], "song-10");
    assert_eq!(tracks[9]["trackNumber"], 10);
}

#[tokio::test]
async fn album_import_takes_only_the_chosen_tracks() {
    let fake = FakeEnv::start().await;
    fake.write_script("ytm-search", &album_ytm_script());
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let source = IngestSource::Ytmusic {
        kind: IngestKind::Album,
        source_id: "MPREb_fake".to_owned(),
        tracks: Some(vec!["song-3".to_owned(), "song-7".to_owned()]),
    };
    let job = create_job(&client, &app, source, None, Some(true)).await;
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    let tracks: Vec<(String, i64)> =
        sqlx::query_as("SELECT title, track_no FROM tracks ORDER BY track_no")
            .fetch_all(&app.state.db.reader)
            .await
            .expect("tracks");
    assert_eq!(
        tracks,
        [("Track 3".to_owned(), 3), ("Track 7".to_owned(), 7)]
    );
}

#[tokio::test]
async fn album_download_with_ten_tracks_and_one_duplicate() {
    let fake = FakeEnv::start().await;
    fake.write_script("ytm-search", &album_ytm_script());
    let mb_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path_regex("^/ws/2/.*"))
        .respond_with(|request: &Request| {
            let query = request
                .url
                .query_pairs()
                .find(|(key, _)| key == "query")
                .map(|(_, value)| value.to_string())
                .unwrap_or_default();
            let title = query
                .split("recording:\"")
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .unwrap_or("Track 1")
                .to_owned();
            let number = title
                .trim_start_matches("Track ")
                .parse::<usize>()
                .unwrap_or(1);
            let id_number = if number == 10 { 1 } else { number };
            let mbid = format!("00000000-0000-4000-8000-{id_number:012}");
            let body = json!({
                "recordings": [{
                    "id": mbid,
                    "title": title,
                    "length": 2000,
                    "score": 100,
                    "artist-credit": [{
                        "name": "The Testers",
                        "artist": {
                            "id": "1c2d3e4f-5a6b-4c7d-8e9f-0a1b2c3d4e5f",
                            "name": "The Testers"
                        }
                    }],
                    "releases": [{
                        "id": "2d3e4f5a-6b7c-4d8e-9f0a-1b2c3d4e5f60",
                        "title": "First Light",
                        "date": "2024",
                        "status": "Official",
                        "release-group": { "primary-type": "Album", "secondary-types": [] },
                        "media": [{
                            "track-count": 10,
                            "track": [{
                                "number": number.to_string(),
                                "title": title,
                                "length": 2000,
                                "recording": { "id": mbid }
                            }]
                        }]
                    }]
                }]
            });
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/json")
                .set_body_string(body.to_string())
        })
        .mount(&mb_server)
        .await;
    let mut clients = fake.clients();
    clients.musicbrainz_url = mb_server.uri();
    let app = IngestApp::spawn(clients).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);

    let response = client
        .get(app.url("/api/v1/ingest/search?q=first+light&kind=album"))
        .send()
        .await
        .expect("album search");
    assert_eq!(response.status(), StatusCode::OK);
    let results: Vec<mukke_api::ingest::IngestSearchResult> =
        response.json().await.expect("album search json");
    assert_eq!(results[0].kind, IngestKind::Album);
    assert_eq!(results[0].source_id, "MPREb_fake");
    assert_eq!(results[0].track_count, Some(10));

    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Album,
            source_id: "MPREb_fake".to_owned(),
            tracks: None,
        },
        None,
        None,
    )
    .await;
    let job = wait_job(&client, &app, job.id, 90).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    assert_eq!(job.title, "First Light");
    assert_eq!(job.items.len(), 10);
    assert_eq!(
        job.items
            .iter()
            .filter(|item| item.status == IngestStatus::Done)
            .count(),
        9
    );
    let duplicates: Vec<_> = job
        .items
        .iter()
        .filter(|item| item.status == IngestStatus::Duplicate)
        .collect();
    assert_eq!(duplicates.len(), 1);
    assert_eq!(duplicates[0].title, "Track 10");
    let first_track = job.items[0].track_id.expect("first track");
    assert_eq!(duplicates[0].duplicate_of, Some(first_track));
    assert_eq!(track_count(&app).await, 9);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tracks WHERE album_id = (SELECT album_id FROM tracks WHERE id = ?)")
            .bind(first_track)
            .fetch_one(&app.state.db.reader)
            .await
            .expect("album tracks"),
        9
    );
    let requests = mb_server.received_requests().await.expect("mb requests");
    assert_eq!(requests.len(), 10);
    assert!(requests.iter().all(|request| {
        request
            .headers
            .get("user-agent")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("mukke/"))
    }));
}

#[tokio::test]
async fn album_download_uses_one_release_for_all_tracks() {
    let fake = FakeEnv::start().await;
    let album = json!({
        "kind": "album",
        "sourceId": "MPREb_fake",
        "title": "First Light",
        "artists": ["The Testers"],
        "year": 2024,
        "thumbnailUrl": null,
        "tracks": (1..=4)
            .map(|number| json!({
                "sourceId": format!("song-{number}"),
                "title": format!("Track {number}"),
                "artists": ["The Testers"],
                "durationMs": 2000,
                "trackNumber": number
            }))
            .collect::<Vec<_>>()
    });
    fake.write_script(
        "ytm-search",
        &format!(
            "#!/usr/bin/env bash\nset -euo pipefail\nif [ \"${{1:-}}\" = \"album\" ]; then\n  echo '{album}'\nelse\n  echo '[]'\nfi\n"
        ),
    );
    let mb_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path_regex("^/ws/2/.*"))
        .respond_with(|request: &Request| {
            let query = request
                .url
                .query_pairs()
                .find(|(key, _)| key == "query")
                .map(|(_, value)| value.to_string())
                .unwrap_or_default();
            let title = query
                .split("recording:\"")
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .unwrap_or("Track 1")
                .to_owned();
            let number = title
                .trim_start_matches("Track ")
                .parse::<usize>()
                .unwrap_or(1);
            let recording = format!("00000000-0000-4000-8000-{number:012}");
            let releases = match number {
                1 | 3 => json!([{
                    "id": "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
                    "title": "First Light",
                    "date": "2024",
                    "status": "Official",
                    "release-group": { "primary-type": "Album", "secondary-types": [] },
                    "media": [{"track-count": 4, "track": []}]
                }]),
                2 => json!([{
                    "id": "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                    "title": "First Light",
                    "date": "2024",
                    "status": "Official",
                    "release-group": { "primary-type": "Album", "secondary-types": [] },
                    "media": [{"track-count": 4, "track": []}]
                }]),
                _ => json!([]),
            };
            let body = json!({
                "recordings": [{
                    "id": recording,
                    "title": title,
                    "length": 2000,
                    "score": 100,
                    "artist-credit": [{
                        "name": "The Testers",
                        "artist": {
                            "id": "1c2d3e4f-5a6b-4c7d-8e9f-0a1b2c3d4e5f",
                            "name": "The Testers"
                        }
                    }],
                    "releases": releases
                }]
            });
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/json")
                .set_body_string(body.to_string())
        })
        .mount(&mb_server)
        .await;
    let mut clients = fake.clients();
    clients.musicbrainz_url = mb_server.uri();
    let app = IngestApp::spawn(clients).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Album,
            source_id: "MPREb_fake".to_owned(),
            tracks: None,
        },
        None,
        None,
    )
    .await;
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    assert_eq!(job.items.len(), 4);
    assert!(
        job.items
            .iter()
            .all(|item| item.status == IngestStatus::Done)
    );
    let albums: Vec<(String, i64)> = sqlx::query_as(
        "SELECT COALESCE(a.mbid, ''), COUNT(t.id)
         FROM albums a JOIN tracks t ON t.album_id = a.id
         GROUP BY a.id",
    )
    .fetch_all(&app.state.db.reader)
    .await
    .expect("albums");
    assert_eq!(
        albums,
        vec![("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa".to_owned(), 4)]
    );
}

#[tokio::test]
async fn url_import_downloads_song() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(
        &client,
        &app,
        IngestSource::Url {
            url: "https://youtu.be/abc".to_owned(),
        },
        None,
        None,
    )
    .await;
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    assert_eq!(job.title, "Morning");
    assert_eq!(job.items.len(), 1);
    assert_eq!(job.items[0].status, IngestStatus::Done);
    assert_eq!(track_count(&app).await, 1);
    let title: String = sqlx::query_scalar("SELECT title FROM tracks")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("title");
    assert_eq!(title, "Morning");
    common::expect_metrics(
        &app.state,
        &[
            "mukke_ingest_jobs_finished_total{status=\"done\"} 1",
            "mukke_ingest_stage_duration_seconds_count{stage=\"download\"} 1",
            "mukke_dependency_duration_seconds_count{dependency=\"rsgain\",outcome=\"ok\"} 1",
            "mukke_library_tracks 1",
        ],
    )
    .await;
}

#[tokio::test]
async fn url_import_restricts_ytdlp_to_supported_sites() {
    let fake = FakeEnv::start().await;
    let script = std::fs::read_to_string(fake.path("yt-dlp")).expect("fake yt-dlp");
    fake.write_script(
        "yt-dlp",
        &script.replacen(
            "out=\"\"",
            "printf '%s\\n' \"$*\" >> \"$(dirname \"$0\")/calls\"\nout=\"\"",
            1,
        ),
    );
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let url = "https://youtu.be/abc".to_owned();
    let source = IngestSource::Url { url: url.clone() };
    let job = create_job(&client, &app, source, None, None).await;
    wait_job(&client, &app, job.id, 60).await;
    let calls = std::fs::read_to_string(fake.path("calls")).expect("calls");
    assert_eq!(calls.lines().count(), 2, "{calls}");
    for call in calls.lines() {
        assert!(call.starts_with("--use-extractors youtube.*,"), "{call}");
        assert!(call.ends_with(&format!(" -- {url}")), "{call}");
    }
}

#[tokio::test]
async fn upload_two_tagged_files_skips_musicbrainz() {
    let fake = FakeEnv::start().await;
    let mb_server = MockServer::start().await;
    let mut clients = fake.clients();
    clients.musicbrainz_url = mb_server.uri();
    let app = IngestApp::spawn(clients).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let morning = std::fs::read(common::fixture(
        "The Testers/First Light (2024)/01 - Morning.mp3",
    ))
    .expect("morning fixture");
    let noon = std::fs::read(common::fixture(
        "The Testers/First Light (2024)/02 - Noon.flac",
    ))
    .expect("noon fixture");
    let form = reqwest::multipart::Form::new()
        .part(
            "files[]",
            reqwest::multipart::Part::bytes(morning).file_name("01 - Morning.mp3"),
        )
        .part(
            "files[]",
            reqwest::multipart::Part::bytes(noon).file_name("02 - Noon.flac"),
        );
    let response = client
        .post(app.url("/api/v1/ingest/uploads"))
        .multipart(form)
        .send()
        .await
        .expect("upload");
    assert_eq!(response.status(), StatusCode::OK);
    let job: IngestJob = response.json().await.expect("upload job");
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    assert_eq!(job.items.len(), 2);
    assert!(
        job.items
            .iter()
            .all(|item| item.status == IngestStatus::Done)
    );
    assert!(job.items.iter().all(|item| item.track_id.is_some()));
    let formats: Vec<(String, String)> =
        sqlx::query_as("SELECT title, format FROM tracks ORDER BY title")
            .fetch_all(&app.state.db.reader)
            .await
            .expect("uploads");
    assert_eq!(
        formats,
        vec![
            ("Morning".to_owned(), "mp3".to_owned()),
            ("Noon".to_owned(), "flac".to_owned())
        ]
    );
    let files: Vec<String> = sqlx::query_scalar("SELECT path FROM tracks ORDER BY title")
        .fetch_all(&app.state.db.reader)
        .await
        .expect("paths");
    for path in files {
        assert!(app.state.config.music_dir.join(path).exists());
    }
    let requests = mb_server
        .received_requests()
        .await
        .expect("received requests");
    assert!(
        requests.is_empty(),
        "uploaded good tags must skip MusicBrainz"
    );
    assert!(!app.state.paths.ingest().join(job.id.to_string()).exists());
}

#[tokio::test]
async fn downloaded_track_is_added_to_playlist() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let playlist_id = create_playlist(&client, &app).await;
    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Song,
            source_id: "fake-song".to_owned(),
            tracks: None,
        },
        Some(playlist_id),
        None,
    )
    .await;
    assert_eq!(job.playlist_id, Some(playlist_id));
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    let track_id = job.items[0].track_id.expect("track id");
    let response = client
        .get(app.url("/api/v1/sync?since=0"))
        .send()
        .await
        .expect("sync");
    let sync: SyncResponse = response.json().await.expect("sync json");
    let found = sync.changes.iter().any(|change| {
        change.entity == ChangeEntity::PlaylistItem
            && matches!(&change.data, Some(ChangeData::PlaylistItem(item)) if item.track_id == track_id && item.playlist_id == playlist_id)
    });
    assert!(found, "playlist item change missing");
}

async fn create_playlist(client: &reqwest::Client, app: &IngestApp) -> Id {
    let response = client
        .post(app.url("/api/v1/playlists"))
        .json(&json!({"name": "Downloads"}))
        .send()
        .await
        .expect("create playlist");
    assert_eq!(response.status(), StatusCode::OK);
    let playlist: Value = response.json().await.expect("playlist json");
    playlist["id"]
        .as_str()
        .expect("playlist id")
        .parse()
        .expect("parse playlist id")
}

fn fake_song() -> IngestSource {
    IngestSource::Ytmusic {
        kind: IngestKind::Song,
        source_id: "fake-song".to_owned(),
        tracks: None,
    }
}

#[tokio::test]
async fn duplicate_song_is_added_to_target_playlist_once() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let first = create_job(&client, &app, fake_song(), None, None).await;
    let first = wait_job(&client, &app, first.id, 60).await;
    assert_eq!(first.status, IngestStatus::Done, "{:?}", first.error);
    let track_id = first.items[0].track_id.expect("track id");
    let playlist_id = create_playlist(&client, &app).await;
    for _ in 0..2 {
        let job = create_job(&client, &app, fake_song(), Some(playlist_id), None).await;
        let job = wait_job(&client, &app, job.id, 60).await;
        assert_eq!(job.status, IngestStatus::Duplicate, "{:?}", job.error);
    }
    let items: Vec<Id> =
        sqlx::query_scalar("SELECT track_id FROM playlist_items WHERE playlist_id = ?")
            .bind(playlist_id)
            .fetch_all(&app.state.db.reader)
            .await
            .expect("playlist items");
    assert_eq!(items, vec![track_id]);
}

#[tokio::test]
async fn songs_remember_who_added_them_first() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn(fake.clients()).await;
    let (first_id, first_token) = app.create_user(UserRole::User).await;
    let (_, second_token) = app.create_user(UserRole::User).await;

    for (token, expected) in [
        (first_token, IngestStatus::Done),
        (second_token, IngestStatus::Duplicate),
    ] {
        let client = app.client(&token);
        let job = create_job(&client, &app, fake_song(), None, None).await;
        let job = wait_job(&client, &app, job.id, 60).await;
        assert_eq!(job.status, expected, "{:?}", job.error);
        let added_by: Vec<Option<Id>> = sqlx::query_scalar("SELECT added_by FROM tracks")
            .fetch_all(&app.state.db.reader)
            .await
            .expect("added by");
        assert_eq!(added_by, [Some(first_id)]);
    }
}

#[tokio::test]
async fn song_artists_come_from_youtube_music() {
    let fake = FakeEnv::start().await;
    fake.write_script(
        "ytm-search",
        r#"#!/usr/bin/env bash
echo '{"title":"Morning","artists":["The Testers","Guest"]}'
"#,
    );
    let mb_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"recordings": []})))
        .mount(&mb_server)
        .await;
    let mut clients = fake.clients();
    clients.musicbrainz_url = mb_server.uri();
    let app = IngestApp::spawn(clients).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(&client, &app, fake_song(), None, None).await;
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT a.name FROM track_artists ta JOIN artists a ON a.id = ta.artist_id
         WHERE ta.track_id = ? ORDER BY ta.position",
    )
    .bind(job.items[0].track_id.expect("track id"))
    .fetch_all(&app.state.db.reader)
    .await
    .expect("artists");
    assert_eq!(names, vec!["The Testers".to_owned(), "Guest".to_owned()]);
}

#[tokio::test]
async fn finished_jobs_can_be_dismissed() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn(fake.clients()).await;
    let (owner, token) = app.create_user(UserRole::User).await;
    let (_other, other_token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let other = app.client(&other_token);
    let mut events = app.state.bus.subscribe();

    let job = create_job(&client, &app, fake_song(), None, None).await;
    wait_job(&client, &app, job.id, 60).await;
    let response = client
        .delete(app.url(&format!("/api/v1/ingest/jobs/{}", job.id)))
        .send()
        .await
        .expect("dismiss");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = client
        .get(app.url(&format!("/api/v1/ingest/jobs/{}", job.id)))
        .send()
        .await
        .expect("get dismissed");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let removed = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(Event::JobRemoved { user_id, id }) = events.recv().await {
                return (user_id, id);
            }
        }
    })
    .await
    .expect("removed event");
    assert_eq!(removed, (owner, job.id));

    let mine = create_job(&client, &app, fake_song(), None, None).await;
    wait_job(&client, &app, mine.id, 60).await;
    let theirs = create_job(&other, &app, fake_song(), None, None).await;
    wait_job(&other, &app, theirs.id, 60).await;
    let response = client
        .delete(app.url("/api/v1/ingest/jobs"))
        .send()
        .await
        .expect("clear finished");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = client
        .get(app.url(&format!("/api/v1/ingest/jobs/{}", mine.id)))
        .send()
        .await
        .expect("get cleared");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    get_job(&other, &app, theirs.id).await;
}

#[tokio::test]
async fn cancelled_job_kills_child_processes_and_cleans_up() {
    let fake = FakeEnv::start().await;
    fake.write_script("yt-dlp", cancel_ytdlp_script());
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Song,
            source_id: "fake-song".to_owned(),
            tracks: None,
        },
        None,
        None,
    )
    .await;
    let started_marker = fake.path("started");
    let started = Instant::now();
    while !started_marker.exists() {
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "download never started"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let response = client
        .delete(app.url(&format!("/api/v1/ingest/jobs/{}", job.id)))
        .send()
        .await
        .expect("cancel");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let job = wait_job(&client, &app, job.id, 15).await;
    assert_eq!(job.status, IngestStatus::Cancelled);
    assert!(!app.state.paths.ingest().join(job.id.to_string()).exists());
    tokio::time::sleep(Duration::from_millis(200)).await;
    for name in ["shell.pid", "sleeper.pid"] {
        let pid = std::fs::read_to_string(fake.path(name))
            .expect("pid file")
            .trim()
            .to_owned();
        let status = std::process::Command::new("kill")
            .args(["-0", &pid])
            .status()
            .expect("kill -0");
        assert!(!status.success(), "process {pid} from {name} still alive");
    }
}

#[tokio::test]
async fn failed_job_retries_and_can_be_retried() {
    let fake = FakeEnv::start().await;
    fake.write_script("yt-dlp", &failing_ytdlp_script(false));
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Song,
            source_id: "fake-song".to_owned(),
            tracks: None,
        },
        None,
        None,
    )
    .await;
    let job = wait_job(&client, &app, job.id, 30).await;
    assert_eq!(job.status, IngestStatus::Failed);
    assert!(
        job.error
            .as_deref()
            .is_some_and(|error| error.contains("extract"))
    );
    assert_eq!(job.items.len(), 1);
    assert_eq!(job.items[0].status, IngestStatus::Failed);
    assert_eq!(count_lines(&fake.path("download.log")), 4);
    assert_eq!(count_lines(&fake.path("update.log")), 1);
    let temp_dir = app.state.paths.ingest().join(job.id.to_string());
    assert!(temp_dir.exists(), "failed job keeps its temp dir");
    fake.write_script("yt-dlp", &failing_ytdlp_script(true));
    let response = client
        .post(app.url(&format!("/api/v1/ingest/jobs/{}/retry", job.id)))
        .json(&json!({"force": false}))
        .send()
        .await
        .expect("retry");
    assert_eq!(response.status(), StatusCode::OK);
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    assert_eq!(job.items[0].status, IngestStatus::Done);
    assert!(job.items[0].track_id.is_some());
    assert!(!temp_dir.exists());
    assert_eq!(track_count(&app).await, 1);
}

fn m4a_ytdlp_script() -> &'static str {
    r#"#!/usr/bin/env bash
set -euo pipefail
dir="$(dirname "$0")"
out=""
dump=0
while [ $# -gt 0 ]; do
  case "$1" in
    -o|--output) out="$2"; shift 2 ;;
    -J|--dump-json) dump=1; shift ;;
    *) shift ;;
  esac
done
if [ "$dump" = "1" ]; then
  echo '{"id":"fake-m4a","title":"Dawn","duration":2,"artist":"The Testers","album":"Second Wind","release_date":"2025"}'
  exit 0
fi
if [ -n "$out" ]; then
  out="${out//%(ext)s/m4a}"
  mkdir -p "$(dirname "$out")"
  cp "$dir/sample.m4a" "$out"
fi
"#
}

fn resumable_album_script() -> String {
    let album = json!({
        "kind": "album",
        "sourceId": "MPREb_fake",
        "title": "First Light",
        "artists": ["The Testers"],
        "year": 2024,
        "thumbnailUrl": null,
        "tracks": [
            {"sourceId": "song-1", "title": "Track 1", "artists": ["The Testers"], "durationMs": 2000, "trackNumber": 1},
            {"sourceId": "song-2", "title": "Track 2", "artists": ["The Testers"], "durationMs": 2000, "trackNumber": 2}
        ]
    });
    format!(
        "#!/usr/bin/env bash\nset -euo pipefail\nif [ \"${{1:-}}\" = \"album\" ]; then\n  echo '{album}'\nelse\n  echo '[]'\nfi\n"
    )
}

fn resumable_ytdlp_script() -> &'static str {
    r#"#!/usr/bin/env bash
set -euo pipefail
dir="$(dirname "$0")"
out=""
dump=0
update=0
for arg in "$@"; do last="$arg"; done
while [ $# -gt 0 ]; do
  case "$1" in
    -o|--output) out="$2"; shift 2 ;;
    -J|--dump-json) dump=1; shift ;;
    -U) update=1; shift ;;
    *) shift ;;
  esac
done
if [ "$dump" = "1" ]; then
  echo '{"id":"fake-song","title":"Morning","duration":2,"artist":"The Testers","album":"First Light"}'
  exit 0
fi
if [ "$update" = "1" ]; then
  exit 0
fi
echo "$last" >> "$dir/download.log"
if [[ "$last" == *"song-2"* ]] && [ -f "$dir/fail" ]; then
  echo "network error" >&2
  exit 1
fi
out="${out//%(ext)s/opus}"
mkdir -p "$(dirname "$out")"
cp "$dir/sample.opus" "$out"
"#
}

#[tokio::test]
async fn interrupted_album_resumes_without_redownloading_finished_tracks() {
    let fake = FakeEnv::start().await;
    fake.write_script("ytm-search", &resumable_album_script());
    fake.write_script("yt-dlp", resumable_ytdlp_script());
    std::fs::write(fake.path("fail"), "").expect("fail marker");
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Album,
            source_id: "MPREb_fake".to_owned(),
            tracks: None,
        },
        None,
        None,
    )
    .await;
    let failed = wait_job(&client, &app, job.id, 30).await;
    assert_eq!(failed.status, IngestStatus::Failed);
    assert_eq!(failed.items.len(), 2);
    assert_eq!(count_lines(&fake.path("download.log")), 4);
    std::fs::remove_file(fake.path("fail")).expect("remove fail marker");
    let response = client
        .post(app.url(&format!("/api/v1/ingest/jobs/{}/retry", job.id)))
        .json(&json!({"force": false}))
        .send()
        .await
        .expect("retry");
    assert_eq!(response.status(), StatusCode::OK);
    let done = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(done.status, IngestStatus::Done, "{:?}", done.error);
    let failed_ids: Vec<Id> = failed.items.iter().map(|item| item.id).collect();
    let done_ids: Vec<Id> = done.items.iter().map(|item| item.id).collect();
    assert_eq!(done_ids, failed_ids);
    let log = std::fs::read_to_string(fake.path("download.log")).expect("download log");
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 5, "{log}");
    assert_eq!(
        lines.iter().filter(|line| line.contains("song-1")).count(),
        1
    );
    assert_eq!(
        lines.iter().filter(|line| line.contains("song-2")).count(),
        4
    );
    assert!(
        done.items
            .iter()
            .all(|item| item.status != IngestStatus::Queued)
    );
}

#[tokio::test]
async fn downloaded_song_uses_youtube_music_cover() {
    let fake = FakeEnv::start().await;
    let thumbnail_url = format!("{}/release/fake", fake.fakes.cover_art);
    fake.write_script(
        "ytm-search",
        &format!(
            "#!/usr/bin/env bash\necho '{{\"title\":\"Morning\",\"artists\":[\"The Testers\"],\"thumbnailUrl\":\"{thumbnail_url}\"}}'\n"
        ),
    );
    let mb_server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"recordings": []})))
        .mount(&mb_server)
        .await;
    let mut clients = fake.clients();
    clients.musicbrainz_url = mb_server.uri();
    let app = IngestApp::spawn(clients).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(&client, &app, fake_song(), None, None).await;
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    let covers: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM artwork WHERE width = 1 AND height = 1 AND mime = 'image/png'",
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("artwork count");
    assert_eq!(covers, 1);
}

#[tokio::test]
async fn thumbnail_that_is_no_image_stays_out_of_the_file() {
    use lofty::file::TaggedFileExt;

    let fake = FakeEnv::start().await;
    let internal = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path_regex("^/secret$"))
        .respond_with(ResponseTemplate::new(200).set_body_string("internal-secret"))
        .expect(1)
        .mount(&internal)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"recordings": []})))
        .mount(&internal)
        .await;
    fake.write_script(
        "ytm-search",
        &format!(
            "#!/usr/bin/env bash\necho '{{\"title\":\"Morning\",\"artists\":[\"The Testers\"],\"thumbnailUrl\":\"{}/secret\"}}'\n",
            internal.uri()
        ),
    );
    let mut clients = fake.clients();
    clients.musicbrainz_url = internal.uri();
    let app = IngestApp::spawn(clients).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(&client, &app, fake_song(), None, None).await;
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    let path: String = sqlx::query_scalar("SELECT path FROM tracks")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("path");
    let file = app.state.paths.music.join(path);
    let tags = lofty::read_from_path(file).expect("tags");
    assert!(tags.tags().iter().all(|tag| tag.pictures().is_empty()));
}

#[tokio::test]
async fn aac_download_keeps_m4a_format() {
    let fake = FakeEnv::start().await;
    fake.write_script("yt-dlp", m4a_ytdlp_script());
    std::fs::copy(
        common::fixture("The Testers/Second Wind (2025)/1-01 - Dawn.m4a"),
        fake.path("sample.m4a"),
    )
    .expect("copy m4a fixture");
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Song,
            source_id: "fake-m4a".to_owned(),
            tracks: None,
        },
        None,
        None,
    )
    .await;
    let job = wait_job(&client, &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    let (format, path): (String, String) = sqlx::query_as("SELECT format, path FROM tracks")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("m4a track");
    assert_eq!(format, "m4a");
    assert!(
        std::path::Path::new(&path)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("m4a")),
        "{path}"
    );
    assert!(app.state.config.music_dir.join(path).exists());
}

#[tokio::test]
async fn fakes_serve_recorded_responses() {
    let fakes = common::fakes::Fakes::start().await;
    assert_eq!(fakes.server_count(), 3);
    let musicbrainz = reqwest::get(format!(
        "{}/ws/2/recording?query=morning",
        fakes.musicbrainz
    ))
    .await
    .expect("musicbrainz");
    assert!(musicbrainz.text().await.expect("body").contains("Morning"));
    let lyrics = reqwest::get(format!("{}/api/get?artist_name=The+Testers", fakes.lrclib))
        .await
        .expect("lrclib");
    assert!(lyrics.text().await.expect("body").contains("syncedLyrics"));
    let cover = reqwest::get(format!("{}/release/2d3e4f5a", fakes.cover_art))
        .await
        .expect("cover art");
    assert_eq!(
        cover
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
        Some("image/png")
    );
    let fingerprint = fakes
        .command("fpcalc")
        .arg("sample.opus")
        .output()
        .expect("fpcalc");
    assert!(String::from_utf8_lossy(&fingerprint.stdout).contains("FAKEFINGERPRINT"));
}

#[tokio::test]
#[ignore = "live YouTube Music download"]
async fn live_download_creative_commons_track() {
    let source_id = std::env::var("MUKKE_LIVE_YTM_ID").unwrap_or_else(|_| "K4DyBUG242c".to_owned());
    let app = IngestApp::spawn(ClientConfig::default()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let job = create_job(
        &client,
        &app,
        IngestSource::Ytmusic {
            kind: IngestKind::Song,
            source_id,
            tracks: None,
        },
        None,
        None,
    )
    .await;
    let job = wait_job(&client, &app, job.id, 300).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);
    let track_id = job.items[0].track_id.expect("live track id");
    let (path, format, has_lyrics, rg_track_gain): (String, String, i64, Option<f64>) =
        sqlx::query_as("SELECT path, format, has_lyrics, rg_track_gain FROM tracks WHERE id = ?")
            .bind(track_id)
            .fetch_one(&app.state.db.reader)
            .await
            .expect("live track row");
    assert!(format == "opus" || format == "m4a", "{format}");
    assert!(has_lyrics != 0);
    assert!(rg_track_gain.is_some());
    let final_path = app.state.config.music_dir.join(&path);
    assert!(final_path.exists());
    let probed = mukke_server::library::probe::probe(&final_path).expect("probe live track");
    assert_ne!(probed.title.trim().len(), 0);
    assert_ne!(probed.artists.len(), 0);
    let lyrics_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM lyrics WHERE track_id = ?")
        .bind(track_id)
        .fetch_one(&app.state.db.reader)
        .await
        .expect("live lyrics");
    assert_eq!(lyrics_count, 1);
}

const SOUNDCLOUD_YTDLP: &str = r#"#!/usr/bin/env bash
set -euo pipefail
dir="$(dirname "$0")"
out=""
for last; do :; done
while [ $# -gt 0 ]; do
  case "$1" in
    -o|--output) out="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ -n "$out" ]; then
  case "$last" in
    *preview*|*gone*) echo "ERROR: Requested format is not available" >&2; exit 1 ;;
  esac
  mkdir -p "$(dirname "$out")"
  cp "$dir/sample.opus" "${out//%(ext)s/opus}"
  exit 0
fi
case "$last" in
  https://soundcloud.com/secret/likes) echo "ERROR: HTTP Error 404: Not Found" >&2; exit 1 ;;
  https://soundcloud.com/fan/likes)
    echo '{"id":"9","url":"https://soundcloud.com/x/sets/mix","title":"A set"}'
    echo '{"ie_key":"Soundcloud","id":"3","url":"https://soundcloud.com/label/open","title":"Noah - Blue"}'
    echo '{"ie_key":"Soundcloud","id":"2","url":"https://soundcloud.com/label/preview","title":"Morning"}'
    echo '{"ie_key":"Soundcloud","id":"1","url":"https://soundcloud.com/label/gone","title":"Gone"}' ;;
  *open) echo '{"extractor_key":"Soundcloud","id":"3","title":"Noah - Blue","uploader":"Label","duration":2}' ;;
  *preview) echo '{"extractor_key":"Soundcloud","id":"2","title":"Morning","uploader":"Label","artist":"The Testers","duration":2}' ;;
  *gone) echo '{"extractor_key":"Soundcloud","id":"1","title":"Gone","uploader":"Label","duration":2}' ;;
  *) echo '{"id":"fake-song","title":"Morning","artist":"The Testers","duration":2}' ;;
esac
"#;

#[tokio::test]
async fn soundcloud_likes_are_imported_and_liked() {
    let env = FakeEnv::start().await;
    env.write_script("yt-dlp", SOUNDCLOUD_YTDLP);
    let mut clients = env.clients();
    let musicbrainz = no_matches().await;
    clients.musicbrainz_url = musicbrainz.uri();
    let app = IngestApp::spawn(clients).await;
    let (user_id, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);

    let secret = client
        .put(app.url("/api/v1/soundcloud"))
        .json(&json!({ "profile": "secret" }))
        .send()
        .await
        .expect("connect");
    assert_eq!(secret.status(), StatusCode::BAD_REQUEST);

    let connected: SoundcloudSync = client
        .put(app.url("/api/v1/soundcloud"))
        .json(&json!({ "profile": "https://soundcloud.com/Fan/likes" }))
        .send()
        .await
        .expect("connect")
        .json()
        .await
        .expect("status");
    assert_eq!(connected.profile.as_deref(), Some("fan"));
    assert_eq!(connected.waiting + connected.imported, 3);

    let started = Instant::now();
    let done = loop {
        let status: SoundcloudSync = client
            .get(app.url("/api/v1/soundcloud"))
            .send()
            .await
            .expect("status")
            .json()
            .await
            .expect("status");
        if status.waiting == 0 {
            break status;
        }
        assert!(started.elapsed() < Duration::from_secs(40), "{status:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(done.imported, 2);
    assert_eq!(done.failed.len(), 1);
    assert_eq!(done.failed[0].title, "Gone");

    let liked: Vec<(String, String)> = sqlx::query_as(
        "SELECT t.title, a.name FROM likes l
         JOIN tracks t ON t.id = l.item_id
         JOIN track_artists ta ON ta.track_id = t.id
         JOIN artists a ON a.id = ta.artist_id
         WHERE l.user_id = ? ORDER BY l.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(&app.state.db.reader)
    .await
    .expect("likes");
    assert_eq!(
        liked,
        [
            ("Blue".to_owned(), "Noah".to_owned()),
            ("Morning".to_owned(), "The Testers".to_owned())
        ]
    );
    let jobs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ingest_jobs")
        .fetch_one(&app.state.db.reader)
        .await
        .expect("jobs");
    assert_eq!(jobs, 0);
}

async fn no_matches() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path_regex("^/ws/2/.*"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "recordings": [] })))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn upload_text_fields_are_small() {
    let app = common::TestApp::spawn().await;
    let (_, token) = app.create_user(UserRole::User).await;
    let form = reqwest::multipart::Form::new().text("force", "a".repeat(2048));
    let response = app
        .client(&token)
        .post(app.url("/api/v1/ingest/uploads"))
        .multipart(form)
        .send()
        .await
        .expect("upload");
    assert_eq!(response.status(), 413);
}

#[tokio::test]
async fn only_links_to_supported_sites_are_imported() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn(fake.clients()).await;
    let (_user, token) = app.create_user(UserRole::User).await;
    for url in [
        "--version",
        "http://analyser:8000",
        "http://127.0.0.1:8000?x.bandcamp.com/track/1",
    ] {
        let response = app
            .client(&token)
            .post(app.url("/api/v1/ingest/jobs"))
            .json(&json!({ "source": IngestSource::Url { url: url.to_owned() } }))
            .send()
            .await
            .expect("create job");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{url}");
    }
}

#[tokio::test]
async fn soundcloud_share_links_are_expanded_within_supported_sites() {
    let fake = FakeEnv::start().await;
    fake.write_script(
        "yt-dlp",
        r#"#!/usr/bin/env bash
echo "${!#}" >> "$(dirname "$0")/links.log"
exit 1
"#,
    );
    let shares = wiremock::MockServer::start().await;
    for (path, target) in [
        ("/song", "https://soundcloud.com/label/open"),
        ("/internal", "http://127.0.0.1:8000/a.mp3"),
    ] {
        wiremock::Mock::given(wiremock::matchers::path(path))
            .respond_with(wiremock::ResponseTemplate::new(302).insert_header("location", target))
            .mount(&shares)
            .await;
    }
    let app = IngestApp::spawn(ClientConfig {
        soundcloud_share_url: shares.uri(),
        ..fake.clients()
    })
    .await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    for path in ["song", "internal"] {
        let source = IngestSource::Url {
            url: format!("https://on.soundcloud.com/{path}"),
        };
        let job = create_job(&client, &app, source, None, None).await;
        wait_job(&client, &app, job.id, 60).await;
    }
    let requested = std::fs::read_to_string(fake.path("links.log")).expect("links");
    assert_eq!(requested, "https://soundcloud.com/label/open\n");
}

async fn upload(app: &IngestApp, token: &str, bytes: Vec<u8>) -> reqwest::Response {
    let file = reqwest::multipart::Part::bytes(bytes).file_name("song.mp3");
    app.client(token)
        .post(app.url("/api/v1/ingest/uploads"))
        .multipart(reqwest::multipart::Form::new().part("files[]", file))
        .send()
        .await
        .expect("upload")
}

#[tokio::test]
async fn storage_quota_limits_users_but_not_admins() {
    const GB: i64 = 1024 * 1024 * 1024;
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn_with(fake.clients(), |config| Config {
        user_quota_gb: 1,
        ..config
    })
    .await;
    let morning = std::fs::read(common::fixture(
        "The Testers/First Light (2024)/01 - Morning.mp3",
    ))
    .expect("fixture");
    let (user, user_token) = app.create_user(UserRole::User).await;
    let (admin, admin_token) = app.create_user(UserRole::Admin).await;

    let first = upload(&app, &user_token, morning.clone()).await;
    assert_eq!(first.status(), StatusCode::OK);
    let job: IngestJob = first.json().await.expect("job");
    let job = wait_job(&app.client(&user_token), &app, job.id, 60).await;
    assert_eq!(job.status, IngestStatus::Done, "{:?}", job.error);

    for (owner, token, expected, files) in [
        (user, &user_token, StatusCode::CONFLICT, 0),
        (admin, &admin_token, StatusCode::OK, 1),
    ] {
        sqlx::query("UPDATE tracks SET added_by = ?, size = ?")
            .bind(owner)
            .bind(GB - 1000)
            .execute(&mut *app.state.db.writer.lock().await)
            .await
            .expect("fill storage");
        let response = upload(&app, token, morning.clone()).await;
        assert_eq!(response.status(), expected);
        let kept = std::fs::read_dir(app.state.paths.ingest())
            .expect("ingest dir")
            .count();
        assert!(kept <= files, "a rejected upload stays on disk");
    }
}

#[tokio::test]
async fn a_full_quota_stops_downloads() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn_with(fake.clients(), |config| Config {
        user_quota_gb: 0,
        ..config
    })
    .await;
    let (user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    let source = IngestSource::Url {
        url: "https://youtu.be/abc".to_owned(),
    };
    let rejected = client
        .post(app.url("/api/v1/ingest/jobs"))
        .json(&json!({ "source": source }))
        .send()
        .await
        .expect("create job");
    assert_eq!(rejected.status(), StatusCode::CONFLICT);

    let id = Id::new();
    insert_queued_jobs(&app, user, &source, &[id]).await;
    let job = wait_job(&client, &app, id, 60).await;
    assert_eq!(job.status, IngestStatus::Failed);
    assert_eq!(job.error.as_deref(), Some("Your 0 GB of storage are full"));
}

#[tokio::test]
async fn imports_stop_before_the_disk_is_full() {
    let fake = FakeEnv::start().await;
    let app = IngestApp::spawn_with(fake.clients(), |config| Config {
        min_free_disk_gb: u64::MAX,
        ..config
    })
    .await;
    let (_admin, token) = app.create_user(UserRole::Admin).await;
    let response = upload(&app, &token, vec![0; 16]).await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn unfinished_imports_are_limited() {
    let fake = FakeEnv::start().await;
    fake.write_script("yt-dlp", "#!/usr/bin/env bash\nexec sleep 30\n");
    let app = IngestApp::spawn(fake.clients()).await;
    let (user, token) = app.create_user(UserRole::User).await;
    let source = IngestSource::Url {
        url: "https://youtu.be/abc".to_owned(),
    };
    let ids: Vec<Id> = (0..99).map(|_| Id::new()).collect();
    insert_queued_jobs(&app, user, &source, &ids).await;
    for expected in [StatusCode::OK, StatusCode::CONFLICT] {
        let response = app
            .client(&token)
            .post(app.url("/api/v1/ingest/jobs"))
            .json(&json!({ "source": source }))
            .send()
            .await
            .expect("create job");
        assert_eq!(response.status(), expected);
    }
}

async fn insert_queued_jobs(app: &IngestApp, user: Id, source: &IngestSource, ids: &[Id]) {
    let source = serde_json::to_string(source).expect("source");
    let mut writer = app.state.db.writer.lock().await;
    let mut tx = writer.begin().await.expect("begin");
    for id in ids {
        sqlx::query(
            "INSERT INTO ingest_jobs (id, user_id, source, status, title, created_at, updated_at)
             VALUES (?, ?, ?, 'queued', 'Song', 0, 0)",
        )
        .bind(id)
        .bind(user)
        .bind(&source)
        .execute(&mut *tx)
        .await
        .expect("insert job");
    }
    tx.commit().await.expect("commit");
}
