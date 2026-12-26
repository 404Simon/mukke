use mukke_api::Id;
use mukke_api::realtime::{
    ClientMessage, EternalJump, EternalMode, OnlineDevice, Queue, QueueItem, QueueOp, RepeatMode,
    ServerMessage, Session, TransportCommand,
};
use mukke_desktop_core::protocol::EternalStatus;

use crate::player::State;

const PENDING_MODE_MS: i64 = 5000;

pub trait Engine {
    fn state(&self) -> &State;
    fn position_ms(&self) -> i64;
    fn load(&mut self, session: &Session, position_ms: i64, play: bool) -> bool;
    fn arrange(&mut self, queue: &Queue, shuffle: bool);
    fn pause(&mut self);
    fn resume(&mut self);
    fn next(&mut self);
    fn previous(&mut self);
    fn seek_to(&mut self, position_ms: i64);
    fn set_volume(&mut self, volume: f64);
    fn set_repeat(&mut self, mode: RepeatMode);
    fn set_eternal(&mut self, on: bool);
}

#[derive(Clone, Copy, Default)]
struct Modes {
    shuffle: Option<bool>,
    repeat: Option<RepeatMode>,
    eternal: Option<bool>,
}

pub struct Connect {
    own_id: Id,
    session: Option<Session>,
    devices: Vec<OnlineDevice>,
    clock_offset: i64,
    claiming: bool,
    was_active: bool,
    changed_offline: bool,
    last_op: Option<QueueOp>,
    pending: Modes,
    pending_until: i64,
    heard_jump: Option<EternalJump>,
    outbox: Vec<ClientMessage>,
}

impl Connect {
    pub fn new(own_id: Id) -> Self {
        Self {
            own_id,
            session: None,
            devices: Vec::new(),
            clock_offset: 0,
            claiming: false,
            was_active: false,
            changed_offline: false,
            last_op: None,
            pending: Modes::default(),
            pending_until: 0,
            heard_jump: None,
            outbox: Vec::new(),
        }
    }

    pub fn take_outbox(&mut self) -> Vec<ClientMessage> {
        std::mem::take(&mut self.outbox)
    }

    pub fn take_jump(&mut self) -> Option<EternalJump> {
        self.heard_jump.take()
    }

    pub fn own_id(&self) -> Id {
        self.own_id
    }

    pub fn devices(&self) -> &[OnlineDevice] {
        &self.devices
    }

    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub fn is_active(&self) -> bool {
        self.active_id() == Some(self.own_id)
    }

    fn active_id(&self) -> Option<Id> {
        self.session.as_ref()?.active_device_id
    }

    pub fn is_remote(&self) -> bool {
        self.active_id().is_some_and(|active| {
            active != self.own_id && self.devices.iter().any(|device| device.id == active)
        })
    }

