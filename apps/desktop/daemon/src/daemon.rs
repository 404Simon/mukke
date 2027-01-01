use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use eternal_walk::Song;
use mukke_api::Id;
use mukke_api::auth::MeResponse;
use mukke_api::entities::{LikeKind, Track, User};
use mukke_api::playlists::PlayReport;
use mukke_api::realtime::{
    ClientMessage, EnqueueMode, EternalJump, EternalMode, QueueOp, RepeatMode, ServerMessage,
    Session, TransportCommand,
};
use mukke_api::similar::{RadioRequest, SimilarityStatus, TrackIds};
use mukke_desktop_core::library::{Library, LibraryData};
use mukke_desktop_core::protocol::{
    Account, Beat, Connection, Control, Downloads, EternalStatus, Event, Method, Pin, Playback,
    Request, Response, Settings, Status, version,
};
use semver::Version;
use serde_json::json;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::watch;
use tokio::task::spawn_local;
use tokio::time::sleep;

use crate::api::{self, Api, Login};
use crate::audio::{Audio, Command, Cue, Notice};
use crate::connect::{Connect, Engine};
use crate::media::Media;
use crate::mpris::Playing;
use crate::player::{Effect, Player, random_below};
use crate::server::Subscriber;
use crate::socket::{Signal, Socket};
use crate::store::Store;
use crate::sync;
use crate::time::now_ms;

const ACCOUNT: &str = "account.json";
const OWNER: &str = "owner.json";
const SETTINGS: &str = "settings.json";
const LIBRARY: &str = "library.json";
const SESSION: &str = "session.json";
const PLAYS: &str = "plays.json";
const PINS: &str = "pins.json";

const SYNC_DELAY: Duration = Duration::from_millis(300);
const TICK: Duration = Duration::from_secs(1);
const TICKS_BETWEEN_REPORTS: u32 = 10;
const DRIFT_MS: i64 = 250;
const AUTOPLAY_SEEDS: usize = 5;
const AUTOPLAY_BATCH: usize = 15;
const STATUS_ARTWORK_SIZE: u32 = 512;
const DISCONNECTED: &str = "Not connected to the server";

pub type Answer = std::result::Result<Response, String>;
pub type Reply = Box<dyn FnOnce(Answer)>;
type Inputs = UnboundedSender<Input>;

pub enum Input {
    Request {
        request: Request,
        reply: Reply,
    },
    Subscribe(Subscriber),
    Control(Control),
    Notice(Notice),
    PreviewNotice(Notice),
    Socket(Signal),
    LoggedIn {
        login: Login,
        reply: Reply,
    },
    LoggedOut,
    Forget(Reply),
    Me(User),
    FirstSync(u8),
    Uploading {
        path: PathBuf,
        progress: f32,
    },
    SyncNow,
    Synced(api::Result<Option<LibraryData>>, Vec<PlayReport>, usize),
    Similar(bool),
    Eternal {
        key: Id,
        song: Option<Arc<Song>>,
    },
    Radio {
        after: Id,
        track_ids: Vec<Id>,
    },
    Kept {
        track: Id,
        result: api::Result<()>,
    },
    LikeFailed {
        kind: LikeKind,
        ids: Vec<Id>,
        liked: bool,
    },
    Quit {
        successor: Option<PathBuf>,
    },
}

#[derive(PartialEq)]
struct EngineSignature {
    track: Option<Id>,
    index: i64,
    playing: bool,
    buffering: bool,
    volume: u64,
    eternal: bool,
}

pub struct Daemon {
    inputs: Inputs,
    store: Store,
    api: Arc<Api>,
    media: Arc<Media>,
    library: Arc<Library>,
    settings: Settings,
    player: Player<Audio>,
    connect: Connect,
    socket: Option<Socket>,
    connection: Connection,
    sync_scheduled: bool,
    sync_again: bool,
    plays: Vec<PlayReport>,
    pins: Vec<Pin>,
    kept: HashSet<Id>,
    unkeepable: HashSet<Id>,
    keeping: bool,
    download_problem: Option<String>,
    preview_audio: Option<Audio>,
    preview: Option<(Id, Id)>,
    autoplay_after: Option<Id>,
    subscribers: Vec<Subscriber>,
    signature: Option<EngineSignature>,
    sent_queue: Vec<u8>,
    sent_playback: Option<Playback>,
    sent_downloads: Downloads,
    ticks: u32,
}

