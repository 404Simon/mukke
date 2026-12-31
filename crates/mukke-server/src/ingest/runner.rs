use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::{Duration, Instant};

use mukke_api::Id;
use mukke_api::ingest::IngestStatus;
use tokio::sync::Mutex;
use tokio::time::sleep;

use crate::app::AppState;
use crate::bus::Event;
use crate::time::now_ms;

use super::cancel::Cancel;
use super::clients::Clients;
use super::pipeline::{self, JobError};
use super::quota::RunningUploads;
use super::soundcloud;
use super::store::{self, ClaimedJob};

const PUBLISH_INTERVAL: Duration = Duration::from_millis(250);
const FAILED_RETENTION_MS: i64 = 24 * 60 * 60 * 1000;

pub struct IngestRuntime {
    pub clients: Clients,
    cancellations: Mutex<HashMap<Id, Cancel>>,
    notify: tokio::sync::Notify,
    pub(super) soundcloud: tokio::sync::Notify,
    pub(super) uploads: Arc<RunningUploads>,
    publish_times: StdMutex<HashMap<Id, Instant>>,
    started: Mutex<bool>,
}

static RUNTIMES: OnceLock<StdMutex<HashMap<std::path::PathBuf, Arc<IngestRuntime>>>> =
    OnceLock::new();

pub(super) fn runtime(state: &AppState) -> Arc<IngestRuntime> {
    let map = RUNTIMES.get_or_init(|| StdMutex::new(HashMap::new()));
    let mut map = map.lock().expect("ingest runtimes lock");
    map.entry(state.paths.data.clone())
        .or_insert_with(|| {
            Arc::new(IngestRuntime {
                clients: Clients::new(&state.paths.data),
                cancellations: Mutex::new(HashMap::new()),
                notify: tokio::sync::Notify::new(),
                soundcloud: tokio::sync::Notify::new(),
                uploads: Arc::default(),
                publish_times: StdMutex::new(HashMap::new()),
                started: Mutex::new(false),
            })
        })
        .clone()
}

pub(super) fn wake(runtime: &IngestRuntime) {
    runtime.notify.notify_waiters();
}

pub(super) async fn cancel_running(runtime: &IngestRuntime, job_id: Id) -> Option<Cancel> {
    runtime.cancellations.lock().await.get(&job_id).cloned()
}

pub(super) async fn publish_job(
    state: &AppState,
    runtime: &IngestRuntime,
    user_id: Id,
    job_id: Id,
    force: bool,
) {
    loop {
        let wait = {
            let mut times = runtime
                .publish_times
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let now = Instant::now();
            if let Some(last) = times.get(&job_id) {
                let elapsed = now.duration_since(*last);
                if elapsed < PUBLISH_INTERVAL {
                    if !force {
                        return;
                    }
                    Some(PUBLISH_INTERVAL.saturating_sub(elapsed))
                } else {
                    times.insert(job_id, now);
                    None
                }
            } else {
                times.insert(job_id, now);
                None
            }
        };
        if let Some(delay) = wait {
            sleep(delay).await;
            continue;
        }
        break;
    }
    if let Ok(Some(job)) = store::load_job(state, job_id).await {
        state.bus.publish(Event::Job {
            user_id,
            job: Box::new(job),
        });
    }
}

fn job_dir(state: &AppState, job_id: Id) -> std::path::PathBuf {
    state.paths.ingest().join(job_id.to_string())
}

fn remove_job_dir(state: &AppState, job_id: Id) {
    let dir = job_dir(state, job_id);
    if let Err(error) = std::fs::remove_dir_all(&dir)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, path = %dir.display(), "remove ingest dir failed");
    }
}

async fn cleanup_expired_failed(state: &AppState) -> anyhow::Result<()> {
    let cutoff = now_ms() - FAILED_RETENTION_MS;
    for job_id in store::expired_failed_jobs(state, cutoff).await? {
        remove_job_dir(state, job_id);
    }
    Ok(())
}

