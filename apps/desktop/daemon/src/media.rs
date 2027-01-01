use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use mukke_api::Id;
use mukke_api::entities::Track;
use reqwest::Response;
use tokio::io::AsyncWriteExt;
use tokio::runtime::Handle;
use tokio::sync::Semaphore;

use crate::api::{Api, Error, Result};
use crate::audio::file::MediaFile;
use crate::player::Files;

const PARALLEL_FETCHES: usize = 8;
const ARTWORK_SIZES: [u32; 4] = [96, 256, 512, 1024];
const KEPT_ARTWORK_SIZES: [u32; 2] = [256, 1024];
const MEGABYTE: u64 = 1024 * 1024;

pub struct Media {
    api: Arc<Api>,
    cache: PathBuf,
    kept: PathBuf,
    loading: Mutex<HashMap<String, Arc<MediaFile>>>,
    online: AtomicBool,
    limit: AtomicU64,
    fetches: Semaphore,
    partials: AtomicU64,
    runtime: Handle,
    itself: std::sync::Weak<Media>,
}

fn audio_name(track: &Track) -> String {
    format!("audio-{}-{}", track.id, track.content_hash)
}

fn audio_path(track: &Track) -> String {
    format!(
        "media/tracks/{}/original?h={}",
        track.id, track.content_hash
    )
}

fn artwork_name(id: Id, size: u32) -> String {
    format!("artwork-{id}-{size}")
}

struct Asset {
    name: String,
    path: String,
}

fn waveform(track: &Track) -> Asset {
    let Track {
        id, content_hash, ..
    } = track;
    Asset {
        name: format!("waveform-{content_hash}"),
        path: format!("media/tracks/{id}/waveform?h={content_hash}"),
    }
}

fn lyrics(track: &Track) -> Asset {
    Asset {
        name: format!("lyrics-{}-{}", track.id, track.updated_at),
        path: format!("tracks/{}/lyrics", track.id),
    }
}

fn eternal(track: &Track, threshold: Option<f32>) -> Asset {
    let hash = &track.content_hash;
    let path = format!("media/tracks/{}/eternal", track.id);
    match threshold {
        Some(threshold) => Asset {
            name: format!("eternal-{hash}-{threshold}").replace('.', "_"),
            path: format!("{path}?threshold={threshold}"),
        },
        None => Asset {
            name: format!("eternal-{hash}"),
            path,
        },
    }
}

fn artwork(id: Id, size: u32) -> Asset {
    Asset {
        name: artwork_name(id, size),
        path: format!("media/artwork/{id}?size={size}"),
    }
}

impl Media {
    pub fn new(api: Arc<Api>, cache: PathBuf, kept: PathBuf, megabytes: u64) -> Result<Arc<Self>> {
        for folder in [&cache, &kept] {
            fs::create_dir_all(folder)?;
            for path in files_in(folder) {
                if path
                    .extension()
                    .is_some_and(|extension| extension == "part")
                {
                    fs::remove_file(path)?;
                }
            }
        }
        Ok(Arc::new_cyclic(|itself| Self {
            api,
            cache,
            kept,
            loading: Mutex::default(),
            online: AtomicBool::new(false),
            limit: AtomicU64::new(megabytes * MEGABYTE),
            fetches: Semaphore::new(PARALLEL_FETCHES),
            partials: AtomicU64::new(0),
            runtime: Handle::current(),
            itself: itself.clone(),
        }))
    }

    pub fn set_online(&self, online: bool) {
        self.online.store(online, Ordering::Relaxed);
    }

    pub fn set_limit(&self, megabytes: u64) {
        self.limit.store(megabytes * MEGABYTE, Ordering::Relaxed);
        self.trim();
    }

    fn stored(&self, name: &str) -> Option<PathBuf> {
        [&self.kept, &self.cache]
            .into_iter()
            .map(|folder| folder.join(name))
            .find(|path| path.exists())
    }

    pub fn is_kept(&self, track: &Track) -> bool {
        self.kept.join(audio_name(track)).exists()
    }

    pub fn kept_bytes(&self, track: &Track) -> u64 {
        fs::metadata(self.kept.join(audio_name(track))).map_or(0, |metadata| metadata.len())
    }

