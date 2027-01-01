use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use eternal_core::{Audio, BranchGraph, PlaybackPlanner, Step, decode};
use serde::Deserialize;

const FADE_MILLIS: usize = 2;

#[derive(Deserialize)]
struct Prepared {
    analysis: Analysis,
    graph: Graph,
}

#[derive(Deserialize)]
struct Analysis {
    beats: Vec<Beat>,
}

#[derive(Deserialize)]
struct Beat {
    start: f64,
    duration: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Graph {
    branches: Vec<Vec<eternal_core::Branch>>,
    threshold: f32,
    last_branch_point: usize,
}

pub struct Song {
    samples: Vec<i16>,
    pub sample_rate: u32,
    pub channels: usize,
    beats: Vec<Range<usize>>,
    graph: BranchGraph,
}

impl Song {
    pub fn open(path: &Path, prepared: &str) -> Result<Self, String> {
        let audio = decode(path).map_err(|error| error.to_string())?;
        Self::new(&audio, prepared)
    }

    fn new(audio: &Audio, prepared: &str) -> Result<Self, String> {
        let Prepared { analysis, graph } =
            serde_json::from_str(prepared).map_err(|error| error.to_string())?;
        let (channels, samples) = to_stereo(audio);
        let frames = samples.len() / channels;
        let beats: Vec<_> = analysis
            .beats
            .iter()
            .map(|beat| {
                let start = frame_at(beat.start, audio.sample_rate).min(frames);
                let end = frame_at(beat.start + beat.duration, audio.sample_rate);
                start..end.clamp(start, frames)
            })
            .collect();
        if beats.iter().all(Range::is_empty) || beats.len() != graph.branches.len() {
            return Err("the jumps do not match the audio".to_owned());
        }
        let targets = graph.branches.iter().flatten().map(|jump| jump.destination);
        if targets
            .chain([graph.last_branch_point])
            .any(|beat| beat >= beats.len())
        {
            return Err("a jump leads past the last beat".to_owned());
        }
        Ok(Self {
            samples,
            sample_rate: audio.sample_rate,
            channels,
            beats,
            graph: BranchGraph {
                branches: graph.branches,
                threshold: graph.threshold,
                last_branch_point: graph.last_branch_point,
            },
        })
    }

    pub fn longest_beat(&self) -> usize {
        self.beats.iter().map(Range::len).max().unwrap_or(0)
    }

