import type { Album } from "../../api/types";
import type { SearchHit } from "../../data/search";
import { foldText } from "../../data/text";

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
