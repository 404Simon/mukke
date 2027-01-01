use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};
use std::time::Instant;

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use mukke_api::Id;
use mukke_api::media::TranscodeProfile;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::{Notify, mpsc, watch};
use tokio_stream::Stream;
use tokio_stream::wrappers::ReceiverStream;

use crate::best_effort;
use crate::error::ApiError;
use crate::media::MediaManager;
use crate::media::file;

#[derive(Clone)]
struct Progress {
    written: u64,
    done: Option<Result<(), String>>,
}

pub(crate) struct TranscodeJob {
    progress: watch::Sender<Progress>,
    cancel: Notify,
    cancelled: AtomicBool,
    waiters: AtomicUsize,
    key: String,
    temp_path: PathBuf,
    final_path: PathBuf,
    started: Instant,
}

impl TranscodeJob {
    fn record(&self, outcome: &'static str) {
        metrics::histogram!("mukke_transcode_duration_seconds", "outcome" => outcome)
            .record(self.started.elapsed());
    }
}

pub(crate) enum JoinResult {
    Cached,
    Streaming {
        job: Arc<TranscodeJob>,
        file: std::fs::File,
        subscription: Subscription,
    },
}

pub(crate) struct Subscription {
    manager: Arc<MediaManager>,
    key: String,
    job: Arc<TranscodeJob>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.manager.release(&self.key, &self.job);
    }
}

fn lock_jobs(
    mutex: &Mutex<HashMap<String, Arc<TranscodeJob>>>,
) -> MutexGuard<'_, HashMap<String, Arc<TranscodeJob>>> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn profile_parts(profile: TranscodeProfile) -> (&'static str, &'static str) {
    match profile {
        TranscodeProfile::Opus64 => ("opus-64", "64k"),
        TranscodeProfile::Opus128 => ("opus-128", "128k"),
        TranscodeProfile::Opus192 => ("opus-192", "192k"),
    }
}

pub(crate) async fn serve(
    manager: &Arc<MediaManager>,
    input: &Path,
    hash: &str,
    profile: TranscodeProfile,
    headers: &HeaderMap,
) -> Result<Response, ApiError> {
    let (profile_name, bitrate) = profile_parts(profile);
    let key = format!("{hash}-{profile_name}");
    let final_path = manager.transcode_cache.join(format!("{key}.opus"));
    let etag = format!("\"{key}\"");
    let cached = final_path.exists();
    metrics::counter!(
        "mukke_transcode_requests_total",
        "cache" => if cached { "hit" } else { "miss" }
    )
    .increment(1);
    if cached {
        touch_access(&final_path);
        return file::serve(
            &final_path,
            "audio/ogg",
            &etag,
            Some(file::IMMUTABLE),
            headers,
        )
        .await;
    }
    match manager.join_or_start(&key, &final_path, input, bitrate)? {
        JoinResult::Cached => {
            touch_access(&final_path);
            file::serve(
                &final_path,
                "audio/ogg",
                &etag,
                Some(file::IMMUTABLE),
                headers,
            )
            .await
        }
        JoinResult::Streaming {
            job,
            file,
            subscription,
        } => Ok(streaming_response(job, file, subscription)),
    }
}

impl MediaManager {
    pub(crate) fn join_or_start(
        self: &Arc<Self>,
        key: &str,
        final_path: &Path,
        input: &Path,
        bitrate: &str,
    ) -> Result<JoinResult, ApiError> {
        let mut jobs = lock_jobs(&self.jobs);
        if final_path.exists() {
            return Ok(JoinResult::Cached);
        }
        if let Some(job) = jobs.get(key).cloned() {
            let file = std::fs::File::open(&job.temp_path)?;
            job.waiters.fetch_add(1, Ordering::SeqCst);
            let subscription = Subscription {
                manager: Arc::clone(self),
                key: key.to_owned(),
                job: Arc::clone(&job),
            };
            return Ok(JoinResult::Streaming {
                job,
                file,
                subscription,
            });
        }
        let temp_path = self
            .transcode_cache
            .join(format!("{key}.{}.part", Id::new()));
        let write_file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        let read_file = match std::fs::File::open(&temp_path) {
            Ok(file) => file,
            Err(error) => {
                best_effort::remove_file(&temp_path);
                return Err(error.into());
            }
        };
        let mut command = Command::new("ffmpeg");
        command
            .env_remove("LD_LIBRARY_PATH")
            .arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-nostdin")
            .arg("-i")
            .arg(input)
            .arg("-map")
            .arg("0:a:0")
            .arg("-vn")
            .arg("-c:a")
            .arg("libopus")
            .arg("-b:a")
            .arg(bitrate)
            .arg("-vbr")
            .arg("on")
            .arg("-f")
            .arg("ogg")
            .arg("pipe:1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let (progress, _) = watch::channel(Progress {
            written: 0,
            done: None,
        });
        let job = Arc::new(TranscodeJob {
            progress,
            cancel: Notify::new(),
            cancelled: AtomicBool::new(false),
            waiters: AtomicUsize::new(1),
            key: key.to_owned(),
            temp_path,
            final_path: final_path.to_path_buf(),
            started: Instant::now(),
        });
        jobs.insert(key.to_owned(), Arc::clone(&job));
        drop(jobs);
        let subscription = Subscription {
            manager: Arc::clone(self),
            key: key.to_owned(),
            job: Arc::clone(&job),
        };
        tokio::spawn(run_job(
            Arc::clone(self),
            Arc::clone(&job),
            command,
            write_file,
        ));
        Ok(JoinResult::Streaming {
            job,
            file: read_file,
            subscription,
        })
    }

    fn release(&self, key: &str, job: &Arc<TranscodeJob>) {
        let mut jobs = lock_jobs(&self.jobs);
        let previous = job.waiters.fetch_sub(1, Ordering::SeqCst);
        if previous != 1 || job.cancelled.swap(true, Ordering::SeqCst) {
            return;
        }
        if jobs
            .get(key)
            .is_some_and(|current| Arc::ptr_eq(current, job))
        {
            jobs.remove(key);
        }
        drop(jobs);
        job.cancel.notify_one();
    }
}

