# Audit 3 — Library browsing and lists (mobile / touch / foldable)

Scope checked: `features/library/**`, `features/playlists/**`, `ui/context-menu.tsx`, `ui/menu.tsx`, `ui/button.tsx` (+ supporting `data/store.ts`, `shell/layout.tsx`, `index.css`, `main.tsx` where they determine list behaviour).
Summary: The virtualizers exist and row heights are fixed as planned, but touch is a second-class citizen: playing needs double-click or a 28 px button, Liked/History rows do nothing on a tap, and several pages nest two or three scroll containers.
Lists feel sluggish largely in the rows themselves — overscan 8 mounts ~30 heavy rows (context menu root, ~6–8 store subscriptions, per-artist subscriptions, canvas tone extraction per cover), and only `TrackRow` is memoized.
Foldables are handled only by accident: the album grid recomputes columns from a `ResizeObserver` with no scroll anchoring, so unfolding lands the user at a different album; there is no `dvh`/`viewport-fit` anywhere.
Search and filter inputs fight the platform on mobile: `autoFocus` keyboard pop, no `enterKeyHint`, a router `history.replace` per keystroke, and 14 px input text that makes iOS zoom on focus.
21 findings below, ordered by severity. Note: Base UI's `ContextMenuTrigger` does implement a 500 ms long-press, so no finding claims right-click-only menus — the problems are discoverability, competing text selection, and missing visible buttons.

- **ID**: LIST-01
- **Title**: Single tap does not play; play is double-click (or a 28 px button) on touch
- **Severity**: high
- **Where**: apps/web/src/features/library/TrackList.tsx:176-189, 203, 237-258; apps/web/src/features/playlists/LikedPage.tsx:40, 102, 159; apps/web/src/features/playlists/HistoryPage.tsx:39; apps/web/src/features/playlists/PlaylistPage.tsx:96-100
- **Problem**: Track rows play only via `onDoubleClick` (`onRowDoubleClick`, line 186-189) or the small index button (line 245: `h-8 w-7`); a normal tap only selects/focuses (`onRowClick`, line 176-184). The hover play glyph is hover-only: `<span className="group-hover/play:hidden">{trackIndex + 1}</span><Play className="hidden size-3.5 group-hover/play:block" />` (lines 254-255) — no `pointer-coarse:` variant, unlike AlbumCard which correctly uses `pointer-coarse:opacity-100`. Liked rows have only `onDoubleClick` (LikedPage lines 40/102/159) and no `onClick` at all, so a tap on a liked track/album/artist literally does nothing. Double-tap is undiscoverable in a music app and on touch also races the first tap's select/focus.
- **Fix**: Gate on coarse pointers (cache `matchMedia("(pointer: coarse)")`): in TrackList `onRowClick`, if coarse and target is not `button, a`, call `onPlayFrom(trackIndex)` instead of select-only (multi-select stays on the checkbox button); add `onClick` play to LikedPage rows (40/102/159) and keep `onDoubleClick` for fine pointers. Add `pointer-coarse:block`/`pointer-coarse:hidden` swap to the TrackRow play glyph (254-255). Touch files: TrackList.tsx, LikedPage.tsx.
- **Effort**: M
- **Desktop benefit**: no — gated to coarse pointers, desktop behaviour unchanged

- **ID**: LIST-02
- **Title**: Scroll position is lost on back navigation (no restoration for inner virtual scrollers)
- **Severity**: high
- **Where**: apps/web/src/main.tsx:10; apps/web/src/features/library/TrackList.tsx:614-618; apps/web/src/features/library/AlbumsPage.tsx:143-147; apps/web/src/features/playlists/VirtualList.tsx:44-48
- **Problem**: The router is created with no scroll restoration (`createRouter({ routeTree })`, main.tsx:10), and every list scrolls an inner `div` (`overflow-auto`) that unmounts on navigation. Nothing in the audited files saves/restores `scrollTop` — the only `scrollTop` write in the area is AlbumsPage resetting to 0 on sort/filter (AlbumsPage.tsx:76-78). So drilling into an album from deep in the grid and pressing Back always lands at the top of the list: the classic "feels sluggish/broken" mobile complaint.
- **Fix**: Use TanStack Router's `useElementScrollRestoration` (per list instance id) in TrackList, VirtualList and the AlbumsPage grid so each scroll element's offset is restored on remount; alternatively save `scrollTop` keyed by route+testId in sessionStorage on scroll (rAF-throttled) and `virtualizer.scrollToOffset` after mount. Files: TrackList.tsx, VirtualList.tsx, AlbumsPage.tsx.
- **Effort**: M
- **Desktop benefit**: yes — back navigation keeps your place everywhere

