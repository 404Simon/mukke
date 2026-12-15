import type { Track } from "../api/types";
import { foldText } from "./search";

export type TrackSort = "title" | "artist" | "album" | "duration" | "added";
export type SortDir = "asc" | "desc";

function compareText(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

export function sortTracks(
  tracks: readonly Track[],
  sort: TrackSort,
  dir: SortDir,
  artistName: (artistId: string) => string,
  albumTitle: (albumId: string) => string,
): Track[] {
  const decorated = tracks.map((track) => ({
    track,
    title: foldText(track.sortTitle.length > 0 ? track.sortTitle : track.title),
    artist: foldText(track.artistIds.map(artistName).join(" ")),
    album: foldText(albumTitle(track.albumId)),
  }));
  const sign = dir === "asc" ? 1 : -1;
  decorated.sort((a, b) => {
    let result = 0;
    switch (sort) {
      case "title":
        result = compareText(a.title, b.title);
        break;
      case "artist":
        result = compareText(a.artist, b.artist);
        break;
      case "album":
        result = compareText(a.album, b.album);
        break;
      case "duration":
        result = a.track.durationMs - b.track.durationMs;
        break;
      case "added":
        result = a.track.addedAt - b.track.addedAt;
        break;
    }
    if (result !== 0) return result * sign;
    return compareText(a.track.id, b.track.id);
  });
  return decorated.map((item) => item.track);
}
