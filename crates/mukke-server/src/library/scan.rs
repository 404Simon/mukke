use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

use anyhow::{Context, anyhow};
use mukke_api::Id;
use mukke_api::library::{ScanError, ScanStatus};
use sqlx::{Connection, SqliteConnection};
use tokio::sync::Mutex as AsyncMutex;

use crate::app::AppState;
use crate::bus::Event;
use crate::catalog::search;
use crate::changes;
use crate::library::artwork::{self, PreparedArtwork};
use crate::library::hash;
use crate::library::layout;
use crate::library::matching;
use crate::library::probe::{self, EmbeddedLyrics, Probed};
use crate::library::watcher;
use crate::time::now_ms;

const AUDIO_EXTENSIONS: [&str; 5] = ["mp3", "flac", "opus", "ogg", "m4a"];

#[derive(Clone, Debug)]
pub(crate) struct ScanJob {
    pub force: bool,
    pub roots: Option<Vec<PathBuf>>,
}

pub struct LibraryRuntime {
    pub(crate) inner: AsyncMutex<RuntimeInner>,
}

pub(crate) struct RuntimeInner {
    pub(crate) status: ScanStatus,
    worker_running: bool,
    pending: Option<ScanJob>,
    started: bool,
    watcher: Option<watcher::Watcher>,
}

static RUNTIMES: OnceLock<StdMutex<HashMap<PathBuf, Arc<LibraryRuntime>>>> = OnceLock::new();

fn runtime_for(state: &AppState) -> Arc<LibraryRuntime> {
    let map = RUNTIMES.get_or_init(|| StdMutex::new(HashMap::new()));
    let mut map = map.lock().expect("scan runtimes lock");
    map.entry(state.paths.data.clone())
        .or_insert_with(|| {
            Arc::new(LibraryRuntime {
                inner: AsyncMutex::new(RuntimeInner {
                    status: empty_status(false),
                    worker_running: false,
                    pending: None,
                    started: false,
                    watcher: None,
                }),
            })
        })
        .clone()
}

fn empty_status(running: bool) -> ScanStatus {
    ScanStatus {
        running,
        started_at: running.then(now_ms),
        finished_at: None,
        files_seen: 0,
        files_changed: 0,
        errors: Vec::new(),
    }
}

fn merge_job(existing: &mut ScanJob, new: ScanJob) {
    existing.force |= new.force;
    match new.roots {
        None => existing.roots = None,
        Some(more) => {
            if let Some(current) = &mut existing.roots {
                current.extend(more);
            }
        }
    }
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    let runtime = runtime_for(state);
    let mut inner = runtime.inner.lock().await;
    if inner.started {
        return Ok(());
    }
    inner.started = true;
    let watcher = watcher::start(state)?;
    inner.watcher = Some(watcher);
    drop(inner);
    request_scan_job(
        state,
        Arc::clone(&runtime),
        ScanJob {
            force: false,
            roots: None,
        },
    )
    .await;
    let state_for_timer = state.clone();
    let runtime_for_timer = Arc::clone(&runtime);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_hours(24));
        interval.tick().await;
        loop {
            interval.tick().await;
            request_scan_job(
                &state_for_timer,
                Arc::clone(&runtime_for_timer),
                ScanJob {
                    force: false,
                    roots: None,
                },
            )
            .await;
        }
    });
    Ok(())
}

pub async fn status(state: &AppState) -> ScanStatus {
    let runtime = runtime_for(state);
    runtime.inner.lock().await.status.clone()
}

pub async fn request_scan(state: &AppState, full: bool) -> ScanStatus {
    let runtime = runtime_for(state);
    request_scan_job(
        state,
        runtime,
        ScanJob {
            force: full,
            roots: None,
        },
    )
    .await
}

pub(crate) async fn request_partial_scan(state: &AppState, roots: Vec<PathBuf>) -> ScanStatus {
    let runtime = runtime_for(state);
    request_scan_job(
        state,
        runtime,
        ScanJob {
            force: false,
            roots: Some(roots),
        },
    )
    .await
}

async fn request_scan_job(
    state: &AppState,
    runtime: Arc<LibraryRuntime>,
    job: ScanJob,
) -> ScanStatus {
    let mut inner = runtime.inner.lock().await;
    if inner.worker_running {
        if let Some(pending) = &mut inner.pending {
            merge_job(pending, job);
        } else {
            inner.pending = Some(job);
        }
        return inner.status.clone();
    }
    inner.worker_running = true;
    inner.status = empty_status(true);
    let snapshot = inner.status.clone();
    drop(inner);
    let state = state.clone();
    tokio::spawn(async move {
        run_worker(state, runtime, job).await;
    });
    snapshot
}

async fn run_worker(state: AppState, runtime: Arc<LibraryRuntime>, mut job: ScanJob) {
    loop {
        let start = Instant::now();
        let result = run_scan(&state, &runtime, &job).await;
        metrics::histogram!(
            "mukke_scan_duration_seconds",
            "scope" => if job.roots.is_none() { "library" } else { "folders" }
        )
        .record(start.elapsed());
        let mut inner = runtime.inner.lock().await;
        if let Err(error) = result {
            tracing::error!(%error, "scan failed");
            inner.status.errors.push(ScanError {
                path: String::new(),
                message: error.to_string(),
            });
        }
        if job.roots.is_none() {
            #[expect(clippy::cast_precision_loss)]
            metrics::gauge!("mukke_scan_errors").set(inner.status.errors.len() as f64);
        }
        inner.status.running = false;
        inner.status.finished_at = Some(now_ms());
        let finished = inner.status.clone();
        state.bus.publish(Event::Scan { status: finished });
        let Some(next) = inner.pending.take() else {
            inner.worker_running = false;
            break;
        };
        inner.status = empty_status(true);
        drop(inner);
        job = next;
    }
}