- **ID**: LIST-03
- **Title**: TracksPage "table" variant squeezes columns unreadably on phones
- **Severity**: high
- **Where**: apps/web/src/features/library/TracksPage.tsx:123-134; apps/web/src/features/library/TrackList.tsx:546-559, 260-294
- **Problem**: TracksPage always renders `variant="table"`, and `gridColumns` (TrackList lines 546-559) is width-independent: select 32 + index 28 + cover 36 + title 1.5fr + artist 1fr + album 1fr + duration 52 + added 96 + like 32 + actions 32 + gaps. On a 360 px phone the title column collapses to a few characters and the phone wastes ~130 px on Album + Added columns. Playlist rows already show the right pattern — duration is `hidden ... sm:block` (PlaylistPage.tsx:163) — but the table variant has no responsive hiding at all.
- **Fix**: In TrackList, measure the container width (the ResizeObserver pattern already used in AlbumsPage.tsx:40-49) or a `matchMedia("(max-width: 639px)")` hook; below 640px drop the album and added columns from both `gridColumns` and the row cells (lines 268-275, 290-294), i.e. fall back to the compact layout. Files: TrackList.tsx (TracksPage needs no change).
- **Effort**: M
- **Desktop benefit**: no — phone layout only

- **ID**: LIST-04
- **Title**: Fold/unfold (and any resize) loses the user's place in the album grid; ResizeObserver setState storm
- **Severity**: high
- **Where**: apps/web/src/features/library/AlbumsPage.tsx:18-20, 38, 40-74
- **Problem**: Columns derive from a width state fed by an unthrottled `ResizeObserver` (`const update = () => setWidth(element.clientWidth)`, lines 43-48); every width tick re-renders and triggers `virtualizer.measure()` (lines 72-74). Scroll position is a raw pixel offset, so when the Pixel 10 Pro Fold unfolds (≈412 CSS px outer → ≈1000 px inner, 2 columns → ~5, total height shrinks ~2.5×) the same `scrollTop` now points at a completely different album. Initial `width` is also 0 (line 38), so the first paint uses `CARD_MIN` (160) → 2 columns/216 px rows, then jumps once the observer fires.
- **Fix**: (1) Coalesce observer callbacks with rAF and only `setWidth` when the column count or card-width bucket actually changes. (2) Anchor scroll on column change: capture `firstIndex = floor(scrollTop / oldRowHeight) * oldColumns` before applying new columns, then `virtualizer.scrollToIndex(floor(firstIndex / newColumns))` after `measure()`. (3) Initialise width from `element.clientWidth` in a layout effect before first paint. File: AlbumsPage.tsx.
- **Effort**: M
- **Desktop benefit**: yes — sidebar drags and window resizes stop jumping

