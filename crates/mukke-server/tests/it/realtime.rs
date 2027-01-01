use crate::common;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::TestApp;
use futures_util::{SinkExt, StreamExt};
use mukke_api::Id;
use mukke_api::entities::{DeviceClient, User, UserRole};
use mukke_api::ingest::{IngestJob, IngestSource, IngestStatus};
use mukke_api::library::ScanStatus;
use mukke_api::realtime::{
    ClientMessage, EnqueueMode, EternalJump, EternalMode, QueueOp, RepeatMode, ServerMessage,
    Session, TransportCommand,
};
use mukke_server::app::{self, AppState, Paths};
use mukke_server::auth::extract::{issue_token, token_hash};
use mukke_server::bus::{Bus, Event};
use mukke_server::config::Config;
use mukke_server::db::Db;
use mukke_server::time::now_ms;
use reqwest::StatusCode;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async_with_config};

async fn create_user(state: &AppState, role: UserRole) -> User {
    let username = format!("user-{}", Id::new());
    let id = Id::new();
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "INSERT INTO users (id, username, password_hash, role, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        id,
        username,
        "unused",
        role,
        now,
        now
    )
    .execute(&mut *writer)
    .await
    .expect("insert user");
    drop(writer);
    User { id, username, role }
}

async fn add_device(state: &AppState, user_id: Id, name: &str) -> (Id, String) {
    let device_id = Id::new();
    let (token, hash) = issue_token();
    let now = now_ms();
    let mut writer = state.db.writer.lock().await;
    sqlx::query!(
        "INSERT INTO devices (id, user_id, name, client, token_hash, created_at, last_seen_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        device_id,
        user_id,
        name,
        DeviceClient::Web,
        hash,
        now,
        now
    )
    .execute(&mut *writer)
    .await
    .expect("insert device");
    (device_id, token)
}

enum Incoming {
    Frame(ServerMessage),
    Closed,
    Timeout,
}

struct Client {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl Client {
    async fn send(&mut self, message: ClientMessage) {
        let text = serde_json::to_string(&message).expect("serialize");
        self.stream
            .send(WsMessage::Text(text.into()))
            .await
            .expect("send frame");
    }

    async fn incoming(&mut self, wait: Duration) -> Incoming {
        loop {
            match tokio::time::timeout(wait, self.stream.next()).await {
                Err(_) => return Incoming::Timeout,
                Ok(None | Some(Ok(WsMessage::Close(_)) | Err(_))) => {
                    return Incoming::Closed;
                }
                Ok(Some(Ok(WsMessage::Text(text)))) => {
                    let frame = serde_json::from_str(text.as_str()).expect("server frame");
                    return Incoming::Frame(frame);
                }
                Ok(Some(Ok(
                    WsMessage::Ping(_)
                    | WsMessage::Pong(_)
                    | WsMessage::Binary(_)
                    | WsMessage::Frame(_),
                ))) => {}
            }
        }
    }

    async fn recv(&mut self) -> ServerMessage {
        match self.incoming(Duration::from_secs(2)).await {
            Incoming::Frame(frame) => frame,
            Incoming::Timeout => panic!("timed out waiting for frame"),
            Incoming::Closed => panic!("socket closed unexpectedly"),
        }
    }

    async fn next_matching<T>(
        &mut self,
        mut extract: impl FnMut(&ServerMessage) -> Option<T>,
    ) -> T {
        loop {
            let frame = self.recv().await;
            if let Some(value) = extract(&frame) {
                return value;
            }
        }
    }

    async fn expect_no_frame(&mut self, wait: Duration) {
        match self.incoming(wait).await {
            Incoming::Timeout => {}
            Incoming::Frame(frame) => panic!("unexpected frame: {frame:?}"),
            Incoming::Closed => panic!("socket closed unexpectedly"),
        }
    }

    async fn expect_closed(&mut self) {
        loop {
            match self.incoming(Duration::from_secs(2)).await {
                Incoming::Frame(_) => {}
                Incoming::Closed => return,
                Incoming::Timeout => panic!("timed out waiting for close"),
            }
        }
    }

    async fn drain(&mut self) {
        while let Incoming::Frame(_) = self.incoming(Duration::from_millis(50)).await {}
    }