#[derive(Clone, Debug)]
struct ExistingTrack {
    id: Id,
    path: String,
    size: i64,
    mtime: i64,
    content_hash: Vec<u8>,
}

#[derive(Clone, Debug)]
struct TrackRow {
    album_id: Id,
    title: String,
    sort_title: String,
    disc_no: i64,
    track_no: Option<i64>,
    duration_ms: i64,
    path: String,
    size: i64,
    mtime: i64,
    content_hash: Vec<u8>,
    format: String,
    sample_rate: i64,
    channels: i64,
    bitrate: Option<i64>,
    rg_track_gain: Option<f64>,
    rg_track_peak: Option<f64>,
    rg_album_gain: Option<f64>,
    rg_album_peak: Option<f64>,
    mbid: Option<String>,
    isrc: Option<String>,
    genre: Option<String>,
    has_lyrics: i64,
    artwork_id: Option<Id>,
}

#[derive(Clone, Debug)]
struct AlbumRow {
    id: Id,
    title: String,
    sort_title: String,
    artist_id: Id,
    year: Option<i64>,
    release_type: Option<String>,
    mbid: Option<String>,
    artwork_id: Option<Id>,
    match_key: String,
}

#[derive(Clone, Debug)]
struct LyricsInput {
    synced: bool,
    body: String,
    source: &'static str,
}

struct InspectedFile {
    rel_path: String,
    size: i64,
    mtime: i64,
    content_hash: Vec<u8>,
    probed: Probed,
    lyrics: Option<LyricsInput>,
    embedded_art: Option<PreparedArtwork>,
    cover_art: Option<PreparedArtwork>,
}

struct WriteOutcome {
    track_id: Option<Id>,
    changed: bool,
    seq: Option<i64>,
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|ext| AUDIO_EXTENSIONS.contains(&ext.as_str()))
}

fn relative_path(music_dir: &Path, path: &Path) -> String {
    path.strip_prefix(music_dir)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_owned()
}

fn mtime_ms(metadata: &std::fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

fn walk_dir(
    dir: &Path,
    music_dir: &Path,
    out: &mut Vec<(String, PathBuf)>,
    seen: &mut HashSet<PathBuf>,
    errors: &mut Vec<ScanError>,
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            errors.push(ScanError {
                path: relative_path(music_dir, dir),
                message: error.to_string(),
            });
            return;
        }
    };
    let mut paths = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => paths.push(entry.path()),
            Err(error) => errors.push(ScanError {
                path: relative_path(music_dir, dir),
                message: error.to_string(),
            }),
        }
    }
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if file_type.is_dir() {
            walk_dir(&path, music_dir, out, seen, errors);
        } else if file_type.is_file() && is_audio(&path) && seen.insert(path.clone()) {
            out.push((relative_path(music_dir, &path), path));
        }
    }
}

fn walk_files(
    music_dir: &Path,
    roots: Option<&[PathBuf]>,
) -> (Vec<(String, PathBuf)>, Vec<ScanError>) {
    let search_roots: Vec<PathBuf> = match roots {
        None => vec![music_dir.to_path_buf()],
        Some(roots) => roots
            .iter()
            .map(|root| {
                if root.is_absolute() {
                    root.clone()
                } else {
                    music_dir.join(root)
                }
            })
            .collect(),
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut errors = Vec::new();
    for root in search_roots {
        if root.is_file() {
            if is_audio(&root) && seen.insert(root.clone()) {
                out.push((relative_path(music_dir, &root), root));
            }
        } else if root.is_dir() {
            walk_dir(&root, music_dir, &mut out, &mut seen, &mut errors);
        }
    }
    out.sort_by(|left, right| left.0.cmp(&right.0));
    (out, errors)
}

fn find_cover_prepared(parent: &Path, data_dir: &Path) -> Option<PreparedArtwork> {
    let entries = std::fs::read_dir(parent).ok()?;
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let stem = stem.to_ascii_lowercase();
        if stem != "cover" && stem != "folder" {
            continue;
        }
        let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        if !["jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff"]
            .contains(&ext.to_ascii_lowercase().as_str())
        {
            continue;
        }
        let priority = u8::from(stem != "cover");
        let name = path.file_name().unwrap_or_default().to_os_string();
        candidates.push((priority, name, path));
    }
    candidates.sort();
    for (_, _, path) in candidates {
        if let Ok(bytes) = std::fs::read(&path)
            && let Some(prepared) = artwork::prepare(&bytes, data_dir)
        {
            return Some(prepared);
        }
    }
    None
}

fn looks_synced(body: &str) -> bool {
    body.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with('[')
            && line.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
            && line.contains(':')
    })
}

fn inspect_file(
    abs_path: &Path,
    rel_path: String,
    size: i64,
    mtime: i64,
    data_dir: &Path,
) -> anyhow::Result<InspectedFile> {
    let probed = probe::probe(abs_path)?;
    let content_hash = hash::hash_file(abs_path)?.to_vec();
    let sidecar = std::fs::read_to_string(layout::lyrics_sidecar_path(abs_path))
        .ok()
        .filter(|body| !body.trim().is_empty());
    let lyrics = if let Some(body) = sidecar {
        Some(LyricsInput {
            synced: looks_synced(&body),
            body,
            source: "sidecar",
        })
    } else {
        probed
            .embedded_lyrics
            .as_ref()
            .map(|EmbeddedLyrics { synced, body }| LyricsInput {
                synced: *synced,
                body: body.clone(),
                source: "embedded",
            })
    };
    let embedded_art = probed
        .picture
        .as_deref()
        .and_then(|bytes| artwork::prepare(bytes, data_dir));
    let cover_art = abs_path
        .parent()
        .and_then(|parent| find_cover_prepared(parent, data_dir));
    Ok(InspectedFile {
        rel_path,
        size,
        mtime,
        content_hash,
        probed,
        lyrics,
        embedded_art,
        cover_art,
    })
}