- **ID**: LIST-05
- **Title**: Nested scroll containers trap touch scrolling (ArtistPage, SearchPage, shell main)
- **Severity**: medium
- **Where**: apps/web/src/features/library/ArtistPage.tsx:161-169, 181-186; apps/web/src/features/library/SearchPage.tsx:291, 337-355; apps/web/src/shell/layout.tsx:670; apps/web/src/features/library/HomePage.tsx:180; apps/web/src/features/playlists/PlaylistsPage.tsx:60
- **Problem**: ArtistPage nests three vertical scrollers: the albums strip (`max-h-[42%] ... overflow-auto`, line 165), the TrackList's own scroller (TrackList.tsx:618), inside a page whose shell `<main>` is itself `overflow-auto` (layout.tsx:670). SearchPage nests a TrackList with its own scroller inside a fixed 420px box (lines 340-348: `height: Math.min(420, ...)`) inside the page scroller (line 291). HomePage/PlaylistsPage roots are `overflow-auto` inside the same `overflow-auto` main. On touch, a swipe starting on the inner box scrolls only the box; momentum dies at its edge and the outer page never moves — and none of the scrollers sets `overscroll-behavior`, so scroll chaining/rubber-banding is inconsistent. Fixed app-shell scrolling is fine; *nested* scrolling is the problem, and the address bar can never collapse because the document itself never scrolls (body `overflow: hidden`, index.css:93).
- **Fix**: One scroll owner per page. ArtistPage: make the albums sections part of the outer scroll and give TrackList a bounded flex height, or vice versa. SearchPage: drop the nested TrackList scroller — render track hits as plain rows in the page scroll (hits are capped at 50, SearchPage.tsx:218) or let the box be `overscroll-contain`. Minimum viable step: add `overscroll-contain` to TrackList/VirtualList/Albums scrollers and remove the redundant `overflow-auto` on `<main>` for `h-full` pages (layout.tsx:670). Files: ArtistPage.tsx, SearchPage.tsx, TrackList.tsx, VirtualList.tsx, layout.tsx.
- **Effort**: M (S for the overscroll-contain step)
- **Desktop benefit**: yes — wheel-over-list behaviour becomes predictable

- **ID**: LIST-06
- **Title**: Album/Artist headers are fixed (`shrink-0`) and eat ~half a phone viewport
- **Severity**: medium
- **Where**: apps/web/src/features/library/AlbumPage.tsx:114-126, 228-234; apps/web/src/features/library/ArtistPage.tsx:117-123
- **Problem**: On narrow screens the header stacks vertically (`flex-col ... sm:flex-row`, AlbumPage line 118) with a `size-40` (160 px) cover plus title/meta/buttons ≈300+ px tall, and it is `shrink-0` outside the TrackList scroller — it never scrolls away and leaves only ~350 px of the outer Fold screen (~900 px tall) for the actual track list. ArtistPage does the same with `size-32` (line 121) plus the 42% album strip. The inner near-square screen is fine; the outer phone screen is penalised.
- **Fix**: Compact phone header: always row layout with a smaller cover below `sm` (e.g. `size-24 sm:size-52` on AlbumPage line 123, `size-20 sm:size-40` on ArtistPage line 121) and let title/meta truncate beside it. Files: AlbumPage.tsx, ArtistPage.tsx.
- **Effort**: S
- **Desktop benefit**: no

- **ID**: LIST-07
- **Title**: Virtualized rows are heavy: per-row context-menu root and ~6–8 store subscriptions at overscan 8
- **Severity**: medium
- **Where**: apps/web/src/features/library/TrackList.tsx:153-157, 192, 295, 405-415; apps/web/src/features/playlists/LikeButton.tsx:20-21; apps/web/src/features/playlists/Artists.tsx:4-6; apps/web/src/data/store.ts:136-140
- **Problem**: `overscan: 8` (TrackList line 414; VirtualList.tsx:33; ArtistsPage.tsx:83) mounts roughly viewport + 16 rows. Each TrackRow mounts a full `<ContextMenu>` root (line 192), a `Cover`, and subscribes separately via `useTrack`, `useAlbum`, `useCurrentTrackId`, `useIsPlaying`, `useIsLiked` (lines 153-157), plus `LikeButton`'s own `useIsLiked`+session (LikeButton lines 20-21) and one `useArtist` per artist name (Artists.tsx:5). The store broadcasts every emit to every listener (`for (const listener of Array.from(this.listeners)) listener()`, store.ts:138), so each sync chunk forces every mounted row-hook to recompute its snapshot. During a touch fling this mount/unmount churn is exactly the jank users feel.
- **Fix**: Cheapest wins first: drop overscan to 4–5 for row lists (see LIST-17 for the blank-row tradeoff) and move the per-row `ContextMenu` content to a single shared menu rendered once per list (open via the existing `showContextMenuAt` pattern, TrackList line 305) instead of one root per row. Reduce subscriptions: pass `isCurrent`/`playing`/`liked` down as props from the list (they change rarely) instead of subscribing per row. Files: TrackList.tsx, LikedPage.tsx, HistoryPage.tsx, VirtualList.tsx.
- **Effort**: L (M for overscan + prop-driving only)
- **Desktop benefit**: yes — faster flings and cheaper sync updates everywhere

