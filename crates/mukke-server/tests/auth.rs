mod common;

use common::TestApp;
use mukke_api::Id;
use mukke_api::entities::UserRole;

fn authorized(status: reqwest::StatusCode) -> bool {
    status != 401 && status != 403
}

fn track_url(app: &TestApp) -> String {
    app.url(&format!("/api/v1/tracks/{}", Id::new()))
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
