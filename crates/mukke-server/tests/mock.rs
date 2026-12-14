mod common;

use common::TestApp;

#[tokio::test]
async fn mock_mode_answers_without_login() {
    let app = TestApp::spawn_mock().await;
    let id = mukke_api::Id::new();
    for path in ["/api/v1/sync?since=0", &format!("/api/v1/tracks/{id}")] {
        let response = reqwest::get(app.url(path)).await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
    }
}