- **ID**: LIST-08
- **Title**: Only TrackRow is memoized; VirtualList rows re-render on every scroll tick and drag-over
- **Severity**: medium
- **Where**: apps/web/src/features/playlists/PlaylistPage.tsx:70, 486-507; apps/web/src/features/playlists/LikedPage.tsx:24, 91, 149; apps/web/src/features/playlists/HistoryPage.tsx:30; apps/web/src/features/library/ArtistsPage.tsx:36; apps/web/src/features/library/AlbumCard.tsx:10; apps/web/src/features/playlists/VirtualList.tsx:59
- **Problem**: `TrackRow` is the only `memo()` in either feature (grep: one hit in library, zero in playlists). VirtualList calls `renderItem(item, index)` inline (line 59) and every caller passes a fresh arrow (`renderItem={(item, index) => (<PlaylistItemRow ... onDragOverRow={overRow} .../>)}`, PlaylistPage lines 486-507, with handlers recreated per PlaylistPage render). Because `useVirtualizer` re-renders the list on each scroll frame, every visible Playlist/Liked/History/Artist row function re-runs on every scroll tick — re-running their `useTrack`/`useAlbumTracks` selectors and `ArtistNames` — and during HTML5 drag, `setDropTarget` per dragover (PlaylistPage line 326) re-renders the whole visible set.
- **Fix**: Wrap `PlaylistItemRow`, `Liked*Row`, `HistoryTrackRow`, `ArtistRow`, `AlbumCard` in `memo`, and stabilise callbacks with `useCallback` in PlaylistPage (toggleSelect/selectRow/startItemDrag/overRow/dropRow) so memo holds; pass primitive props instead of whole objects where the parent recreates them. Files: PlaylistPage.tsx, LikedPage.tsx, HistoryPage.tsx, ArtistsPage.tsx, AlbumCard.tsx.
- **Effort**: M
- **Desktop benefit**: yes — scroll and drag stop re-rendering every row

- **ID**: LIST-09
- **Title**: Many tap targets are 28 px plain buttons; menu items get no 44 px coarse hit-area
- **Severity**: medium
- **Where**: apps/web/src/features/library/TrackList.tsx:107, 224, 245; apps/web/src/features/playlists/PlaylistPage.tsx:128, 141; apps/web/src/ui/button.tsx:7, 22; apps/web/src/ui/menu.tsx:55; apps/web/src/ui/context-menu.tsx:36
- **Problem**: The plan guarantees 44 px touch hit areas via `pointer-coarse:after:min-h-11` — but that only exists on the `Button` component (button.tsx line 7). The row controls that matter most are plain `<button>`s: TrackList select checkbox `size-7` (line 224), play-index `h-8 w-7` (line 245), SortHeader `h-7` (line 107), PlaylistPage drag handle and select `size-7` (lines 128, 141) — all 28 px wide with no coarse expansion. Menu/context-menu items get only `pointer-coarse:h-9` (36 px, menu.tsx:55, context-menu.tsx:36) and are divs, so no `::after` expansion at all. Even `Button`'s `::after` is `inset-0` + `min-h-11` (vertical only), so horizontal neighbours in dense rows stay narrow.
- **Fix**: Add the same `pointer-coarse:after:absolute pointer-coarse:after:inset-0 pointer-coarse:after:min-h-11 pointer-coarse:after:content-['']` (plus `relative`) to those plain buttons, or replace them with `<Button size="icon">`; raise menu/context items to `pointer-coarse:h-11`. Note TrackList rows are 48 px tall (TRACK_ROW_HEIGHT, TrackList.tsx:50), so expanded hit areas overlap neighbouring rows — consider 56 px rows on coarse pointers (as Liked/Playlist already use). Files: TrackList.tsx, PlaylistPage.tsx, ui/menu.tsx, ui/context-menu.tsx.
- **Effort**: M
- **Desktop benefit**: no

