#![expect(clippy::cast_precision_loss)]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant, UNIX_EPOCH};

use axum::body::Body;
use axum::extract::{MatchedPath, Request};
use axum::http::{Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use metrics_exporter_prometheus::{Matcher, PrometheusBuilder, PrometheusHandle};
use mukke_api::entities::DeviceClient;
use mukke_api::ingest::IngestStatus;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

use crate::app::{AppState, Paths};
use crate::error::ApiError;
use crate::ingest::cancel::Cancel;

const SECONDS: [f64; 13] = [
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0,
];
const JOB_SECONDS: [f64; 12] = [
    0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0,
];
const JOB_METRICS: [&str; 4] = [
    "mukke_dependency_duration_seconds",
    "mukke_ingest_stage_duration_seconds",
    "mukke_scan_duration_seconds",
    "mukke_transcode_duration_seconds",
];
const UPKEEP_INTERVAL: Duration = Duration::from_secs(5);

static PROMETHEUS: OnceLock<Option<PrometheusHandle>> = OnceLock::new();

fn install() -> anyhow::Result<PrometheusHandle> {
    let builder = JOB_METRICS.iter().try_fold(
        PrometheusBuilder::new().set_buckets(&SECONDS)?,
        |builder, name| {
            builder.set_buckets_for_metric(Matcher::Full((*name).to_owned()), &JOB_SECONDS)
        },
    )?;
    Ok(builder.install_recorder()?)
}

fn handle() -> Option<&'static PrometheusHandle> {
    PROMETHEUS
        .get_or_init(|| {
            install()
                .inspect_err(|error| tracing::warn!(%error, "metrics recorder unavailable"))
                .ok()
        })
        .as_ref()
}

pub(crate) fn init() {
    if handle().is_none() {
        return;
    }
    metrics::gauge!("mukke_build_info", "version" => super::VERSION, "commit" => super::COMMIT)
        .set(1.0);
    for client in [
        DeviceClient::Web,
        DeviceClient::Desktop,
        DeviceClient::Android,
    ] {
        metrics::gauge!("mukke_open_sockets", "client" => client.as_str()).increment(0.0);
        metrics::gauge!("mukke_listeners", "client" => client.as_str()).increment(0.0);
    }
    for completed in ["true", "false"] {
        metrics::counter!("mukke_plays_total", "completed" => completed).increment(0);
    }
    metrics::counter!("mukke_played_milliseconds_total").increment(0);
    for status in [
        IngestStatus::Done,
        IngestStatus::Failed,
        IngestStatus::Duplicate,
        IngestStatus::Cancelled,
    ] {
        metrics::counter!("mukke_ingest_jobs_finished_total", "status" => status.as_str())
            .increment(0);
    }
    for cache in ["hit", "miss"] {
        metrics::counter!("mukke_transcode_requests_total", "cache" => cache).increment(0);
    }
}

pub(crate) fn start_upkeep() {
    tokio::spawn(async {
        loop {
            tokio::time::sleep(UPKEEP_INTERVAL).await;
            if let Some(handle) = handle() {
                handle.run_upkeep();
            }
        }
    });
}

pub struct LogMetrics;

impl<S: Subscriber> Layer<S> for LogMetrics {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        let level = match *event.metadata().level() {
            Level::ERROR => "error",
            Level::WARN => "warn",
            _ => return,
        };
        metrics::counter!(
            "mukke_log_messages_total",
            "level" => level,
            "module" => event.metadata().target()
        )
        .increment(1);
    }
}

pub(crate) async fn observe<T>(
    dependency: &str,
    cancel: &Cancel,
    work: impl Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<T> {
    let start = Instant::now();
    let result = work.await;
    let outcome = match &result {
        Ok(_) => "ok",
        Err(_) if cancel.is_cancelled() => "cancelled",
        Err(_) => "error",
    };
    metrics::histogram!(
        "mukke_dependency_duration_seconds",
        "dependency" => dependency.to_owned(),
        "outcome" => outcome
    )
    .record(start.elapsed());
    result
}

fn method_label(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        _ => "other",
    }
}

pub(crate) async fn track_request(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = method_label(req.method());
    let route = req.extensions().get::<MatchedPath>().map_or_else(
        || {
            if req.uri().path().starts_with("/api/") {
                "api".to_owned()
            } else {
                "web".to_owned()
            }
        },
        |matched| matched.as_str().to_owned(),
    );
    let response = next.run(req).await;
    metrics::counter!(
        "mukke_http_requests_total",
        "route" => route.clone(),
        "method" => method,
        "status" => response.status().as_str().to_owned()
    )
    .increment(1);
    metrics::histogram!(
        "mukke_http_request_duration_seconds",
        "route" => route,
        "method" => method
    )
    .record(start.elapsed());
    response
}