impl Daemon {
    pub fn new(data: PathBuf, cache: PathBuf) -> Result<(Self, UnboundedReceiver<Input>)> {
        let (inputs, receiver) = unbounded_channel();
        let store = Store::new(data.clone())?;
        let login: Option<Login> = store.load(ACCOUNT);
        let settings = store.load(SETTINGS).unwrap_or_else(|| Settings {
            device_name: host_name(),
            ..Settings::default()
        });
        let own_id = login.as_ref().map_or_else(Id::new, |login| login.device_id);
        let api = Arc::new(Api::new(login)?);
        let media = Media::new(
            Arc::clone(&api),
            cache.join("media"),
            data.join("media"),
            settings.cache_megabytes,
        )?;
        let library: LibraryData = store.load(LIBRARY).unwrap_or_default();
        let library = Arc::new(Library::new(Arc::new(library)));
        let mut player = Player::new(
            Audio::start(forward(&inputs, Input::Notice)),
            media.clone(),
            settings.clone(),
        );
        player.set_library(Arc::clone(&library));
        if let Some(session) = store.load::<Session>(SESSION) {
            player.load(&session, session.position_ms, session.playing);
        }
        let mut daemon = Self {
            plays: store.load(PLAYS).unwrap_or_default(),
            pins: store.load(PINS).unwrap_or_default(),
            inputs,
            store,
            api,
            media,
            library,
            settings,
            player,
            connect: Connect::new(own_id),
            socket: None,
            connection: Connection::default(),
            sync_scheduled: false,
            sync_again: false,
            kept: HashSet::new(),
            unkeepable: HashSet::new(),
            keeping: false,
            download_problem: None,
            preview_audio: None,
            preview: None,
            autoplay_after: None,
            subscribers: Vec::new(),
            signature: None,
            sent_queue: Vec::new(),
            sent_playback: None,
            sent_downloads: Downloads::default(),
            ticks: 0,
        };
        daemon.find_kept();
        daemon.open_socket();
        Ok((daemon, receiver))
    }

    pub fn inputs(&self) -> Inputs {
        self.inputs.clone()
    }

    pub async fn run(
        mut self,
        mut inputs: UnboundedReceiver<Input>,
        playing: watch::Sender<Option<Playing>>,
    ) -> Option<PathBuf> {
        let mut tick = tokio::time::interval(TICK);
        loop {
            tokio::select! {
                input = inputs.recv() => match input {
                    None => return self.quit(None),
                    Some(Input::Quit { successor }) => return self.quit(successor),
                    Some(input) => self.handle(input),
                },
                _ = tick.tick(), if self.player.state().playing || self.connect.is_remote() => {
                    self.tick();
                }
            }
            while let Ok(input) = inputs.try_recv() {
                if let Input::Quit { successor } = input {
                    return self.quit(successor);
                }
                self.handle(input);
            }
            self.settle();
            self.show_playing(&playing);
        }
    }

    fn quit(&self, successor: Option<PathBuf>) -> Option<PathBuf> {
        self.save_session(successor.is_some() && self.player.state().playing);
        successor
    }

    fn show_playing(&self, playing: &watch::Sender<Option<Playing>>) {
        let status = self.status();
        let artwork = self
            .shown_track()
            .and_then(|track| self.library.track_artwork(track));
        let unchanged = playing
            .borrow()
            .as_ref()
            .filter(|shown| shown.playback.track_id == status.playback.track_id)
            .and_then(|shown| shown.artwork.clone());
        let known = unchanged.is_some();
        playing.send_replace(Some(Playing {
            playback: status.playback,
            title: status.title,
            artist: status.artist,
            album: status.album,
            artwork: unchanged,
        }));
        if known {
            return;
        }
        if let Some(id) = artwork {
            let (media, playing) = (Arc::clone(&self.media), playing.clone());
            spawn_local(async move {
                if let Ok(path) = media.artwork(id, STATUS_ARTWORK_SIZE).await {
                    playing.send_modify(|playing| {
                        if let Some(playing) = playing {
                            playing.artwork = Some(path);
                        }
                    });
                }
            });
        }
    }

    fn handle(&mut self, input: Input) {
        match input {
            Input::Request { request, reply } => self.answer(request, reply),
            Input::Subscribe(subscriber) => self.subscribe(subscriber),
            Input::Control(control) => self.control(control),
            Input::Notice(Notice::Beat { key, beat }) => self.publish_beat(key, beat),
            Input::Notice(notice) => self.player.heard(notice),
            Input::PreviewNotice(notice) => self.preview_heard(&notice),
            Input::Socket(signal) => self.signal(signal),
            Input::LoggedIn { login, reply } => {
                self.logged_in(login);
                reply(Ok(Response::Done));
            }
            Input::LoggedOut => self.logged_out(),
            Input::Forget(reply) => {
                self.logged_out();
                self.wipe();
                reply(Ok(Response::Done));
            }
            Input::Me(user) => self.refresh_account(user),
            Input::FirstSync(percent) => {
                self.connection.first_sync = Some(percent);
                self.publish(&Event::Connection(self.connection));
            }
            Input::Uploading { path, progress } => {
                self.publish(&Event::Upload { path, progress });
            }
            Input::SyncNow => self.sync(),
            Input::Synced(result, unsent, attempted) => self.synced(result, unsent, attempted),
            Input::Similar(similar) => {
                self.connection.similar = similar;
                self.publish(&Event::Connection(self.connection));
            }
            Input::Eternal { key, song } => self.player.eternal_ready(key, song),
            Input::Radio { after, track_ids } => {
                if self.last_track() == Some(after) && !track_ids.is_empty() {
                    self.edit(QueueOp::Enqueue {
                        track_ids,
                        mode: EnqueueMode::Last,
                    });
                }
            }
            Input::Kept { track, result } => self.kept(track, result),
            Input::LikeFailed { kind, ids, liked } => {
                self.store_likes(kind, &ids, liked);
                self.say("The like could not be saved");
            }
            Input::Quit { .. } => {}
        }
    }

    fn tick(&mut self) {
        self.ticks += 1;
        if self.ticks.is_multiple_of(TICKS_BETWEEN_REPORTS) && self.player.state().playing {
            self.connect.send_state(&self.player);
            self.save_session(false);
        }
    }

