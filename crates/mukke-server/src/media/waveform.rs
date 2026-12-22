use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use anyhow::{Context, ensure};
use mukke_api::Id;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

use crate::error::ApiError;
use crate::media::MediaManager;

const SLICES: usize = 200;
const SAMPLE_RATE: &str = "4000";
const WINDOW_BYTES: usize = 400 * size_of::<i16>();

pub(crate) async fn ensure_cached(
    manager: &MediaManager,
    input: &Path,
    output: &Path,
) -> Result<(), ApiError> {
    if tokio::fs::try_exists(output).await? {
        return Ok(());
    }
    let _permit = Arc::clone(&manager.render_limit)
        .acquire_owned()
        .await
        .map_err(|error| ApiError::internal(format!("waveform limit: {error}")))?;
    if tokio::fs::try_exists(output).await? {
        return Ok(());
    }
    let windows = decode(input)
        .await
        .map_err(|error| ApiError::internal(format!("waveform: {error:#}")))?;
    let temporary = output.with_extension(format!("{}.part", Id::new()));
    tokio::fs::write(&temporary, summarize(&windows)).await?;
    tokio::fs::rename(&temporary, output).await?;
    Ok(())
}

async fn decode(input: &Path) -> anyhow::Result<Vec<u64>> {
    let mut child = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(input)
        .args(["-map", "0:a:0", "-ac", "1", "-ar", SAMPLE_RATE])
        .args(["-f", "s16le", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .context("start ffmpeg")?;
    let mut stdout = child.stdout.take().context("ffmpeg stdout")?;
    let mut windows = Vec::new();
    let mut window = Vec::with_capacity(WINDOW_BYTES);
    loop {
        window.clear();
        (&mut stdout)
            .take(WINDOW_BYTES as u64)
            .read_to_end(&mut window)
            .await?;
        if window.is_empty() {
            break;
        }
        windows.push(loudness(&window));
    }
    let status = child.wait().await?;
    ensure!(status.success(), "ffmpeg exited with {status}");
    Ok(windows)
}

fn loudness(window: &[u8]) -> u64 {
    let (samples, _) = window.as_chunks::<2>();
    let energy: u64 = samples
        .iter()
        .map(|bytes| u64::from(i16::from_le_bytes(*bytes).unsigned_abs()).pow(2))
        .sum();
    (energy / (samples.len() as u64).max(1)).isqrt()
}

fn summarize(windows: &[u64]) -> Vec<u8> {
    let slices: Vec<u64> = (0..SLICES)
        .map(|slice| {
            let start = slice * windows.len() / SLICES;
            let end = ((slice + 1) * windows.len() / SLICES).max(start + 1);
            windows
                .get(start..end.min(windows.len()))
                .and_then(|slice| slice.iter().max())
                .copied()
                .unwrap_or(0)
        })
        .collect();
    let peak = slices.iter().copied().max().unwrap_or(0).max(1);
    slices
        .iter()
        .map(|value| u8::try_from(value * 255 / peak).unwrap_or(u8::MAX))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_scales_to_the_loudest_slice() {
        let windows: Vec<u64> = (0..400).collect();
        let summary = summarize(&windows);
        assert_eq!(summary.len(), SLICES);
        assert_eq!(summary.last(), Some(&255));
        assert!(summary.is_sorted());
    }

    #[test]
    fn short_and_silent_tracks_still_fill_every_slice() {
        assert_eq!(summarize(&[]), vec![0; SLICES]);
        assert_eq!(summarize(&[8, 8]), vec![255; SLICES]);
    }
}
