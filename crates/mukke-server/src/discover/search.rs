use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use mukke_api::Id;
use mukke_api::ingest::{IngestKind, IngestSearchResult};

use crate::app::AppState;
use crate::ingest::{self, Clients};
use crate::library::matching::{is_same_song, normalize_name, readings, song_key};
use crate::similar::analyser::{Analyser, Vector, dot, read_floats, write_floats};
use crate::similar::index::{Index, Song};
use crate::similar::random::Random;

use super::taste::Taste;

const SEEDS: usize = 14;
const CHECKED: usize = 240;
const KEPT: usize = 30;
const PER_ARTIST: usize = 2;
const CLOSE: f32 = 0.7;
const PRIOR_WEIGHT: f32 = 0.15;
const LENGTH_MS: std::ops::RangeInclusive<i64> = 60_000..=12 * 60 * 1000;

pub struct Pick {
    pub song: IngestSearchResult,
    pub because: Id,
    score: f32,
}

struct Candidate {
    song: IngestSearchResult,
    prior: f32,
}

pub struct Search<'a> {
    pub state: &'a AppState,
    pub analyser: &'a Analyser,
    pub index: &'a Index,
    pub taste: &'a Taste<'a>,
    pub model: &'a str,
}

impl Search<'_> {
    pub async fn run(&self, user_id: Id, random: &mut Random) -> anyhow::Result<Vec<Pick>> {
        let clients = ingest::clients(self.state);
        let refused = self.refused(user_id).await?;
        let known = self.known(user_id).await?;
        let mut candidates: HashMap<String, Candidate> = HashMap::new();
        for seed in self.taste.seeds(SEEDS, random) {
            for (strength, song) in self.related(&clients, seed).await {
                if identities(&song.title, &song.artists).any(|key| known.contains(&key)) {
                    continue;
                }
                let key = identity(&song.title, &song.artists);
                candidates
                    .entry(key)
                    .and_modify(|candidate| candidate.prior += strength)
                    .or_insert(Candidate {
                        song,
                        prior: strength,
                    });
            }
        }
        let mut candidates: Vec<Candidate> = candidates.into_values().collect();
        candidates.sort_by(|a, b| b.prior.total_cmp(&a.prior));
        candidates.truncate(CHECKED);
        let mut picks = Vec::new();
        for candidate in candidates {
            if self.is_version_of_favourite(&candidate.song.title) {
                continue;
            }
            let Some(vector) = self.listen(&clients, &candidate.song).await? else {
                continue;
            };
            if let Some(pick) = self.judge(candidate, &self.index.place(&vector), &refused) {
                picks.push(pick);
            }
        }
        picks.sort_by(|a: &Pick, b| b.score.total_cmp(&a.score));
        let picks = vary(picks, self.taste.picks_per_favourite);
        for pick in &picks {
            let key = preview_key(&pick.song);
            if !tokio::fs::try_exists(preview_path(&self.state.paths.previews(), &key)).await? {
                self.fetch_preview(&clients, &pick.song, &key).await?;
            }
        }
        Ok(picks)
    }

    fn is_version_of_favourite(&self, title: &str) -> bool {
        let title = bare(&song_key(title)).to_owned();
        let mut favourites = self.taste.favourites.iter();
        favourites.any(|favourite| bare(&favourite.song.key) == title)
    }

    async fn related(&self, clients: &Clients, seed: &Song) -> Vec<(f32, IngestSearchResult)> {
        match self.fetch_related(clients, seed).await {
            Ok(songs) => songs,
            Err(error) => {
                tracing::warn!(%error, "finding related songs failed");
                Vec::new()
            }
        }
    }

    async fn fetch_related(
        &self,
        clients: &Clients,
        seed: &Song,
    ) -> anyhow::Result<Vec<(f32, IngestSearchResult)>> {
        let (title, artists) = self.describe(seed.id).await?;
        let mut related = Vec::new();
        if let Some(source) = find(clients, &title, &artists).await? {
            related = by_rank(clients.ytmusic.radio(&source.source_id).await?);
        }
        let artist = artists.first().map_or("", String::as_str);
        let listeners = clients.catalogs.similar_on_lastfm(artist, &title).await?;
        let listeners = listeners.into_iter().map(|track| IngestSearchResult {
            kind: IngestKind::Song,
            source_id: String::new(),
            title: track.name,
            artists: vec![track.artist.name],
            album: None,
            year: None,
            duration_ms: None,
            track_count: None,
            thumbnail_url: None,
            in_library: None,
        });
        related.extend(by_rank(listeners.collect()));
        related.retain(|(_, song)| {
            song.duration_ms
                .is_none_or(|length| LENGTH_MS.contains(&length))
        });
        Ok(related)
    }

    async fn describe(&self, id: Id) -> anyhow::Result<(String, Vec<String>)> {
        let title = sqlx::query_scalar!(
            r#"SELECT title AS "title!: String" FROM tracks WHERE id = ?"#,
            id
        )
        .fetch_one(&self.state.db.reader)
        .await?;
        let artists = sqlx::query_scalar!(
            r#"SELECT a.name AS "name!: String" FROM track_artists ta
               JOIN artists a ON a.id = ta.artist_id WHERE ta.track_id = ? ORDER BY ta.position"#,
            id
        )
        .fetch_all(&self.state.db.reader)
        .await?;
        Ok((title, artists))
    }

    async fn known(&self, user_id: Id) -> anyhow::Result<HashSet<String>> {
        let library = sqlx::query!(
            r#"SELECT t.title AS "title!: String", a.name AS "artist!: String" FROM tracks t
               JOIN track_artists ta ON ta.track_id = t.id JOIN artists a ON a.id = ta.artist_id"#
        )
        .fetch_all(&self.state.db.reader)
        .await?;
        let answered = sqlx::query!(
            r#"SELECT title AS "title!: String", artists AS "artists!: String" FROM suggestions
               WHERE user_id = ? AND status != 'new'"#,
            user_id
        )
        .fetch_all(&self.state.db.reader)
        .await?;
        let mut known: HashSet<String> = library
            .into_iter()
            .flat_map(|track| identities(&track.title, &[track.artist]))
            .collect();
        for song in answered {
            let artists: Vec<String> = serde_json::from_str(&song.artists)?;
            known.extend(identities(&song.title, &artists));
        }
        Ok(known)
    }

    async fn refused(&self, user_id: Id) -> anyhow::Result<Vec<Vector>> {
        let vectors = sqlx::query_scalar!(
            r#"SELECT p.vector AS "vector!: Vec<u8>" FROM suggestions s
               JOIN previews p ON p.key = s.preview
               WHERE s.user_id = ? AND s.status = 'dismissed'"#,
            user_id
        )
        .fetch_all(&self.state.db.reader)
        .await?;
        Ok(vectors
            .iter()
            .map(|vector| self.index.place(&read_floats(vector)))
            .collect())
    }

    async fn listen(
        &self,
        clients: &Clients,
        song: &IngestSearchResult,
    ) -> anyhow::Result<Option<Vector>> {
        let key = preview_key(song);
        let known = sqlx::query_scalar!(
            r#"SELECT vector AS "vector!: Vec<u8>" FROM previews WHERE key = ? AND model = ?"#,
            key,
            self.model
        )
        .fetch_optional(&self.state.db.reader)
        .await?;
        if let Some(vector) = known {
            return Ok(Some(read_floats(&vector)));
        }
        let path = match self.fetch_preview(clients, song, &key).await {
            Ok(Some(path)) => path,
            Ok(None) => return Ok(None),
            Err(error) => {
                tracing::debug!(%error, title = song.title, "no preview");
                return Ok(None);
            }
        };
        let vector = match self.analyser.embed(&path).await {
            Ok(embedding) => embedding.vector,
            Err(error) => {
                self.analyser.model().await?;
                tracing::warn!(%error, title = song.title, "analysing a preview failed");
                return Ok(None);
            }
        };
        let stored = write_floats(&vector);
        let mut writer = self.state.db.writer.lock().await;
        sqlx::query!(
            "INSERT OR REPLACE INTO previews (key, model, vector) VALUES (?, ?, ?)",
            key,
            self.model,
            stored
        )
        .execute(&mut *writer)
        .await?;
        Ok(Some(vector))
    }

    async fn fetch_preview(
        &self,
        clients: &Clients,
        song: &IngestSearchResult,
        key: &str,
    ) -> anyhow::Result<Option<PathBuf>> {
        let artist = song.artists.first().map_or("", String::as_str);
        let title = song_key(&song.title);
        let found = clients.catalogs.previews(artist, &title).await?;
        let Some(preview) = found.into_iter().find(|track| {
            !track.preview.is_empty()
                && is_same_song(
                    &song.title,
                    &song.artists,
                    &track.title,
                    std::slice::from_ref(&track.artist.name),
                )
        }) else {
            return Ok(None);
        };
        let audio = clients.catalogs.preview_audio(&preview.preview).await?;
        let path = preview_path(&self.state.paths.previews(), key);
        tokio::fs::write(&path, audio).await?;
        Ok(Some(path))
    }

    fn judge(&self, candidate: Candidate, vector: &[f32], refused: &[Vector]) -> Option<Pick> {
        let mut ranked: Vec<(f32, Id)> = self
            .taste
            .favourites
            .iter()
            .map(|favourite| (dot(vector, &favourite.song.vector), favourite.song.id))
            .collect();
        ranked.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        let &(best, because) = ranked.first()?;
        let dislike = refused
            .iter()
            .map(|refused| dot(vector, refused))
            .fold(0.0, f32::max);
        if best < CLOSE || dislike >= best {
            return None;
        }
        let support = ranked
            .iter()
            .take(3)
            .map(|(closeness, _)| closeness)
            .sum::<f32>()
            / 3.0;
        Some(Pick {
            song: candidate.song,
            because,
            score: best * 0.6 + support * 0.4 + PRIOR_WEIGHT * candidate.prior.min(2.0) / 2.0,
        })
    }
}

