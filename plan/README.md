# mukke v1 plan

v1 ships the server and the web app. The desktop and Android apps follow after v1 and use the same API.

## Goals

- One server on xmg owns the audio files, the metadata, every user's playlists, likes and history, and the playback session of every user.
- Users download new songs and albums from the web app. Each file arrives with MusicBrainz tags, cover art, synced lyrics from lrclib and ReplayGain values.
- The web app loads the whole library's metadata once, then keeps it in sync, so browsing and search do not wait on the network.
- Playback is gapless, applies ReplayGain, and supports Eternal Jukebox mode, which runs in the browser.
- Connect: every client of a user sees the same playback session and can control it or take it over.
- Several users share one library. Each user has their own playlists, likes and history. Admins create guest PINs, and a guest can browse and play but not change anything.

## Not in v1

- Desktop and Android apps.
- Soulseek, Deezer or Qobuz sources. v1 has YouTube Music search, URL import through yt-dlp, and file upload.
- Tag editing in the UI.
- Shared or collaborative playlists between users.
- Party mode or wish lists in the style of Mach-Mukke.
- Server-side audio analysis: similarity radio, CLAP embeddings, stems.
- Scrobbling to Last.fm or ListenBrainz. The server keeps its own history.
- Importing the old library, playlists or Navidrome history. v1 starts with an empty library.

## Documents

- [architecture.md](architecture.md): components, schema, sync, auth, media, ingest, Connect, web client internals.
- [api.md](api.md): every HTTP route and WebSocket message.
- [web-ui.md](web-ui.md): the visual language and UI techniques, taken from T3 Code.
- [wp/](wp): one file per workpackage.

## Workpackages

WP0 defines the contract: every DTO, every route as a stub, the full schema, the event bus and the test harness. After WP0, each workpackage owns a disjoint set of paths, so agents can work in parallel without merge conflicts.

| ID | Name | Phase | Depends on | Migration range |
| --- | --- | --- | --- | --- |
| [WP0](wp/WP0-foundation.md) | Foundation and contract | 0 | none | 0001 |
| [S1](wp/S1-auth.md) | Auth, users, devices, guest PINs | 1 | WP0 | 0100 to 0199 |
| [S2](wp/S2-library.md) | Library scanner and importer | 1 | WP0 | 0200 to 0299 |
| [S3](wp/S3-media.md) | Streaming, transcoding, artwork | 1 | WP0 | 0300 to 0399 |
| [S4](wp/S4-catalog.md) | Catalog reads, search, lyrics, eternal store | 1 | WP0 | 0400 to 0499 |
| [S5](wp/S5-sync.md) | Sync log and sync endpoint | 1 | WP0 | 0500 to 0599 |
| [S6](wp/S6-playlists.md) | Playlists, likes, plays, stats | 1 | WP0 | 0600 to 0699 |
| [S7](wp/S7-realtime.md) | WebSocket hub and Connect sessions | 1 | WP0 | 0700 to 0799 |
| [S8](wp/S8-ingest.md) | Downloads and uploads | 1 | WP0 | 0800 to 0899 |
| [S9](wp/S9-ops.md) | Container, embedded web app, health, metrics, backup | 1 | WP0 | 0900 to 0999 |
| [W1](wp/W1-web-shell.md) | Web shell, auth, data layer | 1 | WP0 | none |
| [W2](wp/W2-web-audio.md) | Web audio engine and eternal mode | 1 | WP0 | none |
| [W3](wp/W3-web-library.md) | Library and search UI | 2 | W1, W2, S4, S5 | none |
| [W4](wp/W4-web-player.md) | Player UI, queue, lyrics, eternal view | 2 | W1, W2, S3, S4 | none |
| [W5](wp/W5-web-playlists.md) | Playlists, likes, history UI | 2 | W1, S6 | none |
| [W6](wp/W6-web-ingest.md) | Downloads UI | 2 | W1, S8 | none |
| [W7](wp/W7-web-connect.md) | Connect client and device picker | 2 | W1, W2, S7 | none |
| [W8](wp/W8-web-admin.md) | Settings and admin UI | 2 | W1, S1, S2 | none |
| [P1](wp/P1-warm-start.md) | Warm start under 300 ms | 2 | W1, W3 | none |
| [I1](wp/I1-integration.md) | End-to-end tests, performance budgets, release | 3 | all | none |

Phase 1 runs 11 workpackages in parallel. Phase 2 workpackages start once their dependencies are merged, so W5 can start before W3 is done.

```mermaid
graph LR
  WP0 --> S1 & S2 & S3 & S4 & S5 & S6 & S7 & S8 & S9 & W1 & W2
  W1 --> W3 & W4 & W5 & W6 & W7 & W8
  W2 --> W3 & W4 & W7
  S4 --> W3 & W4
  S5 --> W3
  S3 --> W4
  S6 --> W5
  S8 --> W6
  S7 --> W7
  S1 --> W8
  S2 --> W8
  W3 & W4 & W5 & W6 & W7 & W8 & S9 --> I1
```

## Performance budgets

I1 measures these against a generated library of 20,000 tracks. Each workpackage that touches a budget checks it locally.

| Budget | Target |
| --- | --- |
| `GET /api/v1/sync?since=0`, 20,000 tracks, server time | under 400 ms |
| The same response on the wire with zstd | under 1.5 MB |
| Detail endpoints, p99 | under 10 ms |
| `GET /api/v1/search`, p99 | under 20 ms |
| Rescan of 2,000 unchanged files | under 2 s |
| Server memory when idle | under 80 MB RSS |
| Web app warm start to interactive, IndexedDB already filled | under 300 ms |
| Initial JS, gzipped, without the WASM module | under 250 KB |
| Local search per keystroke, 20,000 tracks | under 8 ms |
| Click to first sound on the LAN | under 150 ms |
| Gap between two tracks of a gapless album | 0 samples |

## Done for v1

- All workpackages merged, `just check` and `just test-e2e` pass.
- The container runs on xmg behind Pangolin and passes the I1 smoke test.
- Restic backs up the music folder and the nightly database copy to the Futro. That change lives in the `xmg.server` repo and is the cutover's first step.
