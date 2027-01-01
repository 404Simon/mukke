use crate::common;

use std::sync::Arc;
use std::time::Duration;

use argon2::Argon2;
use argon2::password_hash::PasswordHasher;
use common::TestApp;
use mukke_api::Id;
use mukke_api::entities::UserRole;
use mukke_server::app::{AppState, Paths};
use mukke_server::bus::{Bus, Event};
use mukke_server::config::Config;
use mukke_server::db::Db;
use mukke_server::time::now_ms;
use reqwest::StatusCode;
use reqwest::header::{HeaderMap, SET_COOKIE};
use serde_json::json;

fn authorized(status: reqwest::StatusCode) -> bool {
    status != 401 && status != 403
}

fn track_url(app: &TestApp) -> String {
    app.url(&format!("/api/v1/tracks/{}", Id::new()))
}

fn password_hash(password: &str) -> String {
    Argon2::default()
        .hash_password(password.as_bytes())
        .expect("hash")
        .to_string()
}

async fn seed_user(app: &TestApp, username: &str, password: &str, role: UserRole) -> Id {
    seed_user_with_hash(app, username, &password_hash(password), role).await
}

async fn seed_user_with_hash(app: &TestApp, username: &str, hash: &str, role: UserRole) -> Id {
    let id = Id::new();
    let now = now_ms();
    let mut writer = app.state.db.writer.lock().await;
    sqlx::query!(
        "INSERT INTO users (id, username, password_hash, role, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        id,
        username,
        hash,
        role,
        now,
        now
    )
    .execute(&mut *writer)
    .await
    .expect("insert user");
    id
}

async fn login(app: &TestApp, username: &str, password: &str, client: &str) -> reqwest::Response {
    reqwest::Client::new()
        .post(app.url("/api/v1/auth/login"))
        .json(&json!({
            "username": username,
            "password": password,
            "deviceName": "test device",
            "client": client
        }))
        .send()
        .await
        .expect("login request")
}

async fn login_token(app: &TestApp, username: &str, password: &str) -> String {
    let response = login(app, username, password, "desktop").await;
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.expect("body");
    body["token"].as_str().expect("token").to_owned()
}

fn cookie_token(headers: &HeaderMap) -> String {
    let cookie = headers
        .get(SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .expect("set-cookie");
    cookie
        .split(';')
        .next()
        .and_then(|pair| pair.strip_prefix("mukke_session="))
        .expect("cookie value")
        .to_owned()
}

#[tokio::test]
async fn argon2_0_5_hash_still_logs_in() {
    let app = TestApp::spawn().await;
    let hash = "$argon2id$v=19$m=19456,t=2,p=1$BwcHBwcHBwcHBwcHBwcHBw$WLRGUa13/B3MXznFse33FId4O++DaYL6ulYUMEhpRqE";
    seed_user_with_hash(&app, "veteran", hash, UserRole::User).await;
    let accepted = login(&app, "veteran", "correct horse battery", "desktop").await;
    assert_eq!(accepted.status(), 200);
    let rejected = login(&app, "veteran", "wrong horse battery", "desktop").await;
    assert_eq!(rejected.status(), 401);
}

#[tokio::test]
async fn anonymous_is_rejected() {
    let app = TestApp::spawn().await;
    let response = reqwest::get(track_url(&app)).await.expect("request");
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn guest_reads_the_library() {
    let app = TestApp::spawn().await;
    let token = app.create_guest().await;
    let response = app
        .client(&token)
        .get(track_url(&app))
        .send()
        .await
        .expect("request");
    assert!(authorized(response.status()));
}

#[tokio::test]
async fn guest_cannot_write() {
    let app = TestApp::spawn().await;
    let token = app.create_guest().await;
    let response = app
        .client(&token)
        .post(app.url("/api/v1/playlists"))
        .json(&serde_json::json!({ "name": "guests" }))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 403);
}

#[tokio::test]
async fn user_reads_and_writes() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let client = app.client(&token);
    assert!(authorized(
        client
            .get(track_url(&app))
            .send()
            .await
            .expect("request")
            .status()
    ));
    assert!(authorized(
        client
            .post(app.url("/api/v1/playlists"))
            .json(&serde_json::json!({ "name": "mine" }))
            .send()
            .await
            .expect("request")
            .status()
    ));
}

