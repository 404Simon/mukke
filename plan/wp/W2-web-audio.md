# W2: Web audio engine and eternal mode

## Owns

`apps/web/src/audio/**`, `crates/eternal-wasm/**`.

## Depends on

WP0. The engine is plain TypeScript without React, so it does not wait for W1. It talks to the API through the generated types and plain `fetch`.

## Interface

W4 and W7 build on this interface. Keep it stable once W2 merges.

```ts
interface PlayerController {
  getState(): PlayerState
  subscribe(listener: (state: PlayerState) => void): () => void   // low-frequency changes
  position(): { positionMs: number; durationMs: number }           // read inside rAF loops

  playQueue(trackIds: Id[], index: number, contextLabel?: string): void
  enqueue(trackIds: Id[], mode: 'next' | 'last'): void
  removeFromQueue(itemIds: Id[]): void
  moveQueueItem(itemId: Id, toIndex: number): void
  jump(index: number): void
  play(): void; pause(): void; toggle(): void
  next(): void; previous(): void
  seek(positionMs: number): void
  setVolume(volume: number): void
  setShuffle(on: boolean): void
  setRepeat(mode: 'off' | 'all' | 'one'): void
  setEternal(on: boolean): void
  setReplayGain(mode: ReplayGainMode): void
  setCrossfade(seconds: number): void
  setEternalOptions(options: EternalOptions): void
}

ReplayGainMode = 'track' | 'album' | 'auto' | 'off'

interface PlayerState {
  queue: { items: { id: Id; trackId: Id }[]; index: number; contextLabel: string | null }
  trackId: Id | null
  playing: boolean
  buffering: boolean
  volume: number
  shuffle: boolean
  repeat: 'off' | 'all' | 'one'
  eternal: { enabled: boolean; status: 'off' | 'loading' | 'analysing' | 'ready' | 'unavailable';
             progress?: number; beat?: number; lastJump?: { from: number; to: number } }
  error: string | null
}
```

`LocalController` implements it with a queue in memory, used by guests. W7 adds a controller that uses the server session for users. Both drive the same `Engine`. The W8 settings page and startup restore call the three settings setters; `player.ts` applies stored browser preferences when the controller is created or swapped.

`apps/web/src/audio/index.ts` exports the active controller as the stable `player: PlayerController` object, plus the `PlayerController` and `PlayerState` types. W3, W4 and W5 import `{ player }` from it. The object delegates to an internal controller that defaults to `LocalController`; W7 swaps the implementation with `setController(controller: PlayerController)` without changing the exported object.

## Tasks

1. **Engine.** One `AudioContext` with the graph source nodes, a per-track ReplayGain node, a crossfade gain node, a volume node and the destination. Track mode or album mode: album gain when the queue context is that album, track gain otherwise. Pre-amp of 0 dB, missing ReplayGain at -6 dB, clipping protection through the peak value. These are the user's mpd settings.
2. **Decoded playback.** Fetch `original?h=<contentHash>`, decode with `decodeAudioData`, play with `AudioBufferSourceNode`. Start decoding the next track 30 s before the current one ends. Schedule it at the exact end time of the current buffer for zero gap. Keep at most the current and preloaded next buffers; in eternal mode keep only the current buffer. Release all other buffers immediately on track change, seek, queue change and stop, and expose `decodedBytes()`.
3. **Fast start.** When the current track is not decoded yet, play it at once through an `<audio>` element routed into the graph by `MediaElementAudioSourceNode`. When the decoded buffer is ready, start it at the element's position and crossfade over 30 ms, then release the element.
4. **Long tracks.** Tracks over 15 minutes play only through the element. Eternal mode is `unavailable` for them.
5. **Crossfade.** Off by default, 0 to 12 s. Off means gapless.
6. **Media Session.** Metadata with artwork sizes, the action handlers, and `setPositionState` on changes.
7. **Plays.** Report `POST /plays` when a track ends or is left after at least 30 s or half its length. Only users, not guests, and only on the active device.
8. **eternal-wasm crate.** A `wasm-bindgen` wrapper around the published `eternal-core` crate, ported from `~/dev/eternal-jukebox-rs/crates/eternal-web`. It exports `prepare_track`, `WebPlanner` and `core_version()`. Build with wasm-pack into `src/audio/eternal/pkg`.
9. **Eternal analysis.** Analysis key: `eternal-core@<version>;t=<threshold>;i=<islandSeconds>`. Look in IndexedDB, then `GET /eternal/{hash}?key=`, else run `prepare_track` in a Web Worker on the decoded buffer and `PUT` the result. Report progress in `PlayerState.eternal`.
10. **Eternal playback.** Port the beat scheduler from `~/dev/eternal-jukebox-rs/web/src/audio.ts` into the engine. It schedules beats 3 s ahead with 2 ms fades at jumps. Enabling eternal mid-track continues from the current beat with `continue_from`. Disabling it continues linear playback from the current beat. `next` leaves the loop, and the next track starts in eternal mode if the toggle is still on.
11. **Error handling.** A track that fails to load or decode is skipped after one retry. The error appears in `PlayerState.error`.

## Acceptance

- Gapless: a Vitest browser test with two fixture tracks cut from one sine sweep finds no discontinuity at the boundary.
- Fast start: first sound within 150 ms of `play` on the LAN, measured with Playwright against the dev server.
- Eternal mode starts on a 4-minute track in under 6 s on the Dell, and instantly with a cached analysis.
- Decoded audio held stays at or below two tracks, asserted by a browser test.
- Media keys work in Firefox and Chrome on Linux.

## Decisions

- The generated wasm package stays gitignored and uncommitted. `apps/web/package.json` has a `build:wasm` script that runs wasm-pack (`--release --target web`) into `src/audio/eternal/pkg`. `just web` runs it before gen/lint/typecheck/test/build, and `just dev` runs it before Vite. CI's web job installs the pinned Rust toolchain (with the wasm32 target from `rust-toolchain.toml`), rust-cache (saved only on main), wasm-pack via taiki-e/install-action, and Chromium, then runs `build:wasm` before typecheck. The web path filter includes `crates/eternal-wasm/**` and `rust-toolchain.toml`.
- `apps/web/vitest.config.ts` has a Chromium browser project for `src/audio` tests and keeps jsdom for all other tests. `@vitest/browser` and `@vitest/browser-playwright` are devDependencies. CI installs Chromium with `pnpm -C apps/web exec playwright install --with-deps chromium` and caches `~/.cache/ms-playwright` keyed by the pnpm lockfile.
- `performance.measureUserAgentSpecificMemory` does not count WebAudio buffer storage, so the engine exposes `decodedBytes()` (length × channels × 4 for held buffers) and a browser test asserts the two-track bound instead.

## Verify

`scripts/wp-check W2` passes.
