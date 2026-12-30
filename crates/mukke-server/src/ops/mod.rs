mod backup;
pub(crate) mod metrics;
pub(crate) mod web;

use std::net::SocketAddr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::Json;
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::response::Response;
use mukke_api::ops::VersionInfo;
use tokio::sync::{Notify, watch};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::error::ApiError;

pub use metrics::LogMetrics;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COMMIT: &str = match option_env!("MUKKE_COMMIT") {
    Some(commit) => commit,
    None => "unknown",
};
static SHUTDOWN: OnceLock<watch::Sender<bool>> = OnceLock::new();
static ACTIVE_INGEST: AtomicUsize = AtomicUsize::new(0);
static INGEST_NOTIFY: Notify = Notify::const_new();
const INGEST_GRACE: Duration = Duration::from_secs(20);

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(healthz))
        .routes(routes!(metrics))
        .routes(routes!(version))
}

#[utoipa::path(
    get,
    path = "/healthz",
    responses((status = 200, description = "ok", body = String, content_type = "text/plain", example = json!("ok"))),
    tag = "ops"
)]
async fn healthz(State(state): State<AppState>) -> Result<&'static str, ApiError> {
    sqlx::query_scalar!("SELECT 1 AS \"ok!: i64\"")
        .fetch_one(&state.db.reader)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "healthz database check failed");
            ApiError::internal("Database unavailable")
        })?;
    Ok("ok")
}

#[utoipa::path(
    get,
    path = "/metrics",
    responses((status = 200, description = "Prometheus metrics", body = String, content_type = "text/plain", example = json!("# mukke\n"))),
    tag = "ops"
)]
async fn metrics(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let ip = peer.ip();
    let trusted = ip.is_loopback() || state.config.is_trusted_proxy(ip);
    if !trusted || headers.contains_key("x-forwarded-for") {
        return Err(ApiError::forbidden(
            "Metrics are only available from trusted addresses",
        ));
    }
    metrics::collect(&state).await?;
    metrics::render()
}

#[utoipa::path(
    get,
    path = "/version",
    responses((status = 200, body = VersionInfo)),
    tag = "ops"
)]
#[allow(clippy::unused_async)]
async fn version() -> Result<Json<VersionInfo>, ApiError> {
    Ok(Json(VersionInfo {
        version: VERSION.to_owned(),
        commit: COMMIT.to_owned(),
        eternal_core_version: eternal_core_version(),
    }))
}

pub(crate) fn eternal_core_version() -> String {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION
        .get_or_init(|| {
            let mut lines = include_str!("../../../../Cargo.lock").lines();
            while let Some(line) = lines.next() {
                if line.trim() == "name = \"eternal-core\""
                    && let Some(version) = lines
                        .next()
                        .and_then(|line| line.trim().strip_prefix("version = \""))
                        .and_then(|value| value.strip_suffix('"'))
                {
                    return version.to_owned();
                }
            }
            "unknown".to_owned()
        })
        .clone()
}

#[allow(clippy::unused_async)]
pub async fn start(state: &AppState) -> anyhow::Result<()> {
    metrics::start_upkeep();
    backup::start(state);
    Ok(())
}

pub async fn backup_now(state: &AppState) -> anyhow::Result<()> {
    backup::run(state).await
}

fn shutdown_sender() -> &'static watch::Sender<bool> {
    SHUTDOWN.get_or_init(|| watch::channel(false).0)
}

pub(crate) fn shutdown_requested() -> bool {
    *shutdown_sender().borrow()
}

pub(crate) async fn shutdown_requested_future() {
    let mut receiver = shutdown_sender().subscribe();
    if *receiver.borrow() {
        return;
    }
    let _ = receiver.wait_for(|requested| *requested).await;
}

fn begin_shutdown() {
    shutdown_sender().send_modify(|requested| *requested = true);
}

pub(crate) struct IngestGuard;

impl IngestGuard {
    pub(crate) fn new() -> Self {
        ACTIVE_INGEST.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for IngestGuard {
    fn drop(&mut self) {
        ACTIVE_INGEST.fetch_sub(1, Ordering::SeqCst);
        INGEST_NOTIFY.notify_one();
    }
}

fn active_ingest() -> usize {
    ACTIVE_INGEST.load(Ordering::SeqCst)
}

pub async fn wait_for_signal() {
    #[cfg(unix)]
    {
        if let Ok(mut terminate) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

pub async fn shutdown(state: &AppState) {
    begin_shutdown();
    crate::realtime::shutdown(state).await;
    let deadline = tokio::time::Instant::now() + INGEST_GRACE;
    while active_ingest() > 0 {
        let notified = INGEST_NOTIFY.notified();
        if active_ingest() == 0 {
            break;
        }
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            tracing::warn!(
                active = active_ingest(),
                "ingest jobs still running at shutdown deadline"
            );
            break;
        }
        tokio::select! {
            () = notified => {}
            () = tokio::time::sleep(remaining) => break
        }
    }
}
