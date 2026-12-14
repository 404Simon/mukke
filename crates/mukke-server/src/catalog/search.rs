use sqlx::SqliteConnection;

use crate::id::Id;

/// Search index write, owned by S4 and called by S2.
#[allow(clippy::unused_async)]
pub async fn index_entity(
    _tx: &mut SqliteConnection,
    _kind: &str,
    _id: Id,
    _text: &str,
) -> Result<(), sqlx::Error> {
    Ok(())
}

/// Search index removal, owned by S4 and called by S2.
#[allow(clippy::unused_async)]
pub async fn remove_entity(
    _tx: &mut SqliteConnection,
    _kind: &str,
    _id: Id,
) -> Result<(), sqlx::Error> {
    Ok(())
}
