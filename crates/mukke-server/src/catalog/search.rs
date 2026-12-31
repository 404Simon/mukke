use mukke_api::catalog::SearchResult;
use mukke_api::entities::Track;
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::ApiError;
use crate::id::Id;

use super::{AlbumRow, ArtistRow, TrackRow};

struct TrackSearchRow {
    id: Id,
    album_id: Id,
    title: String,
    sort_title: String,
    disc_no: i64,
    track_no: Option<i64>,
    duration_ms: i64,
    format: String,
    sample_rate: i64,
    channels: i64,
    bitrate: Option<i64>,
    content_hash: Vec<u8>,
    artwork_id: Option<Id>,
    has_lyrics: i64,
    rg_track_gain: Option<f64>,
    rg_track_peak: Option<f64>,
    rg_album_gain: Option<f64>,
    rg_album_peak: Option<f64>,
    mbid: Option<String>,
    isrc: Option<String>,
    genre: Option<String>,
    added_at: i64,
    updated_at: i64,
    artist_id: Option<Id>,
}

impl TrackSearchRow {
    fn into_track_row(self) -> TrackRow {
        TrackRow {
            id: self.id,
            album_id: self.album_id,
            title: self.title,
            sort_title: self.sort_title,
            disc_no: self.disc_no,
            track_no: self.track_no,
            duration_ms: self.duration_ms,
            format: self.format,
            sample_rate: self.sample_rate,
            channels: self.channels,
            bitrate: self.bitrate,
            content_hash: self.content_hash,
            artwork_id: self.artwork_id,
            has_lyrics: self.has_lyrics,
            rg_track_gain: self.rg_track_gain,
            rg_track_peak: self.rg_track_peak,
            rg_album_gain: self.rg_album_gain,
            rg_album_peak: self.rg_album_peak,
            mbid: self.mbid,
            isrc: self.isrc,
            genre: self.genre,
            added_at: self.added_at,
            updated_at: self.updated_at,
        }
    }
}

