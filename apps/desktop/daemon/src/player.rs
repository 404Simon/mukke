use std::sync::Arc;

use eternal_walk::Song;
use mukke_api::Id;
use mukke_api::entities::{ReplayGain, Track};
use mukke_api::playlists::PlayReport;
use mukke_api::queue::{apply_op, disable_shuffle, enable_shuffle};
use mukke_api::realtime::{Queue, QueueItem, QueueOp, RepeatMode, Session};
use mukke_desktop_core::library::Library;
use mukke_desktop_core::protocol::{EternalStatus, ReplayGainMode, Settings};

use crate::audio::file::MediaFile;
use crate::audio::{Audio, Command, Cue, Notice};
use crate::connect::Engine;
use crate::timer::PlayTimer;

const MISSING_GAIN_DB: f64 = -6.0;
const RESTART_AFTER_MS: i64 = 3000;
const SKIPS_BEFORE_GIVING_UP: usize = 3;
const NOT_AVAILABLE: &str = "Not downloaded, and the server can't be reached";

pub trait Sound {
    fn send(&self, command: Command);
    fn set_playing(&self, playing: bool);
    fn set_volume(&self, volume: f64);
    fn position(&self) -> Option<(Id, f64)>;
}

impl Sound for Audio {
    fn send(&self, command: Command) {
        self.send(command);
    }

    fn set_playing(&self, playing: bool) {
        self.set_playing(playing);
    }

    fn set_volume(&self, volume: f64) {
        self.set_volume(volume);
    }

    fn position(&self) -> Option<(Id, f64)> {
        self.position()
    }
}

pub trait Files {
    fn open(&self, track: &Track) -> Arc<MediaFile>;
    fn is_available(&self, track: &Track) -> bool;
}

pub enum Effect {
    Report(PlayReport),
    Message(String),
    PrepareEternal { key: Id, track: Box<Track> },
}

pub struct State {
    pub queue: Queue,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub volume: f64,
    pub eternal: EternalStatus,
    pub buffering: bool,
}

impl State {
    pub fn index(&self) -> usize {
        usize::try_from(self.queue.index).unwrap_or(0)
    }

    pub fn track_id(&self) -> Option<Id> {
        self.queue.items.get(self.index()).map(|item| item.track_id)
    }
}

struct Planned {
    key: Id,
    index: usize,
    track_id: Id,
}

pub struct Player<S> {
    sound: S,
    files: Arc<dyn Files + Send + Sync>,
    library: Arc<Library>,
    settings: Settings,
    pub state: State,
    original: Option<Vec<QueueItem>>,
    key: Id,
    loaded: bool,
    resting_ms: i64,
    next: Option<Planned>,
    song: Option<Arc<Song>>,
    failures: usize,
    timer: PlayTimer,
    effects: Vec<Effect>,
}

pub fn empty_queue() -> Queue {
    Queue {
        items: Vec::new(),
        index: 0,
        context_label: None,
    }
}

