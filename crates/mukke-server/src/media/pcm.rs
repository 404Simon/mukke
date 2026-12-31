use std::path::Path;
use std::process::Stdio;

use anyhow::{Context, ensure};
use tokio::process::Command;

pub const MAX_SECONDS: u32 = 15 * 60;

pub async fn decode_mono(input: &Path, sample_rate: u32) -> anyhow::Result<Vec<u8>> {
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(input)
        .args(["-map", "0:a:0", "-ac", "1", "-t"])
        .arg(MAX_SECONDS.to_string())
        .arg("-ar")
        .arg(sample_rate.to_string())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn long_files_are_cut_off() {
        const RATE: u32 = 8000;
        let data = vec![0; (MAX_SECONDS as usize + 60) * RATE as usize * size_of::<i16>()];
        let size = u32::try_from(data.len()).unwrap();
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + size).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&[1, 0, 1, 0]);
        wav.extend_from_slice(&RATE.to_le_bytes());
        wav.extend_from_slice(&(RATE * 2).to_le_bytes());
        wav.extend_from_slice(&[2, 0, 16, 0]);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&size.to_le_bytes());
        wav.extend(data);
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), wav).unwrap();
        let pcm = decode_mono(file.path(), RATE).await.unwrap();
        assert_eq!(pcm.len(), (MAX_SECONDS * RATE) as usize * size_of::<i16>());
    }
}
