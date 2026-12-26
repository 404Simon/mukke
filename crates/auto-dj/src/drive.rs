use std::f32::consts::{PI, SQRT_2};

use eternal_core::{Audio, Beat};

const BASS_HZ: f32 = 140.0;
const HATS_HZ: f32 = 6_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Drive {
    pub bass: f32,
    pub hats: f32,
}

#[derive(Clone, Copy)]
enum Pass {
    Low,
    High,
}

#[allow(clippy::cast_precision_loss)]
pub(crate) fn drive(audio: &Audio, beats: &[Beat]) -> Vec<Drive> {
    let rate = audio.sample_rate as f32;
    let mono: Vec<f32> = audio
        .samples
        .chunks_exact(usize::from(audio.channels))
        .map(|frame| frame.iter().sum())
        .collect();
    let bass = filtered(
        filtered(mono.iter().copied(), Pass::Low, BASS_HZ / rate),
        Pass::Low,
        BASS_HZ / rate,
    );
    let hats = filtered(mono.iter().copied(), Pass::High, HATS_HZ / rate);
    let bass = beat_powers(bass, beats, audio.sample_rate);
    let hats = beat_powers(hats, beats, audio.sample_rate);
    bass.into_iter()
        .zip(hats)
        .map(|(bass, hats)| Drive { bass, hats })
        .collect()
}

fn filtered(
    samples: impl Iterator<Item = f32>,
    pass: Pass,
    turns: f32,
) -> impl Iterator<Item = f32> {
    let (sin, cos) = (2.0 * PI * turns).sin_cos();
    let width = sin / SQRT_2;
    let scale = 1.0 / (1.0 + width);
    let middle = match pass {
        Pass::Low => (1.0 - cos) * scale,
        Pass::High => -(1.0 + cos) * scale,
    };
    let edge = middle.abs() / 2.0;
    let (near, far) = (-2.0 * cos * scale, (1.0 - width) * scale);
    let (mut first, mut second) = (0.0, 0.0);
    samples.map(move |sample| {
        let output = edge * sample + first;
        first = middle * sample - near * output + second;
        second = edge * sample - far * output;
        output
    })
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn beat_powers(samples: impl Iterator<Item = f32>, beats: &[Beat], rate: u32) -> Vec<f32> {
    let frame = |seconds: f64| (seconds * f64::from(rate)) as usize;
    let mut samples = samples.skip(beats.first().map_or(0, |beat| frame(beat.start)));
    beats
        .iter()
        .map(|beat| {
            let length = frame(beat.start + beat.duration).saturating_sub(frame(beat.start));
            let power: f32 = samples
                .by_ref()
                .take(length)
                .map(|value| value.powi(2))
                .sum();
            power / length.max(1) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use eternal_core::Features;
    use std::f32::consts::TAU;

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn bass_and_hats_are_told_apart() {
        let tone =
            |hz: f32| (0..44_100).map(move |frame| (TAU * hz * frame as f32 / 44_100.0).sin());
        let samples: Vec<f32> = tone(60.0)
            .chain(tone(1_000.0))
            .chain(tone(10_000.0))
            .collect();
        let beats: Vec<Beat> = (0..3_u8)
            .map(|index| Beat {
                index: usize::from(index),
                start: f64::from(index),
                duration: 1.0,
                start_features: Features::default(),
                features: Features::default(),
            })
            .collect();
        let found = drive(&Audio::new(samples, 44_100, 1), &beats);
        assert!(found[0].bass > 0.3 && found[0].hats < 0.01);
        assert!(found[1].bass < 0.01 && found[1].hats < 0.01);
        assert!(found[2].bass < 0.01 && found[2].hats > 0.3);
    }
}
