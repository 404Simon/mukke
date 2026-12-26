mod mix;

use eternal_core::{BranchGraph, PlaybackPlanner};
use wasm_bindgen::prelude::*;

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
mod tests {
    use super::*;

    const GRAPH: &str = r#"{
        "branches": [[], [], [{"destination": 0, "distance": 0.1}], []],
        "threshold": 0.2,
        "last_branch_point": 2
    }"#;

    #[test]
    fn plans_a_walk_that_loops() {
        let mut planner = WebPlanner::new(GRAPH, Some(42)).expect("planner");
        assert!(planner.continue_from(0));
        assert!(!planner.continue_from(4));
        let jumps = (0..50)
            .map(|_| planner.plan_next().expect("step"))
            .filter(|step| step.starts_with("[0,2,"))
            .count();
        assert!(jumps > 0);
        assert!(planner.probabilities().is_ok());
    }
}
