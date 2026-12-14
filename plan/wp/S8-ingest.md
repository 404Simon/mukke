# S8: Downloads and uploads

## Owns

`crates/mukke-server/src/ingest/**`, `tools/ytm-search/**`, `crates/mukke-server/tests/it/ingest.rs`, migrations 0800 to 0899.

## Depends on

WP0. It calls `library::import_file` (S2) and `playlists::append_tracks` (S6). Tests mock both until they merge.

## Tasks

1. `tools/ytm-search`: a Python script with ytmusicapi, pinned with uv. `ytm-search songs <query>`, `ytm-search albums <query>` and `ytm-search album <browseId>` print JSON on stdout. Port the search and artist extraction from `~/dev/musictk/musictk/download.py`.
2. External clients behind traits, so tests run without the network: `YtMusic` (the helper), `YtDlp` (the CLI), `MusicBrainz` (HTTP, 1 request per second, a `User-Agent` of `mukke/<version>`), `CoverArtArchive`, `Lrclib`, `RsGain`, `Fpcalc`.
3. Job runner: a queue in `ingest_jobs` with `MUKKE_INGEST_WORKERS` workers. Jobs that were `running` at start go back to `queued`. Cancellation kills the child processes.
4. Pipeline stages from [architecture.md](../architecture.md), each updating `stage`, `progress` and the items, and publishing `Event::Job` at most four times per second per job.
5. Format rule: keep the source codec. YouTube Opus becomes `.opus` (Ogg), AAC becomes `.m4a`. Uploads keep their format. Never re-encode a lossy file.
6. MusicBrainz matching: search recordings by artist and title, filter by duration within 3 s, prefer official albums over compilations, and take the release that matches the source album if one exists. Store the recording, release and artist MBIDs. Port the scoring from musictk's `tags.py`.
7. `GET /ingest/search` marks results that are already in the library by MBID or by normalized artist, title and duration.
8. Uploads: stream multipart parts to `/data/ingest/<job-id>/` without buffering whole files in memory. Accept mp3, opus, ogg, flac and m4a. Files with good tags skip the MusicBrainz match.
9. yt-dlp updates itself at start and every 24 hours when `MUKKE_YTDLP_AUTO_UPDATE` is true. A failed download retries twice with backoff, and retries once more after an update if the error looks like an extractor failure.
10. Delete temp folders of finished jobs at once, and of failed jobs after 24 hours.

## Acceptance

- Mocked end-to-end tests for: a song search and download, an album with 10 tracks and one duplicate, a URL import, an upload of two files, a cancelled job, a failed job and its retry, and adding the result to a playlist.
- One ignored live test downloads a known Creative Commons track from YouTube Music and checks tags, lyrics, ReplayGain and the final path.
- A downloaded track shows up in every connected client through `changed` without a manual rescan.

## Verify

`scripts/wp-check S8` passes.