fn relative_scope(music_dir: &Path, root: &Path) -> String {
    let root = if root.is_absolute() {
        root.to_path_buf()
    } else {
        music_dir.join(root)
    };
    match root.strip_prefix(music_dir) {
        Ok(relative) => relative
            .to_string_lossy()
            .replace('\\', "/")
            .trim_matches('/')
            .to_owned(),
        Err(_) => String::new(),
    }
}

fn in_scope(path: &str, prefixes: Option<&[String]>) -> bool {
    let Some(prefixes) = prefixes else {
        return true;
    };
    prefixes.iter().any(|prefix| {
        prefix.is_empty()
            || path == prefix
            || (path.len() > prefix.len()
                && path.starts_with(prefix.as_str())
                && path.as_bytes().get(prefix.len()) == Some(&b'/'))
    })
}

fn take_recovered(
    missing_by_hash: &mut HashMap<Vec<u8>, Vec<ExistingTrack>>,
    content_hash: &[u8],
    recovered: &mut HashSet<Id>,
) -> Option<Id> {
    let list = missing_by_hash.get_mut(content_hash)?;
    let index = list
        .iter()
        .position(|track| !recovered.contains(&track.id))?;
    let track = list.remove(index);
    recovered.insert(track.id);
    Some(track.id)
}

async fn load_existing_tracks(state: &AppState) -> anyhow::Result<Vec<ExistingTrack>> {
    let rows =
        sqlx::query!(r#"SELECT id AS "id!: Id", path, size, mtime, content_hash FROM tracks"#)
            .fetch_all(&state.db.reader)
            .await?;
    Ok(rows
        .into_iter()
        .map(|row| ExistingTrack {
            id: row.id,
            path: row.path,
            size: row.size,
            mtime: row.mtime,
            content_hash: row.content_hash,
        })
        .collect())
}

fn max_seq(seqs: &[i64]) -> Option<i64> {
    seqs.iter().copied().max()
}

async fn upsert_artist(
    tx: &mut SqliteConnection,
    name: &str,
    mbid: Option<&str>,
    now: i64,
) -> Result<(Id, Option<i64>), sqlx::Error> {
    let mbid = matching::clean_mbid(mbid);
    let match_key = matching::normalize_name(name);
    let existing = sqlx::query!(
        r#"SELECT id AS "id!: Id", name, sort_name, mbid, match_key FROM artists
           WHERE match_key IN (?, ?) ORDER BY match_key = ? DESC LIMIT 1"#,
        match_key,
        mbid,
        match_key
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(row) = existing {
        let mbid = row.mbid.clone().or(mbid);
        if row.name != name
            || row.sort_name != name
            || row.mbid != mbid
            || row.match_key != match_key
        {
            sqlx::query!(
                "UPDATE artists SET name = ?, sort_name = ?, mbid = ?, match_key = ?, updated_at = ?
                 WHERE id = ?",
                name,
                name,
                mbid,
                match_key,
                now,
                row.id
            )
            .execute(&mut *tx)
            .await?;
            search::index_entity(&mut *tx, "artist", row.id, name).await?;
            let seq =
                changes::record(&mut *tx, "artist", &row.id.to_string(), "upsert", None).await?;
            return Ok((row.id, Some(seq)));
        }
        return Ok((row.id, None));
    }
    let id = Id::new();
    sqlx::query!(
        "INSERT INTO artists (id, name, sort_name, match_key, mbid, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        id,
        name,
        name,
        match_key,
        mbid,
        now,
        now
    )
    .execute(&mut *tx)
    .await?;
    search::index_entity(&mut *tx, "artist", id, name).await?;
    let seq = changes::record(&mut *tx, "artist", &id.to_string(), "upsert", None).await?;
    Ok((id, Some(seq)))
}

async fn upsert_artwork(
    tx: &mut SqliteConnection,
    artwork: &PreparedArtwork,
    now: i64,
) -> Result<Id, sqlx::Error> {
    let hash: &[u8] = &artwork.hash;
    let existing = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM artwork WHERE hash = ?"#,
        hash
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = existing {
        return Ok(id);
    }
    let id = Id::new();
    sqlx::query!(
        "INSERT INTO artwork (id, hash, mime, width, height, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        id,
        hash,
        artwork.mime,
        artwork.width,
        artwork.height,
        now
    )
    .execute(&mut *tx)
    .await?;
    Ok(id)
}

async fn fetch_track_row(
    tx: &mut SqliteConnection,
    id: Id,
) -> Result<Option<TrackRow>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT id AS "id!: Id",
                  album_id AS "album_id!: Id",
                  title, sort_title, disc_no, track_no, duration_ms, path, size, mtime,
                  content_hash, format, sample_rate, channels, bitrate,
                  rg_track_gain, rg_track_peak, rg_album_gain, rg_album_peak,
                  mbid, isrc, genre, has_lyrics,
                  artwork_id AS "artwork_id: Id",
                  added_at, updated_at
           FROM tracks WHERE id = ?"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    Ok(row.map(|row| TrackRow {
        album_id: row.album_id,
        title: row.title,
        sort_title: row.sort_title,
        disc_no: row.disc_no,
        track_no: row.track_no,
        duration_ms: row.duration_ms,
        path: row.path,
        size: row.size,
        mtime: row.mtime,
        content_hash: row.content_hash,
        format: row.format,
        sample_rate: row.sample_rate,
        channels: row.channels,
        bitrate: row.bitrate,
        rg_track_gain: row.rg_track_gain,
        rg_track_peak: row.rg_track_peak,
        rg_album_gain: row.rg_album_gain,
        rg_album_peak: row.rg_album_peak,
        mbid: row.mbid,
        isrc: row.isrc,
        genre: row.genre,
        has_lyrics: row.has_lyrics,
        artwork_id: row.artwork_id,
    }))
}

