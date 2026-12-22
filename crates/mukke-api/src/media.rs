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

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct EternalBeat {
    pub start: f64,
    pub duration: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct EternalAnalysis {
    pub duration: f64,
    pub tempo: f32,
    pub beats: Vec<EternalBeat>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct EternalBranch {
    pub destination: usize,
    pub distance: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EternalGraph {
    pub branches: Vec<Vec<EternalBranch>>,
    pub threshold: f32,
    pub last_branch_point: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct EternalTrack {
    pub analysis: EternalAnalysis,
    pub graph: EternalGraph,
}
