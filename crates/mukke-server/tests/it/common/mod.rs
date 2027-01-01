#![expect(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mukke_api::Id;
use mukke_api::entities::{DeviceClient, User, UserRole};
use mukke_server::app::{self, AppState, Paths};
use mukke_server::auth::extract::{issue_token, token_hash};
use mukke_server::bus::Bus;
use mukke_server::config::Config;
use mukke_server::db::Db;
use mukke_server::ops;
use mukke_server::time::now_ms;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use sqlx::Connection;
use tempfile::TempDir;

pub mod fakes;

pub async fn metrics(state: &AppState) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind metrics");
    let address = listener.local_addr().expect("metrics address");
    let server =
        tokio::spawn(axum::serve(listener, ops::metrics_router(state.clone())).into_future());
    let response = reqwest::get(format!("http://{address}/metrics"))
        .await
        .expect("metrics");
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()["content-type"],
        "text/plain; version=0.0.4; charset=utf-8"
    );
    let body = response.text().await.expect("metrics body");
    server.abort();
    body
}

pub async fn expect_metrics(state: &AppState, samples: &[&str]) {
    let body = metrics(state).await;
    for sample in samples {
        assert!(
            body.lines().any(|line| line == *sample),
            "missing {sample} in:\n{body}"
        );
    }
}

pub struct TestApp {
    pub base_url: String,
    pub state: AppState,
    dir: TempDir,
    handle: tokio::task::JoinHandle<()>,
}

impl TestApp {
    pub async fn spawn() -> Self {
        Self::spawn_with(false, |config| config).await
    }

    pub async fn spawn_mock() -> Self {
        Self::spawn_with(true, |config| config).await
    }

    pub async fn spawn_with(mock: bool, configure: impl FnOnce(Config) -> Config) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let config = configure(Config {
            data_dir: dir.path().join("data"),
            music_dir: dir.path().join("music"),
            cookie_secure: false,
            min_free_disk_gb: 0,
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
        app::start(&state).await.expect("start");
        while mukke_server::library::scan::status(&state).await.running {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let router = app::router(state.clone(), mock);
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
            dir,
            handle,
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    pub async fn create_user(&self, role: UserRole) -> (User, String) {
        let username = format!("user-{}", Id::new());
        let (token, hash) = issue_token();
        let user_id = Id::new();
        let device_id = Id::new();
        let now = now_ms();
        let mut writer = self.state.db.writer.lock().await;
        let mut tx = writer.begin().await.expect("begin");
        sqlx::query!(
            "INSERT INTO users (id, username, password_hash, role, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            user_id,
            username,
            "unused",
            role,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("insert user");
        sqlx::query!(
            "INSERT INTO devices (id, user_id, name, client, token_hash, created_at, last_seen_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            device_id,
            user_id,
            "test device",
            DeviceClient::Web,
            hash,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("insert device");
        tx.commit().await.expect("commit");
        (
            User {
                id: user_id,
                username,
                role,
            },
            token,
        )
    }

    pub async fn create_guest(&self) -> String {
        let (admin, _) = self.create_user(UserRole::Admin).await;
        let pin_id = Id::new();
        let device_id = Id::new();
        let (token, hash) = issue_token();
        let pin_lookup = token_hash(&Id::new().to_string());
        let now = now_ms();
        let mut writer = self.state.db.writer.lock().await;
        let mut tx = writer.begin().await.expect("begin");
        sqlx::query!(
            "INSERT INTO guest_pins (id, label, pin_hash, pin_lookup, created_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            pin_id,
            "test guest",
            "unused",
            pin_lookup,
            admin.id,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("insert pin");
        sqlx::query!(
            "INSERT INTO devices (id, guest_pin_id, name, client, token_hash, created_at, last_seen_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            device_id,
            pin_id,
            "guest device",
            DeviceClient::Web,
            hash,
            now,
            now
        )
        .execute(&mut *tx)
        .await
        .expect("insert guest device");
        tx.commit().await.expect("commit");
        token
    }

    #[expect(clippy::unused_self)]
    pub fn client(&self, token: &str) -> reqwest::Client {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, bearer(token));
        headers.insert("x-mukke", HeaderValue::from_static("1"));
        reqwest::Client::builder()
            .default_headers(headers)
            .build()
            .expect("client")
    }

    pub fn cookie_headers(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            reqwest::header::COOKIE,
            HeaderValue::from_str(&format!("mukke_session={token}")).expect("cookie"),
        );
        headers
    }

    pub fn directory(&self) -> &Path {
        self.dir.path()
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

pub fn bearer(token: &str) -> HeaderValue {
    HeaderValue::from_str(&format!("Bearer {token}")).expect("token header")
}

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

pub fn copy_fixture(name: &str, destination: &Path) -> PathBuf {
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).expect("fixture parent");
    }
    std::fs::copy(fixture(name), destination).expect("copy fixture");
    destination.to_path_buf()
}
