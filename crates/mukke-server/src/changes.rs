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
        "DELETE FROM changes WHERE entity = ? AND entity_id = ? AND user_id IS ?",
        entity,
        entity_id,
        user_id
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

pub async fn record_many(
    tx: &mut SqliteConnection,
    entity: &str,
    entity_ids: &[String],
    op: &str,
    user_id: Id,
    at: i64,
) -> Result<Option<i64>, sqlx::Error> {
    if entity_ids.is_empty() {
        return Ok(None);
    }
    for chunk in entity_ids.chunks(500) {
        let mut query = sqlx::QueryBuilder::new(
            "INSERT OR REPLACE INTO changes (entity, entity_id, op, user_id, at) ",
        );
        query.push_values(chunk, |mut row, id| {
            row.push_bind(entity)
                .push_bind(id.as_str())
                .push_bind(op)
                .push_bind(user_id)
                .push_bind(at);
        });
        query.build().execute(&mut *tx).await?;
    }
    let seq = sqlx::query_scalar!(r#"SELECT last_insert_rowid() AS "seq!: i64""#)
        .fetch_one(&mut *tx)
        .await?;
    Ok(Some(seq))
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

    #[tokio::test]
    async fn record_many_replaces_like_record() {
        let mut conn = migrated().await;
        let mut tx = conn.begin().await.unwrap();
        let user = Id::new();
        let first = record(&mut tx, "playlistItem", "a", "upsert", Some(user))
            .await
            .unwrap();
        let ids = vec!["a".to_owned(), "b".to_owned()];
        let last = record_many(&mut tx, "playlistItem", &ids, "delete", user, 1)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert!(last.unwrap() > first);
        let rows: Vec<String> = sqlx::query_scalar!("SELECT op FROM changes")
            .fetch_all(&mut conn)
            .await
            .unwrap();
        assert_eq!(rows, vec!["delete".to_owned(), "delete".to_owned()]);
    }
}