async fn existing_artist_ids(
    tx: &mut SqliteConnection,
    track_id: Id,
) -> Result<Vec<Id>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT artist_id AS "artist_id!: Id" FROM track_artists
           WHERE track_id = ? ORDER BY position"#,
        track_id
    )
    .fetch_all(&mut *tx)
    .await
}

async fn prune_artist(tx: &mut SqliteConnection, artist_id: Id) -> Result<Vec<i64>, sqlx::Error> {
    let track_refs: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM track_artists WHERE artist_id = ?",
        artist_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let album_refs: i64 =
        sqlx::query_scalar!("SELECT COUNT(*) FROM albums WHERE artist_id = ?", artist_id)
            .fetch_one(&mut *tx)
            .await?;
    if track_refs > 0 || album_refs > 0 {
        return Ok(Vec::new());
    }
    let exists: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM artists WHERE id = ?", artist_id)
        .fetch_one(&mut *tx)
        .await?;
    if exists == 0 {
        return Ok(Vec::new());
    }
    sqlx::query!("DELETE FROM artists WHERE id = ?", artist_id)
        .execute(&mut *tx)
        .await?;
    search::remove_entity(&mut *tx, "artist", artist_id).await?;
    let seq = changes::record(&mut *tx, "artist", &artist_id.to_string(), "delete", None).await?;
    Ok(vec![seq])
}

