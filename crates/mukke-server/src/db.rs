use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteJournalMode, SqliteSynchronous};
use sqlx::{Connection, SqlitePool};
use tokio::sync::Mutex;

pub struct Db {
    pub reader: SqlitePool,
    pub writer: Mutex<SqliteConnection>,
}

impl Db {
    pub async fn connect(path: &Path) -> anyhow::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        let mut writer = SqliteConnection::connect_with(&options)
            .await
            .context("connect writer")?;
        sqlx::migrate!("./migrations")
            .run(&mut writer)
            .await
            .context("run migrations")?;
        let reader = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(options)
            .await
            .context("connect reader pool")?;
        Ok(Self {
            reader,
            writer: Mutex::new(writer),
        })
    }
}
