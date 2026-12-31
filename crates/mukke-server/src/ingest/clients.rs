use std::collections::HashMap;
use std::ffi::OsString;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use std::sync::{Mutex as StdMutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use mukke_api::ingest::IngestSearchResult;
use serde::Deserialize;
use tokio::io::AsyncReadExt;
use tokio::sync::Mutex;
use tokio::time::sleep;

use crate::ops::metrics::observe;

use super::cancel::Cancel;
use super::sites::{EXTRACTORS, SiteUrl};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Clone, Debug)]
pub struct ClientConfig {
    pub musicbrainz_url: String,
    pub cover_art_url: String,
    pub lrclib_url: String,
    pub deezer_url: String,
    pub soundcloud_share_url: String,
    pub bin_dir: Option<PathBuf>,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            musicbrainz_url: "https://musicbrainz.org".to_owned(),
            cover_art_url: "https://coverartarchive.org".to_owned(),
            lrclib_url: "https://lrclib.net".to_owned(),
            deezer_url: "https://api.deezer.com".to_owned(),
            soundcloud_share_url: "https://on.soundcloud.com".to_owned(),
            bin_dir: None,
        }
    }
}

impl ClientConfig {
    fn from_env() -> Self {
        let mut config = Self::default();
        if let Ok(value) = std::env::var("MUKKE_MUSICBRAINZ_URL")
            && !value.is_empty()
        {
            config.musicbrainz_url = value;
        }
        if let Ok(value) = std::env::var("MUKKE_COVER_ART_URL")
            && !value.is_empty()
        {
            config.cover_art_url = value;
        }
        if let Ok(value) = std::env::var("MUKKE_LRCLIB_URL")
            && !value.is_empty()
        {
            config.lrclib_url = value;
        }
        if let Ok(value) = std::env::var("MUKKE_FAKE_BIN_DIR")
            && !value.is_empty()
        {
            config.bin_dir = Some(PathBuf::from(value));
        }
        config
    }
}

static TEST_CONFIGS: OnceLock<StdMutex<HashMap<PathBuf, ClientConfig>>> = OnceLock::new();

pub fn configure_clients_for_test(data_dir: &Path, config: ClientConfig) {
    let map = TEST_CONFIGS.get_or_init(|| StdMutex::new(HashMap::new()));
    map.lock()
        .expect("client config lock")
        .insert(data_dir.to_path_buf(), config);
}

fn take_config(data_dir: &Path) -> ClientConfig {
    let map = TEST_CONFIGS.get_or_init(|| StdMutex::new(HashMap::new()));
    let configured = map.lock().expect("client config lock").remove(data_dir);
    configured.unwrap_or_else(ClientConfig::from_env)
}