async fn run_job(
    manager: Arc<MediaManager>,
    job: Arc<TranscodeJob>,
    mut command: Command,
    write_file: std::fs::File,
) {
    let _slot = tokio::select! {
        () = job.cancel.notified() => {
            finish_failed(&manager, &job, "cancelled".to_owned());
            return;
        }
        slot = manager.transcode_slots.acquire() => slot,
    };
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            finish_failed(&manager, &job, format!("spawn ffmpeg: {error}"));
            return;
        }
    };
    let Some(mut stdout) = child.stdout.take() else {
        finish_failed(&manager, &job, "ffmpeg stdout unavailable".to_owned());
        return;
    };
    let stderr = child.stderr.take();
    let mut writer = tokio::fs::File::from_std(write_file);
    let stderr_task = tokio::spawn(async move {
        match stderr {
            Some(stderr) => best_effort::read_text(stderr).await.trim().to_owned(),
            None => String::new(),
        }
    });
    let mut buffer = vec![0u8; 64 * 1024];
    let mut failure: Option<String> = None;
    let mut cancelled = false;
    loop {
        if job.cancelled.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        tokio::select! {
            () = job.cancel.notified() => {
                cancelled = true;
                break;
            }
            result = stdout.read(&mut buffer) => match result {
                Ok(0) => break,
                Ok(count) => {
                    if let Err(error) = writer.write_all(&buffer[..count]).await.and(writer.flush().await) {
                        failure = Some(format!("write transcode: {error}"));
                        break;
                    }
                    let written = u64::try_from(count).unwrap_or(0);
                    job.progress.send_modify(|progress| progress.written += written);
                }
                Err(error) => {
                    failure = Some(format!("read ffmpeg: {error}"));
                    break;
                }
            }
        }
    }
    drop(stdout);
    if cancelled || failure.is_some() {
        best_effort::kill(&mut child).await;
        drop(writer);
        let message = if cancelled {
            "cancelled".to_owned()
        } else {
            stderr_task.abort();
            failure.unwrap_or_else(|| "transcode failed".to_owned())
        };
        finish_failed(&manager, &job, message);
        return;
    }
    tokio::select! {
        () = job.cancel.notified() => {
            cancelled = true;
        }
        _ = child.wait() => {}
    }
    if cancelled || job.cancelled.load(Ordering::SeqCst) {
        best_effort::kill(&mut child).await;
        drop(writer);
        stderr_task.abort();
        finish_failed(&manager, &job, "cancelled".to_owned());
        return;
    }
    let status = child.wait().await;
    let stderr_text = stderr_task.await.unwrap_or_default();
    let successful = status.as_ref().is_ok_and(std::process::ExitStatus::success);
    if !successful {
        drop(writer);
        let message = if stderr_text.is_empty() {
            format!("ffmpeg failed: {status:?}")
        } else {
            format!("ffmpeg failed: {stderr_text}")
        };
        finish_failed(&manager, &job, message);
        return;
    }
    drop(writer);
    let renamed = {
        let mut jobs = lock_jobs(&manager.jobs);
        if job.cancelled.load(Ordering::SeqCst) {
            None
        } else {
            let result = std::fs::rename(&job.temp_path, &job.final_path);
            jobs.remove(&job.key);
            Some(result)
        }
    };
    match renamed {
        Some(Ok(())) => {
            touch_access(&job.final_path);
            job.record("done");
            enforce_limit(&manager, false).await;
            job.progress
                .send_modify(|progress| progress.done = Some(Ok(())));
        }
        Some(Err(error)) => {
            finish_failed(&manager, &job, format!("move transcode: {error}"));
        }
        None => {
            finish_failed(&manager, &job, "cancelled".to_owned());
        }
    }
}