    fn settle(&mut self) {
        for effect in self.player.take_effects() {
            match effect {
                Effect::Report(play) => self.report(play),
                Effect::Message(message) => self.say(&message),
                Effect::PrepareEternal { key, track } => self.prepare_eternal(key, *track),
            }
        }
        let state = self.player.state();
        let signature = EngineSignature {
            track: state.track_id(),
            index: state.queue.index,
            playing: state.playing,
            buffering: state.buffering,
            volume: state.volume.to_bits(),
            eternal: state.eternal != EternalStatus::Off,
        };
        if self.signature.as_ref() != Some(&signature) {
            self.signature = Some(signature);
            self.connect.engine_changed(&self.player);
            self.save_session(false);
        }
        self.autoplay();
        if let Some(jump) = self.connect.take_jump() {
            self.publish(&Event::Beat(Beat {
                index: jump.to,
                jumped_from: Some(jump.from),
            }));
        }
        for message in self.connect.take_outbox() {
            self.send(message);
        }
        self.publish_changes();
    }

    fn send(&self, message: ClientMessage) {
        if let Some(socket) = &self.socket {
            socket.send(message);
        }
    }

    fn control(&mut self, control: Control) {
        let is_remote = self.connect.is_remote();
        match control {
            Control::Play => self.transport(TransportCommand::Play),
            Control::Pause => self.transport(TransportCommand::Pause),
            Control::Toggle => {
                self.transport(if self.is_playing() {
                    TransportCommand::Pause
                } else {
                    TransportCommand::Play
                });
            }
            Control::Next => self.transport(TransportCommand::Next),
            Control::Previous => self.transport(TransportCommand::Previous),
            Control::SeekTo(position_ms) => self.transport(TransportCommand::Seek {
                position_ms: position_ms.max(0),
            }),
            Control::SeekBy(delta) => self.transport(TransportCommand::Seek {
                position_ms: (self.position_ms() + delta).max(0),
            }),
            Control::SetVolume(volume) => self.set_volume(volume),
            Control::ChangeVolume(delta) => self.set_volume(self.volume() + delta),
            Control::SetShuffle(on) => {
                if !is_remote {
                    self.player.set_shuffle(on);
                }
                self.connect.set_shuffle(on);
            }
            Control::SetRepeat(mode) => {
                if !is_remote {
                    self.player.set_repeat(mode);
                }
                self.connect.set_repeat(mode);
            }
            Control::SetEternal(on) => {
                if !is_remote {
                    self.player.set_eternal(on);
                }
                self.connect.set_eternal(on);
            }
            Control::PlayTracks {
                track_ids,
                start,
                label,
                shuffle,
            } => self.play_tracks(track_ids, start, label, shuffle),
            Control::Queue(op) => self.edit(op),
            Control::Transfer(device) => {
                if self.connection.online {
                    self.connect.transfer(device, &self.player);
                } else {
                    self.say(DISCONNECTED);
                }
            }
            Control::Preview(suggestion) => self.set_preview(suggestion),
        }
    }

    fn transport(&mut self, command: TransportCommand) {
        if matches!(command, TransportCommand::Play) {
            self.set_preview(None);
        }
        if self.connect.is_remote() {
            return self.connect.command(command);
        }
        let seeks = matches!(
            command,
            TransportCommand::Seek { .. } | TransportCommand::Previous
        );
        match command {
            TransportCommand::Play => self.player.resume(),
            TransportCommand::Pause => self.player.pause(),
            TransportCommand::Next => self.player.next(),
            TransportCommand::Previous => self.player.previous(),
            TransportCommand::Seek { position_ms } => self.player.seek_to(position_ms),
            TransportCommand::SetVolume { volume } => self.player.set_volume(volume),
        }
        if seeks {
            self.connect.send_state(&self.player);
            self.sent_playback = None;
        }
    }

    fn set_volume(&mut self, volume: f64) {
        if volume.is_finite() {
            self.transport(TransportCommand::SetVolume {
                volume: volume.clamp(0.0, 1.0),
            });
        }
    }

    fn play_tracks(
        &mut self,
        track_ids: Vec<Id>,
        start: Option<usize>,
        label: Option<String>,
        shuffle: bool,
    ) {
        self.set_preview(None);
        if self.connect.is_remote() {
            let index = match start {
                Some(start) => start,
                None if shuffle => random_below(track_ids.len()),
                None => 0,
            };
            self.connect.set_shuffle(shuffle);
            self.connect.queue(QueueOp::PlayQueue {
                track_ids,
                index: i64::try_from(index).unwrap_or(0),
                context_label: label,
            });
            return self.connect.command(TransportCommand::Play);
        }
        self.player.play_tracks(&track_ids, start, label, shuffle);
        self.connect.push_queue(&self.player);
    }

    fn edit(&mut self, op: QueueOp) {
        let jumps = matches!(op, QueueOp::Jump { .. });
        if self.connect.is_remote() {
            self.connect.queue(op);
            if jumps {
                self.connect.command(TransportCommand::Play);
            }
            return;
        }
        let mirrored = self.connect.is_in_sync(&self.player);
        if mirrored {
            self.connect.queue(op.clone());
        }
        self.player.edit(op);
        if !mirrored {
            self.connect.push_queue(&self.player);
        }
    }

