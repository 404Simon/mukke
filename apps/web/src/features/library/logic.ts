import type { Album, Track } from "../../api/types";
import { foldText, type SearchHit } from "../../data/search";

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

export function filterAlbums(
  albums: readonly Album[],
  query: string,
  artistName: (artistId: string) => string,
): Album[] {
  const tokens = foldText(query).split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  if (tokens.length === 0) return [...albums];
  return albums.filter((album) => {
    const text = foldText(`${album.title} ${artistName(album.artistId)}`);
    return tokens.every((token) => text.includes(token));
  });
}

export function sampleAlbums(albums: readonly Album[], count: number, seed: number): Album[] {
  const copy = [...albums];
  let state = (Math.imul(seed + 1, 0x9e3779b1) ^ 0x85ebca6b) >>> 0;
  const random = () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state / 4294967296;
  };
  for (let i = copy.length - 1; i > 0; i -= 1) {
    const j = Math.floor(random() * (i + 1));
    const a = copy[i];
    const b = copy[j];
    if (a !== undefined && b !== undefined) {
      copy[i] = b;
      copy[j] = a;
    }
  }
  return copy.slice(0, Math.max(0, Math.min(count, copy.length)));
}

export interface ArtistAlbumGroups {
  albums: Album[];
  singlesAndEps: Album[];
}

export function groupArtistAlbums(albums: readonly Album[]): ArtistAlbumGroups {
  const primary: Album[] = [];
  const singlesAndEps: Album[] = [];
  for (const album of albums) {
    if (album.releaseType === "single" || album.releaseType === "ep") singlesAndEps.push(album);
    else primary.push(album);
  }
  return { albums: primary, singlesAndEps };
}

export interface SelectionState {
  selected: Set<string>;
  anchor: string | null;
}

export interface SelectionMods {
  shiftKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
}

export function updateSelection(
  current: SelectionState,
  clicked: string,
  orderedIds: readonly string[],
  mods: SelectionMods,
): SelectionState {
  if (mods.shiftKey && current.anchor !== null) {
    const from = orderedIds.indexOf(current.anchor);
    const to = orderedIds.indexOf(clicked);
    if (from >= 0 && to >= 0) {
      const next = new Set(current.selected);
      const start = Math.min(from, to);
      const end = Math.max(from, to);
      for (let index = start; index <= end; index += 1) {
        const id = orderedIds[index];
        if (id !== undefined) next.add(id);
      }
      return { selected: next, anchor: current.anchor };
    }
  }
  if (mods.ctrlKey || mods.metaKey) {
    const next = new Set(current.selected);
    if (next.has(clicked)) next.delete(clicked);
    else next.add(clicked);
    return { selected: next, anchor: clicked };
  }
  return { selected: new Set([clicked]), anchor: clicked };
}

export interface SplitSearchHits {
  top: SearchHit | undefined;
  artists: SearchHit[];
  albums: SearchHit[];
  tracks: SearchHit[];
}

export function splitSearchHits(hits: readonly SearchHit[]): SplitSearchHits {
  const top = hits[0];
  const artists: SearchHit[] = [];
  const albums: SearchHit[] = [];
  const tracks: SearchHit[] = [];
  for (const hit of hits.slice(1)) {
    if (hit.kind === "artist") artists.push(hit);
    else if (hit.kind === "album") albums.push(hit);
    else tracks.push(hit);
  }
  return { top, artists, albums, tracks };
}

export function uniqueIds(ids: readonly string[]): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const id of ids) {
    if (seen.has(id)) continue;
    seen.add(id);
    result.push(id);
  }
  return result;
}
