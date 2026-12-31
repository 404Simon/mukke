use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use mukke_api::Id;
use mukke_api::ingest::{IngestSource, IngestStage, IngestStatus};
use serde_json::Value;
use sqlx::Connection;
use tokio::time::sleep;

use crate::app::AppState;
use crate::error::ApiError;
use crate::library;
use crate::library::layout;
use crate::library::matching;
use crate::library::probe::{self, Probed};
use crate::playlists;

use super::cancel::Cancel;
use super::clients::{LyricsQuery, LyricsResult, YtMusicAlbumTrack};
use super::musicbrainz::{self, LookupMeta};
use super::quota;
use super::runner::{IngestRuntime, publish_job};
use super::sites::SiteUrl;
use super::store::{self, ClaimedJob, ItemRecord};
use super::tag::{self, GainValues, TrackTags};

const MAX_THUMBNAIL_BYTES: usize = 10 * 1024 * 1024;

#[derive(Debug)]
pub enum JobError {
    Cancelled,
    ShuttingDown,
    Failed(String),
}

#[derive(Clone, Copy, Debug)]
enum DuplicateRef {
    Existing(Id),
    JobItem(usize),
}

#[derive(Clone, Debug)]
struct WorkItem {
    record: ItemRecord,
    source_url: Option<String>,
    file: Option<PathBuf>,
    tags: TrackTags,
    thumbnail_url: Option<String>,
    skip_match: bool,
    skip_tag_write: bool,
    cover: Option<Vec<u8>>,
    lyrics: Option<LyricsResult>,
    duplicate_ref: Option<DuplicateRef>,
    track_id: Option<Id>,
}

struct SeenItem {
    index: usize,
    hash: Vec<u8>,
    mbid: Option<String>,
    title: String,
    artists: Vec<String>,
    duration_ms: Option<i64>,
}

struct Progress<'a> {
    state: &'a AppState,
    runtime: &'a IngestRuntime,
    job_id: Id,
    user_id: Id,
}

impl Progress<'_> {
    async fn stage(&self, stage: IngestStage, fraction: f64) {
        let index = match stage {
            IngestStage::Resolve => 0.0,
            IngestStage::Download => 1.0,
            IngestStage::Match => 2.0,
            IngestStage::Tag => 3.0,
            IngestStage::Lyrics => 4.0,
            IngestStage::Replaygain => 5.0,
            IngestStage::Dedup => 6.0,
            IngestStage::Import => 7.0,
        };
        let progress = ((index + fraction.clamp(0.0, 1.0)) / 8.0).clamp(0.0, 1.0);
        if let Err(error) =
            store::set_job_progress(self.state, self.job_id, Some(stage), progress, None).await
        {
            tracing::error!(%error, "update ingest progress");
        }
        publish_job(self.state, self.runtime, self.user_id, self.job_id, false).await;
    }
}

fn check_shutdown() -> Result<(), JobError> {
    if crate::ops::shutdown_requested() {
        Err(JobError::ShuttingDown)
    } else {
        Ok(())
    }
}

fn check_cancel(cancel: &Cancel) -> Result<(), JobError> {
    if cancel.is_cancelled() {
        Err(JobError::Cancelled)
    } else {
        Ok(())
    }
}

fn map_result<T>(result: anyhow::Result<T>, cancel: &Cancel) -> Result<T, JobError> {
    result.map_err(|error| {
        if cancel.is_cancelled() {
            JobError::Cancelled
        } else {
            JobError::Failed(error.to_string())
        }
    })
}

#[allow(clippy::cast_precision_loss)]
fn ratio(done: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        done as f64 / total as f64
    }
}

#[allow(clippy::cast_possible_truncation)]
fn rounded_i64(number: f64) -> i64 {
    number.round() as i64
}

fn value_str(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn value_f64(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(|item| {
        item.as_f64()
            .or_else(|| item.as_str().and_then(|text| text.parse().ok()))
    })
}

fn value_i64(value: &Value, key: &str) -> Option<i64> {
    value_f64(value, key).map(rounded_i64)
}

fn parse_year(value: &Value) -> Option<i64> {
    if let Some(year) = value_i64(value, "year") {
        return Some(year);
    }
    let text = value_str(value, "release_date")?;
    let digits: String = text.chars().filter(char::is_ascii_digit).take(4).collect();
    (digits.len() == 4).then(|| digits.parse().ok()).flatten()
}

fn parse_artists(value: &Value) -> Vec<String> {
    let mut names = Vec::new();
    for key in ["artist", "album_artist", "uploader"] {
        if let Some(name) = value_str(value, key)
            && !names.iter().any(|existing| existing == &name)
        {
            names.push(name);
        }
        if !names.is_empty() {
            break;
        }
    }
    if names.is_empty()
        && let Some(list) = value.get("artists").and_then(Value::as_array)
    {
        for item in list {
            let name = item
                .as_str()
                .map(str::to_owned)
                .or_else(|| item.get("name").and_then(Value::as_str).map(str::to_owned));
            if let Some(name) = name.map(|name| name.trim().to_owned())
                && !name.is_empty()
                && !names.iter().any(|existing| existing == &name)
            {
                names.push(name);
            }
        }
    }
    if names.is_empty() {
        names.push("Unknown Artist".to_owned());
    }
    names
}

fn value_thumbnail(value: &Value) -> Option<String> {
    if let Some(url) = value_str(value, "thumbnail") {
        return Some(url);
    }
    value
        .get("thumbnails")
        .and_then(Value::as_array)
        .and_then(|list| list.last())
        .and_then(|item| item.get("url").and_then(Value::as_str))
        .map(str::to_owned)
}

fn parse_ytdlp_entries(
    output: &str,
    original_url: &str,
) -> anyhow::Result<(Option<String>, Vec<Value>)> {
    let mut playlist_title = None;
    let mut entries = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line).context("parse yt-dlp json")?;
        if playlist_title.is_none()
            && let Some(title) = value_str(&value, "playlist_title")
        {
            playlist_title = Some(title);
        }
        if let Some(list) = value.get("entries").and_then(Value::as_array) {
            entries.extend(list.iter().cloned());
        } else {
            entries.push(value);
        }
    }
    if entries.is_empty() {
        bail!("yt-dlp returned no entries for {original_url}");
    }
    Ok((playlist_title, entries))
}

fn entry_source_url(value: &Value, original_url: &str, multiple: bool) -> String {
    if let Some(url) = value_str(value, "webpage_url") {
        return url;
    }
    if !multiple {
        return original_url.to_owned();
    }
    if let Some(url) = value_str(value, "url").filter(|url| url.starts_with("http")) {
        return url;
    }
    if let Some(id) = value_str(value, "id") {
        return format!("https://www.youtube.com/watch?v={id}");
    }
    original_url.to_owned()
}

