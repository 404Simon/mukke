use std::time::Duration;

use mukke_api::discover::Suggestions;
use mukke_api::entities::UserRole;
use mukke_server::config::Config;
use mukke_server::ingest::{ClientConfig, configure_clients_for_test};
use reqwest::StatusCode;
use serde_json::json;
use wiremock::matchers::{method, path, path_regex, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use crate::common::fakes::Fakes;
use crate::common::{TestApp, copy_fixture};
use crate::similar::{analysed, fake_analyser, place, track};

const BREAKS_ANALYSER: i16 = 32_000;

const RADIO: &str = r#"#!/usr/bin/env bash
set -euo pipefail
song() { echo "{\"kind\":\"song\",\"sourceId\":\"$1\",\"title\":\"$2\",\"artists\":[\"$3\"],\"album\":null,\"year\":null,\"durationMs\":200000,\"trackCount\":null,\"thumbnailUrl\":null}"; }
case "$1" in
  songs) echo "[$(song seed Morning 'The Testers'),$(song listeners 'Found by listeners' Crowd)]" ;;
  radio) echo "[$(song close 'Close call' Newcomer),$(song far 'Far out' Stranger),$(song owned Noon 'The Testers'),$(song mute 'No preview' Silent),$(song broken 'Too much' Breaker)]" ;;
esac
"#;

fn deezer(uri: &str, request: &Request) -> ResponseTemplate {
    let query = request.url.query_pairs().find(|(name, _)| name == "q");
    let query = query.expect("query").1.into_owned();
    let songs = [
        ("Close Call", "Newcomer", "close"),
        ("Far Out", "Stranger", "far"),
        ("Found by listeners", "Crowd", "close"),
        ("Too much", "Breaker", "broken"),
    ];
    let found: Vec<_> = songs
        .into_iter()
        .filter(|(title, ..)| query.contains(&title.to_lowercase()))
        .map(|(title, artist, sound)| {
            json!({ "title": title, "artist": { "name": artist }, "preview": format!("{uri}/{sound}") })
        })
        .collect();
    ResponseTemplate::new(200).set_body_json(json!({ "data": found }))
}

fn tone(level: i16) -> Vec<u8> {
    let samples = vec![level; 48_000];
    let size = u32::try_from(size_of_val(samples.as_slice())).expect("size");
    let mut wav = Vec::from(*b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(24_000_u32.to_le_bytes());
    wav.extend(48_000_u32.to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    wav
}

async fn catalogs() -> MockServer {
    let server = MockServer::start().await;
    let uri = server.uri();
    Mock::given(method("GET"))
        .and(path("/search"))
        .respond_with(move |request: &Request| deezer(&uri, request))
        .mount(&server)
        .await;
    for (sound, level) in [
        ("close", 8_000),
        ("far", -8_000),
        ("broken", BREAKS_ANALYSER),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/{sound}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(tone(level)))
            .mount(&server)
            .await;
    }
    Mock::given(method("GET"))
        .and(path_regex("^/2.0/$"))
        .and(query_param("api_key", "secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "similartracks": { "track": [{ "name": "Found by listeners", "artist": { "name": "Crowd" } }] }
        })))
        .mount(&server)
        .await;
    server
}

async fn wait_for(client: &reqwest::Client, app: &TestApp) -> Suggestions {
    for _ in 0..600 {
        let found: Suggestions = client
            .get(app.url("/api/v1/suggestions"))
            .send()
            .await
            .expect("suggestions")
            .json()
            .await
            .expect("suggestions");
        if !found.working {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("discovery never finished");
}

#[tokio::test]
async fn new_music_is_suggested_only_when_it_sounds_close() {
    let (analyser, catalogs, fakes) = (
        fake_analyser().await,
        catalogs().await,
        Fakes::start().await,
    );
    Mock::given(method("POST"))
        .and(path("/embed"))
        .and(|request: &Request| request.body.starts_with(&BREAKS_ANALYSER.to_le_bytes()))
        .respond_with(ResponseTemplate::new(500))
        .with_priority(1)
        .expect(1..)
        .mount(&analyser)
        .await;
    fakes.write_script("ytm-search", RADIO);
    let app = TestApp::spawn_with(false, |config| {
        let clients = ClientConfig {
            deezer_url: catalogs.uri(),
            lastfm_url: catalogs.uri(),
            bin_dir: Some(fakes.bin_dir().to_path_buf()),
            ..ClientConfig::default()
        };
        configure_clients_for_test(&config.data_dir, clients);
        for title in ["01 - Morning.mp3", "02 - Noon.flac"] {
            let song = format!("The Testers/First Light (2024)/{title}");
            copy_fixture(&song, &config.music_dir.join(&song));
        }
        Config {
            analyser_url: Some(analyser.uri()),
            lastfm_api_key: Some("secret".to_owned()),
            ..config
        }
    })
    .await;
    let (_, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    while analysed(&app, &client).await < 2 {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let liked = track(&app, "Morning").await;
    place(&app, liked, [1.0, 0.0]).await;
    client
        .put(app.url(&format!("/api/v1/likes/track/{liked}")))
        .send()
        .await
        .expect("like");
    refresh(&client, &app).await;

    let found = wait_for(&client, &app).await;
    let mut titles: Vec<&str> = found.items.iter().map(|song| song.title.as_str()).collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Close call", "Found by listeners"]);
    assert!(found.items.iter().all(|song| song.because == liked));

    let preview = client
        .get(app.url(&format!(
            "/api/v1/suggestions/{}/preview",
            found.items[0].id
        )))
        .send()
        .await
        .expect("preview");
    assert_eq!(preview.status(), StatusCode::OK);
    assert_eq!(preview.bytes().await.expect("audio").len(), tone(0).len());

    answer(client.post(app.url(&format!("/api/v1/suggestions/{}/add", found.items[0].id)))).await;
    answer(client.delete(app.url(&format!("/api/v1/suggestions/{}", found.items[1].id)))).await;
    refresh(&client, &app).await;
    assert_eq!(wait_for(&client, &app).await.items.len(), 0);
}

async fn refresh(client: &reqwest::Client, app: &TestApp) {
    answer(client.post(app.url("/api/v1/suggestions/refresh"))).await;
}

async fn answer(request: reqwest::RequestBuilder) {
    let status = request.send().await.expect("answer").status();
    assert!(status.is_success(), "{status}");
}
