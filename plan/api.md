# API contract

All routes start with `/api/v1`. Bodies are JSON with camelCase fields unless a route says otherwise. WP0 defines every DTO below in `crates/mukke-api` and registers every route with a stub that returns 501. The owning workpackage replaces the stub.

Roles in the tables: **V** is any viewer, guests included. **U** is a user or admin. **A** is an admin.

## Conventions

- IDs are UUIDv7 strings. Times are unix milliseconds in fields ending in `At`. Durations are milliseconds in fields ending in `Ms`.
- An error has the body `{ "error": { "code": "not_found", "message": "Track not found" } }`. The codes are `bad_request`, `unauthorized`, `forbidden`, `not_found`, `conflict`, `rate_limited`, `payload_too_large`, `not_implemented` and `internal`.
- A list endpoint takes `limit` (default 50, max 500) and `cursor`, and returns `{ items, nextCursor }`.
- A state-changing request from a cookie session must send `X-Mukke: 1`.
- Responses are compressed with zstd or gzip when the client accepts it.

## Entities

These DTOs appear in sync payloads and in detail responses.

```ts
Artist   { id, name, sortName, mbid?, artworkId?, createdAt, updatedAt }
Album    { id, title, sortTitle, artistId, year?, releaseType?, mbid?, artworkId?, createdAt, updatedAt }
Track    { id, albumId, artistIds: Id[], title, sortTitle, discNo, trackNo?, durationMs,
           format, sampleRate, channels, bitrate?, contentHash, artworkId?, hasLyrics,
           replayGain: { trackGain?, trackPeak?, albumGain?, albumPeak? },
           mbid?, isrc?, genre?, addedAt, updatedAt }
Playlist { id, name, description, createdAt, updatedAt }
PlaylistItem { id, playlistId, trackId, position, addedAt }
Like     { kind: "track" | "album" | "artist", itemId, createdAt }
User     { id, username, role: "admin" | "user" | "guest" }
Device   { id, name, client: "web" | "desktop" | "android", createdAt, lastSeenAt, current: boolean }
```

## Auth (S1)

| Method and path | Role | Body | Response |
| --- | --- | --- | --- |
| `POST /auth/login` | none | `{ username, password, deviceName, client }` | `{ user, device, token? }`. For `client: "web"` the token goes into the cookie instead of the body. |
| `POST /auth/guest` | none | `{ pin, deviceName, client }` | same as login, with role `guest` |
| `POST /auth/logout` | V | none | 204, deletes the current device |
| `GET /auth/me` | V | none | `{ user, device }` |
| `GET /auth/devices` | U | none | `Device[]` |
| `DELETE /auth/devices/{id}` | U | none | 204 |
| `POST /auth/password` | U | `{ currentPassword, newPassword }` | 204. Other devices stay logged in. |
| `GET /admin/users` | A | none | `User[]` |
| `POST /admin/users` | A | `{ username, password, role }` | `User` |
| `PATCH /admin/users/{id}` | A | `{ password?, role? }` | `User` |
| `DELETE /admin/users/{id}` | A | none | 204. The last admin cannot be deleted. |
| `GET /admin/guest-pins` | A | none | `GuestPin[]`: `{ id, label, createdAt, expiresAt?, revokedAt?, activeDevices }` |
| `POST /admin/guest-pins` | A | `{ label, expiresAt? }` | `GuestPin & { pin }`. The PIN appears only in this response. |
| `DELETE /admin/guest-pins/{id}` | A | none | 204, revokes the PIN and its devices |

## Library admin (S2)

| Method and path | Role | Body | Response |
| --- | --- | --- | --- |
| `POST /admin/scan` | A | `{ full?: boolean }` | 202, `ScanStatus` |
| `GET /admin/scan` | A | none | `ScanStatus`: `{ running, startedAt?, finishedAt?, filesSeen, filesChanged, errors: [{ path, message }] }` |

## Catalog (S4)

