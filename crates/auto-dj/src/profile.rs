use eternal_core::{Analysis, Audio, Beat, BranchGraph};
use serde::{Deserialize, Serialize};

use crate::drive::drive;
use crate::harmony::Key;
use crate::pitch::pitch_classes;
use crate::structure::Structure;

pub const VERSION: u32 = 2;
pub const BAR: usize = 4;

const SHORTEST_LOOP: usize = 4 * BAR;
const LOOPS: usize = 24;
const GRID_REACH: usize = 4 * BAR;
const STEADY_BEAT: f64 = 0.06;
const STEADY_SHARE: f64 = 0.8;
const CLEAR_ATTACK: f32 = 1.12;
const SHORTEST_STEADY: usize = 16 * BAR;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
pub struct Jump {
    pub at: f64,
    pub to: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub duration: f64,
    pub tempo: f64,
    pub steady: bool,
    pub key: Option<Key>,
    pub beats: Vec<f64>,
    pub first_bar: usize,
    pub intro_end: usize,
    pub outro_start: usize,
    pub sections: Vec<usize>,
    pub drops: Vec<usize>,
    pub breaks: Vec<usize>,
    pub energy: Vec<f32>,
    pub loops: Vec<Jump>,
}

impl Profile {
    pub fn new(audio: &Audio, analysis: &Analysis, graph: &BranchGraph) -> Self {
        let beats = &analysis.beats;
        let structure = Structure::of(beats, &drive(audio, beats));
        let interval = average_interval(beats);
        Self {
            duration: analysis.duration,
            tempo: 60.0 / interval,
            steady: is_steady(beats, interval),
            key: Key::detect(&pitch_classes(audio)),
            beats: beats.iter().map(|beat| rounded(beat.start)).collect(),
            first_bar: structure.first_bar,
            intro_end: structure.intro_end,
            outro_start: structure.outro_start,
            sections: structure.sections,
            drops: structure.drops,
            breaks: structure.breaks,
            energy: structure.energy,
            loops: loops(beats, graph),
        }
    }

    pub(crate) fn interval(&self) -> f64 {
        60.0 / self.tempo
    }

    pub(crate) fn energy_at(&self, beat: usize) -> f32 {
        self.energy
            .get(beat.saturating_sub(self.first_bar) / BAR)
            .copied()
            .unwrap_or(0.0)
    }

    pub(crate) fn last_bar(&self) -> usize {
        self.bar_at(self.beats.len().saturating_sub(1))
    }

    pub(crate) fn bar_at(&self, beat: usize) -> usize {
        beat.saturating_sub((beat + BAR - self.first_bar) % BAR)
            .max(self.first_bar)
    }

    pub(crate) fn bar_after(&self, seconds: f64) -> usize {
        let beat = self.beats.partition_point(|start| *start < seconds);
        beat + (self.first_bar + BAR - beat % BAR) % BAR
    }

    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn grid(&self, from: usize, to: usize) -> Grid {
        let first = from.saturating_sub(GRID_REACH);
        let last = (to + GRID_REACH).min(self.beats.len());
        let points = self.beats.get(first..last).unwrap_or_default();
        let count = points.len() as f64;
        if points.len() < BAR {
            return Grid {
                origin: points.first().copied().unwrap_or(0.0) - first as f64 * self.interval(),
                interval: self.interval(),
            };
        }
        let middle = first as f64 + (count - 1.0) / 2.0;
        let average = points.iter().sum::<f64>() / count;
        let (mut rise, mut run) = (0.0, 0.0);
        for (offset, time) in points.iter().enumerate() {
            let step = (first + offset) as f64 - middle;
            rise += step * (time - average);
            run += step * step;
        }
        let interval = rise / run;
        Grid {
            origin: average - middle * interval,
            interval,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    origin: f64,
    pub interval: f64,
}

impl Grid {
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn time_of(&self, beat: usize) -> f64 {
        (self.origin + beat as f64 * self.interval).max(0.0)
    }
}

fn rounded(seconds: f64) -> f64 {
    (seconds * 10_000.0).round() / 10_000.0
}

#[allow(clippy::cast_precision_loss)]
fn average_interval(beats: &[Beat]) -> f64 {
    match beats {
        [first, .., last] => (last.start - first.start) / (beats.len() - 1) as f64,
        _ => 0.5,
    }
}

#[allow(clippy::cast_precision_loss)]
fn is_steady(beats: &[Beat], interval: f64) -> bool {
    let even = beats
        .iter()
        .filter(|beat| (beat.duration / interval - 1.0).abs() < STEADY_BEAT)
        .count();
    let attack: f32 = beats
        .iter()
        .map(|beat| beat.features.onset_profile[0])
        .sum();
    let average: f32 = beats.iter().map(|beat| beat.features.onset_strength).sum();
    beats.len() >= SHORTEST_STEADY
        && even as f64 >= STEADY_SHARE * beats.len() as f64
        && attack >= CLEAR_ATTACK * average
}

fn loops(beats: &[Beat], graph: &BranchGraph) -> Vec<Jump> {
    let mut found: Vec<_> = graph
        .branches
        .iter()
        .enumerate()
        .flat_map(|(from, branches)| branches.iter().map(move |branch| (from, branch)))
        .filter(|(from, branch)| {
            *from >= branch.destination + SHORTEST_LOOP && branch.distance <= graph.threshold
        })
        .collect();
    found.sort_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance));
    found
        .into_iter()
        .take(LOOPS)
        .filter_map(|(from, branch)| {
            Some(Jump {
                at: rounded(beats.get(from)?.start),
                to: rounded(beats.get(branch.destination)?.start),
            })
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn profile(tempo: f64, bars: usize) -> Profile {
        let interval = 60.0 / tempo;
        let count = bars * BAR;
        Profile {
            duration: count as f64 * interval,
            tempo,
            steady: true,
            key: None,
            beats: (0..count).map(|beat| beat as f64 * interval).collect(),
            first_bar: 0,
            intro_end: 8 * BAR,
            outro_start: (bars - 8) * BAR,
            sections: vec![8 * BAR, (bars / 2) * BAR, (bars - 8) * BAR],
            drops: Vec::new(),
            breaks: Vec::new(),
            energy: vec![1.0; bars],
            loops: Vec::new(),
        }
    }

    #[test]
    fn a_grid_smooths_jittery_beats() {
        let mut song = profile(120.0, 32);
        for (index, beat) in song.beats.iter_mut().enumerate() {
            *beat += if index % 2 == 0 { 0.005 } else { -0.005 };
        }
        let grid = song.grid(32, 64);
        assert!((grid.interval - 0.5).abs() < 1e-4);
        assert!((grid.time_of(48) - 24.0).abs() < 1e-3);
    }

    #[test]
    fn bars_are_counted_from_the_first_one() {
        let song = Profile {
            first_bar: 2,
            ..profile(120.0, 32)
        };
        assert_eq!(song.bar_at(9), 6);
        assert_eq!(song.bar_at(1), 2);
        assert_eq!(song.bar_after(3.1), 10);
    }
}