fn entry_to_item(
    value: &Value,
    original_url: &str,
    playlist_title: Option<&str>,
    index: usize,
    multiple: bool,
) -> (String, Option<String>, TrackTags, Option<String>) {
    let mut title = value_str(value, "title")
        .or_else(|| value_str(value, "id"))
        .unwrap_or_else(|| "Unknown".to_owned());
    let mut artists = parse_artists(value);
    if value_str(value, "extractor_key").as_deref() == Some("Soundcloud") {
        let uploader = value_str(value, "uploader");
        if let Some((artist, rest)) = split_artist(&title, &artists, uploader.as_deref()) {
            artists = vec![artist];
            title = rest;
        }
        artists = artists
            .iter()
            .flat_map(|names| names.split('，'))
            .map(|name| name.trim().to_owned())
            .collect();
    }
    let album = value_str(value, "album")
        .or_else(|| playlist_title.map(str::to_owned).filter(|_| multiple));
    let album_artist = value_str(value, "album_artist").or_else(|| artists.first().cloned());
    let duration_ms = value_f64(value, "duration").map(|seconds| rounded_i64(seconds * 1000.0));
    let track_no = if multiple {
        Some(i64::try_from(index + 1).unwrap_or(i64::MAX))
    } else {
        value_i64(value, "track_number").or_else(|| value_i64(value, "playlist_index"))
    };
    let tags = TrackTags {
        title: title.clone(),
        artists,
        album,
        album_artist,
        year: parse_year(value),
        disc_no: 1,
        track_no,
        track_total: None,
        release_type: None,
        recording_mbid: None,
        release_mbid: None,
        artist_mbid: None,
        isrc: None,
        genre: None,
        duration_ms,
    };
    let url = entry_source_url(value, original_url, multiple);
    let thumbnail = value_thumbnail(value);
    (title, Some(url), tags, thumbnail)
}

fn split_artist(
    title: &str,
    artists: &[String],
    uploader: Option<&str>,
) -> Option<(String, String)> {
    let (artist, rest) = title.split_once(" - ")?;
    let (artist, rest) = (artist.trim(), rest.trim());
    let credited = artists
        .first()
        .filter(|name| uploader != Some(name.as_str()));
    let agrees = credited
        .is_none_or(|name| matching::normalize_name(name) == matching::normalize_name(artist));
    (agrees && !artist.is_empty() && !rest.is_empty()).then(|| (artist.to_owned(), rest.to_owned()))
}

pub(super) fn describe_download(value: &Value, url: &str) -> TrackTags {
    entry_to_item(value, url, None, 0, false).2
}

fn tags_from_probed(probed: &Probed, fallback_title: &str) -> TrackTags {
    let title = if probed.title.trim().is_empty() {
        fallback_title.to_owned()
    } else {
        probed.title.trim().to_owned()
    };
    let artists: Vec<String> = probed
        .artists
        .iter()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    let artists = if artists.is_empty() {
        probed
            .album_artist
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map_or_else(
                || vec!["Unknown Artist".to_owned()],
                |name| vec![name.to_owned()],
            )
    } else {
        artists
    };
    TrackTags {
        title,
        artists,
        album: probed
            .album
            .as_deref()
            .map(str::trim)
            .filter(|album| !album.is_empty())
            .map(str::to_owned),
        album_artist: probed
            .album_artist
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned),
        year: probed.year,
        disc_no: probed.disc_no.max(1),
        track_no: probed.track_no,
        track_total: None,
        release_type: probed.release_type.clone(),
        recording_mbid: probed.mbid.clone(),
        release_mbid: probed.album_mbid.clone(),
        artist_mbid: probed.artist_mbid.clone(),
        isrc: probed.isrc.clone(),
        genre: probed.genre.clone(),
        duration_ms: Some(probed.duration_ms),
    }
}

fn has_good_tags(probed: &Probed) -> bool {
    !probed.title.trim().is_empty()
        && !probed.artists.is_empty()
        && probed
            .album
            .as_deref()
            .is_some_and(|album| !album.trim().is_empty())
}

async fn probe_file(path: &Path) -> Result<Probed, JobError> {
    let path = path.to_path_buf();
    let joined = tokio::task::spawn_blocking(move || probe::probe(&path))
        .await
        .map_err(|error| JobError::Failed(format!("probe task: {error}")))?;
    joined.map_err(|error| JobError::Failed(error.to_string()))
}

