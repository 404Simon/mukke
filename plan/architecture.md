# Architecture

## Components

```
browser ──HTTPS──> Pangolin (ionos VPS) ──tunnel──> xmg: mukke container :4747
                                                     ├─ axum: /api/v1/*, /api/v1/ws, web app assets
                                                     ├─ SQLite /data/mukke.db
                                                     ├─ /music (audio files, read-write)
                                                     └─ ffmpeg, yt-dlp, rsgain, fpcalc, python helper
```

One container runs one Rust binary, `mukke-server`. The binary embeds the built web app and serves it on the same origin as the API. Pangolin forwards a 404simon.de subdomain to it without SSO. mukke handles login itself.

## Repository

```
Cargo.toml                 workspace
rust-toolchain.toml        pinned stable toolchain
justfile
crates/
  mukke-api/               DTOs, WebSocket messages, error body. serde + utoipa. No server dependencies.
  mukke-server/
    migrations/            sqlx migrations
    src/
      main.rs              CLI: `serve`, `openapi`
      app.rs               AppState, router assembly            (WP0)
      config.rs            environment config                   (WP0)
      db.rs  id.rs  time.rs  error.rs  changes.rs  bus.rs       (WP0)
      auth/                extractors (WP0), login, users, PINs (S1)
      library/             scanner, importer, watcher, layout   (S2)
      media/               streaming, transcoding, artwork      (S3)
      catalog/             detail routes, search, lyrics, eternal store (S4)
      sync/                sync endpoint, change log compaction (S5)
      playlists/           playlists, likes, plays, stats       (S6)
      realtime/            WebSocket hub, Connect sessions      (S7)
      ingest/              download jobs, external clients      (S8)
      ops/                 health, metrics, backup, web assets  (S9)
    tests/                 integration tests, one file per module
    fixtures/              small tagged audio files for tests
  eternal-wasm/            wasm-bindgen wrapper around eternal-core (W2)
apps/web/                  the web app (W1 to W8)
tools/ytm-search/          Python helper around ytmusicapi (S8)
docker/                    Dockerfile, compose example (S9)
```

## Configuration

All settings come from environment variables.

| Variable | Default | Meaning |
| --- | --- | --- |
| `MUKKE_BIND` | `0.0.0.0:4747` | Listen address |
| `MUKKE_DATA_DIR` | `/data` | Database, artwork, caches, backups |
| `MUKKE_MUSIC_DIR` | `/music` | Audio library, written by the importer |
| `MUKKE_PUBLIC_URL` | none | External URL, used for cookies and links |
| `MUKKE_ADMIN_USERNAME`, `MUKKE_ADMIN_PASSWORD` | none | Create the first admin if the users table is empty |
| `MUKKE_TRUSTED_PROXIES` | `172.16.0.0/12` | CIDRs whose `X-Forwarded-For` header is trusted |
| `MUKKE_COOKIE_SECURE` | `true` | Set to `false` for plain HTTP during development |
| `MUKKE_TRANSCODE_CACHE_GB` | `20` | Size cap of the transcode cache |
| `MUKKE_INGEST_WORKERS` | `2` | Parallel download jobs |
| `MUKKE_YTDLP_AUTO_UPDATE` | `true` | Update yt-dlp at start and every 24 hours |
| `MUKKE_LOG` | `info` | tracing filter |
| `MUKKE_LOGIN_LIMIT` | `5` | logins per minute per IP, 6 times that globally |

Data directory:

```
/data/mukke.db             SQLite, WAL mode
/data/artwork/<hash>.<ext> original artwork, content addressed
/data/cache/artwork/       resized WebP files
/data/cache/transcode/     Ogg Opus transcodes, LRU by size
/data/ingest/<job-id>/     temporary download folders
/data/backup/mukke.db      nightly `VACUUM INTO` copy for restic
```

## Rust stack

axum, tokio, tower-http (compression with zstd and gzip, tracing, request IDs), sqlx with SQLite, utoipa and utoipa-axum, serde, argon2, blake3, sha2, uuid v7, lofty for tags, symphonia for duration and format probing, image and fast_image_resize plus the `webp` crate for artwork, notify for the file watcher, reqwest with rustls, rust-embed for the web app, metrics with the Prometheus exporter, tracing. WP0 pins every version.