    pub fn is_in_sync(&self, engine: &impl Engine) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| same_tracks(&session.queue, &engine.state().queue))
    }

    pub fn position_ms(&self, now: i64) -> i64 {
        self.session.as_ref().map_or(0, |session| {
            let elapsed = if session.playing {
                (now + self.clock_offset - session.position_at).max(0)
            } else {
                0
            };
            session.position_ms + elapsed
        })
    }

    pub fn receive(&mut self, message: ServerMessage, engine: &mut impl Engine, now: i64) {
        match message {
            ServerMessage::Welcome {
                server_time,
                session,
                devices,
                ..
            } => {
                self.clock_offset = server_time - now;
                self.devices = devices;
                self.session = session;
                self.welcome(engine, now);
            }
            ServerMessage::Session { session } => self.follow(session, engine, now),
            ServerMessage::Conflict { session } => {
                self.session = Some(session.clone());
                match self.last_op.take() {
                    Some(op) => self.queue(op),
                    None => self.follow(session, engine, now),
                }
            }
            ServerMessage::Devices { devices } => self.devices = devices,
            ServerMessage::Command { cmd } if self.is_active() => {
                obey(cmd, engine);
                self.send_state(engine);
            }
            ServerMessage::Activate { position_ms, play } => {
                self.activate(position_ms, play, engine);
            }
            ServerMessage::Deactivate => engine.pause(),
            _ => {}
        }
    }

    fn welcome(&mut self, engine: &mut impl Engine, now: i64) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let moved_away = self.was_active && self.is_remote() && session.playing;
        self.was_active = false;
        if moved_away {
            engine.pause();
        } else if self.is_active() && self.is_in_sync(engine) {
            self.send_state(engine);
        } else if engine.state().playing {
            self.claim(engine);
        } else if !self.changed_offline {
            self.load_session(engine, now);
        }
    }

    pub fn adopt(&mut self, engine: &mut impl Engine, now: i64) {
        if engine.state().queue.items.is_empty() {
            self.load_session(engine, now);
        }
    }

    fn load_session(&self, engine: &mut impl Engine, now: i64) {
        if let Some(session) = &self.session
            && !self.is_remote()
            && !session.queue.items.is_empty()
        {
            engine.load(session, self.position_ms(now), false);
        }
    }

    fn follow(&mut self, update: Session, engine: &mut impl Engine, now: i64) {
        let version = self.session.as_ref().map_or(0, |session| session.version);
        if update.version < version {
            return;
        }
        let was_active = self.is_active();
        let session = self.with_pending(update, now);
        let last_jump = self.session.as_ref().and_then(|known| known.eternal.jump);
        self.session = Some(session.clone());
        if self.is_remote() && session.eternal.jump != last_jump {
            self.heard_jump = session.eternal.jump;
        }
        if self.is_active() {
            self.reconcile(&session, engine, now);
        } else if was_active {
            engine.pause();
        }
    }

    fn reconcile(&self, session: &Session, engine: &mut impl Engine, now: i64) {
        engine.set_repeat(session.repeat);
        engine.set_eternal(session.eternal.enabled);
        let state = engine.state();
        let playing = state.track_id();
        let target = &session.queue;
        let index = usize::try_from(target.index).unwrap_or(0);
        let wanted = target.items.get(index).map(|item| item.track_id);
        if session.position_ms == 0 && wanted != playing {
            let play = session.playing || state.playing;
            engine.load(session, 0, play);
            return;
        }
        if same_tracks(target, &state.queue) && session.shuffle == state.shuffle {
            let queue = Queue {
                index: state.queue.index,
                ..target.clone()
            };
            if !same_items(&queue.items, &state.queue.items) {
                engine.arrange(&queue, session.shuffle);
            }
            return;
        }
        let found = if wanted == playing {
            Some(index)
        } else {
            let mut items = target.items.iter();
            items.position(|item| Some(item.track_id) == playing)
        };
        match found.and_then(|found| i64::try_from(found).ok()) {
            Some(index) => {
                let queue = Queue {
                    index,
                    ..target.clone()
                };
                engine.arrange(&queue, session.shuffle);
            }
            None => {
                engine.load(session, self.position_ms(now), session.playing);
            }
        }
    }

    fn activate(&mut self, position_ms: i64, play: bool, engine: &mut impl Engine) {
        let claimed = std::mem::take(&mut self.claiming);
        let Some(session) = &mut self.session else {
            return;
        };
        session.active_device_id = Some(self.own_id);
        if !claimed {
            engine.load(session, position_ms, play);
        }
        if claimed || self.is_in_sync(engine) {
            self.send_state(engine);
        } else {
            self.outbox.push(ClientMessage::Blocked);
        }
    }

    pub fn disconnected(&mut self) {
        self.was_active = self.is_active() || self.was_active && self.session.is_none();
        self.session = None;
        self.devices.clear();
        self.claiming = false;
        self.last_op = None;
    }

    pub fn engine_changed(&mut self, engine: &impl Engine) {
        if self.session.is_none() {
            return;
        }
        if self.is_active() {
            self.send_state(engine);
        } else if engine.state().playing {
            self.claim(engine);
        }
    }

    pub fn send_state(&mut self, engine: &impl Engine) {
        self.send_jump(engine, None);
    }

    pub fn send_jump(&mut self, engine: &impl Engine, jump: Option<EternalJump>) {
        if !self.is_active() {
            return;
        }
        let state = engine.state();
        self.outbox.push(ClientMessage::State {
            position_ms: engine.position_ms().max(1),
            playing: state.playing,
            volume: state.volume,
            track_id: state.track_id(),
            eternal: EternalMode {
                enabled: state.eternal != EternalStatus::Off,
                jump,
            },
        });
    }

    fn claim(&mut self, engine: &impl Engine) {
        if self.claiming {
            return;
        }
        let takeover = self.is_remote();
        if !self.is_in_sync(engine) {
            self.push_queue(engine);
        }
        self.claiming = true;
        self.outbox.push(if takeover {
            ClientMessage::Transfer {
                to_device_id: self.own_id,
                play: true,
            }
        } else {
            ClientMessage::Command {
                cmd: TransportCommand::Play,
            }
        });
    }

    pub fn transfer(&mut self, device: Id, engine: &impl Engine) {
        let playing = if self.is_remote() {
            self.session.as_ref().is_some_and(|session| session.playing)
        } else {
            engine.state().playing
        };
        self.outbox.push(ClientMessage::Transfer {
            to_device_id: device,
            play: playing,
        });
    }

    pub fn command(&mut self, cmd: TransportCommand) {
        self.outbox.push(ClientMessage::Command { cmd });
    }

    pub fn push_queue(&mut self, engine: &impl Engine) {
        let Some(session) = &self.session else {
            self.changed_offline = true;
            return;
        };
        self.changed_offline = false;
        let state = engine.state();
        let shuffle = Some(state.shuffle).filter(|on| *on != session.shuffle);
        let repeat = Some(state.repeat).filter(|mode| *mode != session.repeat);
        if shuffle.is_some() || repeat.is_some() {
            self.set_modes(Modes {
                shuffle,
                repeat,
                eternal: None,
            });
        }
        if state.queue.items.is_empty() {
            return self.queue(QueueOp::Clear);
        }
        self.queue(QueueOp::PlayQueue {
            track_ids: state.queue.items.iter().map(|item| item.track_id).collect(),
            index: state.queue.index,
            context_label: state.queue.context_label.clone(),
        });
    }

    pub fn queue(&mut self, op: QueueOp) {
        let activates = !self.is_remote() && !self.is_active();
        let Some(session) = &mut self.session else {
            return;
        };
        self.outbox.push(ClientMessage::Queue {
            base_version: session.version,
            op: op.clone(),
        });
        session.version += 1;
        self.last_op = Some(op);
        self.claiming |= activates;
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.set_modes(Modes {
            shuffle: Some(on),
            ..Modes::default()
        });
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.set_modes(Modes {
            repeat: Some(mode),
            ..Modes::default()
        });
    }

    pub fn set_eternal(&mut self, on: bool) {
        self.set_modes(Modes {
            eternal: Some(on),
            ..Modes::default()
        });
    }

    fn set_modes(&mut self, change: Modes) {
        let Some(session) = &mut self.session else {
            return;
        };
        self.outbox.push(ClientMessage::SetMode {
            shuffle: change.shuffle,
            repeat: change.repeat,
            eternal: change.eternal.map(EternalMode::new),
            auto_dj: None,
        });
        session.version += 1;
        change.apply(session);
        self.pending = Modes {
            shuffle: change.shuffle.or(self.pending.shuffle),
            repeat: change.repeat.or(self.pending.repeat),
            eternal: change.eternal.or(self.pending.eternal),
        };
        self.pending_until = crate::time::now_ms() + PENDING_MODE_MS;
    }

    fn with_pending(&mut self, mut update: Session, now: i64) -> Session {
        let pending = if now > self.pending_until {
            Modes::default()
        } else {
            self.pending
        };
        self.pending = Modes {
            shuffle: pending.shuffle.filter(|on| *on != update.shuffle),
            repeat: pending.repeat.filter(|mode| *mode != update.repeat),
            eternal: pending.eternal.filter(|on| *on != update.eternal.enabled),
        };
        self.pending.apply(&mut update);
        update
    }
}

impl Modes {
    fn apply(self, session: &mut Session) {
        session.shuffle = self.shuffle.unwrap_or(session.shuffle);
        session.repeat = self.repeat.unwrap_or(session.repeat);
        session.eternal.enabled = self.eternal.unwrap_or(session.eternal.enabled);
    }
}

fn obey(command: TransportCommand, engine: &mut impl Engine) {
    match command {
        TransportCommand::Play => engine.resume(),
        TransportCommand::Pause => engine.pause(),
        TransportCommand::Next | TransportCommand::MixNow => engine.next(),
        TransportCommand::Previous => engine.previous(),
        TransportCommand::Seek { position_ms } => engine.seek_to(position_ms),
        TransportCommand::SetVolume { volume } => engine.set_volume(volume),
    }
}

fn same_tracks(a: &Queue, b: &Queue) -> bool {
    let tracks = |queue: &Queue| {
        queue
            .items
            .iter()
            .map(|item| item.track_id)
            .collect::<Vec<_>>()
    };
    tracks(a) == tracks(b)
}

fn same_items(a: &[QueueItem], b: &[QueueItem]) -> bool {
    a.iter()
        .map(|item| item.id)
        .eq(b.iter().map(|item| item.id))
}

#[cfg(test)]
mod tests;