    fn remote_session(&self) -> Option<&Session> {
        self.connect.session().filter(|_| self.connect.is_remote())
    }

    fn is_playing(&self) -> bool {
        self.remote_session()
            .map_or_else(|| self.player.state().playing, |session| session.playing)
    }

    fn volume(&self) -> f64 {
        self.remote_session()
            .map_or_else(|| self.player.state().volume, |session| session.volume)
    }

    fn position_ms(&self) -> i64 {
        if self.connect.is_remote() {
            self.connect.position_ms(now_ms())
        } else {
            self.player.position_ms()
        }
    }

    fn signal(&mut self, signal: Signal) {
        match signal {
            Signal::Up => {
                self.connection.online = true;
                self.media.set_online(true);
                self.player.retry_eternal();
                self.publish(&Event::Connection(self.connection));
                self.unkeepable.clear();
                self.sync();
                self.check_account();
                self.check_similarity();
                self.keep_next();
            }
            Signal::Down => {
                self.connection.online = false;
                self.media.set_online(false);
                self.connect.disconnected();
                self.publish(&Event::Connection(self.connection));
            }
            Signal::Unauthorized => self.logged_out(),
            Signal::Message(message) => self.receive(message),
        }
    }

    fn receive(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Changed { .. } => self.schedule_sync(),
            ServerMessage::Job { job } => self.publish(&Event::Job(job)),
            ServerMessage::JobRemoved { id } => self.publish(&Event::JobRemoved(id)),
            ServerMessage::Scan { status } => self.publish(&Event::Scan(status)),
            ServerMessage::Logout => self.logged_out(),
            ServerMessage::Blocked { device_id } => {
                let devices = self.connect.devices().iter();
                let name = devices
                    .filter(|device| device.id == device_id)
                    .map(|device| device.name.as_str())
                    .next()
                    .unwrap_or("The device");
                self.say(&format!("{name} couldn't start playing"));
            }
            message => self.connect.receive(message, &mut self.player, now_ms()),
        }
    }

    fn open_socket(&mut self) {
        if self.api.login().is_some() {
            let on_signal = forward_from(&self.inputs, Input::Socket);
            self.socket = Some(Socket::open(Arc::clone(&self.api), on_signal));
        }
    }

    fn logged_in(&mut self, login: Login) {
        let owner: Option<Account> = self.store.load(OWNER);
        if owner.is_some_and(|owner| !owner.is_same(&login.account)) {
            self.wipe();
        }
        self.store.save(OWNER, &login.account);
        self.store.save(ACCOUNT, &login);
        self.connect = Connect::new(login.device_id);
        self.api.set_login(Some(login));
        self.publish_account();
        self.open_socket();
    }

    fn check_account(&self) {
        let (api, inputs) = (Arc::clone(&self.api), self.inputs.clone());
        spawn_local(async move {
            if let Ok(me) = api.get::<MeResponse>("auth/me").await {
                inputs.send(Input::Me(me.user)).ok();
            }
        });
    }

    fn refresh_account(&mut self, user: User) {
        let Some(mut login) = self
            .api
            .login()
            .filter(|login| login.account.user.id == user.id)
        else {
            return;
        };
        let user = user.into();
        if login.account.user != user {
            login.account.user = user;
            self.store.save(ACCOUNT, &login);
            self.api.set_login(Some(login));
            self.publish_account();
        }
    }

    fn logged_out(&mut self) {
        self.socket = None;
        self.connect.disconnected();
        self.connection = Connection::default();
        self.media.set_online(false);
        self.player.pause();
        self.api.set_login(None);
        self.store.remove(ACCOUNT);
        self.publish_account();
        self.publish(&Event::Connection(self.connection));
    }

    fn wipe(&mut self) {
        self.set_preview(None);
        self.player.edit(QueueOp::Clear);
        self.player.take_effects();
        self.plays.clear();
        self.pins.clear();
        self.kept.clear();
        self.media.clear();
        self.set_library(LibraryData::default());
        for name in [OWNER, PLAYS, PINS, SESSION] {
            self.store.remove(name);
        }
    }

    fn logout(&self, reply: Reply) {
        let (api, inputs) = (Arc::clone(&self.api), self.inputs.clone());
        spawn_local(async move {
            let request = api.call(Method::Post, "auth/logout", None);
            tokio::time::timeout(Duration::from_secs(3), request)
                .await
                .ok();
            inputs.send(Input::Forget(reply)).ok();
        });
    }

    fn schedule_sync(&mut self) {
        if self.connection.syncing || self.sync_scheduled {
            self.sync_again |= self.connection.syncing;
            return;
        }
        self.sync_scheduled = true;
        let inputs = self.inputs.clone();
        spawn_local(async move {
            sleep(SYNC_DELAY).await;
            inputs.send(Input::SyncNow).ok();
        });
    }

    fn sync(&mut self) {
        self.sync_scheduled = false;
        if self.connection.syncing {
            self.sync_again = true;
            return;
        }
        self.connection.syncing = true;
        let is_first = self.library.data().since == 0;
        self.connection.first_sync = is_first.then_some(0);
        self.publish(&Event::Connection(self.connection));
        let (api, inputs) = (Arc::clone(&self.api), self.inputs.clone());
        let library = Arc::clone(self.library.data());
        let plays = self.plays.clone();
        spawn_local(async move {
            let attempted = plays.len();
            let unsent = sync::push_plays(&api, plays).await;
            let result = sync::pull(&api, &library, |percent| {
                if is_first {
                    inputs.send(Input::FirstSync(percent)).ok();
                }
            })
            .await;
            inputs.send(Input::Synced(result, unsent, attempted)).ok();
        });
    }

    fn synced(
        &mut self,
        result: api::Result<Option<LibraryData>>,
        unsent: Vec<PlayReport>,
        attempted: usize,
    ) {
        self.connection.syncing = false;
        self.connection.first_sync = None;
        self.publish(&Event::Connection(self.connection));
        if self.api.login().is_none() {
            return;
        }
        let recorded = self.plays.split_off(attempted.min(self.plays.len()));
        self.plays = unsent.into_iter().chain(recorded).collect();
        self.store.save(PLAYS, &self.plays);
        match result {
            Ok(Some(library)) => {
                self.set_library(library);
                self.connect.adopt(&mut self.player, now_ms());
            }
            Ok(None) => {}
            Err(api::Error::Unauthorized) => return self.logged_out(),
            Err(error) => tracing::warn!(%error, "sync failed"),
        }
        if std::mem::take(&mut self.sync_again) {
            self.schedule_sync();
        }
    }

    fn set_library(&mut self, library: LibraryData) {
        let library = Arc::new(library);
        self.library = Arc::new(Library::new(Arc::clone(&library)));
        self.player.set_library(Arc::clone(&self.library));
        self.publish(&Event::Library(Arc::clone(&library)));
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || store.save(LIBRARY, &library));
        self.find_kept();
        self.keep_next();
    }

    fn report(&mut self, play: PlayReport) {
        let is_guest = self
            .api
            .login()
            .is_none_or(|login| login.account.user.guest);
        if is_guest {
            return;
        }
        self.plays.push(play);
        self.store.save(PLAYS, &self.plays);
        if self.connection.online {
            self.schedule_sync();
        }
    }

    fn prepare_eternal(&self, key: Id, track: Track) {
        let (media, inputs) = (Arc::clone(&self.media), self.inputs.clone());
        let threshold = self.settings.eternal_threshold;
        spawn_local(async move {
            let song = open_song(&media, &track, threshold)
                .await
                .inspect_err(|error| tracing::warn!(%error, "no eternal mode"))
                .ok();
            inputs.send(Input::Eternal { key, song }).ok();
        });
    }

    fn last_track(&self) -> Option<Id> {
        let state = self.player.state();
        let is_last = state.index() + 1 == state.queue.items.len();
        let ends = state.repeat == RepeatMode::Off && state.eternal == EternalStatus::Off;
        state
            .track_id()
            .filter(|_| is_last && ends && state.playing && !self.connect.is_remote())
    }

    fn autoplay(&mut self) {
        let last = self
            .last_track()
            .filter(|_| self.settings.autoplay && self.connection.similar);
        if last == self.autoplay_after {
            return;
        }
        self.autoplay_after = last;
        let Some(after) = last else {
            return;
        };
        let items = self.player.state().queue.items.iter();
        let exclude: Vec<Id> = items.map(|item| item.track_id).collect();
        let older = exclude.len().saturating_sub(AUTOPLAY_SEEDS);
        let request = json!(RadioRequest {
            seeds: exclude.iter().copied().skip(older).collect(),
            exclude,
            limit: Some(AUTOPLAY_BATCH),
        });
        let (api, inputs) = (Arc::clone(&self.api), self.inputs.clone());
        spawn_local(async move {
            let found = api.call(Method::Post, "radio", Some(&request)).await;
            if let Ok(TrackIds { track_ids }) = found.and_then(parse) {
                inputs.send(Input::Radio { after, track_ids }).ok();
            }
        });
    }

    fn check_similarity(&self) {
        let (api, inputs) = (Arc::clone(&self.api), self.inputs.clone());
        spawn_local(async move {
            if let Ok(status) = api.get::<SimilarityStatus>("similarity").await {
                inputs.send(Input::Similar(status.analysed > 0)).ok();
            }
        });
    }

    fn wanted_tracks(&self) -> Vec<Id> {
        let mut seen = HashSet::new();
        self.pins
            .iter()
            .flat_map(|pin| self.library.pinned_tracks(*pin))
            .filter(|id| seen.insert(*id))
            .collect()
    }

    fn find_kept(&mut self) {
        let wanted = self.wanted_tracks();
        let tracks: Vec<&Track> = wanted
            .iter()
            .filter_map(|id| self.library.track(*id))
            .collect();
        let artworks = tracks
            .iter()
            .flat_map(|track| self.library.artworks_of(track));
        if !self.library.is_empty() {
            self.media.retain_kept(&tracks, artworks);
        }
        self.kept = tracks
            .iter()
            .filter(|track| self.media.is_kept(track))
            .map(|track| track.id)
            .collect();
    }

    fn keep_next(&mut self) {
        if self.keeping || !self.connection.online {
            return;
        }
        let next = self
            .wanted_tracks()
            .into_iter()
            .find(|id| !self.kept.contains(id) && !self.unkeepable.contains(id));
        let Some(track) = next.and_then(|id| self.library.track(id)).cloned() else {
            return;
        };
        self.keeping = true;
        let artworks = self.library.artworks_of(&track);
        let (media, inputs) = (Arc::clone(&self.media), self.inputs.clone());
        spawn_local(async move {
            let result = media.keep(&track, &artworks).await;
            inputs
                .send(Input::Kept {
                    track: track.id,
                    result,
                })
                .ok();
        });
    }

    fn kept(&mut self, track: Id, result: api::Result<()>) {
        self.keeping = false;
        match result {
            Ok(()) => {
                self.kept.insert(track);
                self.download_problem = None;
            }
            Err(api::Error::Unreachable) => {
                self.unkeepable.insert(track);
            }
            Err(error) => {
                self.unkeepable.insert(track);
                self.download_problem = Some(error.to_string());
            }
        }
        if !self.wanted_tracks().contains(&track) {
            self.find_kept();
        }
        self.keep_next();
    }

    fn set_pinned(&mut self, pin: Pin, pinned: bool) {
        self.pins.retain(|known| *known != pin);
        if pinned {
            self.pins.push(pin);
        }
        self.pins_changed();
    }

    fn pins_changed(&mut self) {
        self.store.save(PINS, &self.pins);
        self.unkeepable.clear();
        self.download_problem = None;
        self.find_kept();
        self.keep_next();
    }

    fn downloads(&self) -> Downloads {
        let mut ready: Vec<Id> = self.kept.iter().copied().collect();
        ready.sort_unstable();
        Downloads {
            pins: self.pins.clone(),
            wanted: self.wanted_tracks().len(),
            bytes: ready
                .iter()
                .filter_map(|id| self.library.track(*id))
                .map(|track| self.media.kept_bytes(track))
                .sum(),
            ready,
            problem: self.download_problem.clone(),
        }
    }

    fn set_preview(&mut self, suggestion: Option<Id>) {
        if self.preview.take().is_some()
            && let Some(audio) = &self.preview_audio
        {
            audio.set_playing(false);
            audio.send(Command::Stop);
        }
        let Some(suggestion) = suggestion else {
            return;
        };
        self.transport(TransportCommand::Pause);
        let key = Id::new();
        let audio = self
            .preview_audio
            .get_or_insert_with(|| Audio::start(forward(&self.inputs, Input::PreviewNotice)));
        audio.set_volume(self.player.state().volume);
        audio.send(Command::Load {
            cue: Cue {
                key,
                file: self.media.preview(suggestion),
                gain: 1.0,
                duration_ms: 0.0,
            },
            position_ms: 0.0,
        });
        audio.set_playing(true);
        self.preview = Some((suggestion, key));
    }

    fn preview_heard(&mut self, notice: &Notice) {
        match notice {
            Notice::Ended => self.set_preview(None),
            Notice::Failed { key, .. } if self.preview.is_some_and(|(_, own)| own == *key) => {
                self.set_preview(None);
                self.say("Couldn't play the preview");
            }
            _ => {}
        }
    }

    fn store_likes(&mut self, kind: LikeKind, ids: &[Id], liked: bool) {
        let mut data = LibraryData::clone(self.library.data());
        for id in ids {
            data.set_liked(kind, *id, liked.then(now_ms));
        }
        self.set_library(data);
    }

    fn set_liked(&mut self, kind: LikeKind, ids: Vec<Id>, liked: bool, reply: Reply) {
        if !self.connection.online {
            return reply(Err(DISCONNECTED.to_owned()));
        }
        self.store_likes(kind, &ids, liked);
        let (api, inputs) = (Arc::clone(&self.api), self.inputs.clone());
        let method = if liked { Method::Put } else { Method::Delete };
        let path = match kind {
            LikeKind::Track => "track",
            LikeKind::Album => "album",
            LikeKind::Artist => "artist",
        };
        spawn_local(async move {
            let mut failed = Vec::new();
            for id in ids {
                if let Err(error) = api.call(method, &format!("likes/{path}/{id}"), None).await {
                    tracing::warn!(%error, "like failed");
                    failed.push(id);
                }
            }
            if !failed.is_empty() {
                inputs
                    .send(Input::LikeFailed {
                        kind,
                        ids: failed,
                        liked: !liked,
                    })
                    .ok();
            }
        });
        reply(Ok(Response::Done));
    }

    fn set_settings(&mut self, settings: Settings) {
        self.settings = settings.clone();
        self.store.save(SETTINGS, &settings);
        self.media.set_limit(settings.cache_megabytes);
        self.publish(&Event::Settings(settings.clone()));
        self.player.set_settings(settings);
    }

    fn greet(&self, theirs: &Version, program: PathBuf, reply: Reply) {
        match theirs.cmp(&version()) {
            Ordering::Less => reply(Err("mukke was updated, restart the app".to_owned())),
            Ordering::Equal => reply(Ok(Response::Done)),
            Ordering::Greater => {
                self.inputs
                    .send(Input::Quit {
                        successor: Some(program),
                    })
                    .ok();
            }
        }
    }

    fn answer(&mut self, request: Request, reply: Reply) {
        match request {
            Request::Hello { version, program } => self.greet(&version, program, reply),
            Request::Subscribe => reply(Err("subscribe on a connection".to_owned())),
            Request::Status => self.answer_status(reply),
            Request::Library => {
                reply(Ok(Response::Library(Arc::clone(self.library.data()))));
            }
            Request::Control(control) => {
                self.control(control);
                reply(match self.player.take_complaint() {
                    Some(message) => Err(message),
                    None => Ok(Response::Done),
                });
            }
            Request::Login {
                server,
                headers,
                credentials,
            } => {
                let (api, inputs) = (Arc::clone(&self.api), self.inputs.clone());
                let name = self.settings.device_name.clone();
                spawn_local(async move {
                    match api.sign_in(&server, headers, credentials, name).await {
                        Ok(login) => {
                            inputs.send(Input::LoggedIn { login, reply }).ok();
                        }
                        Err(error) => reply(Err(error.to_string())),
                    }
                });
            }
            Request::Logout => self.logout(reply),
            Request::Api { method, path, body } => {
                let api = Arc::clone(&self.api);
                self.spawn(reply, async move {
                    let value = api.call(method, &path, body.as_ref()).await?;
                    Ok(Response::Value(value))
                });
            }
            Request::Upload { path, playlist_id } => {
                let api = Arc::clone(&self.api);
                let uploading = forward(&self.inputs, |(path, progress)| Input::Uploading {
                    path,
                    progress,
                });
                self.spawn(reply, async move {
                    let shown = path.clone();
                    let on_progress = move |progress| {
                        uploading.send((shown.clone(), progress)).ok();
                    };
                    let job = api.upload(&path, playlist_id, on_progress).await?;
                    Ok(Response::Value(job))
                });
            }
            Request::Artwork { id, size } => {
                let media = Arc::clone(&self.media);
                self.spawn(reply, async move {
                    Ok(Response::File(media.artwork(id, size).await?))
                });
            }
            Request::Picture(url) => {
                let media = Arc::clone(&self.media);
                self.spawn(reply, async move {
                    Ok(Response::File(media.picture(&url).await?))
                });
            }
            Request::Waveform(id) => self.with_track(id, reply, async |media, track| {
                Ok(Response::Waveform(media.waveform(&track).await?))
            }),
            Request::Lyrics(id) => self.with_track(id, reply, async |media, track| {
                let bytes = media.lyrics(&track).await?;
                Ok(Response::Lyrics(parse_bytes(&bytes)?))
            }),
            Request::EternalMap(id) => {
                let threshold = self.settings.eternal_threshold;
                self.with_track(id, reply, async move |media, track| {
                    let text = media.eternal(&track, threshold).await?;
                    Ok(Response::EternalMap(parse_bytes(text.as_bytes())?))
                });
            }
            Request::SetLiked { kind, ids, liked } => self.set_liked(kind, ids, liked, reply),
            Request::SetPinned { pin, pinned } => {
                self.set_pinned(pin, pinned);
                reply(Ok(Response::Done));
            }
            Request::ClearDownloads => {
                self.pins.clear();
                self.pins_changed();
                reply(Ok(Response::Done));
            }
            Request::Settings(settings) => {
                self.set_settings(settings);
                reply(Ok(Response::Done));
            }
        }
    }

    fn with_track<F>(&self, id: Id, reply: Reply, load: impl FnOnce(Arc<Media>, Track) -> F)
    where
        F: Future<Output = api::Result<Response>> + 'static,
    {
        match self.library.track(id) {
            Some(track) => self.spawn(reply, load(Arc::clone(&self.media), track.clone())),
            None => reply(Err("Unknown track".to_owned())),
        }
    }

    fn spawn(&self, reply: Reply, work: impl Future<Output = api::Result<Response>> + 'static) {
        let (api, inputs) = (Arc::clone(&self.api), self.inputs.clone());
        spawn_local(async move {
            let result = work.await;
            if matches!(result, Err(api::Error::Unauthorized)) && api.login().is_some() {
                inputs.send(Input::LoggedOut).ok();
            }
            reply(result.map_err(|error| error.to_string()));
        });
    }

    fn answer_status(&self, reply: Reply) {
        let artwork = self
            .shown_track()
            .and_then(|track| self.library.track_artwork(track));
        let mut status = self.status();
        let media = Arc::clone(&self.media);
        spawn_local(async move {
            if let Some(id) = artwork {
                status.artwork = media.artwork(id, STATUS_ARTWORK_SIZE).await.ok();
            }
            reply(Ok(Response::Status(Box::new(status))));
        });
    }

    fn shown_track(&self) -> Option<&Track> {
        self.library.track(self.playback().track_id?)
    }

    fn status(&self) -> Status {
        let track = self.shown_track();
        Status {
            account: self.api.login().map(|login| login.account),
            connection: self.connection,
            playback: self.playback(),
            queue: self.queue().clone(),
            title: track.map(|track| track.title.clone()),
            artist: track.map(|track| self.library.artist_names(track)),
            album: track.map(|track| self.library.album_title(track).to_owned()),
            liked: track.is_some_and(|track| self.library.is_liked(LikeKind::Track, track.id)),
            artwork: None,
        }
    }

    fn queue(&self) -> &mukke_api::realtime::Queue {
        self.remote_session()
            .map_or_else(|| &self.player.state().queue, |session| &session.queue)
    }

    fn playback(&self) -> Playback {
        let state = self.player.state();
        let remote = self.remote_session();
        let queue = self.queue();
        let track_id = usize::try_from(queue.index)
            .ok()
            .and_then(|index| queue.items.get(index))
            .map(|item| item.track_id);
        let track = track_id.and_then(|id| self.library.track(id));
        let eternal = match remote {
            Some(session) if session.eternal.enabled => EternalStatus::Ready,
            Some(_) => EternalStatus::Off,
            None => state.eternal,
        };
        Playback {
            track_id,
            playing: self.is_playing(),
            buffering: remote.is_none() && state.playing && state.buffering,
            position_ms: self.position_ms(),
            position_at: now_ms(),
            duration_ms: track.map_or(0, |track| track.duration_ms),
            volume: self.volume(),
            shuffle: remote.map_or(state.shuffle, |session| session.shuffle),
            repeat: remote.map_or(state.repeat, |session| session.repeat),
            eternal,
            devices: self.connect.devices().to_vec(),
            active_device: self
                .connect
                .session()
                .and_then(|session| session.active_device_id),
            own_device: self.connect.own_id(),
            preview: self.preview.map(|(suggestion, _)| suggestion),
        }
    }

    fn save_session(&self, playing: bool) {
        let state = self.player.state();
        self.store.save(
            SESSION,
            &Session {
                version: 0,
                active_device_id: None,
                queue: state.queue.clone(),
                position_ms: self.player.position_ms(),
                position_at: now_ms(),
                playing,
                shuffle: state.shuffle,
                repeat: state.repeat,
                eternal: EternalMode::new(state.eternal != EternalStatus::Off),
                volume: state.volume,
            },
        );
    }

    fn subscribe(&mut self, subscriber: Subscriber) {
        let account = self.api.login().map(|login| login.account);
        let events = [
            Event::Account(account),
            Event::Connection(self.connection),
            Event::Settings(self.settings.clone()),
            Event::Library(Arc::clone(self.library.data())),
            Event::Queue(self.queue().clone()),
            Event::Playback(self.playback()),
            Event::Downloads(self.downloads()),
        ];
        if events.iter().all(|event| subscriber.send(event)) {
            self.subscribers.push(subscriber);
        }
    }

    fn publish(&mut self, event: &Event) {
        self.subscribers.retain(|subscriber| subscriber.send(event));
    }

    fn publish_account(&mut self) {
        let account = self.api.login().map(|login| login.account);
        self.publish(&Event::Account(account));
    }

    fn publish_beat(&mut self, key: Id, beat: Beat) {
        if !self.player.is_current(key) {
            return;
        }
        if let Some(from) = beat.jumped_from {
            let to = beat.index;
            self.connect
                .send_jump(&self.player, Some(EternalJump { from, to }));
        }
        self.publish(&Event::Beat(beat));
    }

    fn say(&mut self, message: &str) {
        self.publish(&Event::Message(message.to_owned()));
    }

    fn publish_changes(&mut self) {
        if self.subscribers.is_empty() {
            self.sent_queue.clear();
            self.sent_playback = None;
            return;
        }
        let queue = self.queue().clone();
        let encoded = serde_json::to_vec(&queue).unwrap_or_default();
        if encoded != self.sent_queue {
            self.sent_queue = encoded;
            self.publish(&Event::Queue(queue));
        }
        let playback = self.playback();
        let sent = self.sent_playback.as_ref();
        if sent.is_none_or(|sent| playback_changed(sent, &playback)) {
            self.publish(&Event::Playback(playback.clone()));
            self.sent_playback = Some(playback);
        }
        let downloads = self.downloads();
        if downloads != self.sent_downloads {
            self.publish(&Event::Downloads(downloads.clone()));
            self.sent_downloads = downloads;
        }
    }
}

