# Playback UI audit — mobile, touch, foldable

Phones currently cannot seek, skip tracks (except an undiscoverable swipe), or use most of the full player: NowPlayingPage renders no transport or SeekBar, and the only SeekBar lives in PlayerBar, which is CSS-hidden below md.
Both bars stay mounted at every width, so a hidden SeekBar rAF loop, eager cover and ~16 store subscriptions run on phones — a concrete source of the reported sluggishness and battery drain.
Queue reorder relies on HTML5 drag-and-drop with a 24 px handle, which touch browsers never fire; there is no tap-to-play, swipe-to-remove, or on-screen move buttons either.
Background/lock-screen playback is fragile: after ~30 ms the only audible source is an AudioBufferSourceNode (the HTMLAudioElement is paused and src-removed) and nothing handles AudioContext suspension/interruption; MediaSession positionState also goes stale in eternal mode.
Good bones to keep: SeekBar/Lyrics/Eternal write through rAF to DOM/canvas instead of React state, MediaSession handlers and 4-size artwork are mostly complete, the queue is virtualized, and the eternal static canvas layer is cached.
No safe-area handling, no dvh, and no viewport-segments (fold hinge) support exists anywhere in the web app.

---

- **ID**: PLAYER-01
- **Title**: Phone full player has no seek bar and no transport controls
- **Severity**: high
- **Where**: apps/web/src/features/player/NowPlayingPage.tsx:118-146 (only cover, title, tab panel); apps/web/src/features/player/SeekBar.tsx (sole usage apps/web/src/features/player/PlayerBar.tsx:145-149); apps/web/src/shell/layout.tsx:673-687 (footer `hidden … md:flex`)
- **Problem**: On a phone the full player shows cover + lyrics/queue but no play/pause, prev/next or seek — `SeekBar` exists only inside `PlayerBar`, which is `hidden` below md. The only remaining control is the mini player's toggle (MiniPlayer.tsx:78-87). A user who opens the full player to scrub or skip cannot do either without backing out and using an invisible swipe on the mini bar.
- **Fix**: In NowPlayingPage.tsx, below the title block (after line 145), render the shared transport cluster + `<SeekBar>` (extract from PlayerBar.tsx:144-185 into a small component in SeekBar.tsx or a new Transport.tsx), with prev/play/next at `size-12` coarse (play larger). Reuse on desktop too or keep both mounted conditionally — simplest: render it only below lg, since the desktop bar already shows it.
- **Effort**: M
- **Desktop benefit**: yes — now-playing controls become consistent across sizes

- **ID**: PLAYER-02
- **Title**: Queue reorder is impossible by touch (HTML5 drag-and-drop, 24 px handle)
- **Severity**: high
- **Where**: apps/web/src/features/player/QueuePanel.tsx:139-151 (`draggable`, `size-6 … touch-none`), :199-246 (DragEvent/dataTransfer handlers), :119-122 (jump only on `onDoubleClick`), :94-109 (move only via Alt+Arrow keys)
- **Problem**: HTML5 DnD (`draggable` + `dataTransfer`) never initiates from a finger in mobile browsers, so the only touch path to reorder is nothing — there are no up/down buttons (`onMove`, :252-258, is wired to keyboard only). The grip itself is 24 px (plan requires 44 px touch areas). Tapping a queue row also does nothing; playing it needs a double-tap (:119), which touch users rarely discover. No swipe-to-remove either (remove exists only as the X button, :162-173).
- **Fix**: Keep HTML5 DnD for mouse. Add a pointer-based path: on the grip, `onPointerDown` → after 250 ms long-press (or immediately, grip is `touch-none`) `setPointerCapture`, track `clientY`, translate the row, compute target via existing `moveTargetIndex` (player-utils.ts:32-41), call `player.moveQueueItem` on release; enlarge grip to `size-11` on coarse. Add single-tap on row → `player.jump(queueIndex)` (guard button targets, as :120 does). Optionally add swipe-left-to-remove with the same pointermove tracking.
- **Effort**: L
- **Desktop benefit**: no — touch-only path, mouse DnD unchanged