async fn resolve(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    job_dir: &Path,
    cancel: &Cancel,
) -> Result<(String, Vec<WorkItem>), JobError> {
    let progress = Progress {
        state,
        runtime,
        job_id: job.id,
        user_id: job.user_id,
    };
    progress.stage(IngestStage::Resolve, 0.0).await;
    check_cancel(cancel)?;
    match &job.source {
        IngestSource::Ytmusic {
            kind,
            source_id,
            tracks: wanted,
        } => match kind {
            mukke_api::ingest::IngestKind::Song => {
                let url = format!("https://music.youtube.com/watch?v={source_id}");
                let link = SiteUrl::parse(&url)?;
                let dump = map_result(runtime.clients.ytdlp.dump(&link, cancel).await, cancel)?;
                let value: Value = serde_json::from_str(dump.trim())
                    .map_err(|error| JobError::Failed(format!("parse yt-dlp json: {error}")))?;
                let (title, source_url, mut tags, mut thumbnail) =
                    entry_to_item(&value, &url, None, 0, false);
                // yt-dlp lists songwriters as artists; YouTube Music has the performers and square cover.
                match runtime.clients.ytmusic.song(source_id, cancel).await {
                    Ok(song) => {
                        if !song.artists.is_empty() {
                            tags.album_artist = song.artists.first().cloned();
                            tags.artists = song.artists;
                        }
                        if song.thumbnail_url.is_some() {
                            thumbnail = song.thumbnail_url;
                        }
                    }
                    Err(error) => {
                        check_cancel(cancel)?;
                        tracing::warn!(%error, "ytmusic song lookup failed");
                    }
                }
                let records = store::replace_job_items(state, job.id, std::slice::from_ref(&title))
                    .await
                    .map_err(JobError::from)?;
                let record = records.into_iter().next().expect("one item");
                progress.stage(IngestStage::Resolve, 1.0).await;
                Ok((
                    title.clone(),
                    vec![WorkItem {
                        record,
                        source_url,
                        file: None,
                        tags,
                        thumbnail_url: thumbnail,
                        skip_match: false,
                        skip_tag_write: false,
                        cover: None,
                        lyrics: None,
                        duplicate_ref: None,
                        track_id: None,
                    }],
                ))
            }
            mukke_api::ingest::IngestKind::Album => {
                let album = map_result(
                    runtime.clients.ytmusic.album(source_id, cancel).await,
                    cancel,
                )?;
                let is_wanted = |track: &YtMusicAlbumTrack| {
                    wanted
                        .as_ref()
                        .is_none_or(|wanted| wanted.contains(&track.source_id))
                };
                let tracks: Vec<_> = album
                    .tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, track)| is_wanted(track))
                    .collect();
                if tracks.is_empty() {
                    return Err(JobError::Failed("album has no tracks".to_owned()));
                }
                let titles: Vec<String> = tracks
                    .iter()
                    .map(|(_, track)| track.title.clone())
                    .collect();
                let records = store::replace_job_items(state, job.id, &titles)
                    .await
                    .map_err(JobError::from)?;
                let album_artist = album.artists.first().cloned();
                let items = records
                    .into_iter()
                    .zip(tracks)
                    .map(|(record, (index, track))| {
                        let artists = if track.artists.is_empty() {
                            album.artists.clone()
                        } else {
                            track.artists.clone()
                        };
                        let artists = if artists.is_empty() {
                            vec!["Unknown Artist".to_owned()]
                        } else {
                            artists
                        };
                        WorkItem {
                            record,
                            source_url: Some(format!(
                                "https://music.youtube.com/watch?v={}",
                                track.source_id
                            )),
                            file: None,
                            tags: TrackTags {
                                title: track.title.clone(),
                                artists,
                                album: Some(album.title.clone()),
                                album_artist: album_artist.clone(),
                                year: album.year,
                                disc_no: 1,
                                track_no: track
                                    .track_number
                                    .or(Some(i64::try_from(index + 1).unwrap_or(i64::MAX))),
                                track_total: Some(
                                    i64::try_from(album.tracks.len()).unwrap_or(i64::MAX),
                                ),
                                release_type: Some("album".to_owned()),
                                recording_mbid: None,
                                release_mbid: None,
                                artist_mbid: None,
                                isrc: None,
                                genre: None,
                                duration_ms: track.duration_ms,
                            },
                            thumbnail_url: album.thumbnail_url.clone(),
                            skip_match: false,
                            skip_tag_write: false,
                            cover: None,
                            lyrics: None,
                            duplicate_ref: None,
                            track_id: None,
                        }
                    })
                    .collect();
                progress.stage(IngestStage::Resolve, 1.0).await;
                Ok((album.title.clone(), items))
            }
        },
        IngestSource::Url { url } => {
            let shares = &runtime.clients.soundcloud_shares;
            let link = map_result(shares.expand(SiteUrl::parse(url)?, cancel).await, cancel)?;
            let url = link.as_str();
            let dump = map_result(runtime.clients.ytdlp.list(&link, cancel).await, cancel)?;
            let (playlist_title, entries) = parse_ytdlp_entries(&dump, url)
                .map_err(|error| JobError::Failed(error.to_string()))?;
            let multiple = entries.len() > 1;
            let prepared: Vec<_> = entries
                .iter()
                .enumerate()
                .map(|(index, entry)| {
                    entry_to_item(entry, url, playlist_title.as_deref(), index, multiple)
                })
                .collect();
            let titles: Vec<String> = prepared.iter().map(|(title, ..)| title.clone()).collect();
            let records = store::replace_job_items(state, job.id, &titles)
                .await
                .map_err(JobError::from)?;
            let items = records
                .into_iter()
                .zip(prepared)
                .map(|(record, (_, source_url, tags, thumbnail))| WorkItem {
                    record,
                    source_url,
                    file: None,
                    tags,
                    thumbnail_url: thumbnail,
                    skip_match: false,
                    skip_tag_write: false,
                    cover: None,
                    lyrics: None,
                    duplicate_ref: None,
                    track_id: None,
                })
                .collect();
            let title = if multiple {
                playlist_title.unwrap_or_else(|| "URL import".to_owned())
            } else {
                titles
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "URL import".to_owned())
            };
            progress.stage(IngestStage::Resolve, 1.0).await;
            Ok((title, items))
        }
        IngestSource::Upload => {
            let input_dir = job_dir.join("input");
            let mut files: Vec<PathBuf> = std::fs::read_dir(&input_dir)
                .with_context(|| format!("read upload dir {}", input_dir.display()))
                .map_err(|error| JobError::Failed(error.to_string()))?
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.is_file())
                .collect();
            files.sort();
            if files.is_empty() {
                return Err(JobError::Failed("no uploaded files".to_owned()));
            }
            let records = store::job_items(state, job.id)
                .await
                .map_err(JobError::from)?;
            let records = if records.len() == files.len() {
                records
            } else {
                let titles: Vec<String> = files
                    .iter()
                    .map(|path| {
                        path.file_stem()
                            .and_then(|stem| stem.to_str())
                            .unwrap_or("Upload")
                            .to_owned()
                    })
                    .collect();
                store::replace_job_items(state, job.id, &titles)
                    .await
                    .map_err(JobError::from)?
            };
            let mut items = Vec::with_capacity(files.len());
            for (record, path) in records.into_iter().zip(files) {
                check_cancel(cancel)?;
                let probed = probe_file(&path).await?;
                let fallback = record.title.clone();
                let tags = tags_from_probed(&probed, &fallback);
                let skip_match = has_good_tags(&probed);
                let cover = probed.picture.clone();
                items.push(WorkItem {
                    record,
                    source_url: None,
                    file: Some(path),
                    tags,
                    thumbnail_url: None,
                    skip_match,
                    skip_tag_write: skip_match,
                    cover,
                    lyrics: None,
                    duplicate_ref: None,
                    track_id: None,
                });
            }
            progress.stage(IngestStage::Resolve, 1.0).await;
            let title = items
                .first()
                .map_or_else(|| "Upload".to_owned(), |item| item.tags.title.clone());
            Ok((title, items))
        }
    }
}

fn is_audio_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|ext| {
            [
                "mp3", "flac", "opus", "ogg", "m4a", "webm", "mkv", "mp4", "weba",
            ]
            .contains(&ext.as_str())
        })
}

fn find_downloaded_file(dir: &Path) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && is_audio_extension(path)
                && !path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name.contains(".tmp.")
                            || Path::new(name)
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("part"))
                    })
        })
        .collect();
    files.sort();
    files.into_iter().next()
}