    async fn close(&mut self) {
        let result = tokio::time::timeout(Duration::from_secs(2), self.stream.close(None))
            .await
            .expect("close timeout");
        assert!(result.is_ok(), "close failed: {result:?}");
    }
}

async fn open_socket(base_url: &str, token: &str) -> Client {
    let url = format!("{}/api/v1/ws", base_url.replacen("http://", "ws://", 1));
    let mut request = url.into_client_request().expect("ws request");
    request.headers_mut().insert(
        "Authorization",
        format!("Bearer {token}").parse().expect("auth header"),
    );
    let config = WebSocketConfig::default()
        .read_buffer_size(4096)
        .write_buffer_size(4096);
    let (stream, _) = connect_async_with_config(request, Some(config), false)
        .await
        .expect("ws connect");
    Client { stream }
}

async fn raw_client(base_url: &str, token: &str, device_id: Id, can_play: bool) -> Client {
    let mut client = open_socket(base_url, token).await;
    client
        .send(ClientMessage::Hello {
            device_id,
            client: DeviceClient::Web,
            can_play,
        })
        .await;
    client
}

async fn join(
    base_url: &str,
    token: &str,
    device_id: Id,
    can_play: bool,
) -> (Client, ServerMessage) {
    let mut client = raw_client(base_url, token, device_id, can_play).await;
    let welcome = client
        .next_matching(|frame| match frame {
            ServerMessage::Welcome { .. } => Some(frame.clone()),
            _ => None,
        })
        .await;
    (client, welcome)
}

fn welcome_session(frame: &ServerMessage) -> Option<Session> {
    match frame {
        ServerMessage::Welcome { session, .. } => session.clone(),
        _ => None,
    }
}

fn session_of(frame: &ServerMessage) -> Option<Session> {
    match frame {
        ServerMessage::Session { session } | ServerMessage::Conflict { session } => {
            Some(session.clone())
        }
        ServerMessage::Welcome {
            session: Some(session),
            ..
        } => Some(session.clone()),
        _ => None,
    }
}

async fn next_session(client: &mut Client) -> Session {
    client.next_matching(session_of).await
}

async fn next_devices(client: &mut Client) -> Vec<mukke_api::realtime::OnlineDevice> {
    client
        .next_matching(|frame| match frame {
            ServerMessage::Devices { devices } => Some(devices.clone()),
            _ => None,
        })
        .await
}

fn queue_op(base_version: i64, op: QueueOp) -> ClientMessage {
    ClientMessage::Queue { base_version, op }
}

#[tokio::test]
async fn presence_updates_on_connect_and_disconnect() {
    let app = TestApp::spawn().await;
    let user = create_user(&app.state, UserRole::User).await;
    let (d1, t1) = add_device(&app.state, user.id, "one").await;
    let (d2, t2) = add_device(&app.state, user.id, "two").await;

    let (mut a, welcome_a) = join(&app.base_url, &t1, d1, true).await;
    let session = welcome_session(&welcome_a).expect("user session");
    assert_eq!(session.version, 0);
    assert!(session.active_device_id.is_none());
    let ServerMessage::Welcome { devices, .. } = &welcome_a else {
        panic!("welcome");
    };
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].id, d1);

    let (mut b, welcome_b) = join(&app.base_url, &t2, d2, true).await;
    let ServerMessage::Welcome { devices, .. } = &welcome_b else {
        panic!("welcome");
    };
    assert_eq!(devices.len(), 2);
    assert!(devices.iter().any(|device| device.id == d2));

    let devices_a = next_devices(&mut a).await;
    assert_eq!(devices_a.len(), 2);
    assert!(devices_a.iter().any(|device| device.id == d2));

    b.close().await;
    drop(b);
    let devices_after = next_devices(&mut a).await;
    assert_eq!(devices_after.len(), 1);
    assert_eq!(devices_after[0].id, d1);
}