SQLite opens with `journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5000`. The pool has one writer connection and several readers. Every write goes through the writer, which avoids `SQLITE_BUSY` under load.

## IDs and time

- `Id` is a UUIDv7. SQLite stores it as a 16-byte BLOB. JSON carries it as the canonical hyphenated string.
- Clients may generate IDs for playlists and playlist items, so the Android app can create them offline later.
- Times are `i64` unix milliseconds. JSON fields that hold a time end in `At`.
- `contentHash` is the BLAKE3 hash of the file's bytes, as 64 hex characters in JSON.

## Schema

WP0 creates this in `crates/mukke-server/migrations/0001_init.sql`. Later migrations only add.

```sql
CREATE TABLE users (
  id BLOB PRIMARY KEY,
  username TEXT NOT NULL UNIQUE COLLATE NOCASE,
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('admin', 'user')),
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE guest_pins (
  id BLOB PRIMARY KEY,
  label TEXT NOT NULL,
  pin_hash TEXT NOT NULL,          -- argon2
  pin_lookup BLOB NOT NULL UNIQUE, -- HMAC-SHA256 of the PIN with a server secret, for lookup
  created_by BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER,
  revoked_at INTEGER,
  created_at INTEGER NOT NULL
);

CREATE TABLE devices (
  id BLOB PRIMARY KEY,
  user_id BLOB REFERENCES users(id) ON DELETE CASCADE,
  guest_pin_id BLOB REFERENCES guest_pins(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  client TEXT NOT NULL CHECK (client IN ('web', 'desktop', 'android')),
  token_hash BLOB NOT NULL UNIQUE, -- SHA-256 of the token
  created_at INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL,
  expires_at INTEGER,
  CHECK ((user_id IS NULL) <> (guest_pin_id IS NULL))
);

CREATE TABLE artwork (
  id BLOB PRIMARY KEY,
  hash BLOB NOT NULL UNIQUE,       -- BLAKE3 of the image bytes
  mime TEXT NOT NULL,
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);

CREATE TABLE artists (
  id BLOB PRIMARY KEY,
  name TEXT NOT NULL,
  sort_name TEXT NOT NULL,
  match_key TEXT NOT NULL UNIQUE,  -- MBID if known, else normalized name
  mbid TEXT,
  artwork_id BLOB REFERENCES artwork(id) ON DELETE SET NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE albums (
  id BLOB PRIMARY KEY,
  title TEXT NOT NULL,
  sort_title TEXT NOT NULL,
  artist_id BLOB NOT NULL REFERENCES artists(id),
  year INTEGER,
  release_type TEXT,               -- album, single, ep, compilation, other
  match_key TEXT NOT NULL UNIQUE,  -- MBID if known, else artist key + normalized title
  mbid TEXT,
  artwork_id BLOB REFERENCES artwork(id) ON DELETE SET NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE tracks (
  id BLOB PRIMARY KEY,
  album_id BLOB NOT NULL REFERENCES albums(id),
  title TEXT NOT NULL,
  sort_title TEXT NOT NULL,
  disc_no INTEGER NOT NULL DEFAULT 1,
  track_no INTEGER,
  duration_ms INTEGER NOT NULL,
  path TEXT NOT NULL UNIQUE,       -- relative to MUKKE_MUSIC_DIR
  size INTEGER NOT NULL,
  mtime INTEGER NOT NULL,
  content_hash BLOB NOT NULL,
  format TEXT NOT NULL,            -- mp3, opus, flac, m4a, ogg
  sample_rate INTEGER NOT NULL,
  channels INTEGER NOT NULL,
  bitrate INTEGER,
  rg_track_gain REAL, rg_track_peak REAL, rg_album_gain REAL, rg_album_peak REAL,
  mbid TEXT,
  isrc TEXT,
  genre TEXT,
  has_lyrics INTEGER NOT NULL DEFAULT 0,
  artwork_id BLOB REFERENCES artwork(id) ON DELETE SET NULL,
  added_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX tracks_album ON tracks(album_id, disc_no, track_no);
CREATE INDEX tracks_hash ON tracks(content_hash);

CREATE TABLE track_artists (
  track_id BLOB NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  artist_id BLOB NOT NULL REFERENCES artists(id),
  position INTEGER NOT NULL,
  PRIMARY KEY (track_id, position)
);
CREATE INDEX track_artists_artist ON track_artists(artist_id);

CREATE TABLE lyrics (
  track_id BLOB PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
  synced INTEGER NOT NULL,
  body TEXT NOT NULL,              -- LRC text if synced, plain text otherwise
  source TEXT NOT NULL,            -- sidecar, embedded, lrclib
  updated_at INTEGER NOT NULL
);

CREATE VIRTUAL TABLE search_fts USING fts5(
  kind UNINDEXED, entity_id UNINDEXED, text,
  tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE playlists (
  id BLOB PRIMARY KEY,
  owner_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE playlist_items (
  id BLOB PRIMARY KEY,
  playlist_id BLOB NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
  track_id BLOB NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  position TEXT NOT NULL,          -- fractional index, sorts as a string
  added_at INTEGER NOT NULL,
  UNIQUE (playlist_id, position)
);

CREATE TABLE likes (
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('track', 'album', 'artist')),
  item_id BLOB NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, kind, item_id)
);

CREATE TABLE plays (
  id BLOB PRIMARY KEY,
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  track_id BLOB NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  device_id BLOB REFERENCES devices(id) ON DELETE SET NULL,
  started_at INTEGER NOT NULL,
  played_ms INTEGER NOT NULL,
  completed INTEGER NOT NULL
);
CREATE INDEX plays_user_time ON plays(user_id, started_at);

CREATE TABLE playback_sessions (
  user_id BLOB PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  version INTEGER NOT NULL,
  state TEXT NOT NULL,             -- JSON of the Session DTO without device presence
  updated_at INTEGER NOT NULL
);

CREATE TABLE eternal_analyses (
  content_hash BLOB NOT NULL,
  analysis_key TEXT NOT NULL,      -- eternal-core version and analysis options
  data BLOB NOT NULL,              -- zstd-compressed JSON
  size INTEGER NOT NULL,
  uploaded_by BLOB REFERENCES users(id) ON DELETE SET NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (content_hash, analysis_key)
);

CREATE TABLE ingest_jobs (
  id BLOB PRIMARY KEY,
  user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  source TEXT NOT NULL,            -- JSON of IngestSource
  playlist_id BLOB REFERENCES playlists(id) ON DELETE SET NULL,
  status TEXT NOT NULL,            -- queued, running, done, failed, duplicate, cancelled
  stage TEXT,
  progress REAL NOT NULL DEFAULT 0,
  title TEXT NOT NULL,
  error TEXT,
  attempts INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX ingest_jobs_user ON ingest_jobs(user_id, created_at);

CREATE TABLE ingest_job_items (
  id BLOB PRIMARY KEY,
  job_id BLOB NOT NULL REFERENCES ingest_jobs(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  title TEXT NOT NULL,
  status TEXT NOT NULL,
  track_id BLOB REFERENCES tracks(id) ON DELETE SET NULL,
  duplicate_of BLOB REFERENCES tracks(id) ON DELETE SET NULL,
  error TEXT
);

CREATE TABLE changes (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  entity TEXT NOT NULL,            -- artist, album, track, playlist, playlistItem, like
  entity_id TEXT NOT NULL,         -- hyphenated Id, or "<kind>:<itemId>" for likes
  op TEXT NOT NULL CHECK (op IN ('upsert', 'delete')),
  user_id BLOB,                    -- NULL for library entities, owner for user entities
  at INTEGER NOT NULL
);
CREATE UNIQUE INDEX changes_entity ON changes(entity, entity_id);

CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
```

