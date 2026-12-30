use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, ensure};
use tokio::process::Command;

use crate::ingest::cancel::Cancel;
use crate::ops::metrics::observe;

pub const DIMENSIONS: usize = 512;
const SAMPLE_RATE: usize = 24_000;
const WINDOW_BYTES: usize = SAMPLE_RATE * 10 * size_of::<i16>();
const WINDOWS: usize = 8;
const MAX_SECONDS: &str = "900";
const TIMEOUT: Duration = Duration::from_secs(300);

pub type Vector = Vec<f32>;

#[derive(Clone)]
pub struct Analyser {
    url: String,
    http: reqwest::Client,
}

pub struct Embedding {
    pub model: String,
    pub vector: Vector,
}

impl Analyser {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_owned(),
            http: reqwest::Client::builder()
                .timeout(TIMEOUT)
                .build()
                .expect("http client"),
        }
    }

    pub async fn model(&self) -> anyhow::Result<String> {
        let response = self
            .http
            .get(format!("{}/health", self.url))
            .send()
            .await?
            .error_for_status()?;
        model_of(&response)
    }

    pub async fn embed(&self, input: &Path) -> anyhow::Result<Embedding> {
        let pcm = excerpts(&decode(input).await?);
        ensure!(!pcm.is_empty(), "the file has no audio");
        observe("analyser", &Cancel::new(), async {
            let response = self
                .http
                .post(format!("{}/embed", self.url))
                .body(pcm)
                .send()
                .await?
                .error_for_status()?;
            Ok(Embedding {
                model: model_of(&response)?,
                vector: average(&response.bytes().await?)?,
            })
        })
        .await
    }
}

fn model_of(response: &reqwest::Response) -> anyhow::Result<String> {
    let model = response
        .headers()
        .get("x-model")
        .context("the analyser named no model")?;
    Ok(model.to_str()?.to_owned())
}

async fn decode(input: &Path) -> anyhow::Result<Vec<u8>> {
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(input)
        .args(["-map", "0:a:0", "-t", MAX_SECONDS, "-ac", "1", "-ar"])
        .arg(SAMPLE_RATE.to_string())
        .args(["-f", "s16le", "-"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .context("start ffmpeg")?;
    ensure!(
        output.status.success(),
        "ffmpeg exited with {}",
        output.status
    );
    Ok(output.stdout)
}

fn excerpts(pcm: &[u8]) -> Vec<u8> {
    let pcm = &pcm[..pcm.len() / 2 * 2];
    if pcm.len() < WINDOW_BYTES {
        return pcm
            .iter()
            .copied()
            .cycle()
            .take(if pcm.is_empty() { 0 } else { WINDOW_BYTES })
            .collect();
    }
    let count = (pcm.len() / WINDOW_BYTES).min(WINDOWS);
    let room = (pcm.len() - WINDOW_BYTES) / 2;
    (0..count)
        .flat_map(|index| {
            let start = room * (2 * index + 1) / (2 * count) * 2;
            &pcm[start..start + WINDOW_BYTES]
        })
        .copied()
        .collect()
}

fn average(body: &[u8]) -> anyhow::Result<Vector> {
    let windows = read_floats(body);
    ensure!(
        !windows.is_empty() && windows.len().is_multiple_of(DIMENSIONS),
        "the analyser sent {} bytes",
        body.len()
    );
    let mut sum = vec![0.0; DIMENSIONS];
    for window in windows.as_chunks::<DIMENSIONS>().0 {
        for (total, value) in sum.iter_mut().zip(window) {
            *total += value;
        }
    }
    Ok(normalise(sum))
}

pub fn read_floats(bytes: &[u8]) -> Vector {
    let (floats, _) = bytes.as_chunks::<4>();
    floats
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect()
}

pub fn write_floats(vector: &[f32]) -> Vec<u8> {
    vector
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

pub fn normalise(mut vector: Vector) -> Vector {
    let length = dot(&vector, &vector).sqrt();
    if length > 0.0 {
        for value in &mut vector {
            *value /= length;
        }
    }
    vector
}

pub fn dot(left: &[f32], right: &[f32]) -> f32 {
    left.iter().zip(right).map(|(a, b)| a * b).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excerpts_cover_the_whole_song() {
        let song = vec![1; WINDOW_BYTES * 20 + 1];
        assert_eq!(excerpts(&song).len(), WINDOW_BYTES * WINDOWS);
        assert_eq!(excerpts(&song[..WINDOW_BYTES * 3]).len(), WINDOW_BYTES * 3);
    }

    #[test]
    fn short_clips_repeat_to_fill_a_window() {
        assert_eq!(excerpts(&[1, 2, 3, 4]).len(), WINDOW_BYTES);
        assert_eq!(excerpts(&[]).len(), 0);
    }

    #[test]
    fn the_song_vector_is_the_normalised_average() {
        let mut windows = vec![0.0; DIMENSIONS * 2];
        windows[0] = 1.0;
        windows[DIMENSIONS + 1] = 1.0;
        let vector = average(&write_floats(&windows)).expect("vector");
        assert!((vector[0] - 0.5_f32.sqrt()).abs() < 1e-6);
        assert!((dot(&vector, &vector) - 1.0).abs() < 1e-6);
        assert!(average(&[0; 12]).is_err());
    }
}
