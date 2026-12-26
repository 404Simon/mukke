use std::f32::consts::TAU;

use eternal_core::Audio;
use realfft::RealFftPlanner;

const FRAME: usize = 16_384;
const LOWEST_HZ: f32 = 65.0;
const HIGHEST_HZ: f32 = 2_000.0;
const A4_HZ: f32 = 440.0;
const A4_MIDI: f32 = 69.0;
const ROOTS: [(usize, f32); 3] = [(0, 1.0), (5, 0.5), (8, 0.25)];

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub(crate) fn pitch_classes(audio: &Audio) -> [f32; 12] {
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FRAME);
    let mut input = fft.make_input_vec();
    let mut spectrum = fft.make_output_vec();
    let window: Vec<f32> = (0..FRAME)
        .map(|index| 0.5 - 0.5 * (TAU * index as f32 / FRAME as f32).cos())
        .collect();
    let bin_hz = audio.sample_rate as f32 / FRAME as f32;
    let bins = (LOWEST_HZ / bin_hz) as usize..(HIGHEST_HZ / bin_hz) as usize;
    let channels = usize::from(audio.channels);
    let mut total = [0.0; 12];
    for frame in audio.samples.chunks_exact(FRAME * channels) {
        for ((target, sample), weight) in input
            .iter_mut()
            .zip(frame.chunks_exact(channels))
            .zip(&window)
        {
            *target = sample.iter().sum::<f32>() * weight;
        }
        if fft.process(&mut input, &mut spectrum).is_err() {
            continue;
        }
        let mut classes = [0.0; 12];
        for bin in bins.clone() {
            let strength = spectrum[bin].norm();
            let is_peak =
                strength > spectrum[bin - 1].norm() && strength >= spectrum[bin + 1].norm();
            if is_peak {
                let midi = A4_MIDI + 12.0 * (bin as f32 * bin_hz / A4_HZ).log2();
                for (interval, share) in ROOTS {
                    classes[(midi.round() as usize + interval) % 12] += strength.sqrt() * share;
                }
            }
        }
        let loudest = classes.iter().copied().fold(f32::EPSILON, f32::max);
        for (sum, class) in total.iter_mut().zip(classes) {
            *sum += class / loudest;
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn a_chord_is_heard_at_its_pitches() {
        let samples: Vec<f32> = (0..FRAME * 4)
            .map(|frame| {
                [261.63, 329.63, 392.0]
                    .iter()
                    .map(|hz| (TAU * hz * frame as f32 / 44_100.0).sin() * 0.3)
                    .sum::<f32>()
            })
            .collect();
        let classes = pitch_classes(&Audio::new(samples, 44_100, 1));
        let mut ranked: Vec<usize> = (0..12).collect();
        ranked.sort_by(|a, b| classes[*b].total_cmp(&classes[*a]));
        ranked.truncate(3);
        ranked.sort_unstable();
        assert_eq!(ranked, [0, 4, 7]);
    }
}