async fn run_claimed(
    state: &AppState,
    runtime: &Arc<IngestRuntime>,
    job: ClaimedJob,
) -> anyhow::Result<()> {
    let _guard = crate::ops::IngestGuard::new();
    let cancel = Cancel::new();
    runtime
        .cancellations
        .lock()
        .await
        .insert(job.id, cancel.clone());
    let dir = job_dir(state, job.id);
    let dir_result = tokio::fs::create_dir_all(&dir).await;
    if let Err(error) = dir_result {
        store::finish_job(
            state,
            job.id,
            IngestStatus::Failed,
            None,
            0.0,
            Some(&error.to_string()),
        )
        .await?;
        publish_job(state, runtime, job.user_id, job.id, true).await;
        runtime.cancellations.lock().await.remove(&job.id);
        return Ok(());
    }
    if let Some(stored) = store::load_job(state, job.id).await.ok().flatten()
        && stored.status != IngestStatus::Running
    {
        runtime.cancellations.lock().await.remove(&job.id);
        return Ok(());
    }
    publish_job(state, runtime, job.user_id, job.id, false).await;
    let result = pipeline::execute(state, runtime, &job, &cancel, &dir).await;
    let current = store::load_job(state, job.id).await.ok().flatten();
    match result {
        Ok(status) => {
            store::finish_job(state, job.id, status, None, 1.0, None).await?;
            remove_job_dir(state, job.id);
            publish_job(state, runtime, job.user_id, job.id, true).await;
        }
        Err(JobError::Cancelled) => {
            store::cancel_open_items(state, job.id).await?;
            let progress = current.as_ref().map_or(0.0, |job| job.progress);
            remove_job_dir(state, job.id);
            store::finish_job(state, job.id, IngestStatus::Cancelled, None, progress, None).await?;
            publish_job(state, runtime, job.user_id, job.id, true).await;
        }
        Err(JobError::Failed(message)) => {
            let progress = current.as_ref().map_or(0.0, |job| job.progress);
            let last_stage = current.as_ref().and_then(|job| job.stage);
            store::fail_open_items(state, job.id, &message).await?;
            store::finish_job(
                state,
                job.id,
                IngestStatus::Failed,
                last_stage,
                progress,
                Some(&message),
            )
            .await?;
            publish_job(state, runtime, job.user_id, job.id, true).await;
        }
        Err(JobError::ShuttingDown) => {}
    }
    runtime.cancellations.lock().await.remove(&job.id);
    runtime
        .publish_times
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&job.id);
    Ok(())
}

async fn worker(state: AppState, runtime: Arc<IngestRuntime>) {
    loop {
        while !crate::ops::shutdown_requested() {
            match store::claim_next_job(&state).await {
                Ok(Some(job)) => {
                    if let Err(error) = run_claimed(&state, &runtime, job).await {
                        tracing::error!(%error, "ingest job failed to finalize");
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    tracing::error!(%error, "claim ingest job failed");
                    sleep(Duration::from_millis(500)).await;
                    break;
                }
            }
        }
        if crate::ops::shutdown_requested() {
            break;
        }
        tokio::select! {
            () = runtime.notify.notified() => {}
            () = sleep(Duration::from_millis(250)) => {}
            () = crate::ops::shutdown_requested_future() => break,
        }
    }
}

pub async fn start(state: &AppState) -> anyhow::Result<()> {
    std::fs::create_dir_all(state.paths.ingest())?;
    let runtime = runtime(state);
    {
        let mut started = runtime.started.lock().await;
        if *started {
            return Ok(());
        }
        *started = true;
    }
    store::reset_running_jobs(state).await?;
    let workers = state.config.ingest_workers.max(1);
    for _ in 0..workers {
        let state_clone = state.clone();
        let runtime_clone = Arc::clone(&runtime);
        tokio::spawn(async move {
            worker(state_clone, runtime_clone).await;
        });
    }
    tokio::spawn(soundcloud::run(state.clone(), Arc::clone(&runtime)));
    let state_cleanup = state.clone();
    tokio::spawn(async move {
        if let Err(error) = cleanup_expired_failed(&state_cleanup).await {
            tracing::warn!(%error, "cleanup ingest failed jobs failed");
        }
        let mut interval = tokio::time::interval(Duration::from_secs(60 * 60));
        interval.tick().await;
        loop {
            interval.tick().await;
            if let Err(error) = cleanup_expired_failed(&state_cleanup).await {
                tracing::warn!(%error, "cleanup ingest failed jobs failed");
            }
        }
    });
    if state.config.ytdlp_auto_update {
        let clients = runtime.clients.clone();
        tokio::spawn(async move {
            let cancel = Cancel::new();
            loop {
                if let Err(error) = clients.ytdlp.update(&cancel).await {
                    tracing::warn!(%error, "yt-dlp update failed");
                }
                sleep(Duration::from_secs(24 * 60 * 60)).await;
            }
        });
    }
    let shutdown_runtime = Arc::clone(&runtime);
    tokio::spawn(async move {
        crate::ops::shutdown_requested_future().await;
        sleep(Duration::from_secs(20)).await;
        let cancellations: Vec<Cancel> = shutdown_runtime
            .cancellations
            .lock()
            .await
            .values()
            .cloned()
            .collect();
        for cancel in cancellations {
            cancel.cancel();
        }
    });
    wake(&runtime);
    Ok(())
}

pub fn job_directory(state: &AppState, job_id: Id) -> std::path::PathBuf {
    job_dir(state, job_id)
}