- **ID**: LIST-10
- **Title**: Liked (and partly History) rows have no visible actions — everything hides behind long-press
- **Severity**: medium
- **Where**: apps/web/src/features/playlists/LikedPage.tsx:36-63, 98-122, 155-178; apps/web/src/features/playlists/HistoryPage.tsx:34-80; apps/web/src/features/library/TrackList.tsx:296-309; apps/web/src/features/library/context-menu.ts:1-12
- **Problem**: Base UI does open the context menu on long-press, but nothing on a Liked row *shows* that Play / Add-to-playlist / Unlike exist — the only visible control is the heart. TrackList shows the correct pattern already: a visible Ellipsis `Button` calling `showContextMenuAt` (TrackList lines 296-309). LikedPage rows (all three tabs) and HistoryPage rows have no such button; History at least has a visible Play icon (HistoryPage lines 60-71), Liked has nothing.
- **Fix**: Add the same ghost Ellipsis button (with `showContextMenuAt(event.currentTarget)`) to LikedTrackRow/LikedAlbumRow/LikedArtistRow and HistoryTrackRow, stopping propagation. Files: LikedPage.tsx, HistoryPage.tsx.
- **Effort**: S
- **Desktop benefit**: yes — actions become discoverable with a mouse too

- **ID**: LIST-11
- **Title**: Drag-and-drop is HTML5 (mouse-only); the playlist drag handle is `touch-none` and dead on touch
- **Severity**: medium
- **Where**: apps/web/src/features/library/TrackList.tsx:172-174, 200; apps/web/src/features/playlists/PlaylistPage.tsx:119-131, 361-378, 440-447; apps/web/src/features/playlists/dnd.ts:17-51; apps/web/src/features/playlists/SidebarPlaylists.tsx:33-50
- **Problem**: All drag state goes through `DragEvent`/`dataTransfer` (dnd.ts) — HTML5 DnD does not fire for touch drags, so on a phone: TrackList rows (`draggable`, line 200) can't be dragged anywhere, sidebar/playlist drop targets (SidebarPlaylists lines 33-50, PlaylistPage lines 361-378) never highlight, and the playlist handle (`touch-none`, PlaylistPage line 128) does nothing *and* blocks scroll initiation on its 28 px strip. Credit where due: reordering has a touch alternative — select + Move up/down buttons (PlaylistPage lines 440-447) — and add-to-playlist exists via menus; the dead handle is pure cost.
- **Fix**: Short term: gate `draggable` and the handle to fine pointers (`hidden [@media(pointer:fine)]:inline-flex` for the handle; `draggable={!coarse}` via a cached matchMedia) and drop `touch-none`. Long term: pointer-events-based drag if touch reorder-by-drag is wanted. Files: TrackList.tsx, PlaylistPage.tsx, SidebarPlaylists.tsx.
- **Effort**: M
- **Desktop benefit**: no

- **ID**: LIST-12
- **Title**: Search page: `autoFocus` keyboard pop, no `enterKeyHint`, router replace per keystroke, no debounce
- **Severity**: medium
- **Where**: apps/web/src/features/library/SearchPage.tsx:216-219, 267-272, 280-288; apps/web/src/ui/input.tsx:5-21
- **Problem**: The input has `autoFocus` (line 281), so arriving at /search (including Back) tries to focus immediately — on mobile that pops the keyboard over results and resizes the list viewport. There is no `enterKeyHint="search"` (grep: zero hits in src/features), so the keyboard shows a generic enter key. Every keystroke calls `router.history.replace(...)` (lines 269-271) *and* recomputes `search(query, 50)` with no debounce (lines 216-219) — plus the album filter on AlbumsPage does the same un-debounced full-library `filterAlbums` per keystroke (AlbumsPage.tsx:51-54, logic.ts:57-60 folds every album title+artist each time).
- **Fix**: Pass `enterKeyHint="search"` through `Input` (BaseInput forwards props, ui/input.tsx:9) at SearchPage line 280; only `autoFocus` on fine pointers; debounce the value used for `search()`/`history.replace` by ~150 ms with `useDeferredValue` or a small timeout, keeping the input itself controlled by immediate state. Files: SearchPage.tsx, AlbumsPage.tsx, ui/input.tsx.
- **Effort**: S
- **Desktop benefit**: yes — fewer router writes while typing