## Sync

The `changes` table holds at most one row per entity. `changes::record(tx, entity, id, op, user_id)` deletes the entity's previous row and inserts a new one with a higher `seq`. The table therefore has one row per live entity plus tombstones for deleted ones.

- A client stores the highest `seq` it has applied and calls `GET /api/v1/sync?since=<seq>`. The server returns the changes after that `seq` in pages of 5,000. Each change carries the entity's current data, or nothing for a delete.
- Library entities have `user_id` NULL and go to every viewer, guests included. Playlists, playlist items and likes go only to their owner.
- S5 deletes tombstones older than 90 days and stores the oldest kept `seq` in `settings` as `sync_min_seq`. A client whose `since` is lower than that gets `reset: true` and syncs again from 0.
- After each committed write, the writer publishes `Event::Changed { seq, user_id }` on the bus. S7 forwards it to the WebSocket clients that should see it, and the client then calls `/sync`.

## Auth

- Tokens are 32 random bytes in base64url with the prefix `mk_`. The database stores only their SHA-256 hash in `devices.token_hash`. One token belongs to one device.
- The web app gets the token in the `mukke_session` cookie, which is `HttpOnly`, `Secure` and `SameSite=Lax`. Other clients send `Authorization: Bearer mk_...`.
- Every state-changing request from a cookie session must carry the header `X-Mukke: 1`. A cross-site form cannot set that header, which blocks CSRF.
- Roles: `admin`, `user`, `guest`. A guest device belongs to a guest PIN, and revoking or expiring the PIN logs every guest device out.
- Guests can read the library, sync it, stream, fetch artwork and lyrics, and read eternal analyses. Every other route returns 403 for guests.
- PINs have 8 digits. Login attempts are limited per client IP to 5 per minute and globally to 30 per minute. The IP comes from `X-Forwarded-For` only if the direct peer is in `MUKKE_TRUSTED_PROXIES`.
- WP0 implements the extractors: `Viewer` (any role), `UserAuth` (user or admin) and `AdminAuth`. S1 implements login, logout, user management and PINs.

