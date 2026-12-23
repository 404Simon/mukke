use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mukke_api::Id;
use mukke_api::entities::{Album, Artist, Like, LikeKind, Playlist, PlaylistItem, Track};
use mukke_api::sync::{Change, ChangeData, ChangeEntity, ChangeOp};
use serde::{Deserialize, Serialize};

use crate::protocol::Pin;
use crate::text::{fold, tokenize};

const TITLE_WEIGHT: f64 = 1.0;
const ARTIST_WEIGHT: f64 = 0.65;
const ALBUM_WEIGHT: f64 = 0.45;
const EXACT_BONUS: f64 = 1.6;
const LIKED_BONUS: f64 = 1.08;
const UNKNOWN_ARTIST: &str = "Unknown artist";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LibraryData {
    pub since: i64,
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub playlist_items: Vec<PlaylistItem>,
    pub likes: Vec<Like>,
}

impl LibraryData {
    pub fn apply(&mut self, changes: Vec<Change>) {
        let mut artists = Merge::new(&mut self.artists, |artist| artist.id.to_string());
        let mut albums = Merge::new(&mut self.albums, |album| album.id.to_string());
        let mut tracks = Merge::new(&mut self.tracks, |track| track.id.to_string());
        let mut playlists = Merge::new(&mut self.playlists, |playlist| playlist.id.to_string());
        let mut items = Merge::new(&mut self.playlist_items, |item| item.id.to_string());
        let mut likes = Merge::new(&mut self.likes, like_key);
        for Change {
            entity,
            op,
            id,
            data,
            ..
        } in changes
        {
            match (op, data) {
                (ChangeOp::Upsert, Some(ChangeData::Artist(artist))) => artists.put(artist),
                (ChangeOp::Upsert, Some(ChangeData::Album(album))) => albums.put(album),
                (ChangeOp::Upsert, Some(ChangeData::Track(track))) => tracks.put(track),
                (ChangeOp::Upsert, Some(ChangeData::Playlist(playlist))) => playlists.put(playlist),
                (ChangeOp::Upsert, Some(ChangeData::PlaylistItem(item))) => items.put(item),
                (ChangeOp::Upsert, Some(ChangeData::Like(like))) => likes.put(like),
                _ => match entity {
                    ChangeEntity::Artist => artists.remove(&id),
                    ChangeEntity::Album => albums.remove(&id),
                    ChangeEntity::Track => tracks.remove(&id),
                    ChangeEntity::Playlist => playlists.remove(&id),
                    ChangeEntity::PlaylistItem => items.remove(&id),
                    ChangeEntity::Like => likes.remove(&id),
                },
            }
        }
    }

    pub fn set_liked(&mut self, kind: LikeKind, id: Id, created_at: Option<i64>) {
        self.likes
            .retain(|like| like.kind != kind || like.item_id != id);
        if let Some(created_at) = created_at {
            self.likes.push(Like {
                kind,
                item_id: id,
                created_at,
            });
        }
    }
}

fn like_key(like: &Like) -> String {
    let kind = match like.kind {
        LikeKind::Track => "track",
        LikeKind::Album => "album",
        LikeKind::Artist => "artist",
    };
    format!("{kind}:{}", like.item_id)
}

struct Merge<'a, T> {
    items: &'a mut Vec<T>,
    positions: HashMap<String, usize>,
    key: fn(&T) -> String,
}

impl<'a, T> Merge<'a, T> {
    fn new(items: &'a mut Vec<T>, key: fn(&T) -> String) -> Self {
        let positions = items
            .iter()
            .enumerate()
            .map(|(position, item)| (key(item), position))
            .collect();
        Self {
            items,
            positions,
            key,
        }
    }

    fn put(&mut self, item: T) {
        let key = (self.key)(&item);
        if let Some(position) = self.positions.get(&key) {
            self.items[*position] = item;
        } else {
            self.positions.insert(key, self.items.len());
            self.items.push(item);
        }
    }

