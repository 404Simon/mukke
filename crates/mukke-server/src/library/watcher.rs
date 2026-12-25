use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use notify::{EventKind, RecursiveMode, Watcher as _};
use tokio::sync::mpsc;

use crate::app::AppState;
use crate::library::scan;

pub struct Watcher {
    _watcher: notify::RecommendedWatcher,
}

fn scope_root(music_dir: &Path, path: &Path) -> Option<PathBuf> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    if let Some(ext) = ext {
        if [
            "lrc", "jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff", "tmp",
        ]
        .contains(&ext.as_str())
        {
            return None;
        }
        if ["mp3", "flac", "opus", "ogg", "m4a"].contains(&ext.as_str()) {
            return Some(
                path.parent()
                    .map_or_else(|| music_dir.to_path_buf(), Path::to_path_buf),
            );
        }
    }
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        music_dir.join(path)
    };
    if path == music_dir {
        Some(music_dir.to_path_buf())
    } else if path.starts_with(music_dir) {
        Some(path)
    } else {
        None
    }
}

pub fn start(state: &AppState) -> anyhow::Result<Watcher> {
    let music_dir = state.config.music_dir.clone();
    let (tx, mut rx) = mpsc::unbounded_channel::<PathBuf>();
    let watched_dir = music_dir.clone();
    let mut watcher =
        notify::recommended_watcher(move |result: Result<notify::Event, notify::Error>| {
            let Ok(event) = result else {
                return;
            };
            if matches!(event.kind, EventKind::Access(_)) {
                return;
            }
            for path in event.paths {
                if let Some(root) = scope_root(&watched_dir, &path) {
                    let _ = tx.send(root);
                }
            }
        })
        .context("create file watcher")?;
    watcher
        .watch(&music_dir, RecursiveMode::Recursive)
        .context("watch music dir")?;
    let state = state.clone();
    tokio::spawn(async move {
        let debounce = Duration::from_secs(5);
        let mut deadline: Option<tokio::time::Instant> = None;
        let mut roots: Vec<PathBuf> = Vec::new();
        let mut closed = false;
        loop {
            if let Some(due) = deadline {
                tokio::select! {
                    maybe = rx.recv() => match maybe {
                        Some(root) => {
                            if !roots.contains(&root) {
                                roots.push(root);
                            }
                            deadline = Some(tokio::time::Instant::now() + debounce);
                        }
                        None => {
                            closed = true;
                        }
                    },
                    () = tokio::time::sleep_until(due) => {
                        let batch = std::mem::take(&mut roots);
                        deadline = None;
                        if !batch.is_empty() {
                            scan::request_partial_scan(&state, batch).await;
                        }
                    }
                }
            } else {
                match rx.recv().await {
                    Some(root) => {
                        if !roots.contains(&root) {
                            roots.push(root);
                        }
                        deadline = Some(tokio::time::Instant::now() + debounce);
                    }
                    None => break,
                }
            }
            if closed {
                break;
            }
        }
    });
    Ok(Watcher { _watcher: watcher })
}