async fn prune_album(tx: &mut SqliteConnection, album_id: Id) -> Result<Vec<i64>, sqlx::Error> {
    let track_count: i64 =
        sqlx::query_scalar!("SELECT COUNT(*) FROM tracks WHERE album_id = ?", album_id)
            .fetch_one(&mut *tx)
            .await?;
    if track_count > 0 {
        return Ok(Vec::new());
    }
    let album = sqlx::query!(
        r#"SELECT artist_id AS "artist_id!: Id" FROM albums WHERE id = ?"#,
        album_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(album) = album else {
        return Ok(Vec::new());
    };
    sqlx::query!("DELETE FROM albums WHERE id = ?", album_id)
        .execute(&mut *tx)
        .await?;
    search::remove_entity(&mut *tx, "album", album_id).await?;
    let mut seqs =
        vec![changes::record(&mut *tx, "album", &album_id.to_string(), "delete", None).await?];
    seqs.extend(prune_artist(tx, album.artist_id).await?);
    Ok(seqs)
}

fn release_type(probed: &Probed) -> String {
    let has_album = probed
        .album
        .as_deref()
        .is_some_and(|album| !album.trim().is_empty());
    if !has_album {
        return "single".to_owned();
    }
    let Some(value) = probed.release_type.as_deref() else {
        return "album".to_owned();
    };
    let value = value.trim().to_ascii_lowercase();
    match value.as_str() {
        "album" | "single" | "ep" | "compilation" | "other" => value,
        _ => "album".to_owned(),
    }
}

struct TrackValues {
    album_id: Id,
    title: String,
    sort_title: String,
    disc_no: i64,
    track_no: Option<i64>,
    duration_ms: i64,
    path: String,
    size: i64,
    mtime: i64,
    content_hash: Vec<u8>,
    format: String,
    sample_rate: i64,
    channels: i64,
    bitrate: Option<i64>,
    rg_track_gain: Option<f64>,
    rg_track_peak: Option<f64>,
    rg_album_gain: Option<f64>,
    rg_album_peak: Option<f64>,
    mbid: Option<String>,
    isrc: Option<String>,
    genre: Option<String>,
    has_lyrics: i64,
    artwork_id: Option<Id>,
}

async fn write_file(
    state: &AppState,
    file: &InspectedFile,
    existing_id: Option<Id>,
    rename_id: Option<Id>,
) -> anyhow::Result<WriteOutcome> {
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    let mut seqs = Vec::new();
    let embedded_id = match &file.embedded_art {
        Some(art) => Some(upsert_artwork(&mut tx, art, now).await?),
        None => None,
    };
    let cover_id = match &file.cover_art {
        Some(art) => Some(upsert_artwork(&mut tx, art, now).await?),
        None => None,
    };
    let mut artist_names: Vec<String> = file
        .probed
        .artists
        .iter()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    if artist_names.is_empty()
        && let Some(album_artist) = file
            .probed
            .album_artist
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
    {
        artist_names.push(album_artist.to_owned());
    }
    if artist_names.is_empty() {
        artist_names.push("Unknown Artist".to_owned());
    }
    let first_artist = artist_names.first().context("a track has an artist")?;
    let title = {
        let title = file.probed.title.trim();
        if title.is_empty() {
            "Unknown".to_owned()
        } else {
            title.to_owned()
        }
    };
    let album_title_raw = file
        .probed
        .album
        .as_deref()
        .map(str::trim)
        .filter(|album| !album.is_empty());
    let album_title = album_title_raw.unwrap_or(&title).to_owned();
    let album_artist_name = file
        .probed
        .album_artist
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(|| first_artist.clone(), str::to_owned);
    let album_artist_is_first =
        matching::normalize_name(&album_artist_name) == matching::normalize_name(first_artist);
    let album_artist_mbid = if album_artist_is_first {
        file.probed.artist_mbid.clone()
    } else {
        file.probed.album_artist_mbid.clone()
    };
    let mut artist_ids = Vec::with_capacity(artist_names.len());
    for (index, name) in artist_names.iter().enumerate() {
        let mbid = if index == 0 {
            file.probed.artist_mbid.as_deref()
        } else if matching::normalize_name(name) == matching::normalize_name(&album_artist_name) {
            file.probed.album_artist_mbid.as_deref()
        } else {
            None
        };
        let (id, seq) = upsert_artist(&mut tx, name, mbid, now).await?;
        if let Some(seq) = seq {
            seqs.push(seq);
        }
        artist_ids.push(id);
    }
    let credited = artist_names.iter().zip(&artist_ids).find(|(name, _)| {
        matching::normalize_name(name) == matching::normalize_name(&album_artist_name)
    });
    let album_artist_id = if let Some((_, id)) = credited {
        *id
    } else {
        let (id, seq) = upsert_artist(
            &mut tx,
            &album_artist_name,
            album_artist_mbid.as_deref(),
            now,
        )
        .await?;
        if let Some(seq) = seq {
            seqs.push(seq);
        }
        id
    };
    let album_match_key = matching::album_key(&album_artist_name, &album_title);
    let album_mbid = matching::clean_mbid(file.probed.album_mbid.as_deref());
    let release_type = Some(release_type(&file.probed));
    let existing_album = sqlx::query!(
        r#"SELECT id AS "id!: Id", title, sort_title,
                  artist_id AS "artist_id!: Id", year, release_type, mbid,
                  artwork_id AS "artwork_id: Id", match_key
           FROM albums WHERE match_key IN (?, ?) ORDER BY match_key = ? DESC LIMIT 1"#,
        album_match_key,
        album_mbid,
        album_match_key
    )
    .fetch_optional(&mut *tx)
    .await?;
    let existing_album = existing_album.map(|row| AlbumRow {
        id: row.id,
        title: row.title,
        sort_title: row.sort_title,
        artist_id: row.artist_id,
        year: row.year,
        release_type: row.release_type,
        mbid: row.mbid,
        artwork_id: row.artwork_id,
        match_key: row.match_key,
    });
    let album_mbid = existing_album
        .as_ref()
        .and_then(|album| album.mbid.clone())
        .or(album_mbid);
    let album_was_inserted = existing_album.is_none();
    let album_id = if let Some(album) = &existing_album {
        album.id
    } else {
        let id = Id::new();
        let initial_artwork = cover_id;
        sqlx::query!(
            "INSERT INTO albums (id, title, sort_title, artist_id, year, release_type, mbid,
                                 match_key, artwork_id, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            id,
            album_title,
            album_title,
            album_artist_id,
            file.probed.year,
            release_type,
            album_mbid,
            album_match_key,
            initial_artwork,
            now,
            now
        )
        .execute(&mut *tx)
        .await?;
        id
    };
    let existing_id = if existing_id.is_none() && rename_id.is_none() {
        sqlx::query_scalar!(
            r#"SELECT id AS "id!: Id" FROM tracks WHERE path = ?"#,
            file.rel_path
        )
        .fetch_optional(&mut *tx)
        .await?
    } else {
        existing_id
    };
    let track_id = rename_id.or(existing_id).unwrap_or_default();
    let existing_track = fetch_track_row(&mut tx, track_id).await?;
    let track_artwork_id = embedded_id.or(cover_id);
    let has_lyrics = i64::from(file.lyrics.is_some());
    let values = TrackValues {
        album_id,
        title: title.clone(),
        sort_title: title,
        disc_no: file.probed.disc_no.max(1),
        track_no: file.probed.track_no,
        duration_ms: file.probed.duration_ms,
        path: file.rel_path.clone(),
        size: file.size,
        mtime: file.mtime,
        content_hash: file.content_hash.clone(),
        format: file.probed.format.clone(),
        sample_rate: file.probed.sample_rate,
        channels: file.probed.channels,
        bitrate: file.probed.bitrate,
        rg_track_gain: file.probed.rg_track_gain,
        rg_track_peak: file.probed.rg_track_peak,
        rg_album_gain: file.probed.rg_album_gain,
        rg_album_peak: file.probed.rg_album_peak,
        mbid: file
            .probed
            .mbid
            .clone()
            .map(|value| value.trim().to_owned()),
        isrc: file.probed.isrc.clone(),
        genre: file.probed.genre.clone(),
        has_lyrics,
        artwork_id: track_artwork_id,
    };
    let old_artist_ids = if existing_track.is_some() {
        existing_artist_ids(&mut tx, track_id).await?
    } else {
        Vec::new()
    };
    let artists_changed = old_artist_ids != artist_ids;
    let track_changed = match &existing_track {
        Some(row) => {
            row.album_id != values.album_id
                || row.title != values.title
                || row.sort_title != values.sort_title
                || row.disc_no != values.disc_no
                || row.track_no != values.track_no
                || row.duration_ms != values.duration_ms
                || row.path != values.path
                || row.size != values.size
                || row.mtime != values.mtime
                || row.content_hash != values.content_hash
                || row.format != values.format
                || row.sample_rate != values.sample_rate
                || row.channels != values.channels
                || row.bitrate != values.bitrate
                || row.rg_track_gain != values.rg_track_gain
                || row.rg_track_peak != values.rg_track_peak
                || row.rg_album_gain != values.rg_album_gain
                || row.rg_album_peak != values.rg_album_peak
                || row.mbid != values.mbid
                || row.isrc != values.isrc
                || row.genre != values.genre
                || row.has_lyrics != values.has_lyrics
                || row.artwork_id != values.artwork_id
                || artists_changed
        }
        None => true,
    };
    if track_changed {
        if let Some(row) = &existing_track {
            sqlx::query!(
                "UPDATE tracks SET album_id = ?, title = ?, sort_title = ?, disc_no = ?,
                 track_no = ?, duration_ms = ?, path = ?, size = ?, mtime = ?, content_hash = ?,
                 format = ?, sample_rate = ?, channels = ?, bitrate = ?, rg_track_gain = ?,
                 rg_track_peak = ?, rg_album_gain = ?, rg_album_peak = ?, mbid = ?, isrc = ?,
                 genre = ?, has_lyrics = ?, artwork_id = ?, updated_at = ?
                 WHERE id = ?",
                values.album_id,
                values.title,
                values.sort_title,
                values.disc_no,
                values.track_no,
                values.duration_ms,
                values.path,
                values.size,
                values.mtime,
                values.content_hash,
                values.format,
                values.sample_rate,
                values.channels,
                values.bitrate,
                values.rg_track_gain,
                values.rg_track_peak,
                values.rg_album_gain,
                values.rg_album_peak,
                values.mbid,
                values.isrc,
                values.genre,
                values.has_lyrics,
                values.artwork_id,
                now,
                track_id
            )
            .execute(&mut *tx)
            .await?;
            if row.album_id != values.album_id {
                seqs.extend(prune_album(&mut tx, row.album_id).await?);
            }
        } else {
            sqlx::query!(
                "INSERT INTO tracks (id, album_id, title, sort_title, disc_no, track_no,
                 duration_ms, path, size, mtime, content_hash, format, sample_rate, channels,
                 bitrate, rg_track_gain, rg_track_peak, rg_album_gain, rg_album_peak, mbid, isrc,
                 genre, has_lyrics, artwork_id, added_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                track_id,
                values.album_id,
                values.title,
                values.sort_title,
                values.disc_no,
                values.track_no,
                values.duration_ms,
                values.path,
                values.size,
                values.mtime,
                values.content_hash,
                values.format,
                values.sample_rate,
                values.channels,
                values.bitrate,
                values.rg_track_gain,
                values.rg_track_peak,
                values.rg_album_gain,
                values.rg_album_peak,
                values.mbid,
                values.isrc,
                values.genre,
                values.has_lyrics,
                values.artwork_id,
                now,
                now
            )
            .execute(&mut *tx)
            .await?;
        }
        if artists_changed {
            sqlx::query!("DELETE FROM track_artists WHERE track_id = ?", track_id)
                .execute(&mut *tx)
                .await?;
            for (position, artist_id) in artist_ids.iter().enumerate() {
                let position = i64::try_from(position).unwrap_or(i64::MAX);
                sqlx::query!(
                    "INSERT INTO track_artists (track_id, artist_id, position) VALUES (?, ?, ?)",
                    track_id,
                    artist_id,
                    position
                )
                .execute(&mut *tx)
                .await?;
            }
            for old_id in old_artist_ids {
                if !artist_ids.contains(&old_id) {
                    seqs.extend(prune_artist(&mut tx, old_id).await?);
                }
            }
        }
    }
    let existing_lyrics = sqlx::query!(
        "SELECT synced, body, source FROM lyrics WHERE track_id = ?",
        track_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    match (&file.lyrics, existing_lyrics) {
        (Some(lyrics), Some(row)) => {
            let synced = i64::from(lyrics.synced);
            if row.synced != synced || row.body != lyrics.body || row.source != lyrics.source {
                sqlx::query!(
                    "INSERT INTO lyrics (track_id, synced, body, source, updated_at)
                     VALUES (?, ?, ?, ?, ?)
                     ON CONFLICT(track_id) DO UPDATE SET synced = excluded.synced,
                     body = excluded.body, source = excluded.source, updated_at = excluded.updated_at",
                    track_id,
                    synced,
                    lyrics.body,
                    lyrics.source,
                    now
                )
                .execute(&mut *tx)
                .await?;
            }
        }
        (Some(lyrics), None) => {
            let synced = i64::from(lyrics.synced);
            sqlx::query!(
                "INSERT INTO lyrics (track_id, synced, body, source, updated_at)
                 VALUES (?, ?, ?, ?, ?)",
                track_id,
                synced,
                lyrics.body,
                lyrics.source,
                now
            )
            .execute(&mut *tx)
            .await?;
        }
        (None, Some(_)) => {
            sqlx::query!("DELETE FROM lyrics WHERE track_id = ?", track_id)
                .execute(&mut *tx)
                .await?;
        }
        (None, None) => {}
    }
    let final_album_artwork = if cover_id.is_some() {
        cover_id
    } else {
        sqlx::query_scalar!(
            r#"SELECT artwork_id AS "artwork_id!: Id" FROM tracks
               WHERE album_id = ? AND artwork_id IS NOT NULL
               ORDER BY disc_no, track_no, id LIMIT 1"#,
            album_id
        )
        .fetch_optional(&mut *tx)
        .await?
    };
    let album_changed = match &existing_album {
        Some(album) => {
            album.title != album_title
                || album.sort_title != album_title
                || album.artist_id != album_artist_id
                || album.year != file.probed.year
                || album.release_type != release_type
                || album.mbid != album_mbid
                || album.artwork_id != final_album_artwork
                || album.match_key != album_match_key
        }
        None => true,
    };
    if album_changed {
        if !album_was_inserted {
            sqlx::query!(
                "UPDATE albums SET title = ?, sort_title = ?, artist_id = ?, year = ?,
                 release_type = ?, mbid = ?, match_key = ?, artwork_id = ?, updated_at = ?
                 WHERE id = ?",
                album_title,
                album_title,
                album_artist_id,
                file.probed.year,
                release_type,
                album_mbid,
                album_match_key,
                final_album_artwork,
                now,
                album_id
            )
            .execute(&mut *tx)
            .await?;
        } else if final_album_artwork != cover_id {
            sqlx::query!(
                "UPDATE albums SET artwork_id = ? WHERE id = ?",
                final_album_artwork,
                album_id
            )
            .execute(&mut *tx)
            .await?;
        }
        let album_text = format!("{album_title} {album_artist_name}");
        search::index_entity(&mut tx, "album", album_id, &album_text).await?;
        seqs.push(changes::record(&mut tx, "album", &album_id.to_string(), "upsert", None).await?);
    }
    if track_changed {
        let track_text = format!(
            "{} {} {}",
            values.title,
            artist_names.join(" "),
            album_title
        );
        search::index_entity(&mut tx, "track", track_id, &track_text).await?;
        seqs.push(changes::record(&mut tx, "track", &track_id.to_string(), "upsert", None).await?);
    }
    tx.commit().await?;
    Ok(WriteOutcome {
        track_id: Some(track_id),
        changed: track_changed || album_changed,
        seq: max_seq(&seqs),
    })
}

pub async fn remove_track(state: &AppState, track_id: Id) -> anyhow::Result<bool> {
    let path = sqlx::query_scalar!("SELECT path FROM tracks WHERE id = ?", track_id)
        .fetch_optional(&state.db.reader)
        .await?;
    let Some(path) = path else {
        return Ok(false);
    };
    let file = state.config.music_dir.join(path);
    for path in [layout::lyrics_sidecar_path(&file), file] {
        match tokio::fs::remove_file(&path).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(error).with_context(|| format!("remove {}", path.display()));
            }
            _ => {}
        }
    }
    if let Some(seq) = delete_track(state, track_id).await?.seq {
        state.bus.changed(seq, None);
    }
    Ok(true)
}

