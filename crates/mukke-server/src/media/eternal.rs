use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use auto_dj::Profile;
use eternal_core::{AnalysisConfig, BranchConfig, BranchGraph, analyse, decode};
use mukke_api::Id;
use mukke_api::media::{EternalAnalysis, EternalBeat, EternalBranch, EternalGraph, EternalTrack};
use serde::Serialize;
use tokio::sync::broadcast::error::RecvError;

use crate::app::AppState;
use crate::bus::Event;
use crate::error::ApiError;
use crate::media::{MediaManager, file};
use crate::ops::eternal_core_version;

pub(crate) const MAX_DURATION_MS: i64 = 15 * 60 * 1000;

pub(crate) struct Analysis {
    pub name: String,
    pub eternal: PathBuf,
    pub mix: PathBuf,
    threshold: Option<f32>,
}

impl Analysis {
    pub(crate) fn new(manager: &MediaManager, hash: &str, threshold: Option<f32>) -> Self {
        let version = eternal_core_version();
        let level = threshold.map_or_else(|| "auto".to_owned(), |value| value.to_string());
        let name = format!("{hash}-{version}-{level}");
        Self {
            eternal: manager.eternal_cache.join(&name),
            mix: manager
                .mix_cache
                .join(format!("{hash}-{version}-{}", auto_dj::VERSION)),
            name,
            threshold,
        }
    }

    pub(crate) async fn ensure(
        &self,
        manager: &MediaManager,
        input: &Path,
        wanted: &Path,
    ) -> Result<(), ApiError> {
        if tokio::fs::try_exists(wanted).await? {
            return Ok(());
        }
        let _permit = Arc::clone(&manager.analysis_limit)
            .acquire_owned()
            .await
            .map_err(|error| ApiError::internal(format!("analysis limit: {error}")))?;
        if tokio::fs::try_exists(wanted).await? {
            return Ok(());
        }
        let (input, threshold) = (input.to_owned(), self.threshold);
        let (track, profile) = tokio::task::spawn_blocking(move || prepare(&input, threshold))
            .await
            .map_err(|error| ApiError::internal(format!("analysis task: {error}")))??;
        write_json(&self.eternal, &track).await?;
        write_json(&self.mix, &profile).await
    }

    async fn is_complete(&self) -> bool {
        for path in [&self.eternal, &self.mix] {
            if !tokio::fs::try_exists(path).await.unwrap_or(false) {
                return false;
            }
        }
        true
    }
}

async fn write_json(output: &Path, value: &impl Serialize) -> Result<(), ApiError> {
    let json = serde_json::to_vec(value)
        .map_err(|error| ApiError::internal(format!("analysis json: {error}")))?;
    let temporary = output.with_extension(format!("{}.part", Id::new()));
    tokio::fs::write(&temporary, json).await?;
    tokio::fs::rename(&temporary, output).await?;
    Ok(())
}

pub(crate) async fn analyse_library(state: AppState, manager: Arc<MediaManager>) {
    let mut events = state.bus.subscribe();
    let mut attempted = HashSet::new();
    loop {
        events = events.resubscribe();
        while let Some((input, analysis)) = next_missing(&state, &manager, &attempted).await {
            for wanted in [&analysis.eternal, &analysis.mix] {
                if let Err(error) = analysis.ensure(&manager, &input, wanted).await {
                    tracing::warn!(path = %input.display(), %error, "track analysis failed");
                    break;
                }
            }
            attempted.insert(analysis.name);
        }
        loop {
            match events.recv().await {
                Ok(Event::Changed { user_id: None, .. }) | Err(RecvError::Lagged(_)) => break,
                Ok(_) => {}
                Err(RecvError::Closed) => return,
            }
        }
    }
}

async fn next_missing(
    state: &AppState,
    manager: &MediaManager,
    attempted: &HashSet<String>,
) -> Option<(PathBuf, Analysis)> {
    let tracks = sqlx::query!(
        r#"SELECT path AS "path!: String", content_hash AS "content_hash!: Vec<u8>"
           FROM tracks WHERE duration_ms <= ? ORDER BY added_at DESC"#,
        MAX_DURATION_MS
    )
    .fetch_all(&state.db.reader)
    .await
    .inspect_err(|error| tracing::warn!(%error, "listing tracks to analyse failed"))
    .ok()?;
    for track in tracks {
        let analysis = Analysis::new(manager, &file::hex(&track.content_hash), None);
        if !attempted.contains(&analysis.name) && !analysis.is_complete().await {
            return Some((state.paths.music.join(&track.path), analysis));
        }
    }
    None
}

fn prepare(input: &Path, threshold: Option<f32>) -> Result<(EternalTrack, Profile), ApiError> {
    let audio =
        decode(input).map_err(|error| ApiError::internal(format!("eternal decode: {error}")))?;
    let analysis = analyse(&audio, &AnalysisConfig::default())
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let config = BranchConfig {
        threshold,
        ..BranchConfig::default()
    };
    let graph = BranchGraph::build(&analysis, &config);
    let profile = Profile::new(&audio, &analysis, &graph);
    let track = EternalTrack {
        analysis: EternalAnalysis {
            duration: analysis.duration,
            tempo: analysis.tempo,
            beats: analysis
                .beats
                .iter()
                .map(|beat| EternalBeat {
                    start: beat.start,
                    duration: beat.duration,
                })
                .collect(),
        },
        graph: EternalGraph {
            branches: graph
                .branches
                .into_iter()
                .map(|branches| {
                    branches
                        .into_iter()
                        .map(|branch| EternalBranch {
                            destination: branch.destination,
                            distance: branch.distance,
                        })
                        .collect()
                })
                .collect(),
            threshold: graph.threshold,
            last_branch_point: graph.last_branch_point,
        },
    };
    Ok((track, profile))
}
