use crate::common;

#[tokio::test]
async fn app_starts() {
    let app = common::TestApp::spawn().await;
    let response = reqwest::get(app.url("/api/v1/healthz"))
        .await
        .expect("request");
    assert_eq!(response.status(), 501);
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
            .and_then(|v| v.to_str().ok()),
        Some("image/png")
    );
    let fingerprint = fakes
        .command("fpcalc")
        .arg("sample.opus")
        .output()
        .expect("fpcalc");
    assert!(String::from_utf8_lossy(&fingerprint.stdout).contains("FAKEFINGERPRINT"));
    let download = fakes
        .command("yt-dlp")
        .args(["-f", "bestaudio", "-o"])
        .arg(fakes.bin_dir().join("download.%(ext)s"))
        .arg("https://example.test/watch")
        .output()
        .expect("yt-dlp");
    assert!(download.status.success());
    assert!(fakes.bin_dir().join("download.opus").exists());
    let search = fakes
        .command("ytm-search")
        .args(["songs", "morning"])
        .output()
        .expect("ytm-search");
    assert!(String::from_utf8_lossy(&search.stdout).contains("fake-song"));
}