async fn delete_track(state: &AppState, track_id: Id) -> anyhow::Result<WriteOutcome> {
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    let row = sqlx::query!(
        r#"SELECT album_id AS "album_id!: Id" FROM tracks WHERE id = ?"#,
        track_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(WriteOutcome {
            track_id: None,
            changed: false,
            seq: None,
        });
    };
    sqlx::query!("DELETE FROM tracks WHERE id = ?", track_id)
        .execute(&mut *tx)
        .await?;
    search::remove_entity(&mut tx, "track", track_id).await?;
    let mut seqs =
        vec![changes::record(&mut tx, "track", &track_id.to_string(), "delete", None).await?];
    seqs.extend(prune_album(&mut tx, row.album_id).await?);
    tx.commit().await?;
    Ok(WriteOutcome {
        track_id: None,
        changed: true,
        seq: max_seq(&seqs),
    })
}

async fn update_progress(
    state: &AppState,
    runtime: &LibraryRuntime,
    last_publish: &mut Instant,
    change: impl FnOnce(&mut ScanStatus),
) {
    let snapshot = {
        let mut inner = runtime.inner.lock().await;
        change(&mut inner.status);
        inner.status.clone()
    };
    if last_publish.elapsed() >= Duration::from_millis(500) {
        state.bus.publish(Event::Scan { status: snapshot });
        *last_publish = Instant::now();
    }
}

