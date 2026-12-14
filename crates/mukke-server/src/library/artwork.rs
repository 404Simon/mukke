use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::ImageFormat;

use crate::library::hash;

#[derive(Clone, Debug)]
pub struct PreparedArtwork {
    pub hash: Vec<u8>,
    pub mime: String,
    pub width: i64,
    pub height: i64,
}

pub fn artwork_path(data_dir: &Path, hash: &[u8], ext: &str) -> PathBuf {
    data_dir
        .join("artwork")
        .join(format!("{}.{ext}", hash::hex(hash)))
}

pub fn prepare(data: &[u8], data_dir: &Path) -> Option<PreparedArtwork> {
    let format = image::guess_format(data).ok()?;
    let (mime, ext) = match format {
        ImageFormat::Png => ("image/png", "png"),
        ImageFormat::Jpeg => ("image/jpeg", "jpg"),
        ImageFormat::WebP => ("image/webp", "webp"),
        ImageFormat::Gif => ("image/gif", "gif"),
        ImageFormat::Bmp => ("image/bmp", "bmp"),
        ImageFormat::Tiff => ("image/tiff", "tif"),
        _ => return None,
    };
    let (width, height) = image::ImageReader::with_format(Cursor::new(data), format)
        .into_dimensions()
        .ok()?;
    let hash = *blake3::hash(data).as_bytes();
    let path = artwork_path(data_dir, &hash, ext);
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok()?;
        }
        std::fs::write(&path, data).ok()?;
    }
    Some(PreparedArtwork {
        hash: hash.to_vec(),
        mime: mime.to_owned(),
        width: i64::from(width),
        height: i64::from(height),
    })
}
