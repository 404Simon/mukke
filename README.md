# mukke

Self-hosted music server and clients. The server owns the audio files, playlists, likes and listening history. It also downloads new music with tags, cover art, synced lyrics and ReplayGain. Clients exist for the web, the desktop (GPUI) and Android, and every client plays Eternal Jukebox mode on the device.

Status: planning. The v1 plan lives in [docs/v1](docs/v1/README.md). v1 contains the server and the web app.

## Layout

| Path | What it is |
| --- | --- |
| `crates/mukke-api` | API types shared by the server and the generated clients |
| `crates/mukke-server` | The server binary: library, streaming, downloads, sync, Connect |
| `crates/eternal-wasm` | WebAssembly bindings to `eternal-core` for the web app |
| `apps/web` | The web app: React, Vite, TanStack Router, Tailwind |
| `apps/desktop` | GPUI desktop app, after v1 |
| `apps/android` | Kotlin, Compose and Media3 app, after v1 |
| `docs/v1` | The v1 plan and its workpackages |