async fn run_scan(state: &AppState, runtime: &LibraryRuntime, job: &ScanJob) -> anyhow::Result<()> {
    let music_dir = state.config.music_dir.clone();
    let data_dir = state.config.data_dir.clone();
    let roots = job.roots.clone();
    let music_for_walk = music_dir.clone();
    let (files, walk_errors) =
        tokio::task::spawn_blocking(move || walk_files(&music_for_walk, roots.as_deref()))
            .await
            .map_err(|error| anyhow!("scan walk failed: {error}"))?;
    let mut last_publish = Instant::now()
        .checked_sub(Duration::from_millis(500))
        .unwrap_or_else(Instant::now);
    if !walk_errors.is_empty() {
        update_progress(state, runtime, &mut last_publish, |status| {
            status.errors.extend(walk_errors);
        })
        .await;
    }
    let scope_prefixes = job.roots.as_ref().map(|roots| {
        roots
            .iter()
            .map(|root| relative_scope(&music_dir, root))
            .collect::<Vec<_>>()
    });
    let discovered: HashSet<String> = files.iter().map(|(rel, _)| rel.clone()).collect();
    let existing = load_existing_tracks(state).await?;
    let existing_by_path: HashMap<String, ExistingTrack> = existing
        .iter()
        .map(|track| (track.path.clone(), track.clone()))
        .collect();
    let mut missing_by_hash: HashMap<Vec<u8>, Vec<ExistingTrack>> = HashMap::new();
    for track in &existing {
        if !discovered.contains(&track.path) && in_scope(&track.path, scope_prefixes.as_deref()) {
            missing_by_hash
                .entry(track.content_hash.clone())
                .or_default()
                .push(track.clone());
        }
    }
    for tracks in missing_by_hash.values_mut() {
        tracks.sort_by_key(|track| track.id);
    }
    let mut recovered = HashSet::new();
    let mut files_changed = 0i64;
    let mut pending_change: Option<i64> = None;
    let mut last_change_publish = Instant::now()
        .checked_sub(Duration::from_millis(250))
        .unwrap_or_else(Instant::now);
    let publish_change = |state: &AppState, pending: &mut Option<i64>, last: &mut Instant| {
        if let Some(seq) = pending.take() {
            if last.elapsed() >= Duration::from_millis(250) {
                state.bus.changed(seq, None);
                *last = Instant::now();
            } else {
                *pending = Some(seq);
            }
        }
    };
    for (rel_path, abs_path) in files {
        update_progress(state, runtime, &mut last_publish, |status| {
            status.files_seen += 1;
        })
        .await;
        let metadata = tokio::task::spawn_blocking(move || std::fs::metadata(&abs_path))
            .await
            .map_err(|error| anyhow!("scan metadata task: {error}"))?;
        let metadata = match metadata {
            Ok(metadata) => metadata,
            Err(error) => {
                update_progress(state, runtime, &mut last_publish, |status| {
                    status.errors.push(ScanError {
                        path: rel_path,
                        message: error.to_string(),
                    });
                })
                .await;
                continue;
            }
        };
        let size = i64::try_from(metadata.len()).unwrap_or(i64::MAX);
        let mtime = mtime_ms(&metadata);
        let existing_path = existing_by_path.get(&rel_path);
        if !job.force
            && let Some(track) = existing_path
            && track.size == size
            && track.mtime == mtime
        {
            continue;
        }
        let abs_for_inspect = music_dir.join(&rel_path);
        let rel_for_inspect = rel_path.clone();
        let data_for_inspect = data_dir.clone();
        let inspected = tokio::task::spawn_blocking(move || {
            inspect_file(
                &abs_for_inspect,
                rel_for_inspect,
                size,
                mtime,
                &data_for_inspect,
            )
        })
        .await
        .map_err(|error| anyhow!("scan inspect task: {error}"))?;
        let file = match inspected {
            Ok(file) => file,
            Err(error) => {
                update_progress(state, runtime, &mut last_publish, |status| {
                    status.errors.push(ScanError {
                        path: rel_path,
                        message: error.to_string(),
                    });
                })
                .await;
                continue;
            }
        };
        let rename_id = if existing_path.is_none() {
            take_recovered(&mut missing_by_hash, &file.content_hash, &mut recovered)
        } else {
            None
        };
        let outcome =
            write_file(state, &file, existing_path.map(|track| track.id), rename_id).await?;
        if outcome.changed {
            files_changed += 1;
            update_progress(state, runtime, &mut last_publish, |status| {
                status.files_changed = files_changed;
            })
            .await;
        }
        if let Some(seq) = outcome.seq {
            pending_change = Some(pending_change.map_or(seq, |old| old.max(seq)));
            publish_change(state, &mut pending_change, &mut last_change_publish);
        }
    }
    for tracks in missing_by_hash.into_values() {
        for track in tracks {
            if recovered.contains(&track.id) {
                continue;
            }
            let outcome = delete_track(state, track.id).await?;
            if outcome.changed {
                files_changed += 1;
                update_progress(state, runtime, &mut last_publish, |status| {
                    status.files_changed = files_changed;
                })
                .await;
            }
            if let Some(seq) = outcome.seq {
                pending_change = Some(pending_change.map_or(seq, |old| old.max(seq)));
                publish_change(state, &mut pending_change, &mut last_change_publish);
            }
        }
    }
    if let Some(seq) = prune_unused_artists(state).await? {
        pending_change = Some(seq);
    }
    if let Some(seq) = pending_change.take() {
        state.bus.changed(seq, None);
    }
    Ok(())
}