fn looks_like_extractor_failure(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    [
        "unable to extract",
        "extractor",
        "no video formats",
        "unsupported url",
        "video unavailable",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

async fn download_once(
    runtime: &IngestRuntime,
    url: &SiteUrl,
    template: &str,
    cancel: &Cancel,
) -> Result<(), anyhow::Error> {
    runtime.clients.ytdlp.download(url, template, cancel).await
}

async fn download_with_retries(
    runtime: &IngestRuntime,
    url: &str,
    template: &str,
    cancel: &Cancel,
) -> Result<(), JobError> {
    let url = &SiteUrl::parse(url)?;
    let mut last_error = String::new();
    for attempt in 0..3 {
        match download_once(runtime, url, template, cancel).await {
            Ok(()) => return Ok(()),
            Err(error) => {
                if cancel.is_cancelled() {
                    return Err(JobError::Cancelled);
                }
                last_error = error.to_string();
                if attempt < 2 {
                    let delay = Duration::from_millis(100 * (1u64 << attempt));
                    tokio::select! {
                        () = cancel.cancelled() => return Err(JobError::Cancelled),
                        () = sleep(delay) => {}
                    }
                }
            }
        }
    }
    if looks_like_extractor_failure(&last_error) {
        check_cancel(cancel)?;
        if let Err(error) = runtime.clients.ytdlp.update(cancel).await {
            if cancel.is_cancelled() {
                return Err(JobError::Cancelled);
            }
            tracing::warn!(%error, "yt-dlp update failed");
        }
        check_cancel(cancel)?;
        match download_once(runtime, url, template, cancel).await {
            Ok(()) => return Ok(()),
            Err(error) => {
                if cancel.is_cancelled() {
                    return Err(JobError::Cancelled);
                }
                last_error = error.to_string();
            }
        }
    }
    Err(JobError::Failed(last_error))
}

async fn normalize_downloaded(
    path: &Path,
    item_dir: &Path,
    cancel: &Cancel,
) -> Result<PathBuf, JobError> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let target_ext = match ext.as_str() {
        "opus" | "ogg" | "m4a" | "mp3" | "flac" => return Ok(path.to_path_buf()),
        "mp4" => "m4a",
        _ => "opus",
    };
    let output = item_dir.join(format!("audio.{target_ext}"));
    let temp = item_dir.join(format!("audio.tmp.{target_ext}"));
    let args = vec![
        std::ffi::OsString::from("-y"),
        std::ffi::OsString::from("-i"),
        path.as_os_str().to_owned(),
        std::ffi::OsString::from("-vn"),
        std::ffi::OsString::from("-c:a"),
        std::ffi::OsString::from("copy"),
        temp.as_os_str().to_owned(),
    ];
    let result = super::clients::run_cli(Path::new("ffmpeg"), &args, cancel).await;
    map_result(result, cancel)?;
    if !temp.exists() {
        return Err(JobError::Failed("ffmpeg produced no output".to_owned()));
    }
    std::fs::rename(&temp, &output).map_err(|error| JobError::Failed(error.to_string()))?;
    if path != output {
        let _ = std::fs::remove_file(path);
    }
    Ok(output)
}

async fn download_stage(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    job_dir: &Path,
    items: &mut [WorkItem],
    cancel: &Cancel,
) -> Result<(), JobError> {
    let progress = Progress {
        state,
        runtime,
        job_id: job.id,
        user_id: job.user_id,
    };
    if matches!(&job.source, IngestSource::Upload) {
        quota::free_storage(state, job.user_id).await?;
        return Ok(());
    }
    progress.stage(IngestStage::Download, 0.0).await;
    let total = items.len().max(1);
    let work_dir = job_dir.join("work");
    for (index, item) in items.iter_mut().enumerate() {
        check_cancel(cancel)?;
        let Some(url) = item.source_url.clone() else {
            return Err(JobError::Failed("missing download url".to_owned()));
        };
        quota::free_storage(state, job.user_id).await?;
        store::mark_item_running(state, item.record.id, Some(&item.tags.title))
            .await
            .map_err(JobError::from)?;
        let item_dir = work_dir.join(item.record.id.to_string());
        std::fs::create_dir_all(&item_dir)
            .with_context(|| format!("create {}", item_dir.display()))
            .map_err(|error| {
                if cancel.is_cancelled() {
                    JobError::Cancelled
                } else {
                    JobError::Failed(error.to_string())
                }
            })?;
        let downloaded = if let Some(existing) = find_downloaded_file(&item_dir) {
            existing
        } else {
            let template = item_dir
                .join("audio.%(ext)s")
                .to_string_lossy()
                .into_owned();
            match download_with_retries(runtime, &url, &template, cancel).await {
                Ok(()) => {}
                Err(JobError::Cancelled) => return Err(JobError::Cancelled),
                Err(JobError::Failed(message)) => {
                    store::finish_item_failed(state, item.record.id, &message)
                        .await
                        .ok();
                    return Err(JobError::Failed(message));
                }
                Err(error) => return Err(error),
            }
            let Some(downloaded) = find_downloaded_file(&item_dir) else {
                let message = "yt-dlp downloaded no audio file".to_owned();
                store::finish_item_failed(state, item.record.id, &message)
                    .await
                    .ok();
                return Err(JobError::Failed(message));
            };
            downloaded
        };
        let normalized = match normalize_downloaded(&downloaded, &item_dir, cancel).await {
            Ok(path) => path,
            Err(JobError::Cancelled) => return Err(JobError::Cancelled),
            Err(JobError::Failed(message)) => {
                store::finish_item_failed(state, item.record.id, &message)
                    .await
                    .ok();
                return Err(JobError::Failed(message));
            }
            Err(error) => return Err(error),
        };
        item.file = Some(normalized);
        progress
            .stage(IngestStage::Download, ratio(index + 1, total))
            .await;
    }
    Ok(())
}

fn album_matches(source: Option<&str>, matched: Option<&str>) -> bool {
    match (source, matched) {
        (Some(left), Some(right)) => {
            matching::normalize_name(left) == matching::normalize_name(right)
        }
        (None, _) => true,
        (Some(_), None) => false,
    }
}

fn apply_match(item: &mut WorkItem, matched: &musicbrainz::MatchData, preserve_album: bool) {
    let source_album = item.tags.album.clone();
    let album_matches = album_matches(source_album.as_deref(), matched.album.as_deref());
    item.tags.recording_mbid = Some(matched.recording_mbid.clone());
    item.tags.artist_mbid.clone_from(&matched.artist_mbid);
    item.tags.duration_ms = matched.duration_ms.or(item.tags.duration_ms);
    if preserve_album {
        if item.tags.album_artist.is_none() {
            item.tags.album_artist = item.tags.artists.first().cloned();
        }
        if item.tags.track_no.is_none() {
            item.tags.track_no = matched.track_no;
        }
        if item.tags.track_total.is_none() {
            item.tags.track_total = matched.track_total;
        }
        if item.tags.disc_no <= 1 {
            item.tags.disc_no = matched.disc_no.max(1);
        }
    } else {
        if !matched.title.trim().is_empty() {
            item.tags.title.clone_from(&matched.title);
        }
        if !matched.artist.trim().is_empty() {
            item.tags.artists = vec![matched.artist.clone()];
        }
        if album_matches || source_album.is_none() {
            if let Some(album) = matched
                .album
                .clone()
                .filter(|album| !album.trim().is_empty())
            {
                item.tags.album = Some(album);
            }
            if let Some(release_type) = matched.release_type.clone() {
                item.tags.release_type = Some(release_type);
            }
            item.tags.release_mbid.clone_from(&matched.release_mbid);
            if matched.year.is_some() {
                item.tags.year = matched.year;
            }
            if matched.track_no.is_some() {
                item.tags.track_no = matched.track_no;
            }
            if matched.track_total.is_some() {
                item.tags.track_total = matched.track_total;
            }
            if matched.disc_no > 1 {
                item.tags.disc_no = matched.disc_no;
            }
        } else {
            item.tags.release_mbid = None;
        }
        if item.tags.album_artist.is_none() {
            item.tags.album_artist = item.tags.artists.first().cloned();
        }
    }
}

fn album_release(
    items: &[WorkItem],
    found: &[Option<musicbrainz::MatchData>],
) -> Option<(String, Option<String>)> {
    let releases: Vec<&musicbrainz::MatchData> = items
        .iter()
        .zip(found)
        .filter_map(|(item, matched)| {
            let matched = matched.as_ref()?;
            matched.release_mbid.as_ref()?;
            album_matches(item.tags.album.as_deref(), matched.album.as_deref()).then_some(matched)
        })
        .collect();
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for matched in &releases {
        let Some(mbid) = matched.release_mbid.as_deref() else {
            continue;
        };
        if let Some((_, count)) = counts.iter_mut().find(|(id, _)| *id == mbid) {
            *count += 1;
        } else {
            counts.push((mbid, 1));
        }
    }
    let (mbid, _) = counts.into_iter().max_by_key(|(_, count)| *count)?;
    let release_type = releases
        .iter()
        .find(|matched| matched.release_mbid.as_deref() == Some(mbid))
        .and_then(|matched| matched.release_type.clone());
    Some((mbid.to_owned(), release_type))
}

async fn match_stage(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    items: &mut [WorkItem],
    cancel: &Cancel,
) -> Result<(), JobError> {
    let progress = Progress {
        state,
        runtime,
        job_id: job.id,
        user_id: job.user_id,
    };
    progress.stage(IngestStage::Match, 0.0).await;
    let preserve_album = matches!(
        &job.source,
        IngestSource::Ytmusic {
            kind: mukke_api::ingest::IngestKind::Album,
            ..
        }
    );
    let total = items.len().max(1);
    let mut found: Vec<Option<musicbrainz::MatchData>> = Vec::with_capacity(items.len());
    for (index, item) in items.iter_mut().enumerate() {
        check_cancel(cancel)?;
        if item.skip_match {
            found.push(None);
            progress
                .stage(IngestStage::Match, ratio(index + 1, total))
                .await;
            continue;
        }
        store::mark_item_running(state, item.record.id, Some(&item.tags.title))
            .await
            .map_err(JobError::from)?;
        let lookup = LookupMeta {
            title: item.tags.title.clone(),
            artists: item.tags.artists.clone(),
            album: item.tags.album.clone(),
            duration_ms: item.tags.duration_ms,
        };
        let result = runtime.clients.musicbrainz.as_ref();
        let matched = match musicbrainz::find_match(result, &lookup, cancel).await {
            Ok(matched) => matched,
            Err(error) => {
                if cancel.is_cancelled() {
                    return Err(JobError::Cancelled);
                }
                tracing::warn!(%error, "musicbrainz match failed");
                None
            }
        };
        if preserve_album {
            found.push(matched);
        } else if let Some(matched) = matched {
            apply_match(item, &matched, false);
        }
        progress
            .stage(IngestStage::Match, ratio(index + 1, total))
            .await;
    }
    if preserve_album {
        let release = album_release(items, &found);
        for (item, matched) in items.iter_mut().zip(found) {
            if let Some(matched) = matched.as_ref() {
                apply_match(item, matched, true);
            }
            if let Some((mbid, release_type)) = &release {
                item.tags.release_mbid = Some(mbid.clone());
                if release_type.is_some() {
                    item.tags.release_type.clone_from(release_type);
                }
            } else {
                item.tags.release_mbid = None;
            }
        }
    }
    Ok(())
}

async fn fetch_thumbnail(url: &str, cancel: &Cancel) -> Option<Vec<u8>> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => None,
        image = download_image(url) => image,
    }
}

