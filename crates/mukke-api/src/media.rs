use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum TranscodeProfile {
    #[serde(rename = "opus-64")]
    Opus64,
    #[serde(rename = "opus-128")]
    Opus128,
    #[serde(rename = "opus-192")]
    Opus192,
}
