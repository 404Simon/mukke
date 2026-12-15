# Performance audit — data layer, startup, engine (mobile focus)

Summary: The bones are right (lazy routes, sliced search build, chunked IndexedDB hydration, debounced sync, capped WS backoff, rAF-to-DOM seek bar, lazy WASM worker), but the global store version fan-out makes whole-library work repeat per sync chunk, and startup waits on the network before first paint.
The audio engine is the biggest mobile risk: every track is downloaded twice (element + full decode), decoded PCM buffers have no byte budget, and playback waits on per-track metadata HTTP fetches the local store already has.
Sync applies 5,000-change pages and per-entity Dexie `put`s synchronously with search tokenization inline, so first sync is a long main-thread/IndexedDB slog on a mid-range phone.
Timers keep waking while paused (engine 50 ms tick, eternal scheduler, seek/lyrics rAF), and the WebSocket has no visibility/online handling or pong deadline, so sleep/wake and half-open connections degrade badly.
No service worker and no fetch timeouts anywhere: cold start on flaky network re-downloads the shell and can hang indefinitely despite the library already being in IndexedDB.

## Findings

- **ID**: PERF-01
- **Title**: First paint blocked on `/auth/me` network round-trip (no timeout) and route preload
- **Severity**: high
- **Where**: `apps/web/src/main.tsx:23-36`, `apps/web/src/data/session.ts:66-86`, `apps/web/src/api/client.ts:105-109`, `apps/web/src/routes/__root.tsx:50-58`
- **Problem**: `start()` awaits `Promise.all([preload, bootSession()])` before `createRoot(...).render(...)`. `bootSession()` awaits `api.GET("/api/v1/auth/me")` with no `AbortSignal`/timeout (the `openapi-fetch` client at `client.ts:105-109` sets no timeout), and `__root.tsx` renders only a spinner while `status === "loading"`. On a flaky phone network first paint is delayed by a full RTT at best and can hang indefinitely at worst, even though the library is available offline in IndexedDB. The awaited `preloadRoute` also serializes route-chunk download ahead of the shell.
- **Fix**: Render immediately in `main.tsx` (spinner/auth shell renders from Zustand state without awaiting the network), fire `bootSession()` without awaiting it, and wrap `/auth/me` (and other metadata calls) in `AbortSignal.timeout(5000)` in `client.ts` middleware/`api.ts`. Fire `preloadRoute` without awaiting.
- **Effort**: S
- **Desktop benefit**: yes — faster time-to-interactive on slow links everywhere.

- **ID**: PERF-02
- **Title**: Global store version re-sorts/rebuilds the whole library on every change and every hydration chunk
- **Severity**: high
- **Where**: `apps/web/src/data/store.ts:136-140,794-807`, `apps/web/src/features/library/hooks.ts:18-20`, `apps/web/src/features/library/TracksPage.tsx:21,29-39`, `apps/web/src/features/library/HomePage.tsx:121-124,152-161`, `apps/web/src/features/library/TrackList.tsx:363,368-393`, `apps/web/src/data/persist.ts:241-251`
- **Problem**: `emit()` notifies **all** `store.subscribe` listeners on any change; `useStoreValue` then re-runs every subscriber's selector. Pages built on `useStoreVersion()` (Tracks, Home, Artists, Search, TrackList) recompute `useMemo`s keyed on the version: TracksPage does `store.snapshot().tracks` (copies all six entity arrays, `store.ts:263-272`) plus `sortTracks` = O(n) `foldText` decoration + O(n log n) sort over all tracks. Hydration emits once per 400-row IDB chunk (`persist.ts:248-251`) and sync once per 5,000-change page, so a 20k-track library is re-sorted dozens of times during load. Cost: O(n log n) over the whole library per chunk/change, on the main thread.
- **Fix**: Cache sorted track IDs in the store (like `getAlbums`/`getArtists` caches at `store.ts:689-739`, invalidated only when tracks/artists/albums change), and replace `useStoreVersion` page subscriptions with granular `subscribeEntities` hooks that only bump when the affected kinds intersect what the page uses. At minimum, batch `loadChunk` emits during hydration instead of emitting per chunk to version subscribers.
- **Effort**: M
- **Desktop benefit**: yes — removes repeated full-library sorts during every sync.