- **ID**: PLAYER-03
- **Title**: PlayerBar and MiniPlayer are always both mounted (hidden only by CSS)
- **Severity**: high
- **Where**: apps/web/src/shell/layout.tsx:673-695 (footer `hidden md:flex` at :676 and mini slot `md:hidden` at :690 render both unconditionally); apps/web/src/features/player/SeekBar.tsx:60-114 (rAF loop); apps/web/src/features/player/PlayerBar.tsx:115-122 (`eager` cover), :74-81 (8 store subscriptions)
- **Problem**: On a phone the hidden PlayerBar still loads its cover eagerly, runs the SeekBar rAF loop at 60 fps writing transforms to an offscreen subtree, and holds 8 `useSyncExternalStore` subscriptions; on desktop the hidden MiniPlayer likewise stays subscribed. This is constant wasted main-thread work on exactly the devices users call sluggish, for zero visible benefit.
- **Fix**: Use the existing `useMediaQuery` hook (layout.tsx:53-66): render the footer only when `(width >= 48rem)` matches and the mini slot only when it doesn't. One-line condition each at layout.tsx:678/692.
- **Effort**: S
- **Desktop benefit**: yes — removes a permanently-running invisible subtree there too

- **ID**: PLAYER-04
- **Title**: After ~30 ms the only audible source is WebAudio; no recovery when the context is suspended/interrupted
- **Severity**: high
- **Where**: apps/web/src/audio/engine.ts:25 (`FAST_START_CROSSFADE_SECONDS = 0.03`), :1058-1079 (element faded out and released), :818-849 (`releaseElement` pauses, removes `src`, calls `load()`), :420 (`pause()` suspends the context), :391-411 (`play()` resumes only when tapped); no `visibilitychange` or `AudioContext.onstatechange` anywhere in apps/web/src (grep: zero hits)
- **Problem**: Playback starts on an HTMLAudioElement routed through `createMediaElementSource`, but `startDecoded` releases that element 30 ms later, leaving a bare AudioBufferSourceNode as the sole output. On iOS, lock-screen/background continuation and Now Playing are tied to a playing media element, so background audio is at the mercy of WebAudio suspension rules. Worse, when the OS suspends/interrupts the context (screen lock, phone call, tab switch), the engine never notices: `state.playing` stays true, `position()` (engine.ts:612-617) freezes at a stale `currentTime` delta, and the user must tap pause-then-play to recover. There is no handler to resume-if-playing or sync state on return.
- **Fix**: (1) Add `context.onstatechange` + `document.addEventListener("visibilitychange")` in Engine (attach in `attachContext`, engine.ts:643-652): if `state.playing` and context is `suspended`/`interrupted` on visible, call `context.resume()`; reflect interruption in `buffering`. (2) For iOS robustness, keep a silent looping `<audio>` element playing in parallel (or skip `releaseElement` and keep the element as the output when `navigator.userAgent` indicates iOS).
- **Effort**: L
- **Desktop benefit**: no — mobile OS interruption handling

- **ID**: PLAYER-05
- **Title**: Seek bar is a 20 px-tall target with an invisible 12 px thumb on touch
- **Severity**: high
- **Where**: apps/web/src/features/player/SeekBar.tsx:201-205 (root `h-5`), :209 (track `h-1`), :216-220 (thumb `size-3`, `opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100`); apps/web/src/features/player/PlayerBar.tsx:150 (`-mt-3` pulls transport over the seek times row)
- **Problem**: Pointer handling itself is correct (`touch-none`, `setPointerCapture`, pointer events — SeekBar.tsx:137-163), but the hit height is 20 px, far under the plan's 44 px, and the thumb is only revealed on hover/focus — states a finger never produces — so while scrubbing the user is dragging blind, with no time preview and their fingertip covering the 12 px thumb anyway. (Drag precision code is fine: ratio from `getBoundingClientRect`, :13-17.)
- **Fix**: Coarse-pointer styles: root `pointer-coarse:h-11` (keep visuals via the inner track), thumb `pointer-coarse:size-5 pointer-coarse:opacity-100`, and add `group-active:opacity-100` so the thumb shows while dragging on any pointer. While `draggingRef` is set, writes already go through `previewRef` — surface a small time bubble from the existing `currentRef` text. Remove the `-mt-3` overlap in PlayerBar or add `pointer-coarse` spacing.
- **Effort**: S
- **Desktop benefit**: yes — thumb visible during mouse scrub too

