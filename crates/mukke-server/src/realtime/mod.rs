use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use mukke_api::Id;
use mukke_api::entities::{DeviceClient, UserRole};
use mukke_api::queue::{apply_op, current_item_id, disable_shuffle, enable_shuffle};
use mukke_api::realtime::{
    ClientMessage, EternalMode, OnlineDevice, Queue, RepeatMode, ServerMessage, Session,
    TransportCommand,
};
use tokio::sync::{Notify, broadcast, mpsc, oneshot};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::auth::extract::Viewer;
use crate::bus::Event;
use crate::db::Db;
use crate::error::ApiError;
use crate::time::now_ms;

const HEARTBEAT: Duration = Duration::from_secs(45);
const PING_INTERVAL: Duration = Duration::from_secs(15);
const HANDOVER_TIMEOUT: Duration = Duration::from_secs(8);
const PERSIST_INTERVAL: Duration = Duration::from_secs(2);
const OUTBOUND_CAPACITY: usize = 256;
const MESSAGE_LIMIT: usize = 4 * 1024 * 1024;
const LOGOUT_FRAME: &str = r#"{"t":"logout"}"#;

type HubKey = usize;

static HUBS: OnceLock<Mutex<HashMap<HubKey, Arc<HubInner>>>> = OnceLock::new();

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(connect))
}

fn same_origin(headers: &axum::http::HeaderMap) -> bool {
    let Some(origin) = headers.get(axum::http::header::ORIGIN) else {
        return true;
    };
    let origin = origin.to_str().unwrap_or_default();
    let origin = origin.split_once("://").map_or(origin, |(_, rest)| rest);
    ["x-forwarded-host", "host"]
        .iter()
        .filter_map(|name| headers.get(*name)?.to_str().ok())
        .any(|host| host == origin)
}

