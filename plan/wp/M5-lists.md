# M5: Library and playlist UI

## Owns

`apps/web/src/features/library/**`, `apps/web/src/features/playlists/**`, `apps/web/e2e/library*`, `apps/web/e2e/playlists*`.

## Depends on

M1 and M6 merged (wave 2). Uses M6's `useSortedTracks`, `useEntityVersion`, `useArtistCounts`, `usePlaylistSummary` and `data/sort.ts`.

## Tasks

1. **Click plays** (decision 1, LIST-01). TrackList, Liked, History and Playlist rows: plain click or tap plays from that row; Ctrl or Cmd click toggles selection; Shift click selects a range; the checkbox toggles. Drop `onDoubleClick`. Enter still plays, Space toggles selection. The index column shows the play glyph on row hover (`@media (hover: hover)`) and for the current track.
2. **Row size from tokens** (LIST-09). `TRACK_ROW_HEIGHT` becomes `cssPx("--row-h", 48)` read once at module load; Liked, History and Playlist rows use `h-(--row-h)` and the same value in their virtualizers. Row buttons (checkbox, index, like, actions, drag handle) `size-(--control-h)`. Remove every `pointer-coarse:` class in owned files.
3. **Visible actions** (LIST-10). Every row type has the ghost "…" button that calls `showContextMenuAt`, like TrackList today. Row triggers get `select-none touch-manipulation` (LIST-19).
4. **Drag** (decision 10, LIST-11). TrackList rows `draggable` only when `(pointer: fine)` (read once). Playlist grip hidden under `@media (pointer: coarse)`, `touch-none` removed; Move up and Move down stay.
5. **Narrow track table** (LIST-03). TrackList measures its own width (rAF-coalesced `ResizeObserver`); below 640 px the table variant drops the album and added columns from `gridColumns` and the cells.
6. **Scroll restoration** (LIST-02). New `features/library/use-scroll-restore.ts`: keyed by `location.pathname` plus a list id, saves `scrollTop` (rAF-throttled) in a module-level `Map`, restores it with `virtualizer.scrollToOffset` after the first measure. Use it in TrackList, playlists `VirtualList` and the AlbumsPage grid.
7. **Album grid on resize** (LIST-04). Coalesce the `ResizeObserver` with rAF and update state only when the column count changes. Before applying new columns, take the first visible album index; after `measure()`, `scrollToIndex(Math.floor(index / columns))`. Read the initial width in a layout effect so the first paint has the right column count.
8. **One scroll owner per page** (LIST-05). ArtistPage: header, album strips and tracks in one scroller (TrackList gets a `scrollElement` prop to use the page scroller instead of its own). SearchPage: track hits rendered as rows in the page scroller (at most 50, no inner TrackList scroller). HomePage and PlaylistsPage: drop their own `overflow-auto` when `<main>` already scrolls. All list scrollers `overscroll-contain`.
9. **Compact headers** (LIST-06). AlbumPage and ArtistPage headers are a row at every width: cover `size-24 sm:size-52` (album), `size-20 sm:size-40` (artist), title and meta truncate beside it, actions below the title.
10. **Lighter rows** (LIST-07, LIST-08, LIST-17). One shared context menu per list, opened at the row (replace the per-row `ContextMenu` root). Lists pass `isCurrent`, `isPlaying` and `liked` as props instead of per-row subscriptions. `memo` every row component; stable callbacks with `useCallback`. Overscan 6.
11. **Store hooks** (PERF-02, PERF-04, LIST-15, LIST-18). TracksPage uses `useSortedTracks`; delete `sortTracks` from `logic.ts` and import from `data/sort.ts` where still needed. Pages that used `useStoreVersion` use `useEntityVersion` with the kinds they read. ArtistsPage sorts with `useArtists("tracks")`; `ArtistRow` uses `useArtistCounts`. Playlist cards and sidebar items use `usePlaylistSummary`. PlaylistsPage grid is virtualized like AlbumsPage.
12. **Covers** (LIST-14, PERF-21, LIST-21). Tone cached per `artworkId` in a module-level `Map` (max 2,000); no tone sampling for covers under 48 px. `Cover` gets `eager` (sets `loading="eager" fetchPriority="high"`), used by album and artist headers and the search top result. `AlbumCard` takes `sizes` and its callers pass slot-matching values.
13. **Search input** (LIST-12, PERF-23). `type="search" enterKeyHint="search"`; `autoFocus` only under `(hover: hover) and (pointer: fine)`; results from `useDeferredValue(query)`; URL `replace` debounced 300 ms. Albums filter uses `useDeferredValue` too.
14. **Album rows** (LIST-16). `AlbumRow` cards get `content-visibility: auto; contain-intrinsic-size: 160px 220px`.

## Acceptance

- Phone viewport: tapping a track row plays it; Ctrl-click is not needed on phones (the checkbox selects); every row has a visible "…" button; Back from an album returns to the same grid position; unfold simulation (resize 412 → 840 wide) keeps the first visible album in view.
- Desktop viewport: click plays, Ctrl or Shift click selects, drag a track to a sidebar playlist still works.
- `grep -rn "pointer-coarse" ` over owned files finds nothing.
- Existing `e2e/library` and `e2e/playlists` pass, updated for decision 1.

## Verify

`python3 scripts/wp-check M5` passes.
