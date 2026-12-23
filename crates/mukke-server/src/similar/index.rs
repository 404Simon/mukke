use std::collections::HashMap;

use mukke_api::Id;

use crate::app::AppState;
use crate::library::matching::{normalize_name, song_key};

use super::analyser::{Vector, dot, normalise, read_floats};

const FULL_TRUST: f32 = 200.0;

pub struct Song {
    pub id: Id,
    pub artists: Vec<Id>,
    pub key: String,
    pub duration_ms: i64,
    pub vector: Vector,
}

impl Song {
    pub fn shares_artist(&self, other: &Song) -> bool {
        self.artists.iter().any(|id| other.artists.contains(id))
    }

    pub fn is_version_of(&self, other: &Song) -> bool {
        self.key == other.key && self.shares_artist(other)
    }

    pub fn closeness(&self, other: &Song) -> f32 {
        dot(&self.vector, &other.vector)
    }
}

pub struct Index {
    pub songs: Vec<Song>,
}

impl Index {
    pub async fn load(state: &AppState) -> anyhow::Result<Self> {
        let rows = sqlx::query!(
            r#"SELECT t.id AS "id!: Id", t.title AS "title!: String",
                      t.duration_ms AS "duration_ms!: i64", e.vector AS "vector!: Vec<u8>"
               FROM track_embeddings e JOIN tracks t ON t.id = e.track_id"#
        )
        .fetch_all(&state.db.reader)
        .await?;
        let credits = sqlx::query!(
            r#"SELECT track_id AS "track_id!: Id", artist_id AS "artist_id!: Id"
               FROM track_artists ORDER BY track_id, position"#
        )
        .fetch_all(&state.db.reader)
        .await?;
        let mut artists: HashMap<Id, Vec<Id>> = HashMap::new();
        for credit in credits {
            artists
                .entry(credit.track_id)
                .or_default()
                .push(credit.artist_id);
        }
        Ok(Self::new(
            rows.into_iter()
                .map(|row| Song {
                    id: row.id,
                    artists: artists.remove(&row.id).unwrap_or_default(),
                    key: song_key(&normalize_name(&row.title)),
                    duration_ms: row.duration_ms,
                    vector: read_floats(&row.vector),
                })
                .collect(),
        ))
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn new(mut songs: Vec<Song>) -> Self {
        let Some(first) = songs.first() else {
            return Self { songs };
        };
        let count = songs.len() as f32;
        let mut mean = vec![0.0; first.vector.len()];
        for song in &songs {
            for (total, value) in mean.iter_mut().zip(&song.vector) {
                *total += value / count;
            }
        }
        let trust = (count / FULL_TRUST).min(1.0);
        for song in &mut songs {
            let centred = song
                .vector
                .iter()
                .zip(&mean)
                .map(|(value, mean)| value - trust * mean);
            song.vector = normalise(centred.collect());
        }
        Self { songs }
    }

    pub fn find(&self, id: Id) -> Option<&Song> {
        self.songs.iter().find(|song| song.id == id)
    }
}