- **ID**: PLAYER-06
- **Title**: Mini player gestures: no swipe-up to open, no feedback, tap target too small, tap/swipe conflicts
- **Severity**: high
- **Where**: apps/web/src/features/player/MiniPlayer.tsx:12 (only `SWIPE_THRESHOLD_PX`), :24-42 (horizontal swipe decided on pointerup only), :52 (`touch-pan-y`), :59-71 (only the `size-10` cover button calls `openFull`), :78-87 (toggle `onClick` unguarded by `suppressClickRef`, :44-47)
- **Problem**: Tapping the title/artist area does nothing (no handler on :72-77); the cover tap target is 40 px. There is no swipe-up-to-open and no swipe-down affordance; the horizontal next/prev swipe gives zero feedback (no pointermove transform, no capture), and `touch-pan-y` lets the browser claim vertical gestures. Worst, a swipe that starts on the play button fires both `player.next()` (:40) and the button's `toggle()` click (:84) — `suppressClickRef` only guards `openFull`.
- **Fix**: Make the whole bar a button-like tap target (cover `size-11`, add `onClick={openFull}` on the text block). Track pointermove with `setPointerCapture` and translate the cover by dx for feedback; on release, `dy < -48` → open full player, `|dx| > 48` → next/prev. Guard the toggle with `if (gestureMoved) return` using the same suppress flag.
- **Effort**: M
- **Desktop benefit**: no — touch gestures only

- **ID**: PLAYER-07
- **Title**: No safe-area insets and no dvh — bars sit under gesture bars/notches and jump with mobile browser chrome
- **Severity**: high
- **Where**: apps/web/index.html:5 (`width=device-width, initial-scale=1.0`, no `viewport-fit=cover`); apps/web/src/index.css:82-86 (`html, body, #root { height: 100% }`); apps/web/src/shell/layout.tsx:510 (BottomTabBar `py-1.5`, no inset padding), :688-695 (mini-player slot, no inset padding); grep for `dvh|svh|env(` across apps/web/src: zero hits
- **Problem**: Without `viewport-fit=cover`, `env(safe-area-inset-*)` is always 0 and the bottom tab bar/mini player render under the Pixel/iPhone gesture indicator. The `height: 100%` chain (no dvh anywhere) also means the shell height tracks the small viewport; as mobile Chrome shows/hides its URL bar the layout resizes, and the player footer can be partially covered. This is visible on every phone screen containing the player.
- **Fix**: index.html: add `viewport-fit=cover`. index.css: `#root { height: 100dvh }`. layout.tsx: add `pb-[env(safe-area-inset-bottom)]` to BottomTabBar (:510) and the mini-player slot (:690), and `pt-[env(safe-area-inset-top)]` to the topbar if needed.
- **Effort**: S
- **Desktop benefit**: no — mobile viewport only

