use auto_dj::{Profile, Request, plan, stretch};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;

fn read<T: DeserializeOwned>(json: &str) -> Result<T, JsError> {
    serde_json::from_str(json).map_err(|error| JsError::new(&error.to_string()))
}

fn write(value: &impl Serialize) -> Result<String, JsError> {
    serde_json::to_string(value).map_err(|error| JsError::new(&error.to_string()))
}

#[wasm_bindgen]
pub fn plan_transition(request: &str) -> Result<String, JsError> {
    write(&plan(&read::<Request>(request)?))
}

#[wasm_bindgen]
pub fn find_stretch(
    profile: &str,
    position: f64,
    until: f64,
    wanted: f64,
) -> Result<String, JsError> {
    write(&stretch(
        &read::<Profile>(profile)?,
        position,
        until,
        wanted,
    ))
}
