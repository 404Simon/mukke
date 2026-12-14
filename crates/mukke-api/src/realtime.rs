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
#[serde(tag = "c", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TransportCommand {
    Play,
    Pause,
    Next,
    Previous,
    Seek { position_ms: i64 },
    SetVolume { volume: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EnqueueMode {
    Next,
    Last,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum QueueOp {
    PlayQueue {
        track_ids: Vec<Id>,
        index: i64,
        context_label: Option<String>,
    },
    Enqueue {
        track_ids: Vec<Id>,
        mode: EnqueueMode,
    },
    RemoveFromQueue {
        item_ids: Vec<Id>,
    },
    MoveQueueItem {
        item_id: Id,
        to_index: i64,
    },
    Jump {
        index: i64,
    },
    Clear,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "t", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ClientMessage {
    Hello {
        device_id: Id,
        client: DeviceClient,
        can_play: bool,
    },
    Ping {
        id: i64,
    },
    State {
        position_ms: i64,
        playing: bool,
        volume: f64,
        track_id: Option<Id>,
        eternal: EternalMode,
    },
    Command {
        cmd: TransportCommand,
    },
    Queue {
        base_version: i64,
        op: QueueOp,
    },
    Transfer {
        to_device_id: Id,
        play: bool,
    },
    SetMode {
        shuffle: Option<bool>,
        repeat: Option<RepeatMode>,
        eternal: Option<EternalMode>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "t", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ServerMessage {
    Welcome {
        server_time: i64,
        session: Option<Session>,
        devices: Vec<OnlineDevice>,
        server_seq: i64,
    },
    Pong {
        id: i64,
        server_time: i64,
    },
    Session {
        session: Session,
    },
    Devices {
        devices: Vec<OnlineDevice>,
    },
    Command {
        cmd: TransportCommand,
    },
    Activate {
        position_ms: i64,
        play: bool,
    },
    Deactivate,
    Conflict {
        session: Session,
    },
    Changed {
        seq: i64,
    },
    Job {
        job: IngestJob,
    },
    Scan {
        status: ScanStatus,
    },
    Logout,
}
