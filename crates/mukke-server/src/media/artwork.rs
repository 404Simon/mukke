use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, ensure};
use axum::http::HeaderMap;
use axum::response::Response;
use fast_image_resize::images::Image;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::{DynamicImage, ImageReader, Limits};
use mukke_api::Id;

use crate::app::AppState;
use crate::best_effort;
use crate::error::{ApiError, parse_or_bad_request};
use crate::library::hash::hex;
use crate::media::file;
use crate::media::manager;

const MAX_SIDE: u32 = 8192;
const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ASPECT_RATIO: u32 = 4;

fn parse_size(raw: Option<&str>) -> Result<u32, ApiError> {
    let value = raw.unwrap_or("256");
    let size = parse_or_bad_request(value, "Invalid artwork size")?;
    match size {
        96 | 256 | 512 | 1024 => Ok(size),
        _ => Err(ApiError::bad_request("Invalid artwork size")),
    }
}

fn original_path(artwork_dir: &Path, hash: &[u8], mime: &str) -> Option<PathBuf> {
    let extension = match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        "image/tiff" => "tif",
        _ => return None,
    };
    Some(artwork_dir.join(format!("{}.{extension}", hex(hash))))
}

pub(crate) async fn serve(
    state: &AppState,
    id: Id,
    raw_size: Option<&str>,
    headers: &HeaderMap,
) -> Result<Response, ApiError> {
    let size = parse_size(raw_size)?;
    let row = sqlx::query!(
        r#"SELECT hash AS "hash!: Vec<u8>", mime AS "mime!: String" FROM artwork WHERE id = ?"#,
        id
    )
    .fetch_optional(&state.db.reader)
    .await?
    .ok_or_else(|| ApiError::not_found("Artwork not found"))?;
    let hash = hex(&row.hash);
    let manager = manager(state);
    let cache_path = manager.artwork_cache.join(format!("{hash}-{size}.webp"));
    let etag = format!("\"{hash}-{size}\"");
    if !tokio::fs::try_exists(&cache_path).await? {
        let permit = Arc::clone(&manager.render_limit)
            .acquire_owned()
            .await
            .map_err(|error| ApiError::internal(format!("resize limit: {error}")))?;
        let original = original_path(&manager.artwork_dir, &row.hash, &row.mime)
            .ok_or_else(|| ApiError::internal(format!("unsupported artwork type {}", row.mime)))?;
        let output = cache_path.clone();
        tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            let _permit = permit;
            if output.exists() {
                return Ok(());
            }
            render(&original, &output, size)
        })
        .await
        .map_err(|error| ApiError::internal(format!("artwork task: {error}")))?
        .map_err(|error| ApiError::internal(format!("artwork resize: {error:#}")))?;
    }
    file::serve(
        &cache_path,
        "image/webp",
        &etag,
        Some(file::IMMUTABLE),
        headers,
    )
    .await
}

fn decode(path: &Path) -> anyhow::Result<DynamicImage> {
    let mut reader = ImageReader::open(path)
        .with_context(|| format!("read {}", path.display()))?
        .with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    reader.decode().context("decode artwork")
}

fn render(original: &Path, output: &Path, size: u32) -> anyhow::Result<()> {
    let image = decode(original)?;
    let rgba = image.to_rgba8();
    let (source_width, source_height) = rgba.dimensions();
    ensure!(source_width > 0 && source_height > 0, "empty artwork");
    let height = (u64::from(source_height) * u64::from(size) + u64::from(source_width) / 2)
        / u64::from(source_width);
    let height = u32::try_from(height)
        .unwrap_or(u32::MAX)
        .clamp(1, size * MAX_ASPECT_RATIO);
    let raw = rgba.into_raw();
    let resized = if source_width == size && source_height == height {
        raw
    } else {
        let source = Image::from_vec_u8(source_width, source_height, raw, PixelType::U8x4)
            .context("source image buffer")?;
        let mut destination = Image::new(size, height, PixelType::U8x4);
        let mut resizer = Resizer::new();
        let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3));
        resizer
            .resize(&source, &mut destination, &options)
            .context("resize artwork")?;
        destination.into_vec()
    };
    let encoded = webp::Encoder::from_rgba(&resized, size, height).encode(82.0);
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = output.with_extension(format!("webp.{}.part", Id::new()));
    std::fs::write(&temporary, &*encoded)?;
    if let Err(error) = std::fs::rename(&temporary, output) {
        best_effort::remove_file(&temporary);
        return Err(error.into());
    }
    Ok(())
}