async fn download_image(url: &str) -> Option<Vec<u8>> {
    let mut response = reqwest::get(url).await.ok()?.error_for_status().ok()?;
    let mut image = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if image.len() + chunk.len() > MAX_THUMBNAIL_BYTES {
            return None;
        }
        image.extend_from_slice(&chunk);
    }
    image::guess_format(&image).is_ok().then_some(image)
}

async fn tag_stage(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    items: &mut [WorkItem],
    cancel: &Cancel,
) -> Result<(), JobError> {
    let progress = Progress {
        state,
        runtime,
        job_id: job.id,
        user_id: job.user_id,
    };
    progress.stage(IngestStage::Tag, 0.0).await;
    let total = items.len().max(1);
    for (index, item) in items.iter_mut().enumerate() {
        check_cancel(cancel)?;
        let Some(path) = item.file.clone() else {
            return Err(JobError::Failed("item has no file".to_owned()));
        };
        let probed = probe_file(&path).await?;
        if item.tags.duration_ms.is_none() {
            item.tags.duration_ms = Some(probed.duration_ms);
        }
        if item.tags.title.trim().is_empty() {
            item.tags.title = tags_from_probed(&probed, &item.record.title).title;
        }
        if item.tags.artists.is_empty() {
            item.tags.artists = tags_from_probed(&probed, &item.record.title).artists;
        }
        if item.tags.album.is_none() {
            item.tags.album = tags_from_probed(&probed, &item.record.title).album;
        }
        if item.tags.album_artist.is_none() {
            item.tags.album_artist = item.tags.artists.first().cloned();
        }
        if item.cover.is_none() && !item.skip_tag_write {
            if let Some(release_mbid) = item.tags.release_mbid.clone() {
                match runtime
                    .clients
                    .cover_art
                    .fetch_front(&release_mbid, cancel)
                    .await
                {
                    Ok(Some(bytes)) => item.cover = Some(bytes),
                    Ok(None) => {}
                    Err(error) => {
                        if cancel.is_cancelled() {
                            return Err(JobError::Cancelled);
                        }
                        tracing::warn!(%error, "cover art fetch failed");
                    }
                }
            }
            if item.cover.is_none()
                && let Some(url) = item.thumbnail_url.clone()
            {
                item.cover = fetch_thumbnail(&url, cancel).await;
            }
        }
        if !item.skip_tag_write {
            let path_for_tags = path.clone();
            let tags = item.tags.clone();
            let cover = item.cover.clone();
            let joined = tokio::task::spawn_blocking(move || {
                tag::write_tags(
                    &path_for_tags,
                    &tags,
                    cover.as_deref().map(|bytes| (bytes, None)),
                    None,
                )
            })
            .await
            .map_err(|error| JobError::Failed(format!("tag task: {error}")))?;
            joined.map_err(|error| {
                if cancel.is_cancelled() {
                    JobError::Cancelled
                } else {
                    JobError::Failed(error.to_string())
                }
            })?;
        }
        store::mark_item_running(state, item.record.id, Some(&item.tags.title))
            .await
            .map_err(JobError::from)?;
        item.record.title.clone_from(&item.tags.title);
        progress
            .stage(IngestStage::Tag, ratio(index + 1, total))
            .await;
    }
    Ok(())
}