#[tokio::test]
async fn queue_ops_conflicts_modes_and_active_device_rules() {
    let app = TestApp::spawn().await;
    let user = create_user(&app.state, UserRole::User).await;
    let (d1, t1) = add_device(&app.state, user.id, "one").await;
    let (d2, t2) = add_device(&app.state, user.id, "two").await;
    let (mut a, _) = join(&app.base_url, &t1, d1, true).await;
    let (mut b, _) = join(&app.base_url, &t2, d2, true).await;
    a.drain().await;
    b.drain().await;

    let tracks: Vec<Id> = (0..4).map(|_| Id::new()).collect();
    a.send(queue_op(
        0,
        QueueOp::PlayQueue {
            track_ids: tracks.clone(),
            index: 1,
            context_label: Some("album".to_owned()),
        },
    ))
    .await;
    let session_a = next_session(&mut a).await;
    let session_b = next_session(&mut b).await;
    assert_eq!(session_a.version, 1);
    assert_eq!(session_a.queue.items.len(), 4);
    assert_eq!(session_a.queue.index, 1);
    assert_eq!(session_a.queue.context_label.as_deref(), Some("album"));
    assert_eq!(session_a.active_device_id, Some(d1));
    assert_eq!(session_b.queue.items.len(), 4);
    let activate_a = a
        .next_matching(|frame| match frame {
            ServerMessage::Activate { position_ms, play } => Some((*position_ms, *play)),
            _ => None,
        })
        .await;
    assert_eq!(activate_a, (0, false));
    let devices = next_devices(&mut b).await;
    assert!(
        devices
            .iter()
            .any(|device| device.id == d1 && device.active)
    );
    a.drain().await;
    b.drain().await;

    b.send(queue_op(0, QueueOp::Clear)).await;
    let conflict = b
        .next_matching(|frame| match frame {
            ServerMessage::Conflict { session } => Some(session.clone()),
            _ => None,
        })
        .await;
    assert_eq!(conflict.version, 1);
    assert_eq!(conflict.queue.items.len(), 4);

    b.send(queue_op(
        1,
        QueueOp::Enqueue {
            track_ids: vec![tracks[3]],
            mode: EnqueueMode::Next,
        },
    ))
    .await;
    let session_a = next_session(&mut a).await;
    assert_eq!(session_a.version, 2);
    assert_eq!(session_a.queue.items.len(), 5);
    assert_eq!(session_a.queue.items[2].track_id, tracks[3]);
    assert_eq!(session_a.queue.index, 1);
    next_session(&mut b).await;

    b.send(queue_op(2, QueueOp::Jump { index: 2 })).await;
    let session = next_session(&mut a).await;
    assert_eq!(session.queue.index, 2);
    assert_eq!(session.position_ms, 0);
    next_session(&mut b).await;

    let current_item = session.queue.items[2].id;
    let moved_item = session.queue.items[0].id;
    b.send(queue_op(
        session.version,
        QueueOp::MoveQueueItem {
            item_id: moved_item,
            to_index: 4,
        },
    ))
    .await;
    let session = next_session(&mut a).await;
    assert_eq!(
        session.queue.items[usize::try_from(session.queue.index).expect("index")].id,
        current_item
    );
    assert_eq!(session.queue.items[4].id, moved_item);
    next_session(&mut b).await;

    b.send(ClientMessage::SetMode {
        shuffle: Some(true),
        repeat: Some(RepeatMode::All),
        eternal: Some(EternalMode::new(true)),
    })
    .await;
    let session = next_session(&mut a).await;
    assert!(session.shuffle);
    assert_eq!(session.repeat, RepeatMode::All);
    assert!(session.eternal.enabled);
    assert_eq!(
        session.queue.items[usize::try_from(session.queue.index).expect("index")].id,
        current_item
    );
    next_session(&mut b).await;

    b.send(ClientMessage::SetMode {
        shuffle: Some(false),
        repeat: None,
        eternal: None,
    })
    .await;
    let session = next_session(&mut a).await;
    assert!(!session.shuffle);
    assert_eq!(
        session.queue.items[usize::try_from(session.queue.index).expect("index")].id,
        current_item
    );
    next_session(&mut b).await;

    let jump = EternalJump { from: 7, to: 3 };
    a.send(ClientMessage::State {
        position_ms: 500,
        playing: true,
        volume: 0.5,
        track_id: None,
        eternal: EternalMode {
            enabled: true,
            jump: Some(jump),
        },
    })
    .await;
    let session = next_session(&mut b).await;
    assert_eq!(session.position_ms, 500);
    assert_eq!(session.eternal.jump, Some(jump));
    assert!(session.playing);
    assert!((session.volume - 0.5).abs() < f64::EPSILON);
    a.drain().await;
    b.drain().await;

    b.send(ClientMessage::Command {
        cmd: TransportCommand::Pause,
    })
    .await;
    let command = a
        .next_matching(|frame| match frame {
            ServerMessage::Command { cmd } => Some(cmd.clone()),
            _ => None,
        })
        .await;
    assert!(matches!(command, TransportCommand::Pause));

    b.send(ClientMessage::Command {
        cmd: TransportCommand::Seek { position_ms: 1234 },
    })
    .await;
    let command = a
        .next_matching(|frame| match frame {
            ServerMessage::Command { cmd } => Some(cmd.clone()),
            _ => None,
        })
        .await;
    assert!(matches!(
        command,
        TransportCommand::Seek { position_ms: 1234 }
    ));

    a.drain().await;
    b.drain().await;
    b.send(ClientMessage::Transfer {
        to_device_id: d2,
        play: true,
    })
    .await;
    a.next_matching(|frame| matches!(frame, ServerMessage::Deactivate).then_some(()))
        .await;
    let activate = b
        .next_matching(|frame| match frame {
            ServerMessage::Activate { position_ms, play } => Some((*position_ms, *play)),
            _ => None,
        })
        .await;
    assert!(activate.1);
    assert!(activate.0 >= 500);
    let session = next_session(&mut a).await;
    assert_eq!(session.active_device_id, Some(d2));
    assert!(session.playing);
    assert!(session.position_ms >= 500);
    b.send(playing_at(session.position_ms, None)).await;
    next_session(&mut a).await;
    b.close().await;
    drop(b);
    let session = next_session(&mut a).await;
    assert!(session.active_device_id.is_none());
    assert!(!session.playing);
    assert!(session.position_ms >= 500);
}

