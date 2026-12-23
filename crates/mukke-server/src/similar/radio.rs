use std::collections::HashSet;

use mukke_api::Id;

use super::index::{Index, Song};
use super::random::Random;

const CLOSE: f32 = 0.65;
const SONG_LENGTH_MS: std::ops::RangeInclusive<i64> = 45_000..=15 * 60 * 1000;
const FLOW: f32 = 0.35;
const VARIETY: f32 = 0.08;
const ARTIST_GAP: usize = 4;

pub fn closest(index: &Index, id: Id, limit: usize) -> Vec<Id> {
    let Some(seed) = index.find(id) else {
        return Vec::new();
    };
    let mut found = candidates(index, &[seed], &HashSet::new());
    found.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    let mut picked: Vec<&Song> = Vec::new();
    for (song, _) in found {
        if picked.len() == limit {
            break;
        }
        if !picked.iter().any(|other| song.is_version_of(other)) {
            picked.push(song);
        }
    }
    picked.into_iter().map(|song| song.id).collect()
}

pub fn sequence(
    index: &Index,
    seeds: &[Id],
    exclude: &HashSet<Id>,
    limit: usize,
    random: &mut Random,
) -> Vec<Id> {
    let seeds: Vec<&Song> = seeds.iter().filter_map(|id| index.find(*id)).collect();
    let Some(mut previous) = seeds.last().copied() else {
        return Vec::new();
    };
    let mut open = candidates(index, &seeds, exclude);
    let mut queue: Vec<&Song> = Vec::new();
    while queue.len() < limit {
        let recent = &queue[queue.len().saturating_sub(ARTIST_GAP)..];
        let rank = |(song, closeness): &(&Song, f32), chance: f32| {
            let repeats = recent.iter().any(|other| song.shares_artist(other));
            closeness * (1.0 - FLOW) + song.closeness(previous) * FLOW + chance * VARIETY
                - f32::from(u8::from(repeats))
        };
        let best = open
            .iter()
            .enumerate()
            .map(|(position, candidate)| (position, rank(candidate, random.next())))
            .max_by(|(_, a), (_, b)| a.total_cmp(b));
        let Some((position, _)) = best else { break };
        let (song, _) = open.swap_remove(position);
        open.retain(|(other, _)| !other.is_version_of(song));
        queue.push(song);
        previous = song;
    }
    queue.into_iter().map(|song| song.id).collect()
}

fn candidates<'a>(
    index: &'a Index,
    seeds: &[&Song],
    exclude: &HashSet<Id>,
) -> Vec<(&'a Song, f32)> {
    index
        .songs
        .iter()
        .filter(|song| {
            SONG_LENGTH_MS.contains(&song.duration_ms)
                && !exclude.contains(&song.id)
                && !seeds
                    .iter()
                    .any(|seed| seed.id == song.id || song.is_version_of(seed))
        })
        .filter_map(|song| {
            let closeness = seeds
                .iter()
                .map(|seed| song.closeness(seed))
                .max_by(f32::total_cmp)?;
            (closeness >= CLOSE).then_some((song, closeness))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TECHNO: [f32; 3] = [1.0, 0.0, 0.0];
    const SCHLAGER: [f32; 3] = [0.0, 1.0, 0.0];
    const LONELY: [f32; 3] = [0.0, 0.0, 1.0];

    struct Library {
        songs: Vec<Song>,
    }

    impl Library {
        fn new() -> Self {
            Self { songs: Vec::new() }
        }

        fn add(&mut self, title: &str, artist: Id, genre: [f32; 3], tint: f32) -> Id {
            let id = Id::new();
            let mut vector = genre.to_vec();
            vector[2] += tint;
            self.songs.push(Song {
                id,
                artists: vec![artist],
                key: title.to_owned(),
                duration_ms: 200_000,
                vector: super::super::analyser::normalise(vector),
            });
            id
        }

        fn index(self) -> Index {
            Index::at_origin(self.songs)
        }
    }

    #[test]
    fn only_close_songs_are_found_and_the_closest_comes_first() {
        let mut library = Library::new();
        let seed = library.add("seed", Id::new(), TECHNO, 0.0);
        let far = library.add("far", Id::new(), TECHNO, 0.4);
        let near = library.add("near", Id::new(), TECHNO, 0.1);
        library.add("other", Id::new(), SCHLAGER, 0.0);
        assert_eq!(closest(&library.index(), seed, 10), [near, far]);
    }

    #[test]
    fn nothing_close_means_nothing_at_all() {
        let mut library = Library::new();
        let lonely = library.add("lonely", Id::new(), LONELY, 0.0);
        library.add("a", Id::new(), TECHNO, 0.0);
        library.add("b", Id::new(), SCHLAGER, 0.0);
        let index = library.index();
        assert_eq!(closest(&index, lonely, 10), []);
        assert_eq!(
            sequence(
                &index,
                &[lonely],
                &HashSet::new(),
                10,
                &mut Random::seeded(1)
            ),
            []
        );
        assert_eq!(
            sequence(
                &index,
                &[Id::new()],
                &HashSet::new(),
                10,
                &mut Random::seeded(1)
            ),
            []
        );
    }

    #[test]
    fn a_radio_skips_known_songs_and_other_versions() {
        let mut library = Library::new();
        let artist = Id::new();
        let seed = library.add("hit", artist, TECHNO, 0.0);
        library.add("hit", artist, TECHNO, 0.01);
        let played = library.add("played", Id::new(), TECHNO, 0.0);
        let fresh = library.add("fresh", Id::new(), TECHNO, 0.1);
        let exclude = HashSet::from([played]);
        assert_eq!(
            sequence(
                &library.index(),
                &[seed],
                &exclude,
                10,
                &mut Random::seeded(1)
            ),
            [fresh]
        );
    }

    #[test]
    fn a_radio_spreads_out_artists() {
        let mut library = Library::new();
        let favourite = Id::new();
        let seed = library.add("seed", Id::new(), TECHNO, 0.0);
        let hits: Vec<Id> = (0..4)
            .map(|number| library.add(&format!("hit {number}"), favourite, TECHNO, 0.0))
            .collect();
        for number in 0..8 {
            library.add(&format!("filler {number}"), Id::new(), TECHNO, 0.3);
        }
        let queue = sequence(
            &library.index(),
            &[seed],
            &HashSet::new(),
            10,
            &mut Random::seeded(1),
        );
        let places: Vec<usize> = (0..queue.len())
            .filter(|at| hits.contains(&queue[*at]))
            .collect();
        assert!(
            places.windows(2).all(|pair| pair[1] - pair[0] > ARTIST_GAP),
            "{places:?}"
        );
    }
}