async fn lyrics_stage(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    items: &mut [WorkItem],
    cancel: &Cancel,
) -> Result<(), JobError> {
    let progress = Progress {
        state,
        runtime,
        job_id: job.id,
        user_id: job.user_id,
    };
    progress.stage(IngestStage::Lyrics, 0.0).await;
    let total = items.len().max(1);
    for (index, item) in items.iter_mut().enumerate() {
        check_cancel(cancel)?;
        let query = LyricsQuery {
            title: item.tags.title.clone(),
            artist: item.tags.artists.join(", "),
            album: item.tags.album.clone(),
            duration_ms: item.tags.duration_ms,
        };
        match runtime.clients.lrclib.fetch(&query, cancel).await {
            Ok(result) => item.lyrics = result,
            Err(error) => {
                if cancel.is_cancelled() {
                    return Err(JobError::Cancelled);
                }
                tracing::warn!(%error, "lyrics fetch failed");
            }
        }
        progress
            .stage(IngestStage::Lyrics, ratio(index + 1, total))
            .await;
    }
    Ok(())
}

fn parse_gain_line(line: &str) -> Option<(bool, String, f64)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (left, right) = trimmed.rsplit_once(':')?;
    if !right.to_ascii_lowercase().contains("db") {
        return None;
    }
    let gain = right.split_whitespace().next()?.parse::<f64>().ok()?;
    let lower = left.to_ascii_lowercase();
    let is_album = lower.contains("album gain") || lower == "album";
    Some((is_album, left.trim().to_owned(), gain))
}

fn apply_rsgain_output(
    stdout: &str,
    files: &[PathBuf],
    album: bool,
) -> Result<Vec<GainValues>, JobError> {
    let before: Vec<GainValues> = files.iter().map(|path| tag::read_gains(path)).collect();
    let mut gains = before.clone();
    let mut album_gain = None;
    let mut specific: Vec<(String, f64)> = Vec::new();
    for line in stdout.lines() {
        let Some((is_album, name, gain)) = parse_gain_line(line) else {
            continue;
        };
        if is_album {
            album_gain = Some(gain);
        } else {
            specific.push((name, gain));
        }
    }
    let mut unmatched = Vec::new();
    for (name, gain) in specific {
        let mut matched = false;
        for (index, path) in files.iter().enumerate() {
            let file_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let path_text = path.to_string_lossy();
            if name == file_name
                || path_text.ends_with(&name)
                || name.ends_with(file_name)
                || name.split('/').next_back() == Some(file_name)
            {
                gains[index].track_gain = Some(gain);
                matched = true;
            }
        }
        if !matched {
            unmatched.push(gain);
        }
    }
    if !unmatched.is_empty() {
        let fallback = *unmatched.last().expect("unmatched gain");
        for gain in &mut gains {
            if gain.track_gain.is_none() {
                gain.track_gain = Some(fallback);
            }
        }
    }
    if let Some(album_gain) = album_gain {
        for gain in &mut gains {
            gain.album_gain = Some(album_gain);
        }
    } else if album {
        for gain in &mut gains {
            if gain.album_gain.is_none() {
                gain.album_gain = gain.track_gain;
            }
        }
    }
    for (index, path) in files.iter().enumerate() {
        if gains[index] != before[index] {
            tag::write_gains(path, &gains[index])
                .map_err(|error| JobError::Failed(error.to_string()))?;
        }
    }
    Ok(gains)
}

async fn replaygain_stage(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    items: &mut [WorkItem],
    cancel: &Cancel,
) -> Result<(), JobError> {
    let progress = Progress {
        state,
        runtime,
        job_id: job.id,
        user_id: job.user_id,
    };
    progress.stage(IngestStage::Replaygain, 0.0).await;
    let files: Vec<PathBuf> = items.iter().filter_map(|item| item.file.clone()).collect();
    if files.is_empty() {
        return Ok(());
    }
    let album = matches!(
        &job.source,
        IngestSource::Ytmusic {
            kind: mukke_api::ingest::IngestKind::Album,
            ..
        }
    ) || matches!(&job.source, IngestSource::Url { .. }) && files.len() > 1;
    let stdout = map_result(
        runtime.clients.rsgain.scan(&files, album, cancel).await,
        cancel,
    )?;
    apply_rsgain_output(&stdout, &files, album)?;
    progress.stage(IngestStage::Replaygain, 1.0).await;
    Ok(())
}

fn normalized_artist_match(left: &[String], right: &[String]) -> bool {
    if left.is_empty() || right.is_empty() {
        return false;
    }
    left.iter().any(|a| {
        let a = matching::normalize_name(a);
        right.iter().any(|b| matching::normalize_name(b) == a)
    })
}

