use jiff::ZonedDateTime;
use jiff::civil::Date;
use tokio::time::sleep;

use crate::app::AppState;

pub(crate) fn start(state: &AppState) {
    let state = state.clone();
    tokio::spawn(async move {
        loop {
            let now = ZonedDateTime::now();
            let wait = next_run(&now).duration_since(&now);
            sleep(wait.unsigned_abs()).await;
            if let Err(error) = run(&state).await {
                tracing::error!(%error, "nightly backup failed");
            }
        }
    });
}

fn next_run(now: &ZonedDateTime) -> ZonedDateTime {
    let run_on = |date: Date| {
        date.at(3, 30, 0, 0)
            .to_zoned_datetime(now.time_zone().clone())
            .expect("every day has a backup time")
    };
    let today = run_on(now.date());
    if today > *now {
        today
    } else {
        run_on(now.date().tomorrow().expect("there is a next day"))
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
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    use super::*;

    #[test]
    fn the_backup_runs_at_the_next_0330() {
        for (hour, minute, day) in [(3, 29, 1), (3, 30, 2), (4, 0, 2)] {
            let now = date(2026, 1, 1).at(hour, minute, 0, 0);
            let next = next_run(&now.to_zoned_datetime(TimeZone::UTC).expect("a time"));
            assert_eq!(next.datetime(), date(2026, 1, day).at(3, 30, 0, 0));
        }
    }
}
