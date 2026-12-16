# M3: Player UI

## Owns

`apps/web/src/features/player/**`, `apps/web/src/features/connect/extension.ts`, `apps/web/src/features/connect/DevicePicker.tsx`, `apps/web/src/audio/media-session.ts`, `apps/web/e2e/player*`, `apps/web/e2e/connect*`.

## Depends on

M0. Runs next to M2, which renders the `playerBar` slot in one footer at every width (with `@container` on it), removes the `miniPlayer` slot and hides the footer on `/now-playing`.

## Tasks

1. **One adaptive player bar** (decision 4). Split `PlayerBar.tsx` into shared parts in the same folder: `TrackInfo` (cover, title, artists, like), `Transport` (previous, play or pause, next; prop `size: "md" | "lg"`), `ModeButtons` (shuffle, repeat, eternal), `VolumeControl`. `PlayerBar` measures its own width with a `ResizeObserver` (rAF-coalesced, state changes only when crossing 640 px) and renders:
   - wide (≥ 640 px): today's three-column layout built from the parts.
   - compact (< 640 px): a 2 px progress line along the top edge (new `ProgressLine`, painted by the same rAF helper as `SeekBar`, not interactive), then cover (`size-11`), title and artists, play or pause, next. Tapping anywhere outside the buttons opens `/now-playing`. Gestures from today's `MiniPlayer`, fixed per PLAYER-06: pointer capture, the content follows a horizontal drag with `translateX`, release past 48 px → next or previous, drag up past 48 px → open the full player; a gesture never also fires a button click.
   Delete `MiniPlayer.tsx` and its `miniPlayer` registration in `extension.ts`.
2. **Full player transport** (PLAYER-01, PLAYER-08). `NowPlayingPage` shows under the title: `SeekBar` with times, `Transport size="lg"` (play button `size-16`, others `size-12`), `ModeButtons`, and `VolumeControl` only under `(hover: hover) and (pointer: fine)` (PLAYER-16). Layout fills `100dvh` without page scroll: cover `max-h-[38dvh]` on phones, panel `flex-1 min-h-0`. Below `md` the page is full screen (M2 hides the shell chrome); its header gets a chevron-down close button, the tab buttons (with `aria-label`, PLAYER-18) and the `topbarRight` registry slots (device picker). Side by side (cover left, panel right) from `md` instead of `lg` (PLAYER-09).
3. **Hinge postures** (PLAYER-09, decision 11). In `NowPlayingPage` CSS: `@media (vertical-viewport-segments: 2)`: cover and title in the top segment (`height: env(viewport-segment-height 0 0)`), transport and panel in the bottom segment, nothing in the hinge gap (`env(viewport-segment-top 0 1)` minus `env(viewport-segment-bottom 0 0)`). `@media (horizontal-viewport-segments: 2)`: two columns split at `env(viewport-segment-right 0 0)` and `env(viewport-segment-left 1 0)`.
4. **SeekBar** (PLAYER-05, PLAYER-20, PERF-16). Root height `h-(--hit)` with the 4 px track centred; thumb `size-3` on fine and always visible on coarse (`size-(--icon)`), visible while dragging on every pointer; a time bubble above the thumb while dragging. Pointer seek uses `player.position().durationMs` when positive. The rAF loop runs only while playing; when paused it paints once and stops.
5. **Buffering** (PLAYER-12). `Transport` selects `state.buffering`; while buffering, the play button shows `Spinner` instead of the icon and stays enabled (a tap pauses the pending start).
6. **Queue** (PLAYER-02, decision 10). A click or tap on a row jumps to it (buttons excluded); drop `onDoubleClick`. Replace HTML5 drag with pointer events on the grip for every pointer: `setPointerCapture`, the row follows the pointer with `translateY`, the target index comes from `moveTargetIndex`, release calls `player.moveQueueItem`, auto-scroll near the list edges. Grip `size-(--hit)`, `touch-none`. Keep Alt+Arrow keys. Remove button stays.
7. **Lyrics** (PLAYER-15, PLAYER-22, PERF-16). `findActiveLine` starts from the last index (forward or backward), O(1) in steady state. `scrollTo({ behavior: "smooth" })` unless reduced motion. After a manual scroll, auto-scroll stops and a "Back to current line" button appears until tapped. Line buttons `min-h-(--control-h) py-2`. The rAF loop runs only while playing.
8. **Eternal view** (PLAYER-14). Draw a frame only when the beat, the jump set or the canvas size changed. Cap the canvas DPR at 2.
9. **Media Session** (PLAYER-11). In `media-session.ts` add `refreshPosition()`; the player calls it once per second while playing (an interval started on play, cleared on pause) and on every track change. In eternal mode pass the scheduler position.
10. **Render cost** (PLAYER-19, PLAYER-21). `usePlayerSelector` keeps the last selected value and returns it unless `Object.is` differs. The now-playing tint is a CSS variable set on the page root from the cover's `onLoad`, not React state.
11. **Device picker** (decision 8, PLAYER-17). `connect/extension.ts` registers the picker as `topbarRight` instead of `playerBar`. The trigger is an icon button (`Speaker` icon, `size="icon"`), with the active device name in its `aria-label`; the menu content stays.
12. **View transition** (SHELL-22). `navigation.ts` skips `startViewTransition` under `prefers-reduced-motion: reduce`.

## Acceptance

- Phone viewport: compact bar shows; tapping it opens `/now-playing`; swipe left plays next; swipe up opens the full player; the full player can pause, seek by dragging and skip; the device picker is reachable from its header; queue reorder by dragging the grip works with touch; a tap on a queue row plays it.
- Fold inner and desktop viewports: wide bar; the full player shows cover and panel side by side with its own transport; the footer bar is hidden there.
- With playback paused, no rAF callback runs in SeekBar, ProgressLine or LyricsPanel (count calls with a `requestAnimationFrame` spy in a unit test).
- Existing `e2e/player` and `e2e/connect` pass, updated where decisions 1, 8 and 10 change behaviour.

## Verify

`python3 scripts/wp-check M3` passes.

## Phone full player update

These decisions replace the phone tab layout from task 2.

- Phone only. Desktop and rail keep the side-by-side layout and panels.
- Phone layout has a header with close, device picker and queue buttons plus small ghost icon toggles for Lyrics and Eternal view; a stage with album art; title and artist; and a bottom dock with seek, transport, shuffle, repeat and Eternal mode. The dock pads for the bottom safe area.
- Lyrics and Eternal view are exclusive display toggles. Both start off on every player open. The active toggle returns to album art when tapped. The toggles live in the header and never change Eternal mode.
- Eternal mode has its own mode button in the bottom dock like shuffle and repeat. The Eternal view toggle only shows or hides the beat map.
- Queue opens full screen over the player and its bottom dock. All queue rows are listed in order, including the playing track. Every row has a visible 44 px grip; the playing track can be reordered like any other row. Swipe left past the threshold removes a row on release; deleting the playing track advances to the next. The remove button, shared context menu and row tap remain.
- Queue rows mount one shared context menu instead of one root per row, are memoized, and look up drop targets through cached layout offsets or direct index math. Only active stage mounts. Cover tone extraction runs only when a tone callback is passed and caches by artwork id. EternalView stops its animation loop while paused or hidden. Position paint loops share one rAF scheduler.