- **ID**: LIST-13
- **Title**: Inputs are 14 px (`text-sm`) — iOS Safari zooms on focus
- **Severity**: medium
- **Where**: apps/web/src/ui/input.tsx:15; apps/web/src/features/library/SearchPage.tsx:280-288; apps/web/src/features/library/AlbumsPage.tsx:94-101; apps/web/src/features/playlists/PlaylistPage.tsx:391-399; apps/web/src/features/playlists/InlineField.tsx:52-70
- **Problem**: `Input` hardcodes `text-sm` (14 px, ui/input.tsx:15) and `pointer-coarse:h-9` grows height but not font size. iOS Safari auto-zooms any focused input under 16 px, so focusing Search/filter jumps the layout and then animates back on blur. InlineField (playlist name/description editing) likewise renders the description at `text-sm` (PlaylistPage line 398) with no size floor.
- **Fix**: In `Input`, use `text-base sm:text-sm` or `text-sm pointer-coarse:text-base` so touch devices get ≥16 px; add `text-base` coarse equivalent to InlineField's className passthrough at call sites. Files: ui/input.tsx, InlineField.tsx.
- **Effort**: S
- **Desktop benefit**: no

- **ID**: LIST-14
- **Title**: Every cover does a canvas average-colour extraction on load; header covers are always lazy
- **Severity**: medium
- **Where**: apps/web/src/features/playlists/Cover.tsx:16-22, 48-72; apps/web/src/features/library/AlbumPage.tsx:120-125; apps/web/src/features/library/ArtistPage.tsx:118-123
- **Problem**: `Cover.onLoad` creates a canvas, `drawImage`s the full decoded image to 1×1, `getImageData`s it and calls `setTone` (lines 56-70) — per image, per mount. Virtualized rows unmount/remount constantly during scroll, so the extraction cost (plus a re-render and a visible colour pop at 0.35 alpha) repeats for the same artwork forever; on a phone CPU during a fling this competes with scroll. Separately, `loading="lazy"` is unconditional (line 53): above-the-fold header covers (AlbumPage `sizes="(min-width: 640px) 208px, 160px"`, lines 123-124) and the search top result delay behind lazy, while the player Cover already supports an `eager` prop this component lacks.
- **Fix**: Cache tone by `artworkId` in a module-level `Map` (check before drawing); skip extraction when the displayed box is <48 px (pass a `tone` opt-out or check `clientWidth`); add an `eager`/`fetchPriority="high"` prop and use it for AlbumPage/ArtistPage headers and SearchPage top result. File: Cover.tsx (+ the two page call sites).
- **Effort**: S
- **Desktop benefit**: yes — less main-thread work while scrolling lists

- **ID**: LIST-15
- **Title**: PlaylistsPage and the sidebar render every playlist unvirtualized, each subscribing to all its items/tracks
- **Severity**: medium
- **Where**: apps/web/src/features/playlists/PlaylistsPage.tsx:13-21, 100-104; apps/web/src/features/playlists/SidebarPlaylists.tsx:26-31, 151-154
- **Problem**: PlaylistsPage maps the full playlist array into cards (lines 100-104) with no virtualization (the plan virtualizes every list >100 rows; this page and the sidebar are exceptions). Worse, each `PlaylistCard` subscribes to *all* its items and tracks just to show a count, total duration and first cover (`usePlaylistItems` + `useTracks(items.map(...))`, lines 15-20) — 50 playlists × 500 tracks means 25k track objects walked on mount. Every `SidebarPlaylistItem` likewise subscribes via `usePlaylistItems` (SidebarPlaylists line 29) for a count badge that is even hidden below `sm` (line 79).
- **Fix**: Virtualize PlaylistsPage grid when >100 playlists (reuse the AlbumsPage lane pattern), and/or add store count/duration selectors so cards don't subscribe to full item/track arrays — at minimum in the sidebar, pass a precomputed count from `usePlaylists()` instead of `usePlaylistItems` per row. Files: PlaylistsPage.tsx, SidebarPlaylists.tsx (selector may live in data/store.ts).
- **Effort**: M
- **Desktop benefit**: yes — big libraries stop paying per-playlist subscriptions