#[tokio::test]
async fn admin_only_routes() {
    let app = TestApp::spawn().await;
    let (_user, user_token) = app.create_user(UserRole::User).await;
    let user = app.client(&user_token);
    assert_eq!(
        user.get(app.url("/api/v1/admin/scan"))
            .send()
            .await
            .expect("request")
            .status(),
        403
    );
    let (admin, admin_token) = app.create_user(UserRole::Admin).await;
    let admin_client = app.client(&admin_token);
    assert_eq!(admin.role, UserRole::Admin);
    assert!(authorized(
        admin_client
            .get(app.url("/api/v1/admin/scan"))
            .send()
            .await
            .expect("request")
            .status()
    ));
}

#[tokio::test]
async fn cookie_writes_need_the_header() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let without = reqwest::Client::new()
        .post(app.url("/api/v1/playlists"))
        .headers(TestApp::cookie_headers(&token))
        .json(&serde_json::json!({ "name": "csrf" }))
        .send()
        .await
        .expect("request");
    assert_eq!(without.status(), 403);
    let with = reqwest::Client::new()
        .post(app.url("/api/v1/playlists"))
        .headers(TestApp::cookie_headers(&token))
        .header("x-mukke", "1")
        .json(&serde_json::json!({ "name": "ok" }))
        .send()
        .await
        .expect("request");
    assert!(authorized(with.status()));
}

