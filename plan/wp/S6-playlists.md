# S6: Playlists, likes, plays, stats

## Owns

`crates/mukke-server/src/playlists/**`, `crates/mukke-server/tests/it/playlists.rs`, migrations 0600 to 0699.

## Depends on

WP0.

## Tasks

1. Fractional indexing for `playlist_items.position`: base-62 keys that sort as strings, with a `between(a, b)` function. Unit tests for inserting at the start, the end, between neighbors, and 10,000 inserts at the same spot without growing past 60 characters. Rebalance a playlist when a key gets longer than that.
2. Playlist routes from api.md. A client may send `id` and `itemIds`. The server accepts them if they are valid UUIDv7 values that do not exist yet. Record a change for each playlist and item, with the owner as `user_id`.
3. `playlists::append_tracks`, the function S8 calls.
4. Likes: `PUT` is idempotent and `DELETE` of a missing like returns 204. The change ID is `<kind>:<itemId>`.
5. `POST /plays`: reject `playedMs` greater than the track duration plus 5 s. Plays are not synced.
6. `GET /history` with cursor paging by `started_at`.
7. `GET /stats/top` grouped by track, album or artist. A play counts for each artist of the track.

## Acceptance

- Tests for every route, the ownership checks (404 for another user's playlist), moving several items at once, deleting a track cascading to playlist items with delete changes, and stats over generated plays.
- Adding 500 tracks to a playlist in one request takes under 50 ms.

## Verify

`scripts/wp-check S6` passes.
