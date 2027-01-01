use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SendError, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, OnceLock};
use std::thread;

use anyhow::{Context, Result, anyhow};
use audioadapter_buffers::direct::InterleavedSlice;
use eternal_walk::{Song, Walk};
use mukke_desktop_core::protocol::Beat;
use rubato::{Fft, FixedSync, Indexing, Resampler as _};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error as DecodeError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, TimeBase};
use symphonia_adapter_libopus::OpusDecoder;

use super::file::MediaFile;
use super::mp4;

pub const CHANNELS: usize = 2;
const QUEUED_BLOCKS: usize = 24;
const RESAMPLE_FRAMES: usize = 1024;

pub struct Block {
    pub samples: Vec<f32>,
    pub source_ms: f64,
    pub beat: Option<Beat>,
}

enum Output {
    Block(Block),
    Failed(String),
}

pub enum Pull {
    Block(Block),
    Pending,
    Ended,
    Failed(String),
}

pub struct Deck {
    blocks: Receiver<Output>,
    cancelled: Arc<AtomicBool>,
}

impl Deck {
    pub fn linear(file: Arc<MediaFile>, position_ms: f64, rate: u32) -> Self {
        Self::spawn(rate, move |sink, cancelled| {
            play_file(&file, position_ms, sink, cancelled)
        })
    }

    pub fn eternal(song: Arc<Song>, position_ms: f64, rate: u32, seed: u64) -> Self {
        Self::spawn(rate, move |sink, _| {
            walk_song(&song, position_ms, seed, sink)
        })
    }

    fn spawn(
        rate: u32,
        play: impl FnOnce(&mut Sink, &Arc<AtomicBool>) -> Result<()> + Send + 'static,
    ) -> Self {
        let (sender, blocks) = sync_channel(QUEUED_BLOCKS);
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancelled);
        thread::spawn(move || {
            let mut sink = Sink {
                blocks: sender.clone(),
                rate,
                resampler: None,
            };
            if let Err(error) = play(&mut sink, &flag) {
                sender.send(Output::Failed(error.to_string())).ok();
            }
        });
        Self { blocks, cancelled }
    }

    pub fn pull(&self) -> Pull {
        match self.blocks.try_recv() {
            Ok(Output::Block(block)) => Pull::Block(block),
            Ok(Output::Failed(message)) => Pull::Failed(message),
            Err(TryRecvError::Empty) => Pull::Pending,
            Err(TryRecvError::Disconnected) => Pull::Ended,
        }
    }
}

impl Drop for Deck {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

struct Closed;

struct Sink {
    blocks: SyncSender<Output>,
    rate: u32,
    resampler: Option<Resampler>,
}

impl Sink {
    fn push(
        &mut self,
        samples: Vec<f32>,
        source_rate: u32,
        source_ms: f64,
        beat: Option<Beat>,
    ) -> Result<(), Closed> {
        if source_rate == self.rate {
            return self.send(samples, source_ms, beat);
        }
        let resampler = self
            .resampler
            .get_or_insert_with(|| Resampler::new(source_rate, self.rate));
        let samples = resampler.push(&samples);
        self.send(samples, source_ms, beat)
    }

    fn finish(&mut self, source_ms: f64) -> Result<(), Closed> {
        match self.resampler.take() {
            Some(resampler) => {
                let samples = resampler.finish();
                self.send(samples, source_ms, None)
            }
            None => Ok(()),
        }
    }

    fn send(&self, samples: Vec<f32>, source_ms: f64, beat: Option<Beat>) -> Result<(), Closed> {
        if samples.is_empty() {
            return Ok(());
        }
        let block = Block {
            samples,
            source_ms,
            beat,
        };
        self.blocks
            .send(Output::Block(block))
            .map_err(|SendError(_)| Closed)
    }
}

struct Resampler {
    inner: Fft<f32>,
    ratio: f64,
    pending: Vec<f32>,
    delay: usize,
    frames_in: usize,
    frames_out: usize,
}

impl Resampler {
    fn new(from: u32, to: u32) -> Self {
        let inner = Fft::new(
            from as usize,
            to as usize,
            RESAMPLE_FRAMES,
            CHANNELS,
            FixedSync::Input,
        )
        .expect("the sample rates are valid");
        Self {
            ratio: f64::from(to) / f64::from(from),
            delay: inner.output_delay(),
            inner,
            pending: Vec::new(),
            frames_in: 0,
            frames_out: 0,
        }
    }

    fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        self.frames_in += samples.len() / CHANNELS;
        self.pending.extend_from_slice(samples);
        let mut output = Vec::new();
        loop {
            let frames = self.inner.input_frames_next();
            if self.pending.len() < frames * CHANNELS {
                break;
            }
            self.convert(frames, None, &mut output);
            self.pending.drain(..frames * CHANNELS);
        }
        self.frames_out += output.len() / CHANNELS;
        output
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    fn finish(mut self) -> Vec<f32> {
        let total = (self.frames_in as f64 * self.ratio).round() as usize;
        let missing = total.saturating_sub(self.frames_out);
        let mut output = Vec::new();
        let left = self.pending.len() / CHANNELS;
        self.pending
            .resize(self.inner.input_frames_max() * CHANNELS, 0.0);
        self.convert(left, Some(left), &mut output);
        while output.len() < missing * CHANNELS {
            self.convert(0, Some(0), &mut output);
        }
        output.truncate(missing * CHANNELS);
        output
    }

    fn convert(&mut self, frames: usize, partial: Option<usize>, output: &mut Vec<f32>) {
        let capacity = self.inner.output_frames_max();
        let mut converted = vec![0.0; capacity * CHANNELS];
        let available = if partial.is_some() {
            self.pending.len() / CHANNELS
        } else {
            frames
        };
        let input = InterleavedSlice::new(&self.pending, CHANNELS, available)
            .expect("the input holds every frame");
        let mut target = InterleavedSlice::new_mut(&mut converted, CHANNELS, capacity)
            .expect("the output holds every frame");
        let indexing = partial.map(|frames| Indexing::new().partial_len(frames));
        let (_, written) = self
            .inner
            .process_into_buffer(&input, &mut target, indexing.as_ref())
            .expect("the buffers fit");
        let skipped = self.delay.min(written);
        self.delay -= skipped;
        let fresh = converted
            .iter()
            .take(written * CHANNELS)
            .skip(skipped * CHANNELS);
        output.extend(fresh);
    }
}

fn codecs() -> &'static CodecRegistry {
    static CODECS: OnceLock<CodecRegistry> = OnceLock::new();
    CODECS.get_or_init(|| {
        let mut codecs = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut codecs);
        codecs.register_audio_decoder::<OpusDecoder>();
        codecs
    })
}

struct Decoder {
    format: Box<dyn FormatReader>,
    codec: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
}

impl Decoder {
    fn open(file: &Arc<MediaFile>, cancelled: &Arc<AtomicBool>) -> Result<Self> {
        let source =
            MediaSourceStream::new(file.open(cancelled)?, MediaSourceStreamOptions::default());
        let format = symphonia::default::get_probe().probe(
            &Hint::new(),
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )?;
        let track = format
            .default_track(TrackType::Audio)
            .context("the file has no audio")?;
        let parameters = track
            .codec_params
            .as_ref()
            .and_then(|parameters| parameters.audio())
            .context("the file has no audio")?;
        let codec = codecs().make_audio_decoder(parameters, &AudioDecoderOptions::default())?;
        Ok(Self {
            track_id: track.id,
            time_base: track.time_base,
            codec,
            format,
        })
    }

    fn seek(&mut self, position_ms: f64) -> Result<()> {
        let time = Time::try_from_secs_f64(position_ms / 1000.0).context("invalid position")?;
        self.format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time,
                track_id: Some(self.track_id),
            },
        )?;
        self.codec.reset();
        Ok(())
    }

    fn next(&mut self) -> Result<Option<Decoded>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                Err(DecodeError::IoError(error))
                    if error.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(error.into()),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let start_ms = self
                .time_base
                .and_then(|base| base.calc_time(packet.pts))
                .map(|time| time.as_secs_f64() * 1000.0);
            let decoded = match self.codec.decode(&packet) {
                Ok(decoded) => decoded,
                Err(DecodeError::DecodeError(_)) => continue,
                Err(error) => return Err(error.into()),
            };
            let channels = decoded.spec().channels().count();
            let rate = decoded.spec().rate();
            let mut samples = vec![0.0_f32; decoded.samples_interleaved()];
            decoded.copy_to_slice_interleaved(&mut samples);
            return Ok(Some(Decoded {
                samples: to_stereo(samples, channels),
                rate,
                start_ms,
            }));
        }
    }
}