fn playing_at(position_ms: i64, track_id: Option<Id>) -> ClientMessage {
    ClientMessage::State {
        position_ms,
        playing: true,
        volume: 1.0,
        track_id,
        eternal: EternalMode::default(),
    }
}

async fn handed_over(app: &TestApp) -> (Client, Id, Client, Id) {
    let user = create_user(&app.state, UserRole::User).await;
    let (d1, t1) = add_device(&app.state, user.id, "one").await;
    let (d2, t2) = add_device(&app.state, user.id, "two").await;
    let (mut a, _) = join(&app.base_url, &t1, d1, true).await;
    let (mut b, _) = join(&app.base_url, &t2, d2, true).await;
    let track_ids = vec![Id::new()];
    let track = track_ids.first().copied();
    a.send(queue_op(
        0,
        QueueOp::PlayQueue {
            track_ids,
            index: 0,
            context_label: None,
        },
    ))
    .await;
    a.send(playing_at(5_000, track)).await;
    a.drain().await;
    a.send(ClientMessage::Transfer {
        to_device_id: d2,
        play: true,
    })
    .await;
    a.next_matching(|frame| matches!(frame, ServerMessage::Deactivate).then_some(()))
        .await;
    b.next_matching(|frame| matches!(frame, ServerMessage::Activate { .. }).then_some(()))
        .await;
    (a, d1, b, d2)
}

async fn expect_returned(a: &mut Client, d1: Id, d2: Id) {
    let activate = a
        .next_matching(|frame| match frame {
            ServerMessage::Activate { position_ms, play } => Some((*position_ms, *play)),
            _ => None,
        })
        .await;
    assert!(activate.0 >= 5_000);
    assert!(activate.1);
    let blocked = a
        .next_matching(|frame| match frame {
            ServerMessage::Blocked { device_id } => Some(*device_id),
            _ => None,
        })
        .await;
    assert_eq!(blocked, d2);
    let session = next_session(a).await;
    assert_eq!(session.active_device_id, Some(d1));
    assert!(session.playing);
}

#[tokio::test]
async fn a_blocked_device_hands_playback_back() {
    let app = TestApp::spawn().await;
    let (mut a, d1, mut b, d2) = handed_over(&app).await;
    b.send(ClientMessage::Blocked).await;
    b.next_matching(|frame| matches!(frame, ServerMessage::Deactivate).then_some(()))
        .await;
    expect_returned(&mut a, d1, d2).await;
}

#[tokio::test]
async fn a_device_that_vanishes_hands_playback_back() {
    let app = TestApp::spawn().await;
    let (mut a, d1, mut b, d2) = handed_over(&app).await;
    b.close().await;
    expect_returned(&mut a, d1, d2).await;
}

#[tokio::test]
async fn a_silent_device_hands_playback_back() {
    let app = TestApp::spawn().await;
    let (mut a, d1, _b, d2) = handed_over(&app).await;
    a.drain().await;
    tokio::time::sleep(Duration::from_secs(7)).await;
    expect_returned(&mut a, d1, d2).await;
}

#[tokio::test]
async fn a_device_that_plays_keeps_playback() {
    let app = TestApp::spawn().await;
    let (mut a, _, mut b, d2) = handed_over(&app).await;
    b.send(playing_at(5_000, None)).await;
    a.drain().await;
    b.send(ClientMessage::Blocked).await;
    let blocked = a
        .next_matching(|frame| match frame {
            ServerMessage::Blocked { device_id } => Some(*device_id),
            ServerMessage::Activate { .. } => panic!("playback was handed back"),
            _ => None,
        })
        .await;
    assert_eq!(blocked, d2);
}