- **ID**: PERF-03
- **Title**: Artist upsert/delete and playlist delete scan the entire library per change
- **Severity**: high
- **Where**: `apps/web/src/data/store.ts:344-356,378-388,419-430`
- **Problem**: In `applyOne`, an artist upsert/delete loops `for (const album of this.albums.values())` and `for (const track of this.tracks.values())`, and a playlist delete loops all `playlistItems.values()` — despite the store already maintaining `artistAlbums`, `artistTracks`, and `playlistItemsByPlaylist` indexes (`store.ts:99-107`). During a 5,000-change sync page containing many artists this is O(changes × library) ≈ O(n²) Map/set scans on the main thread.
- **Fix**: Replace those loops with the existing index sets: `this.artistAlbums.get(id)` / `this.artistTracks.get(id)` for artist fan-out and `this.playlistItemsByPlaylist.get(id)` for playlist delete. Three small line changes in `applyOne`.
- **Effort**: S
- **Desktop benefit**: yes — first sync and imports get dramatically faster.

- **ID**: PERF-04
- **Title**: Artists page "sort by track count" re-sorts with an array-building comparator; rows subscribe just to count
- **Severity**: high
- **Where**: `apps/web/src/features/library/ArtistsPage.tsx:36-38,67-76`, `apps/web/src/data/store.ts:654-656,724-739`
- **Problem**: The page ignores the store's cached `getArtists("tracks")` and instead sorts with a comparator calling `store.getArtistTracks(b.id).length` on **every comparison** — O(A log A) comparisons × building a `Track[]` (via `getTracks`, `store.ts:550-557`) each time, recomputed on every store version bump (`version` dep at line 76). Separately, every `ArtistRow` subscribes with `useArtistTracks` + `useArtistAlbums` only to render two counts. For ~2,000 artists this is tens of thousands of array allocations per resort, repeated per sync chunk while the page is mounted.
- **Fix**: Use `useArtists(sort)` directly (the `"tracks"` sort already exists and is cached in `getArtists`). Add an O(1) counts accessor (`artistTracks.get(id)?.size`, `artistAlbums.get(id)?.size`) — e.g. `useArtistCounts(id)` returning a cached `[tracks, albums]` pair — and use it in `ArtistRow`.
- **Effort**: S
- **Desktop benefit**: yes — Artists page sorting becomes a cached array read.

- **ID**: PERF-05
- **Title**: Decoded AudioBuffers held with no byte budget; 15-minute threshold allows ~346 MB per buffer
- **Severity**: high
- **Where**: `apps/web/src/audio/engine.ts:23,126-129,179-188,720-738,933-940`
- **Problem**: Tracks up to `LONG_TRACK_MS = 15 * 60 * 1000` are fully decoded. A 15 min stereo 48 kHz buffer is 900 × 48000 × 2 × 4 ≈ **346 MB**. `pruneBuffers()` retains by identity only (current + next scheduled + retiring + planned-next = up to 3 buffers) with no size cap; `decodedBytes()` exists but is only used in tests. On a mid-range phone (tab memory limit often 256 MB–1 GB shared with everything else) playing a long track, or a normal track plus its prefetch, can OOM-kill the tab. The compressed `ArrayBuffer` from `fetchAudio` also coexists with the decoded PCM during `decodeAudioData`.
- **Fix**: Add a byte budget in `pruneBuffers` using `decodedBytes()`: evict the planned-next/retiring buffer first when over budget (e.g. 128–192 MB), and lower the decode threshold for coarse pointers (e.g. element-only above ~5 min unless eternal is on). Keep current-track buffer always.
- **Effort**: M
- **Desktop benefit**: yes — prevents tab OOM on long tracks and endless albums on desktop too.

