# S9: Container, embedded web app, health, metrics, backup

## Owns

`crates/mukke-server/src/ops/**`, `docker/**`, `.github/workflows/release.yml`, `crates/mukke-server/tests/it/ops.rs`, migrations 0900 to 0999.

## Depends on

WP0.

## Tasks

1. Serve the built web app from the binary with rust-embed behind the cargo feature `embed-web`. Hashed files under `/assets/` get the immutable cache header. `index.html` gets `no-cache`. Any GET outside `/api` that matches no file returns `index.html`, so client routes work after a reload.
2. Security headers on HTML: a Content-Security-Policy that allows `self`, `blob:` for audio, `wasm-unsafe-eval` for the eternal module and nothing external. Add `X-Content-Type-Options: nosniff` and `Referrer-Policy: same-origin`.
3. `GET /healthz`, `GET /version`, `GET /metrics` from api.md. Metrics: request count and latency per route, open sockets, scan duration, ingest jobs per status, transcode cache size, database size.
4. Nightly backup at 03:30 server time: `VACUUM INTO '/data/backup/mukke.db.tmp'`, then an atomic rename to `mukke.db`.
5. Graceful shutdown on SIGTERM: stop accepting connections, let S7 persist sessions, let running ingest jobs finish their current stage for up to 20 s.
6. `docker/Dockerfile`: multi-stage. Build the web app with pnpm and the WASM module with wasm-pack, build the server with `embed-web`, then a Debian slim runtime with ffmpeg, rsgain, chromaprint (`fpcalc`), Python with a uv-managed venv for yt-dlp and ytmusicapi. Run as UID 1000. `HEALTHCHECK` on `/api/v1/healthz`.
7. `docker/compose.example.yml` for xmg: the `pangolin` external network, volumes `./data:/data` and `./music:/music`, the variables from architecture.md, no published ports.
8. Release workflow: build and push `ghcr.io/404simon/mukke:<tag>` and `:latest` on tags, for linux/amd64.

## Acceptance

- `docker build` succeeds and the image is under 600 MB.
- In the container, `ffmpeg`, `rsgain`, `fpcalc`, `yt-dlp` and `ytm-search` all run.
- Reloading `/albums/<id>` in the browser loads the app, and `/api/v1/does-not-exist` returns the JSON 404.
- The backup file opens with `sqlite3` and passes `PRAGMA integrity_check`.

## Verify

`scripts/wp-check S9` passes.