#[tokio::test]
async fn metrics_count_sockets_and_listeners() {
    let app = TestApp::spawn().await;
    let (mut a, _, mut b, _) = handed_over(&app).await;
    b.send(playing_at(5_000, None)).await;
    next_session(&mut b).await;
    common::expect_metrics(
        &app.state,
        &[
            "mukke_open_sockets{client=\"web\"} 2",
            "mukke_listeners{client=\"web\"} 1",
        ],
    )
    .await;
    b.close().await;
    a.next_matching(|frame| match frame {
        ServerMessage::Session { session } => (!session.playing).then_some(()),
        _ => None,
    })
    .await;
    common::expect_metrics(
        &app.state,
        &[
            "mukke_open_sockets{client=\"web\"} 1",
            "mukke_listeners{client=\"web\"} 0",
        ],
    )
    .await;
}

#[tokio::test]
async fn transfer_extrapolates_position() {
    let app = TestApp::spawn().await;
    let user = create_user(&app.state, UserRole::User).await;
    let (d1, t1) = add_device(&app.state, user.id, "one").await;
    let (d2, t2) = add_device(&app.state, user.id, "two").await;
    let (mut a, _) = join(&app.base_url, &t1, d1, true).await;
    let (mut b, _) = join(&app.base_url, &t2, d2, true).await;
    a.drain().await;
    b.drain().await;

    let track = Id::new();
    a.send(queue_op(
        0,
        QueueOp::PlayQueue {
            track_ids: vec![track],
            index: 0,
            context_label: None,
        },
    ))
    .await;
    next_session(&mut a).await;
    next_session(&mut b).await;
    a.drain().await;
    b.drain().await;
    a.send(ClientMessage::State {
        position_ms: 1_000,
        playing: true,
        volume: 1.0,
        track_id: Some(track),
        eternal: EternalMode::default(),
    })
    .await;
    let session = next_session(&mut b).await;
    assert_eq!(session.position_ms, 1_000);
    a.drain().await;
    tokio::time::sleep(Duration::from_millis(120)).await;
    b.send(ClientMessage::Transfer {
        to_device_id: d2,
        play: true,
    })
    .await;
    let activate = b
        .next_matching(|frame| match frame {
            ServerMessage::Activate { position_ms, play } => Some((*position_ms, *play)),
            _ => None,
        })
        .await;
    assert!(activate.1);
    assert!(
        activate.0 >= 1_100,
        "expected extrapolation, got {}",
        activate.0
    );
    assert!(activate.0 < 5_000, "unexpected position {}", activate.0);
    a.next_matching(|frame| matches!(frame, ServerMessage::Deactivate).then_some(()))
        .await;
}

#[tokio::test]
async fn budget_state_reaches_other_device() {
    let app = TestApp::spawn().await;
    let user = create_user(&app.state, UserRole::User).await;
    let (d1, t1) = add_device(&app.state, user.id, "one").await;
    let (d2, t2) = add_device(&app.state, user.id, "two").await;
    let (mut a, _) = join(&app.base_url, &t1, d1, true).await;
    let (mut b, _) = join(&app.base_url, &t2, d2, true).await;
    a.drain().await;
    b.drain().await;

    let track = Id::new();
    a.send(queue_op(
        0,
        QueueOp::PlayQueue {
            track_ids: vec![track],
            index: 0,
            context_label: None,
        },
    ))
    .await;
    next_session(&mut a).await;
    next_session(&mut b).await;
    a.drain().await;
    b.drain().await;

    let mut samples = Vec::new();
    for index in 0..20_i64 {
        let started = Instant::now();
        a.send(ClientMessage::State {
            position_ms: index * 100,
            playing: true,
            volume: 1.0,
            track_id: Some(track),
            eternal: EternalMode::default(),
        })
        .await;
        let session = next_session(&mut b).await;
        assert_eq!(session.position_ms, index * 100);
        samples.push(started.elapsed().as_micros());
    }
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    eprintln!("state frame median latency: {median} us");
    assert!(median < 5_000, "state latency median is {median} us");
}