    pub async fn artwork(&self, id: Id, size: u32) -> Result<PathBuf> {
        let size = ARTWORK_SIZES
            .into_iter()
            .find(|known| *known >= size)
            .unwrap_or(1024);
        match self.fetch(&artwork(id, size), &self.cache).await {
            Err(Error::Unreachable) => ARTWORK_SIZES
                .into_iter()
                .rev()
                .find_map(|size| self.stored(&artwork_name(id, size)))
                .ok_or(Error::Unreachable),
            result => result,
        }
    }

    pub async fn picture(&self, url: &str) -> Result<PathBuf> {
        let mut hasher = DefaultHasher::new();
        url.hash(&mut hasher);
        let name = format!("picture-{:016x}", hasher.finish());
        if let Some(path) = self.stored(&name) {
            return Ok(path);
        }
        let _permit = self.fetches.acquire().await;
        let response = self.api.picture(url).await?;
        self.save(response, &self.cache.join(name), |_| {}).await
    }

    pub async fn waveform(&self, track: &Track) -> Result<Vec<u8>> {
        Ok(tokio::fs::read(self.fetch(&waveform(track), &self.cache).await?).await?)
    }

    pub async fn lyrics(&self, track: &Track) -> Result<Vec<u8>> {
        Ok(tokio::fs::read(self.fetch(&lyrics(track), &self.cache).await?).await?)
    }

    pub async fn eternal(&self, track: &Track, threshold: Option<f32>) -> Result<String> {
        let asset = eternal(track, threshold);
        let path = if let Some(path) = self.stored(&asset.name) {
            path
        } else {
            let response = self.api.download_patiently(&asset.path).await?;
            self.save(response, &self.cache.join(&asset.name), |_| {})
                .await?
        };
        Ok(tokio::fs::read_to_string(path).await?)
    }

    async fn fetch(&self, asset: &Asset, folder: &Path) -> Result<PathBuf> {
        if let Some(path) = self.stored(&asset.name) {
            return Ok(path);
        }
        let _permit = self.fetches.acquire().await;
        let response = self.api.download(&asset.path).await?;
        self.save(response, &folder.join(&asset.name), |_| {}).await
    }

    fn partial(&self, target: &Path) -> PathBuf {
        let number = self.partials.fetch_add(1, Ordering::Relaxed);
        target.with_extension(format!("{number}.part"))
    }

    async fn save(
        &self,
        response: Response,
        target: &Path,
        on_bytes: impl FnMut(u64),
    ) -> Result<PathBuf> {
        let partial = self.partial(target);
        self.save_through(response, &partial, target, on_bytes)
            .await
    }

    async fn save_through(
        &self,
        response: Response,
        partial: &Path,
        target: &Path,
        on_bytes: impl FnMut(u64),
    ) -> Result<PathBuf> {
        let written = write_body(response, partial, on_bytes).await;
        if let Err(error) = written {
            remove(partial);
            return Err(error);
        }
        tokio::fs::rename(partial, target).await?;
        Ok(target.to_owned())
    }

    pub fn preview(&self, suggestion: Id) -> Arc<MediaFile> {
        let asset = Asset {
            name: format!("preview-{suggestion}"),
            path: format!("suggestions/{suggestion}/preview"),
        };
        self.stream(asset)
    }

    fn stream(&self, asset: Asset) -> Arc<MediaFile> {
        if let Some(path) = self.stored(&asset.name) {
            let touched =
                fs::File::open(&path).and_then(|file| file.set_modified(SystemTime::now()));
            if let Err(error) = touched {
                tracing::warn!(%error, path = %path.display(), "could not mark as used");
            }
            return MediaFile::complete(path);
        }
        let mut loading = self.loading.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(file) = loading.get(&asset.name).filter(|file| !file.has_failed()) {
            return Arc::clone(file);
        }
        let target = self.cache.join(&asset.name);
        let partial = self.partial(&target);
        let file = MediaFile::loading(partial.clone());
        loading.insert(asset.name.clone(), Arc::clone(&file));
        let progress = Arc::clone(&file);
        let media = self.itself.upgrade().expect("the media outlives its calls");
        self.runtime.spawn(async move {
            let result = async {
                let response = media.api.download(&asset.path).await?;
                let on_bytes = |bytes| progress.wrote(bytes);
                media
                    .save_through(response, &partial, &target, on_bytes)
                    .await
            }
            .await;
            let failed = result.is_err();
            progress.finish(result.map_err(|error| error.to_string()));
            if !failed {
                let mut loading = media.loading.lock().unwrap_or_else(PoisonError::into_inner);
                loading.remove(&asset.name);
            }
            media.trim();
        });
        file
    }