async fn prune_unused_artists(state: &AppState) -> anyhow::Result<Option<i64>> {
    let mut writer = state.db.writer.lock().await;
    let mut tx = writer.begin().await?;
    let unused = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM artists
           WHERE id NOT IN (SELECT artist_id FROM track_artists)
             AND id NOT IN (SELECT artist_id FROM albums)"#
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut seqs = Vec::new();
    for id in unused {
        seqs.extend(prune_artist(&mut tx, id).await?);
    }
    tx.commit().await?;
    Ok(max_seq(&seqs))
}

pub async fn import_file(state: &AppState, path: &Path, added_by: Id) -> anyhow::Result<Id> {
    let music_dir = state.config.music_dir.clone();
    let abs_path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        music_dir.join(path)
    };
    let relative = relative_path(&music_dir, &abs_path);
    let metadata = tokio::task::spawn_blocking({
        let path = abs_path.clone();
        move || std::fs::metadata(path)
    })
    .await
    .map_err(|error| anyhow!("import metadata task: {error}"))?
    .with_context(|| format!("metadata {}", abs_path.display()))?;
    let size = i64::try_from(metadata.len()).unwrap_or(i64::MAX);
    let mtime = mtime_ms(&metadata);
    let data_dir = state.config.data_dir.clone();
    let path_for_inspect = abs_path.clone();
    let rel_for_inspect = relative.clone();
    let file = tokio::task::spawn_blocking(move || {
        inspect_file(&path_for_inspect, rel_for_inspect, size, mtime, &data_dir)
    })
    .await
    .map_err(|error| anyhow!("import inspect task: {error}"))??;
    let existing = sqlx::query!(
        r#"SELECT id AS "id!: Id", content_hash FROM tracks WHERE path = ?"#,
        relative
    )
    .fetch_optional(&state.db.reader)
    .await?;
    let existing_id = existing.as_ref().map(|row| row.id);
    let rename_id = if existing_id.is_none() {
        let content_hash: &[u8] = &file.content_hash;
        let candidates = sqlx::query!(
            r#"SELECT id AS "id!: Id", path FROM tracks WHERE content_hash = ?"#,
            content_hash
        )
        .fetch_all(&state.db.reader)
        .await?;
        let mut found = None;
        for row in candidates {
            if !music_dir.join(&row.path).exists() {
                found = Some(row.id);
                break;
            }
        }
        found
    } else {
        None
    };
    let outcome = write_file(state, &file, existing_id, rename_id).await?;
    if let Some(seq) = outcome.seq {
        state.bus.changed(seq, None);
    }
    let track_id = outcome
        .track_id
        .ok_or_else(|| anyhow!("import did not produce a track id"))?;
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "UPDATE tracks SET added_by = ? WHERE id = ? AND added_by IS NULL",
        added_by,
        track_id
    )
    .execute(&mut *writer)
    .await?;
    Ok(track_id)
}