#[tokio::test]
async fn guest_restrictions_and_revocation() {
    let app = TestApp::spawn().await;
    let token = app.create_guest().await;
    let guest_device_id = Id::new();
    let (mut guest, welcome) = join(&app.base_url, &token, guest_device_id, false).await;
    let ServerMessage::Welcome {
        session, devices, ..
    } = &welcome
    else {
        panic!("welcome");
    };
    assert!(session.is_none());
    assert!(devices.is_empty());

    guest.send(ClientMessage::Ping { id: 7 }).await;
    let pong = guest
        .next_matching(|frame| match frame {
            ServerMessage::Pong { id, server_time } => Some((*id, *server_time)),
            _ => None,
        })
        .await;
    assert_eq!(pong.0, 7);
    assert!(pong.1 > 0);

    guest
        .send(queue_op(
            0,
            QueueOp::PlayQueue {
                track_ids: vec![Id::new()],
                index: 0,
                context_label: None,
            },
        ))
        .await;
    guest
        .send(ClientMessage::Command {
            cmd: TransportCommand::Play,
        })
        .await;
    guest
        .send(ClientMessage::State {
            position_ms: 100,
            playing: true,
            volume: 1.0,
            track_id: None,
            eternal: EternalMode::default(),
        })
        .await;
    guest
        .send(ClientMessage::SetMode {
            shuffle: Some(true),
            repeat: None,
            eternal: None,
        })
        .await;
    guest
        .send(ClientMessage::Transfer {
            to_device_id: guest_device_id,
            play: true,
        })
        .await;
    guest.expect_no_frame(Duration::from_millis(200)).await;

    app.state.bus.changed(11, None);
    let changed = guest
        .next_matching(|frame| match frame {
            ServerMessage::Changed { seq } => Some(*seq),
            _ => None,
        })
        .await;
    assert_eq!(changed, 11);
    let other = create_user(&app.state, UserRole::User).await;
    app.state.bus.changed(12, Some(other.id));
    guest.expect_no_frame(Duration::from_millis(150)).await;

    let hash = token_hash(&token);
    let row = sqlx::query!(
        r#"SELECT guest_pin_id AS "guest_pin_id: Id"
           FROM devices WHERE token_hash = ?"#,
        hash
    )
    .fetch_one(&app.state.db.reader)
    .await
    .expect("guest device");
    let pin_id = row.guest_pin_id.expect("guest pin");
    app.state.bus.publish(Event::GuestPinRevoked { pin_id });
    guest
        .next_matching(|frame| matches!(frame, ServerMessage::Logout).then_some(()))
        .await;
    guest.expect_closed().await;
}

#[tokio::test]
async fn oversized_message_closes_the_socket() {
    let app = TestApp::spawn().await;
    let user = create_user(&app.state, UserRole::User).await;
    let (device, token) = add_device(&app.state, user.id, "one").await;
    let (mut client, _) = join(&app.base_url, &token, device, true).await;
    client.drain().await;

    let oversized = "x".repeat(4 * 1024 * 1024 + 1);
    client
        .stream
        .send(WsMessage::Text(oversized.into()))
        .await
        .ok();

    client.expect_closed().await;
}

#[tokio::test]
async fn revoked_device_receives_logout_and_closes() {
    let app = TestApp::spawn().await;
    let user = create_user(&app.state, UserRole::User).await;
    let (d1, t1) = add_device(&app.state, user.id, "one").await;
    let (d2, t2) = add_device(&app.state, user.id, "two").await;
    let (mut a, _) = join(&app.base_url, &t1, d1, true).await;
    let (mut b, _) = join(&app.base_url, &t2, d2, true).await;
    a.drain().await;
    b.drain().await;

    let response = app
        .client(&t1)
        .delete(app.url(&format!("/api/v1/auth/devices/{d2}")))
        .send()
        .await
        .expect("delete device");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    b.next_matching(|frame| matches!(frame, ServerMessage::Logout).then_some(()))
        .await;
    b.expect_closed().await;
}

#[tokio::test]
async fn device_revoked_before_hello_cannot_join() {
    let app = TestApp::spawn().await;
    let user = create_user(&app.state, UserRole::User).await;
    let (d1, t1) = add_device(&app.state, user.id, "one").await;
    let (d2, t2) = add_device(&app.state, user.id, "two").await;
    let mut late = open_socket(&app.base_url, &t2).await;

    let response = app
        .client(&t1)
        .delete(app.url(&format!("/api/v1/auth/devices/{d2}")))
        .send()
        .await
        .expect("delete device");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    late.send(ClientMessage::Hello {
        device_id: d1,
        client: DeviceClient::Web,
        can_play: true,
    })
    .await;

    assert!(matches!(late.recv().await, ServerMessage::Logout));
    late.expect_closed().await;
}