## Library

### Files on disk

The importer writes files to this layout, relative to `MUKKE_MUSIC_DIR`:

```
<Album Artist>/<Album> (<Year>)/<NN> - <Title>.<ext>          one disc
<Album Artist>/<Album> (<Year>)/<D>-<NN> - <Title>.<ext>      several discs
<Album Artist>/<Album> (<Year>)/cover.jpg
<Album Artist>/<Album> (<Year>)/<NN> - <Title>.lrc            synced lyrics
```

Path segments replace `/` with `⧸` (U+29F8), drop control characters, trim trailing dots and spaces, and are cut to 120 bytes at a character boundary. A single without an album becomes an album with `release_type = single`.

### Scanner

- A scan walks the music folder and skips files whose size and mtime match the database.
- For a new or changed file it reads tags with lofty, probes duration and format with symphonia, hashes the content with BLAKE3, finds or creates the artists and album by `match_key`, and upserts the track. It writes `search_fts` rows and records changes in the same transaction.
- Rename detection: a missing path and a new path with the same `content_hash` in the same scan keep the track's `id`, so playlists, likes and plays survive a move.
- Lyrics come from a sidecar `.lrc` first, then from embedded tags (USLT, SYLT, LYRICS).
- Artwork comes from an embedded picture first, then from `cover.*` or `folder.*` in the album folder.
- A watcher (notify, 5 s debounce) scans changed folders. A full scan runs at start and every 24 hours.
- `library::import_file(path) -> Id` scans a single file synchronously. The ingest pipeline uses it so a job ends with the new track's ID.

## Media

- `GET /api/v1/media/tracks/{id}/original` serves the file with range support. The ETag is the content hash. A request that carries `?h=<contentHash>` gets `Cache-Control: public, max-age=31536000, immutable`.
- `GET /api/v1/media/tracks/{id}/transcode?profile=opus-64|opus-128|opus-192` returns Ogg Opus from ffmpeg. The first request streams ffmpeg's output while writing it to the cache. Later requests read the cached file with range support. Concurrent requests for the same file and profile share one ffmpeg process.
- `GET /api/v1/media/artwork/{id}?size=96|256|512|1024` returns WebP at the requested width, cached on disk, immutable.

## Ingest

A job runs these stages:

