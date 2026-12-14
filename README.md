# mukke

Self-hosted music server with web, desktop and Android clients.

The server owns the audio files, the metadata, and each user's playlists, likes, history and playback session. It downloads songs and albums from YouTube Music or any URL yt-dlp supports, and accepts uploads. Every file gets MusicBrainz tags, cover art, synced lyrics from lrclib and ReplayGain. Every client plays Eternal Jukebox mode on the device, and Connect moves playback between devices.

v1 is the server and the web app. The plan lives in [plan/](plan/README.md) until v1 ships.

## Layout

| Path | Contents |
| --- | --- |
| `crates/mukke-api` | API types shared by the server and the generated clients |
| `crates/mukke-server` | The server: library, streaming, downloads, sync, Connect |
| `crates/eternal-wasm` | `eternal-core` compiled to WebAssembly for the web app |
| `apps/web` | React, Vite, TanStack Router, Tailwind |
| `tools/ytm-search` | ytmusicapi helper for download search |
| `docker` | Container image and compose example |
| `scripts/wp-check` | Ownership, comment and test gate for workpackage branches |

## Development

| Command | What it does |
| --- | --- |
| `just setup` | Git hooks and web dependencies, once per checkout |
| `just dev` | Server on :4747 with fixture music, Vite on :5173 |
| `just sqlx-prepare` | Regenerate .sqlx after changing a query |
| `just check` | fmt, clippy, tests, sqlx offline check, oxlint, tsc, vitest |
| `just test-e2e` | Playwright against the server with the web app embedded |
| `just gen-api` | TypeScript types from the server's OpenAPI output |
| `scripts/wp-check <id>` | The checks a workpackage pull request has to pass |

Development login: user `dev`, password `dev`.

## Running

```yaml
services:
  mukke:
    image: ghcr.io/404simon/mukke:latest
    environment:
      MUKKE_PUBLIC_URL: https://music.example.org
      MUKKE_ADMIN_USERNAME: admin
      MUKKE_ADMIN_PASSWORD: change-this-password
    volumes:
      - ./data:/data
      - ./music:/music
```

The admin variables only take effect when the database has no users. Back up `/music` and `/data/backup/mukke.db`. The server writes that file every night at 03:30.