#[tokio::test]
async fn bus_events_are_forwarded_by_audience() {
    let app = TestApp::spawn().await;
    let admin = create_user(&app.state, UserRole::Admin).await;
    let user = create_user(&app.state, UserRole::User).await;
    let other = create_user(&app.state, UserRole::User).await;
    let (da, ta) = add_device(&app.state, admin.id, "admin").await;
    let (du, tu) = add_device(&app.state, user.id, "user").await;
    let (do_, to) = add_device(&app.state, other.id, "other").await;
    let (mut admin_client, _) = join(&app.base_url, &ta, da, true).await;
    let (mut user_client, _) = join(&app.base_url, &tu, du, true).await;
    let (mut other_client, _) = join(&app.base_url, &to, do_, true).await;

    app.state.bus.changed(21, None);
    assert_eq!(
        user_client
            .next_matching(|frame| match frame {
                ServerMessage::Changed { seq } => Some(*seq),
                _ => None,
            })
            .await,
        21
    );
    admin_client
        .next_matching(|frame| match frame {
            ServerMessage::Changed { seq } if *seq == 21 => Some(()),
            _ => None,
        })
        .await;
    other_client
        .next_matching(|frame| match frame {
            ServerMessage::Changed { seq } if *seq == 21 => Some(()),
            _ => None,
        })
        .await;

    app.state.bus.changed(22, Some(other.id));
    assert_eq!(
        other_client
            .next_matching(|frame| match frame {
                ServerMessage::Changed { seq } => Some(*seq),
                _ => None,
            })
            .await,
        22
    );
    user_client
        .expect_no_frame(Duration::from_millis(150))
        .await;
    admin_client
        .expect_no_frame(Duration::from_millis(150))
        .await;

    let job = IngestJob {
        id: Id::new(),
        source: IngestSource::Url {
            url: "https://example.com".to_owned(),
        },
        title: "job".to_owned(),
        status: IngestStatus::Queued,
        stage: None,
        progress: 0.0,
        error: None,
        playlist_id: None,
        items: Vec::new(),
        created_at: 1,
        updated_at: 1,
    };
    app.state.bus.publish(Event::Job {
        user_id: user.id,
        job: Box::new(job.clone()),
    });
    let user_job = user_client
        .next_matching(|frame| match frame {
            ServerMessage::Job { job } => Some(job.id),
            _ => None,
        })
        .await;
    assert_eq!(user_job, job.id);
    let admin_job = admin_client
        .next_matching(|frame| match frame {
            ServerMessage::Job { job } => Some(job.id),
            _ => None,
        })
        .await;
    assert_eq!(admin_job, job.id);
    other_client
        .expect_no_frame(Duration::from_millis(150))
        .await;

    let status = ScanStatus {
        running: false,
        started_at: None,
        finished_at: Some(1),
        files_seen: 2,
        files_changed: 1,
        errors: Vec::new(),
    };
    app.state.bus.publish(Event::Scan { status });
    let scan_running = admin_client
        .next_matching(|frame| match frame {
            ServerMessage::Scan { status } => Some(status.files_seen),
            _ => None,
        })
        .await;
    assert_eq!(scan_running, 2);
    user_client
        .expect_no_frame(Duration::from_millis(150))
        .await;
}

struct RunningApp {
    base_url: String,
    state: AppState,
    handle: tokio::task::JoinHandle<()>,
}

impl Drop for RunningApp {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

async fn spawn_at(root: &Path) -> RunningApp {
    let config = Config {
        data_dir: root.join("data"),
        music_dir: root.join("music"),
        cookie_secure: false,
        ..Config::default()
    };
    std::fs::create_dir_all(&config.data_dir).expect("data dir");
    std::fs::create_dir_all(&config.music_dir).expect("music dir");
    let paths = Paths::new(&config);
    let db = Db::connect(&paths.db()).await.expect("database");
    let state = AppState {
        config,
        db: Arc::new(db),
        bus: Bus::new(),
        paths,
    };
    app::start(&state).await.expect("start");
    while mukke_server::library::scan::status(&state).await.running {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let router = app::router(state.clone(), false);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    let handle = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .expect("serve");
    });
    RunningApp {
        base_url: format!("http://{address}"),
        state,
        handle,
    }
}

