import type { Album, Artist, LikeKind, Track } from "../api/types";
import { store } from "./store";

export type SearchKind = "artist" | "album" | "track";

export interface SearchHit {
  kind: SearchKind;
  id: string;
  score: number;
}

export interface SearchGroups {
  artists: Artist[];
  albums: Album[];
  tracks: Track[];
}

interface IndexedEntry {
  key: string;
  kind: SearchKind;
  id: string;
  tokens: Map<string, number>;
}

const TITLE_WEIGHT = 1;
const ARTIST_WEIGHT = 0.65;
const ALBUM_WEIGHT = 0.45;
const EXACT_BONUS = 1.6;
const LIKED_BONUS = 1.08;

export function foldText(text: string): string {
  return text
    .normalize("NFKD")
    .replace(/\p{M}+/gu, "")
    .toLowerCase()
    .replace(/ß/g, "ss");
}

export function tokenize(text: string): string[] {
  return foldText(text)
    .split(/[^\p{L}\p{N}]+/u)
    .filter((token) => token.length > 0);
}

function entryKey(kind: SearchKind, id: string): string {
  return `${kind}:${id}`;
}

function addTokens(target: Map<string, number>, text: string, weight: number) {
  for (const token of tokenize(text)) {
    const previous = target.get(token);
    if (previous === undefined || weight > previous) target.set(token, weight);
  }
}

export class SearchIndex {
  private entries = new Map<string, IndexedEntry>();
  private postings = new Map<string, Map<string, number>>();
  private tokensSorted: string[] | null = null;

  clear() {
    this.entries.clear();
    this.postings.clear();
    this.tokensSorted = null;
  }

  put(kind: SearchKind, id: string, tokens: Map<string, number>) {
    const key = entryKey(kind, id);
    this.remove(key);
    if (tokens.size === 0) return;
    const entry: IndexedEntry = { key, kind, id, tokens };
    this.entries.set(key, entry);
    for (const [token, weight] of tokens) {
      let posting = this.postings.get(token);
      if (posting === undefined) {
        posting = new Map();
        this.postings.set(token, posting);
      }
      posting.set(key, weight);
    }
    this.tokensSorted = null;
  }

  removeKey(kind: SearchKind, id: string) {
    this.remove(entryKey(kind, id));
  }

  private remove(key: string) {
    const entry = this.entries.get(key);
    if (entry === undefined) return;
    this.entries.delete(key);
    for (const token of entry.tokens.keys()) {
      const posting = this.postings.get(token);
      if (posting === undefined) continue;
      posting.delete(key);
      if (posting.size === 0) this.postings.delete(token);
    }
    this.tokensSorted = null;
  }

  private sortedTokens(): string[] {
    if (this.tokensSorted === null) {
      this.tokensSorted = [...this.postings.keys()].sort();
    }
    return this.tokensSorted;
  }

  prepare() {
    this.sortedTokens();
  }

  query(
    text: string,
    limit = 30,
    isLiked: (kind: LikeKind, id: string) => boolean = () => false,
  ): SearchHit[] {
    const queryTokens = tokenize(text);
    if (queryTokens.length === 0) return [];
    const sorted = this.sortedTokens();
    const perToken: Map<string, number>[] = [];
    for (const queryToken of queryTokens) {
      const found = new Map<string, number>();
      let low = 0;
      let high = sorted.length;
      while (low < high) {
        const mid = (low + high) >> 1;
        if ((sorted[mid] ?? "") < queryToken) low = mid + 1;
        else high = mid;
      }
      let index = low;
      while (index < sorted.length) {
        const token = sorted[index] ?? "";
        if (!token.startsWith(queryToken)) break;
        const posting = this.postings.get(token);
        if (posting !== undefined) {
          const multiplier = token === queryToken ? EXACT_BONUS : 1;
          for (const [key, weight] of posting) {
            const score = weight * multiplier;
            const previous = found.get(key);
            if (previous === undefined || score > previous) found.set(key, score);
          }
        }
        index += 1;
      }
      if (found.size === 0) return [];
      perToken.push(found);
    }
    if (limit <= 0) return [];
    perToken.sort((a, b) => a.size - b.size);
    const smallest = perToken[0];
    if (smallest === undefined) return [];
    const best: SearchHit[] = [];
    const worse = (a: SearchHit, b: SearchHit): boolean => {
      if (a.score !== b.score) return a.score < b.score;
      if (a.kind !== b.kind) return a.kind > b.kind;
      return a.id > b.id;
    };
    for (const [key, firstScore] of smallest) {
      let score = firstScore;
      let matchedAll = true;
      for (let i = 1; i < perToken.length; i += 1) {
        const value = perToken[i]?.get(key);
        if (value === undefined) {
          matchedAll = false;
          break;
        }
        score += value;
      }
      if (!matchedAll) continue;
      const entry = this.entries.get(key);
      if (entry === undefined) continue;
      if (isLiked(entry.kind, entry.id)) score *= LIKED_BONUS;
      const hit: SearchHit = { kind: entry.kind, id: entry.id, score };
      const last = best[best.length - 1];
      if (best.length >= limit && last !== undefined && !worse(last, hit)) continue;
      let position = best.length;
      while (position > 0) {
        const previous = best[position - 1];
        if (previous !== undefined && worse(previous, hit)) {
          best[position] = previous;
          position -= 1;
        } else {
          break;
        }
      }
      if (position < limit) best[position] = hit;
      if (best.length > limit) best.length = limit;
    }
    return best;
  }
}