    fn remove(&mut self, key: &str) {
        let Some(position) = self.positions.remove(key) else {
            return;
        };
        self.items.swap_remove(position);
        if let Some(moved) = self.items.get(position) {
            self.positions.insert((self.key)(moved), position);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlbumSort {
    #[default]
    Title,
    Artist,
    Year,
    Added,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArtistSort {
    #[default]
    Name,
    Tracks,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrackSort {
    #[default]
    Title,
    Artist,
    Album,
    Duration,
    Added,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Artist(usize),
    Album(usize),
    Track(usize),
}

#[derive(Default)]
pub struct Library {
    data: Arc<LibraryData>,
    artists: HashMap<Id, usize>,
    albums: HashMap<Id, usize>,
    tracks: HashMap<Id, usize>,
    playlists: HashMap<Id, usize>,
    album_tracks: HashMap<Id, Vec<Id>>,
    artist_tracks: HashMap<Id, Vec<Id>>,
    artist_albums: HashMap<Id, Vec<Id>>,
    playlist_items: HashMap<Id, Vec<PlaylistItem>>,
    liked: HashMap<LikeKindKey, Vec<Id>>,
    liked_set: HashSet<(LikeKindKey, Id)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum LikeKindKey {
    Track,
    Album,
    Artist,
}

impl From<LikeKind> for LikeKindKey {
    fn from(kind: LikeKind) -> Self {
        match kind {
            LikeKind::Track => Self::Track,
            LikeKind::Album => Self::Album,
            LikeKind::Artist => Self::Artist,
        }
    }
}

fn positions<T>(items: &[T], id: impl Fn(&T) -> Id) -> HashMap<Id, usize> {
    items
        .iter()
        .enumerate()
        .map(|(position, item)| (id(item), position))
        .collect()
}

impl Library {
    pub fn new(data: Arc<LibraryData>) -> Self {
        let mut library = Self {
            artists: positions(&data.artists, |artist| artist.id),
            albums: positions(&data.albums, |album| album.id),
            tracks: positions(&data.tracks, |track| track.id),
            playlists: positions(&data.playlists, |playlist| playlist.id),
            ..Self::default()
        };

        let mut by_disc: Vec<&Track> = data.tracks.iter().collect();
        by_disc.sort_by(|a, b| {
            let position = |track: &Track| (track.disc_no, track.track_no.unwrap_or(i64::MAX));
            (position(a), &a.sort_title).cmp(&(position(b), &b.sort_title))
        });
        for track in by_disc {
            library
                .album_tracks
                .entry(track.album_id)
                .or_default()
                .push(track.id);
        }

        let mut by_title: Vec<&Track> = data.tracks.iter().collect();
        by_title.sort_by(|a, b| a.sort_title.cmp(&b.sort_title));
        for track in by_title {
            for artist in &track.artist_ids {
                library
                    .artist_tracks
                    .entry(*artist)
                    .or_default()
                    .push(track.id);
            }
        }

        let mut by_year: Vec<&Album> = data.albums.iter().collect();
        by_year.sort_by(|a, b| (a.year, &a.sort_title).cmp(&(b.year, &b.sort_title)));
        for album in by_year {
            library
                .artist_albums
                .entry(album.artist_id)
                .or_default()
                .push(album.id);
        }

        let mut items = data.playlist_items.clone();
        items.sort_by(|a, b| (&a.position, a.added_at, a.id).cmp(&(&b.position, b.added_at, b.id)));
        for item in items {
            if library.tracks.contains_key(&item.track_id) {
                library
                    .playlist_items
                    .entry(item.playlist_id)
                    .or_default()
                    .push(item);
            }
        }

        let mut likes: Vec<&Like> = data.likes.iter().collect();
        likes.sort_by_key(|like| Reverse(like.created_at));
        for like in likes {
            let kind = LikeKindKey::from(like.kind);
            library.liked.entry(kind).or_default().push(like.item_id);
            library.liked_set.insert((kind, like.item_id));
        }

        library.data = data;
        library
    }

    pub fn data(&self) -> &Arc<LibraryData> {
        &self.data
    }

    pub fn is_empty(&self) -> bool {
        self.data.tracks.is_empty()
    }

    pub fn artist(&self, id: Id) -> Option<&Artist> {
        self.artists
            .get(&id)
            .map(|index| &self.data.artists[*index])
    }

    pub fn album(&self, id: Id) -> Option<&Album> {
        self.albums.get(&id).map(|index| &self.data.albums[*index])
    }

    pub fn track(&self, id: Id) -> Option<&Track> {
        self.tracks.get(&id).map(|index| &self.data.tracks[*index])
    }

    pub fn playlist(&self, id: Id) -> Option<&Playlist> {
        self.playlists
            .get(&id)
            .map(|index| &self.data.playlists[*index])
    }

    pub fn album_tracks(&self, id: Id) -> &[Id] {
        self.album_tracks.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn artist_tracks(&self, id: Id) -> &[Id] {
        self.artist_tracks.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn artist_albums(&self, id: Id) -> &[Id] {
        self.artist_albums.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn appears_on(&self, artist: Id) -> Vec<Id> {
        let mut seen = HashSet::new();
        self.artist_tracks(artist)
            .iter()
            .filter_map(|id| self.album(self.track(*id)?.album_id))
            .filter(|album| album.artist_id != artist && seen.insert(album.id))
            .map(|album| album.id)
            .collect()
    }

    pub fn playlist_items(&self, id: Id) -> &[PlaylistItem] {
        self.playlist_items.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn playlist_tracks(&self, id: Id) -> Vec<Id> {
        self.playlist_items(id)
            .iter()
            .map(|item| item.track_id)
            .collect()
    }

    pub fn playlists(&self) -> Vec<&Playlist> {
        let mut playlists: Vec<_> = self.data.playlists.iter().collect();
        playlists.sort_by_cached_key(|playlist| fold(&playlist.name));
        playlists
    }

    pub fn liked(&self, kind: LikeKind) -> &[Id] {
        self.liked.get(&kind.into()).map_or(&[], Vec::as_slice)
    }

    pub fn liked_tracks(&self) -> Vec<Id> {
        self.liked(LikeKind::Track)
            .iter()
            .copied()
            .filter(|id| self.tracks.contains_key(id))
            .collect()
    }

    pub fn is_liked(&self, kind: LikeKind, id: Id) -> bool {
        self.liked_set.contains(&(kind.into(), id))
    }

    pub fn artist_name(&self, id: Id) -> &str {
        self.artist(id)
            .map_or(UNKNOWN_ARTIST, |artist| artist.name.as_str())
    }

    pub fn artist_names(&self, track: &Track) -> String {
        let names: Vec<_> = track
            .artist_ids
            .iter()
            .map(|id| self.artist_name(*id))
            .collect();
        names.join(", ")
    }

    pub fn album_title(&self, track: &Track) -> &str {
        self.album(track.album_id)
            .map_or("", |album| album.title.as_str())
    }

    pub fn track_artwork(&self, track: &Track) -> Option<Id> {
        track
            .artwork_id
            .or_else(|| self.album(track.album_id)?.artwork_id)
    }

    pub fn artist_artwork(&self, artist: &Artist) -> Option<Id> {
        artist.artwork_id.or_else(|| {
            self.artist_albums(artist.id)
                .iter()
                .find_map(|id| self.album(*id)?.artwork_id)
        })
    }

    pub fn artworks_of(&self, track: &Track) -> Vec<Id> {
        let artists = track
            .artist_ids
            .iter()
            .filter_map(|id| self.artist_artwork(self.artist(*id)?));
        let mut ids: Vec<Id> = track
            .artwork_id
            .into_iter()
            .chain(
                self.album(track.album_id)
                    .and_then(|album| album.artwork_id),
            )
            .chain(artists)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub fn pinned_tracks(&self, pin: Pin) -> Vec<Id> {
        match pin {
            Pin::Track(id) => self.track(id).map(|track| track.id).into_iter().collect(),
            Pin::Album(id) => self.album_tracks(id).to_vec(),
            Pin::Playlist(id) => self.playlist_tracks(id),
            Pin::Liked => self.liked_tracks(),
        }
    }

    pub fn sorted_albums(&self, sort: AlbumSort) -> Vec<Id> {
        let mut albums: Vec<&Album> = self.data.albums.iter().collect();
        match sort {
            AlbumSort::Title => albums.sort_by(|a, b| a.sort_title.cmp(&b.sort_title)),
            AlbumSort::Artist => albums.sort_by_key(|album| {
                let artist = self.artist(album.artist_id);
                (artist.map(|artist| &artist.sort_name), &album.sort_title)
            }),
            AlbumSort::Year => {
                albums.sort_by_key(|album| (Reverse(album.year), &album.sort_title));
            }
            AlbumSort::Added => albums.sort_by_key(|album| Reverse((album.created_at, album.id))),
        }
        albums.into_iter().map(|album| album.id).collect()
    }

    pub fn sorted_artists(&self, sort: ArtistSort) -> Vec<Id> {
        let mut artists: Vec<&Artist> = self.data.artists.iter().collect();
        artists.sort_by(|a, b| a.sort_name.cmp(&b.sort_name));
        if sort == ArtistSort::Tracks {
            artists.sort_by_key(|artist| Reverse(self.artist_tracks(artist.id).len()));
        }
        artists.into_iter().map(|artist| artist.id).collect()
    }

    pub fn all_tracks(&self) -> Vec<Id> {
        self.data.tracks.iter().map(|track| track.id).collect()
    }

    pub fn sort_tracks(&self, ids: &[Id], sort: TrackSort, descending: bool) -> Vec<Id> {
        let mut tracks: Vec<&Track> = ids.iter().filter_map(|id| self.track(*id)).collect();
        match sort {
            TrackSort::Title => {
                tracks.sort_by_cached_key(|track| (fold(&track.sort_title), track.id));
            }
            TrackSort::Artist => {
                tracks.sort_by_cached_key(|track| (fold(&self.artist_names(track)), track.id));
            }
            TrackSort::Album => tracks.sort_by_cached_key(|track| {
                (
                    fold(self.album_title(track)),
                    track.disc_no,
                    track.track_no,
                    track.id,
                )
            }),
            TrackSort::Duration => tracks.sort_by_key(|track| (track.duration_ms, track.id)),
            TrackSort::Added => tracks.sort_by_key(|track| (track.added_at, track.id)),
        }
        if descending {
            tracks.reverse();
        }
        tracks.into_iter().map(|track| track.id).collect()
    }
}

pub struct SearchIndex {
    entries: Vec<Entry>,
}

struct Entry {
    hit: Hit,
    id: Id,
    tokens: Vec<(String, f64)>,
}

impl SearchIndex {
    pub fn new(library: &Library) -> Self {
        let data = library.data();
        let artists = data
            .artists
            .iter()
            .enumerate()
            .map(|(index, artist)| Entry {
                hit: Hit::Artist(index),
                id: artist.id,
                tokens: weighted(&[(&artist.name, TITLE_WEIGHT)]),
            });
        let albums = data.albums.iter().enumerate().map(|(index, album)| Entry {
            hit: Hit::Album(index),
            id: album.id,
            tokens: weighted(&[
                (&album.title, TITLE_WEIGHT),
                (library.artist_name(album.artist_id), ARTIST_WEIGHT),
            ]),
        });
        let tracks = data.tracks.iter().enumerate().map(|(index, track)| Entry {
            hit: Hit::Track(index),
            id: track.id,
            tokens: weighted(&[
                (&track.title, TITLE_WEIGHT),
                (&library.artist_names(track), ARTIST_WEIGHT),
                (library.album_title(track), ALBUM_WEIGHT),
            ]),
        });
        Self {
            entries: artists.chain(albums).chain(tracks).collect(),
        }
    }

    pub fn search(&self, library: &Library, query: &str, limit: usize) -> Vec<Hit> {
        let query = tokenize(query);
        if query.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<(f64, Hit)> = self
            .entries
            .iter()
            .filter_map(|entry| Some((entry.score(library, &query)?, entry.hit)))
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.truncate(limit);
        found.into_iter().map(|(_, hit)| hit).collect()
    }
}

impl Entry {
    fn score(&self, library: &Library, query: &[String]) -> Option<f64> {
        let mut total = 0.0;
        for wanted in query {
            total += self
                .tokens
                .iter()
                .filter(|(token, _)| token.starts_with(wanted.as_str()))
                .map(|(token, weight)| {
                    if token == wanted {
                        weight * EXACT_BONUS
                    } else {
                        *weight
                    }
                })
                .max_by(f64::total_cmp)?;
        }
        let kind = match self.hit {
            Hit::Artist(_) => LikeKind::Artist,
            Hit::Album(_) => LikeKind::Album,
            Hit::Track(_) => LikeKind::Track,
        };
        if library.is_liked(kind, self.id) {
            total *= LIKED_BONUS;
        }
        Some(total)
    }
}

fn weighted(texts: &[(&str, f64)]) -> Vec<(String, f64)> {
    let mut tokens: Vec<(String, f64)> = Vec::new();
    for (text, weight) in texts {
        for token in tokenize(text) {
            if tokens.iter().all(|(known, _)| *known != token) {
                tokens.push((token, *weight));
            }
        }
    }
    tokens
}
