use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{Id, entities::DeviceClient, ingest::IngestJob, library::ScanStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct EternalMode {
    pub enabled: bool,
    #[serde(default)]
    pub jump: Option<EternalJump>,
}

impl EternalMode {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            jump: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct EternalJump {
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub id: Id,
    pub track_id: Id,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    pub items: Vec<QueueItem>,
    pub index: i64,
    pub context_label: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub version: i64,
    pub active_device_id: Option<Id>,
    pub queue: Queue,
    pub position_ms: i64,
    pub position_at: i64,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub eternal: EternalMode,
    #[serde(default)]
    pub auto_dj: bool,
    pub volume: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OnlineDevice {
    pub id: Id,
    pub name: String,
    pub client: DeviceClient,
    pub can_play: bool,
    pub active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "c", rename_all = "camelCase")]
pub enum TransportCommand {
    Play,
    Pause,
    Next,
    Previous,
    MixNow,
    #[serde(rename_all = "camelCase")]
    Seek {
        position_ms: i64,
    },
    SetVolume {
        volume: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EnqueueMode {
    Next,
    Last,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum QueueOp {
    #[serde(rename_all = "camelCase")]
    PlayQueue {
        track_ids: Vec<Id>,
        index: i64,
        context_label: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Enqueue {
        track_ids: Vec<Id>,
        mode: EnqueueMode,
    },
    #[serde(rename_all = "camelCase")]
    RemoveFromQueue {
        item_ids: Vec<Id>,
    },
    #[serde(rename_all = "camelCase")]
    MoveQueueItem {
        item_id: Id,
        to_index: i64,
    },
    #[serde(rename_all = "camelCase")]
    Jump {
        index: i64,
    },
    Clear,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum ClientMessage {
    #[serde(rename_all = "camelCase")]
    Hello {
        device_id: Id,
        client: DeviceClient,
        can_play: bool,
    },
    #[serde(rename_all = "camelCase")]
    Ping {
        id: i64,
    },
    #[serde(rename_all = "camelCase")]
    State {
        position_ms: i64,
        playing: bool,
        volume: f64,
        track_id: Option<Id>,
        eternal: EternalMode,
    },
    #[serde(rename_all = "camelCase")]
    Command {
        cmd: TransportCommand,
    },
    #[serde(rename_all = "camelCase")]
    Queue {
        base_version: i64,
        op: QueueOp,
    },
    #[serde(rename_all = "camelCase")]
    Transfer {
        to_device_id: Id,
        play: bool,
    },
    #[serde(rename_all = "camelCase")]
    SetMode {
        shuffle: Option<bool>,
        repeat: Option<RepeatMode>,
        eternal: Option<EternalMode>,
        auto_dj: Option<bool>,
    },
    Blocked,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum ServerMessage {
    #[serde(rename_all = "camelCase")]
    Welcome {
        server_time: i64,
        session: Option<Session>,
        devices: Vec<OnlineDevice>,
        server_seq: i64,
    },
    #[serde(rename_all = "camelCase")]
    Pong {
        id: i64,
        server_time: i64,
    },
    #[serde(rename_all = "camelCase")]
    Session {
        session: Session,
    },
    #[serde(rename_all = "camelCase")]
    Devices {
        devices: Vec<OnlineDevice>,
    },
    #[serde(rename_all = "camelCase")]
    Command {
        cmd: TransportCommand,
    },
    #[serde(rename_all = "camelCase")]
    Activate {
        position_ms: i64,
        play: bool,
    },
    Deactivate,
    #[serde(rename_all = "camelCase")]
    Blocked {
        device_id: Id,
    },
    #[serde(rename_all = "camelCase")]
    Conflict {
        session: Session,
    },
    #[serde(rename_all = "camelCase")]
    Changed {
        seq: i64,
    },
    #[serde(rename_all = "camelCase")]
    Job {
        job: IngestJob,
    },
    #[serde(rename_all = "camelCase")]
    JobRemoved {
        id: Id,
    },
    #[serde(rename_all = "camelCase")]
    Scan {
        status: ScanStatus,
    },
    Logout,
}
