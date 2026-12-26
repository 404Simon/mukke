use crate::choice::Fit;
use crate::harmony::Harmony;
use crate::profile::Profile;

const TEMPO_WEIGHT: f32 = 0.6;

pub fn affinity(from: &Profile, to: &Profile) -> f32 {
    let fit = Fit::between(from, to);
    let tempo = fit.map_or(0.0, |fit| fit.closeness());
    let harmony = Harmony::between(from.key, to.key, fit.map_or(1.0, |fit| fit.rate));
    tempo * TEMPO_WEIGHT + harmony.score() * (1.0 - TEMPO_WEIGHT)
}

pub fn order(songs: &[Option<Profile>]) -> Vec<usize> {
    let mut open: Vec<usize> = (1..songs.len()).collect();
    let mut ordered: Vec<usize> = (0..songs.len().min(1)).collect();
    while let Some(&last) = ordered.last() {
        let score = |next: usize| match (&songs[last], &songs[next]) {
            (Some(from), Some(to)) => affinity(from, to),
            _ => 0.0,
        };
        let best = open
            .iter()
            .enumerate()
            .rev()
            .map(|(position, song)| (position, score(*song)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b));
        let Some((position, _)) = best else { break };
        ordered.push(open.remove(position));
    }
    ordered
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harmony::Key;
    use crate::profile::tests::profile;

    fn song(tempo: f64, pitch: u8) -> Profile {
        Profile {
            key: Some(Key {
                pitch,
                minor: false,
            }),
            ..profile(tempo, 64)
        }
    }

    #[test]
    fn songs_that_mix_well_follow_each_other() {
        let songs = [
            Some(song(120.0, 0)),
            Some(song(90.0, 6)),
            Some(song(124.0, 6)),
            Some(song(122.0, 7)),
        ];
        assert_eq!(order(&songs), [0, 3, 2, 1]);
    }

    #[test]
    fn unknown_songs_keep_their_order_at_the_end() {
        let songs = [Some(song(120.0, 0)), None, None, Some(song(120.0, 0))];
        assert_eq!(order(&songs), [0, 3, 1, 2]);
        assert_eq!(order(&[]), Vec::<usize>::new());
    }

    #[test]
    fn half_the_tempo_still_fits() {
        let (fast, slow) = (profile(172.0, 64), profile(86.0, 64));
        assert!(affinity(&fast, &slow) > affinity(&fast, &profile(130.0, 64)));
    }
}