pub(crate) async fn collect(state: &AppState) -> Result<(), ApiError> {
    collect_library(state).await?;
    collect_jobs(state).await?;
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || collect_storage(&paths))
        .await
        .map_err(|error| ApiError::internal(format!("storage metrics: {error}")))?;
    metrics::gauge!("mukke_transcode_cache_limit_bytes")
        .set(state.config.transcode_cache_gb as f64 * 1024.0 * 1024.0 * 1024.0);
    metrics_process::Collector::default().collect();
    Ok(())
}

async fn collect_library(state: &AppState) -> Result<(), ApiError> {
    let library = sqlx::query!(
        r#"SELECT COUNT(*) AS "tracks!: i64",
                  COALESCE(SUM(size), 0) AS "bytes!: i64",
                  COALESCE(SUM(duration_ms), 0) AS "duration_ms!: i64",
                  (SELECT COUNT(*) FROM albums) AS "albums!: i64",
                  (SELECT COUNT(*) FROM artists) AS "artists!: i64",
                  (SELECT COUNT(*) FROM users) AS "users!: i64",
                  (SELECT COUNT(*) FROM track_embeddings) AS "analysed!: i64"
           FROM tracks"#
    )
    .fetch_one(&state.db.reader)
    .await?;
    metrics::gauge!("mukke_library_tracks").set(library.tracks as f64);
    metrics::gauge!("mukke_library_albums").set(library.albums as f64);
    metrics::gauge!("mukke_library_artists").set(library.artists as f64);
    metrics::gauge!("mukke_library_bytes").set(library.bytes as f64);
    metrics::gauge!("mukke_library_duration_seconds").set(library.duration_ms as f64 / 1000.0);
    metrics::gauge!("mukke_library_analysed_tracks").set(library.analysed as f64);
    metrics::gauge!("mukke_users").set(library.users as f64);
    Ok(())
}

async fn collect_jobs(state: &AppState) -> Result<(), ApiError> {
    let jobs = sqlx::query!(
        r#"SELECT COALESCE(SUM(status = 'queued'), 0) AS "queued!: i64",
                  COALESCE(SUM(status = 'running'), 0) AS "running!: i64"
           FROM ingest_jobs"#
    )
    .fetch_one(&state.db.reader)
    .await?;
    metrics::gauge!("mukke_ingest_jobs", "status" => "queued").set(jobs.queued as f64);
    metrics::gauge!("mukke_ingest_jobs", "status" => "running").set(jobs.running as f64);
    let likes = sqlx::query!(
        r#"SELECT COALESCE(SUM(status = 'waiting'), 0) AS "waiting!: i64",
                  COALESCE(SUM(status = 'imported'), 0) AS "imported!: i64",
                  COALESCE(SUM(status = 'failed'), 0) AS "failed!: i64"
           FROM soundcloud_likes"#
    )
    .fetch_one(&state.db.reader)
    .await?;
    for (status, count) in [
        ("waiting", likes.waiting),
        ("imported", likes.imported),
        ("failed", likes.failed),
    ] {
        metrics::gauge!("mukke_soundcloud_likes", "status" => status).set(count as f64);
    }
    Ok(())
}

fn collect_storage(paths: &Paths) {
    for (cache, path) in [
        ("transcode", paths.transcode_cache()),
        ("artwork", paths.artwork_cache()),
        ("waveform", paths.waveform_cache()),
        ("eternal", paths.eternal_cache()),
        ("previews", paths.previews()),
    ] {
        metrics::gauge!("mukke_cache_bytes", "cache" => cache).set(dir_size(&path) as f64);
    }
    metrics::gauge!("mukke_database_bytes").set(database_size(&paths.db()) as f64);
    for (volume, path) in [("data", &paths.data), ("music", &paths.music)] {
        if let Ok(disk) = rustix::fs::statvfs(path) {
            metrics::gauge!("mukke_disk_free_bytes", "volume" => volume)
                .set((disk.f_bavail * disk.f_frsize) as f64);
            metrics::gauge!("mukke_disk_size_bytes", "volume" => volume)
                .set((disk.f_blocks * disk.f_frsize) as f64);
        }
    }
    let backup = std::fs::metadata(paths.backup().join("mukke.db"))
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    if let Some(written) = backup {
        metrics::gauge!("mukke_last_backup_timestamp_seconds").set(written.as_secs_f64());
    }
}

pub(crate) fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_dir() {
            total = total.saturating_add(dir_size(&entry.path()));
        } else {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn database_size(path: &Path) -> u64 {
    [
        PathBuf::from(path),
        with_suffix(path, "-wal"),
        with_suffix(path, "-shm"),
    ]
    .iter()
    .filter_map(|file| std::fs::metadata(file).ok())
    .map(|metadata| metadata.len())
    .sum()
}

pub(crate) fn render() -> Result<Response, ApiError> {
    let Some(handle) = handle() else {
        return Err(ApiError::internal("metrics unavailable"));
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(handle.render()))
        .map_err(|error| ApiError::Internal(error.into()))
}