fn playback_changed(sent: &Playback, now: &Playback) -> bool {
    let comparable = |playback: &Playback| {
        json!(Playback {
            position_ms: 0,
            position_at: 0,
            ..playback.clone()
        })
    };
    let drift = sent.position_at(now.position_at) - now.position_ms;
    drift.abs() > DRIFT_MS || comparable(sent) != comparable(now)
}

async fn open_song(media: &Media, track: &Track, threshold: Option<f32>) -> api::Result<Arc<Song>> {
    let prepared = media.eternal(track, threshold).await?;
    let path = media.complete_audio(track).await?;
    tokio::task::spawn_blocking(move || Song::open(&path, &prepared))
        .await
        .map_err(|error| api::Error::Local(error.to_string()))?
        .map(Arc::new)
        .map_err(api::Error::Local)
}

fn parse<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> api::Result<T> {
    serde_json::from_value(value).map_err(|error| api::Error::Local(error.to_string()))
}

fn parse_bytes<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> api::Result<T> {
    serde_json::from_slice(bytes).map_err(|error| api::Error::Local(error.to_string()))
}

fn forward<T: Send + 'static>(inputs: &Inputs, wrap: fn(T) -> Input) -> UnboundedSender<T> {
    let (sender, mut receiver) = unbounded_channel();
    let inputs = inputs.clone();
    spawn_local(async move {
        while let Some(value) = receiver.recv().await {
            if inputs.send(wrap(value)).is_err() {
                return;
            }
        }
    });
    sender
}

fn forward_from<T>(inputs: &Inputs, wrap: fn(T) -> Input) -> impl Fn(T) + use<T> {
    let inputs = inputs.clone();
    move |value| {
        inputs.send(wrap(value)).ok();
    }
}

fn host_name() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| Settings::default().device_name)
}