- **ID**: LIST-16
- **Title**: `AlbumRow` horizontal scrollers mount every album and never adapt to fold-inner width
- **Severity**: low
- **Where**: apps/web/src/features/library/AlbumCard.tsx:71-89; apps/web/src/features/library/ArtistPage.tsx:24-32, 41-60, 165-169; apps/web/src/features/library/HomePage.tsx:88-94
- **Problem**: `AlbumRow` maps *all* albums into `overflow-x-auto` cards at fixed `w-36 sm:w-40` (AlbumCard lines 81-87). On ArtistPage the inputs are unbounded (albums + singles/EPs + API `appearsOn`), each card subscribing to `useAlbumTracks` (line 12) — a 200-album artist mounts 200 cards off-screen. On the Fold's inner screen (≈1000 CSS px wide) the fixed 144/160 px cards still force horizontal scrolling instead of wrapping into the available width, and horizontal row-scrolls inside vertical pages create gesture conflicts on touch.
- **Fix**: Cap/wrap: below a threshold keep the row; above it use `flex-wrap` with flexible card widths, or add `content-visibility: auto` + `[contain-intrinsic-size]` to cards as a cheap win. Keep `HomePage`'s capped rows (12, HomePage.tsx:121/140) as-is. Files: AlbumCard.tsx, ArtistPage.tsx.
- **Effort**: M
- **Desktop benefit**: yes — prolific artists render faster

- **ID**: LIST-17
- **Title**: Fixed overscan 8 (4 for album rows) can blank out on fast touch flings
- **Severity**: low
- **Where**: apps/web/src/features/library/TrackList.tsx:414; apps/web/src/features/playlists/VirtualList.tsx:33; apps/web/src/features/library/ArtistsPage.tsx:83; apps/web/src/features/library/AlbumsPage.tsx:69; apps/web/src/features/playlists/HistoryPage.tsx:163
- **Problem**: Overscan is a constant 8 rows everywhere (384 px at 48 px rows; AlbumsPage only 4 *rows of cards*). A hard thumb fling moves far more than that between virtualizer renders, so fast scrolling shows blank gaps at the leading edge — worse with HistoryPage's `onEndReached` appending pages mid-fling. (Raising overscan trades directly against LIST-07's mount cost, which is why the row-weight fix matters first.)
- **Fix**: Make overscan pointer-aware: ~16 on coarse pointers (one cached matchMedia read at virtualizer creation), keep 6–8 on fine pointers; AlbumsPage 4→6 rows on coarse. Files: TrackList.tsx, VirtualList.tsx, ArtistsPage.tsx, AlbumsPage.tsx.
- **Effort**: S
- **Desktop benefit**: yes — fast wheel/trackpad scrolling blanks less

