# W1: Web shell, auth, data layer

## Owns

`apps/web/src/{api,data,shell,ui}/**`, `apps/web/src/routes/{__root,login,guest,_app}.tsx`, `apps/web/src/main.tsx`, `apps/web/src/index.css`.

## Depends on

WP0. Read [web-ui.md](../web-ui.md) before starting.

## Tasks

### UI primitives

1. Build the primitives listed in web-ui.md in `src/ui`, with base-ui, cva and `cn()`. Each has light and dark styles, coarse pointer sizes and keyboard support. A `/dev/ui` route (dev builds only) shows all of them.

### Shell

2. App layout: resizable and collapsible sidebar, topbar with back, forward and the search trigger, the main area, a right panel slot and a player bar slot. On narrow screens: a drawer, a mini player slot and a bottom tab bar.
3. Extension registry: the shell loads `src/features/*/extension.ts` with `import.meta.glob` (eager). Each extension may export `nav` items, `commands`, `keybindings`, and the slots `playerBar`, `miniPlayer`, `rightPanel` (with tab name) and `topbarRight`. Phase 2 workpackages plug in there without editing shell files.
4. Command palette (`Ctrl+K`, `Cmd+K`) with sections for the library search results (from the data layer), playlists and registered commands. Virtualized results, `j`, `k` and arrow keys, `Enter` to run.
5. Keybinding dispatcher with scopes, ignored while typing in inputs, and a `?` help sheet that lists every registered key.
6. Theme switch (system, light, dark) stored in localStorage. Toasts.

### Auth

7. `/login` (username and password) and `/guest` (8-digit PIN with a numeric keypad). After login, go back to the page the user came from. `GET /auth/me` decides on start whether to show the app or the login page. A 401 from any call or a `logout` frame sends the user to `/login`.

### Data layer

8. `src/api`: an `openapi-fetch` client that adds `X-Mukke: 1`, turns error bodies into a typed `ApiError`, and exposes the typed paths.
9. `src/data/store.ts`: the normalized in-memory library store from [architecture.md](../architecture.md), with indexes (album to tracks in disc and track order, artist to albums, artist to tracks, playlist to items in position order, liked sets per kind). Selector hooks: `useTrack`, `useTracks(ids)`, `useAlbum`, `useAlbumTracks`, `useAlbums(sort)`, `useArtist`, `useArtists(sort)`, `useArtistAlbums`, `usePlaylists`, `usePlaylist`, `usePlaylistItems`, `useIsLiked(kind, id)`, `useLiked(kind)`, `useLibraryCounts`.
10. Optimistic writes: `store.applyOptimistic(patch) -> rollback`. A later sync change replaces the optimistic entry.
11. `src/data/persist.ts`: Dexie tables for each entity and a `meta` table with `since` and the user ID. On start, load everything in one transaction and fill the store before the first render of library views. Writes from sync go to Dexie in batches inside one transaction. A different user ID clears the database.
12. `src/data/sync.ts`: on start and on each `changed` frame (debounced by 300 ms), page through `/sync` until `hasMore` is false. Handle `reset`. Show a progress bar on the first full sync.
13. `src/data/search.ts`: the in-memory prefix index. Fold tokens to lowercase without diacritics (NFKD, strip marks, `ß` to `ss`). Rank exact token matches over prefix matches, titles over artists, and liked items slightly higher. Update it from store changes without a full rebuild.
14. `src/data/ws.ts`: the WebSocket client. One socket per browser, held by the tab that owns the Web Lock `mukke-device`. Reconnect with backoff from 0.5 s to 15 s, ping every 20 s, measure the clock offset from `pong.serverTime`. Typed `on(t, handler)` subscriptions for other features. Other tabs show the "open in another tab" banner with a button that takes over the lock.
15. Device ID: a UUIDv7 in localStorage, sent in `hello`. Device name defaults to the browser and OS, for example "Firefox on Linux".

## Acceptance

- With IndexedDB filled with 20,000 generated tracks, the app is interactive in under 300 ms after the HTML loads on the Dell.
- Search over 20,000 tracks takes under 8 ms per keystroke (Vitest benchmark).
- Initial JS stays under 250 KB gzipped.
- Vitest covers the store indexes, optimistic rollback, sync paging and reset, and search folding.
- Playwright: login, logout, guest login, the command palette opening and running a command.

## Verify

`scripts/wp-check W1` passes.