struct Decoded {
    samples: Vec<f32>,
    rate: u32,
    start_ms: Option<f64>,
}

fn to_stereo(samples: Vec<f32>, channels: usize) -> Vec<f32> {
    match channels {
        CHANNELS => samples,
        1 => samples.iter().flat_map(|sample| [*sample; 2]).collect(),
        _ => samples
            .chunks_exact(channels)
            .flat_map(|frame| frame.iter().take(CHANNELS))
            .copied()
            .collect(),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn play_file(
    file: &Arc<MediaFile>,
    position_ms: f64,
    sink: &mut Sink,
    cancelled: &Arc<AtomicBool>,
) -> Result<()> {
    if position_ms > 0.0 {
        file.wait_complete(cancelled)?;
    }
    let streaming = !file.is_complete();
    let mut decoder = match Decoder::open(file, cancelled) {
        Err(_) if streaming => {
            file.wait_complete(cancelled)?;
            Decoder::open(file, cancelled)?
        }
        opened => opened?,
    };
    let edit = mp4::edit(file.open(cancelled)?);
    let lead_ms = edit.as_ref().map_or(0.0, |edit| edit.start_ms);
    let end_ms = edit.map_or(f64::INFINITY, |edit| edit.end_ms);
    let from_ms = lead_ms + position_ms;
    if position_ms > 0.0 {
        decoder.seek(from_ms)?;
    }
    let mut head_ms = None;
    while let Some(mut decoded) = decoder.next()? {
        let per_ms = f64::from(decoded.rate) / 1000.0;
        let start = head_ms.unwrap_or_else(|| {
            if position_ms > 0.0 {
                decoded.start_ms.unwrap_or(from_ms)
            } else {
                0.0
            }
        });
        let frames = decoded.samples.len() / CHANNELS;
        head_ms = Some(start + frames as f64 / per_ms);
        let kept = ((end_ms - start).max(0.0) * per_ms).round() as usize;
        decoded.samples.truncate(kept.saturating_mul(CHANNELS));
        let early = ((from_ms - start).max(0.0) * per_ms).round() as usize;
        let early = early.min(decoded.samples.len() / CHANNELS);
        decoded.samples.drain(..early * CHANNELS);
        let source_ms = start + early as f64 / per_ms - lead_ms;
        if sink
            .push(decoded.samples, decoded.rate, source_ms, None)
            .is_err()
        {
            return Ok(());
        }
    }
    let end = head_ms.ok_or_else(|| anyhow!("the file has no audio"))?;
    sink.finish(end.min(end_ms) - lead_ms).ok();
    Ok(())
}

#[expect(clippy::cast_precision_loss)]
fn walk_song(song: &Arc<Song>, position_ms: f64, seed: u64, sink: &mut Sink) -> Result<()> {
    let mut walk = Walk::new(Arc::clone(song), position_ms / 1000.0, seed);
    let mut buffer = vec![0_i16; song.longest_beat() * song.channels];
    loop {
        let played = walk.play_beat(&mut buffer);
        let samples = buffer
            .iter()
            .take(played.frames * song.channels)
            .map(|sample| f32::from(*sample) / f32::from(i16::MAX))
            .collect();
        let source_ms = played.first_frame as f64 * 1000.0 / f64::from(song.sample_rate);
        let beat = Beat {
            index: played.beat,
            jumped_from: played.jumped_from,
        };
        let samples = to_stereo(samples, song.channels);
        if sink
            .push(samples, song.sample_rate, source_ms, Some(beat))
            .is_err()
        {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_the_length_and_the_phase() {
        let tone: Vec<f32> = (0..44_100_u16)
            .flat_map(|frame| {
                let phase = f32::from(frame) * 440.0 * std::f32::consts::TAU / 44_100.0;
                [phase.sin(); 2]
            })
            .collect();
        let mut resampler = Resampler::new(44_100, 48_000);
        let mut output = Vec::new();
        for chunk in tone.chunks(1234 * CHANNELS) {
            output.extend(resampler.push(chunk));
        }
        output.extend(resampler.finish());
        assert_eq!(output.len(), 48_000 * CHANNELS);
        for frame in 1000..47_000_u16 {
            let phase = f32::from(frame) * 440.0 * std::f32::consts::TAU / 48_000.0;
            let error = (output[usize::from(frame) * CHANNELS] - phase.sin()).abs();
            assert!(error < 0.01, "frame {frame} is off by {error}");
        }
    }
}
