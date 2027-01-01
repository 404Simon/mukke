use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, OutputCallbackInfo, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};

use super::clock::Clock;
use super::deck::CHANNELS;

pub const DEFAULT_RATE: u32 = 48_000;
const PERIOD_FRAMES: u32 = 1024;
const RAMP_SECONDS: f32 = 0.01;

pub struct Speaker {
    stream: Stream,
    lost: Arc<AtomicBool>,
}

impl Speaker {
    pub fn open(clock: &Arc<Clock>, buffered_frames: usize) -> Result<(Self, Producer<f32>)> {
        let (producer, consumer) = RingBuffer::new(buffered_frames * CHANNELS);
        let device = cpal::default_host()
            .default_output_device()
            .context("no audio device")?;
        let config = StreamConfig {
            channels: 2,
            sample_rate: clock.rate(),
            buffer_size: BufferSize::Fixed(PERIOD_FRAMES),
        };
        let lost = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&lost);
        let mut feed = Feed {
            clock: Arc::clone(clock),
            consumer,
            level: 0.0,
        };
        let stream = device.build_output_stream(
            config,
            move |output: &mut [f32], info: &OutputCallbackInfo| {
                feed.report_latency(info);
                feed.fill(output);
            },
            move |error| match error.kind() {
                ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => {
                    tracing::debug!(%error, "audio output");
                }
                _ => {
                    tracing::warn!(%error, "audio output lost");
                    flag.store(true, Ordering::Relaxed);
                }
            },
            None,
        )?;
        Ok((Self { stream, lost }, producer))
    }

    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    pub fn resume(&self) -> Result<()> {
        Ok(self.stream.play()?)
    }

    pub fn suspend(&self) -> Result<()> {
        Ok(self.stream.pause()?)
    }
}

struct Feed {
    clock: Arc<Clock>,
    consumer: Consumer<f32>,
    level: f32,
}

impl Feed {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    fn report_latency(&self, info: &OutputCallbackInfo) {
        let timestamp = info.timestamp();
        let delay = timestamp.playback.duration_since(timestamp.callback);
        self.clock
            .set_latency((delay.as_secs_f32() * self.clock.rate() as f32) as u64);
    }

    #[expect(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn fill(&mut self, output: &mut [f32]) {
        let available = self.consumer.slots() / CHANNELS;
        let discarded = (self.clock.to_discard() as usize).min(available);
        if let Ok(chunk) = self.consumer.read_chunk(discarded * CHANNELS) {
            chunk.commit_all();
            self.clock.consume(discarded as u64);
        }
        let target = if self.clock.is_playing() {
            self.clock.volume()
        } else {
            0.0
        };
        let step = 1.0 / (self.clock.rate() as f32 * RAMP_SECONDS);
        let mut played = 0;
        for frame in output.as_chunks_mut::<CHANNELS>().0 {
            let silent = target == 0.0 && self.level == 0.0 && !self.clock.is_playing();
            if silent || self.consumer.slots() < CHANNELS {
                frame.fill(0.0);
                continue;
            }
            self.level += (target - self.level).clamp(-step, step);
            for sample in frame {
                *sample = self.consumer.pop().unwrap_or(0.0) * self.level;
            }
            played += 1;
        }
        self.clock.consume(played);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(samples: usize) -> (Feed, Arc<Clock>) {
        let clock = Arc::new(Clock::new(1000));
        let (mut producer, consumer) = RingBuffer::new(samples);
        for _ in 0..samples {
            producer.push(1.0).expect("room");
        }
        let feed = Feed {
            clock: Arc::clone(&clock),
            consumer,
            level: 0.0,
        };
        (feed, clock)
    }

    #[test]
    fn a_paused_feed_fades_out_and_then_keeps_its_audio() {
        let (mut feed, clock) = feed(400);
        clock.set_playing(true);
        let mut output = [0.0; 100];
        feed.fill(&mut output);
        assert!((output[99] - 1.0).abs() < f32::EPSILON);
        clock.set_playing(false);
        feed.fill(&mut output);
        assert!(output[0] > 0.8 && output[99] == 0.0);
        let consumed = clock.consumed();
        feed.fill(&mut output);
        assert_eq!(clock.consumed(), consumed);
    }

    #[test]
    fn flushed_audio_is_never_heard() {
        let (mut feed, clock) = feed(200);
        clock.set_playing(true);
        clock.flush(100);
        let mut output = [0.0; 20];
        feed.fill(&mut output);
        assert!(output.iter().all(|sample| *sample == 0.0));
        assert_eq!(clock.consumed(), 100);
    }
}
