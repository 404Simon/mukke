use std::collections::HashMap;

use mukke_api::Id;

use crate::app::AppState;
use crate::similar::index::{Index, Song};
use crate::similar::random::Random;
use crate::time::now_ms;

const DAY_MS: f32 = 24.0 * 60.0 * 60.0 * 1000.0;
const HALF_LIFE_DAYS: f32 = 45.0;
const LIKE_WEIGHT: f32 = 2.0;
const SAME_TASTE: f32 = 0.6;
const PICKS_PER_FAVOURITE: usize = 4;

pub struct Favourite<'a> {
    pub song: &'a Song,
    pub weight: f32,
}

pub struct Taste<'a> {
    pub favourites: Vec<Favourite<'a>>,
    pub picks_per_favourite: usize,
}

impl<'a> Taste<'a> {
    pub async fn load(state: &AppState, index: &'a Index, user_id: Id) -> anyhow::Result<Self> {
        let likes = sqlx::query_scalar!(
            r#"SELECT item_id AS "item_id!: Id" FROM likes WHERE user_id = ? AND kind = 'track'"#,
            user_id
        )
        .fetch_all(&state.db.reader)
        .await?;
        let plays = sqlx::query!(
            r#"SELECT track_id AS "track_id!: Id", started_at AS "started_at!: i64"
               FROM plays WHERE user_id = ?"#,
            user_id
        )
        .fetch_all(&state.db.reader)
        .await?;
        let mut listened: HashMap<Id, f32> = HashMap::new();
        let now = now_ms();
        for play in plays {
            *listened.entry(play.track_id).or_default() += freshness(now - play.started_at);
        }
        let mut weights: HashMap<Id, f32> = listened
            .into_iter()
            .map(|(id, plays)| (id, plays.ln_1p()))
            .collect();
        for id in likes {
            *weights.entry(id).or_default() += LIKE_WEIGHT;
        }
        Ok(Self::new(index, &weights))
    }

    fn new(index: &'a Index, weights: &HashMap<Id, f32>) -> Self {
        let mut favourites: Vec<Favourite> = index
            .songs
            .iter()
            .filter_map(|song| {
                let weight = *weights.get(&song.id)?;
                Some(Favourite { song, weight })
            })
            .collect();
        favourites.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        Self {
            favourites,
            picks_per_favourite: PICKS_PER_FAVOURITE,
        }
    }

    pub fn of_song(index: &'a Index, id: Id) -> Self {
        let favourite = index.find(id).map(|song| Favourite { song, weight: 1.0 });
        Self {
            favourites: favourite.into_iter().collect(),
            picks_per_favourite: usize::MAX,
        }
    }

    fn groups(&self) -> Vec<Vec<&Favourite<'a>>> {
        let mut groups: Vec<Vec<&Favourite>> = Vec::new();
        for favourite in &self.favourites {
            let home = groups
                .iter_mut()
                .filter_map(|group| Some((group.first()?.song.closeness(favourite.song), group)))
                .filter(|(closeness, _)| *closeness >= SAME_TASTE)
                .max_by(|(a, _), (b, _)| a.total_cmp(b));
            match home {
                Some((_, group)) => group.push(favourite),
                None => groups.push(vec![favourite]),
            }
        }
        groups.sort_by(|a, b| total_weight(b).total_cmp(&total_weight(a)));
        groups
    }

    pub fn seeds(&self, count: usize, random: &mut Random) -> Vec<&'a Song> {
        let mut groups: Vec<Vec<&Song>> = self
            .groups()
            .into_iter()
            .map(|group| {
                let mut drawn: Vec<(f32, &Song)> = group
                    .into_iter()
                    .map(|favourite| (random.next().powf(1.0 / favourite.weight), favourite.song))
                    .collect();
                drawn.sort_by(|(a, _), (b, _)| a.total_cmp(b));
                drawn.into_iter().map(|(_, song)| song).collect()
            })
            .collect();
        let mut seeds = Vec::new();
        while seeds.len() < count && groups.iter().any(|group| !group.is_empty()) {
            seeds.extend(groups.iter_mut().filter_map(Vec::pop));
        }
        seeds.truncate(count);
        seeds
    }
}

fn total_weight(group: &[&Favourite]) -> f32 {
    group.iter().map(|favourite| favourite.weight).sum()
}

#[expect(clippy::cast_precision_loss)]
fn freshness(age_ms: i64) -> f32 {
    0.5_f32.powf(age_ms.max(0) as f32 / DAY_MS / HALF_LIFE_DAYS)
}