/// Search index write, owned by S4 and called by S2.
pub async fn index_entity(
    tx: &mut SqliteConnection,
    kind: &str,
    id: Id,
    text: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM search_fts WHERE kind = ? AND entity_id = ?",
        kind,
        id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO search_fts (kind, entity_id, text) VALUES (?, ?, ?)",
        kind,
        id,
        text
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Search index removal, owned by S4 and called by S2.
pub async fn remove_entity(
    tx: &mut SqliteConnection,
    kind: &str,
    id: Id,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM search_fts WHERE kind = ? AND entity_id = ?",
        kind,
        id
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

const MAX_WORDS: usize = 16;

pub fn fts_query(input: &str) -> Option<String> {
    let tokens: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .take(MAX_WORDS)
        .map(|token| format!("\"{token}\"*"))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

pub async fn search(pool: &SqlitePool, q: &str, limit: u32) -> Result<SearchResult, ApiError> {
    let Some(fts) = fts_query(q) else {
        return Ok(SearchResult {
            artists: Vec::new(),
            albums: Vec::new(),
            tracks: Vec::new(),
        });
    };
    let fts = fts.as_str();
    let exact = q.trim();
    let limit = i64::from(limit);
    let artists = sqlx::query_as!(
        ArtistRow,
        r#"SELECT a.id AS "id!: Id", a.name AS "name!: String",
                  a.sort_name AS "sort_name!: String", a.mbid AS "mbid: String",
                  a.artwork_id AS "artwork_id: Id", a.created_at AS "created_at!: i64",
                  a.updated_at AS "updated_at!: i64"
           FROM search_fts JOIN artists a ON a.id = search_fts.entity_id
           WHERE search_fts MATCH ? AND search_fts.kind = 'artist'
           ORDER BY bm25(search_fts, 0.0, 0.0, 1.0)
                    - CASE WHEN lower(a.name) = lower(?) THEN 1000.0 ELSE 0.0 END
           LIMIT ?"#,
        fts,
        exact,
        limit
    )
    .fetch_all(pool)
    .await?;
    let albums = sqlx::query_as!(
        AlbumRow,
        r#"SELECT a.id AS "id!: Id", a.title AS "title!: String",
                  a.sort_title AS "sort_title!: String", a.artist_id AS "artist_id!: Id",
                  a.year AS "year: i64", a.release_type AS "release_type: String",
                  a.mbid AS "mbid: String", a.artwork_id AS "artwork_id: Id",
                  a.created_at AS "created_at!: i64", a.updated_at AS "updated_at!: i64"
           FROM search_fts JOIN albums a ON a.id = search_fts.entity_id
           WHERE search_fts MATCH ? AND search_fts.kind = 'album'
           ORDER BY bm25(search_fts, 0.0, 0.0, 1.0)
                    - CASE WHEN lower(a.title) = lower(?) THEN 1000.0 ELSE 0.0 END
           LIMIT ?"#,
        fts,
        exact,
        limit
    )
    .fetch_all(pool)
    .await?;
    let track_rows = sqlx::query_as!(
        TrackSearchRow,
        r#"SELECT t.id AS "id!: Id", t.album_id AS "album_id!: Id",
                  t.title AS "title!: String", t.sort_title AS "sort_title!: String",
                  t.disc_no AS "disc_no!: i64", t.track_no AS "track_no: i64",
                  t.duration_ms AS "duration_ms!: i64", t.format AS "format!: String",
                  t.sample_rate AS "sample_rate!: i64", t.channels AS "channels!: i64",
                  t.bitrate AS "bitrate: i64", t.content_hash AS "content_hash!: Vec<u8>",
                  t.artwork_id AS "artwork_id: Id", t.has_lyrics AS "has_lyrics!: i64",
                  t.rg_track_gain AS "rg_track_gain: f64",
                  t.rg_track_peak AS "rg_track_peak: f64",
                  t.rg_album_gain AS "rg_album_gain: f64",
                  t.rg_album_peak AS "rg_album_peak: f64", t.mbid AS "mbid: String",
                  t.isrc AS "isrc: String", t.genre AS "genre: String",
                  t.added_at AS "added_at!: i64", t.updated_at AS "updated_at!: i64",
                  ta.artist_id AS "artist_id: Id"
           FROM (
             SELECT t.id AS id,
                    bm25(search_fts, 0.0, 0.0, 1.0)
                      - CASE WHEN lower(t.title) = lower(?) THEN 1000.0 ELSE 0.0 END AS score
             FROM search_fts JOIN tracks t ON t.id = search_fts.entity_id
             WHERE search_fts MATCH ? AND search_fts.kind = 'track'
             ORDER BY score LIMIT ?
           ) ranked
           JOIN tracks t ON t.id = ranked.id
           LEFT JOIN track_artists ta ON ta.track_id = t.id
           ORDER BY ranked.score, t.id, ta.position"#,
        exact,
        fts,
        limit
    )
    .fetch_all(pool)
    .await?;
    let mut tracks: Vec<Track> = Vec::new();
    let mut current: Option<(TrackRow, Vec<Id>)> = None;
    for row in track_rows {
        let artist_id = row.artist_id;
        let track = row.into_track_row();
        if current
            .as_ref()
            .is_some_and(|(last, _)| last.id == track.id)
        {
            if let Some(artist_id) = artist_id {
                current.as_mut().expect("track").1.push(artist_id);
            }
        } else {
            if let Some((last, artist_ids)) = current.take() {
                tracks.push(last.into_dto(artist_ids));
            }
            current = Some((track, artist_id.into_iter().collect()));
        }
    }
    if let Some((track, artist_ids)) = current {
        tracks.push(track.into_dto(artist_ids));
    }
    Ok(SearchResult {
        artists: artists.into_iter().map(ArtistRow::into_dto).collect(),
        albums: albums.into_iter().map(AlbumRow::into_dto).collect(),
        tracks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_words_are_searched() {
        assert_eq!(
            fts_query(&"a ".repeat(500)),
            fts_query(&"a ".repeat(MAX_WORDS))
        );
    }
}
