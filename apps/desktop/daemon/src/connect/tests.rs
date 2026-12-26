use mukke_api::entities::DeviceClient;

use super::*;
use crate::player::empty_queue;

const NOW: i64 = 1000;

struct FakeEngine {
    state: State,
    position_ms: i64,
    loads: usize,
    can_load: bool,
}

impl FakeEngine {
    fn new() -> Self {
        Self {
            state: State {
                queue: empty_queue(),
                playing: false,
                shuffle: false,
                repeat: RepeatMode::Off,
                volume: 1.0,
                eternal: EternalStatus::Off,
                buffering: false,
            },
            position_ms: 0,
            loads: 0,
            can_load: true,
        }
    }

    fn holds(&self) -> Vec<Id> {
        let items = self.state.queue.items.iter();
        items.map(|item| item.track_id).collect()
    }
}

impl Engine for FakeEngine {
    fn state(&self) -> &State {
        &self.state
    }

    fn position_ms(&self) -> i64 {
        self.position_ms
    }

    fn load(&mut self, session: &Session, position_ms: i64, play: bool) -> bool {
        if self.can_load {
            self.loads += 1;
            self.position_ms = position_ms;
            self.state.queue = session.queue.clone();
            self.state.shuffle = session.shuffle;
            self.state.playing = play;
        }
        self.can_load
    }

    fn arrange(&mut self, queue: &Queue, shuffle: bool) {
        self.state.queue = queue.clone();
        self.state.shuffle = shuffle;
    }

    fn pause(&mut self) {
        self.state.playing = false;
    }

    fn resume(&mut self) {
        self.state.playing = true;
    }

    fn next(&mut self) {
        self.state.queue.index += 1;
    }

    fn previous(&mut self) {
        self.state.queue.index -= 1;
    }

    fn seek_to(&mut self, position_ms: i64) {
        self.position_ms = position_ms;
    }

    fn set_volume(&mut self, volume: f64) {
        self.state.volume = volume;
    }

    fn set_repeat(&mut self, mode: RepeatMode) {
        self.state.repeat = mode;
    }

    fn set_eternal(&mut self, on: bool) {
        self.state.eternal = if on {
            EternalStatus::Ready
        } else {
            EternalStatus::Off
        };
    }
}

struct Bench {
    connect: Connect,
    engine: FakeEngine,
    laptop: Id,
    phone: Id,
}

impl Bench {
    fn new() -> Self {
        let laptop = Id::new();
        Self {
            connect: Connect::new(laptop),
            engine: FakeEngine::new(),
            laptop,
            phone: Id::new(),
        }
    }

    fn receive(&mut self, message: ServerMessage) {
        self.connect.receive(message, &mut self.engine, NOW);
    }

    fn welcome(&mut self, session: Session) {
        let devices = [self.laptop, self.phone].map(|id| OnlineDevice {
            id,
            name: id.to_string(),
            client: DeviceClient::Web,
            can_play: true,
            active: false,
        });
        self.receive(ServerMessage::Welcome {
            server_time: NOW,
            session: Some(session),
            devices: devices.to_vec(),
            server_seq: 0,
        });
    }

    fn active_with(&mut self, tracks: &[Id]) {
        self.welcome(Session {
            active_device_id: Some(self.phone),
            playing: true,
            ..session(tracks)
        });
        self.receive(ServerMessage::Activate {
            position_ms: 1000,
            play: true,
        });
        self.connect.take_outbox();
    }

    fn own(&self, tracks: &[Id]) -> Session {
        Session {
            version: 9,
            active_device_id: Some(self.laptop),
            position_ms: 50,
            ..session(tracks)
        }
    }
}

fn tracks<const COUNT: usize>() -> [Id; COUNT] {
    std::array::from_fn(|_| Id::new())
}

fn queue(tracks: &[Id]) -> Queue {
    let items = tracks.iter().map(|track_id| QueueItem {
        id: Id::new(),
        track_id: *track_id,
    });
    Queue {
        items: items.collect(),
        ..empty_queue()
    }
}

fn session(tracks: &[Id]) -> Session {
    Session {
        version: 1,
        active_device_id: None,
        queue: queue(tracks),
        position_ms: 0,
        position_at: NOW,
        playing: false,
        shuffle: false,
        repeat: RepeatMode::Off,
        eternal: EternalMode::default(),
        auto_dj: false,
        volume: 1.0,
    }
}

fn at(index: i64, session: Session) -> Session {
    Session {
        queue: Queue {
            index,
            ..session.queue
        },
        ..session
    }
}

