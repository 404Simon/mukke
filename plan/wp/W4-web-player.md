# W4: Player UI, queue, lyrics, eternal view

## Owns

`apps/web/src/features/player/**`, `apps/web/src/routes/_app/now-playing.tsx`.

## Depends on

W1, W2, S3, S4. It uses the `PlayerController` interface from W2 and does not care which controller is behind it.

## Tasks

1. Player bar slot: cover, title, artist, like button, previous, play or pause, next, a seek bar with times, volume, shuffle, repeat, the eternal toggle, and a slot for the device picker from W7. The seek bar updates in a rAF loop through a CSS transform and supports keyboard and pointer dragging.
2. Mini player for narrow screens, with swipe left or right for next and previous.
3. Full player at `/now-playing`: large cover with a View Transition from the player bar, synced lyrics beside it on wide screens, and the background tinted with the cover's average color.
4. Queue panel in the right panel: current track, "next up" and the rest, virtualized, with drag to reorder, remove, clear, and jump on double click.
5. Lyrics panel: synced lines from `GET /tracks/{id}/lyrics`. The current line is highlighted and scrolled to the middle. A click on a line seeks there. Scrolling by hand pauses the auto-scroll for 5 s. Plain lyrics show as text.
6. Eternal view: a beat map ported from the eternal-jukebox-rs web app and from Mukke's `EternalTimelineView`. It shows beats as a ring or a timeline with the branches, highlights the current beat and draws jumps, on a canvas at the display refresh rate. Show analysis progress while `status` is `analysing`.
7. Document title shows the playing track. The favicon stays static.

## Acceptance

- Playwright: play, pause, seek, next, reorder the queue, open lyrics and click a line, turn eternal mode on and off.
- With the player bar and full player open, the main thread is idle more than 90% of the time while playing (Chrome performance panel).

## Verify

`scripts/wp-check W4` passes.
