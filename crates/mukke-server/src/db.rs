use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::Context;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteJournalMode, SqliteSynchronous};
use sqlx::{Connection, SqlitePool};
use tokio::sync::{Mutex, MutexGuard};

pub struct Db {
    pub reader: SqlitePool,
    pub writer: Writer,
}

pub struct Writer(Mutex<SqliteConnection>);

impl Writer {
    pub async fn lock(&self) -> MutexGuard<'_, SqliteConnection> {
        let start = Instant::now();
        let connection = self.0.lock().await;
        metrics::histogram!("mukke_database_write_wait_seconds").record(start.elapsed());
        connection
    }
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
            writer: Writer(Mutex::new(writer)),
        })
    }
}

#[cfg(test)]
mod tests {
    use mukke_api::Id;

    use super::*;

    async fn migrate(conn: &mut SqliteConnection, versions: std::ops::RangeInclusive<i64>) {
        for migration in sqlx::migrate!("./migrations").iter() {
            if versions.contains(&migration.version) {
                sqlx::raw_sql(migration.sql.clone())
                    .execute(&mut *conn)
                    .await
                    .unwrap();
            }
        }
    }

    async fn insert_user(conn: &mut SqliteConnection, name: &str) -> Id {
        let id = Id::new();
        sqlx::query("INSERT INTO users VALUES (?, ?, '', 'user', 0, 0)")
            .bind(id)
            .bind(name)
            .execute(conn)
            .await
            .unwrap();
        id
    }

    async fn insert_track(conn: &mut SqliteConnection) -> Id {
        let id = Id::new();
        for statement in [
            "INSERT INTO artists (id, name, sort_name, match_key, created_at, updated_at)
             VALUES (?, '', '', '', 0, 0)",
            "INSERT INTO albums (id, title, sort_title, artist_id, match_key, created_at, updated_at)
             VALUES (?1, '', '', ?1, '', 0, 0)",
            "INSERT INTO tracks (id, album_id, title, sort_title, duration_ms, path, size, mtime,
                                 content_hash, format, sample_rate, channels, added_at, updated_at)
             VALUES (?1, ?1, '', '', 0, '', 0, 0, x'', '', 0, 0, 0, 0)",
        ] {
            sqlx::query(statement)
                .bind(id)
                .execute(&mut *conn)
                .await
                .unwrap();
        }
        id
    }

    #[tokio::test]
    async fn existing_songs_belong_to_the_only_user() {
        for others in [0, 1] {
            let mut conn = SqliteConnection::connect("sqlite::memory:").await.unwrap();
            migrate(&mut conn, 0..=1399).await;
            let user = insert_user(&mut conn, "first").await;
            for _ in 0..others {
                insert_user(&mut conn, "second").await;
            }
            insert_track(&mut conn).await;
            migrate(&mut conn, 1400..=1400).await;
            let added_by: Option<Id> = sqlx::query_scalar("SELECT added_by FROM tracks")
                .fetch_one(&mut conn)
                .await
                .unwrap();
            assert_eq!(added_by, (others == 0).then_some(user));
        }
    }

    #[tokio::test]
    async fn likes_missing_from_the_sync_log_are_restored() {
        let mut conn = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        migrate(&mut conn, 0..=1499).await;
        let first = insert_user(&mut conn, "first").await;
        let second = insert_user(&mut conn, "second").await;
        let track = Id::new();
        for user in [first, second] {
            sqlx::query("INSERT INTO likes VALUES (?, 'track', ?, 0)")
                .bind(user)
                .bind(track)
                .execute(&mut conn)
                .await
                .unwrap();
        }
        let key = format!("track:{track}");
        crate::changes::record(&mut conn, "like", &key, "upsert", Some(second))
            .await
            .unwrap();
        migrate(&mut conn, 1500..=1500).await;
        let logged: Vec<(String, Id)> =
            sqlx::query_as("SELECT entity_id, user_id FROM changes ORDER BY seq")
                .fetch_all(&mut conn)
                .await
                .unwrap();
        assert_eq!(logged, [(key.clone(), second), (key, first)]);
    }

    #[tokio::test]
    async fn short_guest_pins_stop_working() {
        let mut conn = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        migrate(&mut conn, 0..=1599).await;
        let user = insert_user(&mut conn, "admin").await;
        let pin = Id::new();
        sqlx::query("INSERT INTO guest_pins VALUES (?, 'Kitchen', '', x'00', ?, NULL, NULL, 0)")
            .bind(pin)
            .bind(user)
            .execute(&mut conn)
            .await
            .unwrap();
        for (user, pin) in [(Some(user), None), (None, Some(pin))] {
            sqlx::query("INSERT INTO devices VALUES (?, ?, ?, '', 'web', ?, 0, 0, NULL)")
                .bind(Id::new())
                .bind(user)
                .bind(pin)
                .bind(Id::new())
                .execute(&mut conn)
                .await
                .unwrap();
        }
        migrate(&mut conn, 1600..=1600).await;
        let active: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM guest_pins WHERE revoked_at IS NULL")
                .fetch_one(&mut conn)
                .await
                .unwrap();
        let signed_in: Vec<Option<Id>> = sqlx::query_scalar("SELECT user_id FROM devices")
            .fetch_all(&mut conn)
            .await
            .unwrap();
        assert_eq!((active, signed_in), (0, vec![Some(user)]));
    }
}
