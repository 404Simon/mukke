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
const SLICE_MS = 4;
const FOLD_CACHE_LIMIT = 50_000;

const foldCache = new Map<string, string>();

export function foldText(text: string): string {
  const cached = foldCache.get(text);
  if (cached !== undefined) return cached;
  const folded = text
    .normalize("NFKD")
    .replace(/\p{M}+/gu, "")
    .toLowerCase()
    .replace(/ß/g, "ss");
  if (foldCache.size < FOLD_CACHE_LIMIT) foldCache.set(text, folded);
  return folded;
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
  private postings = new Map<string, Map<IndexedEntry, number>>();
  private tokensSorted: string[] | null = null;

  clear() {
    this.entries.clear();
    this.postings.clear();
    this.tokensSorted = null;
  }

  private tokenIndex(token: string): number {
    const sorted = this.tokensSorted ?? [];
    let low = 0;
    let high = sorted.length;
    while (low < high) {
      const mid = (low + high) >> 1;
      if ((sorted[mid] ?? "") < token) low = mid + 1;
      else high = mid;
    }
    return low;
  }

  private insertSortedToken(token: string) {
    if (this.tokensSorted === null) return;
    const at = this.tokenIndex(token);
    if (this.tokensSorted[at] !== token) this.tokensSorted.splice(at, 0, token);
  }

  private removeSortedToken(token: string) {
    if (this.tokensSorted === null) return;
    const at = this.tokenIndex(token);
    if (this.tokensSorted[at] === token) this.tokensSorted.splice(at, 1);
  }

  put(kind: SearchKind, id: string, tokens: Map<string, number>) {
    const key = entryKey(kind, id);
    this.removeKey(kind, id);
    if (tokens.size === 0) return;
    const entry: IndexedEntry = { key, kind, id, tokens };
    this.entries.set(key, entry);
    for (const [token, weight] of tokens) {
      let posting = this.postings.get(token);
      const created = posting === undefined;
      if (posting === undefined) {
        posting = new Map();
        this.postings.set(token, posting);
      }
      posting.set(entry, weight);
      if (created) this.insertSortedToken(token);
    }
  }

  removeKey(kind: SearchKind, id: string) {
    const key = entryKey(kind, id);
    const entry = this.entries.get(key);
    if (entry === undefined) return;
    this.entries.delete(key);
    for (const token of entry.tokens.keys()) {
      const posting = this.postings.get(token);
      if (posting === undefined) continue;
      posting.delete(entry);
      if (posting.size === 0) {
        this.postings.delete(token);
        this.removeSortedToken(token);
      }
    }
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
    const perToken: Map<IndexedEntry, number>[] = [];
    for (const queryToken of queryTokens) {
      const found = new Map<IndexedEntry, number>();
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
          for (const [entry, weight] of posting) {
            const score = weight * multiplier;
            const previous = found.get(entry);
            if (previous === undefined || score > previous) found.set(entry, score);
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
    for (const [entry, firstScore] of smallest) {
      let score = firstScore;
      let matchedAll = true;
      for (let i = 1; i < perToken.length; i += 1) {
        const value = perToken[i]?.get(entry);
        if (value === undefined) {
          matchedAll = false;
          break;
        }
        score += value;
      }
      if (!matchedAll) continue;
      if (isLiked(entry.kind, entry.id)) score *= LIKED_BONUS;
      const last = best[best.length - 1];
      if (best.length >= limit && last !== undefined) {
        if (score < last.score) continue;
        if (score === last.score) {
          if (entry.kind > last.kind) continue;
          if (entry.kind === last.kind && entry.id >= last.id) continue;
        }
      }
      const hit: SearchHit = { kind: entry.kind, id: entry.id, score };
      let position = best.length;
      while (position > 0) {
        const previous = best[position - 1];
        if (previous !== undefined && (previous.score < score || (previous.score === score && (previous.kind > hit.kind || (previous.kind === hit.kind && previous.id > hit.id))))) {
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

function artistTokens(artist: Artist): Map<string, number> {
  const tokens = new Map<string, number>();
  addTokens(tokens, artist.name, TITLE_WEIGHT);
  return tokens;
}

function albumTokens(album: Album): Map<string, number> {
  const tokens = new Map<string, number>();
  addTokens(tokens, album.title, TITLE_WEIGHT);
  const artist = store.getArtist(album.artistId);
  if (artist !== undefined) addTokens(tokens, artist.name, ARTIST_WEIGHT);
  return tokens;
}

function trackTokens(track: Track): Map<string, number> {
  const tokens = new Map<string, number>();
  addTokens(tokens, track.title, TITLE_WEIGHT);
  for (const artistId of track.artistIds) {
    const artist = store.getArtist(artistId);
    if (artist !== undefined) addTokens(tokens, artist.name, ARTIST_WEIGHT);
  }
  const album = store.getAlbum(track.albumId);
  if (album !== undefined) addTokens(tokens, album.title, ALBUM_WEIGHT);
  return tokens;
}

let index = new SearchIndex();
let buildingIndex: SearchIndex | null = null;
let initialized = false;
let ready = false;
let buildGeneration = 0;
let buildTimer: ReturnType<typeof setTimeout> | null = null;

function cancelBuild() {
  buildGeneration += 1;
  buildingIndex = null;
  if (buildTimer !== null) {
    clearTimeout(buildTimer);
    buildTimer = null;
  }
}

function scheduleBuild() {
  cancelBuild();
  const generation = buildGeneration;
  const data = store.snapshot();
  const artistIds = data.artists.map((artist) => artist.id);
  const albumIds = data.albums.map((album) => album.id);
  const trackIds = data.tracks.map((track) => track.id);
  const nextIndex = new SearchIndex();
  buildingIndex = nextIndex;
  if (artistIds.length + albumIds.length + trackIds.length === 0) {
    nextIndex.prepare();
    index = nextIndex;
    buildingIndex = null;
    return;
  }
  let stage = 0;
  let offset = 0;
  const step = () => {
    buildTimer = null;
    if (generation !== buildGeneration) return;
    const started = performance.now();
    let processed = 0;
    for (;;) {
      let id: string | undefined;
      if (stage === 0) {
        id = artistIds[offset];
        if (id !== undefined) {
          offset += 1;
          const artist = store.getArtist(id);
          if (artist !== undefined) nextIndex.put("artist", id, artistTokens(artist));
        }
      } else if (stage === 1) {
        id = albumIds[offset];
        if (id !== undefined) {
          offset += 1;
          const album = store.getAlbum(id);
          if (album !== undefined) nextIndex.put("album", id, albumTokens(album));
        }
      } else if (stage === 2) {
        id = trackIds[offset];
        if (id !== undefined) {
          offset += 1;
          const track = store.getTrack(id);
          if (track !== undefined) nextIndex.put("track", id, trackTokens(track));
        }
      } else {
        break;
      }
      if (id === undefined) {
        stage += 1;
        offset = 0;
        continue;
      }
      processed += 1;
      if (processed % 32 === 0 && performance.now() - started >= SLICE_MS) break;
    }
    if (stage === 3) {
      nextIndex.prepare();
      if (generation !== buildGeneration) return;
      index = nextIndex;
      if (buildingIndex === nextIndex) buildingIndex = null;
      ready = true;
      store.bumpVersion();
      return;
    }
    buildTimer = setTimeout(step, 0);
  };
  buildTimer = setTimeout(step, 0);
}

function rebuildSearchIndexNow() {
  const fresh = new SearchIndex();
  const data = store.snapshot();
  for (const artist of data.artists) fresh.put("artist", artist.id, artistTokens(artist));
  for (const album of data.albums) fresh.put("album", album.id, albumTokens(album));
  for (const track of data.tracks) fresh.put("track", track.id, trackTokens(track));
  fresh.prepare();
  index = fresh;
}

export function rebuildSearchIndex() {
  cancelBuild();
  rebuildSearchIndexNow();
  ready = true;
}

interface PendingUpdate {
  kind: SearchKind;
  id: string;
}

const pendingUpdates: PendingUpdate[] = [];
let pendingHead = 0;
let updateTimer: ReturnType<typeof setTimeout> | null = null;

function applyUpdateTo(target: SearchIndex, kind: SearchKind, id: string) {
  if (kind === "artist") {
    const artist = store.getArtist(id);
    if (artist === undefined) target.removeKey("artist", id);
    else target.put("artist", id, artistTokens(artist));
  } else if (kind === "album") {
    const album = store.getAlbum(id);
    if (album === undefined) target.removeKey("album", id);
    else target.put("album", id, albumTokens(album));
  } else {
    const track = store.getTrack(id);
    if (track === undefined) target.removeKey("track", id);
    else target.put("track", id, trackTokens(track));
  }
}

function processPendingUpdates() {
  updateTimer = null;
  const started = performance.now();
  let processed = 0;
  while (pendingHead < pendingUpdates.length) {
    const update = pendingUpdates[pendingHead];
    pendingHead += 1;
    if (update === undefined) continue;
    applyUpdateTo(index, update.kind, update.id);
    if (buildingIndex !== null && buildingIndex !== index) {
      applyUpdateTo(buildingIndex, update.kind, update.id);
    }
    processed += 1;
    if (processed % 32 === 0 && performance.now() - started >= SLICE_MS) break;
  }
  if (pendingHead >= pendingUpdates.length) {
    pendingUpdates.length = 0;
    pendingHead = 0;
  } else {
    updateTimer = setTimeout(processPendingUpdates, 0);
  }
}

export function initSearch(): void {
  if (initialized) return;
  initialized = true;
  store.subscribeEntities((affected) => {
    if (affected.reset) {
      scheduleBuild();
      return;
    }
    for (const id of affected.artists) pendingUpdates.push({ kind: "artist", id });
    for (const id of affected.albums) pendingUpdates.push({ kind: "album", id });
    for (const id of affected.tracks) pendingUpdates.push({ kind: "track", id });
    if (updateTimer === null && pendingUpdates.length > pendingHead) processPendingUpdates();
  });
  scheduleBuild();
}

function fallbackQuery(text: string, limit: number): SearchHit[] {
  const queryTokens = tokenize(text);
  if (queryTokens.length === 0 || limit <= 0) return [];
  const data = store.snapshot();
  const hits: SearchHit[] = [];
  const consider = (kind: SearchKind, id: string, tokens: Map<string, number>) => {
    let score = 0;
    for (const queryToken of queryTokens) {
      let best = 0;
      for (const [token, weight] of tokens) {
        if (!token.startsWith(queryToken)) continue;
        const value = weight * (token === queryToken ? EXACT_BONUS : 1);
        if (value > best) best = value;
      }
      if (best === 0) return;
      score += best;
    }
    if (store.isLiked(kind, id)) score *= LIKED_BONUS;
    hits.push({ kind, id, score });
  };
  for (const artist of data.artists) consider("artist", artist.id, artistTokens(artist));
  for (const album of data.albums) consider("album", album.id, albumTokens(album));
  for (const track of data.tracks) consider("track", track.id, trackTokens(track));
  hits.sort(
    (a, b) =>
      b.score - a.score ||
      (a.kind < b.kind ? -1 : a.kind > b.kind ? 1 : 0) ||
      (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
  );
  return hits.slice(0, limit);
}

export function search(text: string, limit = 30): SearchHit[] {
  if (ready) return index.query(text, limit, (kind, id) => store.isLiked(kind, id));
  return fallbackQuery(text, limit);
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