#[tokio::test]
async fn revoked_guest_pin_logs_out() {
    let app = TestApp::spawn().await;
    let token = app.create_guest().await;
    let mut writer = app.state.db.writer.lock().await;
    let now = mukke_server::time::now_ms();
    sqlx::query!(
        "UPDATE guest_pins SET revoked_at = ? WHERE label = ?",
        now,
        "test guest"
    )
    .execute(&mut *writer)
    .await
    .expect("revoke");
    drop(writer);
    let response = app
        .client(&token)
        .get(track_url(&app))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn login_with_token_and_cookie() {
    let app = TestApp::spawn().await;
    let user_id = seed_user(&app, "alice", "correct-horse", UserRole::User).await;

    let token_response = login(&app, "alice", "correct-horse", "desktop").await;
    assert_eq!(token_response.status(), 200);
    assert!(token_response.headers().get(SET_COOKIE).is_none());
    let body: serde_json::Value = token_response.json().await.expect("body");
    assert_eq!(body["user"]["id"], user_id.to_string());
    assert_eq!(body["user"]["username"], "alice");
    assert_eq!(body["user"]["role"], "user");
    assert_eq!(body["device"]["name"], "test device");
    assert_eq!(body["device"]["client"], "desktop");
    assert_eq!(body["device"]["current"], true);
    let token = body["token"].as_str().expect("token").to_owned();
    assert!(token.starts_with("mk_"));

    let me = app
        .client(&token)
        .get(app.url("/api/v1/auth/me"))
        .send()
        .await
        .expect("me");
    assert_eq!(me.status(), 200);
    let me_body: serde_json::Value = me.json().await.expect("me body");
    assert_eq!(me_body["user"]["username"], "alice");
    assert_eq!(me_body["device"]["current"], true);

    let cookie_response = login(&app, "alice", "correct-horse", "web").await;
    assert_eq!(cookie_response.status(), 200);
    let cookie_header = cookie_response
        .headers()
        .get(SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .expect("cookie header")
        .to_owned();
    assert!(cookie_header.contains("mukke_session=mk_"));
    assert!(cookie_header.contains("Max-Age=34560000"));
    assert!(cookie_header.contains("Path=/"));
    assert!(cookie_header.contains("HttpOnly"));
    assert!(cookie_header.contains("SameSite=Lax"));
    assert!(!cookie_header.contains("Secure"));
    let cookie_headers = cookie_response.headers().clone();
    let cookie_body: serde_json::Value = cookie_response.json().await.expect("cookie body");
    assert!(cookie_body["token"].is_null());
    let cookie_token = cookie_token(&cookie_headers);

    let cookie_me = reqwest::Client::new()
        .get(app.url("/api/v1/auth/me"))
        .headers(TestApp::cookie_headers(&cookie_token))
        .send()
        .await
        .expect("cookie me");
    assert_eq!(cookie_me.status(), 200);

    let logout = reqwest::Client::new()
        .post(app.url("/api/v1/auth/logout"))
        .headers(TestApp::cookie_headers(&cookie_token))
        .header("x-mukke", "1")
        .send()
        .await
        .expect("logout");
    assert_eq!(logout.status(), 204);
    assert_eq!(
        reqwest::Client::new()
            .get(app.url("/api/v1/auth/me"))
            .headers(TestApp::cookie_headers(&cookie_token))
            .send()
            .await
            .expect("me after logout")
            .status(),
        401
    );
}

#[tokio::test]
async fn wrong_password_and_unknown_user_are_the_same() {
    let app = TestApp::spawn().await;
    seed_user(&app, "bob", "correct-horse", UserRole::User).await;
    let wrong = login(&app, "bob", "wrong-password", "desktop").await;
    let unknown = login(&app, "nobody", "wrong-password", "desktop").await;
    assert_eq!(wrong.status(), 401);
    assert_eq!(unknown.status(), 401);
    let wrong_body: serde_json::Value = wrong.json().await.expect("wrong body");
    let unknown_body: serde_json::Value = unknown.json().await.expect("unknown body");
    assert_eq!(wrong_body, unknown_body);
    assert_eq!(wrong_body["error"]["code"], "unauthorized");
}

#[tokio::test]
async fn login_rate_limit() {
    let app = TestApp::spawn().await;
    seed_user(&app, "carol", "correct-horse", UserRole::User).await;
    for _ in 0..5 {
        let response = login(&app, "carol", "bad-password", "desktop").await;
        assert_eq!(response.status(), 401);
    }
    let limited = login(&app, "carol", "correct-horse", "desktop").await;
    assert_eq!(limited.status(), 429);
    let retry_after = limited
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .expect("retry-after");
    assert!(retry_after >= 1);
    let body: serde_json::Value = limited.json().await.expect("limited body");
    assert_eq!(body["error"]["code"], "rate_limited");

    let guest = reqwest::Client::new()
        .post(app.url("/api/v1/auth/guest"))
        .json(&json!({
            "pin": "000000000000",
            "deviceName": "guest device",
            "client": "web"
        }))
        .send()
        .await
        .expect("guest login");
    assert_eq!(guest.status(), 429);
}

#[tokio::test]
async fn forged_forwarded_addresses_share_one_rate_limit() {
    let app = TestApp::spawn_with(false, |config| Config {
        trusted_proxies: vec!["127.0.0.0/8".parse().expect("proxy network")],
        ..config
    })
    .await;
    let mut statuses = Vec::new();
    for attempt in 0..6 {
        let response = reqwest::Client::new()
            .post(app.url("/api/v1/auth/login"))
            .header(
                "x-forwarded-for",
                format!("203.0.113.{attempt}, 198.51.100.7"),
            )
            .json(&json!({
                "username": "nobody",
                "password": "bad-password",
                "deviceName": "test",
                "client": "web"
            }))
            .send()
            .await
            .expect("login");
        statuses.push(response.status().as_u16());
    }
    assert_eq!(statuses, [401, 401, 401, 401, 401, 429]);
}

#[tokio::test]
async fn an_untrusted_local_proxy_is_logged_once() {
    let log = tempfile::NamedTempFile::new().expect("log file");
    let subscriber = tracing_subscriber::fmt()
        .with_writer(Arc::new(log.reopen().expect("log writer")))
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let app = TestApp::spawn().await;
    for _ in 0..2 {
        reqwest::Client::new()
            .post(app.url("/api/v1/auth/login"))
            .header("x-forwarded-for", "203.0.113.1")
            .json(&json!({
                "username": "nobody",
                "password": "bad-password",
                "deviceName": "test",
                "client": "web"
            }))
            .send()
            .await
            .expect("login");
    }
    let logged = std::fs::read_to_string(log.path()).expect("log");
    let warning = "127.0.0.1 looks like a reverse proxy but is not in MUKKE_TRUSTED_PROXIES";
    assert_eq!(logged.matches(warning).count(), 1, "{logged}");
}

#[tokio::test]
async fn guest_login_and_pin_revocation() {
    let app = TestApp::spawn().await;
    let admin_id = seed_user(&app, "admin", "admin-password", UserRole::Admin).await;
    let admin_token = login_token(&app, "admin", "admin-password").await;
    let admin = app.client(&admin_token);

    let created = admin
        .post(app.url("/api/v1/admin/guest-pins"))
        .json(&json!({ "label": "Kitchen" }))
        .send()
        .await
        .expect("create pin");
    assert_eq!(created.status(), 200);
    let created_body: serde_json::Value = created.json().await.expect("created body");
    let pin = created_body["pin"].as_str().expect("pin").to_owned();
    assert_eq!(pin.len(), 12);
    assert!(pin.chars().all(|c| c.is_ascii_digit()));
    let pin_id = created_body["id"].as_str().expect("pin id").to_owned();

    let login_response = reqwest::Client::new()
        .post(app.url("/api/v1/auth/guest"))
        .json(&json!({
            "pin": pin,
            "deviceName": "kitchen tablet",
            "client": "web"
        }))
        .send()
        .await
        .expect("guest login");
    assert_eq!(login_response.status(), 200);
    let guest_headers = login_response.headers().clone();
    let guest_body: serde_json::Value = login_response.json().await.expect("guest body");
    assert_eq!(guest_body["user"]["role"], "guest");
    assert_eq!(guest_body["user"]["username"], "Kitchen");
    assert_eq!(guest_body["device"]["client"], "web");
    let guest_device_id = guest_body["device"]["id"]
        .as_str()
        .expect("device id")
        .to_owned();
    let guest_cookie = cookie_token(&guest_headers);

    let pins = admin
        .get(app.url("/api/v1/admin/guest-pins"))
        .send()
        .await
        .expect("pins");
    assert_eq!(pins.status(), 200);
    let pins_body: serde_json::Value = pins.json().await.expect("pins body");
    assert_eq!(pins_body[0]["activeDevices"], 1);
    assert!(pins_body[0]["revokedAt"].is_null());

    let guest_me = reqwest::Client::new()
        .get(app.url("/api/v1/auth/me"))
        .headers(TestApp::cookie_headers(&guest_cookie))
        .send()
        .await
        .expect("guest me");
    assert_eq!(guest_me.status(), 200);
    let guest_me_body: serde_json::Value = guest_me.json().await.expect("guest me body");
    assert_eq!(guest_me_body["user"]["role"], "guest");

    let guest_write = reqwest::Client::new()
        .post(app.url("/api/v1/playlists"))
        .headers(TestApp::cookie_headers(&guest_cookie))
        .header("x-mukke", "1")
        .json(&json!({ "name": "nope" }))
        .send()
        .await
        .expect("guest write");
    assert_eq!(guest_write.status(), 403);

    let mut events = app.state.bus.subscribe();
    let revoke = admin
        .delete(app.url(&format!("/api/v1/admin/guest-pins/{pin_id}")))
        .send()
        .await
        .expect("revoke");
    assert_eq!(revoke.status(), 204);
    let first = tokio::time::timeout(Duration::from_secs(1), events.recv())
        .await
        .expect("event timeout")
        .expect("event");
    assert!(
        matches!(first, Event::GuestPinRevoked { pin_id: event_id } if event_id.to_string() == pin_id)
    );
    let second = tokio::time::timeout(Duration::from_secs(1), events.recv())
        .await
        .expect("event timeout")
        .expect("event");
    assert!(
        matches!(second, Event::DeviceRevoked { device_id } if device_id.to_string() == guest_device_id)
    );

    let after = reqwest::Client::new()
        .get(app.url("/api/v1/auth/me"))
        .headers(TestApp::cookie_headers(&guest_cookie))
        .send()
        .await
        .expect("guest me after revoke");
    assert_eq!(after.status(), 401);

    let pins_after = admin
        .get(app.url("/api/v1/admin/guest-pins"))
        .send()
        .await
        .expect("pins after");
    let pins_after_body: serde_json::Value = pins_after.json().await.expect("pins after body");
    assert_eq!(pins_after_body[0]["activeDevices"], 0);
    assert!(!pins_after_body[0]["revokedAt"].is_null());

    let users = admin
        .get(app.url("/api/v1/admin/users"))
        .send()
        .await
        .expect("users");
    assert_eq!(users.status(), 200);
    let users_body: serde_json::Value = users.json().await.expect("users body");
    assert!(
        users_body
            .as_array()
            .is_some_and(|items| items.len() == 1 && items[0]["id"] == admin_id.to_string())
    );
}

#[tokio::test]
async fn last_admin_cannot_be_deleted() {
    let app = TestApp::spawn().await;
    let admin_id = seed_user(&app, "admin", "admin-password", UserRole::Admin).await;
    let admin_token = login_token(&app, "admin", "admin-password").await;
    let admin = app.client(&admin_token);
    let response = admin
        .delete(app.url(&format!("/api/v1/admin/users/{admin_id}")))
        .send()
        .await
        .expect("delete admin");
    assert_eq!(response.status(), 409);
    let body: serde_json::Value = response.json().await.expect("body");
    assert_eq!(body["error"]["code"], "conflict");
    let update = admin
        .patch(app.url(&format!("/api/v1/admin/users/{admin_id}")))
        .json(&json!({ "role": "user" }))
        .send()
        .await
        .expect("demote admin");
    assert_eq!(update.status(), 409);
}

#[tokio::test]
async fn admin_manages_users_and_devices() {
    let app = TestApp::spawn().await;
    seed_user(&app, "root", "root-password", UserRole::Admin).await;
    let admin_token = login_token(&app, "root", "root-password").await;
    let admin = app.client(&admin_token);

    let created = admin
        .post(app.url("/api/v1/admin/users"))
        .json(&json!({
            "username": "dave",
            "password": "dave-password",
            "role": "user"
        }))
        .send()
        .await
        .expect("create user");
    assert_eq!(created.status(), 200);
    let created_body: serde_json::Value = created.json().await.expect("created body");
    let user_id = created_body["id"].as_str().expect("user id").to_owned();
    assert_eq!(created_body["username"], "dave");
    assert_eq!(created_body["role"], "user");

    let duplicate = admin
        .post(app.url("/api/v1/admin/users"))
        .json(&json!({
            "username": "dave",
            "password": "dave-password",
            "role": "user"
        }))
        .send()
        .await
        .expect("duplicate");
    assert_eq!(duplicate.status(), 409);

    let short = admin
        .post(app.url("/api/v1/admin/users"))
        .json(&json!({
            "username": "shorty",
            "password": "short",
            "role": "user"
        }))
        .send()
        .await
        .expect("short password");
    assert_eq!(short.status(), 400);

    let user_token = login_token(&app, "dave", "dave-password").await;
    let user_client = app.client(&user_token);
    let devices = user_client
        .get(app.url("/api/v1/auth/devices"))
        .send()
        .await
        .expect("devices");
    assert_eq!(devices.status(), 200);
    let devices_body: serde_json::Value = devices.json().await.expect("devices body");
    let first_device_id = devices_body[0]["id"]
        .as_str()
        .expect("device id")
        .to_owned();
    assert_eq!(devices_body[0]["current"], true);

    let logout = user_client
        .post(app.url("/api/v1/auth/logout"))
        .send()
        .await
        .expect("logout");
    assert_eq!(logout.status(), 204);
    assert_eq!(
        user_client
            .get(app.url("/api/v1/auth/me"))
            .send()
            .await
            .expect("me after logout")
            .status(),
        401
    );

    let user_token = login_token(&app, "dave", "dave-password").await;
    let user_client = app.client(&user_token);
    let other_token = login_token(&app, "dave", "dave-password").await;
    let other_client = app.client(&other_token);
    let devices = user_client
        .get(app.url("/api/v1/auth/devices"))
        .send()
        .await
        .expect("devices");
    let devices_body: serde_json::Value = devices.json().await.expect("devices body");
    assert_eq!(devices_body.as_array().map(Vec::len), Some(2));
    let current_device_id = devices_body
        .as_array()
        .and_then(|items| items.iter().find(|device| device["current"] == true))
        .and_then(|device| device["id"].as_str())
        .expect("current device")
        .to_owned();
    let other_device_id = devices_body
        .as_array()
        .and_then(|items| items.iter().find(|device| device["current"] == false))
        .and_then(|device| device["id"].as_str())
        .expect("other device")
        .to_owned();
    assert_ne!(first_device_id, current_device_id);
    let delete_other = user_client
        .delete(app.url(&format!("/api/v1/auth/devices/{other_device_id}")))
        .send()
        .await
        .expect("delete other device");
    assert_eq!(delete_other.status(), 204);
    assert_eq!(
        other_client
            .get(app.url("/api/v1/auth/me"))
            .send()
            .await
            .expect("other device logged out")
            .status(),
        401
    );

    let update = admin
        .patch(app.url(&format!("/api/v1/admin/users/{user_id}")))
        .json(&json!({ "role": "admin" }))
        .send()
        .await
        .expect("promote");
    assert_eq!(update.status(), 200);
    let update_body: serde_json::Value = update.json().await.expect("update body");
    assert_eq!(update_body["role"], "admin");

    let deleted = admin
        .delete(app.url(&format!("/api/v1/admin/users/{user_id}")))
        .send()
        .await
        .expect("delete dave");
    assert_eq!(deleted.status(), 204);
    assert_eq!(
        user_client
            .get(app.url("/api/v1/auth/me"))
            .send()
            .await
            .expect("deleted user logged out")
            .status(),
        401
    );
}

#[tokio::test]
async fn password_change_signs_other_devices_out() {
    let app = TestApp::spawn().await;
    seed_user(&app, "erin", "erin-password", UserRole::User).await;
    let stolen = app.client(&login_token(&app, "erin", "erin-password").await);
    let token = login_token(&app, "erin", "erin-password").await;
    let client = app.client(&token);

    let wrong_current = client
        .post(app.url("/api/v1/auth/password"))
        .json(&json!({
            "currentPassword": "not-the-password",
            "newPassword": "new-erin-password"
        }))
        .send()
        .await
        .expect("wrong current");
    assert_eq!(wrong_current.status(), 400);

    let short_new = client
        .post(app.url("/api/v1/auth/password"))
        .json(&json!({
            "currentPassword": "erin-password",
            "newPassword": "short"
        }))
        .send()
        .await
        .expect("short new");
    assert_eq!(short_new.status(), 400);

    let changed = client
        .post(app.url("/api/v1/auth/password"))
        .json(&json!({
            "currentPassword": "erin-password",
            "newPassword": "new-erin-password"
        }))
        .send()
        .await
        .expect("change password");
    assert_eq!(changed.status(), 204);
    assert_eq!(
        client
            .get(app.url("/api/v1/auth/me"))
            .send()
            .await
            .expect("old token still valid")
            .status(),
        200
    );
    assert_eq!(
        stolen
            .get(app.url("/api/v1/auth/me"))
            .send()
            .await
            .expect("other device")
            .status(),
        401
    );
    let old_login = login(&app, "erin", "erin-password", "desktop").await;
    assert_eq!(old_login.status(), 401);
    let new_login = login(&app, "erin", "new-erin-password", "desktop").await;
    assert_eq!(new_login.status(), 200);
    let devices: serde_json::Value = client
        .get(app.url("/api/v1/auth/devices"))
        .send()
        .await
        .expect("devices")
        .json()
        .await
        .expect("devices body");
    assert_eq!(devices.as_array().map(Vec::len), Some(2));
}

#[tokio::test]
async fn admin_password_reset_signs_the_user_out() {
    let app = TestApp::spawn().await;
    let user_id = seed_user(&app, "frank", "frank-password", UserRole::User).await;
    seed_user(&app, "root", "root-password", UserRole::Admin).await;
    let stolen = app.client(&login_token(&app, "frank", "frank-password").await);
    let admin = app.client(&login_token(&app, "root", "root-password").await);

    let reset = admin
        .patch(app.url(&format!("/api/v1/admin/users/{user_id}")))
        .json(&json!({ "password": "new-frank-password" }))
        .send()
        .await
        .expect("reset password");
    assert_eq!(reset.status(), 200);

    for (client, status) in [(stolen, 401), (admin, 200)] {
        let me = client
            .get(app.url("/api/v1/auth/me"))
            .send()
            .await
            .expect("me");
        assert_eq!(me.status(), status);
    }
}

#[tokio::test]
async fn bootstrap_admin_from_config() {
    let dir = tempfile::tempdir().expect("temp dir");
    let config = Config {
        data_dir: dir.path().join("data"),
        music_dir: dir.path().join("music"),
        admin_username: Some("boss".to_owned()),
        admin_password: Some("boss-password".to_owned()),
        ..Config::default()
    };
    std::fs::create_dir_all(&config.data_dir).expect("data dir");
    let paths = Paths::new(&config);
    let db = Db::connect(&paths.db()).await.expect("database");
    let state = AppState {
        config,
        db: Arc::new(db),
        bus: Bus::new(),
        paths,
    };
    mukke_server::auth::start(&state).await.expect("start");
    let users =
        sqlx::query!(r#"SELECT username AS "username!", role AS "role!: UserRole" FROM users"#)
            .fetch_all(&state.db.reader)
            .await
            .expect("users");
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].username, "boss");
    assert_eq!(users[0].role, UserRole::Admin);
}

#[tokio::test]
async fn expired_guest_devices_are_deleted() {
    let app = TestApp::spawn().await;
    let admin_id = seed_user(&app, "admin", "admin-password", UserRole::Admin).await;
    let pin_id = Id::new();
    let device_id = Id::new();
    let now = now_ms();
    let pin_lookup = vec![1u8];
    let token_hash = vec![2u8];
    let expires_at = now - 1;
    let mut writer = app.state.db.writer.lock().await;
    sqlx::query!(
        "INSERT INTO guest_pins (id, label, pin_hash, pin_lookup, created_by, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        pin_id,
        "expired",
        "unused",
        pin_lookup,
        admin_id,
        now
    )
    .execute(&mut *writer)
    .await
    .expect("pin");
    sqlx::query!(
        "INSERT INTO devices (id, guest_pin_id, name, client, token_hash, created_at, last_seen_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        device_id,
        pin_id,
        "expired device",
        "web",
        token_hash,
        now,
        now,
        expires_at
    )
    .execute(&mut *writer)
    .await
    .expect("device");
    drop(writer);
    mukke_server::auth::cleanup_expired_devices(&app.state)
        .await
        .expect("cleanup");
    let remaining = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM devices WHERE id = ?"#,
        device_id
    )
    .fetch_optional(&app.state.db.reader)
    .await
    .expect("remaining");
    assert!(remaining.is_none());
}

