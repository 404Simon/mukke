use std::time::{Duration, Instant};

use mukke_api::entities::Track;
use mukke_api::playlists::PlayReport;

use crate::time::now_ms;

const MIN_LISTEN_MS: i64 = 30_000;

#[derive(Default)]
pub struct PlayTimer {
    track: Option<Track>,
    started_at: Option<i64>,
    listened: Duration,
    resumed: Option<Instant>,
}

impl PlayTimer {
    pub fn start(&mut self, track: Option<Track>) {
        *self = Self {
            track,
            ..Self::default()
        };
    }

    pub fn set_running(&mut self, running: bool) {
        if let Some(resumed) = self.resumed.take() {
            self.listened += resumed.elapsed();
        }
        if running {
            self.resumed = Some(Instant::now());
            self.started_at.get_or_insert_with(now_ms);
        }
    }

    pub fn finish(&mut self, completed: bool) -> Option<PlayReport> {
        self.set_running(false);
        let timer = std::mem::take(self);
        let track = timer.track?;
        let started_at = timer.started_at?;
        let listened = i64::try_from(timer.listened.as_millis()).unwrap_or(i64::MAX);
        if !completed && listened < MIN_LISTEN_MS.min(track.duration_ms / 2) {
            return None;
        }
        Some(PlayReport {
            track_id: track.id,
            started_at,
            played_ms: listened.min(track.duration_ms),
            completed,
        })
    }
}
