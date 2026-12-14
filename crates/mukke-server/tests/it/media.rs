use crate::common;

#[tokio::test]
async fn app_starts() {
    let app = common::TestApp::spawn().await;
    let response = reqwest::get(app.url("/api/v1/healthz"))
        .await
        .expect("request");
    assert_eq!(response.status(), 501);
}
