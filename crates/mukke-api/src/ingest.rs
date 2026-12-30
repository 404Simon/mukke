use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(rename_all = "lowercase"))]
pub enum IngestKind {
    Song,
    Album,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InLibrary {
    pub track_id: Option<Id>,
    pub album_id: Option<Id>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IngestSearchResult {
    pub kind: IngestKind,
    pub source_id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub year: Option<i64>,
    pub duration_ms: Option<i64>,
    pub track_count: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub in_library: Option<InLibrary>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IngestAlbumTrack {
    pub source_id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub duration_ms: Option<i64>,
    pub track_number: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum IngestSource {
    #[serde(rename_all = "camelCase")]
    Ytmusic {
        kind: IngestKind,
        source_id: String,
        /// The source ids of the album tracks to import, all when absent
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tracks: Option<Vec<String>>,
    },
    Url {
        url: String,
    },
    Upload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(rename_all = "lowercase"))]
pub enum IngestStatus {
    Queued,
    Running,
    Done,
    Failed,
    Duplicate,
    Cancelled,
}

impl IngestStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Duplicate => "duplicate",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(rename_all = "lowercase"))]
pub enum IngestStage {
    Resolve,
    Download,
    Match,
    Tag,
    Lyrics,
    Replaygain,
    Dedup,
    Import,
}

impl IngestStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resolve => "resolve",
            Self::Download => "download",
            Self::Match => "match",
            Self::Tag => "tag",
            Self::Lyrics => "lyrics",
            Self::Replaygain => "replaygain",
            Self::Dedup => "dedup",
            Self::Import => "import",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IngestJobItem {
    pub id: Id,
    pub title: String,
    pub status: IngestStatus,
    pub track_id: Option<Id>,
    pub duplicate_of: Option<Id>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IngestJob {
    pub id: Id,
    pub source: IngestSource,
    pub title: String,
    pub status: IngestStatus,
    pub stage: Option<IngestStage>,
    pub progress: f64,
    pub error: Option<String>,
    pub playlist_id: Option<Id>,
    pub items: Vec<IngestJobItem>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateIngestJob {
    pub source: IngestSource,
    pub playlist_id: Option<Id>,
    pub force: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RetryIngestJob {
    pub force: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IngestJobsPage {
    pub items: Vec<IngestJob>,
    pub next_cursor: Option<String>,
}