fn matches_metadata(
    title: &str,
    artists: &[String],
    duration_ms: Option<i64>,
    other_title: &str,
    other_artists: &[String],
    other_duration: i64,
) -> bool {
    if matching::normalize_name(title) != matching::normalize_name(other_title) {
        return false;
    }
    if !normalized_artist_match(artists, other_artists) {
        return false;
    }
    duration_ms.is_none_or(|duration| (duration - other_duration).abs() <= 2_000)
}

fn find_existing_match(
    item: &WorkItem,
    existing: &[store::LibraryTrack],
    hash: &[u8],
) -> Option<Id> {
    if let Some(track) = existing.iter().find(|track| track.content_hash == hash) {
        return Some(track.id);
    }
    if let Some(mbid) = item
        .tags
        .recording_mbid
        .as_deref()
        .filter(|value| !value.is_empty())
        && let Some(track) = existing.iter().find(|track| {
            track
                .mbid
                .as_deref()
                .is_some_and(|other| other.eq_ignore_ascii_case(mbid))
        })
    {
        return Some(track.id);
    }
    existing
        .iter()
        .find(|track| {
            matches_metadata(
                &item.tags.title,
                &item.tags.artists,
                item.tags.duration_ms,
                &track.title,
                &track.artists,
                track.duration_ms,
            )
        })
        .map(|track| track.id)
}

fn find_seen_match(item: &WorkItem, seen: &[SeenItem], hash: &[u8]) -> Option<usize> {
    for seen_item in seen {
        if seen_item.hash == hash {
            return Some(seen_item.index);
        }
        if let Some(mbid) = item.tags.recording_mbid.as_deref()
            && let Some(other) = seen_item.mbid.as_deref()
            && mbid.eq_ignore_ascii_case(other)
        {
            return Some(seen_item.index);
        }
        let duration = item
            .tags
            .duration_ms
            .unwrap_or(seen_item.duration_ms.unwrap_or(0));
        if matches_metadata(
            &item.tags.title,
            &item.tags.artists,
            Some(duration),
            &seen_item.title,
            &seen_item.artists,
            seen_item.duration_ms.unwrap_or(duration),
        ) {
            return Some(seen_item.index);
        }
    }
    None
}

async fn dedup_stage(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    items: &mut [WorkItem],
    cancel: &Cancel,
) -> Result<(), JobError> {
    let progress = Progress {
        state,
        runtime,
        job_id: job.id,
        user_id: job.user_id,
    };
    progress.stage(IngestStage::Dedup, 0.0).await;
    let existing = store::load_library_tracks(state)
        .await
        .map_err(JobError::from)?;
    let total = items.len().max(1);
    let mut seen: Vec<SeenItem> = Vec::new();
    for (index, item) in items.iter_mut().enumerate() {
        check_cancel(cancel)?;
        let Some(path) = item.file.clone() else {
            return Err(JobError::Failed("item has no file".to_owned()));
        };
        let hash_path = path.clone();
        let hash =
            match tokio::task::spawn_blocking(move || library::hash::hash_file(&hash_path)).await {
                Ok(Ok(hash)) => hash.to_vec(),
                Ok(Err(error)) => return Err(JobError::Failed(error.to_string())),
                Err(error) => return Err(JobError::Failed(format!("hash task: {error}"))),
            };
        let mut duplicate_ref = None;
        if !job.force {
            if let Some(id) = find_existing_match(item, &existing, &hash) {
                duplicate_ref = Some(DuplicateRef::Existing(id));
            } else if let Some(prior) = find_seen_match(item, &seen, &hash) {
                duplicate_ref = Some(DuplicateRef::JobItem(prior));
            }
        }
        match duplicate_ref {
            Some(DuplicateRef::Existing(id)) => {
                item.duplicate_ref = Some(DuplicateRef::Existing(id));
                item.record.status = IngestStatus::Duplicate;
                store::finish_item_duplicate(state, item.record.id, Some(id))
                    .await
                    .map_err(JobError::from)?;
            }
            Some(DuplicateRef::JobItem(prior)) => {
                item.duplicate_ref = Some(DuplicateRef::JobItem(prior));
                item.record.status = IngestStatus::Duplicate;
                store::finish_item_duplicate(state, item.record.id, None)
                    .await
                    .map_err(JobError::from)?;
            }
            None => {
                seen.push(SeenItem {
                    index,
                    hash,
                    mbid: item.tags.recording_mbid.clone(),
                    title: item.tags.title.clone(),
                    artists: item.tags.artists.clone(),
                    duration_ms: item.tags.duration_ms,
                });
            }
        }
        progress
            .stage(IngestStage::Dedup, ratio(index + 1, total))
            .await;
    }
    Ok(())
}

fn move_into_place(source: &Path, destination: &Path) -> anyhow::Result<()> {
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    if std::fs::rename(source, destination).is_ok() {
        return Ok(());
    }
    std::fs::copy(source, destination)
        .with_context(|| format!("copy {} to {}", source.display(), destination.display()))?;
    let _ = std::fs::remove_file(source);
    Ok(())
}

async fn append_playlist(
    state: &AppState,
    job: &ClaimedJob,
    track_ids: &[Id],
) -> Result<(), JobError> {
    let Some(playlist_id) = job.playlist_id else {
        return Ok(());
    };
    if track_ids.is_empty() {
        return Ok(());
    }
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer
        .begin()
        .await
        .map_err(|error| JobError::Failed(error.to_string()))?;
    let present = sqlx::query_scalar!(
        r#"SELECT track_id AS "track_id!: Id" FROM playlist_items WHERE playlist_id = ?"#,
        playlist_id
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|error| JobError::Failed(error.to_string()))?;
    let track_ids: Vec<Id> = track_ids
        .iter()
        .copied()
        .filter(|id| !present.contains(id))
        .collect();
    if track_ids.is_empty() {
        return Ok(());
    }
    match playlists::append_tracks(&mut tx, job.user_id, playlist_id, &track_ids).await {
        Ok(_) => {
            tx.commit()
                .await
                .map_err(|error| JobError::Failed(error.to_string()))?;
            drop(writer);
            let seq = store::max_user_change_seq(state, job.user_id)
                .await
                .map_err(JobError::from)?;
            if let Some(seq) = seq {
                state.bus.changed(seq, Some(job.user_id));
            }
            Ok(())
        }
        Err(sqlx::Error::RowNotFound) => {
            let _ = tx.rollback().await;
            Ok(())
        }
        Err(error) => {
            let _ = tx.rollback().await;
            Err(JobError::Failed(error.to_string()))
        }
    }
}