- **ID**: PLAYER-08
- **Title**: Full player is neither immersive nor phone-shaped: topbar/tab bar stay, nested scroll, lyrics below the fold
- **Severity**: medium
- **Where**: apps/web/src/features/player/NowPlayingPage.tsx:60-70 (root `h-full … overflow-hidden`), :118 (inner `overflow-auto` column), :123 (cover `max-w-[min(48vh,420px)]`), :147 (panel `min-h-[320px]`); mounted inside AppShell at apps/web/src/routes/_app.tsx:10-12 with `main` scroll at apps/web/src/shell/layout.tsx:670
- **Problem**: On `/now-playing` a phone still shows Topbar (52 px) + MiniPlayer (56 px) + BottomTabBar (~50 px) — ~160 px of chrome around a page that then needs its own inner scroll because cover (48vh) + title + 320 px-minimum panel exceeds the remaining height. Two nested scrollers (main at layout.tsx:670 and the page's :118) fight over touch scroll, and lyrics start below the fold, forcing a scroll before the song's words are even visible. `48vh` also uses the large-viewport vh, mismatching the dvh-less shell from PLAYER-07.
- **Fix**: When pathname is `/now-playing` on narrow screens, hide Topbar/BottomTabBar/mini slot in AppShell (pathname is already read at layout.tsx:503 in BottomTabBar; add to AppShell) or render NowPlayingPage as `fixed inset-0` with `h-dvh`. Make the panel `flex-1 min-h-0` and the cover `max-h-[38dvh]` so lyrics are visible without scrolling.
- **Effort**: M
- **Desktop benefit**: yes — single scroll region everywhere

- **ID**: PLAYER-09
- **Title**: No foldable support: no viewport-segments (tabletop/book postures) and the two-pane layout misses the unfolded inner screen
- **Severity**: medium
- **Where**: grep for `viewport-segment|vertical-viewport|horizontal-viewport` across apps/web/src: zero hits; apps/web/src/features/player/NowPlayingPage.tsx:118 (`lg:flex-row`, Tailwind lg = 1024 px — no custom breakpoints in apps/web/src/index.css:9-30), :119-149 (side-by-side only at lg)
- **Problem**: A Pixel 10 Pro Fold unfolded is ~800 CSS px wide — below lg — so the inner screen still gets the stacked phone column with the panel below the fold instead of cover-plus-panel side by side. In half-folded tabletop posture (horizontal hinge, a natural player pose: cover above hinge, controls below) nothing adapts: content can straddle the hinge because no `env(viewport-segment-*)` is used, and in book posture the vertical hinge cuts through the middle of the glass panel at :147.
- **Fix**: index.css: add `@media (vertical-viewport-segments: 2)` laying NowPlayingPage out as cover in `env(viewport-segment-top)` and controls/panel in `env(viewport-segment-bottom)`; `@media (horizontal-viewport-segments: 2)` two columns split at `env(viewport-segment-width,…)` with the gutter avoided. Lower the page's side-by-side breakpoint from `lg:` to `md:` (768 px) so the unfolded inner screen qualifies.
- **Effort**: M
- **Desktop benefit**: no — foldable postures only

- **ID**: PLAYER-10
- **Title**: Every track start downloads the file twice and fully decodes it into RAM (mobile data + memory)
- **Severity**: medium
- **Where**: apps/web/src/audio/engine.ts:938-940 (`startElement(...)` then `void this.decodeCurrent(...)`), :691-709 (`decodeTrack` → `api.fetchAudio`), apps/web/src/audio/api.ts:48-57 (`fetchAudio` downloads the whole file as ArrayBuffer), :40-42 (`audioUrl` — same URL the element streams), engine.ts:720-738 (`pruneBuffers` retains current + next + retiring)
- **Problem**: On each track change the element immediately streams the file while `decodeCurrent` simultaneously downloads the entire file again and `decodeAudioData`s it, only to crossfade to the buffer source 30 ms after decode finishes. On mobile data that is 2× bandwidth per track; in RAM a full lossless decode is ~10× the file size, and current+next+retiring buffers are retained — a real jetsam/tab-reload risk on iOS with long tracks. (Capped at 15 min by LONG_TRACK_MS, engine.ts:23/933, which limits but does not solve this.)
- **Fix**: On coarse pointers or when `navigator.connection.saveData`/`deviceMemory` is low, skip `decodeCurrent` and stay on the element path (accepting element gapless limits); alternatively decode from the element's own fetch instead of a second download. Gate at engine.ts:940.
- **Effort**: L
- **Desktop benefit**: yes — halves per-track data on desktop too if applied there

- **ID**: PLAYER-11
- **Title**: Media Session positionState goes stale — wrong lock-screen scrubber, broken in eternal mode
- **Severity**: medium
- **Where**: apps/web/src/audio/media-session.ts:64-75 (`setPlayback` → `setPositionState({…, playbackRate: 1})`), :29-32 (`stop` pauses + seeks 0, never clears); apps/web/src/audio/engine.ts:1488-1496 (`setMediaSessionPlayback`, called only from transport/track events), :1199-1209 (`tick()` every 50 ms never updates it), :1652-1662 (`handleEternalBeat` patches beat state but not the session)
- **Problem**: The handlers themselves are complete (play/pause/stop/seekto/seekbackward/seekforward/next/prev, media-session.ts:27-43) and artwork carries all four sizes (:53-60) — but `positionState` is only written on discrete transport events. The OS extrapolates from `playbackRate: 1`, which drifts badly in eternal mode where `EndlessScheduler.positionMs()` (eternal/scheduler.ts:59-74) jumps between passages while the track loops forever: the notification/lock-screen position runs past duration and seekto lands wrong. Android's notification scrubber depends on this being fresh.
- **Fix**: Call `setMediaSessionPlayback()` from `handleEternalBeat` (engine.ts:1652) and throttled to 1/s from `tick()` when playing (guard on second change). In eternal mode the extrapolated position will still drift between beats, but each jump re-anchors it.
- **Effort**: S
- **Desktop benefit**: yes — OS media overlays stay accurate on desktop too

- **ID**: PLAYER-12
- **Title**: `buffering` state is produced but never shown — taps on slow mobile networks look broken
- **Severity**: medium
- **Where**: apps/web/src/audio/engine.ts:908 (`buffering: true` on track start), :1011-1013 (element `onwaiting`), apps/web/src/audio/types.ts:41 (state field); consumers: none in features/player — PlayerBar.tsx:74-81 and MiniPlayer.tsx:16-18 select trackId/playing/volume/etc. but never `buffering` (only apps/web/src/features/connect/session-controller.ts:370 maps it)
- **Problem**: `playQueue` sets `playing: true` immediately (engine.ts:260-265) before any audio exists, so the toggle flips to the Pause icon while the phone is still fetching/decoding on a slow connection — silence with a "playing" icon. Users re-tap, which pauses the pending start. The engine already tracks exactly this state; the UI ignores it.
- **Fix**: Select `state.buffering` in PlayerBar, MiniPlayer and the new NowPlaying transport (PLAYER-01); while buffering, replace the Play/Pause glyph with the existing `Spinner` (ui/spinner) and disable the toggle.
- **Effort**: S
- **Desktop benefit**: yes — same fix improves slow desktop networks

- **ID**: PLAYER-13
- **Title**: 50 ms engine tick runs forever (even paused/hidden); background timer throttling delays track promotion
- **Severity**: medium
- **Where**: apps/web/src/audio/engine.ts:26 (`TICK_INTERVAL_MS = 50`), :649-651 (interval created in `attachContext`, never cleared except `destroy` :631-641), :1199-1209 (`tick` → `promoteNext` when `context.currentTime` passes the scheduled start); apps/web/src/audio/eternal/scheduler.ts:56 (100 ms scheduler interval)
- **Problem**: Once an AudioContext exists, a 20 Hz interval wakes the main thread forever, including while paused and while the tab is hidden (early-return at :1207 still costs the wakeups). In a backgrounded tab, timer throttling (1 s, then intensive throttling) delays the tick-driven `promoteNext` UI/metadata switch past the audible crossfade — the lock screen shows the previous track into the next one. (Actual source switching is also signalled by `source.onended`, engine.ts:1128-1140, so audio itself survives; the 50 ms poll is redundant for that.)
- **Fix**: Park the interval when `!state.playing` (clear in `pause()` :413-422, restart in `play()`), and drive promotion from `handleSourceEnded` timestamps rather than the poll; keep a slower 1 s tick only while a next-track crossfade is scheduled.
- **Effort**: M
- **Desktop benefit**: yes — fewer idle wakeups everywhere

- **ID**: PLAYER-14
- **Title**: Eternal canvas redraws every animation frame even when paused or the beat is unchanged
- **Severity**: medium
- **Where**: apps/web/src/features/player/EternalView.tsx:323-334 (rAF `tick` → `drawFrame` unconditionally), :223-321 (`drawFrame` full-canvas `drawImage` + branches + circles), :201-215 (canvas backing store at full `devicePixelRatio`)
- **Problem**: The static layer is sensibly pre-rendered (:187-221, branch sampling :151), but the composite redraws 60×/s regardless of whether the beat changed or playback is paused — on a DPR-3 phone that is a very large fill-rate cost for a static picture, draining battery while the panel is merely open. The `document.hidden` check (:324) is dead weight since rAF already stops when hidden. (When the tab/panel switches away the component unmounts — RightPanel returns null when closed, layout.tsx:350 — so this is a while-visible cost, not a hidden one.)
- **Fix**: In `tick`, skip `drawFrame` when `currentBeat` and the jump set are unchanged and `!player.getState().playing`; cap canvas DPR at 2 on coarse pointers in `resize` (:205).
- **Effort**: S
- **Desktop benefit**: yes — battery/CPU on desktop too

- **ID**: PLAYER-15
- **Title**: Synced-lyrics autoscroll jumps instantly every line and scans all lines at 60 fps
- **Severity**: medium
- **Where**: apps/web/src/features/player/LyricsPanel.tsx:70-101 (rAF loop), :94 (`viewport.scrollTo({ top })` — no `behavior`), :86-95 (reads `offsetTop`/`clientHeight` after mutating `data-active`); apps/web/src/features/player/player-utils.ts:19-28 (`findActiveLine` linear scan from index 0); LyricsPanel.tsx:22,103-105 (manual-scroll pause is 5 s)
- **Problem**: Each line change teleports the viewport (instant `scrollTo`) — a jarring mini-jump every 2-5 s on a phone, exactly the "sluggish, not touch-friendly" feel users report. The active-line lookup rescans from the top of the song at 60 fps, and `data-[active]:font-semibold` (:182) changes text width right before `offsetTop` is measured, forcing layout. After a manual touch-scroll the auto-scroll yanks the user back after only 5 s, mid-read.
- **Fix**: Cache the last active index and advance/retreat from it (or binary search) in `findActiveLine`; use `scrollTo({ top, behavior: "smooth" })` unless `prefers-reduced-motion`; replace the 5 s timer with a persistent "back to current line" affordance shown while manually scrolled.
- **Effort**: S
- **Desktop benefit**: yes — smoother karaoke on desktop

- **ID**: PLAYER-16
- **Title**: Volume slider hit height is 28 px on touch; volume control absent from the phone full player
- **Severity**: medium
- **Where**: apps/web/src/ui/slider.tsx:32 (root `py-1.5`), :44 (control `h-4`), :48 (thumb `pointer-coarse:size-5`); apps/web/src/features/player/PlayerBar.tsx:229 (volume row `hidden … lg:flex`)
- **Problem**: The thumb grows to 20 px on coarse pointers but the juice — the Base UI control's hit area — stays 16 px + 12 px padding = 28 px tall, well under 44 px, and `touch-none` (:32) means a slightly-off finger gets nothing. Below lg there is no slider at all, and NowPlayingPage has none at any size; hiding on phones is defensible (hardware buttons), but tablets/foldables under 1024 px with a fine pointer lose the in-app limiter entirely while the WebAudio gain still multiplies system volume.
- **Fix**: slider.tsx: control `pointer-coarse:h-11` (or root `pointer-coarse:py-3.5`). Show the volume slider in the NowPlaying transport cluster (PLAYER-01) on coarse pointers instead of relying on the bar.
- **Effort**: S
- **Desktop benefit**: no — touch target sizing

- **ID**: PLAYER-17
- **Title**: Device picker unreachable on phones (handoff feature hidden with the desktop bar)
- **Severity**: medium
- **Where**: apps/web/src/features/connect/extension.ts:12-14 (registered as a `playerBar` slot only); apps/web/src/shell/layout.tsx:673-687 (that slot renders in the `hidden md:flex` footer)
- **Problem**: Transferring playback to another device is most useful from the phone in your hand, but the picker lives exclusively in the desktop footer that phones never render. A phone user cannot send music to speakers/desktop without a desktop browser.
- **Fix**: Also register the slot as `topbarRight` (registry shape at shell/registry.ts:45-57) or render it in the NowPlaying/MiniPlayer overflow on narrow screens; the component itself (DevicePicker.tsx:26-118) and its `size="sm"` trigger are touch-fine.
- **Effort**: S
- **Desktop benefit**: no — phone reachability

- **ID**: PLAYER-18
- **Title**: Now-playing tab buttons are icon-only with no accessible name on phones
- **Severity**: low
- **Where**: apps/web/src/features/player/NowPlayingPage.tsx:84-97 (Button without `aria-label`/`title`), :95 (`<span className="hidden sm:inline">` wraps the only text)
- **Problem**: Below sm the Queue/Lyrics/Eternal buttons render bare icons; the label span is `display:none`, which also removes it from the accessibility tree, so screen-reader and voice-control users on phones hear three unnamed buttons. (Touch height is saved by the Button `pointer-coarse:after:min-h-11` hit expansion, ui/button.tsx:7.)
- **Fix**: Add `aria-label={title}` to the tab Buttons at NowPlayingPage.tsx:86-96.
- **Effort**: S
- **Desktop benefit**: yes — accessible names everywhere

- **ID**: PLAYER-19
- **Title**: Every player-state patch wakes every subscription (8 in PlayerBar alone); beat patches at 2-4 Hz
- **Severity**: low
- **Where**: apps/web/src/features/player/player-hooks.ts:6-14 (one `useSyncExternalStore` subscription per selector call, `getSnapshot` re-run per notify), apps/web/src/features/player/PlayerBar.tsx:74-81 (8 selector calls), apps/web/src/audio/engine.ts:663-666 (`set()` notifies all listeners), :1652-1662 (`patchEternal({beat})` on every beat)
- **Problem**: Primitive snapshots mean React bails out of renders, so this is not a correctness bug — but each volume-drag tick, track change and eternal beat wakes 16+ subscribers (×2 bars mounted, PLAYER-03) and re-runs every `select` fn. On a phone that is pure wasted main-thread work in the play path. The beat is already consumed via `player.getState()` in the canvas (EternalView.tsx:229), so it need not be React state at all.
- **Fix**: Cache the last selected value inside `usePlayerSelector` (return cached unless `Object.is` differs) and/or move `eternal.beat` out of the broadcast `PlayerState` into a separate beat-only subscription. At minimum, fixing PLAYER-03 halves this.
- **Effort**: M
- **Desktop benefit**: yes — less churn on desktop too

- **ID**: PLAYER-20
- **Title**: Seek-on-release uses the metadata duration, not the measured one
- **Severity**: low
- **Where**: apps/web/src/features/player/SeekBar.tsx:36 (`durationMsRef` init from `fallbackDurationMs`), :43-45 (updated only from the prop), :122-135 (`finishDrag` seeks `ratio * durationMsRef.current`), vs :103 (paint uses `player.position().durationMs`), :167-168 (keyboard path uses measured)
- **Problem**: Paint and keyboard seek agree with the actual media, but pointer scrubbing computes against the track's metadata duration. Where metadata differs from the decoded/element duration (VBR rips, gapless trims), tap-to-position lands audibly off — most noticeable near the end of long tracks, i.e. precisely where phone users scrub.
- **Fix**: In `finishDrag` (:133), read `player.position().durationMs` (falling back to the ref) exactly as `onKeyDown` does at :167-168.
- **Effort**: S
- **Desktop benefit**: yes — scrub accuracy everywhere

- **ID**: PLAYER-21
- **Title**: Cover average-color callback re-renders the whole now-playing page (and panel) per track
- **Severity**: low
- **Where**: apps/web/src/features/player/NowPlayingPage.tsx:40 (`tone` state), :126 (`tone={setTone}` passed to PlayerCover); apps/web/src/features/player/Cover.tsx:101-105 (`onLoad` → `averageColor` + `onToneRef.current?.(color)`), :5-31 (synchronous 16×16 canvas readback — cheap, but on the main thread during image load)
- **Problem**: Every track change fires a full-page React render including the mounted Queue/Lyrics/Eternal subtree, solely to repaint a background gradient. On a phone mid-track-change (image decode + decodeAudioData + UI churn together) this is needless main-thread contention. The page background could be set imperatively.
- **Fix**: Pass a ref callback that sets `document.querySelector('[data-testid="now-playing"]').style.setProperty('--np-tone', color)` (or a CSS var on the root element ref) instead of React state; keep `tone` only as the Cover's internal placeholder (:50,82-86), which is already local.
- **Effort**: S
- **Desktop benefit**: yes — one less subtree render per track

- **ID**: PLAYER-22
- **Title**: Lyric-line tap targets are ~32 px — easy to miss while scrolling karaoke
- **Severity**: low
- **Where**: apps/web/src/features/player/LyricsPanel.tsx:167 (lines in a `gap-1` column), :182 (`py-1.5` button rows), :179-181 (tap = seek)
- **Problem**: Tap-to-seek on a line is a primary phone interaction with synced lyrics, but each row is roughly 32 px tall with 4 px gaps — under the plan's 44 px coarse target, and adjacent rows invite mis-seeks (the wrong line is a ~3 s jump). Untimed lines render as disabled buttons (:178), shrinking the effective target further in mixed files.
- **Fix**: `py-3` (or `min-h-11 pointer-coarse:py-3`) on the line buttons at :182 and `gap-2` on the column at :167; keep the visual text size unchanged.
- **Effort**: S
- **Desktop benefit**: no — touch target sizing
