use std::time::{Duration, Instant};

use crate::common;

use futures_util::{SinkExt, StreamExt};
use mukke_api::Id;
use mukke_api::entities::{DeviceClient, UserRole};
use mukke_api::realtime::{ClientMessage, RepeatMode, ServerMessage};
use mukke_server::ops;
use sqlx::Connection;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

#[tokio::test]
async fn health_version_metrics_and_api_404() {
    let app = common::TestApp::spawn().await;
    let health = reqwest::get(app.url("/api/v1/healthz"))
        .await
        .expect("health");
    assert_eq!(health.status(), 200);
    assert_eq!(health.text().await.expect("health body"), "ok");

    let version: serde_json::Value = reqwest::get(app.url("/api/v1/version"))
        .await
        .expect("version")
        .json()
        .await
        .expect("version json");
    assert_ne!(version["version"].as_str().unwrap_or_default(), "");
    assert_ne!(version["commit"].as_str().unwrap_or_default(), "");
    assert_ne!(
        version["eternalCoreVersion"].as_str().unwrap_or_default(),
        ""
    );

    let metrics = reqwest::get(app.url("/api/v1/metrics"))
        .await
        .expect("metrics");
    assert_eq!(metrics.status(), 200);
    assert!(
        metrics
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/plain"))
    );
    let body = metrics.text().await.expect("metrics body");
    for sample in [
        "mukke_http_requests_total{route=\"/api/v1/healthz\",method=\"GET\",status=\"200\"} 1",
        "mukke_http_request_duration_seconds_bucket",
        "mukke_database_write_wait_seconds_bucket",
        "mukke_open_sockets{client=\"web\"} 0",
        "mukke_listeners{client=\"web\"} 0",
        "mukke_plays_total{completed=\"true\"} 0",
        "mukke_library_tracks 0",
        "mukke_ingest_jobs{status=\"queued\"} 0",
        "mukke_soundcloud_likes{status=\"waiting\"} 0",
        "mukke_scan_duration_seconds_count{scope=\"library\"} 1",
        "mukke_scan_errors 0",
        "mukke_cache_bytes{cache=\"transcode\"} 0",
        "mukke_disk_free_bytes{volume=\"music\"}",
        "mukke_database_bytes",
        "mukke_build_info",
        "process_resident_memory_bytes",
    ] {
        assert!(body.contains(sample), "missing {sample} in:\n{body}");
    }

    let proxied = reqwest::Client::new()
        .get(app.url("/api/v1/metrics"))
        .header("x-forwarded-for", "198.51.100.7")
        .send()
        .await
        .expect("proxied metrics");
    assert_eq!(proxied.status(), 403);

    let missing = reqwest::get(app.url("/api/v1/does-not-exist"))
        .await
        .expect("404 response");
    assert_eq!(missing.status(), 404);
    assert!(
        missing
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("application/json"))
    );
    let error: serde_json::Value = missing.json().await.expect("404 json");
    assert_eq!(error["error"]["code"], "not_found");
}

#[tokio::test]
async fn metrics_group_unknown_methods() {
    let app = common::TestApp::spawn().await;
    let method = reqwest::Method::from_bytes(b"MADEUP").expect("method");
    reqwest::Client::new()
        .request(method, app.url("/api/v1/healthz"))
        .send()
        .await
        .expect("response");
    let body = common::metrics(&app.base_url).await;
    assert!(body.contains("method=\"other\",status=\"405\""), "{body}");
    assert!(!body.contains("MADEUP"));
}

#[tokio::test]
async fn backup_passes_integrity_check() {
    let app = common::TestApp::spawn().await;
    let _ = app.create_user(UserRole::Admin).await;
    ops::backup_now(&app.state).await.expect("backup");
    let backup = app.state.paths.backup().join("mukke.db");
    assert!(backup.exists());
    assert!(!app.state.paths.backup().join("mukke.db.tmp").exists());
    assert!(
        common::metrics(&app.base_url)
            .await
            .contains("mukke_last_backup_timestamp_seconds")
    );
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&backup)
        .read_only(true);
    let mut connection = sqlx::SqliteConnection::connect_with(&options)
        .await
        .expect("open backup");
    let result: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&mut connection)
        .await
        .expect("integrity check");
    assert_eq!(result, "ok");
    if let Ok(output) = std::process::Command::new("sqlite3")
        .arg(&backup)
        .arg("PRAGMA integrity_check;")
        .output()
    {
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "ok");
    }
}