- **ID**: PERF-06
- **Title**: Every track ≤15 min is downloaded twice: `<audio>` element stream plus full fetch + decode
- **Severity**: high
- **Where**: `apps/web/src/audio/engine.ts:933-940,691-698`, `apps/web/src/audio/api.ts:48-57`
- **Problem**: `startTrack` always calls `startElement(...)` (streams via `<audio preload="auto">`) **and** `decodeCurrent(...)`, which does `fetchAudio` → `response.arrayBuffer()` (whole file in memory) → `decodeAudioData`. On mobile data this is 2× bytes, 2× radio wake time, and decode CPU contending with first playback/UI for every song — even when eternal mode is off and crossfade is 0, where the decoded swap buys nothing.
- **Fix**: Skip `decodeCurrent` when `!state.eternal.enabled && crossfadeSeconds === 0`; rely on the existing 30 s prefetch-decode of the *next* track (`prefetchNext`, `engine.ts:1238-1286`) for gapless. Keep decode-current when eternal/crossfade needs it.
- **Effort**: M
- **Desktop benefit**: yes — halves startup bytes/CPU for the common play path.

- **ID**: PERF-07
- **Title**: Playback waits on per-track metadata HTTP fetches; album-mode check issues sequential GETs for the queue
- **Severity**: high
- **Where**: `apps/web/src/audio/engine.ts:126-127,672-689,911,1427-1460`, callers at `engine.ts:236,278,314,330,924`
- **Problem**: `startTrack` awaits `resolveTrack(item.trackId)` — a `GET /tracks/{id}` — before any audio element is created, even though the library store already holds the `Track`. `refreshAlbumMode()` (called from `startTrack`, `setQueue`, `enqueue`, `removeFromQueue`, `moveQueueItem`) then sequentially `await`s `resolveTrack` for queue items until it finds a different album, firing metadata GETs in parallel with audio fetch/decode exactly at playback start. The `tracks`/`albumDetails` promise Maps (`engine.ts:126-127`) also retain every resolved track for the session, unbounded. On flaky networks this adds serial RTTs before first sound and burns bandwidth racing the audio download.
- **Fix**: Seed the engine cache from the local store (`store.getTrack(id)` in `HttpAudioApi.fetchTrack` or a starter cache populated at `playQueue` call sites that already have `Track` objects), compute album mode synchronously from cached tracks' `albumId` (0 network), and bound the promise caches (delete resolved entries beyond ~500 or store the resolved value LRU-style).
- **Effort**: M
- **Desktop benefit**: yes — removes a serial RTT from every first play.

- **ID**: PERF-08
- **Title**: Dexie persistence uses one `put`/`delete` per entity instead of `bulkPut`/`bulkDelete`
- **Severity**: high
- **Where**: `apps/web/src/data/persist.ts:65-118,279-291`
- **Problem**: `applyPersistOperations` pushes an individual `table.put(...)`/`delete(...)` promise per change; `applyChanges` wraps a whole 5,000-change sync page in one transaction but still issues 5,000 separate IDB put requests (plus per-op structured-clone overhead). On mobile IndexedDB this is the slowest part of first sync for a 20k-track library (20k puts across pages).
- **Fix**: Group operations by table inside `applyPersistOperations` and call `bulkPut(items)` / `bulkDelete(ids)` per table (chunked at ~500). Keep the single transaction and the `since` meta put.
- **Effort**: M
- **Desktop benefit**: yes — first sync and import application speed up everywhere.

- **ID**: PERF-09
- **Title**: Sync pages apply changes and search-index updates synchronously on the main thread, with no yielding
- **Severity**: medium
- **Where**: `apps/web/src/data/sync.ts:94-127`, `apps/web/src/data/store.ts:479-488`, `apps/web/src/data/search.ts:322-343`
- **Problem**: Each sync page calls `store.applyChanges(response.changes)` which synchronously applies up to 5,000 patches and emits; the search index's `subscribeEntities` listener then tokenizes every changed artist/album/track inline (`tokenize` → `foldText` NFKD normalize + regex split, `search.ts:35-51`) in the same call stack. There is no time-slicing or idle scheduling between pages (contrast the search *build* path, which slices at 4 ms, `search.ts:253-301`). On a phone a 5,000-change page = 5,000 applies + up to 5,000 tokenizations as one long task, competing with scroll/touch.
- **Fix**: Coalesce search entity updates: collect affected IDs per emit and process them in `requestIdleCallback`/time-sliced batches (reuse the `SLICE_MS` pattern from `scheduleBuild`). Yield between sync pages with `await new Promise(r => setTimeout(r, 0))` or idle callback when `hasMore`.
- **Effort**: M
- **Desktop benefit**: yes — sync stops janking scroll on desktop too.

