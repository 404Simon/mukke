use eternal_core::{AnalysisConfig, Audio, BranchConfig, BranchGraph, PlaybackPlanner, analyse};
use serde::Serialize;
use wasm_bindgen::prelude::*;

const ETERNAL_CORE_VERSION: &str = "1.1.0";

#[derive(Serialize)]
struct PreparedTrack {
    analysis: eternal_core::Analysis,
    graph: BranchGraph,
}

/// Analyse interleaved PCM and construct its transition graph.
#[wasm_bindgen]
pub fn prepare_track(
    samples: Vec<f32>,
    sample_rate: u32,
    channels: u16,
    threshold: Option<f32>,
    island_threshold_seconds: Option<f64>,
) -> Result<String, JsError> {
    if samples.is_empty() || sample_rate == 0 || channels == 0 {
        return Err(JsError::new("audio contains no samples"));
    }
    let audio = Audio::new(samples, sample_rate, channels);
    let analysis = analyse(&audio, &AnalysisConfig::default())
        .map_err(|error| JsError::new(&error.to_string()))?;
    let graph = BranchGraph::build(
        &analysis,
        &BranchConfig {
            threshold,
            island_threshold_seconds: island_threshold_seconds
                .or(BranchConfig::default().island_threshold_seconds),
            ..BranchConfig::default()
        },
    );
    serde_json::to_string(&PreparedTrack { analysis, graph })
        .map_err(|error| JsError::new(&error.to_string()))
}

#[wasm_bindgen]
#[must_use]
pub fn core_version() -> String {
    ETERNAL_CORE_VERSION.to_owned()
}

/// Stateful adaptive walk exposed as a compact JSON boundary.
#[wasm_bindgen]
pub struct WebPlanner {
    inner: PlaybackPlanner,
}

#[wasm_bindgen]
impl WebPlanner {
    #[wasm_bindgen(constructor)]
    pub fn new(graph_json: &str, seed: Option<u64>) -> Result<WebPlanner, JsError> {
        let graph: BranchGraph =
            serde_json::from_str(graph_json).map_err(|error| JsError::new(&error.to_string()))?;
        let inner = seed.map_or_else(
            || PlaybackPlanner::new(graph.clone()),
            |value| PlaybackPlanner::with_seed(graph.clone(), value),
        );
        Ok(Self { inner })
    }

    pub fn plan_next(&mut self) -> Result<String, JsError> {
        let probabilities = self.inner.next_probabilities();
        let step = self
            .inner
            .next_step()
            .ok_or_else(|| JsError::new("the playback graph contains no beats"))?;
        let probability = probabilities
            .iter()
            .find(|choice| {
                choice.destination == step.beat
                    && choice.is_sequential == step.jumped_from.is_none()
            })
            .map_or(1.0, |choice| choice.probability);
        serde_json::to_string(&(step.beat, step.jumped_from, probability))
            .map_err(|error| JsError::new(&error.to_string()))
    }

    #[must_use]
    pub fn continue_from(&mut self, beat: usize) -> bool {
        self.inner.continue_from(beat)
    }

    pub fn probabilities(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.inner.next_probabilities())
            .map_err(|error| JsError::new(&error.to_string()))
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
mod tests {
    use super::*;

    fn beat_audio(seconds: f64) -> Vec<f32> {
        let rate = 44_100_u32;
        let frames = (seconds * f64::from(rate)) as usize;
        let mut samples = Vec::with_capacity(frames * 2);
        for frame in 0..frames {
            let phase = (frame as f32 / rate as f32) % 0.5;
            let envelope = (-phase * 18.0).exp();
            let sample = (std::f32::consts::TAU * 440.0 * phase).sin() * envelope * 0.25;
            samples.extend_from_slice(&[sample, sample]);
        }
        samples
    }

    #[test]
    fn exposes_the_published_core_version() {
        assert_eq!(core_version(), "1.1.0");
    }

    #[test]
    fn prepares_and_plans_a_walk() {
        let samples = beat_audio(6.0);
        let prepared = prepare_track(samples, 44_100, 2, None, None).expect("prepares");
        let value: serde_json::Value = serde_json::from_str(&prepared).expect("json");
        assert!(
            value["analysis"]["beats"]
                .as_array()
                .is_some_and(|beats| beats.len() > 4)
        );
        let graph = serde_json::to_string(&value["graph"]).expect("graph json");
        let mut planner = WebPlanner::new(&graph, Some(42)).expect("planner");
        assert!(planner.continue_from(0));
        let step = planner.plan_next().expect("step");
        let parsed: serde_json::Value = serde_json::from_str(&step).expect("step json");
        assert!(parsed[0].as_u64().is_some());
        assert!(planner.probabilities().is_ok());
    }
}