1. **resolve**: turn the source into a list of items. A YouTube Music song is one item. An album is its track list. A URL is whatever yt-dlp lists.
2. **download**: `yt-dlp -f bestaudio`, remux without re-encoding into Ogg Opus or M4A. An upload skips this stage.
3. **match**: query MusicBrainz for the recording and release using artist, title, album and duration within 3 s, at one request per second. Without a confident match, the job keeps the source metadata.
4. **tag**: write tags with lofty, embed the cover from the Cover Art Archive or the source thumbnail, and write `cover.jpg` into the album folder.
5. **lyrics**: query lrclib's `/api/get` with artist, title, album and duration, then its search. Write a `.lrc` sidecar.
6. **replaygain**: run `rsgain custom -s i` on the files, in album mode when the job is an album.
7. **dedup**: compare against the library by content hash, by MBID, then by normalized artist, title and duration within 2 s. A duplicate item ends with status `duplicate` and `duplicate_of` unless the job has `force: true`.
8. **import**: move the files to their final path, call `library::import_file`, and append the tracks to the job's playlist if it has one.

Search uses the Python helper `tools/ytm-search`, which wraps ytmusicapi and prints JSON. The container already has Python for yt-dlp. Every stage reports progress on the bus as `Event::Job`. A failed job keeps its temp folder for 24 hours and can be retried.

## Connect

Each user has one playback session. The server owns the queue, and the active device owns the transport (position, playing, volume).

```
Session {
  version: number                 increases on every change
  activeDeviceId: Id | null
  queue: { items: [{ id, trackId }], index: number, contextLabel: string | null }
  positionMs: number              at positionAt
  positionAt: number              server time
  playing: boolean
  shuffle: boolean
  repeat: "off" | "all" | "one"
  eternal: { enabled: boolean }
  volume: number                  0 to 1
}
```

- Clients open `/api/v1/ws` and send `hello` with their device ID. The server replies with `welcome`, which carries the server clock, the session and the list of online devices.
- Queue edits (`playQueue`, `enqueue`, `removeFromQueue`, `moveQueueItem`) go to the server with the session version they are based on. The server applies them, increases the version and broadcasts the session. A stale version returns `conflict` with the current session.
- Transport commands (`play`, `pause`, `seek`, `next`, `previous`, `setVolume`) are relayed to the active device. The active device applies them and publishes `state`.
- The active device publishes `state` on every transport change and every 10 s while playing. Other devices extrapolate the position from `positionMs`, `positionAt` and the clock offset.
- `transfer` makes another device active. The server tells the old device to stop and the new one to start at the extrapolated position.
- The server persists the session to `playback_sessions` at most every 2 s, and right away on queue changes. If the active device disconnects, the session keeps `playing = false` and the last position, so any device can resume.
- A handoff during eternal mode continues in normal playback on the new device. Eternal mode then starts again from the new device's own analysis, with its own random path.
- Guests have no session. Their queue lives only in the browser.

## Web client

- **Contract.** `just gen-api` turns the server's OpenAPI JSON into `schema.d.ts`. `openapi-fetch` uses it, so every call is typed.
- **Library store.** An in-memory normalized store holds artists, albums, tracks, playlists, playlist items and likes in `Map`s, with indexes like album to tracks. IndexedDB persists it as one JSON snapshot per entity kind, rewritten for the kinds each sync page touches and never including unconfirmed optimistic changes; parsing one blob per kind is about 25 times faster than reading rows. On start the app loads the snapshot in one transaction, fills the store once, renders the library views, then syncs. Components read through selector hooks built on `useSyncExternalStore`, so a change to one track re-renders only what shows that track.
- **Search.** An in-memory prefix index over folded tokens (lowercase, no diacritics) of titles, artists and albums. It answers in under 8 ms for 20,000 tracks. Server search exists for other clients and as a fallback.
- **One device per browser.** The tab that holds the Web Lock `mukke-device` is the device. It opens the WebSocket and plays audio. Other tabs show "mukke is open in another tab" with a button to move it there.
- **Audio.** See [W2](wp/W2-web-audio.md). Tracks up to 15 minutes are decoded into an `AudioBuffer`, which allows exact gapless playback, crossfade and eternal mode. The current track is decoded only when crossfade or eternal mode needs it; otherwise it plays from the element and only the prefetched next track is decoded, under a byte budget. Longer tracks play through an `<audio>` element without eternal mode.
- **Eternal.** `crates/eternal-wasm` wraps `eternal-core` for the browser. Analysis runs in a Web Worker. The result is cached in IndexedDB and on the server under the content hash and an analysis key, which is made of the `eternal-core` version and the analysis options.
