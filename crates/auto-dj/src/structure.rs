use eternal_core::Beat;

use crate::profile::BAR;

const QUIETER_THAN_BODY_DB: f32 = 4.0;
const SILENT_DB: f32 = 24.0;
const LATEST_INTRO_END: f64 = 0.35;
const EARLIEST_OUTRO: f64 = 0.6;
const PHRASE_BARS: usize = 4;

pub(crate) struct Structure {
    pub first_bar: usize,
    pub intro_end: usize,
    pub outro_start: usize,
    pub sections: Vec<usize>,
    pub energy: Vec<f32>,
}

struct Bar {
    loudness: f32,
    sound: Vec<f32>,
}

impl Structure {
    pub(crate) fn of(beats: &[Beat]) -> Self {
        let first_bar = first_bar(beats);
        let bars: Vec<Bar> = beats
            .get(first_bar..)
            .unwrap_or_default()
            .as_chunks::<BAR>()
            .0
            .iter()
            .map(|bar| Bar::new(bar))
            .collect();
        let body = body_loudness(&bars);
        let (intro, outro) = body_range(&bars, body);
        let beat_of = |bar: usize| first_bar + bar * BAR;
        Self {
            first_bar,
            intro_end: beat_of(intro),
            outro_start: beat_of(outro),
            sections: section_starts(&bars).into_iter().map(beat_of).collect(),
            energy: bars
                .iter()
                .map(|bar| (1.0 + (bar.loudness - body) / SILENT_DB).clamp(0.0, 1.0))
                .map(|energy| (energy * 100.0).round() / 100.0)
                .collect(),
        }
    }
}

impl Bar {
    #[allow(clippy::cast_precision_loss)]
    fn new(beats: &[Beat]) -> Self {
        let count = beats.len() as f32;
        let mean = |value: &dyn Fn(&Beat) -> f32| beats.iter().map(value).sum::<f32>() / count;
        let loudness = mean(&|beat| beat.features.loudness_db);
        let mut sound: Vec<f32> = (0..beats[0].features.spectral_bands.len())
            .map(|band| {
                mean(&|beat| beat.features.spectral_bands[band])
                    .max(1e-6)
                    .ln()
            })
            .collect();
        sound.push(loudness / 4.0);
        Self { loudness, sound }
    }
}

fn first_bar(beats: &[Beat]) -> usize {
    let mut accents = [0.0_f32; BAR];
    let bass = |beat: &Beat| beat.start_features.spectral_bands[..2].iter().sum::<f32>();
    let loudest = beats.iter().map(bass).fold(f32::EPSILON, f32::max);
    for (index, pair) in beats.windows(2).enumerate() {
        let harmony: f32 = pair[0]
            .features
            .chroma
            .iter()
            .zip(pair[1].features.chroma)
            .map(|(before, after)| (before - after).abs())
            .sum();
        accents[(index + 1) % BAR] += harmony + bass(&pair[1]) / loudest;
    }
    (0..BAR)
        .rev()
        .max_by(|a, b| accents[*a].total_cmp(&accents[*b]))
        .unwrap_or(0)
}

fn body_loudness(bars: &[Bar]) -> f32 {
    let mut sorted: Vec<f32> = bars.iter().map(|bar| bar.loudness).collect();
    sorted.sort_by(f32::total_cmp);
    sorted.get(sorted.len() * 3 / 5).copied().unwrap_or(0.0)
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn body_range(bars: &[Bar], body: f32) -> (usize, usize) {
    let full = |pair: &[Bar]| {
        pair.iter()
            .all(|bar| bar.loudness >= body - QUIETER_THAN_BODY_DB)
    };
    let start = bars.windows(2).position(full).unwrap_or(0);
    let end = bars
        .windows(2)
        .rposition(full)
        .map_or(bars.len(), |bar| bar + 2);
    let share = |part: f64| (bars.len() as f64 * part) as usize;
    (
        start.min(share(LATEST_INTRO_END)),
        end.max(share(EARLIEST_OUTRO)),
    )
}

#[allow(clippy::cast_precision_loss)]
fn section_starts(bars: &[Bar]) -> Vec<usize> {
    let average = |bars: &[Bar], band: usize| {
        bars.iter().map(|bar| bar.sound[band]).sum::<f32>() / bars.len() as f32
    };
    let change: Vec<f32> = (0..bars.len())
        .map(|bar| {
            if bar < PHRASE_BARS || bar + PHRASE_BARS > bars.len() {
                return 0.0;
            }
            let (before, after) = (&bars[bar - PHRASE_BARS..bar], &bars[bar..bar + PHRASE_BARS]);
            (0..bars[bar].sound.len())
                .map(|band| (average(before, band) - average(after, band)).powi(2))
                .sum::<f32>()
                .sqrt()
        })
        .collect();
    let typical = change.iter().sum::<f32>() / change.len().max(1) as f32;
    (0..change.len())
        .filter(|&bar| {
            let near = bar.saturating_sub(PHRASE_BARS - 1)..(bar + PHRASE_BARS).min(change.len());
            change[bar] > typical && change[near].iter().all(|other| *other <= change[bar])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use eternal_core::Features;

    fn song(bars: &[f32]) -> Vec<Beat> {
        bars.iter()
            .flat_map(|loudness| {
                (0..BAR).map(|beat| {
                    let kick = if beat == 0 { 1.0 } else { 0.2 };
                    let features = Features {
                        loudness_db: *loudness,
                        spectral_bands: [kick, kick, 0.1, 0.1, 0.1, 0.1],
                        ..Features::default()
                    };
                    Beat {
                        index: 0,
                        start: 0.0,
                        duration: 0.5,
                        start_features: features.clone(),
                        features,
                    }
                })
            })
            .collect()
    }

    #[test]
    fn quiet_edges_are_the_intro_and_the_outro() {
        let mut bars = vec![-30.0; 8];
        bars.extend([-10.0; 32]);
        bars.extend([-30.0; 8]);
        let found = Structure::of(&song(&bars));
        assert_eq!(found.first_bar, 0);
        assert_eq!(found.intro_end, 8 * BAR);
        assert_eq!(found.outro_start, 40 * BAR);
        assert_eq!(found.sections, [8 * BAR, 40 * BAR]);
        assert!(found.energy[0] < 0.2 && found.energy[20] > 0.9);
    }

    #[test]
    fn bars_start_on_the_heavy_beat() {
        let mut beats = song(&[-10.0; 24]);
        beats.drain(..3);
        assert_eq!(Structure::of(&beats).first_bar, 1);
    }

    #[test]
    fn a_song_without_beats_has_no_structure() {
        let found = Structure::of(&[]);
        assert_eq!((found.intro_end, found.outro_start), (0, 0));
    }
}