| Method and path | Role | Response |
| --- | --- | --- |
| `GET /tracks/{id}` | V | `Track` |
| `GET /albums/{id}` | V | `{ album: Album, artist: Artist, tracks: Track[] }` |
| `GET /artists/{id}` | V | `{ artist: Artist, albums: Album[], appearsOn: Album[] }` |
| `GET /search?q=&limit=` | V | `{ artists: Artist[], albums: Album[], tracks: Track[] }` |
| `GET /tracks/{id}/lyrics` | V | `{ synced: boolean, lines: [{ timeMs?, text }], source }`, or 404 |
| `GET /eternal/{contentHash}?key=` | V | 200 with the analysis JSON, or 404 |
| `PUT /eternal/{contentHash}?key=` | U | the analysis JSON, at most 8 MiB, answered with 204. Only a hash that exists in the library is accepted. |

## Media (S3)

| Method and path | Role | Response |
| --- | --- | --- |
| `GET /media/tracks/{id}/original?h=` | V | audio bytes, `Range` supported |
| `GET /media/tracks/{id}/transcode?profile=` | V | `audio/ogg` with Opus. Profiles: `opus-64`, `opus-128`, `opus-192`. |
| `GET /media/artwork/{id}?size=` | V | `image/webp`. Sizes: 96, 256, 512, 1024. |

## Sync (S5)

`GET /sync?since=<seq>&limit=<n>` for role V. `limit` defaults to 5,000 and is capped at 10,000.

```ts
SyncResponse {
  reset: boolean          // true: drop local data and call again with since=0
  changes: Change[]
  nextSince: number       // seq of the last change in this page
  hasMore: boolean
  serverSeq: number       // highest seq the server has
}
Change {
  seq: number
  entity: "artist" | "album" | "track" | "playlist" | "playlistItem" | "like"
  op: "upsert" | "delete"
  id: string              // entity ID, or "<kind>:<itemId>" for likes
  data?: Artist | Album | Track | Playlist | PlaylistItem | Like
}
```

## Playlists, likes, plays (S6)

| Method and path | Role | Body | Response |
| --- | --- | --- | --- |
| `POST /playlists` | U | `{ id?, name, description? }` | `Playlist` |
| `PATCH /playlists/{id}` | U | `{ name?, description? }` | `Playlist` |
| `DELETE /playlists/{id}` | U | none | 204 |
| `POST /playlists/{id}/items` | U | `{ trackIds, afterItemId?: Id \| null, itemIds?: Id[] }` | `PlaylistItem[]`. Without `afterItemId` the tracks go to the end. `null` puts them first. |
| `POST /playlists/{id}/items/move` | U | `{ itemIds, afterItemId: Id \| null }` | `PlaylistItem[]` |
| `POST /playlists/{id}/items/remove` | U | `{ itemIds }` | 204 |
| `PUT /likes/{kind}/{itemId}` | U | none | `Like` |
| `DELETE /likes/{kind}/{itemId}` | U | none | 204 |
| `POST /plays` | U | `{ trackId, startedAt, playedMs, completed }` | 204 |
| `GET /history?before=&limit=` | U | none | `{ items: [{ id, trackId, startedAt, playedMs, completed }], nextCursor }`, `before` is the previous `nextCursor` (`startedAt:id`) |
| `GET /stats/top?kind=&range=&limit=` | U | none | `[{ id, plays, playedMs }]`. `kind` is track, album or artist. `range` is 7d, 30d, 365d or all. |

Playlists and items belong to the caller. Another user's playlist returns 404.

## Ingest (S8)

| Method and path | Role | Body | Response |
| --- | --- | --- | --- |
| `GET /ingest/search?q=&kind=` | U | none | `IngestSearchResult[]` |
| `GET /ingest/albums/{sourceId}` | U | none | `IngestAlbumTrack[]`: `{ sourceId, title, artists, durationMs?, trackNumber? }` |
| `POST /ingest/jobs` | U | `{ source: IngestSource, playlistId?, force? }` | `IngestJob` |
| `POST /ingest/uploads` | U | multipart: `files[]`, `playlistId?`, `force?` | `IngestJob`. At most 2 GiB per request. |
| `GET /ingest/jobs?status=&limit=&cursor=` | U | none | page of `IngestJob` |
| `GET /ingest/jobs/{id}` | U | none | `IngestJob` |
| `POST /ingest/jobs/{id}/retry` | U | `{ force? }` | `IngestJob` |
| `DELETE /ingest/jobs/{id}` | U | none | 204. Cancels a queued or running job. Deletes a finished job. |
| `DELETE /ingest/jobs` | U | none | 204. Deletes every finished job the caller can see: their own, or all for an admin. |

