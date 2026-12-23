use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::Id;

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SimilarityStatus {
    pub analysed: i64,
    pub total: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RadioRequest {
    pub seeds: Vec<Id>,
    #[serde(default)]
    pub exclude: Vec<Id>,
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrackIds {
    pub track_ids: Vec<Id>,
}
