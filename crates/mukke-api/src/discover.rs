use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::Id;

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: Id,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub year: Option<i64>,
    pub duration_ms: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub because: Id,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Suggestions {
    pub items: Vec<Suggestion>,
    pub refreshed_at: Option<i64>,
    pub working: bool,
}
