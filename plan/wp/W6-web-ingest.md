# W6: Downloads UI

## Owns

`apps/web/src/features/ingest/**`, `apps/web/src/routes/_app/downloads*`.

## Depends on

W1, S8.

## Tasks

1. Downloads page with a search field and a song or album switch. Results come from `GET /ingest/search` with a 250 ms debounce. Each result shows the thumbnail, title, artists, album, year and duration, and an "in library" badge with a link when it is already there.
2. Download a song or a whole album with one click or with `Enter`. An optional target playlist comes from a select that remembers the last choice.
3. An album result opens a preview of its track list before the download starts.
4. "Import URL" field that accepts any URL yt-dlp supports. A pasted URL in the search field switches to import mode.
5. Upload by drag and drop of files anywhere on the downloads page, or a file picker. Show upload progress per file.
6. Job list: running jobs at the top with stage and progress bars, then finished ones. Live updates from `job` frames. Failed jobs show the error and a retry button. Duplicates show a link to the existing track and a "download anyway" button that retries with `force`.
7. A finished job has "play" and "go to album" actions. A small badge on the nav item counts running jobs.
8. Global shortcut `d` opens the downloads page with the search field focused. Hidden for guests.

## Acceptance

- Playwright with the mocked ingest clients: search, download a song, see the progress, play the result. Retry a failed job. Upload a file.

## Decisions

- Playwright runs against the real server offline: stand-in executables live under `apps/web/e2e/fakes/bin` (same behavior as the S8 test fakes) and a small Node HTTP server under `apps/web/e2e/fakes` answers the recorded MusicBrainz, Cover Art Archive and lrclib responses. `playwright.config.ts` starts the fake server and points the server at it via `MUKKE_FAKE_BIN_DIR` and `MUKKE_*_URL`, using a port derived from `MUKKE_API_PORT` (API port + 100). No `page.route` for the ingest API.
- Album preview uses a new user-auth route `GET /api/v1/ingest/albums/{sourceId}` returning the album's tracks (title, artists, duration, track number, sourceId), reusing the existing `ytm-search album` output, with fake coverage, an integration test, `plan/api.md` and `just gen-api`.

## Verify

`scripts/wp-check W6` passes.