#[cfg(feature = "embed-web")]
#[tokio::test]
async fn embedded_web_app_serves_spa_and_assets() {
    let app = common::TestApp::spawn().await;
    let response = reqwest::get(app.url("/albums/0190f1f0-0000-7000-8000-000000000000"))
        .await
        .expect("spa response");
    assert_eq!(response.status(), 200);
    let headers = response.headers().clone();
    assert_eq!(
        headers
            .get("cache-control")
            .and_then(|value| value.to_str().ok()),
        Some("no-cache")
    );
    assert_eq!(
        headers
            .get("x-content-type-options")
            .and_then(|value| value.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        headers
            .get("referrer-policy")
            .and_then(|value| value.to_str().ok()),
        Some("same-origin")
    );
    let csp = headers
        .get("content-security-policy")
        .and_then(|value| value.to_str().ok())
        .expect("csp");
    assert!(csp.contains("script-src 'self' 'wasm-unsafe-eval';"));
    assert!(csp.contains("font-src 'self' data:;"));
    assert!(csp.contains("img-src 'self' data: blob: https://*.googleusercontent.com"));
    assert!(csp.contains("media-src 'self' blob:;"));
    assert!(csp.contains("style-src 'self' 'unsafe-inline';"));
    let html = response.text().await.expect("spa html");
    assert!(
        html.contains("<div id=\"root\">"),
        "unexpected html: {html}"
    );
    let asset_start = html.find("src=\"/assets/").expect("hashed asset") + "src=\"".len();
    let rest = &html[asset_start..];
    let asset_end = rest.find('"').expect("asset path end");
    let asset_path = &rest[..asset_end];
    let asset = reqwest::get(app.url(asset_path))
        .await
        .expect("asset response");
    assert_eq!(asset.status(), 200);
    assert_eq!(
        asset
            .headers()
            .get("cache-control")
            .and_then(|value| value.to_str().ok()),
        Some("public, max-age=31536000, immutable")
    );
    let theme = reqwest::get(app.url("/theme.js"))
        .await
        .expect("theme response");
    assert_eq!(theme.status(), 200);
    assert!(
        theme
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/javascript"))
    );
}

#[tokio::test]
async fn shutdown_persists_session_and_closes_socket() {
    let app = common::TestApp::spawn().await;
    let (user, token) = app.create_user(UserRole::User).await;
    let device_id = Id::new();
    let url = format!("{}/api/v1/ws", app.base_url.replacen("http://", "ws://", 1));
    let mut request = url.into_client_request().expect("ws request");
    request.headers_mut().insert(
        "Authorization",
        format!("Bearer {token}").parse().expect("auth header"),
    );
    let (mut stream, _) = tokio_tungstenite::connect_async(request)
        .await
        .expect("ws connect");
    let hello = serde_json::to_string(&ClientMessage::Hello {
        device_id,
        client: DeviceClient::Web,
        can_play: true,
    })
    .expect("hello");
    stream
        .send(WsMessage::Text(hello.into()))
        .await
        .expect("send hello");
    let set_mode = serde_json::to_string(&ClientMessage::SetMode {
        shuffle: None,
        repeat: Some(RepeatMode::All),
        eternal: None,
    })
    .expect("set mode");
    stream
        .send(WsMessage::Text(set_mode.into()))
        .await
        .expect("send set mode");
    let mut saw_session = false;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        let frame = tokio::time::timeout(
            deadline.saturating_duration_since(Instant::now()),
            stream.next(),
        )
        .await
        .expect("frame timeout")
        .expect("socket closed early")
        .expect("frame");
        if let WsMessage::Text(text) = frame
            && let Ok(ServerMessage::Session { session }) = serde_json::from_str(text.as_str())
            && session.repeat == RepeatMode::All
        {
            saw_session = true;
            break;
        }
    }
    assert!(saw_session, "did not receive session update");
    let started = Instant::now();
    ops::shutdown(&app.state).await;
    assert!(started.elapsed() < Duration::from_secs(5));
    let closed = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match stream.next().await {
                None | Some(Ok(WsMessage::Close(_)) | Err(_)) => return true,
                Some(Ok(_)) => {}
            }
        }
    })
    .await;
    assert_eq!(closed, Ok(true));
    let state: Option<String> =
        sqlx::query_scalar("SELECT state FROM playback_sessions WHERE user_id = ?")
            .bind(user.id)
            .fetch_optional(&app.state.db.reader)
            .await
            .expect("load session");
    let state = state.expect("persisted session");
    assert!(state.contains("\"repeat\":\"all\""), "session: {state}");
}