#[derive(Clone, Debug)]
pub struct YtMusicAlbumTrack {
    pub source_id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub duration_ms: Option<i64>,
    pub track_number: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct YtMusicAlbum {
    pub title: String,
    pub artists: Vec<String>,
    pub year: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub tracks: Vec<YtMusicAlbumTrack>,
}

#[derive(Clone, Debug)]
pub struct LyricsQuery {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct LyricsResult {
    pub body: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct FingerprintInfo {
    pub duration: i64,
    pub fingerprint: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MbArtist {
    pub id: Option<String>,
    pub name: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MbArtistCredit {
    pub name: Option<String>,
    pub artist: Option<MbArtist>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MbTrackRecording {
    pub id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MbTrack {
    pub number: Option<String>,
    pub title: Option<String>,
    pub recording: Option<MbTrackRecording>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MbMedium {
    #[serde(rename = "track-count")]
    pub track_count: Option<i64>,
    #[serde(default, alias = "tracks")]
    pub track: Vec<MbTrack>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MbReleaseGroup {
    #[serde(rename = "primary-type")]
    pub primary_type: Option<String>,
    #[serde(rename = "secondary-types", default)]
    pub secondary_types: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MbRelease {
    pub id: Option<String>,
    pub title: Option<String>,
    pub date: Option<String>,
    pub status: Option<String>,
    #[serde(rename = "release-group")]
    pub release_group: Option<MbReleaseGroup>,
    #[serde(default)]
    pub media: Vec<MbMedium>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MbRecording {
    pub id: Option<String>,
    pub title: Option<String>,
    pub length: Option<i64>,
    pub score: Option<i64>,
    #[serde(rename = "artist-credit", default)]
    pub artist_credit: Vec<MbArtistCredit>,
    #[serde(default)]
    pub releases: Vec<MbRelease>,
}

#[derive(Deserialize)]
struct MbSearchResponse {
    #[serde(default)]
    recordings: Vec<MbRecording>,
}

#[derive(Deserialize)]
struct YtMusicAlbumPayload {
    title: String,
    #[serde(default)]
    artists: Vec<String>,
    year: Option<i64>,
    #[serde(rename = "thumbnailUrl")]
    thumbnail_url: Option<String>,
    #[serde(default)]
    tracks: Vec<YtMusicAlbumTrackPayload>,
}

#[derive(Deserialize)]
struct YtMusicAlbumTrackPayload {
    #[serde(rename = "sourceId")]
    source_id: String,
    title: String,
    #[serde(default)]
    artists: Vec<String>,
    #[serde(rename = "durationMs")]
    duration_ms: Option<i64>,
    #[serde(rename = "trackNumber")]
    track_number: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct YtMusicSong {
    pub artists: Vec<String>,
    pub thumbnail_url: Option<String>,
}

pub trait YtMusic: Send + Sync {
    fn search_songs<'a>(
        &'a self,
        query: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<Vec<IngestSearchResult>>>;
    fn search_albums<'a>(
        &'a self,
        query: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<Vec<IngestSearchResult>>>;
    fn album<'a>(
        &'a self,
        browse_id: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<YtMusicAlbum>>;
    fn song<'a>(
        &'a self,
        video_id: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<YtMusicSong>>;
    fn radio<'a>(
        &'a self,
        video_id: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<Vec<IngestSearchResult>>>;
}

#[derive(Deserialize)]
struct YtMusicSongPayload {
    #[serde(default)]
    artists: Vec<String>,
    #[serde(rename = "thumbnailUrl")]
    thumbnail_url: Option<String>,
}

pub trait YtDlp: Send + Sync {
    fn dump<'a>(
        &'a self,
        url: &'a SiteUrl,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<String>>;
    fn list<'a>(
        &'a self,
        url: &'a SiteUrl,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<String>>;
    fn download<'a>(
        &'a self,
        url: &'a SiteUrl,
        template: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<()>>;
    fn update<'a>(&'a self, cancel: &'a Cancel) -> BoxFuture<'a, anyhow::Result<()>>;
}

pub trait MusicBrainz: Send + Sync {
    fn search_recordings<'a>(
        &'a self,
        query: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<Vec<MbRecording>>>;
}

pub trait CoverArtArchive: Send + Sync {
    fn fetch_front<'a>(
        &'a self,
        release_mbid: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<Option<Vec<u8>>>>;
}

pub trait Lrclib: Send + Sync {
    fn fetch<'a>(
        &'a self,
        query: &'a LyricsQuery,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<Option<LyricsResult>>>;
}

const MAX_DOWNLOAD_SIZE: &str = "2G";
const CATALOG_TIMEOUT: Duration = Duration::from_secs(20);

pub struct Catalogs {
    http: reqwest::Client,
    deezer_url: String,
}

#[derive(Deserialize)]
struct DeezerSearch {
    #[serde(default)]
    data: Vec<DeezerTrack>,
}

#[derive(Deserialize)]
pub struct DeezerTrack {
    pub title: String,
    pub artist: DeezerArtist,
    pub preview: String,
}

#[derive(Deserialize)]
pub struct DeezerArtist {
    pub name: String,
}

impl Catalogs {
    pub async fn previews(&self, artist: &str, title: &str) -> anyhow::Result<Vec<DeezerTrack>> {
        observe("deezer", &Cancel::new(), async {
            let query = format!("{artist} {title}");
            let found: DeezerSearch = self
                .http
                .get(format!("{}/search", self.deezer_url))
                .query(&[("q", query.as_str()), ("limit", "5")])
                .timeout(CATALOG_TIMEOUT)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            Ok(found.data)
        })
        .await
    }

    pub async fn preview_audio(&self, url: &str) -> anyhow::Result<Vec<u8>> {
        let request = self.http.get(url).timeout(CATALOG_TIMEOUT);
        let response = request.send().await?.error_for_status()?;
        Ok(response.bytes().await?.to_vec())
    }
}

pub struct SoundcloudShares {
    http: reqwest::Client,
    base_url: String,
}

impl SoundcloudShares {
    pub async fn expand(&self, link: SiteUrl, cancel: &Cancel) -> anyhow::Result<SiteUrl> {
        let Some(path) = link.soundcloud_share_path() else {
            return Ok(link);
        };
        let request = self.http.get(format!("{}{path}", self.base_url)).send();
        let response = tokio::select! {
            biased;
            () = cancel.cancelled() => bail!("cancelled"),
            response = request => response.context("soundcloud share link")?,
        };
        let target = response
            .headers()
            .get(reqwest::header::LOCATION)
            .context("This SoundCloud link does not exist")?;
        SiteUrl::parse(target.to_str()?)
    }
}

pub trait RsGain: Send + Sync {
    fn scan<'a>(
        &'a self,
        files: &'a [PathBuf],
        album: bool,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<String>>;
}

#[allow(dead_code)]
pub trait Fpcalc: Send + Sync {
    fn fingerprint<'a>(
        &'a self,
        path: &'a Path,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<FingerprintInfo>>;
}

#[derive(Clone)]
pub struct Clients {
    pub ytmusic: std::sync::Arc<dyn YtMusic>,
    pub ytdlp: std::sync::Arc<dyn YtDlp>,
    pub musicbrainz: std::sync::Arc<dyn MusicBrainz>,
    pub cover_art: std::sync::Arc<dyn CoverArtArchive>,
    pub lrclib: std::sync::Arc<dyn Lrclib>,
    pub catalogs: std::sync::Arc<Catalogs>,
    pub soundcloud_shares: std::sync::Arc<SoundcloudShares>,
    pub rsgain: std::sync::Arc<dyn RsGain>,
    #[allow(dead_code)]
    pub fpcalc: std::sync::Arc<dyn Fpcalc>,
}

impl Clients {
    pub fn new(data_dir: &Path) -> Self {
        let config = take_config(data_dir);
        let http = reqwest::Client::builder().build().expect("http client");
        let program = |name: &str| {
            config
                .bin_dir
                .as_ref()
                .map_or_else(|| PathBuf::from(name), |dir| dir.join(name))
        };
        Self {
            ytmusic: std::sync::Arc::new(CliYtMusic {
                program: program("ytm-search"),
            }),
            ytdlp: std::sync::Arc::new(CliYtDlp {
                program: program("yt-dlp"),
            }),
            musicbrainz: std::sync::Arc::new(HttpMusicBrainz {
                base_url: config.musicbrainz_url.trim_end_matches('/').to_owned(),
                client: http.clone(),
                last_request: Mutex::new(None),
            }),
            cover_art: std::sync::Arc::new(HttpCoverArt {
                base_url: config.cover_art_url.trim_end_matches('/').to_owned(),
                client: http.clone(),
            }),
            lrclib: std::sync::Arc::new(HttpLrclib {
                base_url: config.lrclib_url.trim_end_matches('/').to_owned(),
                client: http.clone(),
            }),
            catalogs: std::sync::Arc::new(Catalogs {
                http,
                deezer_url: config.deezer_url,
            }),
            soundcloud_shares: std::sync::Arc::new(SoundcloudShares {
                http: reqwest::Client::builder()
                    .redirect(reqwest::redirect::Policy::none())
                    .timeout(CATALOG_TIMEOUT)
                    .build()
                    .expect("http client"),
                base_url: config.soundcloud_share_url,
            }),
            rsgain: std::sync::Arc::new(CliRsGain {
                program: program("rsgain"),
            }),
            fpcalc: std::sync::Arc::new(CliFpcalc {
                program: program("fpcalc"),
            }),
        }
    }
}

struct CliYtMusic {
    program: PathBuf,
}

impl YtMusic for CliYtMusic {
    fn search_songs<'a>(
        &'a self,
        query: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<Vec<IngestSearchResult>>> {
        Box::pin(async move {
            let output = run_cli(
                &self.program,
                &[OsString::from("songs"), OsString::from(query)],
                &Cancel::new(),
            )
            .await?;
            let results: Vec<IngestSearchResult> = serde_json::from_str(output.stdout.trim())
                .context("parse ytm-search songs output")?;
            Ok(results)
        })
    }

    fn search_albums<'a>(
        &'a self,
        query: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<Vec<IngestSearchResult>>> {
        Box::pin(async move {
            let output = run_cli(
                &self.program,
                &[OsString::from("albums"), OsString::from(query)],
                &Cancel::new(),
            )
            .await?;
            let results: Vec<IngestSearchResult> = serde_json::from_str(output.stdout.trim())
                .context("parse ytm-search albums output")?;
            Ok(results)
        })
    }

    fn album<'a>(
        &'a self,
        browse_id: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<YtMusicAlbum>> {
        Box::pin(async move {
            let output = run_cli(
                &self.program,
                &[OsString::from("album"), OsString::from(browse_id)],
                cancel,
            )
            .await?;
            let payload: YtMusicAlbumPayload = serde_json::from_str(output.stdout.trim())
                .context("parse ytm-search album output")?;
            Ok(YtMusicAlbum {
                title: payload.title,
                artists: payload.artists,
                year: payload.year,
                thumbnail_url: payload.thumbnail_url,
                tracks: payload
                    .tracks
                    .into_iter()
                    .map(|track| YtMusicAlbumTrack {
                        source_id: track.source_id,
                        title: track.title,
                        artists: track.artists,
                        duration_ms: track.duration_ms,
                        track_number: track.track_number,
                    })
                    .collect(),
            })
        })
    }

    fn song<'a>(
        &'a self,
        video_id: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<YtMusicSong>> {
        Box::pin(async move {
            let output = run_cli(
                &self.program,
                &[OsString::from("song"), OsString::from(video_id)],
                cancel,
            )
            .await?;
            let payload: YtMusicSongPayload = serde_json::from_str(output.stdout.trim())
                .context("parse ytm-search song output")?;
            Ok(YtMusicSong {
                artists: payload.artists,
                thumbnail_url: payload.thumbnail_url,
            })
        })
    }

    fn radio<'a>(
        &'a self,
        video_id: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<Vec<IngestSearchResult>>> {
        Box::pin(async move {
            let output = run_cli(
                &self.program,
                &[OsString::from("radio"), OsString::from(video_id)],
                &Cancel::new(),
            )
            .await?;
            serde_json::from_str(output.stdout.trim()).context("parse ytm-search radio output")
        })
    }
}

struct CliYtDlp {
    program: PathBuf,
}

impl YtDlp for CliYtDlp {
    fn dump<'a>(
        &'a self,
        url: &'a SiteUrl,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<String>> {
        Box::pin(async move {
            let args = vec![
                OsString::from("--use-extractors"),
                OsString::from(EXTRACTORS),
                OsString::from("--dump-json"),
                OsString::from("--no-playlist"),
                OsString::from("--ignore-no-formats-error"),
                OsString::from("--no-warnings"),
                OsString::from("--"),
                OsString::from(url.as_str()),
            ];
            let output = run_cli(&self.program, &args, cancel).await?;
            Ok(output.stdout)
        })
    }

    fn list<'a>(
        &'a self,
        url: &'a SiteUrl,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<String>> {
        Box::pin(async move {
            let args = vec![
                OsString::from("--use-extractors"),
                OsString::from(EXTRACTORS),
                OsString::from("--dump-json"),
                OsString::from("--flat-playlist"),
                OsString::from("--no-warnings"),
                OsString::from("--"),
                OsString::from(url.as_str()),
            ];
            let output = run_cli(&self.program, &args, cancel).await?;
            Ok(output.stdout)
        })
    }

    fn download<'a>(
        &'a self,
        url: &'a SiteUrl,
        template: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            let args = vec![
                OsString::from("--use-extractors"),
                OsString::from(EXTRACTORS),
                OsString::from("--max-filesize"),
                OsString::from(MAX_DOWNLOAD_SIZE),
                OsString::from("-f"),
                OsString::from("bestaudio[format_id!*=preview]"),
                OsString::from("--no-playlist"),
                OsString::from("--no-progress"),
                OsString::from("--continue"),
                OsString::from("-o"),
                OsString::from(template),
                OsString::from("--"),
                OsString::from(url.as_str()),
            ];
            run_cli(&self.program, &args, cancel).await?;
            Ok(())
        })
    }

    fn update<'a>(&'a self, cancel: &'a Cancel) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(async move {
            run_cli(&self.program, &[OsString::from("-U")], cancel).await?;
            Ok(())
        })
    }
}

struct HttpMusicBrainz {
    base_url: String,
    client: reqwest::Client,
    last_request: Mutex<Option<Instant>>,
}

impl MusicBrainz for HttpMusicBrainz {
    fn search_recordings<'a>(
        &'a self,
        query: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<Vec<MbRecording>>> {
        Box::pin(async move {
            let mut last_request = self.last_request.lock().await;
            if let Some(last) = *last_request {
                let next = last + Duration::from_secs(1);
                let now = Instant::now();
                if next > now {
                    tokio::select! {
                        biased;
                        () = cancel.cancelled() => bail!("cancelled"),
                        () = sleep(next - now) => {}
                    }
                }
            }
            *last_request = Some(Instant::now());
            drop(last_request);
            observe("musicbrainz", cancel, async {
                let url = format!("{}/ws/2/recording", self.base_url);
                let user_agent = format!("mukke/{}", env!("CARGO_PKG_VERSION"));
                let request = self
                    .client
                    .get(url)
                    .query(&[("query", query), ("fmt", "json"), ("limit", "5")])
                    .header(reqwest::header::USER_AGENT, user_agent)
                    .send();
                let response = tokio::select! {
                    biased;
                    () = cancel.cancelled() => bail!("cancelled"),
                    response = request => response.context("musicbrainz request")?,
                };
                if !response.status().is_success() {
                    bail!("musicbrainz status {}", response.status());
                }
                let body = tokio::select! {
                    biased;
                    () = cancel.cancelled() => bail!("cancelled"),
                    body = response.bytes() => body.context("musicbrainz body")?,
                };
                let parsed: MbSearchResponse =
                    serde_json::from_slice(&body).context("parse musicbrainz")?;
                Ok(parsed.recordings)
            })
            .await
        })
    }
}

struct HttpCoverArt {
    base_url: String,
    client: reqwest::Client,
}

impl CoverArtArchive for HttpCoverArt {
    fn fetch_front<'a>(
        &'a self,
        release_mbid: &'a str,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<Option<Vec<u8>>>> {
        Box::pin(async move {
            observe("coverartarchive", cancel, async {
                let url = format!("{}/release/{release_mbid}/front-1200", self.base_url);
                let request = self.client.get(url).send();
                let response = tokio::select! {
                    biased;
                    () = cancel.cancelled() => bail!("cancelled"),
                    response = request => response.context("cover art request")?,
                };
                if response.status() == reqwest::StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                if !response.status().is_success() {
                    bail!("cover art status {}", response.status());
                }
                let bytes = tokio::select! {
                    biased;
                    () = cancel.cancelled() => bail!("cancelled"),
                    bytes = response.bytes() => bytes.context("cover art body")?,
                };
                Ok(Some(bytes.to_vec()))
            })
            .await
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibPayload {
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
}

struct HttpLrclib {
    base_url: String,
    client: reqwest::Client,
}

fn lyrics_from_payload(payload: &LrclibPayload) -> Option<LyricsResult> {
    let body = payload
        .synced_lyrics
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            payload
                .plain_lyrics
                .as_deref()
                .filter(|value| !value.trim().is_empty())
        })?;
    Some(LyricsResult {
        body: body.to_owned(),
    })
}

impl HttpLrclib {
    async fn request_json(
        &self,
        path: &str,
        params: &[(&str, String)],
        cancel: &Cancel,
    ) -> anyhow::Result<Option<serde_json::Value>> {
        observe("lrclib", cancel, async {
            let request = self
                .client
                .get(format!("{}{path}", self.base_url))
                .query(params)
                .header(
                    reqwest::header::USER_AGENT,
                    format!("mukke/{}", env!("CARGO_PKG_VERSION")),
                )
                .send();
            let response = tokio::select! {
                biased;
                () = cancel.cancelled() => bail!("cancelled"),
                response = request => response.context("lrclib request")?,
            };
            if response.status() == reqwest::StatusCode::NOT_FOUND {
                return Ok(None);
            }
            if !response.status().is_success() {
                bail!("lrclib status {}", response.status());
            }
            let body = tokio::select! {
                biased;
                () = cancel.cancelled() => bail!("cancelled"),
                body = response.bytes() => body.context("lrclib body")?,
            };
            Ok(Some(serde_json::from_slice(&body).context("parse lrclib")?))
        })
        .await
    }
}

impl Lrclib for HttpLrclib {
    fn fetch<'a>(
        &'a self,
        query: &'a LyricsQuery,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<Option<LyricsResult>>> {
        Box::pin(async move {
            let mut params = vec![
                ("artist_name", query.artist.clone()),
                ("track_name", query.title.clone()),
            ];
            if let Some(album) = query
                .album
                .as_deref()
                .filter(|value| !value.trim().is_empty())
            {
                params.push(("album_name", album.to_owned()));
            }
            if let Some(duration_ms) = query.duration_ms {
                params.push(("duration", duration_seconds(duration_ms)));
            }
            if let Some(value) = self.request_json("/api/get", &params, cancel).await?
                && let Ok(payload) = serde_json::from_value::<LrclibPayload>(value)
                && let Some(result) = lyrics_from_payload(&payload)
            {
                return Ok(Some(result));
            }
            let mut search_params = vec![
                ("track_name", query.title.clone()),
                ("artist_name", query.artist.clone()),
            ];
            if query.artist.trim().is_empty() {
                search_params.pop();
            }
            let Some(value) = self
                .request_json("/api/search", &search_params, cancel)
                .await?
            else {
                return Ok(None);
            };
            let items = match value {
                serde_json::Value::Array(items) => items,
                other => vec![other],
            };
            for item in items {
                let Ok(payload) = serde_json::from_value::<LrclibPayload>(item) else {
                    continue;
                };
                if let Some(result) = lyrics_from_payload(&payload) {
                    return Ok(Some(result));
                }
            }
            Ok(None)
        })
    }
}

struct CliRsGain {
    program: PathBuf,
}

impl RsGain for CliRsGain {
    fn scan<'a>(
        &'a self,
        files: &'a [PathBuf],
        album: bool,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<String>> {
        Box::pin(async move {
            let mut args = vec![
                OsString::from("custom"),
                OsString::from("-s"),
                OsString::from("i"),
            ];
            if album {
                args.push(OsString::from("-a"));
            }
            args.extend(files.iter().map(|path| path.as_os_str().to_owned()));
            let output = run_cli(&self.program, &args, cancel).await?;
            Ok(output.stdout)
        })
    }
}

#[allow(dead_code)]
struct CliFpcalc {
    program: PathBuf,
}

impl Fpcalc for CliFpcalc {
    fn fingerprint<'a>(
        &'a self,
        path: &'a Path,
        cancel: &'a Cancel,
    ) -> BoxFuture<'a, anyhow::Result<FingerprintInfo>> {
        Box::pin(async move {
            let args = vec![OsString::from("-json"), path.as_os_str().to_owned()];
            let output = run_cli(&self.program, &args, cancel).await?;
            let parsed: FingerprintPayload =
                serde_json::from_str(output.stdout.trim()).context("parse fpcalc output")?;
            Ok(FingerprintInfo {
                duration: parsed.duration,
                fingerprint: parsed.fingerprint,
            })
        })
    }
}

#[allow(dead_code)]
#[derive(Deserialize)]
struct FingerprintPayload {
    #[serde(default)]
    duration: i64,
    #[serde(default)]
    fingerprint: String,
}

pub(super) struct CliOutput {
    pub(super) stdout: String,
}

pub(super) async fn run_cli(
    program: &Path,
    args: &[OsString],
    cancel: &Cancel,
) -> anyhow::Result<CliOutput> {
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    observe(&name, cancel, run_program(program, args, cancel)).await
}

async fn run_program(
    program: &Path,
    args: &[OsString],
    cancel: &Cancel,
) -> anyhow::Result<CliOutput> {
    if cancel.is_cancelled() {
        bail!("cancelled");
    }
    let mut command = tokio::process::Command::new(program);
    command
        .env_remove("LD_LIBRARY_PATH")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    {
        command.process_group(0);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("spawn {}", program.display()))?;
    let pid = child.id();
    let mut stdout_pipe = child.stdout.take().expect("stdout pipe");
    let mut stderr_pipe = child.stderr.take().expect("stderr pipe");
    let stdout_task = tokio::spawn(async move {
        let mut text = String::new();
        let _ = stdout_pipe.read_to_string(&mut text).await;
        text
    });
    let stderr_task = tokio::spawn(async move {
        let mut text = String::new();
        let _ = stderr_pipe.read_to_string(&mut text).await;
        text
    });
    let status = tokio::select! {
        biased;
        () = cancel.cancelled() => {
            kill_process_group(pid);
            let _ = child.kill().await;
            let _ = child.wait().await;
            bail!("cancelled");
        }
        status = child.wait() => status.with_context(|| format!("wait {}", program.display()))?,
    };
    let stdout = stdout_task.await.unwrap_or_default();
    let stderr = stderr_task.await.unwrap_or_default();
    if !status.success() {
        bail!(
            "{} failed ({}): {}",
            program.display(),
            status,
            stderr.trim()
        );
    }
    Ok(CliOutput { stdout })
}

fn kill_process_group(pid: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = pid {
        let _ = std::process::Command::new("kill")
            .args(["-KILL", &format!("-{pid}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(unix))]
    let _ = pid;
}

fn duration_seconds(duration_ms: i64) -> String {
    let sign = if duration_ms < 0 { "-" } else { "" };
    let abs = duration_ms.abs();
    format!("{sign}{}.{:03}", abs / 1000, abs % 1000)
}