async fn import_stage(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    items: &mut [WorkItem],
    cancel: &Cancel,
) -> Result<IngestStatus, JobError> {
    let progress = Progress {
        state,
        runtime,
        job_id: job.id,
        user_id: job.user_id,
    };
    progress.stage(IngestStage::Import, 0.0).await;
    let multi_disc = items.iter().any(|item| item.tags.disc_no > 1);
    let music_dir = state.config.music_dir.clone();
    let total = items.len().max(1);
    let mut playlist_ids = Vec::new();
    let mut processed = 0usize;
    for item in items.iter_mut() {
        check_cancel(cancel)?;
        if item.duplicate_ref.is_some() {
            if let Some(DuplicateRef::Existing(id)) = item.duplicate_ref {
                playlist_ids.push(id);
            }
            processed += 1;
            progress
                .stage(IngestStage::Import, ratio(processed, total))
                .await;
            continue;
        }
        let Some(source_path) = item.file.clone() else {
            return Err(JobError::Failed("item has no file".to_owned()));
        };
        let extension = source_path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .ok_or_else(|| JobError::Failed("missing audio extension".to_owned()))?;
        let layout_tags = layout::LayoutTags {
            title: item.tags.title.clone(),
            album: item.tags.album.clone(),
            album_artist: item.tags.album_artist.clone(),
            first_artist: item.tags.artists.first().cloned(),
            year: item.tags.year,
            disc_no: item.tags.disc_no.max(1),
            track_no: item.tags.track_no,
        };
        let music_for_closure = music_dir.clone();
        let relative = layout::canonical_path(&layout_tags, &extension, multi_disc, |candidate| {
            music_for_closure.join(candidate).exists()
        });
        let final_abs = music_dir.join(&relative);
        let src = source_path.clone();
        let dst = final_abs.clone();
        let moved = tokio::task::spawn_blocking(move || move_into_place(&src, &dst))
            .await
            .map_err(|error| JobError::Failed(format!("move task: {error}")))?;
        moved.map_err(|error| JobError::Failed(error.to_string()))?;
        let parent = final_abs
            .parent()
            .ok_or_else(|| JobError::Failed("missing album dir".to_owned()))?
            .to_path_buf();
        if let Some(cover) = item.cover.clone() {
            let cover_path = parent.join("cover.jpg");
            if !cover_path.exists() {
                let result =
                    tokio::task::spawn_blocking(move || std::fs::write(&cover_path, cover))
                        .await
                        .map_err(|error| JobError::Failed(format!("cover task: {error}")))?;
                result.map_err(|error| JobError::Failed(error.to_string()))?;
            }
        }
        if let Some(lyrics) = &item.lyrics {
            let lrc_path = layout::lyrics_sidecar_path(&final_abs);
            let body = lyrics.body.clone();
            let result = tokio::task::spawn_blocking(move || std::fs::write(&lrc_path, body))
                .await
                .map_err(|error| JobError::Failed(format!("lyrics task: {error}")))?;
            result.map_err(|error| JobError::Failed(error.to_string()))?;
        }
        let imported = map_result(
            library::import_file(state, &final_abs, job.user_id).await,
            cancel,
        )?;
        store::finish_item_done(state, item.record.id, imported, Some(&item.tags.title))
            .await
            .map_err(JobError::from)?;
        item.track_id = Some(imported);
        item.record.track_id = Some(imported);
        item.record.status = IngestStatus::Done;
        playlist_ids.push(imported);
        processed += 1;
        progress
            .stage(IngestStage::Import, ratio(processed, total))
            .await;
    }
    let pending: Vec<(Id, usize)> = items
        .iter()
        .filter_map(|item| match item.duplicate_ref {
            Some(DuplicateRef::JobItem(prior)) => Some((item.record.id, prior)),
            _ => None,
        })
        .collect();
    for (item_id, prior) in pending {
        if let Some(track_id) = items[prior].track_id {
            store::set_item_duplicate_of(state, item_id, track_id)
                .await
                .map_err(JobError::from)?;
        }
    }
    append_playlist(state, job, &playlist_ids).await?;
    let all_duplicate = !items.is_empty()
        && items
            .iter()
            .all(|item| item.record.status == IngestStatus::Duplicate);
    Ok(if all_duplicate {
        IngestStatus::Duplicate
    } else {
        IngestStatus::Done
    })
}

async fn timed<T>(
    stage: IngestStage,
    work: impl Future<Output = Result<T, JobError>>,
) -> Result<T, JobError> {
    let start = Instant::now();
    let result = work.await;
    metrics::histogram!("mukke_ingest_stage_duration_seconds", "stage" => stage.as_str())
        .record(start.elapsed());
    result
}

pub async fn execute(
    state: &AppState,
    runtime: &IngestRuntime,
    job: &ClaimedJob,
    cancel: &Cancel,
    job_dir: &Path,
) -> Result<IngestStatus, JobError> {
    check_shutdown()?;
    let (title, mut items) = timed(
        IngestStage::Resolve,
        resolve(state, runtime, job, job_dir, cancel),
    )
    .await?;
    check_shutdown()?;
    if title != job.title {
        store::update_job_title(state, job.id, &title)
            .await
            .map_err(JobError::from)?;
    }
    timed(
        IngestStage::Download,
        download_stage(state, runtime, job, job_dir, &mut items, cancel),
    )
    .await?;
    check_shutdown()?;
    timed(
        IngestStage::Match,
        match_stage(state, runtime, job, &mut items, cancel),
    )
    .await?;
    check_shutdown()?;
    timed(
        IngestStage::Tag,
        tag_stage(state, runtime, job, &mut items, cancel),
    )
    .await?;
    check_shutdown()?;
    timed(
        IngestStage::Lyrics,
        lyrics_stage(state, runtime, job, &mut items, cancel),
    )
    .await?;
    check_shutdown()?;
    timed(
        IngestStage::Replaygain,
        replaygain_stage(state, runtime, job, &mut items, cancel),
    )
    .await?;
    check_shutdown()?;
    timed(
        IngestStage::Dedup,
        dedup_stage(state, runtime, job, &mut items, cancel),
    )
    .await?;
    check_shutdown()?;
    timed(
        IngestStage::Import,
        import_stage(state, runtime, job, &mut items, cancel),
    )
    .await
}

impl From<anyhow::Error> for JobError {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

impl From<ApiError> for JobError {
    fn from(error: ApiError) -> Self {
        Self::Failed(error.to_string())
    }
}

impl From<sqlx::Error> for JobError {
    fn from(error: sqlx::Error) -> Self {
        Self::Failed(error.to_string())
    }
}
