# M6: Data layer

## Owns

`apps/web/src/data/**`, `apps/web/src/api/client.ts`, `apps/web/src/features/library/hooks.ts`.

## Depends on

M0. M5 (wave 2) switches the pages to the hooks added here; do not edit pages.

## Tasks

1. **No full scans in `applyOne`** (PERF-03). Artist upsert and delete use `artistAlbums` and `artistTracks`; playlist delete uses `playlistItemsByPlaylist`.
2. **Batched persistence** (PERF-08). `applyPersistOperations` groups by table and calls `bulkPut` / `bulkDelete` in chunks of 500, inside the existing transaction, keeping the `since` meta write.
3. **Hydration stays chunked** (PERF-02). Dropped: emitting once after all chunks made the warm start wait for the whole library (54 ms → 635 ms). Hydration emits per chunk as P1 built it; the scoped caches below keep that cheap.
4. **Scoped subscriptions** (PERF-02, LIST-18). In `store.ts` keep a version counter per entity kind (`artists`, `albums`, `tracks`, `playlists`, `playlistItems`, `likes`, matching `Affected`) bumped in `emit` only for kinds with changes. Add `subscribeKinds(kinds, listener)` that fires only when one of those kinds changed. In `features/library/hooks.ts` add `useEntityVersion(...kinds)`; keep `useStoreVersion` for existing callers.
5. **Store caches** (PERF-02, PERF-04, PERF-11).
   - `getSortedTracks(sort, dir)` cached like `getAlbums`, invalidated only on track, artist or album changes, with the comparator copied from `sortTracks` in `features/library/logic.ts` into a new `data/sort.ts` (M5 later deletes its copy and imports this one). Hook `useSortedTracks(sort, dir)` in `hooks.ts`.
   - `getArtists("tracks")` already exists; add `artistCounts(id): { tracks: number; albums: number }` from the index set sizes, hook `useArtistCounts(id)` returning a cached object per id.
   - `getPlaylists()` cached, invalidated on playlist changes. Cache the items array per playlist (invalidate next to the existing id cache). Add `playlistSummary(id): { count: number; durationMs: number; artworkId: string | null }` cached per playlist, invalidated on its items or their tracks; hook `usePlaylistSummary(id)` in `store.ts` next to `usePlaylistItems`.
   - Every new getter returns the same object or array until its inputs change, so `useSyncExternalStore` does not loop.
6. **Search** (PERF-09, PERF-10). Search entity updates collect affected ids and apply them in 4 ms slices (`SLICE_MS`, as in `scheduleBuild`). A rebuild builds a new index and swaps it in when done; the old one keeps answering, so `fallbackQuery` runs only before the very first build. Incremental token updates insert and remove in the sorted token array by binary search instead of clearing `tokensSorted`. Sync yields (`setTimeout(0)`) between pages when `hasMore`.
7. **Startup without waiting on the network** (PERF-01). `bootSession()` stores the last `MeResponse` in `localStorage` (`mukke-me`). When a cached value exists, it sets `authenticated` from it immediately, resolves, and revalidates `/auth/me` in the background: a 401 clears the cache and sets `anonymous`; a network error keeps the cached session. `logout` and a failed login clear the cache. Without a cache it behaves as today, with a 5 s timeout.
8. **Fetch timeouts** (PERF-18). `client.ts`: a middleware gives every request without its own signal `AbortSignal.timeout(8000)`, except `/api/v1/sync` (30 s).
9. **WebSocket** (PERF-14). In `ws.ts`: a pong deadline (no pong 10 s after a ping → close and reconnect); on `visibilitychange` to visible and on `online`, ping at once and reconnect if the socket is not open or the deadline passed; while `document.hidden && !navigator.onLine`, do not schedule reconnects; backoff gets jitter (`delay * (0.5 + Math.random())`).

## Acceptance

- Unit tests in `src/data`: artist change touches only its albums and tracks; `bulkPut` called once per table per batch; one emit per hydration; `subscribeKinds(["likes"])` does not fire on a track change; `getSortedTracks` returns the same array across a like; cached session boot resolves without awaiting fetch; WS reconnects after a missed pong (fake timers).
- Existing `src/data` tests pass.

## Verify

`python3 scripts/wp-check M6` passes.
