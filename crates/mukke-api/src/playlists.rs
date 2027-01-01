use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;

use crate::Id;

#[expect(clippy::option_option)]
fn given_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlaylist {
    pub id: Option<Id>,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePlaylist {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddPlaylistItems {
    pub track_ids: Vec<Id>,
    #[serde(default, deserialize_with = "given_option")]
    #[schema(value_type = Option<Id>)]
    pub after_item_id: Option<Option<Id>>,
    pub item_ids: Option<Vec<Id>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MovePlaylistItems {
    pub item_ids: Vec<Id>,
    #[serde(default, deserialize_with = "given_option")]
    #[schema(value_type = Option<Id>)]
    pub after_item_id: Option<Option<Id>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RemovePlaylistItems {
    pub item_ids: Vec<Id>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayReport {
    pub track_id: Id,
    pub started_at: i64,
    pub played_ms: i64,
    pub completed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: Id,
    pub track_id: Id,
    pub started_at: i64,
    pub played_ms: i64,
    pub completed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    pub items: Vec<HistoryItem>,
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TopStat {
    pub id: Id,
    pub plays: i64,
    pub played_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum TopKind {
    Track,
    Album,
    Artist,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum StatsRange {
    #[serde(rename = "7d")]
    Days7,
    #[serde(rename = "30d")]
    Days30,
    #[serde(rename = "365d")]
    Days365,
    #[serde(rename = "all")]
    All,
}
