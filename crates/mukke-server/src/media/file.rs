use std::fmt::Write as _;
use std::io::SeekFrom;
use std::path::Path;

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_stream::StreamExt;
use tokio_util::io::ReaderStream;

use crate::error::ApiError;

pub(crate) const IMMUTABLE: &str = "private, max-age=31536000, immutable";

pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub(crate) fn audio_content_type(format: &str) -> &'static str {
    match format {
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "opus" | "ogg" => "audio/ogg",
        "m4a" | "mp4" => "audio/mp4",
        _ => "application/octet-stream",
    }
}

pub(crate) async fn serve(
    path: &Path,
    content_type: &str,
    etag: &str,
    cache_control: Option<&str>,
    headers: &HeaderMap,
) -> Result<Response, ApiError> {
    let metadata = tokio::fs::metadata(path).await.map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            ApiError::not_found("File not found")
        } else {
            ApiError::from(error)
        }
    })?;
    let total = metadata.len();
    let mut builder = Response::builder()
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ETAG, etag);
    if let Some(cache_control) = cache_control {
        builder = builder.header(header::CACHE_CONTROL, cache_control);
    }
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| etag_matches(value, etag))
    {
        return builder
            .status(StatusCode::NOT_MODIFIED)
            .body(Body::empty())
            .map_err(|error| ApiError::internal(error.to_string()));
    }
    let range = match headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
    {
        None => None,
        Some(value) => parse_range(value, total),
    };
    let (status, start, end) = match range {
        None => (StatusCode::OK, 0, total),
        Some(Ok((start, end))) => (StatusCode::PARTIAL_CONTENT, start, end + 1),
        Some(Err(())) => {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{total}"))
                .body(Body::empty())
                .map_err(|error| ApiError::internal(error.to_string()));
        }
    };
    let length = end.saturating_sub(start);
    builder = builder
        .status(status)
        .header(header::CONTENT_LENGTH, length.to_string());
    if status == StatusCode::PARTIAL_CONTENT {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{}/{total}", end - 1),
        );
    }
    let body = if length == 0 {
        Body::empty()
    } else {
        let mut file = tokio::fs::File::open(path).await?;
        if start > 0 {
            file.seek(SeekFrom::Start(start)).await?;
        }
        let sent = metrics::counter!("mukke_media_sent_bytes_total", "content_type" => content_type.to_owned());
        Body::from_stream(
            ReaderStream::new(file.take(length))
                .map(move |chunk| chunk.inspect(|bytes| sent.increment(bytes.len() as u64))),
        )
    };
    builder
        .body(body)
        .map_err(|error| ApiError::internal(error.to_string()))
}

fn etag_matches(value: &str, etag: &str) -> bool {
    value.split(',').any(|candidate| {
        let candidate = candidate.trim();
        candidate == "*"
            || candidate == etag
            || candidate
                .strip_prefix("W/")
                .is_some_and(|weak| weak.trim() == etag)
            || candidate.trim_matches('"') == etag.trim_matches('"')
    })
}

fn parse_range(value: &str, total: u64) -> Option<Result<(u64, u64), ()>> {
    let spec = value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let Some((start_text, end_text)) = spec.split_once('-') else {
        return Some(Err(()));
    };
    if start_text.is_empty() {
        let Ok(suffix) = end_text.parse::<u64>() else {
            return Some(Err(()));
        };
        if suffix == 0 || total == 0 {
            return Some(Err(()));
        }
        return Some(Ok((total.saturating_sub(suffix), total - 1)));
    }
    let Ok(start) = start_text.parse::<u64>() else {
        return Some(Err(()));
    };
    if start >= total {
        return Some(Err(()));
    }
    if end_text.is_empty() {
        return Some(Ok((start, total - 1)));
    }
    let Ok(end) = end_text.parse::<u64>() else {
        return Some(Err(()));
    };
    if end < start {
        return Some(Err(()));
    }
    Some(Ok((start, end.min(total - 1))))
}
