use mukke_api::Id;
use sqlx::SqliteConnection;

use crate::time::now_ms;

pub async fn record(
    tx: &mut SqliteConnection,
    entity: &str,
    entity_id: &str,
    op: &str,
    user_id: Option<Id>,
) -> Result<i64, sqlx::Error> {
    sqlx::query!(
        "DELETE FROM changes WHERE entity = ? AND entity_id = ?",
        entity,
        entity_id
    )
    .execute(&mut *tx)
    .await?;
    let now = now_ms();
    sqlx::query_scalar!(
        r#"INSERT INTO changes (entity, entity_id, op, user_id, at)
           VALUES (?, ?, ?, ?, ?) RETURNING seq AS "seq: i64""#,
        entity,
        entity_id,
        op,
        user_id,
        now
    )
    .fetch_one(&mut *tx)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqliteConnectOptions;
    use sqlx::{Connection, SqliteConnection};

    async fn migrated() -> SqliteConnection {
        let mut conn = SqliteConnection::connect_with(&SqliteConnectOptions::new().in_memory(true))
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&mut conn).await.unwrap();
        conn
    }

    #[tokio::test]
    async fn record_replaces_previous_row() {
        let mut conn = migrated().await;
        let mut tx = conn.begin().await.unwrap();
        let first = record(&mut tx, "track", "a", "upsert", None).await.unwrap();
        let second = record(&mut tx, "track", "a", "delete", None).await.unwrap();
        tx.commit().await.unwrap();
        assert!(second > first);
        let rows = sqlx::query!("SELECT entity_id, op FROM changes")
            .fetch_all(&mut conn)
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].op, "delete");
    }

    #[tokio::test]
    async fn record_orders_by_seq() {
        let mut conn = migrated().await;
        let mut tx = conn.begin().await.unwrap();
        let a = record(&mut tx, "track", "a", "upsert", None).await.unwrap();
        let b = record(&mut tx, "track", "b", "upsert", None).await.unwrap();
        let a2 = record(&mut tx, "track", "a", "upsert", None).await.unwrap();
        tx.commit().await.unwrap();
        assert!(a < b && b < a2);
        let ids: Vec<String> = sqlx::query_scalar!("SELECT entity_id FROM changes ORDER BY seq")
            .fetch_all(&mut conn)
            .await
            .unwrap();
        assert_eq!(ids, vec!["b".to_owned(), "a".to_owned()]);
    }
}
