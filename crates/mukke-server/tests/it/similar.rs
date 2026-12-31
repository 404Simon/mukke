use std::time::Duration;

use mukke_api::Id;
use mukke_api::entities::UserRole;
use mukke_api::similar::{SimilarityStatus, TrackIds};
use mukke_server::config::Config;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use crate::common::{TestApp, copy_fixture};

const WINDOW_BYTES: usize = 24_000 * 10 * 2;

fn listen(request: &Request) -> ResponseTemplate {
    let windows = request.body.len() / WINDOW_BYTES;
    assert_eq!(request.body.len() % WINDOW_BYTES, 0);
    let low = request.body[1] >= 0x80;
    let mut window = vec![0.0_f32; 512];
    window[usize::from(low)] = 1.0;
    let vectors: Vec<u8> = std::iter::repeat_n(window, windows)
        .flatten()
        .flat_map(f32::to_le_bytes)
        .collect();
    ResponseTemplate::new(200)
        .insert_header("x-model", "fake")
        .set_body_bytes(vectors)
}

pub async fn fake_analyser() -> MockServer {
    let analyser = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/health"))
        .respond_with(ResponseTemplate::new(200).insert_header("x-model", "fake"))
        .mount(&analyser)
        .await;
    Mock::given(method("POST"))
        .and(path("/embed"))
        .respond_with(listen)
        .mount(&analyser)
        .await;
    analyser
}

#[tokio::test]
async fn tracks_are_analysed_and_answer_similarity() {
    let analyser = fake_analyser().await;
    let app = TestApp::spawn_with(false, |config| Config {
        analyser_url: Some(analyser.uri()),
        ..config
    })
    .await;
    for title in ["01 - Morning.mp3", "02 - Noon.flac", "03 - Evening.opus"] {
        let song = format!("The Testers/First Light (2024)/{title}");
        copy_fixture(&song, &app.state.paths.music.join(&song));
    }
    let (_, admin) = app.create_user(UserRole::Admin).await;
    app.client(&admin)
        .post(app.url("/api/v1/admin/scan"))
        .send()
        .await
        .expect("scan");
    let guest = app.client(&app.create_guest().await);
    tokio::time::timeout(Duration::from_secs(30), async {
        while analysed(&app, &guest).await < 3 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("every track is analysed");

    let (seed, near, far) = (
        track(&app, "Morning").await,
        track(&app, "Noon").await,
        track(&app, "Evening").await,
    );
    place(&app, seed, [1.0, 0.0]).await;
    place(&app, near, [1.0, 0.2]).await;
    place(&app, far, [0.0, 1.0]).await;
    let similar: TrackIds = guest
        .get(app.url(&format!("/api/v1/tracks/{seed}/similar")))
        .send()
        .await
        .expect("similar")
        .json()
        .await
        .expect("track ids");
    assert_eq!(similar.track_ids, [near]);
    let radio: TrackIds = guest
        .post(app.url("/api/v1/radio"))
        .json(&json!({ "seeds": [seed], "exclude": [near] }))
        .send()
        .await
        .expect("radio")
        .json()
        .await
        .expect("track ids");
    assert_eq!(radio.track_ids, []);
    let mut seeds = vec![seed];
    seeds.resize(51, far);
    let long: TrackIds = guest
        .post(app.url("/api/v1/radio"))
        .json(&json!({ "seeds": seeds, "exclude": [] }))
        .send()
        .await
        .expect("radio")
        .json()
        .await
        .expect("track ids");
    assert_eq!(long.track_ids, [], "only the last 50 seeds count");
}

pub async fn analysed(app: &TestApp, client: &reqwest::Client) -> i64 {
    let status: SimilarityStatus = client
        .get(app.url("/api/v1/similarity"))
        .send()
        .await
        .expect("similarity")
        .json()
        .await
        .expect("status");
    status.analysed
}

pub async fn track(app: &TestApp, title: &str) -> Id {
    sqlx::query_scalar("SELECT id FROM tracks WHERE title = ?")
        .bind(title)
        .fetch_one(&app.state.db.reader)
        .await
        .expect("track")
}

pub async fn place(app: &TestApp, id: Id, position: [f32; 2]) {
    let mut vector = [0.0_f32; 512];
    vector[..2].copy_from_slice(&position);
    let bytes: Vec<u8> = vector.into_iter().flat_map(f32::to_le_bytes).collect();
    let mut writer = app.state.db.writer.lock().await;
    sqlx::query("UPDATE track_embeddings SET vector = ? WHERE track_id = ?")
        .bind(bytes)
        .bind(id)
        .execute(&mut *writer)
        .await
        .expect("vector");
    sqlx::query("UPDATE tracks SET duration_ms = 200000 WHERE id = ?")
        .bind(id)
        .execute(&mut *writer)
        .await
        .expect("duration");
}