impl<S: Sound> Player<S> {
    pub fn new(sound: S, files: Arc<dyn Files + Send + Sync>, settings: Settings) -> Self {
        let player = Self {
            sound,
            files,
            library: Arc::default(),
            state: State {
                queue: empty_queue(),
                playing: false,
                shuffle: false,
                repeat: RepeatMode::Off,
                volume: 1.0,
                eternal: EternalStatus::Off,
                buffering: false,
            },
            settings,
            original: None,
            key: Id::new(),
            loaded: false,
            resting_ms: 0,
            next: None,
            song: None,
            failures: 0,
            timer: PlayTimer::default(),
            effects: Vec::new(),
        };
        player.apply_crossfade();
        player
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    pub fn take_complaint(&mut self) -> Option<String> {
        let is_message = |effect: &mut Effect| matches!(effect, Effect::Message(_));
        match self.effects.pop_if(is_message)? {
            Effect::Message(message) => Some(message),
            _ => None,
        }
    }

    pub fn set_library(&mut self, library: Arc<Library>) {
        self.library = library;
        self.plan_next();
    }

    pub fn set_settings(&mut self, settings: Settings) {
        let threshold_changed = self.settings.eternal_threshold != settings.eternal_threshold;
        self.settings = settings;
        self.apply_crossfade();
        self.apply_gain();
        if threshold_changed && self.state.eternal != EternalStatus::Off {
            self.prepare_eternal();
        }
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.library.track(self.state.track_id()?)
    }

    pub fn play_tracks(
        &mut self,
        track_ids: &[Id],
        start: Option<usize>,
        label: Option<String>,
        shuffle: bool,
    ) {
        let playable: Vec<(usize, Id)> = track_ids
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, id)| self.can_play(*id))
            .collect();
        let first = match start {
            Some(start) => playable.iter().position(|(index, _)| *index == start),
            None if shuffle && !playable.is_empty() => Some(random_below(playable.len())),
            None => (!playable.is_empty()).then_some(0),
        };
        let Some(first) = first else {
            return self.say(NOT_AVAILABLE);
        };
        self.finish_play(false);
        self.state.shuffle = shuffle;
        let op = QueueOp::PlayQueue {
            track_ids: playable.into_iter().map(|(_, id)| id).collect(),
            index: i64::try_from(first).unwrap_or(0),
            context_label: label,
        };
        apply_op(&mut self.state.queue, &mut self.original, op, shuffle);
        self.load_current(0);
        self.resume();
    }

    pub fn edit(&mut self, op: QueueOp) {
        let starts = matches!(op, QueueOp::Jump { .. });
        let before = self.current_item();
        apply_op(
            &mut self.state.queue,
            &mut self.original,
            op,
            self.state.shuffle,
        );
        if starts || self.current_item() != before {
            self.finish_play(false);
            self.load_current(0);
        } else {
            self.plan_next();
        }
        if starts {
            self.resume();
        }
        self.apply_gain();
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if self.state.shuffle == on {
            return;
        }
        self.state.shuffle = on;
        if on {
            enable_shuffle(&mut self.state.queue, &mut self.original);
        } else {
            disable_shuffle(&mut self.state.queue, &mut self.original);
        }
        self.plan_next();
    }

    pub fn eternal_ready(&mut self, key: Id, song: Option<Arc<Song>>) {
        if key != self.key || self.state.eternal != EternalStatus::Loading {
            return;
        }
        self.state.eternal = if song.is_some() {
            EternalStatus::Ready
        } else {
            EternalStatus::Unavailable
        };
        self.song = song;
        self.enter_eternal();
    }

    pub fn heard(&mut self, notice: Notice) {
        match notice {
            Notice::Started(key) => self.started(key),
            Notice::Ended => self.ended(),
            Notice::Failed { key, message } if key == self.key => self.failed(&message),
            Notice::Buffering(buffering) => {
                self.state.buffering = buffering;
                self.update_timer();
                if !buffering && self.state.playing {
                    self.failures = 0;
                }
            }
            Notice::NoOutput(message) => self.say(&format!("No sound: {message}")),
            Notice::Failed { .. } | Notice::Beat { .. } => {}
        }
    }

    pub fn is_current(&self, key: Id) -> bool {
        self.key == key
    }

    fn started(&mut self, key: Id) {
        match self.next.take() {
            Some(planned) if planned.key == key => {
                self.finish_play(true);
                self.state.queue.index = i64::try_from(planned.index).unwrap_or(0);
                self.key = key;
                self.song = None;
                self.begin_play();
                self.apply_gain();
                self.plan_next();
                self.restart_eternal();
            }
            Some(planned) => {
                self.finish_play(true);
                self.state.queue.index = i64::try_from(planned.index).unwrap_or(0);
                self.load_current(0);
            }
            None => self.ended(),
        }
    }

    fn ended(&mut self) {
        self.finish_play(true);
        self.pause();
        self.load_current(0);
    }

    fn failed(&mut self, message: &str) {
        tracing::warn!(message, "playback failed");
        self.failures += 1;
        let next = self
            .following(false)
            .filter(|_| self.failures <= SKIPS_BEFORE_GIVING_UP);
        let Some(next) = next else {
            self.failures = 0;
            self.pause();
            self.load_current(0);
            return self.say("This track can't be played");
        };
        self.go_to(next);
    }

    fn go_to(&mut self, index: usize) {
        self.finish_play(false);
        self.state.queue.index = i64::try_from(index).unwrap_or(0);
        self.load_current(0);
    }

    fn load_current(&mut self, position_ms: i64) {
        self.key = Id::new();
        self.loaded = false;
        self.song = None;
        self.next = None;
        self.resting_ms = position_ms;
        self.sound.send(Command::Stop);
        self.begin_play();
        self.restart_eternal();
        if self.state.playing {
            self.start_sound();
        }
    }

    #[expect(clippy::cast_precision_loss)]
    fn start_sound(&mut self) {
        let Some(cue) = self.cue(self.key, self.state.track_id()) else {
            return;
        };
        self.loaded = true;
        self.sound.send(Command::Load {
            cue,
            position_ms: self.resting_ms as f64,
        });
        self.enter_eternal();
        self.plan_next();
    }

    #[expect(clippy::cast_precision_loss)]
    fn cue(&self, key: Id, track_id: Option<Id>) -> Option<Cue> {
        let track = self.library.track(track_id?)?;
        Some(Cue {
            key,
            file: self.files.open(track),
            gain: self.gain_of(track),
            duration_ms: track.duration_ms as f64,
        })
    }

    fn plan_next(&mut self) {
        if !self.loaded {
            return;
        }
        let planned = self.following(true).and_then(|index| {
            let track_id = self.state.queue.items.get(index)?.track_id;
            let key = match &self.next {
                Some(next) if next.track_id == track_id => next.key,
                _ => Id::new(),
            };
            Some((
                self.cue(key, Some(track_id))?,
                Planned {
                    key,
                    index,
                    track_id,
                },
            ))
        });
        let (cue, next) = planned.unzip();
        self.next = next;
        self.sound.send(Command::Next(cue));
    }

    fn following(&self, natural: bool) -> Option<usize> {
        let index = self.state.index();
        let count = self.state.queue.items.len();
        if natural && self.state.repeat == RepeatMode::One && index < count {
            return Some(index);
        }
        let wrapped = if self.state.repeat == RepeatMode::All {
            0..index + 1
        } else {
            0..0
        };
        (index + 1..count).chain(wrapped).find(|index| {
            let item = self.state.queue.items.get(*index);
            item.is_some_and(|item| self.can_play(item.track_id))
        })
    }

    fn can_play(&self, track_id: Id) -> bool {
        self.library
            .track(track_id)
            .is_some_and(|track| self.files.is_available(track))
    }

    fn current_item(&self) -> Option<Id> {
        let queue = &self.state.queue;
        queue.items.get(self.state.index()).map(|item| item.id)
    }

    fn enter_eternal(&self) {
        if self.loaded && self.song.is_some() {
            self.sound.send(Command::Eternal {
                key: self.key,
                song: self.song.clone(),
            });
        }
    }

    pub fn retry_eternal(&mut self) {
        if self.state.eternal == EternalStatus::Unavailable {
            self.prepare_eternal();
        }
    }

    fn restart_eternal(&mut self) {
        if self.state.eternal != EternalStatus::Off {
            self.prepare_eternal();
        }
    }

    fn prepare_eternal(&mut self) {
        self.state.eternal = EternalStatus::Loading;
        if let Some(track) = self.current_track().cloned() {
            let key = self.key;
            self.effects.push(Effect::PrepareEternal {
                key,
                track: Box::new(track),
            });
        }
    }

    fn apply_crossfade(&self) {
        let milliseconds = f64::from(self.settings.crossfade_seconds) * 1000.0;
        self.sound.send(Command::Crossfade(milliseconds));
    }

    fn apply_gain(&self) {
        let Some(track) = self.current_track() else {
            return;
        };
        self.sound.send(Command::Gain {
            key: self.key,
            gain: self.gain_of(track),
        });
    }

    fn gain_of(&self, track: &Track) -> f32 {
        let items = &self.state.queue.items;
        let album_queue = items.len() > 1
            && items.iter().all(|item| {
                self.library
                    .track(item.track_id)
                    .is_some_and(|other| other.album_id == track.album_id)
            });
        gain(&track.replay_gain, self.settings.replay_gain, album_queue)
    }

    fn begin_play(&mut self) {
        let track = self.current_track().cloned();
        self.timer.start(track);
        self.update_timer();
    }

    fn update_timer(&mut self) {
        self.timer
            .set_running(self.state.playing && !self.state.buffering);
    }

    fn finish_play(&mut self, completed: bool) {
        if let Some(report) = self.timer.finish(completed) {
            self.effects.push(Effect::Report(report));
        }
    }

    fn say(&mut self, message: &str) {
        self.effects.push(Effect::Message(message.to_owned()));
    }
}