fn by_rank(songs: Vec<IngestSearchResult>) -> Vec<(f32, IngestSearchResult)> {
    (0_u8..)
        .zip(songs)
        .map(|(rank, song)| (1.0 / (1.0 + f32::from(rank) / 10.0), song))
        .collect()
}

fn vary(ranked: Vec<Pick>, per_favourite: usize) -> Vec<Pick> {
    let mut artists: HashMap<String, usize> = HashMap::new();
    let mut favourites: HashMap<Id, usize> = HashMap::new();
    let mut kept = Vec::new();
    for pick in ranked {
        let artist = pick
            .song
            .artists
            .first()
            .map_or_else(String::new, |name| normalize_name(name));
        let by_artist = artists.entry(artist).or_default();
        let by_favourite = favourites.entry(pick.because).or_default();
        if kept.len() < KEPT && *by_artist < PER_ARTIST && *by_favourite < per_favourite {
            *by_artist += 1;
            *by_favourite += 1;
            kept.push(pick);
        }
    }
    kept
}

fn bare(title: &str) -> &str {
    title.split(['(', '[']).next().unwrap_or(title).trim()
}

fn identities(title: &str, artists: &[String]) -> impl Iterator<Item = String> + use<> {
    readings(title, artists)
        .into_iter()
        .flat_map(|(song, artists)| {
            artists
                .into_iter()
                .map(move |artist| format!("{artist}\u{1f}{song}"))
        })
}

fn identity(title: &str, artists: &[String]) -> String {
    let artist = artists
        .first()
        .map_or_else(String::new, |name| normalize_name(name));
    format!("{artist}\u{1f}{}", song_key(title))
}

pub fn preview_key(song: &IngestSearchResult) -> String {
    blake3::hash(identity(&song.title, &song.artists).as_bytes())
        .to_hex()
        .to_string()
}

pub fn preview_path(directory: &Path, key: &str) -> PathBuf {
    directory.join(format!("{key}.mp3"))
}

pub async fn find(
    clients: &Clients,
    title: &str,
    artists: &[String],
) -> anyhow::Result<Option<IngestSearchResult>> {
    let named = title.contains(" - ");
    let query = if named {
        song_key(title)
    } else {
        format!("{} {title}", artists.join(" "))
    };
    let songs = clients.ytmusic.search_songs(&query).await?;
    Ok(songs
        .into_iter()
        .find(|song| is_same_song(title, artists, &song.title, &song.artists)))
}