- **ID**: PERF-10
- **Title**: Search falls back to O(n) tokenize-everything per keystroke while building; any single change forces a full token re-sort
- **Severity**: medium
- **Where**: `apps/web/src/data/search.ts:89,103,106-111,347-382`
- **Problem**: `put`/`removeKey` set `tokensSorted = null`, and the next `query()` re-sorts **all** unique tokens O(T log T). Worse, any full rebuild sets `ready = false` (`search.ts:240`), and while not ready every `search()` call runs `fallbackQuery`, which tokenizes every artist/album/track and sorts all hits — per keystroke, for the seconds the sliced build takes on a phone. The build itself snapshots all arrays (`store.snapshot()` copies six arrays, `search.ts:241`).
- **Fix**: Keep the index queryable during rebuilds (swap in the new index atomically when done instead of clearing `ready`), insert/remove single tokens into the sorted array via binary search on incremental updates, and debounce search inputs ~120 ms (with `startTransition`) in `SearchPage`/command palette.
- **Effort**: M
- **Desktop benefit**: yes — typing in search stops stalling on large libraries.

- **ID**: PERF-11
- **Title**: `getPlaylists()` re-sorts on every snapshot; per-playlist hooks rebuild arrays; playlists grid is not virtualized
- **Severity**: medium
- **Where**: `apps/web/src/data/store.ts:550-557,680-687,741-745`, `apps/web/src/features/playlists/SidebarPlaylists.tsx:29,152-154`, `apps/web/src/features/playlists/PlaylistsPage.tsx:15-16,100-104`, `apps/web/src/features/playlists/PlaylistPage.tsx:200`
- **Problem**: `getPlaylists()` has no cache (unlike albums/artists): every `getSnapshot` sorts all playlists. `getPlaylistItems`/`getTracks` build fresh arrays per selector call, and callers pass `items.map(...)` (new array each render). Because `emit()` notifies all subscribers, the always-mounted sidebar re-runs a selector + array build for **every** playlist row on **every** store change. `PlaylistsPage` also renders all playlist cards in a plain grid (each subscribing to items+tracks and loading a cover) instead of virtualizing like AlbumsPage.
- **Fix**: Cache `getPlaylists()` with invalidation only on playlist changes; cache the items array per playlist (invalidate in `indexPlaylistItemAdd/Remove` alongside the existing ID cache); expose `playlistItemCount(id)` (index-set size, O(1)) for sidebar/cards; virtualize the playlists grid with TanStack Virtual like `AlbumsPage`.
- **Effort**: M
- **Desktop benefit**: yes — sidebar stops doing O(playlists × items) work per keystroke-change.

- **ID**: PERF-12
- **Title**: Entry chunk eagerly pulls all feature extensions, player UI, connect controller, and Dexie
- **Severity**: medium
- **Where**: `apps/web/src/shell/extension.ts:24-26`, `apps/web/src/shell/layout.tsx:44`, `apps/web/src/routes/__root.tsx:4`, `apps/web/src/features/player/extension.ts:19-22`, `apps/web/src/features/connect/extension.ts:10`, `apps/web/src/features/connect/install.ts:20-44`, `apps/web/src/audio/player.ts:5`, `apps/web/src/data/session.ts:4-7`
- **Problem**: `import.meta.glob(..., { eager: true })` evaluates every `features/*/extension.ts` at module load; `layout.tsx:44` calls `loadExtensions()` at import time; `__root.tsx` statically imports `AppShell`, so even `/login` pays for PlayerBar/MiniPlayer (with menus/seek bar), `SidebarPlaylists`, `IngestHost`, and — via `connect/extension.ts:10` top-level `installConnectController()` — construction of a full `Engine`/`SessionController`. `audio/player.ts:5` constructs a `LocalController` at import, and `session.ts` statically imports the Dexie persistence layer. The vite budget plugin (`vite.config.ts:9-33`) caps entry+static imports at 250 KB gz but only after the fact.
- **Fix**: `lazy()` the PlayerBar/MiniPlayer slots (the DevicePicker slot in `connect/extension.ts:4-8` already shows the pattern), defer `installConnectController` until first authenticated state/first paint via dynamic import, lazy-create the active controller in `player.ts` on first use, and dynamic-import `./persist` in `session.ts` the same way `./search` already is (`session.ts:59`).
- **Effort**: M
- **Desktop benefit**: yes — login page and first paint shed code they don't use.

