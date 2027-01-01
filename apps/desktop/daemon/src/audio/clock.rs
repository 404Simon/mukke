use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mukke_api::Id;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Segment {
    frame: u64,
    key: Id,
    source_ms: f64,
}

pub struct Clock {
    rate: u32,
    consumed: AtomicU64,
    discard_until: AtomicU64,
    latency: AtomicU64,
    playing: AtomicBool,
    volume: AtomicU32,
    segments: Mutex<VecDeque<Segment>>,
}

impl Clock {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            consumed: AtomicU64::new(0),
            discard_until: AtomicU64::new(0),
            latency: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            volume: AtomicU32::new(1.0_f32.to_bits()),
            segments: Mutex::default(),
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn consumed(&self) -> u64 {
        self.consumed.load(Ordering::Acquire)
    }

    pub fn consume(&self, frames: u64) {
        self.consumed.fetch_add(frames, Ordering::AcqRel);
    }

    pub fn to_discard(&self) -> u64 {
        self.discard_until
            .load(Ordering::Acquire)
            .saturating_sub(self.consumed())
    }

    pub fn flush(&self, written: u64) {
        self.segments().clear();
        self.discard_until.store(written, Ordering::Release);
    }

    pub fn set_latency(&self, frames: u64) {
        self.latency.store(frames, Ordering::Relaxed);
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume.store(volume.to_bits(), Ordering::Relaxed);
    }

    fn segments(&self) -> MutexGuard<'_, VecDeque<Segment>> {
        self.segments.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn mark(&self, frame: u64, key: Id, source_ms: f64) {
        let mut segments = self.segments();
        let heard = self.heard();
        while segments.get(1).is_some_and(|next| next.frame <= heard) {
            segments.pop_front();
        }
        segments.push_back(Segment {
            frame,
            key,
            source_ms,
        });
    }

    pub fn heard(&self) -> u64 {
        self.consumed()
            .saturating_sub(self.latency.load(Ordering::Relaxed))
    }

    #[expect(clippy::cast_precision_loss)]
    pub fn position(&self) -> Option<(Id, f64)> {
        let heard = self.heard();
        let segments = self.segments();
        let segment = segments
            .iter()
            .rev()
            .find(|segment| segment.frame <= heard)
            .or_else(|| segments.front())?;
        let elapsed = heard.saturating_sub(segment.frame).min(self.rate.into());
        Some((
            segment.key,
            segment.source_ms + elapsed as f64 * 1000.0 / f64::from(self.rate),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_position_follows_the_frames_that_were_heard() {
        let clock = Clock::new(1000);
        let (first, second) = (Id::new(), Id::new());
        clock.mark(0, first, 5000.0);
        clock.mark(100, second, 0.0);
        clock.consume(50);
        assert_eq!(clock.position(), Some((first, 5050.0)));
        clock.consume(60);
        assert_eq!(clock.position(), Some((second, 10.0)));
        clock.set_latency(20);
        assert_eq!(clock.position(), Some((first, 5090.0)));
    }

    #[test]
    fn a_flush_shows_the_new_position_at_once() {
        let clock = Clock::new(1000);
        let key = Id::new();
        clock.mark(0, key, 0.0);
        clock.consume(50);
        clock.flush(200);
        clock.mark(200, key, 9000.0);
        assert_eq!(clock.position(), Some((key, 9000.0)));
        assert_eq!(clock.to_discard(), 150);
    }
}