impl<S: Sound> Engine for Player<S> {
    fn state(&self) -> &State {
        &self.state
    }

    #[expect(clippy::cast_possible_truncation)]
    fn position_ms(&self) -> i64 {
        match self.sound.position() {
            Some((key, position)) if self.loaded && key == self.key => position as i64,
            _ => self.resting_ms,
        }
    }

    fn load(&mut self, session: &Session, position_ms: i64, play: bool) -> bool {
        let known = |item: &QueueItem| self.library.track(item.track_id).is_some();
        if !session.queue.items.iter().all(known) {
            return false;
        }
        self.finish_play(false);
        self.state.queue = session.queue.clone();
        self.state.shuffle = session.shuffle;
        self.state.repeat = session.repeat;
        self.state.eternal = if session.eternal.enabled {
            EternalStatus::Loading
        } else {
            EternalStatus::Off
        };
        self.original = session.shuffle.then(|| session.queue.items.clone());
        self.set_volume(session.volume);
        self.state.playing = false;
        self.load_current(position_ms);
        if play {
            self.resume();
        } else {
            self.pause();
        }
        true
    }

    fn arrange(&mut self, queue: &Queue, shuffle: bool) {
        self.state.queue = queue.clone();
        self.state.shuffle = shuffle;
        self.original = shuffle.then(|| queue.items.clone());
        self.plan_next();
        self.apply_gain();
    }