- **ID**: PERF-13
- **Title**: No route intent/viewport preload; sidebar and bottom-tab navigation bypass router links entirely
- **Severity**: medium
- **Where**: `apps/web/src/main.tsx:10`, `apps/web/src/shell/layout.tsx:187-201,519-528`, `apps/web/src/shell/preload.ts:39-47`
- **Problem**: `createRouter({ routeTree })` sets no `defaultPreload`, and the sidebar/bottom-tab items are plain `<a href>` with `onClick={router.history.push(...)}`, so TanStack's intent (hover/touchstart) and viewport preloading never apply. The custom `preloadRoute` only covers `/` and `/tracks` and is awaited before first render (PERF-01). Every other navigation downloads and parses its lazy chunk after the tap — on touch there is no hover to hide this.
- **Fix**: Switch nav items to TanStack `<Link preload="intent">` (intent fires on touchstart/press on mobile) or set `defaultPreload: "intent"` in `main.tsx` and call `router.preloadRoute` on `onPointerDown`/`onTouchStart`; preload the always-visible bottom-tab routes via `IntersectionObserver` once after first paint.
- **Effort**: S
- **Desktop benefit**: yes — navigations feel instant instead of spinner-on-tap.

- **ID**: PERF-14
- **Title**: WebSocket has no visibility/online handling, no pong deadline, and retries forever while offline/hidden
- **Severity**: medium
- **Where**: `apps/web/src/data/ws.ts:102,124-137,139-152,186-204` (no `visibilitychange`/`online`/`offline` listeners exist anywhere in `apps/web/src`)
- **Problem**: Reconnect is exponential 500 ms → 15 s cap (good) but: (1) there is no staleness check — `pingSentAt` timestamps are recorded but a missing pong never forces a reconnect, so a half-open socket after phone sleep/NAT timeout leaves the session silently stale until TCP gives up; (2) retries and the 20 s ping interval keep firing while the tab is backgrounded/offline; (3) on wake there is no immediate reconnect — worst case ~15 s + welcome + sync debounce. Connection `welcome` is what triggers catch-up sync (`sync.ts:160-162`), so a dead-but-"open" socket means missed `changed` events indefinitely.
- **Fix**: In `ws.ts`: add `visibilitychange` (on visible) and `online` listeners that ping immediately and force-reconnect if the oldest unanswered ping is >10 s old; pause reconnect attempts while `document.hidden && !navigator.onLine` (resume on visible/online); add jitter to the backoff (`delay * (0.5 + Math.random())`).
- **Effort**: M
- **Desktop benefit**: yes — laptop sleep/wake and network roaming recover the same way.

- **ID**: PERF-15
- **Title**: Engine 50 ms tick and eternal scheduler 100 ms interval run forever, including while paused
- **Severity**: medium
- **Where**: `apps/web/src/audio/engine.ts:26,413-422,631-652,1199-1209`, `apps/web/src/audio/eternal/scheduler.ts:56`
- **Problem**: `attachContext` starts `window.setInterval(() => this.tick(), 50)` once and it is cleared only in `destroy()` — which the singleton controllers never call in normal use. `tick()` early-returns when paused, but the timer still wakes the main thread 20×/s for the entire session, preventing idle/battery savings. Pausing suspends the `AudioContext` (`engine.ts:420`) but does not stop the eternal `EndlessScheduler`'s 100 ms interval (`scheduler.ts:56`), which keeps calling `fillQueue()` against a frozen clock.
- **Fix**: Start the tick interval on `play()`/when a next track is scheduled and clear it in `pause()` when nothing is scheduled; stop/restart the scheduler interval with engine pause state (or have `tick` skip entirely when `context.state !== "running"` and no promotion is pending).
- **Effort**: S
- **Desktop benefit**: yes — idle CPU/battery drop on desktop tabs too.