#[test]
fn an_idle_laptop_picks_up_where_the_last_device_stopped() {
    let mut bench = Bench::new();
    let tracks = tracks::<2>();
    bench.welcome(at(
        1,
        Session {
            position_ms: 7000,
            ..session(&tracks)
        },
    ));
    assert_eq!(bench.engine.holds(), tracks);
    assert_eq!(bench.engine.state.queue.index, 1);
    assert_eq!(bench.engine.position_ms, 7000);
    assert!(!bench.engine.state.playing);
}

#[test]
fn a_laptop_that_connects_while_playing_takes_over() {
    let mut bench = Bench::new();
    let [own, second, other] = tracks::<3>();
    bench.engine.state.queue = queue(&[own, second]);
    bench.engine.state.playing = true;
    bench.welcome(Session {
        active_device_id: Some(bench.phone),
        playing: true,
        ..session(&[other])
    });
    let sent = bench.connect.take_outbox();
    assert!(matches!(
        &sent[0],
        ClientMessage::Queue { op: QueueOp::PlayQueue { track_ids, .. }, .. } if *track_ids == [own, second]
    ));
    assert!(matches!(
        sent[1],
        ClientMessage::Transfer { to_device_id, play: true } if to_device_id == bench.laptop
    ));
    bench.receive(ServerMessage::Activate {
        position_ms: 0,
        play: true,
    });
    assert_eq!(bench.engine.holds(), [own, second]);
    assert_eq!(bench.engine.loads, 0);
    let sent = bench.connect.take_outbox();
    assert!(matches!(sent[..], [ClientMessage::State { .. }]));
}

#[test]
fn a_lost_connection_does_not_steal_playback_back() {
    let mut bench = Bench::new();
    let tracks = tracks::<2>();
    bench.active_with(&tracks);
    bench.connect.disconnected();
    bench.welcome(Session {
        active_device_id: Some(bench.phone),
        playing: true,
        ..session(&tracks)
    });
    assert!(!bench.engine.state.playing);
    assert!(bench.connect.is_remote());
    assert!(bench.connect.take_outbox().is_empty());
}

#[test]
fn a_lost_connection_keeps_its_own_session() {
    let mut bench = Bench::new();
    let tracks = tracks::<2>();
    bench.active_with(&tracks);
    bench.engine.pause();
    bench.connect.disconnected();
    let own = Session {
        playing: true,
        ..bench.own(&tracks)
    };
    bench.welcome(own);
    assert_eq!(bench.engine.loads, 1);
    let sent = bench.connect.take_outbox();
    assert!(matches!(
        sent[..],
        [ClientMessage::State { playing: false, .. }]
    ));
}

#[test]
fn a_transfer_that_cannot_play_is_reported() {
    let mut bench = Bench::new();
    bench.welcome(Session {
        active_device_id: Some(bench.phone),
        ..session(&tracks::<1>())
    });
    bench.engine.can_load = false;
    bench.receive(ServerMessage::Activate {
        position_ms: 0,
        play: true,
    });
    let sent = bench.connect.take_outbox();
    assert!(matches!(sent[..], [ClientMessage::Blocked]));
}

#[test]
fn another_active_device_reports_its_position() {
    let mut bench = Bench::new();
    bench.welcome(Session {
        active_device_id: Some(bench.phone),
        playing: true,
        position_ms: 1000,
        position_at: NOW - 100,
        ..session(&tracks::<2>())
    });
    assert!(bench.connect.is_remote());
    assert_eq!(bench.connect.position_ms(NOW), 1100);
    assert_eq!(bench.engine.holds(), []);
}

#[test]
fn a_transfer_away_pauses_the_laptop() {
    let mut bench = Bench::new();
    let tracks = tracks::<2>();
    bench.active_with(&tracks);
    bench.receive(ServerMessage::Deactivate);
    let session = Session {
        active_device_id: Some(bench.phone),
        playing: true,
        ..bench.own(&tracks)
    };
    bench.receive(ServerMessage::Session { session });
    assert!(!bench.engine.state.playing);
    assert!(bench.connect.is_remote());
}

#[test]
fn a_shuffled_order_keeps_the_current_track_playing() {
    let mut bench = Bench::new();
    let [a, b, c] = tracks::<3>();
    bench.active_with(&[a, b, c]);
    let session = at(
        1,
        Session {
            shuffle: true,
            ..bench.own(&[c, a, b])
        },
    );
    bench.receive(ServerMessage::Session { session });
    assert_eq!(bench.engine.holds(), [c, a, b]);
    assert_eq!(bench.engine.state.queue.index, 1);
    assert_eq!(bench.engine.loads, 1);
}

