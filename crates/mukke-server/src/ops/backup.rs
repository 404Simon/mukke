use chrono::{DateTime, Local, TimeZone};
use tokio::time::sleep;

use crate::app::AppState;

pub(crate) fn start(state: &AppState) {
    let state = state.clone();
    tokio::spawn(async move {
        loop {
            let now = Local::now();
            let target = next_run(now);
            let wait = (target - now).to_std().unwrap_or_default();
            sleep(wait).await;
            if let Err(error) = run(&state).await {
                tracing::error!(%error, "nightly backup failed");
            }
        }
    });
}

fn next_run(now: DateTime<Local>) -> DateTime<Local> {
    let mut day = now.date_naive();
    loop {
        let naive = day
            .and_hms_opt(3, 30, 0)
            .expect("03:30 is a valid local time");
        if let Some(target) = Local.from_local_datetime(&naive).earliest()
            && target > now
        {
            return target;
        }
        day = day.succ_opt().unwrap_or(day);
    }
}

pub(crate) async fn run(state: &AppState) -> anyhow::Result<()> {
    let directory = state.paths.backup();
    std::fs::create_dir_all(&directory)?;
    let temp = directory.join("mukke.db.tmp");
    let destination = directory.join("mukke.db");
    if temp.exists() {
        std::fs::remove_file(&temp)?;
    }
    let temp_path = temp
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("backup path is not UTF-8"))?
        .to_owned();
    {
        let mut writer = state.db.writer.lock().await;
        sqlx::query("VACUUM INTO ?")
            .bind(temp_path)
            .execute(&mut *writer)
            .await?;
    }
    tokio::fs::rename(&temp, &destination).await?;
    tracing::info!(path = %destination.display(), "backup written");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_run_rolls_to_next_day_after_0330() {
        let now = Local
            .with_ymd_and_hms(2026, 1, 1, 4, 0, 0)
            .single()
            .expect("local time");
        let target = next_run(now);
        assert_eq!(target.date_naive().to_string(), "2026-01-02");
        assert_eq!(target.format("%H:%M").to_string(), "03:30");
    }
}
