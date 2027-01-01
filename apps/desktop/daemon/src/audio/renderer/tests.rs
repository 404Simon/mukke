use std::path::Path;

use eternal_walk::Song;
use tokio::sync::mpsc::unbounded_channel;

use super::*;
use crate::audio::file::MediaFile;

const RATE: usize = 48_000;

fn write_wav(path: &Path, samples: &[i16]) {
    let bytes = u32::try_from(samples.len() * 2).expect("short file");
    let rate = u32::try_from(RATE).expect("rate");
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(rate.to_le_bytes());
    file.extend((rate * 2).to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    std::fs::write(path, file).expect("write");
}

struct Bench {
    folder: tempfile::TempDir,
    renderer: Renderer,
}

impl Bench {
    fn new() -> Self {
        let (notices, _) = unbounded_channel();
        let clock = Arc::new(Clock::new(u32::try_from(RATE).expect("rate")));
        Self {
            folder: tempfile::tempdir().expect("folder"),
            renderer: Renderer::new(clock, notices),
        }
    }

    #[expect(clippy::cast_precision_loss)]
    fn cue(&self, samples: &[i16]) -> Cue {
        let key = Id::new();
        let path = self.folder.path().join(key.to_string());
        write_wav(&path, samples);
        Cue {
            key,
            file: MediaFile::complete(path),
            gain: 1.0,
            duration_ms: samples.len() as f64 * 1000.0 / RATE as f64,
        }
    }

    fn play(&mut self, frames: usize) -> Vec<f32> {
        let mut heard = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        while heard.len() < frames && Instant::now() < deadline {
            let mut mix = [0.0; CHUNK * CHANNELS];
            let count = self.renderer.mix(&mut mix);
            self.renderer.written += count as u64;
            heard.extend(mix[..count * CHANNELS].iter().step_by(CHANNELS));
            if count < CHUNK {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        heard.truncate(frames);
        heard
    }

    fn started(&self) -> Vec<(u64, Id)> {
        let marks = self.renderer.marks.iter();
        marks
            .filter_map(|(frame, notice)| match notice {
                Notice::Started(key) => Some((*frame, *key)),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn tracks_follow_each_other_without_a_gap() {
    let mut bench = Bench::new();
    let first = bench.cue(&vec![8192; 10_000]);
    let second = bench.cue(&vec![16384; 10_000]);
    let key = second.key;
    bench.renderer.obey(Command::Load {
        cue: first,
        position_ms: 0.0,
    });
    bench.renderer.obey(Command::Next(Some(second)));
    let heard = bench.play(20_000);
    assert!(
        heard[..10_000]
            .iter()
            .all(|sample| (sample - 0.25).abs() < 1e-4)
    );
    assert!(
        heard[10_000..]
            .iter()
            .all(|sample| (sample - 0.5).abs() < 1e-4)
    );
    assert_eq!(bench.started(), [(10_000, key)]);
}

#[test]
fn a_seek_starts_at_the_exact_frame() {
    let mut bench = Bench::new();
    let ramp: Vec<i16> = (0..30_000).collect();
    let cue = bench.cue(&ramp);
    bench.renderer.obey(Command::Load {
        cue,
        position_ms: 250.0,
    });
    let heard = bench.play(100);
    assert!((heard[0] * 32_768.0 - 12_000.0).abs() < 1.0);
    let (_, position) = bench.renderer.clock.position().expect("position");
    assert!((position - 250.0).abs() < 1.0);
}

#[test]
fn a_crossfade_overlaps_the_tracks() {
    let mut bench = Bench::new();
    let first = bench.cue(&vec![16384; RATE * 4]);
    let second = bench.cue(&vec![0; RATE * 4]);
    let key = second.key;
    bench.renderer.obey(Command::Crossfade(1000.0));
    bench.renderer.obey(Command::Load {
        cue: first,
        position_ms: 0.0,
    });
    bench.renderer.obey(Command::Next(Some(second)));
    let heard = bench.play(RATE * 5);
    let (frame, started) = bench.started()[0];
    assert_eq!(started, key);
    let start = usize::try_from(frame).expect("frame");
    assert!(start.abs_diff(RATE * 3) <= CHUNK);
    assert!((heard[start + RATE / 2] - 0.5 * std::f32::consts::FRAC_1_SQRT_2).abs() < 0.02);
    assert!(heard[start + RATE + CHUNK].abs() < 1e-4);
}

#[test]
fn a_file_plays_while_it_is_still_loading() {
    let mut bench = Bench::new();
    let cue = bench.cue(&vec![8192; 20_000]);
    let complete = bench.folder.path().join(cue.key.to_string());
    let bytes = std::fs::read(&complete).expect("read");
    let partial = bench.folder.path().join("partial");
    std::fs::write(&partial, &bytes[..20_000]).expect("write");
    let file = MediaFile::loading(partial.clone());
    file.wrote(20_000);
    bench.renderer.obey(Command::Load {
        cue: Cue {
            file: Arc::clone(&file),
            ..cue
        },
        position_ms: 0.0,
    });
    assert_eq!(bench.play(4800).len(), 4800);
    std::fs::write(&partial, &bytes).expect("write");
    file.finish(Ok(partial));
    assert_eq!(bench.play(15_200).len(), 15_200);
}

#[test]
fn an_unreadable_file_is_reported() {
    let mut bench = Bench::new();
    let mut cue = bench.cue(&[0; 10]);
    cue.file = MediaFile::complete(bench.folder.path().join("missing"));
    let key = cue.key;
    bench.renderer.obey(Command::Load {
        cue,
        position_ms: 0.0,
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while bench.renderer.marks.is_empty() && Instant::now() < deadline {
        bench.play(0);
        bench.renderer.mix(&mut [0.0; CHUNK * CHANNELS]);
    }
    let failed =
        |notice: &Notice| matches!(notice, Notice::Failed { key: failed, .. } if *failed == key);
    assert!(
        bench
            .renderer
            .marks
            .iter()
            .any(|(_, notice)| failed(notice))
    );
}

#[test]
fn every_beat_is_announced_once() {
    const PREPARED: &str = r#"{
        "analysis": {"beats": [
            {"start": 0.0, "duration": 0.5},
            {"start": 0.5, "duration": 0.5},
            {"start": 1.0, "duration": 0.5}
        ]},
        "graph": {
            "branches": [[], [], [{"destination": 0, "distance": 0.1}]],
            "threshold": 0.2,
            "lastBranchPoint": 2
        }
    }"#;
    let mut bench = Bench::new();
    let cue = bench.cue(&vec![8192; RATE * 3 / 2]);
    let key = cue.key;
    let song = Song::open(&bench.folder.path().join(key.to_string()), PREPARED).expect("song");
    bench.renderer.obey(Command::Load {
        cue,
        position_ms: 0.0,
    });
    let song = Some(Arc::new(song));
    bench.renderer.obey(Command::Eternal { key, song });
    bench.play(RATE * 9 / 4);
    let beats: Vec<_> = bench
        .renderer
        .marks
        .iter()
        .filter_map(|(frame, notice)| match notice {
            Notice::Beat { beat, .. } => Some((*frame, beat.index, beat.jumped_from)),
            _ => None,
        })
        .collect();
    assert_eq!(
        beats,
        [
            (0, 0, None),
            (24_000, 1, None),
            (48_000, 0, Some(2)),
            (72_000, 1, None),
            (96_000, 0, Some(2)),
        ]
    );
}
