# S3: Streaming, transcoding, artwork

## Owns

`crates/mukke-server/src/media/**`, `crates/mukke-server/tests/it/media.rs`, migrations 0300 to 0399.

## Depends on

WP0. Tests insert tracks and artwork rows directly, so S3 does not wait for S2.

## Tasks

1. `GET /media/tracks/{id}/original`: serve the file with single-range `Range` support, `Accept-Ranges`, `Content-Length`, the correct `Content-Type` per format, and an ETag from the content hash. `If-None-Match` returns 304. With `?h=` equal to the content hash, set the immutable cache header.
2. `GET /media/tracks/{id}/transcode?profile=`: profiles `opus-64`, `opus-128` and `opus-192` produce Ogg Opus (default `opus-128`) with ffmpeg (`-c:a libopus -b:a <rate> -vbr on`). The first request streams ffmpeg's stdout to the client and to a temp file at the same time. On success the temp file moves to `/data/cache/transcode/<hash>-<profile>.opus`. Concurrent requests for the same file and profile wait for one shared process and read what it has written so far. Cached files support `Range`.
3. Transcode cache limit: an LRU by access time, enforced after each new file and at start, up to `MUKKE_TRANSCODE_CACHE_GB`.
4. `GET /media/artwork/{id}?size=`: decode the original, resize with `fast_image_resize` (Lanczos3) to the requested width, encode WebP at quality 82, cache under `/data/cache/artwork/<hash>-<size>.webp`, serve immutable. Other sizes return 400. Without `size` the server uses 256. Run the image work in `spawn_blocking` and allow at most 4 resizes at once.
5. Guests may use all three routes.

## Acceptance

- Tests: full file, a range in the middle, an open-ended range, 304, transcode of each fixture format, two concurrent transcodes sharing one ffmpeg process, artwork sizes and cache hits.
- Killing the client mid-transcode kills ffmpeg if nobody else waits for it, and leaves no file in the cache.
- An mp3 of 8 MB starts sending its first bytes in under 10 ms from the cache on xmg's NVMe.

## Verify

`scripts/wp-check S3` passes.
