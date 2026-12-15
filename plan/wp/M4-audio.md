# M4: Audio engine and Connect runtime

## Owns

`apps/web/src/audio/**` except `media-session.ts` (M3), `apps/web/src/features/connect/session-controller.ts`.

## Depends on

M0.

## Tasks

1. **Interruptions** (PLAYER-04). In `Engine.attachContext` listen to `context.onstatechange` and `document` `visibilitychange`. When `state.playing` is true and the context is `suspended` or `interrupted`: on becoming visible, call `context.resume()`; while it stays suspended, set `buffering: true`; when it runs again, set `buffering: false`. `position()` must not advance while the context is not running. Unit test with a fake context that changes state.
2. **Decode only when needed** (decision 2, PERF-06, PLAYER-10). In `startTrack`, call `decodeCurrent` only when `crossfadeSeconds > 0` or `state.eternal.enabled`. Turning eternal on during a track starts `decodeCurrent` for it. `prefetchNext` keeps decoding the next track 30 s ahead; the end-of-track transition from an element source to the decoded next buffer must stay gapless (existing gapless browser test passes).
3. **Byte budget** (PERF-05). `pruneBuffers` keeps the current buffer always, then the scheduled next, then the rest, while the sum of `decodedBytes()` stays under 192 MB (one constant). Decode only tracks ≤ 10 min on coarse pointers (`matchMedia("(pointer: coarse)")` read once), ≤ 15 min elsewhere; longer tracks play through the element.
4. **Local track metadata** (PERF-07). `HttpAudioApi.fetchTrack` returns `store.getTrack(id)` from `../data/store` when present and only falls back to `GET /tracks/{id}`. `refreshAlbumMode` computes from cached tracks synchronously. Bound the `tracks` and `albumDetails` promise maps to 500 entries (delete oldest).
5. **Timers** (PERF-15, PLAYER-13). The 50 ms tick interval runs only while playing or while a next-track promotion is scheduled; `pause()` clears it, `play()` starts it. The eternal `EndlessScheduler` interval stops on pause and restarts on play.
6. **Abort superseded work** (PERF-22). One `AbortController` per generation, passed to `fetchAudio(track, signal)`; `leaveCurrent` and every generation bump abort it. Aborted decodes never call `retainBuffer`.
7. **Eternal preparation** (PERF-19). Post the channel `Float32Array`s to the worker as transferables and interleave inside the worker. The worker returns the prepared graph as an object (structured clone), not a JSON string; `analysis.ts` stops calling `JSON.parse`. `planner.ts` and the upload in `api.ts` keep their JSON where the server needs it.
8. **Connect** (PERF-17). Replace the 10 ms poll in `waitForEngineTrack` with a promise that resolves from `engine.subscribe` when `trackId` matches and `durationMs > 0`, with the same 8 s timeout. In `handleEngineState` compute the signature first and return early when it is unchanged; reuse the previous queue object when items and index are unchanged.

## Acceptance

- Unit tests: tick interval not running while paused; no `decodeCurrent` call with crossfade 0 and eternal off; budget eviction order; aborted fetch on rapid `next()`; context resume on visibility.
- Existing `src/audio` tests (including gapless and eternal browser tests) and `src/features/connect` tests pass.
- Playback start makes no `GET /tracks/{id}` request when the track is in the store (check in a unit test with a fake API).

## Verify

`python3 scripts/wp-check M4` passes.