- **ID**: PERF-16
- **Title**: SeekBar and Lyrics rAF loops run at 60 fps while paused (and with no track loaded)
- **Severity**: medium
- **Where**: `apps/web/src/features/player/SeekBar.tsx:60-114`, `apps/web/src/features/player/LyricsPanel.tsx:70-101`, `apps/web/src/features/player/player-utils.ts:19-28`
- **Problem**: Both components start an unconditional `requestAnimationFrame` loop keyed only on `trackId` — SeekBar's loop calls `player.position()` every frame even when paused or when `trackId` is null (PlayerBar is always mounted). Lyrics additionally runs `findActiveLine`, a linear scan from line 0 (`player-utils.ts:19-28`), every frame. Browsers pause rAF in hidden tabs, but a visible paused phone screen still wakes the CPU 60×/s for no visual change, competing with scroll and charging the battery. This deviates from the plan's "pause the visualizer when hidden/idle" intent.
- **Fix**: Gate both loops on the `playing` selector (cancel rAF and paint once when paused; restart on play). In `findActiveLine`, binary-search or start from the last active index.
- **Effort**: S
- **Desktop benefit**: yes — idle tabs stop spinning a frame loop.

- **ID**: PERF-17
- **Title**: Connect activation polls every 10 ms for up to 8 s; session controller fans out a fresh state object on every engine event
- **Severity**: medium
- **Where**: `apps/web/src/features/connect/session-controller.ts:60-62,363-395,417-426,600-651`
- **Problem**: `waitForEngineTrack` polls `engine.getState()` + `engine.position()` every `ACTIVATION_POLL_MS = 10` ms for up to 8 s (800 iterations) on every handoff/reconnect activation. Separately, `handleEngineState` calls `refreshState()` **before** the signature dedupe check, and `computeState()` allocates a brand-new `PlayerState` (and, when inactive, a brand-new queue object via `toPlayerQueue`, lines 64-70) on every engine notification — including eternal beat ticks — waking every `usePlayerSelector` subscriber each time.
- **Fix**: Replace the 10 ms poll with an engine "track ready" promise/event (resolve when `trackId` matches and `durationMs > 0`), or back off 10 ms → 100 ms. In `handleEngineState`, compute the signature first and skip `refreshState()` when unchanged; reuse the previous queue object when inactive and items/index are unchanged.
- **Effort**: M
- **Desktop benefit**: yes — device handoff stops busy-polling and re-rendering.

- **ID**: PERF-18
- **Title**: No service worker / app-shell cache and no fetch timeouts — cold start on flaky network re-downloads everything and can hang
- **Severity**: medium
- **Where**: `apps/web/index.html:8-12`, `apps/web/src/api/client.ts:91-109`, `apps/web/src/audio/api.ts:21-30` (grep: no `serviceWorker`, `manifest`, `registerSW`, or workbox anywhere in `apps/web`)
- **Problem**: There is no service worker or web app manifest, so repeat cold visits depend entirely on HTTP cache behavior of the embedded server assets; offline, the app cannot boot at all even though the full library is in IndexedDB. No fetch path uses a timeout either (openapi-fetch client and `HttpAudioApi.json` set no signal), so a hung connection stalls metadata, sync pages, and lyrics indefinitely with no retry surface.
- **Fix**: Add a minimal service worker (network-first for HTML/`/auth/me`, cache-first for hashed JS/CSS and immutable artwork/audio URLs) served alongside the embedded assets; add `AbortSignal.timeout` (e.g. 8 s) to non-streaming metadata/sync/lyrics fetches in `client.ts` middleware and `audio/api.ts` `json()`.
- **Effort**: M
- **Desktop benefit**: yes — repeat visits load from local cache and recover from stalls.

- **ID**: PERF-19
- **Title**: Eternal preparation interleaves audio and JSON-encodes the graph on the main thread, next to a retained AudioBuffer
- **Severity**: medium
- **Where**: `apps/web/src/audio/eternal/analysis.ts:20-30,38-39,71`, `apps/web/src/audio/eternal/worker.ts:30`, `apps/web/src/audio/eternal/planner.ts:13`
- **Problem**: `interleave()` copies the full PCM into a new `Float32Array` with a JS frame×channel loop on the main thread before posting to the worker — for a 4 min stereo track ≈11.5M iterations plus a second ~92 MB allocation while the engine retains the `AudioBuffer` (PERF-05). The worker returns the prepared graph as a JSON string (`worker.ts:30`), parsed on the main thread (`analysis.ts:71`); symmetric `JSON.stringify` happens in the planner (`planner.ts:13`) and on eternal upload (`audio/api.ts:78`). Each is a long task + memory spike at exactly the moment eternal mode starts.
- **Fix**: Transfer the channel buffers to the worker and interleave there (or have WASM accept planar samples); parse/stringify the prepared graph inside the worker and structured-clone the object back. Keep the worker-transfer of the interleaved buffer once built.
- **Effort**: M
- **Desktop benefit**: yes — eternal start stops dropping frames on desktop too.

