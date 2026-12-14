use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use axum::body::Body;
use axum::extract::{MatchedPath, Request};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};

use crate::app::AppState;
use crate::error::ApiError;

const INGEST_STATUSES: [&str; 6] = [
    "queued",
    "running",
    "done",
    "failed",
    "duplicate",
    "cancelled",
];

static PROMETHEUS: OnceLock<Option<PrometheusHandle>> = OnceLock::new();

fn handle() -> Option<&'static PrometheusHandle> {
    PROMETHEUS
        .get_or_init(|| match PrometheusBuilder::new().install_recorder() {
            Ok(handle) => Some(handle),
            Err(error) => {
                tracing::warn!(%error, "metrics recorder unavailable");
                None
            }
        })
        .as_ref()
}

pub(crate) fn init() {
    let _ = handle();
}

pub(crate) async fn track_request(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().as_str().to_owned();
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
    let elapsed = start.elapsed().as_secs_f64();
    metrics::counter!(
        "mukke_http_requests_total",
        "route" => route.clone(),
        "method" => method.clone()
    )
    .increment(1);
    metrics::histogram!(
        "mukke_http_request_duration_seconds",
        "route" => route,
        "method" => method
    )
    .record(elapsed);
    response
}

#[allow(clippy::cast_precision_loss)]
pub(crate) async fn collect(state: &AppState) {
    let scan = crate::library::scan::status(state).await;
    let scan_seconds = match (scan.started_at, scan.finished_at) {
        (Some(start), Some(finished)) if finished >= start => (finished - start) as f64 / 1000.0,
        _ => 0.0,
    };
    metrics::gauge!("mukke_scan_duration_seconds").set(scan_seconds);
    metrics::gauge!("mukke_open_sockets").set(crate::realtime::open_sockets(state) as f64);
    let rows = sqlx::query!(
        r#"SELECT status AS "status!: String", COUNT(*) AS "count!: i64"
           FROM ingest_jobs GROUP BY status"#
    )
    .fetch_all(&state.db.reader)
    .await;
    let rows = match rows {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(%error, "ingest job metrics query failed");
            Vec::new()
        }
    };
    for status in INGEST_STATUSES {
        let count = rows
            .iter()
            .find(|row| row.status == status)
            .map_or(0, |row| row.count);
        metrics::gauge!("mukke_ingest_jobs", "status" => status).set(count as f64);
    }
    let cache_dir = state.paths.transcode_cache();
    let db_path = state.paths.db();
    let (cache_bytes, db_bytes) =
        tokio::task::spawn_blocking(move || (dir_size(&cache_dir), database_size(&db_path)))
            .await
            .unwrap_or((0, 0));
    metrics::gauge!("mukke_transcode_cache_bytes").set(cache_bytes as f64);
    metrics::gauge!("mukke_database_bytes").set(db_bytes as f64);
}

fn dir_size(path: &Path) -> u64 {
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
        .map_err(|_| ApiError::internal("metrics unavailable"))
}