    fn pause(&mut self) {
        self.state.playing = false;
        self.sound.set_playing(false);
        self.update_timer();
    }

    fn resume(&mut self) {
        let Some(track_id) = self.state.track_id() else {
            return;
        };
        if !self.can_play(track_id) {
            return self.say(NOT_AVAILABLE);
        }
        self.state.playing = true;
        if !self.loaded {
            self.start_sound();
        }
        self.sound.set_playing(true);
        self.update_timer();
    }

    fn next(&mut self) {
        if let Some(index) = self.following(false) {
            self.go_to(index);
        }
    }

    fn previous(&mut self) {
        let index = self.state.index();
        if self.position_ms() > RESTART_AFTER_MS || index == 0 {
            return self.seek_to(0);
        }
        self.go_to(index - 1);
    }

    #[expect(clippy::cast_precision_loss)]
    fn seek_to(&mut self, position_ms: i64) {
        let duration = self.current_track().map_or(0, |track| track.duration_ms);
        let position_ms = position_ms.clamp(0, duration);
        self.resting_ms = position_ms;
        if self.loaded {
            self.sound.send(Command::Seek(position_ms as f64));
            self.enter_eternal();
        }
    }

    fn set_volume(&mut self, volume: f64) {
        if volume.is_finite() {
            self.state.volume = volume.clamp(0.0, 1.0);
            self.sound.set_volume(self.state.volume);
        }
    }

    fn set_repeat(&mut self, mode: RepeatMode) {
        self.state.repeat = mode;
        self.plan_next();
    }

    fn set_eternal(&mut self, on: bool) {
        if on == (self.state.eternal != EternalStatus::Off) {
            return;
        }
        if on {
            self.prepare_eternal();
            return;
        }
        self.state.eternal = EternalStatus::Off;
        if self.song.take().is_some() && self.loaded {
            self.sound.send(Command::Eternal {
                key: self.key,
                song: None,
            });
        }
    }
}

pub fn random_below(limit: usize) -> usize {
    let (_, low) = Id::new().0.as_u64_pair();
    usize::try_from(low % limit.max(1) as u64).unwrap_or(0)
}

#[expect(clippy::cast_possible_truncation)]
fn gain(replay_gain: &ReplayGain, mode: ReplayGainMode, album_queue: bool) -> f32 {
    let use_album = match mode {
        ReplayGainMode::Off => return 1.0,
        ReplayGainMode::Album => true,
        ReplayGainMode::Track => false,
        ReplayGainMode::Auto => album_queue,
    };
    let pick = |album: Option<f64>, track| album.filter(|_| use_album).or(track);
    let decibels = pick(replay_gain.album_gain, replay_gain.track_gain).unwrap_or(MISSING_GAIN_DB);
    let peak = pick(replay_gain.album_peak, replay_gain.track_peak).unwrap_or(0.0);
    let factor = 10_f64.powf(decibels / 20.0);
    if peak > 0.0 && factor * peak > 1.0 {
        (1.0 / peak) as f32
    } else {
        factor as f32
    }
}

#[cfg(test)]
mod tests;
