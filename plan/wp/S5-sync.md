# S5: Sync log and sync endpoint

## Owns

`crates/mukke-server/src/sync/**`, `crates/mukke-server/tests/it/sync.rs`, migrations 0500 to 0599.

## Depends on

WP0. Tests write entities and changes directly.

## Tasks

1. `sync::load_entities(db, entity, ids)`: load the current DTOs of many entities in one query per entity kind. Tracks include their `artistIds` in order. Use `json_group_array` or a second query, whichever is faster on the benchmark.
2. `GET /sync`: read the changes after `since` that the viewer may see (library changes for everyone, user changes only for their owner), up to `limit`, then load their data per kind. Return `reset: true` if `since` is above 0 and below `sync_min_seq`; `since=0` always gets the full current state.
3. Serialize the response without building it twice in memory. Stream the JSON array if that keeps the budget.
4. Compaction task: once a day, delete delete-tombstones older than 90 days and update `sync_min_seq`.
5. Benchmark under `benches/` or as an ignored test: generate 20,000 tracks, 2,000 albums, 800 artists, 50 playlists with 3,000 items, and measure `since=0`.

## Acceptance

- Meets the budgets: `since=0` for 20,000 tracks in under 400 ms server time and under 1.5 MB with zstd.
- Tests: a guest gets library changes and no user changes, user A never sees user B's playlists or likes, a delete arrives as a tombstone, paging returns every change exactly once, and an old `since` gets `reset`.

## Verify

`scripts/wp-check S5` passes.