```ts
IngestSearchResult { kind: "song" | "album", sourceId, title, artists: string[], album?, year?,
                     durationMs?, trackCount?, thumbnailUrl?, inLibrary?: { trackId?, albumId? } }
IngestSource = { type: "ytmusic", kind: "song" | "album", sourceId }
             | { type: "url", url }
             | { type: "upload" }
IngestJob { id, source, title, status, stage?, progress, error?, playlistId?,
            items: [{ id, title, status, trackId?, duplicateOf?, error? }], createdAt, updatedAt }
```

A song job takes its artists from YouTube Music, because yt-dlp lists songwriters as artists. A job with a target playlist also adds tracks it skipped as duplicates of library tracks, unless the playlist already has them.

`status` is one of `queued`, `running`, `done`, `failed`, `duplicate`, `cancelled`. `stage` is one of `resolve`, `download`, `match`, `tag`, `lyrics`, `replaygain`, `dedup`, `import`. A user sees only their own jobs. An admin sees all jobs.

## Ops (S9)

| Method and path | Role | Response |
| --- | --- | --- |
| `GET /healthz` | none | 200 `ok` when the database answers |
| `GET /metrics` | none, only from `MUKKE_TRUSTED_PROXIES` or loopback | Prometheus text |
| `GET /version` | none | `{ version, commit, eternalCoreVersion }` |

## WebSocket (S7)

`GET /api/v1/ws` upgrades with cookie or bearer auth. Frames are JSON objects with a `t` field. Queue items carry only IDs, so a full 10,000-item queue frame is about 500 KB; there is no frame size cap.

Client to server:

```ts
{ t: "hello", deviceId, client, canPlay: boolean }
{ t: "ping", id }
{ t: "state", positionMs, playing, volume, trackId?, eternal: { enabled } }    // active device only
{ t: "command", cmd: TransportCommand }                                        // relayed to the active device
{ t: "queue", baseVersion, op: QueueOp }
{ t: "transfer", toDeviceId, play: boolean }
{ t: "setMode", shuffle?, repeat?, eternal? }
```

Server to client:

```ts
{ t: "welcome", serverTime, session: Session | null, devices: OnlineDevice[], serverSeq }
{ t: "pong", id, serverTime }
{ t: "session", session }                  // after any session change
{ t: "devices", devices: OnlineDevice[] }  // presence changes
{ t: "command", cmd: TransportCommand }    // to the active device only
{ t: "activate", positionMs, play }        // this device became active
{ t: "deactivate" }                        // stop playback, another device took over
{ t: "conflict", session }                 // a queue op had a stale baseVersion
{ t: "changed", seq }                      // call /sync
{ t: "job", job: IngestJob }               // own jobs
{ t: "jobRemoved", id }                    // own jobs, after a delete
{ t: "scan", status: ScanStatus }          // admins only
{ t: "logout" }                            // the device was revoked
```

```ts
TransportCommand = { c: "play" } | { c: "pause" } | { c: "next" } | { c: "previous" }
                 | { c: "seek", positionMs } | { c: "setVolume", volume }
QueueOp = { op: "playQueue", trackIds, index, contextLabel? }
        | { op: "enqueue", trackIds, mode: "next" | "last" }
        | { op: "removeFromQueue", itemIds }
        | { op: "moveQueueItem", itemId, toIndex }
        | { op: "jump", index }
        | { op: "clear" }
OnlineDevice { id, name, client, canPlay, active }
```

Guests receive `welcome` with `session: null`, then only `changed` and `pong`. The server ignores any other frame from a guest.