#[test]
fn an_older_position_never_jumps_back() {
    let mut bench = Bench::new();
    let tracks = tracks::<3>();
    bench.active_with(&tracks);
    bench.engine.state.queue.index = 2;
    let session = at(1, bench.own(&tracks));
    bench.receive(ServerMessage::Session { session });
    assert_eq!(bench.engine.state.queue.index, 2);
}

#[test]
fn a_jump_from_another_device_is_followed() {
    let mut bench = Bench::new();
    let tracks = tracks::<3>();
    bench.active_with(&tracks);
    let session = at(
        2,
        Session {
            position_ms: 0,
            playing: true,
            ..bench.own(&tracks)
        },
    );
    bench.receive(ServerMessage::Session { session });
    assert_eq!(bench.engine.state.queue.index, 2);
    assert!(bench.engine.state.playing);
}

#[test]
fn an_echo_brings_the_item_ids_of_the_server() {
    let mut bench = Bench::new();
    let tracks = tracks::<2>();
    bench.active_with(&tracks);
    let session = bench.own(&tracks);
    let ids: Vec<Id> = session.queue.items.iter().map(|item| item.id).collect();
    bench.receive(ServerMessage::Session { session });
    let items = bench.engine.state.queue.items.iter();
    assert_eq!(items.map(|item| item.id).collect::<Vec<_>>(), ids);
    assert_eq!(bench.engine.loads, 1);
}

#[test]
fn a_rejected_change_is_sent_again() {
    let mut bench = Bench::new();
    let tracks = tracks::<2>();
    bench.active_with(&tracks);
    bench.connect.queue(QueueOp::Clear);
    let session = Session {
        version: 20,
        ..bench.own(&tracks)
    };
    bench.receive(ServerMessage::Conflict { session });
    let sent = bench.connect.take_outbox();
    assert!(matches!(
        sent.last(),
        Some(ClientMessage::Queue {
            base_version: 20,
            op: QueueOp::Clear
        })
    ));
}

#[test]
fn a_mode_change_is_not_undone_by_an_older_echo() {
    let mut bench = Bench::new();
    let tracks = tracks::<1>();
    bench.active_with(&tracks);
    bench.engine.set_eternal(true);
    bench.connect.set_eternal(true);
    let session = bench.own(&tracks);
    bench.receive(ServerMessage::Session { session });
    assert_eq!(bench.engine.state.eternal, EternalStatus::Ready);
}

#[test]
fn a_queue_changed_offline_survives_the_next_connection() {
    let mut bench = Bench::new();
    let [own, other] = tracks::<2>();
    bench.engine.state.queue = queue(&[own]);
    bench.connect.push_queue(&bench.engine);
    bench.welcome(session(&[other]));
    assert_eq!(bench.engine.holds(), [own]);
}

#[test]
fn remote_commands_drive_the_active_laptop() {
    let mut bench = Bench::new();
    bench.active_with(&tracks::<2>());
    for cmd in [
        TransportCommand::SetVolume { volume: 0.5 },
        TransportCommand::Pause,
    ] {
        bench.receive(ServerMessage::Command { cmd });
    }
    assert!((bench.engine.state.volume - 0.5).abs() < f64::EPSILON);
    assert!(!bench.engine.state.playing);
}

const JUMP: EternalJump = EternalJump { from: 40, to: 8 };

fn jumped(session: Session, version: i64) -> Session {
    Session {
        version,
        eternal: EternalMode {
            enabled: true,
            jump: Some(JUMP),
        },
        ..session
    }
}

#[test]
fn other_devices_hear_about_a_jump_on_the_laptop() {
    let mut bench = Bench::new();
    bench.active_with(&tracks::<1>());
    bench.connect.send_jump(&bench.engine, Some(JUMP));
    assert!(matches!(
        bench.connect.take_outbox()[..],
        [ClientMessage::State { eternal, .. }] if eternal.jump == Some(JUMP)
    ));
}

#[test]
fn a_jump_on_another_device_is_heard_once() {
    let mut bench = Bench::new();
    let tracks = tracks::<1>();
    let playing = Session {
        active_device_id: Some(bench.phone),
        ..session(&tracks)
    };
    bench.welcome(playing.clone());
    let session = jumped(playing.clone(), 2);
    bench.receive(ServerMessage::Session { session });
    assert_eq!(bench.connect.take_jump(), Some(JUMP));
    let session = jumped(playing, 3);
    bench.receive(ServerMessage::Session { session });
    assert_eq!(bench.connect.take_jump(), None);
}
