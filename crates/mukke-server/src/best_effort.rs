use std::io::ErrorKind;
use std::path::Path;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Child;

pub(crate) fn remove_file(path: &Path) {
    if let Err(error) = std::fs::remove_file(path)
        && error.kind() != ErrorKind::NotFound
    {
        tracing::warn!(%error, path = %path.display(), "remove file failed");
    }
}

pub(crate) async fn kill(child: &mut Child) {
    if let Err(error) = child.kill().await {
        tracing::warn!(%error, "kill process failed");
    }
}

pub(crate) async fn read_text(mut pipe: impl AsyncRead + Unpin) -> String {
    let mut output = Vec::new();
    if let Err(error) = pipe.read_to_end(&mut output).await {
        tracing::warn!(%error, "read process output failed");
    }
    String::from_utf8_lossy(&output).into_owned()
}
