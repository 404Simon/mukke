use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use mukke_api::Id;
use mukke_api::entities::UserRole;

use crate::app::AppState;
use crate::error::ApiError;
use crate::ops::metrics::dir_size;

use super::runner;

const GB: u64 = 1024 * 1024 * 1024;
const MAX_OPEN_JOBS: i64 = 100;

pub type RunningUploads = Mutex<HashMap<Id, u64>>;

pub async fn check_new_job(state: &AppState, user_id: Id) -> Result<(), ApiError> {
    free_storage(state, user_id).await?;
    check_open_jobs(state, user_id).await
}

async fn check_open_jobs(state: &AppState, user_id: Id) -> Result<(), ApiError> {
    let open_jobs = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64"
           FROM ingest_jobs j JOIN users u ON u.id = j.user_id
           WHERE u.id = ? AND u.role != 'admin' AND j.status IN ('queued', 'running')"#,
        user_id
    )
    .fetch_one(&state.db.reader)
    .await?;
    if open_jobs >= MAX_OPEN_JOBS {
        return Err(ApiError::conflict(format!(
            "You already have {MAX_OPEN_JOBS} unfinished imports"
        )));
    }
    Ok(())
}

pub async fn free_storage(state: &AppState, user_id: Id) -> Result<u64, ApiError> {
    check_disk(state)?;
    let user = sqlx::query!(
        r#"SELECT role AS "role!: UserRole",
                  (SELECT COALESCE(SUM(size), 0) FROM tracks WHERE added_by = users.id)
                    AS "added_bytes!: i64"
           FROM users WHERE id = ?"#,
        user_id
    )
    .fetch_one(&state.db.reader)
    .await?;
    if user.role == UserRole::Admin {
        return Ok(u64::MAX);
    }
    let jobs = sqlx::query_scalar!(
        r#"SELECT id AS "id!: Id" FROM ingest_jobs
           WHERE user_id = ? AND status IN ('queued', 'running', 'failed')"#,
        user_id
    )
    .fetch_all(&state.db.reader)
    .await?;
    let pending: u64 = jobs
        .iter()
        .map(|job| dir_size(&runner::job_directory(state, *job)))
        .sum();
    let quota = state.config.user_quota_gb.saturating_mul(GB);
    quota
        .checked_sub(user.added_bytes.unsigned_abs() + pending)
        .filter(|free| *free > 0)
        .ok_or_else(|| quota_exceeded(state))
}

fn check_disk(state: &AppState) -> Result<(), ApiError> {
    for path in [&state.paths.data, &state.paths.music] {
        if free_disk(path)? < state.config.min_free_disk_gb.saturating_mul(GB) {
            return Err(ApiError::conflict("The server is running out of storage"));
        }
    }
    Ok(())
}

fn free_disk(path: &Path) -> std::io::Result<u64> {
    let disk = rustix::fs::statvfs(path)?;
    Ok(disk.f_bavail * disk.f_frsize)
}

fn quota_exceeded(state: &AppState) -> ApiError {
    ApiError::conflict(format!(
        "Your {} GB of storage are full",
        state.config.user_quota_gb
    ))
}

pub struct UploadMeter<'a> {
    state: &'a AppState,
    running: Arc<RunningUploads>,
    user_id: Id,
    free: u64,
    received: u64,
}

impl<'a> UploadMeter<'a> {
    pub async fn start(
        state: &'a AppState,
        running: Arc<RunningUploads>,
        user_id: Id,
    ) -> Result<Self, ApiError> {
        check_open_jobs(state, user_id).await?;
        Ok(Self {
            state,
            running,
            user_id,
            free: free_storage(state, user_id).await?,
            received: 0,
        })
    }

    pub fn receive(&mut self, bytes: usize) -> Result<(), ApiError> {
        check_disk(self.state)?;
        let bytes = bytes as u64;
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let total = running.entry(self.user_id).or_default();
        *total += bytes;
        self.received += bytes;
        if *total > self.free {
            return Err(quota_exceeded(self.state));
        }
        Ok(())
    }
}

impl Drop for UploadMeter<'_> {
    fn drop(&mut self) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(total) = running.get_mut(&self.user_id) {
            *total -= self.received;
            if *total == 0 {
                running.remove(&self.user_id);
            }
        }
    }
}