#[tokio::test]
async fn unused_sessions_expire() {
    const DAY_MS: i64 = 24 * 60 * 60 * 1000;
    let app = TestApp::spawn().await;
    for (idle_days, status, devices) in [(89, 200, 1), (91, 401, 0)] {
        let (user, token) = app.create_user(UserRole::User).await;
        let last_seen_at = now_ms() - idle_days * DAY_MS;
        sqlx::query("UPDATE devices SET last_seen_at = ? WHERE user_id = ?")
            .bind(last_seen_at)
            .bind(user.id)
            .execute(&mut *app.state.db.writer.lock().await)
            .await
            .expect("age session");
        let response = app
            .client(&token)
            .get(app.url("/api/v1/auth/me"))
            .send()
            .await
            .expect("me");
        assert_eq!(response.status(), status, "{idle_days} days");
        mukke_server::auth::cleanup_expired_devices(&app.state)
            .await
            .expect("cleanup");
        let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM devices WHERE user_id = ?")
            .bind(user.id)
            .fetch_one(&app.state.db.reader)
            .await
            .expect("devices");
        assert_eq!(remaining, devices, "{idle_days} days");
    }
}

#[tokio::test]
async fn missing_pin_is_unauthorized() {
    let app = TestApp::spawn().await;
    let response = reqwest::Client::new()
        .post(app.url("/api/v1/auth/guest"))
        .json(&json!({
            "pin": "123456789012",
            "deviceName": "guest device",
            "client": "desktop"
        }))
        .send()
        .await
        .expect("guest login");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn one_ipv6_network_shares_one_rate_limit() {
    let app = TestApp::spawn_with(false, |config| Config {
        trusted_proxies: vec!["127.0.0.0/8".parse().expect("proxy network")],
        ..config
    })
    .await;
    let mut statuses = Vec::new();
    for attempt in 0..6 {
        let response = reqwest::Client::new()
            .post(app.url("/api/v1/auth/login"))
            .header("x-forwarded-for", format!("2001:db8::{attempt}"))
            .json(&json!({
                "username": "nobody",
                "password": "bad-password",
                "deviceName": "test",
                "client": "web"
            }))
            .send()
            .await
            .expect("login");
        statuses.push(response.status().as_u16());
    }
    assert_eq!(statuses, [401, 401, 401, 401, 401, 429]);
}

#[tokio::test]
async fn failed_logins_elsewhere_do_not_block_a_login() {
    let app = TestApp::spawn_with(false, |config| Config {
        trusted_proxies: vec!["127.0.0.0/8".parse().expect("proxy network")],
        ..config
    })
    .await;
    seed_user(&app, "carol", "correct-horse", UserRole::User).await;
    for (network, count, password, status) in [
        ("203.0.113", 40, "bad-password", 401),
        ("198.51.100", 1, "correct-horse", 200),
    ] {
        for host in 0..count {
            let response = reqwest::Client::new()
                .post(app.url("/api/v1/auth/login"))
                .header("x-forwarded-for", format!("{network}.{host}"))
                .json(&json!({
                    "username": "carol",
                    "password": password,
                    "deviceName": "test",
                    "client": "web"
                }))
                .send()
                .await
                .expect("login");
            assert_eq!(response.status(), status);
        }
    }
}

#[tokio::test]
async fn password_change_guesses_are_limited() {
    let app = TestApp::spawn().await;
    seed_user(&app, "user", "user-password", UserRole::User).await;
    let user = app.client(&login_token(&app, "user", "user-password").await);
    let mut statuses = Vec::new();
    for _ in 0..6 {
        let response = user
            .post(app.url("/api/v1/auth/password"))
            .json(&json!({ "currentPassword": "wrong", "newPassword": "another-password" }))
            .send()
            .await
            .expect("password change");
        statuses.push(response.status().as_u16());
    }
    assert_eq!(statuses, [400, 400, 400, 400, 400, 429]);
}
