use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use symphonia::core::io::MediaSource;

const CANCEL_POLL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug)]
enum Progress {
    Loading { path: PathBuf, written: u64 },
    Complete(PathBuf),
    Failed(String),
}

#[derive(Debug)]
pub struct MediaFile {
    progress: Mutex<Progress>,
    changed: Condvar,
}

impl MediaFile {
    pub fn complete(path: PathBuf) -> Arc<Self> {
        Self::with(Progress::Complete(path))
    }

    pub fn loading(path: PathBuf) -> Arc<Self> {
        Self::with(Progress::Loading { path, written: 0 })
    }

    fn with(progress: Progress) -> Arc<Self> {
        Arc::new(Self {
            progress: Mutex::new(progress),
            changed: Condvar::new(),
        })
    }

    pub fn wrote(&self, bytes: u64) {
        if let Progress::Loading { written, .. } = &mut *self.lock() {
            *written += bytes;
        }
        self.changed.notify_all();
    }

    pub fn finish(&self, result: Result<PathBuf, String>) {
        *self.lock() = match result {
            Ok(path) => Progress::Complete(path),
            Err(message) => Progress::Failed(message),
        };
        self.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<T>(
        &self,
        cancelled: &AtomicBool,
        ready: impl Fn(&Progress) -> Option<io::Result<T>>,
    ) -> io::Result<T> {
        let mut progress = self.lock();
        loop {
            if cancelled.load(Ordering::Relaxed) {
                return Err(io::Error::other("cancelled"));
            }
            if let Progress::Failed(message) = &*progress {
                return Err(io::Error::other(message.clone()));
            }
            if let Some(result) = ready(&progress) {
                return result;
            }
            progress = self
                .changed
                .wait_timeout(progress, CANCEL_POLL)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub fn wait_complete(&self, cancelled: &AtomicBool) -> io::Result<PathBuf> {
        self.wait(cancelled, |progress| match progress {
            Progress::Complete(path) => Some(Ok(path.clone())),
            _ => None,
        })
    }

    pub fn is_complete(&self) -> bool {
        matches!(&*self.lock(), Progress::Complete(_))
    }

    pub fn has_failed(&self) -> bool {
        matches!(&*self.lock(), Progress::Failed(_))
    }

    pub fn open(self: &Arc<Self>, cancelled: &Arc<AtomicBool>) -> io::Result<Box<dyn MediaSource>> {
        let open = |path: &Path| Some(File::open(path));
        let progress = self.lock().clone();
        Ok(match progress {
            Progress::Complete(path) => Box::new(File::open(path)?),
            _ => Box::new(GrowingFile {
                file: self.wait(cancelled, |progress| match progress {
                    Progress::Loading { path, written } if *written > 0 => open(path),
                    Progress::Complete(path) => open(path),
                    _ => None,
                })?,
                source: Arc::clone(self),
                position: 0,
                cancelled: Arc::clone(cancelled),
            }),
        })
    }
}

struct GrowingFile {
    file: File,
    source: Arc<MediaFile>,
    position: u64,
    cancelled: Arc<AtomicBool>,
}

impl Read for GrowingFile {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let position = self.position;
        self.source
            .wait(&self.cancelled, |progress| match progress {
                Progress::Loading { written, .. } if *written <= position => None,
                _ => Some(Ok(())),
            })?;
        let count = self.file.read(buffer)?;
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for GrowingFile {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

impl MediaSource for GrowingFile {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}
