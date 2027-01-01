use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use mukke_api::Id;
use mukke_api::catalog::Lyrics;
use mukke_api::entities::{LikeKind, User, UserRole};
use mukke_api::ingest::IngestJob;
use mukke_api::library::ScanStatus;
use mukke_api::media::EternalTrack;
use mukke_api::realtime::{OnlineDevice, Queue, QueueOp, RepeatMode};
use semver::Version;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::library::LibraryData;

pub fn version() -> Version {
    env!("CARGO_PKG_VERSION")
        .parse()
        .expect("cargo checks the version")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Control {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    SeekTo(i64),
    SeekBy(i64),
    SetVolume(f64),
    ChangeVolume(f64),
    SetShuffle(bool),
    SetRepeat(RepeatMode),
    SetEternal(bool),
    PlayTracks {
        track_ids: Vec<Id>,
        start: Option<usize>,
        label: Option<String>,
        shuffle: bool,
    },
    Queue(QueueOp),
    Transfer(Id),
    Preview(Option<Id>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Credentials {
    Password { username: String, password: String },
    Guest { pin: String },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Request {
    Hello {
        version: Version,
        program: PathBuf,
    },
    Subscribe,
    Status,
    Library,
    Control(Control),
    Login {
        server: String,
        headers: HashMap<String, String>,
        credentials: Credentials,
    },
    Logout,
    Api {
        method: Method,
        path: String,
        body: Option<Value>,
    },
    Upload {
        path: PathBuf,
        playlist_id: Option<Id>,
    },
    Artwork {
        id: Id,
        size: u32,
    },
    Picture(String),
    Waveform(Id),
    Lyrics(Id),
    EternalMap(Id),
    SetLiked {
        kind: LikeKind,
        ids: Vec<Id>,
        liked: bool,
    },
    SetPinned {
        pin: Pin,
        pinned: bool,
    },
    ClearDownloads,
    Settings(Settings),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pin {
    Track(Id),
    Album(Id),
    Playlist(Id),
    Liked,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReplayGainMode {
    #[default]
    Auto,
    Track,
    Album,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyProfile {
    #[default]
    Standard,
    Vim,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeySettings {
    pub profile: KeyProfile,
    pub changes: BTreeMap<KeyProfile, BTreeMap<String, Vec<String>>>,
}

pub const MAX_CROSSFADE_SECONDS: f32 = 12.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub replay_gain: ReplayGainMode,
    pub crossfade_seconds: f32,
    pub eternal_threshold: Option<f32>,
    pub autoplay: bool,
    pub device_name: String,
    pub cache_megabytes: u64,
    pub sidebar_width: f32,
    pub sidebar_collapsed: bool,
    pub ingest_playlist: Option<Id>,
    pub keys: KeySettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            replay_gain: ReplayGainMode::Auto,
            crossfade_seconds: 0.0,
            eternal_threshold: None,
            autoplay: true,
            device_name: "Desktop".to_owned(),
            cache_megabytes: 2048,
            sidebar_width: 264.0,
            sidebar_collapsed: false,
            ingest_playlist: None,
            keys: KeySettings::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub server: String,
    pub user: AccountUser,
}

impl Account {
    pub fn is_same(&self, other: &Self) -> bool {
        self.server == other.server && self.user.id == other.user.id
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountUser {
    pub id: Id,
    pub name: String,
    pub guest: bool,
    #[serde(default)]
    pub admin: bool,
}

impl From<User> for AccountUser {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            name: user.username,
            guest: user.role == UserRole::Guest,
            admin: user.role == UserRole::Admin,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EternalStatus {
    #[default]
    Off,
    Loading,
    Ready,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beat {
    pub index: usize,
    pub jumped_from: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Playback {
    pub track_id: Option<Id>,
    pub playing: bool,
    pub buffering: bool,
    pub position_ms: i64,
    pub position_at: i64,
    pub duration_ms: i64,
    pub volume: f64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub eternal: EternalStatus,
    pub devices: Vec<OnlineDevice>,
    pub active_device: Option<Id>,
    pub own_device: Id,
    pub preview: Option<Id>,
}

impl Playback {
    pub fn position_at(&self, now: i64) -> i64 {
        let elapsed = if self.playing && !self.buffering {
            (now - self.position_at).max(0)
        } else {
            0
        };
        let position = self.position_ms + elapsed;
        if self.duration_ms > 0 {
            position.min(self.duration_ms)
        } else {
            position
        }
    }

    pub fn remote_device(&self) -> Option<&OnlineDevice> {
        let active = self.active_device.filter(|id| *id != self.own_device)?;
        self.devices.iter().find(|device| device.id == active)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Downloads {
    pub pins: Vec<Pin>,
    pub ready: Vec<Id>,
    pub wanted: usize,
    pub bytes: u64,
    pub problem: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connection {
    pub online: bool,
    pub syncing: bool,
    pub first_sync: Option<u8>,
    pub similar: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Event {
    Account(Option<Account>),
    Connection(Connection),
    Settings(Settings),
    Library(Arc<LibraryData>),
    Queue(Queue),
    Playback(Playback),
    Beat(Beat),
    Downloads(Downloads),
    Job(IngestJob),
    JobRemoved(Id),
    Upload { path: PathBuf, progress: f32 },
    Scan(ScanStatus),
    Message(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Status {
    pub account: Option<Account>,
    pub connection: Connection,
    pub playback: Playback,
    pub queue: Queue,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub liked: bool,
    pub artwork: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Response {
    Done,
    Status(Box<Status>),
    Library(Arc<LibraryData>),
    Value(Value),
    File(PathBuf),
    Waveform(Vec<u8>),
    Lyrics(Lyrics),
    EternalMap(EternalTrack),
}

impl Response {
    pub fn into_value<T: DeserializeOwned>(self) -> anyhow::Result<T> {
        let Self::Value(value) = self else {
            anyhow::bail!("unexpected answer from the daemon");
        };
        Ok(serde_json::from_value(value)?)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope {
    pub id: u64,
    pub request: Request,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Frame {
    Reply {
        id: u64,
        result: Result<Response, String>,
    },
    Event(Event),
}
