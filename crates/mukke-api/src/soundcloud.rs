use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SoundcloudFailure {
    pub title: String,
    pub url: String,
    pub error: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SoundcloudSync {
    pub profile: Option<String>,
    pub synced_at: Option<i64>,
    pub error: Option<String>,
    pub imported: i64,
    pub waiting: i64,
    pub failed: Vec<SoundcloudFailure>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConnectSoundcloud {
    pub profile: String,
}