    pub async fn complete_audio(&self, track: &Track) -> Result<PathBuf> {
        let file = self.open(track);
        tokio::task::spawn_blocking(move || file.wait_complete(&AtomicBool::new(false)))
            .await
            .map_err(|error| Error::Local(error.to_string()))?
            .map_err(Error::from)
    }

    pub async fn keep(&self, track: &Track, artworks: &[Id]) -> Result<()> {
        let mut assets = vec![waveform(track)];
        for id in artworks {
            assets.extend(KEPT_ARTWORK_SIZES.map(|size| artwork(*id, size)));
        }
        if track.has_lyrics {
            assets.push(lyrics(track));
        }
        for asset in &assets {
            self.fetch_kept(asset).await?;
        }
        match self.fetch_kept(&eternal(track, None)).await {
            Ok(()) | Err(Error::Rejected { .. }) => {}
            Err(error) => return Err(error),
        }
        self.fetch_kept(&Asset {
            name: audio_name(track),
            path: audio_path(track),
        })
        .await
    }

    async fn fetch_kept(&self, asset: &Asset) -> Result<()> {
        let path = self.fetch(asset, &self.kept).await?;
        let target = self.kept.join(&asset.name);
        if path != target {
            let partial = self.partial(&target);
            tokio::fs::copy(&path, &partial).await?;
            tokio::fs::rename(partial, target).await?;
            tokio::fs::remove_file(path).await?;
        }
        Ok(())
    }

    pub fn retain_kept(&self, tracks: &[&Track], artworks: impl Iterator<Item = Id>) {
        let mut names: std::collections::HashSet<String> = artworks
            .flat_map(|id| KEPT_ARTWORK_SIZES.map(|size| artwork_name(id, size)))
            .collect();
        for track in tracks {
            names.extend([
                audio_name(track),
                waveform(track).name,
                lyrics(track).name,
                eternal(track, None).name,
            ]);
        }
        for path in files_in(&self.kept) {
            let name = path.file_name().and_then(|name| name.to_str());
            let is_partial = path
                .extension()
                .is_some_and(|extension| extension == "part");
            if !is_partial && name.is_some_and(|name| !names.contains(name)) {
                remove(&path);
            }
        }
    }

    pub fn clear(&self) {
        for path in files_in(&self.cache).chain(files_in(&self.kept)) {
            remove(&path);
        }
    }

    fn trim(&self) {
        let limit = self.limit.load(Ordering::Relaxed);
        let mut stored: Vec<(SystemTime, u64, PathBuf)> = files_in(&self.cache)
            .filter(|path| path.extension().is_none())
            .filter_map(|path| {
                let metadata = path.metadata().ok()?;
                Some((metadata.modified().ok()?, metadata.len(), path))
            })
            .collect();
        let mut total: u64 = stored.iter().map(|(_, bytes, _)| bytes).sum();
        stored.sort_unstable();
        stored.pop();
        for (_, bytes, path) in stored {
            if total <= limit {
                return;
            }
            remove(&path);
            total -= bytes;
        }
    }
}

impl Files for Media {
    fn open(&self, track: &Track) -> Arc<MediaFile> {
        self.stream(Asset {
            name: audio_name(track),
            path: audio_path(track),
        })
    }

    fn is_available(&self, track: &Track) -> bool {
        self.online.load(Ordering::Relaxed) || self.stored(&audio_name(track)).is_some()
    }
}

async fn write_body(
    mut response: Response,
    path: &Path,
    mut on_bytes: impl FnMut(u64),
) -> Result<()> {
    let mut file = tokio::fs::File::create(path).await?;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        file.flush().await?;
        on_bytes(chunk.len() as u64);
    }
    Ok(())
}

fn files_in(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
}

fn remove(path: &Path) {
    if let Err(error) = fs::remove_file(path)
        && error.kind() != ErrorKind::NotFound
    {
        tracing::warn!(%error, path = %path.display(), "could not remove");
    }
}
