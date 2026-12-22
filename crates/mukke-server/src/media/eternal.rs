use std::path::{Path, PathBuf};
use std::sync::Arc;

use eternal_core::{AnalysisConfig, BranchConfig, BranchGraph, analyse, decode};
use mukke_api::Id;
use mukke_api::media::{EternalAnalysis, EternalBeat, EternalBranch, EternalGraph, EternalTrack};

use crate::error::ApiError;
use crate::media::MediaManager;

pub(crate) const MAX_DURATION_MS: i64 = 15 * 60 * 1000;

pub(crate) fn cache_name(hash: &str, core_version: &str, threshold: Option<f32>) -> String {
    let threshold = threshold.map_or_else(|| "auto".to_owned(), |value| value.to_string());
    format!("{hash}-{core_version}-{threshold}")
}

pub(crate) async fn ensure_cached(
    manager: &MediaManager,
    input: PathBuf,
    output: &Path,
    threshold: Option<f32>,
) -> Result<(), ApiError> {
    if tokio::fs::try_exists(output).await? {
        return Ok(());
    }
    let _permit = Arc::clone(&manager.analysis_limit)
        .acquire_owned()
        .await
        .map_err(|error| ApiError::internal(format!("analysis limit: {error}")))?;
    if tokio::fs::try_exists(output).await? {
        return Ok(());
    }
    let track = tokio::task::spawn_blocking(move || prepare(&input, threshold))
        .await
        .map_err(|error| ApiError::internal(format!("analysis task: {error}")))??;
    let json = serde_json::to_vec(&track)
        .map_err(|error| ApiError::internal(format!("analysis json: {error}")))?;
    let temporary = output.with_extension(format!("{}.part", Id::new()));
    tokio::fs::write(&temporary, json).await?;
    tokio::fs::rename(&temporary, output).await?;
    Ok(())
}

fn prepare(input: &Path, threshold: Option<f32>) -> Result<EternalTrack, ApiError> {
    let audio =
        decode(input).map_err(|error| ApiError::internal(format!("eternal decode: {error}")))?;
    let analysis = analyse(&audio, &AnalysisConfig::default())
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let config = BranchConfig {
        threshold,
        ..BranchConfig::default()
    };
    let graph = BranchGraph::build(&analysis, &config);
    Ok(EternalTrack {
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
    })
}
