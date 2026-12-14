use crate::common;

use common::TestApp;
use mukke_api::entities::UserRole;

#[tokio::test]
async fn mock_mode_fills_stub_routes() {
    let app = TestApp::spawn_mock().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let response = app
        .client(&token)
        .get(app.url("/api/v1/sync?since=0"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let anonymous = reqwest::get(app.url("/api/v1/sync?since=0")).await.unwrap();
    assert_eq!(anonymous.status(), 401);
}
