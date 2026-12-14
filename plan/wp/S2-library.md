# S2: Library scanner and importer

## Owns

`crates/mukke-server/src/library/**`, `crates/mukke-server/tests/it/library.rs`, migrations 0200 to 0299.

## Depends on

WP0. It calls `catalog::search::index_entity` and `remove_entity`, which S4 implements. Until S4 merges, the WP0 stubs are no-ops.

## Tasks

1. `layout.rs`: canonical path for a track from its tags, following architecture.md. It sanitizes segments and resolves collisions by appending ` (2)`. Unit tests with German umlauts, slashes, very long titles, empty album and multi-disc sets.
2. `probe.rs`: read tags with lofty (title, artists as a list, album, album artist, year, disc, track, MBIDs, ISRC, genre, ReplayGain, lyrics, pictures) and probe the format, sample rate, channels, bitrate and exact duration with symphonia. Run in `spawn_blocking`.
3. `hash.rs`: streaming BLAKE3 of the file.
4. Matching: artists and albums by `match_key`. The key is the MBID if present, otherwise a normalized name (NFKC, lowercase, whitespace collapsed). The album key also includes the album artist key. Several artists per track keep their order in `track_artists`.
5. `scan.rs`: a full or partial scan with the mtime and size skip, rename detection by content hash, deletion of missing tracks, and pruning of albums and artists without tracks. Each file is its own transaction. Record changes and publish `Event::Changed` after each commit, batched to at most one publish every 250 ms.
6. Lyrics import from the `.lrc` sidecar or the embedded tags into `lyrics`, and `tracks.has_lyrics`.
7. Artwork import: hash the image, store it once under `/data/artwork`, link it to the track and album. An album's artwork is its `cover.*` file, otherwise the first track's embedded picture.
8. `watcher.rs`: notify watcher with a 5 s debounce that scans only the affected folders. A full scan runs at start and every 24 hours. Only one scan runs at a time. A request during a scan is queued once.
9. `import_file(state, path)`: scan one file synchronously and return the track ID. S8 uses it.
10. `POST /admin/scan` and `GET /admin/scan`, and `Event::Scan` progress at most twice per second.

## Acceptance

- A scan of the fixtures produces the expected artists, albums, tracks, lyrics and artwork. A second scan changes nothing and records no changes.
- Moving a file keeps its track ID. Deleting a file deletes the track and records a delete change.
- Rescanning 2,000 unchanged files takes under 2 s. Use a generated tree of copied fixtures.
- Unreadable or corrupt files end up in `ScanStatus.errors` and do not stop the scan.

## Verify

`scripts/wp-check S2` passes.
