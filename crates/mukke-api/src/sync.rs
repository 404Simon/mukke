use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::entities::{Album, Artist, Like, Playlist, PlaylistItem, Track};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ChangeEntity {
    Artist,
    Album,
    Track,
    Playlist,
    PlaylistItem,
    Like,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ChangeOp {
    Upsert,
    Delete,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(untagged)]
#[expect(clippy::large_enum_variant)]
pub enum ChangeData {
    Artist(Artist),
    Album(Album),
    Track(Track),
    Playlist(Playlist),
    PlaylistItem(PlaylistItem),
    Like(Like),
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub seq: i64,
    pub entity: ChangeEntity,
    pub op: ChangeOp,
    pub id: String,
    pub data: Option<ChangeData>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncResponse {
    pub reset: bool,
    pub changes: Vec<Change>,
    pub next_since: i64,
    pub has_more: bool,
    pub server_seq: i64,
}