- **ID**: LIST-18
- **Title**: TracksPage re-sorts the whole library on every store change; ArtistsPage comparator re-derives track lists per comparison
- **Severity**: low
- **Where**: apps/web/src/features/library/TracksPage.tsx:29-39; apps/web/src/features/library/logic.ts:18-23; apps/web/src/features/library/ArtistsPage.tsx:65-76; apps/web/src/features/library/hooks.ts:8, 18-20; apps/web/src/data/store.ts:550-557, 654-656
- **Problem**: TracksPage sorts with deps `[version, sort, sortDir]` where `version` bumps on *any* store emit (hooks.ts:8), and `sortTracks` decorates every track with folded title/artist/album strings (`foldText(track.artistIds.map(artistName).join(" "))`, logic.ts:21) before sorting — liking one track re-sorts 10k tracks on a phone CPU, including during initial sync chunk storms while the user scrolls. ArtistsPage's by-track-count sort calls `store.getArtistTracks(id)` twice *per comparison* (lines 70-75); each call allocates a fresh Track[] via `getTracks` (store.ts:550-557) even though the ids are cached.
- **Fix**: ArtistsPage: decorate once — `[...named].map(a => ({a, n: store.artistTrackIds(a.id).length})).sort(...)`, using the cached id arrays (store.ts:634). TracksPage: subscribe to entity-scoped changes (tracks/artists/albums only, via the store's existing `subscribeEntities`, store.ts:129-140) or move sorting into the store's cache like `getAlbums` (store.ts:689-692). Files: ArtistsPage.tsx, TracksPage.tsx, hooks.ts.
- **Effort**: M
- **Desktop benefit**: yes — likes/syncs stop re-sorting the library

- **ID**: LIST-19
- **Title**: Rows are text-selectable — long-press fights text selection instead of cleanly opening the menu
- **Severity**: low
- **Where**: apps/web/src/features/library/TrackList.tsx:205-207; apps/web/src/features/playlists/LikedPage.tsx:41; apps/web/src/features/playlists/HistoryPage.tsx:40; apps/web/src/features/playlists/PlaylistPage.tsx:104-105; apps/web/src/ui/context-menu.tsx:36
- **Problem**: Base UI's long-press (500 ms) works, but no row trigger sets `select-none` or `touch-manipulation` — only menu *items* do (context-menu.tsx:36). On Android Chrome a long-press on row text can start text selection/callout marquee at roughly the same moment the menu opens; on iOS the inline `WebkitTouchCallout: none` from Base UI helps, but selected text highlight still appears. There is also no `touch-manipulation`, so double-tap targets (LIST-01) are subject to double-tap zoom/delay heuristics.
- **Fix**: Add `select-none touch-manipulation` (Tailwind) to the row trigger classNames in TrackList (line 206), LikedPage (41/103/160), HistoryPage (40), PlaylistPage (105). One-line class changes. Files: TrackList.tsx, LikedPage.tsx, HistoryPage.tsx, PlaylistPage.tsx.
- **Effort**: S
- **Desktop benefit**: yes — dragging across rows on desktop stops selecting text

- **ID**: LIST-20
- **Title**: Height chain is `100%`, no `100dvh`, no `viewport-fit=cover` — jumpy on mobile browser chrome, unsafe on notched/foldable screens
- **Severity**: low
- **Where**: apps/web/index.html:5; apps/web/src/index.css:82-95; grep `dvh|safe-area|viewport-fit` across apps/web/src → no matches
- **Problem**: `<meta name="viewport" content="width=device-width, initial-scale=1.0" />` (index.html:5) has no `viewport-fit=cover`, and `html, body, #root { height: 100% }` with `body { overflow: hidden }` (index.css:82-95) — zero uses of `dvh` or `env(safe-area-inset-*)` in the app. On mobile browsers the 100% height tracks the *large* viewport, so fixed bottom chrome (player/tab bar in the shell) can sit under the browser toolbar/gesture area and shift when the toolbar or keyboard (LIST-12) shows/hides — every such resize re-measures all virtualizers mid-scroll. On the Fold's outer screen the camera cutout also sits over content.
- **Fix**: `viewport-fit=cover` in index.html:5; `height: 100%; height: 100dvh` on html/body/#root in index.css; add `env(safe-area-inset-bottom)` padding where the shell docks bottom bars (shell-owned, coordinate). Files: index.html, index.css.
- **Effort**: S
- **Desktop benefit**: no

- **ID**: LIST-21
- **Title**: `AlbumCard` hardcodes `sizes`, underserving cards in wide grids (Search xl, fold-inner)
- **Severity**: low
- **Where**: apps/web/src/features/library/AlbumCard.tsx:29-34; apps/web/src/features/library/SearchPage.tsx:329-333; apps/web/src/features/playlists/Cover.tsx:9, 51-52
- **Problem**: Every AlbumCard tells the browser its slot is `(min-width: 640px) 168px, 148px` (AlbumCard line 33), whatever context renders it. In the albums grid that's roughly right by accident (CARD_MIN keeps cards 158–190 px), but SearchPage's grid goes to `xl:grid-cols-5` (SearchPage line 329) where cards are ~220 px+: browser computes need from the *declared* 168 px, so at DPR 3 it picks the 512w image for a slot needing ~660 device px — visibly soft artwork on exactly the large screens (Fold inner included) where covers are most prominent. `Cover` accepts `sizes` (Cover.tsx:9) but AlbumCard never forwards a context-appropriate one.
- **Fix**: Add an optional `sizes` prop to `AlbumCard` forwarded to `Cover`; pass slot-matching values from SearchPage (e.g. `(min-width: 1280px) 22vw, (min-width: 1024px) 30vw, (min-width: 640px) 30vw, 44vw`) and from the AlbumsPage grid. Files: AlbumCard.tsx, SearchPage.tsx, AlbumsPage.tsx.
- **Effort**: S
- **Desktop benefit**: yes — sharper covers in wide grids
