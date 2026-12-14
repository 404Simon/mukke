# W3: Library and search UI

## Owns

`apps/web/src/features/library/**`, `apps/web/src/routes/_app/{index,albums,artists,tracks,search}*`.

## Depends on

W1, W2, S4, S5.

## Tasks

1. Home: recently added albums, recently played (from `GET /history`, users only), liked albums, and a random albums row with a refresh button.
2. Albums: a virtualized grid with sort by title, artist, year and date added, and a filter field. Each cell shows the cover, title, artist and year, with a play button on hover.
3. Album page: large cover, title, artist link, year, track count and total duration. Then the track list with disc headers, play all, shuffle, like, add to queue and add to playlist through a menu that W5 provides as an extension command.
4. Artists: a virtualized list with sort by name or by number of tracks. The artist page shows albums, singles and EPs, "appears on", and the artist's tracks.
5. Tracks: one virtualized table of all tracks with sortable columns (title, artist, album, duration, date added) and multi-select with shift and ctrl. A context menu: play, play next, add to queue, add to playlist, like, go to album, go to artist. The add-to-playlist entry uses W5's `AddToPlaylistMenuItems` component.
6. Search page: results from the local index grouped by kind, with the top result first. It updates per keystroke without a debounce.
7. A shared `TrackList` component with fixed row height, keyboard navigation, drag sources for playlists, a playing indicator on the current track, and an `extension.ts` that registers the context menu commands.
8. Guests see the same pages without like and playlist actions.

## Acceptance

- Scrolling the album grid and the tracks table with 20,000 tracks stays at 60 fps on the Dell (Chrome performance panel, no long tasks over 50 ms).
- Every action has a keyboard path and appears in the command palette.
- Playwright: open an album, play it, open the artist page, search and play a result.

## Verify

`scripts/wp-check W3` passes.
