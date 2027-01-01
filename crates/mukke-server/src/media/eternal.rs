use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eternal_core::{AnalysisConfig, Audio, BranchConfig, BranchGraph, analyse};
use mukke_api::Id;
use mukke_api::media::{EternalAnalysis, EternalBeat, EternalBranch, EternalGraph, EternalTrack};
use tokio::sync::broadcast::error::RecvError;

use crate::app::AppState;
use crate::bus::Event;
use crate::error::ApiError;
use crate::library::hash::hex;
use crate::media::{MediaManager, pcm};
use crate::ops::eternal_core_version;

pub(crate) const MAX_DURATION_MS: i64 = pcm::MAX_SECONDS as i64 * 1000;
const SAMPLE_RATE: u32 = 48_000;

pub(crate) fn cache_name(hash: &str, core_version: &str, threshold: Option<f32>) -> String {
    let threshold = threshold.map_or_else(|| "auto".to_owned(), |value| value.to_string());
    format!("{hash}-{core_version}-{threshold}")
}

pub(crate) async fn ensure_cached(
    manager: &MediaManager,
    input: &Path,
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
    let pcm = pcm::decode_mono(input, SAMPLE_RATE)
        .await
        .map_err(|error| ApiError::internal(format!("eternal decode: {error:#}")))?;
    let track = tokio::task::spawn_blocking(move || prepare(&pcm, threshold))
        .await
        .map_err(|error| ApiError::internal(format!("analysis task: {error}")))??;
    let json = serde_json::to_vec(&track)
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
        while let Some((input, name)) = next_missing(&state, &manager, &attempted).await {
            let output = manager.eternal_cache.join(&name);
            if let Err(error) = ensure_cached(&manager, &input, &output, None).await {
                tracing::warn!(path = %input.display(), %error, "eternal analysis failed");
            }
            attempted.insert(name);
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
) -> Option<(PathBuf, String)> {
    let tracks = sqlx::query!(
        r#"SELECT path AS "path!: String", content_hash AS "content_hash!: Vec<u8>"
           FROM tracks WHERE duration_ms <= ? ORDER BY added_at DESC"#,
        MAX_DURATION_MS
    )
    .fetch_all(&state.db.reader)
    .await
    .inspect_err(|error| tracing::warn!(%error, "listing tracks to analyse failed"))
    .ok()?;
    let version = eternal_core_version();
    for track in tracks {
        let name = cache_name(&hex(&track.content_hash), &version, None);
        if attempted.contains(&name) {
            continue;
        }
        if !tokio::fs::try_exists(manager.eternal_cache.join(&name))
            .await
            .unwrap_or(false)
        {
            return Some((state.paths.music.join(&track.path), name));
        }
    }
    None
}

fn prepare(pcm: &[u8], threshold: Option<f32>) -> Result<EternalTrack, ApiError> {
    let (samples, _) = pcm.as_chunks::<2>();
    let samples: Arc<[f32]> = samples
        .iter()
        .map(|bytes| f32::from(i16::from_le_bytes(*bytes)) / f32::from(i16::MAX))
        .collect();
    let audio = Audio::new(samples, SAMPLE_RATE, 1);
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