- **ID**: PERF-20
- **Title**: Upload progress fires a Zustand `set` + array map per file per XHR progress event
- **Severity**: low
- **Where**: `apps/web/src/features/ingest/store.ts:207-225`
- **Problem**: `xhr.upload.onprogress` loops all file ids and calls `updateUpload` per file; each call does `set({ uploads: state.uploads.map(...) })`, notifying every `useIngest` subscriber (UploadList re-renders, `UploadList.tsx:7`) — so one progress event with N files = N store sets + N renders, at XHR progress frequency (potentially many per second on fast networks).
- **Fix**: Build the next `uploads` array once per progress event (single `set` mapping all entries), and throttle/coalesce with rAF or a 100 ms timestamp check.
- **Effort**: S
- **Desktop benefit**: yes — large uploads stop re-rendering per progress tick.

- **ID**: PERF-21
- **Title**: Every artwork load runs a canvas 1×1 draw + `getImageData` average-color computation
- **Severity**: low
- **Where**: `apps/web/src/features/playlists/Cover.tsx:19-22,56-70`
- **Problem**: Each `Cover` `onLoad` creates a canvas, `drawImage`s the decoded bitmap, and calls `getImageData` (a synchronous GPU→CPU readback/stall), then `setTone` re-renders the row; the reset effect (`Cover.tsx:19-22`) repeats this every time a virtualized row is recycled. Scrolling an album grid therefore pays a canvas + readback + extra render per image, on top of decode.
- **Fix**: Memoize tone by `artworkId` in a module-level bounded Map (check before first render, compute once per artwork); optionally skip sampling for tiny sizes. Server-side average color would remove it entirely but is a bigger change.
- **Effort**: S
- **Desktop benefit**: yes — album-wall scrolling gets smoother.

- **ID**: PERF-22
- **Title**: Superseded track downloads/decodes are never aborted — rapid skipping wastes bandwidth and CPU
- **Severity**: low
- **Where**: `apps/web/src/audio/engine.ts:691-709,943-969`, `apps/web/src/audio/api.ts:48-57`
- **Problem**: `decodeTrack` calls `fetchAudio(track)` with no signal (the API supports one, `api.ts:48`), and generation checks happen only **after** `await` completes. Skipping rapidly starts full-file downloads + `decodeAudioData` for multiple tracks concurrently (the `decoding` Map only dedupes the same track id); aborted generations burn mobile data/CPU and their buffers may be retained by `retainBuffer` races.
- **Fix**: Thread an `AbortController` per generation through `decodeTrack` → `fetchAudio(track, signal)`, aborting on `leaveCurrent`/generation bump (element `src` is already released in `releaseElement`).
- **Effort**: S
- **Desktop benefit**: yes — skip-spamming stops wasted downloads everywhere.

- **ID**: PERF-23
- **Title**: Search/filter inputs run synchronously per keystroke and rewrite the URL on every character
- **Severity**: low
- **Where**: `apps/web/src/features/library/SearchPage.tsx:211-219,267-272`, `apps/web/src/features/library/AlbumsPage.tsx:51-54`
- **Problem**: SearchPage's `onChange` sets query state **and** `router.history.replace(...)` per keystroke (router state subscribers in `__root.tsx:25-26` re-render), then `useMemo` runs `search()` synchronously during render — on a phone, a (possibly fallback) index query + result-tree render inside the keystroke when the design budget is <8 ms on desktop for 20k tracks. AlbumsPage likewise refilters (`filterAlbums` folds title+artist per album) on every keystroke with no debounce or transition.
- **Fix**: Debounce the URL `replace` (~300 ms) and wrap result computation in `useDeferredValue`/`startTransition`; apply the same deferral to the albums filter input.
- **Effort**: S
- **Desktop benefit**: yes — typing stays responsive on large libraries.
