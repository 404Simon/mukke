use std::collections::HashMap;

use mukke_api::Id;
use mukke_api::library::{ActivityPeriod, SongTotal};

use crate::app::AppState;
use crate::time::{DAY_MS, now_ms};

pub async fn load(
    state: &AppState,
    user_id: Option<Id>,
) -> Result<HashMap<Id, Vec<ActivityPeriod>>, sqlx::Error> {
    let now = now_ms();
    let rows = sqlx::query!(
        r#"WITH periods(days) AS (VALUES (1), (7), (30), (90), (365)),
           events AS (
             SELECT user_id, 'liked' AS kind, item_id AS track_id, created_at AS at
             FROM likes WHERE kind = 'track'
             UNION ALL
             SELECT user_id, 'listened', track_id, MAX(started_at)
             FROM plays GROUP BY user_id, track_id
             UNION ALL
             SELECT added_by, 'added', id, added_at FROM tracks WHERE added_by IS NOT NULL
           )
           SELECT u.id AS "user_id!: Id", p.days AS "days!: i64",
                  COUNT(t.id) FILTER (WHERE e.kind = 'liked') AS "liked_songs!: i64",
                  COALESCE(SUM(t.size) FILTER (WHERE e.kind = 'liked'), 0) AS "liked_bytes!: i64",
                  COUNT(t.id) FILTER (WHERE e.kind = 'listened') AS "listened_songs!: i64",
                  COALESCE(SUM(t.size) FILTER (WHERE e.kind = 'listened'), 0)
                    AS "listened_bytes!: i64",
                  COUNT(t.id) FILTER (WHERE e.kind = 'added') AS "added_songs!: i64",
                  COALESCE(SUM(t.size) FILTER (WHERE e.kind = 'added'), 0) AS "added_bytes!: i64"
           FROM users u
           CROSS JOIN periods p
           LEFT JOIN events e ON e.user_id = u.id AND e.at >= ? - p.days * ?
           LEFT JOIN tracks t ON t.id = e.track_id
           WHERE ? IS NULL OR u.id = ?
           GROUP BY u.id, p.days
           ORDER BY p.days"#,
        now,
        DAY_MS,
        user_id,
        user_id
    )
    .fetch_all(&state.db.reader)
    .await?;
    let mut activity: HashMap<Id, Vec<ActivityPeriod>> = HashMap::new();
    for row in rows {
        activity
            .entry(row.user_id)
            .or_default()
            .push(ActivityPeriod {
                days: row.days,
                liked: SongTotal {
                    songs: row.liked_songs,
                    bytes: row.liked_bytes,
                },
                listened: SongTotal {
                    songs: row.listened_songs,
                    bytes: row.listened_bytes,
                },
                added: SongTotal {
                    songs: row.added_songs,
                    bytes: row.added_bytes,
                },
            });
    }
    Ok(activity)
}