    fn beat_at(&self, frame: usize) -> usize {
        self.beats
            .partition_point(|beat| beat.start <= frame)
            .saturating_sub(1)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Played {
    pub beat: usize,
    pub jumped_from: Option<usize>,
    pub first_frame: usize,
    pub frames: usize,
}

pub struct Walk {
    song: Arc<Song>,
    planner: PlaybackPlanner,
    pending: Step,
    offset: usize,
}

impl Walk {
    #[expect(
        clippy::indexing_slicing,
        reason = "a song has beats, and every jump leads to one"
    )]
    pub fn new(song: Arc<Song>, seconds: f64, seed: u64) -> Self {
        let mut planner = PlaybackPlanner::with_seed(song.graph.clone(), seed);
        let frame = frame_at(seconds, song.sample_rate);
        let beat = song.beat_at(frame);
        planner.continue_from(beat);
        let offset = frame
            .saturating_sub(song.beats[beat].start)
            .min(song.beats[beat].len());
        Self {
            song,
            planner,
            pending: Step {
                beat,
                jumped_from: None,
            },
            offset,
        }
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "beats lie inside the samples, and the output holds the longest beat"
    )]
    pub fn play_beat(&mut self, output: &mut [i16]) -> Played {
        let next = self.planner.next_step().unwrap_or(Step {
            beat: 0,
            jumped_from: Some(self.pending.beat),
        });
        let fades_out = next.jumped_from.is_some();
        let step = std::mem::replace(&mut self.pending, next);
        let offset = std::mem::take(&mut self.offset);
        let beat = &self.song.beats[step.beat];
        let frames = beat.start + offset..beat.end;
        let channels = self.song.channels;
        let output = &mut output[..frames.len() * channels];
        output.copy_from_slice(&self.song.samples[frames.start * channels..frames.end * channels]);
        let fade = (self.song.sample_rate as usize * FADE_MILLIS / 1000).min(frames.len() / 2);
        if step.jumped_from.is_some() || offset > 0 {
            ramp(output.chunks_exact_mut(channels).take(fade), fade);
        }
        if fades_out {
            ramp(output.chunks_exact_mut(channels).rev().take(fade), fade);
        }
        Played {
            beat: step.beat,
            jumped_from: step.jumped_from,
            first_frame: frames.start,
            frames: frames.len(),
        }
    }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn ramp<'a>(frames: impl Iterator<Item = &'a mut [i16]>, length: usize) {
    for (position, frame) in frames.enumerate() {
        for sample in frame {
            *sample = (i32::from(*sample) * position as i32 / length as i32) as i16;
        }
    }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn frame_at(seconds: f64, sample_rate: u32) -> usize {
    (seconds * f64::from(sample_rate)).round() as usize
}

#[expect(clippy::cast_possible_truncation)]
fn to_stereo(audio: &Audio) -> (usize, Vec<i16>) {
    let source = usize::from(audio.channels);
    let channels = source.min(2);
    let samples = audio
        .samples
        .chunks_exact(source)
        .flat_map(|frame| frame.iter().take(channels))
        .map(|sample| (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)
        .collect();
    (channels, samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1000;
    const PREPARED: &str = r#"{
        "analysis": {"beats": [
            {"start": 0.0, "duration": 0.5},
            {"start": 0.5, "duration": 0.5},
            {"start": 1.0, "duration": 0.5},
            {"start": 1.5, "duration": 0.9}
        ]},
        "graph": {
            "branches": [[], [], [{"destination": 0, "distance": 0.1}], []],
            "threshold": 0.2,
            "lastBranchPoint": 2
        }
    }"#;

    fn song() -> Arc<Song> {
        let audio = Audio::new(vec![0.5_f32; 4000], RATE, 2);
        Arc::new(Song::new(&audio, PREPARED).expect("song"))
    }

    #[test]
    fn a_walk_starts_at_the_requested_position() {
        let song = song();
        let mut output = vec![0; song.longest_beat() * song.channels];
        let mut walk = Walk::new(song, 0.7, 1);
        assert_eq!(
            walk.play_beat(&mut output),
            Played {
                beat: 1,
                jumped_from: None,
                first_frame: 700,
                frames: 300,
            }
        );
    }

    #[test]
    fn a_walk_never_ends_and_fades_around_jumps() {
        let song = song();
        let mut output = vec![0; song.longest_beat() * song.channels];
        let mut walk = Walk::new(song, 0.0, 1);
        let mut jumps = 0;
        for _ in 0..200 {
            let played = walk.play_beat(&mut output);
            if played.jumped_from.is_some() {
                assert_eq!(output[0], 0);
                jumps += 1;
            }
            assert!(output[played.frames] > 0);
        }
        assert!(jumps > 0);
    }

    #[test]
    fn beats_past_the_audio_are_cut() {
        assert_eq!(song().beats[3], 1500..2000);
    }

    #[test]
    fn jumps_for_another_track_are_rejected() {
        let audio = Audio::new(vec![0.5_f32; 4000], RATE, 2);
        let other = PREPARED.replace("[[], [],", "[[],");
        assert!(Song::new(&audio, &other).is_err());
    }

    #[test]
    fn jumps_past_the_last_beat_are_rejected() {
        let audio = Audio::new(vec![0.5_f32; 4000], RATE, 2);
        let other = PREPARED.replace("\"destination\": 0", "\"destination\": 4");
        assert!(Song::new(&audio, &other).is_err());
    }
}