fn finish_failed(manager: &Arc<MediaManager>, job: &Arc<TranscodeJob>, message: String) {
    job.record(if job.cancelled.load(Ordering::SeqCst) {
        "cancelled"
    } else {
        "failed"
    });
    {
        let mut jobs = lock_jobs(&manager.jobs);
        if jobs
            .get(&job.key)
            .is_some_and(|current| Arc::ptr_eq(current, job))
        {
            jobs.remove(&job.key);
        }
    }
    best_effort::remove_file(&job.temp_path);
    job.progress
        .send_modify(|progress| progress.done = Some(Err(message)));
}

struct GuardedStream {
    inner: ReceiverStream<Result<Bytes, std::io::Error>>,
    _subscription: Subscription,
}

impl Stream for GuardedStream {
    type Item = Result<Bytes, std::io::Error>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}

fn streaming_response(
    job: Arc<TranscodeJob>,
    file: std::fs::File,
    subscription: Subscription,
) -> Response {
    let (sender, receiver) = mpsc::channel::<Result<Bytes, std::io::Error>>(8);
    let mut progress = job.progress.subscribe();
    let sent = metrics::counter!("mukke_media_sent_bytes_total", "content_type" => "audio/ogg");
    tokio::spawn(async move {
        let mut file = tokio::fs::File::from_std(file);
        let mut offset = 0u64;
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let current = progress.borrow_and_update().clone();
            if offset < current.written {
                let available = current.written - offset;
                let max = u64::try_from(buffer.len()).unwrap_or(u64::MAX);
                let want = usize::try_from(available.min(max)).unwrap_or(buffer.len());
                match file.read(&mut buffer[..want]).await {
                    Ok(0) => break,
                    Ok(count) => {
                        offset += u64::try_from(count).unwrap_or(0);
                        if sender
                            .send(Ok(Bytes::copy_from_slice(&buffer[..count])))
                            .await
                            .is_err()
                        {
                            break;
                        }
                        sent.increment(count as u64);
                        continue;
                    }
                    Err(error) => {
                        sender.send(Err(error)).await.ok();
                        break;
                    }
                }
            }
            match current.done {
                Some(Ok(())) => break,
                Some(Err(message)) => {
                    sender.send(Err(std::io::Error::other(message))).await.ok();
                    break;
                }
                None => {
                    if progress.changed().await.is_err() {
                        break;
                    }
                }
            }
        }
    });
    let stream = GuardedStream {
        inner: ReceiverStream::new(receiver),
        _subscription: subscription,
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "audio/ogg")
        .header(header::CACHE_CONTROL, file::IMMUTABLE)
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn touch_access(path: &Path) {
    let accessed = std::fs::FileTimes::new().set_accessed(std::time::SystemTime::now());
    if let Err(error) = std::fs::File::open(path).and_then(|file| file.set_times(accessed)) {
        tracing::warn!(%error, path = %path.display(), "update access time failed");
    }
}

struct CacheEntry {
    path: PathBuf,
    name: String,
    len: u64,
    accessed: Option<std::time::SystemTime>,
    modified: Option<std::time::SystemTime>,
}

pub(crate) async fn enforce_limit(manager: &Arc<MediaManager>, remove_parts: bool) {
    let _guard = manager.evict_lock.lock().await;
    let manager = Arc::clone(manager);
    let outcome = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&manager.transcode_cache)? {
            let entry = entry?;
            let path = entry.path();
            if remove_parts
                && path
                    .extension()
                    .is_some_and(|extension| extension == "part")
            {
                best_effort::remove_file(&path);
                continue;
            }
            let is_opus = path
                .extension()
                .is_some_and(|extension| extension == "opus");
            if !is_opus {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            entries.push(CacheEntry {
                path,
                name,
                len: metadata.len(),
                accessed: metadata.accessed().ok(),
                modified: metadata.modified().ok(),
            });
        }
        let mut total = entries
            .iter()
            .fold(0u128, |sum, entry| sum + u128::from(entry.len));
        let limit = u128::from(manager.transcode_limit.load(Ordering::SeqCst));
        if total <= limit {
            return Ok(());
        }
        entries.sort_by(|left, right| {
            (left.accessed, left.modified, &left.name).cmp(&(
                right.accessed,
                right.modified,
                &right.name,
            ))
        });
        for entry in entries {
            if total <= limit {
                break;
            }
            if std::fs::remove_file(&entry.path).is_ok() || !entry.path.exists() {
                total = total.saturating_sub(u128::from(entry.len));
            }
        }
        Ok(())
    })
    .await;
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "transcode cache cleanup failed"),
        Err(error) => tracing::warn!(%error, "transcode cache cleanup task failed"),
    }
}
