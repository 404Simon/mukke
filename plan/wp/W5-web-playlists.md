# W5: Playlists, likes, history UI

## Owns

`apps/web/src/features/playlists/**`, `apps/web/src/routes/_app/{playlists,liked,history}*`.

## Depends on

W1, S6.

## Tasks

1. Mutations module for playlists and likes: each call updates the store optimistically, calls the API with client-generated UUIDv7 IDs, and rolls back with a toast on error.
2. Sidebar section with the user's playlists through `extension.ts`. Drop tracks from any `TrackList` onto a playlist in the sidebar to append them.
3. Playlist page: name and description edited inline, track count and duration, play and shuffle, a virtualized item list with drag to reorder and multi-select to move or remove, and a delete action with confirmation.
4. "Add to playlist" command and submenu for the context menus of W3 and W4. It includes "New playlist" and shows a toast with an undo action.
5. Liked page with tabs for tracks, albums and artists.
6. History page: virtualized list grouped by day from `GET /history`, with infinite scroll. A stats tab shows the top tracks, albums and artists for 7 days, 30 days, a year and all time.
7. Hidden for guests.

## Acceptance

- Creating a playlist, adding 300 tracks, reordering and deleting feels instant: the UI updates in the same frame as the input.
- Two browsers logged in as the same user see each other's playlist changes within 1 s.
- Playwright covers create, rename, add, reorder, remove, delete, like and unlike.

## Contracts

- Playback: W2 exports the active controller as `player` from `apps/web/src/audio/index.ts`. W5 calls `player.playQueue(trackIds, index, contextLabel)`, `player.enqueue(...)`, and for shuffle `player.setShuffle(true)` then `playQueue`. W7 later swaps the implementation behind that same object.
- Context menus: `apps/web/src/features/playlists` exports `AddToPlaylistMenuItems` (playlists plus New playlist) and `addTracksToPlaylist(trackIds, playlistId)`. W3 and W4 import them into their context menus. A palette command creates a new playlist.
- Track drags use `dataTransfer` type `application/x-mukke-tracks` carrying a JSON array of track IDs.

## Verify

`scripts/wp-check W5` passes.