#[utoipa::path(
    get,
    path = "/ws",
    responses((status = 101, description = "WebSocket upgrade")),
    tag = "realtime"
)]
async fn connect(
    State(state): State<AppState>,
    viewer: Viewer,
    headers: axum::http::HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    if !same_origin(&headers) {
        return Err(ApiError::forbidden("Cross-origin WebSocket"));
    }
    let row = sqlx::query!(
        r#"SELECT name AS "name!: String", guest_pin_id AS "guest_pin_id: Id"
           FROM devices WHERE id = ?"#,
        viewer.device_id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or(ApiError::Unauthorized)?;
    let owner = match viewer.role {
        UserRole::Admin | UserRole::User => {
            Owner::User(viewer.user_id.ok_or(ApiError::Unauthorized)?)
        }
        UserRole::Guest => Owner::Guest(row.guest_pin_id.ok_or(ApiError::Unauthorized)?),
    };
    let hub = hub_for(&state);
    let context = SocketContext {
        hub,
        owner,
        auth_device_id: viewer.device_id,
        device_name: row.name,
        role: viewer.role,
    };
    Ok(upgrade
        .read_buffer_size(4096)
        .write_buffer_size(4096)
        .max_message_size(MESSAGE_LIMIT)
        .on_upgrade(move |socket| run_socket(socket, context)))
}

#[expect(clippy::unused_async)]
pub async fn start(state: &AppState) -> anyhow::Result<()> {
    hub_for(state);
    Ok(())
}

pub async fn shutdown(state: &AppState) {
    let hub = hub_for(state);
    let senders = hub.senders();
    let mut receivers = Vec::new();
    for sender in senders {
        let (ack_tx, ack_rx) = oneshot::channel();
        let sent = tokio::time::timeout(
            Duration::from_secs(2),
            sender.send(ActorMsg::Shutdown { ack: ack_tx }),
        )
        .await;
        if matches!(sent, Ok(Ok(()))) {
            receivers.push(ack_rx);
        }
    }
    for receiver in receivers {
        tokio::time::timeout(Duration::from_secs(2), receiver)
            .await
            .ok();
    }
}

fn hub_for(state: &AppState) -> Arc<HubInner> {
    let key = Arc::as_ptr(&state.db) as HubKey;
    let mut hubs = HUBS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("hub registry");
    if let Some(hub) = hubs.get(&key) {
        return hub.clone();
    }
    let hub = Arc::new(HubInner::new(state.db.clone()));
    hubs.insert(key, hub.clone());
    spawn_bus_forwarder(state.bus.subscribe(), hub.clone());
    hub
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Owner {
    User(Id),
    Guest(Id),
}

struct HubInner {
    db: Arc<Db>,
    owners: Mutex<HashMap<Owner, mpsc::Sender<ActorMsg>>>,
    next_conn_id: AtomicU64,
}

impl HubInner {
    fn new(db: Arc<Db>) -> Self {
        Self {
            db,
            owners: Mutex::new(HashMap::new()),
            next_conn_id: AtomicU64::new(1),
        }
    }

    fn next_conn_id(&self) -> u64 {
        self.next_conn_id.fetch_add(1, Ordering::Relaxed)
    }

    fn sender_for(self: &Arc<Self>, owner: Owner) -> mpsc::Sender<ActorMsg> {
        let mut owners = self.owners.lock().expect("owners");
        if let Some(tx) = owners.get(&owner) {
            return tx.clone();
        }
        let (tx, rx) = mpsc::channel(1024);
        let actor = UserActor::new(self.db.clone(), owner);
        tokio::spawn(actor.run(rx));
        owners.insert(owner, tx.clone());
        tx
    }

    fn lookup(&self, owner: Owner) -> Option<mpsc::Sender<ActorMsg>> {
        self.owners.lock().expect("owners").get(&owner).cloned()
    }

    fn senders(&self) -> Vec<mpsc::Sender<ActorMsg>> {
        self.owners
            .lock()
            .expect("owners")
            .values()
            .cloned()
            .collect()
    }

    fn broadcast(&self, event: Event) {
        for sender in self.senders() {
            forward(&sender, event.clone());
        }
    }
}

fn forward(sender: &mpsc::Sender<ActorMsg>, event: Event) {
    if let Err(mpsc::error::TrySendError::Full(_)) = sender.try_send(ActorMsg::Bus(event)) {
        tracing::warn!("realtime queue is full, event dropped");
    }
}

fn spawn_bus_forwarder(mut rx: broadcast::Receiver<Event>, hub: Arc<HubInner>) {
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(Event::Changed {
                    seq,
                    user_id: Some(user_id),
                }) => {
                    if let Some(sender) = hub.lookup(Owner::User(user_id)) {
                        forward(
                            &sender,
                            Event::Changed {
                                seq,
                                user_id: Some(user_id),
                            },
                        );
                    }
                }
                Ok(event) => hub.broadcast(event),
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

struct SocketContext {
    hub: Arc<HubInner>,
    owner: Owner,
    auth_device_id: Id,
    device_name: String,
    role: UserRole,
}

#[derive(Default)]
struct CloseSignal {
    closed: AtomicBool,
    notify: Notify,
}

impl CloseSignal {
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.notify.notify_one();
    }

    async fn wait(&self) {
        loop {
            if self.closed.load(Ordering::SeqCst) {
                return;
            }
            self.notify.notified().await;
        }
    }
}

enum Outbound {
    Frame(Arc<str>),
    Logout,
}

async fn run_socket(mut socket: WebSocket, context: SocketContext) {
    let (out_tx, mut out_rx) = mpsc::channel::<Outbound>(OUTBOUND_CAPACITY);
    let close = Arc::new(CloseSignal::default());
    let conn_id = context.hub.next_conn_id();
    let mut actor_tx: Option<mpsc::Sender<ActorMsg>> = None;
    let mut deadline = Box::pin(tokio::time::sleep(HEARTBEAT));
    let mut ping =
        tokio::time::interval_at(tokio::time::Instant::now() + PING_INTERVAL, PING_INTERVAL);
    loop {
        let close_future = close.wait();
        tokio::select! {
            () = close_future => break,
            () = &mut deadline => break,
            _ = ping.tick() => {
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() { break }
            }
            outbound = out_rx.recv() => {
                let Some(outbound) = outbound else { break };
                match outbound {
                    Outbound::Frame(frame) => {
                        let send = socket.send(Message::Text(frame.as_ref().to_owned().into()));
                        tokio::select! {
                            result = send => if result.is_err() { break },
                            () = close.wait() => break,
                        }
                    }
                    Outbound::Logout => {
                        socket.send(Message::Text(LOGOUT_FRAME.into())).await.ok();
                        socket.send(Message::Close(None)).await.ok();
                        break;
                    }
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        deadline.as_mut().reset(tokio::time::Instant::now() + HEARTBEAT);
                        let Ok(message) = serde_json::from_str::<ClientMessage>(text.as_str()) else {
                            continue;
                        };
                        if let Some(tx) = &actor_tx {
                            match message {
                                ClientMessage::Ping { id } => {
                                    let frame = encode(&ServerMessage::Pong {
                                        id,
                                        server_time: now_ms(),
                                    });
                                    if out_tx.try_send(Outbound::Frame(frame)).is_err() {
                                        break;
                                    }
                                }
                                ClientMessage::Hello { .. } => {}
                                _message if context.role == UserRole::Guest => {}
                                message => {
                                    if tx
                                        .send(ActorMsg::Client { conn_id, message })
                                        .await
                                        .is_err()
                                    {
                                        break;
                                    }
                                }
                            }
                        } else if let ClientMessage::Hello {
                            device_id,
                            client,
                            can_play,
                        } = message
                        {
                            let tx = context.hub.sender_for(context.owner);
                            let connect = ActorMsg::Connect(NewConnection {
                                conn_id,
                                auth_device_id: context.auth_device_id,
                                device_id,
                                name: context.device_name.clone(),
                                client,
                                can_play,
                                tx: out_tx.clone(),
                                close: close.clone(),
                            });
                            if tx.send(connect).await.is_err() {
                                break;
                            }
                            actor_tx = Some(tx);
                        }
                    }
                    Some(Ok(Message::Binary(_) | Message::Ping(_) | Message::Pong(_))) => {
                        deadline.as_mut().reset(tokio::time::Instant::now() + HEARTBEAT);
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                }
            }
        }
    }
    if let Some(tx) = actor_tx {
        let (ack_tx, ack_rx) = oneshot::channel();
        let disconnect = async {
            if tx
                .send(ActorMsg::Disconnect {
                    conn_id,
                    ack: Some(ack_tx),
                })
                .await
                .is_ok()
            {
                ack_rx.await.ok();
            }
        };
        tokio::time::timeout(Duration::from_secs(2), disconnect)
            .await
            .ok();
    }
}

fn encode(message: &ServerMessage) -> Arc<str> {
    Arc::from(serde_json::to_string(message).unwrap_or_default())
}

fn initial_session(now: i64) -> Session {
    Session {
        version: 0,
        active_device_id: None,
        queue: Queue {
            items: Vec::new(),
            index: 0,
            context_label: None,
        },
        position_ms: 0,
        position_at: now,
        playing: false,
        shuffle: false,
        repeat: RepeatMode::Off,
        eternal: EternalMode::default(),
        volume: 1.0,
    }
}

fn position_now(session: &Session, now: i64) -> i64 {
    let position = if session.playing {
        session.position_ms + (now - session.position_at).max(0)
    } else {
        session.position_ms
    };
    position.max(0)
}

struct NewConnection {
    conn_id: u64,
    auth_device_id: Id,
    device_id: Id,
    name: String,
    client: DeviceClient,
    can_play: bool,
    tx: mpsc::Sender<Outbound>,
    close: Arc<CloseSignal>,
}

struct Connection {
    conn_id: u64,
    auth_device_id: Id,
    device_id: Id,
    name: String,
    client: DeviceClient,
    can_play: bool,
    role: UserRole,
    tx: mpsc::Sender<Outbound>,
    close: Arc<CloseSignal>,
}

enum ActorMsg {
    Connect(NewConnection),
    Disconnect {
        conn_id: u64,
        ack: Option<oneshot::Sender<()>>,
    },
    Client {
        conn_id: u64,
        message: ClientMessage,
    },
    Bus(Event),
    Shutdown {
        ack: oneshot::Sender<()>,
    },
}

enum Action {
    All(ServerMessage),
    Except {
        except: u64,
        message: ServerMessage,
    },
    To {
        conn_id: u64,
        message: ServerMessage,
    },
    Device {
        device_id: Id,
        message: ServerMessage,
    },
    Admins(ServerMessage),
}

struct PersistMsg {
    version: i64,
    json: String,
    ack: Option<oneshot::Sender<()>>,
}

struct Handover {
    from: Option<Id>,
    to: Id,
    position_ms: i64,
    deadline: tokio::time::Instant,
}

fn open_sockets(client: DeviceClient) -> metrics::Gauge {
    metrics::gauge!("mukke_open_sockets", "client" => client.as_str())
}

fn listeners(client: DeviceClient) -> metrics::Gauge {
    metrics::gauge!("mukke_listeners", "client" => client.as_str())
}

struct UserActor {
    db: Arc<Db>,
    owner: Owner,
    session: Option<Session>,
    shuffle_original: Option<Vec<mukke_api::realtime::QueueItem>>,
    connections: BTreeMap<u64, Connection>,
    actions: VecDeque<Action>,
    pending_acks: Vec<oneshot::Sender<()>>,
    persist_tx: Option<mpsc::Sender<PersistMsg>>,
    handover: Option<Handover>,
    dirty: bool,
    shutdown_persist: bool,
    last_persist: tokio::time::Instant,
    listening: Option<DeviceClient>,
}

impl UserActor {
    fn new(db: Arc<Db>, owner: Owner) -> Self {
        Self {
            db,
            owner,
            session: None,
            shuffle_original: None,
            connections: BTreeMap::new(),
            actions: VecDeque::new(),
            pending_acks: Vec::new(),
            persist_tx: None,
            handover: None,
            dirty: false,
            shutdown_persist: false,
            last_persist: tokio::time::Instant::now(),
            listening: None,
        }
    }

    async fn run(mut self, mut rx: mpsc::Receiver<ActorMsg>) {
        if let Owner::User(user_id) = self.owner {
            let (persist_tx, persist_rx) = mpsc::channel(8);
            tokio::spawn(persist_task(self.db.clone(), user_id, persist_rx));
            self.persist_tx = Some(persist_tx);
            self.load_session(user_id).await;
        }
        loop {
            let persist_at = (self.dirty && self.session.is_some())
                .then(|| self.last_persist + PERSIST_INTERVAL);
            let revert_at = self.handover.as_ref().map(|handover| handover.deadline);
            let wake = match persist_at.into_iter().chain(revert_at).min() {
                Some(deadline) => tokio::select! {
                    message = rx.recv() => Wake::Message(message),
                    () = tokio::time::sleep_until(deadline) => Wake::Tick,
                },
                None => Wake::Message(rx.recv().await),
            };
            match wake {
                Wake::Tick => {
                    let now = tokio::time::Instant::now();
                    if revert_at.is_some_and(|at| at <= now) {
                        self.revert_handover();
                        self.pump();
                        self.track_listening();
                    }
                    if persist_at.is_some_and(|at| at <= now) {
                        self.persist_now(false).await;
                    }
                }
                Wake::Message(None) => break,
                Wake::Message(Some(message)) => {
                    self.handle(message).await;
                    self.pump();
                    self.track_listening();
                    if self.shutdown_persist {
                        self.shutdown_persist = false;
                        self.persist_now(true).await;
                    }
                    let acks = std::mem::take(&mut self.pending_acks);
                    for ack in acks {
                        ack.send(()).ok();
                    }
                }
            }
        }
    }

    async fn load_session(&mut self, user_id: Id) {
        let row = sqlx::query!(
            r#"SELECT version AS "version!: i64", state AS "state!: String"
               FROM playback_sessions WHERE user_id = ?"#,
            user_id
        )
        .fetch_optional(&self.db.reader)
        .await;
        let session = match row {
            Ok(Some(row)) => match serde_json::from_str::<Session>(&row.state) {
                Ok(mut session) => {
                    session.version = row.version;
                    session
                }
                Err(error) => {
                    tracing::warn!(%error, "ignoring corrupt playback session");
                    initial_session(now_ms())
                }
            },
            Ok(None) => initial_session(now_ms()),
            Err(error) => {
                tracing::warn!(%error, "failed to load playback session");
                initial_session(now_ms())
            }
        };
        if session.shuffle {
            self.shuffle_original = Some(session.queue.items.clone());
        }
        self.session = Some(session);
    }

    async fn persist_now(&mut self, wait: bool) {
        if let (Some(session), Some(persist_tx)) = (self.session.as_ref(), self.persist_tx.as_ref())
            && let Ok(json) = serde_json::to_string(session)
        {
            let (ack_tx, ack_rx) = if wait {
                let (sender, receiver) = oneshot::channel();
                (Some(sender), Some(receiver))
            } else {
                (None, None)
            };
            let message = PersistMsg {
                version: session.version,
                json,
                ack: ack_tx,
            };
            if persist_tx.send(message).await.is_ok()
                && let Some(receiver) = ack_rx
            {
                receiver.await.ok();
            }
        }
        self.dirty = false;
        self.last_persist = tokio::time::Instant::now();
    }

    fn schedule_persist(&mut self) {
        if self.session.is_some() {
            self.dirty = true;
        }
    }

    fn track_listening(&mut self) {
        let listening = self
            .session
            .as_ref()
            .filter(|session| session.playing)
            .and_then(|session| {
                self.connections
                    .values()
                    .find(|connection| session.active_device_id == Some(connection.device_id))
            })
            .map(|connection| connection.client);
        if listening == self.listening {
            return;
        }
        if let Some(client) = self.listening {
            listeners(client).decrement(1.0);
        }
        if let Some(client) = listening {
            listeners(client).increment(1.0);
        }
        self.listening = listening;
    }

    fn active_online(&self) -> bool {
        self.session
            .as_ref()
            .and_then(|session| session.active_device_id)
            .is_some_and(|id| self.is_online(id))
    }

    fn is_online(&self, device_id: Id) -> bool {
        self.connections
            .values()
            .any(|connection| connection.device_id == device_id)
    }

    fn online_devices(&self) -> Vec<OnlineDevice> {
        let active = self
            .session
            .as_ref()
            .and_then(|session| session.active_device_id);
        self.connections
            .values()
            .map(|connection| OnlineDevice {
                id: connection.device_id,
                name: connection.name.clone(),
                client: connection.client,
                can_play: connection.can_play,
                active: active == Some(connection.device_id),
            })
            .collect()
    }

    fn push_session(&mut self) {
        if let Some(session) = &self.session {
            self.actions.push_back(Action::All(ServerMessage::Session {
                session: session.clone(),
            }));
        }
    }

    fn push_devices(&mut self) {
        if !matches!(self.owner, Owner::User(_)) {
            return;
        }
        let devices = self.online_devices();
        self.actions
            .push_back(Action::All(ServerMessage::Devices { devices }));
    }

    fn push_session_and_devices(&mut self) {
        self.push_session();
        self.push_devices();
    }

    async fn handle(&mut self, message: ActorMsg) {
        match message {
            ActorMsg::Connect(connection) => self.handle_connect(connection).await,
            ActorMsg::Disconnect { conn_id, ack } => {
                self.detach(conn_id, false);
                if let Some(ack) = ack {
                    self.pending_acks.push(ack);
                }
            }
            ActorMsg::Client { conn_id, message } => match message {
                ClientMessage::Queue { base_version, op } => {
                    self.handle_queue(conn_id, base_version, op).await;
                }
                ClientMessage::State {
                    position_ms,
                    playing,
                    volume,
                    track_id,
                    eternal,
                } => {
                    self.handle_state(conn_id, position_ms, playing, volume, track_id, eternal);
                }
                ClientMessage::Command { cmd } => self.handle_command(conn_id, cmd),
                ClientMessage::Transfer { to_device_id, play } => {
                    self.handle_transfer(to_device_id, play);
                }
                ClientMessage::SetMode {
                    shuffle,
                    repeat,
                    eternal,
                } => {
                    self.handle_set_mode(shuffle, repeat, eternal).await;
                }
                ClientMessage::Blocked => self.handle_blocked(conn_id),
                ClientMessage::Hello { .. } | ClientMessage::Ping { .. } => {}
            },
            ActorMsg::Bus(event) => self.handle_bus(event),
            ActorMsg::Shutdown { ack } => {
                let ids: Vec<u64> = self.connections.keys().copied().collect();
                for id in ids {
                    self.detach(id, false);
                }
                self.pending_acks.push(ack);
            }
        }
    }

    async fn handle_connect(&mut self, new: NewConnection) {
        let device = sqlx::query!(
            r#"SELECT u.role AS "role?: UserRole"
               FROM devices d LEFT JOIN users u ON u.id = d.user_id WHERE d.id = ?"#,
            new.auth_device_id
        )
        .fetch_optional(&self.db.reader)
        .await;
        let Ok(Some(device)) = device else {
            new.tx.try_send(Outbound::Logout).ok();
            return;
        };
        let conn_id = new.conn_id;
        open_sockets(new.client).increment(1.0);
        self.connections.insert(
            conn_id,
            Connection {
                conn_id: new.conn_id,
                auth_device_id: new.auth_device_id,
                device_id: new.device_id,
                name: new.name,
                client: new.client,
                can_play: new.can_play,
                role: device.role.unwrap_or(UserRole::Guest),
                tx: new.tx,
                close: new.close,
            },
        );
        let server_seq = sqlx::query_scalar!(
            r#"SELECT COALESCE(MAX(seq), 0) AS "server_seq!: i64" FROM changes"#
        )
        .fetch_one(&self.db.reader)
        .await
        .unwrap_or(0);
        let session = self.session.clone();
        let has_session = session.is_some();
        let devices = if has_session {
            self.online_devices()
        } else {
            Vec::new()
        };
        self.actions.push_back(Action::To {
            conn_id,
            message: ServerMessage::Welcome {
                server_time: now_ms(),
                session,
                devices: devices.clone(),
                server_seq,
            },
        });
        if has_session {
            self.actions.push_back(Action::Except {
                except: conn_id,
                message: ServerMessage::Devices { devices },
            });
        }
    }

    fn push_job(&mut self, user_id: Id, message: ServerMessage) {
        if matches!(self.owner, Owner::User(owner) if owner == user_id) {
            self.actions.push_back(Action::All(message));
        } else {
            self.actions.push_back(Action::Admins(message));
        }
    }

    fn handle_bus(&mut self, event: Event) {
        match event {
            Event::Changed { seq, user_id } => {
                let applies = match user_id {
                    None => true,
                    Some(user_id) => matches!(self.owner, Owner::User(owner) if owner == user_id),
                };
                if applies {
                    self.actions
                        .push_back(Action::All(ServerMessage::Changed { seq }));
                }
            }
            Event::Job { user_id, job } => self.push_job(user_id, ServerMessage::Job { job: *job }),
            Event::JobRemoved { user_id, id } => {
                self.push_job(user_id, ServerMessage::JobRemoved { id });
            }
            Event::Scan { status } => {
                if self.session.is_some() {
                    self.actions
                        .push_back(Action::Admins(ServerMessage::Scan { status }));
                }
            }
            Event::DeviceRevoked { device_id } => {
                let ids: Vec<u64> = self
                    .connections
                    .values()
                    .filter(|connection| connection.auth_device_id == device_id)
                    .map(|connection| connection.conn_id)
                    .collect();
                for id in ids {
                    self.detach(id, true);
                }
            }
            Event::RoleChanged { user_id, role } => {
                if self.owner == Owner::User(user_id) {
                    for connection in self.connections.values_mut() {
                        connection.role = role;
                    }
                }
            }
            Event::GuestPinRevoked { pin_id } => {
                if self.owner == Owner::Guest(pin_id) {
                    let ids: Vec<u64> = self.connections.keys().copied().collect();
                    for id in ids {
                        self.detach(id, true);
                    }
                }
            }
        }
    }

    async fn handle_queue(
        &mut self,
        conn_id: u64,
        base_version: i64,
        op: mukke_api::realtime::QueueOp,
    ) {
        let Some(connection) = self.connections.get(&conn_id) else {
            return;
        };
        let sender_device = connection.device_id;
        let can_play = connection.can_play;
        let Some(session) = self.session.as_ref() else {
            return;
        };
        if base_version != session.version {
            let session = session.clone();
            self.actions.push_back(Action::To {
                conn_id,
                message: ServerMessage::Conflict { session },
            });
            return;
        }
        let activated = can_play && !self.active_online();
        let now = now_ms();
        let is_clear = matches!(&op, mukke_api::realtime::QueueOp::Clear);
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let before = current_item_id(&session.queue);
        apply_op(
            &mut session.queue,
            &mut self.shuffle_original,
            op,
            session.shuffle,
        );
        let after = current_item_id(&session.queue);
        if is_clear {
            session.position_ms = 0;
            session.position_at = now;
            session.playing = false;
        } else if before != after {
            session.position_ms = 0;
            session.position_at = now;
        }
        if activated {
            session.active_device_id = Some(sender_device);
        }
        session.version += 1;
        let position_ms = session.position_ms;
        let playing = session.playing;
        self.actions.push_back(Action::All(ServerMessage::Session {
            session: session.clone(),
        }));
        if activated {
            self.actions.push_back(Action::To {
                conn_id,
                message: ServerMessage::Activate {
                    position_ms,
                    play: playing,
                },
            });
            self.push_devices();
        }
        self.persist_now(true).await;
    }

    fn handle_state(
        &mut self,
        conn_id: u64,
        position_ms: i64,
        playing: bool,
        volume: f64,
        track_id: Option<Id>,
        eternal: EternalMode,
    ) {
        let Some(connection) = self.connections.get(&conn_id) else {
            return;
        };
        let sender_device = connection.device_id;
        let now = now_ms();
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if session.active_device_id != Some(sender_device) {
            return;
        }
        self.handover = None;
        session.position_ms = position_ms.max(0);
        session.position_at = now;
        session.playing = playing;
        if volume.is_finite() {
            session.volume = volume.clamp(0.0, 1.0);
        }
        session.eternal = eternal;
        if let Some(track_id) = track_id
            && let Ok(index) = usize::try_from(session.queue.index)
            && session
                .queue
                .items
                .get(index)
                .is_some_and(|item| item.track_id != track_id)
            && let Some(position) = session
                .queue
                .items
                .iter()
                .enumerate()
                .skip(index)
                .find(|(_, item)| item.track_id == track_id)
                .map(|(position, _)| position)
                .or_else(|| {
                    session
                        .queue
                        .items
                        .iter()
                        .position(|item| item.track_id == track_id)
                })
        {
            session.queue.index = i64::try_from(position).unwrap_or(0);
        }
        session.version += 1;
        let session = session.clone();
        self.actions
            .push_back(Action::All(ServerMessage::Session { session }));
        self.schedule_persist();
    }

    fn handle_command(&mut self, conn_id: u64, cmd: TransportCommand) {
        let Some(connection) = self.connections.get(&conn_id) else {
            return;
        };
        let sender_device = connection.device_id;
        let can_play = connection.can_play;
        if self.active_online() {
            if let Some(active) = self
                .session
                .as_ref()
                .and_then(|session| session.active_device_id)
            {
                self.actions.push_back(Action::Device {
                    device_id: active,
                    message: ServerMessage::Command { cmd },
                });
            }
            return;
        }
        if !can_play || !matches!(&cmd, TransportCommand::Play) {
            return;
        }
        let now = now_ms();
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let position_ms = position_now(session, now);
        session.active_device_id = Some(sender_device);
        session.position_ms = position_ms;
        session.position_at = now;
        session.playing = true;
        session.version += 1;
        self.actions.push_back(Action::To {
            conn_id,
            message: ServerMessage::Activate {
                position_ms,
                play: true,
            },
        });
        self.push_session_and_devices();
        self.schedule_persist();
    }

    fn handle_transfer(&mut self, to_device_id: Id, play: bool) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        if !self
            .connections
            .values()
            .any(|connection| connection.device_id == to_device_id && connection.can_play)
        {
            return;
        }
        let now = now_ms();
        let position_ms = position_now(session, now);
        let previous = session.active_device_id;
        let old_active = previous.filter(|id| *id != to_device_id && self.is_online(*id));
        let from = self
            .handover
            .take()
            .map_or(old_active, |handover| handover.from)
            .filter(|id| *id != to_device_id);
        let Some(session) = self.session.as_mut() else {
            return;
        };
        session.active_device_id = Some(to_device_id);
        session.position_ms = position_ms;
        session.position_at = now;
        session.playing = play;
        session.version += 1;
        if let Some(old) = old_active {
            self.actions.push_back(Action::Device {
                device_id: old,
                message: ServerMessage::Deactivate,
            });
        }
        self.actions.push_back(Action::Device {
            device_id: to_device_id,
            message: ServerMessage::Activate { position_ms, play },
        });
        if play && previous != Some(to_device_id) {
            self.handover = Some(Handover {
                from,
                to: to_device_id,
                position_ms,
                deadline: tokio::time::Instant::now() + HANDOVER_TIMEOUT,
            });
        }
        self.push_session_and_devices();
        self.schedule_persist();
    }

    fn handle_blocked(&mut self, conn_id: u64) {
        let Some(connection) = self.connections.get(&conn_id) else {
            return;
        };
        let device_id = connection.device_id;
        if self
            .handover
            .as_ref()
            .is_some_and(|handover| handover.to == device_id)
        {
            self.revert_handover();
        } else {
            self.actions
                .push_back(Action::All(ServerMessage::Blocked { device_id }));
        }
    }

    fn revert_handover(&mut self) {
        let Some(handover) = self.handover.take() else {
            return;
        };
        let from = handover.from.filter(|id| self.is_online(*id));
        let Some(session) = self.session.as_mut() else {
            return;
        };
        session.active_device_id = from;
        session.position_ms = handover.position_ms;
        session.position_at = now_ms();
        session.playing = from.is_some();
        session.version += 1;
        self.actions.push_back(Action::Device {
            device_id: handover.to,
            message: ServerMessage::Deactivate,
        });
        if let Some(device_id) = from {
            self.actions.push_back(Action::Device {
                device_id,
                message: ServerMessage::Activate {
                    position_ms: handover.position_ms,
                    play: true,
                },
            });
        }
        self.actions.push_back(Action::All(ServerMessage::Blocked {
            device_id: handover.to,
        }));
        self.push_session_and_devices();
        self.schedule_persist();
    }

    async fn handle_set_mode(
        &mut self,
        shuffle: Option<bool>,
        repeat: Option<RepeatMode>,
        eternal: Option<EternalMode>,
    ) {
        let mut changed = false;
        let mut shuffle_changed = false;
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if let Some(want) = shuffle
            && want != session.shuffle
        {
            if want {
                enable_shuffle(&mut session.queue, &mut self.shuffle_original);
            } else {
                disable_shuffle(&mut session.queue, &mut self.shuffle_original);
            }
            session.shuffle = want;
            shuffle_changed = true;
            changed = true;
        }
        if let Some(mode) = repeat
            && mode != session.repeat
        {
            session.repeat = mode;
            changed = true;
        }
        if let Some(mode) = eternal
            && mode.enabled != session.eternal.enabled
        {
            session.eternal = mode;
            changed = true;
        }
        if !changed {
            return;
        }
        session.version += 1;
        let session = session.clone();
        self.actions
            .push_back(Action::All(ServerMessage::Session { session }));
        if shuffle_changed {
            self.persist_now(true).await;
        } else {
            self.schedule_persist();
        }
    }

    fn detach(&mut self, conn_id: u64, logout: bool) {
        let Some(connection) = self.connections.remove(&conn_id) else {
            return;
        };
        open_sockets(connection.client).decrement(1.0);
        if logout {
            if connection.tx.try_send(Outbound::Logout).is_err() {
                connection.close.close();
            }
        } else {
            connection.close.close();
        }
        let active_gone = self
            .session
            .as_ref()
            .is_some_and(|session| session.active_device_id == Some(connection.device_id))
            && !self.is_online(connection.device_id);
        if active_gone && self.handover.is_some() {
            self.revert_handover();
        } else if active_gone {
            let now = now_ms();
            let position_ms = self
                .session
                .as_ref()
                .map_or(0, |session| position_now(session, now));
            if let Some(session) = self.session.as_mut() {
                session.position_ms = position_ms;
                session.position_at = now;
                session.playing = false;
                session.active_device_id = None;
                session.version += 1;
            }
            self.schedule_persist();
            self.push_session();
        }
        if !self.connections.is_empty() {
            self.push_devices();
        }
        if self.connections.is_empty() && self.session.is_some() {
            self.shutdown_persist = true;
        }
    }

    fn pump(&mut self) {
        while let Some(action) = self.actions.pop_front() {
            match action {
                Action::All(message) => {
                    let frame = encode(&message);
                    let dead = self.send_to_all(|_| true, &frame);
                    for conn_id in dead {
                        self.detach(conn_id, false);
                    }
                }
                Action::Except { except, message } => {
                    let frame = encode(&message);
                    let dead = self.send_to_all(|conn_id| conn_id != except, &frame);
                    for conn_id in dead {
                        self.detach(conn_id, false);
                    }
                }
                Action::To { conn_id, message } => {
                    let frame = encode(&message);
                    let failed = self.connections.get(&conn_id).is_some_and(|connection| {
                        connection
                            .tx
                            .try_send(Outbound::Frame(frame.clone()))
                            .is_err()
                    });
                    if failed {
                        self.detach(conn_id, false);
                    }
                }
                Action::Device { device_id, message } => {
                    let frame = encode(&message);
                    let dead =
                        self.send_to_where(|connection| connection.device_id == device_id, &frame);
                    for conn_id in dead {
                        self.detach(conn_id, false);
                    }
                }
                Action::Admins(message) => {
                    let frame = encode(&message);
                    let dead =
                        self.send_to_where(|connection| connection.role == UserRole::Admin, &frame);
                    for conn_id in dead {
                        self.detach(conn_id, false);
                    }
                }
            }
        }
    }

    fn send_to_all(&self, predicate: impl Fn(u64) -> bool, frame: &Arc<str>) -> Vec<u64> {
        let mut dead = Vec::new();
        for connection in self.connections.values() {
            if predicate(connection.conn_id)
                && connection
                    .tx
                    .try_send(Outbound::Frame(frame.clone()))
                    .is_err()
            {
                dead.push(connection.conn_id);
            }
        }
        dead
    }

    fn send_to_where(&self, predicate: impl Fn(&Connection) -> bool, frame: &Arc<str>) -> Vec<u64> {
        let mut dead = Vec::new();
        for connection in self.connections.values() {
            if predicate(connection)
                && connection
                    .tx
                    .try_send(Outbound::Frame(frame.clone()))
                    .is_err()
            {
                dead.push(connection.conn_id);
            }
        }
        dead
    }
}

enum Wake {
    Message(Option<ActorMsg>),
    Tick,
}

async fn persist_task(db: Arc<Db>, user_id: Id, mut rx: mpsc::Receiver<PersistMsg>) {
    while let Some(message) = rx.recv().await {
        let now = now_ms();
        let result = {
            let mut writer = db.writer.lock().await;
            sqlx::query!(
                "INSERT INTO playback_sessions (user_id, version, state, updated_at)
                 VALUES (?, ?, ?, ?)
                 ON CONFLICT(user_id) DO UPDATE SET
                   version = excluded.version,
                   state = excluded.state,
                   updated_at = excluded.updated_at",
                user_id,
                message.version,
                message.json,
                now
            )
            .execute(&mut *writer)
            .await
        };
        if let Err(error) = result {
            tracing::warn!(%error, "failed to persist playback session");
        }
        if let Some(ack) = message.ack {
            ack.send(()).ok();
        }
    }
}