#[tokio::test]
async fn session_persists_across_restart() {
    let root = tempfile::tempdir().expect("temp dir");
    let tracks: Vec<Id> = (0..2).map(|_| Id::new()).collect();
    let (user_id, token, device_id) = {
        let app = spawn_at(root.path()).await;
        let user = create_user(&app.state, UserRole::User).await;
        let (device_id, token) = add_device(&app.state, user.id, "one").await;
        let (mut client, _) = join(&app.base_url, &token, device_id, true).await;
        client
            .send(queue_op(
                0,
                QueueOp::PlayQueue {
                    track_ids: tracks.clone(),
                    index: 1,
                    context_label: Some("persisted".to_owned()),
                },
            ))
            .await;
        let session = next_session(&mut client).await;
        assert_eq!(session.version, 1);
        let saved = sqlx::query_scalar!(
            r#"SELECT state FROM playback_sessions WHERE user_id = ?"#,
            user.id
        )
        .fetch_optional(&app.state.db.reader)
        .await
        .expect("saved session");
        let saved: Session = serde_json::from_str(&saved.expect("session row")).expect("parse");
        assert_eq!(saved.queue.items.len(), 2);
        assert_eq!(saved.queue.index, 1);
        client
            .send(ClientMessage::State {
                position_ms: 777,
                playing: false,
                volume: 0.25,
                track_id: Some(tracks[1]),
                eternal: EternalMode::default(),
            })
            .await;
        next_session(&mut client).await;
        client.close().await;
        drop(client);
        (user.id, token, device_id)
    };

    let app = spawn_at(root.path()).await;
    let (_client, welcome) = join(&app.base_url, &token, device_id, true).await;
    let session = welcome_session(&welcome).expect("session");
    assert_eq!(session.queue.index, 1);
    assert_eq!(
        session
            .queue
            .items
            .iter()
            .map(|item| item.track_id)
            .collect::<Vec<_>>(),
        tracks
    );
    assert_eq!(session.queue.context_label.as_deref(), Some("persisted"));
    assert_eq!(session.position_ms, 777);
    assert!(!session.playing);
    assert!(session.active_device_id.is_none());
    assert!((session.volume - 0.25).abs() < f64::EPSILON);
    let saved = sqlx::query_scalar!(
        r#"SELECT state FROM playback_sessions WHERE user_id = ?"#,
        user_id
    )
    .fetch_optional(&app.state.db.reader)
    .await
    .expect("saved session");
    assert!(saved.is_some());
}

fn rss_bytes() -> usize {
    let Ok(statm) = std::fs::read_to_string("/proc/self/statm") else {
        return 0;
    };
    let pages: usize = statm
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    pages * 4096
}

#[tokio::test]
async fn budget_two_hundred_idle_sockets() {
    let app = TestApp::spawn().await;
    let user = create_user(&app.state, UserRole::User).await;
    let (_device, token) = add_device(&app.state, user.id, "many").await;
    let baseline = rss_bytes();
    let mut clients = Vec::with_capacity(200);
    for _ in 0..200 {
        let device_id = Id::new();
        clients.push(raw_client(&app.base_url, &token, device_id, false).await);
    }
    for client in &mut clients {
        client
            .next_matching(|frame| match frame {
                ServerMessage::Welcome { .. } => Some(()),
                _ => None,
            })
            .await;
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    let after = rss_bytes();
    let delta = after.saturating_sub(baseline);
    eprintln!("200 idle sockets memory delta: {delta} bytes");
    assert!(
        delta < 20 * 1024 * 1024,
        "200 idle sockets use {delta} bytes"
    );
}

#[tokio::test]
async fn cross_origin_upgrade_is_rejected() {
    let app = TestApp::spawn().await;
    let (_user, token) = app.create_user(UserRole::User).await;
    let url = format!("{}/api/v1/ws", app.base_url.replacen("http://", "ws://", 1));
    let host = app.base_url.trim_start_matches("http://").to_owned();
    for (origin, ok) in [
        ("https://evil.example".to_owned(), false),
        (format!("http://{host}"), true),
    ] {
        let mut request = url.as_str().into_client_request().expect("ws request");
        let headers = request.headers_mut();
        headers.insert("Authorization", format!("Bearer {token}").parse().unwrap());
        headers.insert("Origin", origin.parse().unwrap());
        assert_eq!(
            connect_async_with_config(request, None, false)
                .await
                .is_ok(),
            ok,
            "{origin}"
        );
    }
}

#[tokio::test]
async fn a_demoted_admin_stops_receiving_admin_events() {
    let app = TestApp::spawn().await;
    let admin = create_user(&app.state, UserRole::Admin).await;
    let demoted = create_user(&app.state, UserRole::Admin).await;
    let (_, admin_token) = add_device(&app.state, admin.id, "admin").await;
    let (device, token) = add_device(&app.state, demoted.id, "demoted").await;
    let (mut client, _) = join(&app.base_url, &token, device, true).await;

    let response = app
        .client(&admin_token)
        .patch(app.url(&format!("/api/v1/admin/users/{}", demoted.id)))
        .json(&serde_json::json!({ "role": "user" }))
        .send()
        .await
        .expect("demote");
    assert_eq!(response.status(), 200);
    app.state.bus.publish(Event::JobRemoved {
        user_id: admin.id,
        id: Id::new(),
    });
    client.expect_no_frame(Duration::from_millis(150)).await;
}