const index = new SearchIndex();
let initialized = false;

function addArtist(artist: Artist) {
  const tokens = new Map<string, number>();
  addTokens(tokens, artist.name, TITLE_WEIGHT);
  index.put("artist", artist.id, tokens);
}

function addAlbum(album: Album) {
  const tokens = new Map<string, number>();
  addTokens(tokens, album.title, TITLE_WEIGHT);
  const artist = store.getArtist(album.artistId);
  if (artist !== undefined) addTokens(tokens, artist.name, ARTIST_WEIGHT);
  index.put("album", album.id, tokens);
}

function addTrack(track: Track) {
  const tokens = new Map<string, number>();
  addTokens(tokens, track.title, TITLE_WEIGHT);
  for (const artistId of track.artistIds) {
    const artist = store.getArtist(artistId);
    if (artist !== undefined) addTokens(tokens, artist.name, ARTIST_WEIGHT);
  }
  const album = store.getAlbum(track.albumId);
  if (album !== undefined) addTokens(tokens, album.title, ALBUM_WEIGHT);
  index.put("track", track.id, tokens);
}

export function rebuildSearchIndex() {
  index.clear();
  const data = store.snapshot();
  for (const artist of data.artists) addArtist(artist);
  for (const album of data.albums) addAlbum(album);
  for (const track of data.tracks) addTrack(track);
  index.prepare();
}

export function initSearch(): void {
  if (initialized) return;
  initialized = true;
  rebuildSearchIndex();
  store.subscribeEntities((affected) => {
    if (affected.reset) {
      rebuildSearchIndex();
      return;
    }
    for (const id of affected.artists) {
      index.removeKey("artist", id);
      const artist = store.getArtist(id);
      if (artist !== undefined) addArtist(artist);
    }
    for (const id of affected.albums) {
      index.removeKey("album", id);
      const album = store.getAlbum(id);
      if (album !== undefined) addAlbum(album);
    }
    for (const id of affected.tracks) {
      index.removeKey("track", id);
      const track = store.getTrack(id);
      if (track !== undefined) addTrack(track);
    }
  });
}

export function search(text: string, limit = 30): SearchHit[] {
  return index.query(text, limit, (kind, id) => store.isLiked(kind, id));
}

export function searchGroups(text: string, limit = 30): SearchGroups {
  const hits = search(text, limit);
  const artists: Artist[] = [];
  const albums: Album[] = [];
  const tracks: Track[] = [];
  for (const hit of hits) {
    if (hit.kind === "artist") {
      const artist = store.getArtist(hit.id);
      if (artist !== undefined) artists.push(artist);
    } else if (hit.kind === "album") {
      const album = store.getAlbum(hit.id);
      if (album !== undefined) albums.push(album);
    } else {
      const track = store.getTrack(hit.id);
      if (track !== undefined) tracks.push(track);
    }
  }
  return { artists, albums, tracks };
}

export function getSearchIndex(): SearchIndex {
  return index;
}
