import { useMemo, useRef, useSyncExternalStore } from "react";
import type {
  Album,
  Artist,
  Like,
  LikeKind,
  Playlist,
  PlaylistItem,
  Track,
} from "../api/types";
import { sortTracks, type SortDir, type TrackSort } from "./sort";

export type EntityKind = "artist" | "album" | "track" | "playlist" | "playlistItem" | "like";
export type EntityOp = "upsert" | "delete";
export type EntityData = Artist | Album | Track | Playlist | PlaylistItem | Like;

export interface EntityPatch {
  entity: EntityKind;
  op: EntityOp;
  id: string;
  data?: EntityData | null;
}

export interface StorePatch {
  changes: EntityPatch[];
}

export interface StoreData {
  artists: Artist[];
  albums: Album[];
  tracks: Track[];
  playlists: Playlist[];
  playlistItems: PlaylistItem[];
  likes: Like[];
}

export interface Affected {
  reset: boolean;
  artists: Set<string>;
  albums: Set<string>;
  tracks: Set<string>;
  playlists: Set<string>;
  playlistItems: Set<string>;
  likes: Set<string>;
}

export type AffectedKind = "artists" | "albums" | "tracks" | "playlists" | "playlistItems" | "likes";

const AFFECTED_KINDS: readonly AffectedKind[] = [
  "artists",
  "albums",
  "tracks",
  "playlists",
  "playlistItems",
  "likes",
];

export const KIND_OF: Record<EntityKind, AffectedKind> = {
  artist: "artists",
  album: "albums",
  track: "tracks",
  playlist: "playlists",
  playlistItem: "playlistItems",
  like: "likes",
};

export type AlbumSort = "title" | "artist" | "year" | "added";
export type ArtistSort = "name" | "tracks";

export interface LibraryCounts {
  artists: number;
  albums: number;
  tracks: number;
  playlists: number;
}

export interface ArtistCounts {
  tracks: number;
  albums: number;
}

export interface PlaylistSummary {
  count: number;
  durationMs: number;
  artworkIds: string[];
}

const SUMMARY_COVERS = 4;

export function likeKey(kind: LikeKind, itemId: string): string {
  return `${kind}:${itemId}`;
}

function emptyAffected(reset = false): Affected {
  return {
    reset,
    artists: new Set(),
    albums: new Set(),
    tracks: new Set(),
    playlists: new Set(),
    playlistItems: new Set(),
    likes: new Set(),
  };
}

function parseLikeKey(key: string): { kind: LikeKind; itemId: string } | null {
  const index = key.indexOf(":");
  if (index < 0) return null;
  const kind = key.slice(0, index);
  if (kind !== "track" && kind !== "album" && kind !== "artist") return null;
  return { kind, itemId: key.slice(index + 1) };
}

function compareStrings(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

interface OptimisticEntry {
  token: symbol;
  entity: EntityKind;
  id: string;
  prior: EntityData | undefined;
}

export class LibraryStore {
  private artists = new Map<string, Artist>();
  private albums = new Map<string, Album>();
  private tracks = new Map<string, Track>();
  private playlists = new Map<string, Playlist>();
  private playlistItems = new Map<string, PlaylistItem>();
  private likes = new Map<string, Like>();

  private albumTracks = new Map<string, Set<string>>();
  private artistAlbums = new Map<string, Set<string>>();
  private artistTracks = new Map<string, Set<string>>();
  private playlistItemsByPlaylist = new Map<string, Set<string>>();
  private likedByKind: Record<LikeKind, Set<string>> = {
    track: new Set(),
    album: new Set(),
    artist: new Set(),
  };

  private playlistsByTrack = new Map<string, Set<string>>();
  private albumTrackCache = new Map<string, string[]>();
  private artistAlbumCache = new Map<string, string[]>();
  private artistTrackCache = new Map<string, string[]>();
  private playlistItemCache = new Map<string, string[]>();
  private albumSortCache = new Map<AlbumSort, Album[]>();
  private artistSortCache = new Map<ArtistSort, Artist[]>();
  private sortedTrackCache = new Map<string, Track[]>();
  private artistCountsCache = new Map<string, ArtistCounts>();
  private playlistsCache: Playlist[] | null = null;
  private playlistItemsArrayCache = new Map<string, PlaylistItem[]>();
  private playlistSummaryCache = new Map<string, PlaylistSummary>();
  private likedCache: Partial<Record<LikeKind, string[]>> = {};

  private optimistic = new Map<string, OptimisticEntry>();
  private listeners = new Set<() => void>();
  private entityListeners = new Set<(affected: Affected) => void>();
  private kindListeners = new Set<{ kinds: ReadonlySet<AffectedKind>; listener: () => void }>();
  private kindVersions: Record<AffectedKind, number> = {
    artists: 0,
    albums: 0,
    tracks: 0,
    playlists: 0,
    playlistItems: 0,
    likes: 0,
  };
  version = 0;

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  subscribeEntities(listener: (affected: Affected) => void): () => void {
    this.entityListeners.add(listener);
    return () => {
      this.entityListeners.delete(listener);
    };
  }

  subscribeKinds(kinds: readonly AffectedKind[], listener: () => void): () => void {
    const entry = { kinds: new Set(kinds), listener };
    this.kindListeners.add(entry);
    return () => {
      this.kindListeners.delete(entry);
    };
  }

  entityVersion(...kinds: readonly AffectedKind[]): number {
    let total = 0;
    for (const kind of kinds) total += this.kindVersions[kind];
    return total;
  }

  private emit(affected: Affected) {
    this.version += 1;
    for (const kind of AFFECTED_KINDS) {
      if (affected.reset || affected[kind].size > 0) this.kindVersions[kind] += 1;
    }
    for (const listener of Array.from(this.listeners)) listener();
    for (const listener of Array.from(this.entityListeners)) listener(affected);
    for (const entry of Array.from(this.kindListeners)) {
      if (affected.reset) entry.listener();
      else {
        for (const kind of entry.kinds) {
          if (affected[kind].size > 0) {
            entry.listener();
            break;
          }
        }
      }
    }
  }

  private invalidateSorts() {
    this.albumSortCache.clear();
    this.artistSortCache.clear();
    this.sortedTrackCache.clear();
  }

  private invalidatePlaylists() {
    this.playlistsCache = null;
  }

  private invalidateSummariesForTrack(trackId: string) {
    for (const playlistId of this.playlistsByTrack.get(trackId) ?? []) {
      this.playlistSummaryCache.delete(playlistId);
    }
  }

  clear() {
    this.artists.clear();
    this.albums.clear();
    this.tracks.clear();
    this.playlists.clear();
    this.playlistItems.clear();
    this.likes.clear();
    this.albumTracks.clear();
    this.artistAlbums.clear();
    this.artistTracks.clear();
    this.playlistItemsByPlaylist.clear();
    this.likedByKind = { track: new Set(), album: new Set(), artist: new Set() };
    this.playlistsByTrack.clear();
    this.albumTrackCache.clear();
    this.artistAlbumCache.clear();
    this.artistTrackCache.clear();
    this.playlistItemCache.clear();
    this.artistCountsCache.clear();
    this.playlistItemsArrayCache.clear();
    this.playlistSummaryCache.clear();
    this.invalidatePlaylists();
    this.likedCache = {};
    this.optimistic.clear();
    this.invalidateSorts();
    this.emit(emptyAffected(true));
  }

  loadAll(data: StoreData) {
    this.artists = new Map(data.artists.map((item) => [item.id, item]));
    this.albums = new Map(data.albums.map((item) => [item.id, item]));
    this.tracks = new Map(data.tracks.map((item) => [item.id, item]));
    this.playlists = new Map(data.playlists.map((item) => [item.id, item]));
    this.playlistItems = new Map(data.playlistItems.map((item) => [item.id, item]));
    this.likes = new Map(data.likes.map((item) => [likeKey(item.kind, item.itemId), item]));
    this.albumTracks = new Map();
    this.artistAlbums = new Map();
    this.artistTracks = new Map();
    this.playlistItemsByPlaylist = new Map();
    this.playlistsByTrack = new Map();
    this.likedByKind = { track: new Set(), album: new Set(), artist: new Set() };
    for (const track of data.tracks) this.indexTrackAdd(track);
    for (const album of data.albums) this.indexAlbumAdd(album);
    for (const item of data.playlistItems) this.indexPlaylistItemAdd(item);
    for (const like of data.likes) this.indexLikeAdd(like);
    this.albumTrackCache.clear();
    this.artistAlbumCache.clear();
    this.artistTrackCache.clear();
    this.playlistItemCache.clear();
    this.artistCountsCache.clear();
    this.playlistItemsArrayCache.clear();
    this.playlistSummaryCache.clear();
    this.invalidatePlaylists();
    this.likedCache = {};
    this.optimistic.clear();
    this.invalidateSorts();
    this.emit(emptyAffected(true));
  }

  bumpVersion() {
    this.version += 1;
    for (const listener of Array.from(this.listeners)) listener();
  }

  snapshot(): StoreData {
    return {
      artists: [...this.artists.values()],
      albums: [...this.albums.values()],
      tracks: [...this.tracks.values()],
      playlists: [...this.playlists.values()],
      playlistItems: [...this.playlistItems.values()],
      likes: [...this.likes.values()],
    };
  }

  committed<K extends AffectedKind>(kind: K): StoreData[K] {
    const values = new Map<string, EntityData>(this.entities(kind));
    for (const entry of this.optimistic.values()) {
      if (KIND_OF[entry.entity] !== kind) continue;
      if (entry.prior === undefined) values.delete(entry.id);
      else values.set(entry.id, entry.prior);
    }
    return [...values.values()] as StoreData[K];
  }

  private entities(kind: AffectedKind): ReadonlyMap<string, EntityData> {
    switch (kind) {
      case "artists":
        return this.artists;
      case "albums":
        return this.albums;
      case "tracks":
        return this.tracks;
      case "playlists":
        return this.playlists;
      case "playlistItems":
        return this.playlistItems;
      case "likes":
        return this.likes;
    }
  }

  private indexTrackAdd(track: Track) {
    let albumSet = this.albumTracks.get(track.albumId);
    if (albumSet === undefined) {
      albumSet = new Set();
      this.albumTracks.set(track.albumId, albumSet);
    }
    albumSet.add(track.id);
    for (const artistId of track.artistIds) {
      let set = this.artistTracks.get(artistId);
      if (set === undefined) {
        set = new Set();
        this.artistTracks.set(artistId, set);
      }
      set.add(track.id);
    }
    this.albumTrackCache.delete(track.albumId);
    for (const artistId of track.artistIds) {
      this.artistTrackCache.delete(artistId);
      this.artistCountsCache.delete(artistId);
    }
    this.invalidateSummariesForTrack(track.id);
  }

  private indexTrackRemove(track: Track) {
    this.albumTracks.get(track.albumId)?.delete(track.id);
    for (const artistId of track.artistIds) this.artistTracks.get(artistId)?.delete(track.id);
    this.albumTrackCache.delete(track.albumId);
    for (const artistId of track.artistIds) {
      this.artistTrackCache.delete(artistId);
      this.artistCountsCache.delete(artistId);
    }
    this.invalidateSummariesForTrack(track.id);
  }

  private indexAlbumAdd(album: Album) {
    let set = this.artistAlbums.get(album.artistId);
    if (set === undefined) {
      set = new Set();
      this.artistAlbums.set(album.artistId, set);
    }
    set.add(album.id);
    this.artistAlbumCache.delete(album.artistId);
    this.artistCountsCache.delete(album.artistId);
  }

  private indexAlbumRemove(album: Album) {
    this.artistAlbums.get(album.artistId)?.delete(album.id);
    this.artistAlbumCache.delete(album.artistId);
    this.artistCountsCache.delete(album.artistId);
  }

  private indexPlaylistItemAdd(item: PlaylistItem) {
    let set = this.playlistItemsByPlaylist.get(item.playlistId);
    if (set === undefined) {
      set = new Set();
      this.playlistItemsByPlaylist.set(item.playlistId, set);
    }
    set.add(item.id);
    this.playlistItemCache.delete(item.playlistId);
    this.playlistItemsArrayCache.delete(item.playlistId);
    this.playlistSummaryCache.delete(item.playlistId);
    let byTrack = this.playlistsByTrack.get(item.trackId);
    if (byTrack === undefined) {
      byTrack = new Set();
      this.playlistsByTrack.set(item.trackId, byTrack);
    }
    byTrack.add(item.playlistId);
  }

  private indexPlaylistItemRemove(item: PlaylistItem) {
    this.playlistItemsByPlaylist.get(item.playlistId)?.delete(item.id);
    this.playlistItemCache.delete(item.playlistId);
    this.playlistItemsArrayCache.delete(item.playlistId);
    this.playlistSummaryCache.delete(item.playlistId);
    this.playlistsByTrack.get(item.trackId)?.delete(item.playlistId);
  }

  private indexLikeAdd(like: Like) {
    this.likedByKind[like.kind].add(like.itemId);
    this.likedCache[like.kind] = undefined;
  }

  private indexLikeRemove(like: Like) {
    this.likedByKind[like.kind].delete(like.itemId);
    this.likedCache[like.kind] = undefined;
  }

  private applyOne(change: EntityPatch, affected: Affected) {
    const { entity, op, id } = change;
    if (op === "delete") {
      switch (entity) {
        case "artist": {
          const old = this.artists.get(id);
          if (old !== undefined) {
            this.artists.delete(id);
            affected.artists.add(id);
            for (const albumId of this.artistAlbums.get(id) ?? []) affected.albums.add(albumId);
            for (const trackId of this.artistTracks.get(id) ?? []) affected.tracks.add(trackId);
            this.invalidateSorts();
          }
          break;
        }
        case "album": {
          const old = this.albums.get(id);
          if (old !== undefined) {
            this.indexAlbumRemove(old);
            this.albums.delete(id);
            affected.albums.add(id);
            this.invalidateSorts();
          }
          break;
        }
        case "track": {
          const old = this.tracks.get(id);
          if (old !== undefined) {
            this.indexTrackRemove(old);
            this.tracks.delete(id);
            affected.tracks.add(id);
            this.sortedTrackCache.clear();
          }
          break;
        }
        case "playlist": {
          if (this.playlists.delete(id)) {
            affected.playlists.add(id);
            this.invalidatePlaylists();
            this.playlistSummaryCache.delete(id);
            for (const itemId of Array.from(this.playlistItemsByPlaylist.get(id) ?? [])) {
              const item = this.playlistItems.get(itemId);
              if (item !== undefined) {
                this.playlistItems.delete(item.id);
                this.indexPlaylistItemRemove(item);
                affected.playlistItems.add(item.id);
              }
            }
          }
          break;
        }
        case "playlistItem": {
          const old = this.playlistItems.get(id);
          if (old !== undefined) {
            this.indexPlaylistItemRemove(old);
            this.playlistItems.delete(id);
            affected.playlistItems.add(id);
          }
          break;
        }
        case "like": {
          const parsed = parseLikeKey(id);
          if (parsed !== null) {
            const key = likeKey(parsed.kind, parsed.itemId);
            const old = this.likes.get(key);
            if (old !== undefined) {
              this.indexLikeRemove(old);
              this.likes.delete(key);
              affected.likes.add(key);
            }
          }
          break;
        }
      }
      return;
    }
    const data = change.data;
    if (data === undefined || data === null) return;
    switch (entity) {
      case "artist": {
        const artist = data as Artist;
        this.artists.set(artist.id, artist);
        affected.artists.add(artist.id);
        this.invalidateSorts();
        for (const albumId of this.artistAlbums.get(artist.id) ?? []) affected.albums.add(albumId);
        for (const trackId of this.artistTracks.get(artist.id) ?? []) affected.tracks.add(trackId);
        break;
      }
      case "album": {
        const album = data as Album;
        const old = this.albums.get(album.id);
        if (old !== undefined) this.indexAlbumRemove(old);
        this.albums.set(album.id, album);
        this.indexAlbumAdd(album);
        affected.albums.add(album.id);
        this.invalidateSorts();
        break;
      }
      case "track": {
        const track = data as Track;
        const old = this.tracks.get(track.id);
        if (old !== undefined) this.indexTrackRemove(old);
        this.tracks.set(track.id, track);
        this.indexTrackAdd(track);
        affected.tracks.add(track.id);
        this.sortedTrackCache.clear();
        break;
      }
      case "playlist": {
        const playlist = data as Playlist;
        this.playlists.set(playlist.id, playlist);
        affected.playlists.add(playlist.id);
        this.invalidatePlaylists();
        break;
      }
      case "playlistItem": {
        const item = data as PlaylistItem;
        const old = this.playlistItems.get(item.id);
        if (old !== undefined) this.indexPlaylistItemRemove(old);
        this.playlistItems.set(item.id, item);
        this.indexPlaylistItemAdd(item);
        affected.playlistItems.add(item.id);
        break;
      }
      case "like": {
        const like = data as Like;
        const key = likeKey(like.kind, like.itemId);
        const old = this.likes.get(key);
        if (old !== undefined) this.indexLikeRemove(old);
        this.likes.set(key, like);
        this.indexLikeAdd(like);
        affected.likes.add(key);
        break;
      }
    }
  }

  private applyChangesInternal(changes: EntityPatch[], sync: boolean) {
    if (changes.length === 0) return;
    const affected = emptyAffected();
    for (const change of changes) {
      const key = `${change.entity}:${change.id}`;
      if (sync) this.optimistic.delete(key);
      this.applyOne(change, affected);
    }
    this.emit(affected);
  }

  private lookup(entity: EntityKind, id: string): EntityData | undefined {
    switch (entity) {
      case "artist":
        return this.artists.get(id);
      case "album":
        return this.albums.get(id);
      case "track":
        return this.tracks.get(id);
      case "playlist":
        return this.playlists.get(id);
      case "playlistItem":
        return this.playlistItems.get(id);
      case "like":
        return this.likes.get(id);
    }
  }

  applyChanges(changes: EntityPatch[]) {
    this.applyChangesInternal(changes, true);
  }

  applyOptimistic(patch: StorePatch): () => void {
    if (patch.changes.length === 0) return () => undefined;
    const tokens: { key: string; token: symbol; entity: EntityKind; id: string; prior: EntityData | undefined }[] = [];
    const affected = emptyAffected();
    for (const change of patch.changes) {
      const key = `${change.entity}:${change.id}`;
      const token = Symbol(key);
      const prior = this.lookup(change.entity, change.id);
      this.optimistic.set(key, {
        token,
        entity: change.entity,
        id: change.id,
        prior,
      });
      tokens.push({ key, token, entity: change.entity, id: change.id, prior });
      this.applyOne(change, affected);
    }
    this.emit(affected);
    return () => {
      const rollback: EntityPatch[] = [];
      for (const entry of tokens) {
        const current = this.optimistic.get(entry.key);
        if (current === undefined || current.token !== entry.token) continue;
        this.optimistic.delete(entry.key);
        rollback.push({
          entity: entry.entity,
          op: entry.prior === undefined ? "delete" : "upsert",
          id: entry.id,
          data: entry.prior ?? null,
        });
      }
      if (rollback.length > 0) this.applyChangesInternal(rollback, false);
    };
  }

  getTrack(id: string): Track | undefined {
    return this.tracks.get(id);
  }

  getTracks(ids: readonly string[]): Track[] {
    const result: Track[] = [];
    for (const id of ids) {
      const track = this.tracks.get(id);
      if (track !== undefined) result.push(track);
    }
    return result;
  }

  getAlbum(id: string): Album | undefined {
    return this.albums.get(id);
  }

  getArtist(id: string): Artist | undefined {
    return this.artists.get(id);
  }

  getPlaylist(id: string): Playlist | undefined {
    return this.playlists.get(id);
  }

  trackCount(): number {
    return this.tracks.size;
  }

  albumTrackIds(albumId: string): string[] {
    const cached = this.albumTrackCache.get(albumId);
    if (cached !== undefined) return cached;
    const set = this.albumTracks.get(albumId);
    if (set === undefined) {
      const empty: string[] = [];
      this.albumTrackCache.set(albumId, empty);
      return empty;
    }
    const ids = [...set].sort((a, b) => {
      const ta = this.tracks.get(a);
      const tb = this.tracks.get(b);
      if (ta === undefined || tb === undefined) return compareStrings(a, b);
      if (ta.discNo !== tb.discNo) return ta.discNo - tb.discNo;
      const na = ta.trackNo ?? Number.MAX_SAFE_INTEGER;
      const nb = tb.trackNo ?? Number.MAX_SAFE_INTEGER;
      if (na !== nb) return na - nb;
      const title = compareStrings(ta.sortTitle, tb.sortTitle);
      return title !== 0 ? title : compareStrings(a, b);
    });
    this.albumTrackCache.set(albumId, ids);
    return ids;
  }

  getAlbumTracks(albumId: string): Track[] {
    return this.getTracks(this.albumTrackIds(albumId));
  }

  artistAlbumIds(artistId: string): string[] {
    const cached = this.artistAlbumCache.get(artistId);
    if (cached !== undefined) return cached;
    const set = this.artistAlbums.get(artistId);
    if (set === undefined) {
      const empty: string[] = [];
      this.artistAlbumCache.set(artistId, empty);
      return empty;
    }
    const ids = [...set].sort((a, b) => {
      const aa = this.albums.get(a);
      const ab = this.albums.get(b);
      if (aa === undefined || ab === undefined) return compareStrings(a, b);
      const year = (aa.year ?? 0) - (ab.year ?? 0);
      if (year !== 0) return year;
      const title = compareStrings(aa.sortTitle, ab.sortTitle);
      return title !== 0 ? title : compareStrings(a, b);
    });
    this.artistAlbumCache.set(artistId, ids);
    return ids;
  }

  getArtistAlbums(artistId: string): Album[] {
    const result: Album[] = [];
    for (const id of this.artistAlbumIds(artistId)) {
      const album = this.albums.get(id);
      if (album !== undefined) result.push(album);
    }
    return result;
  }

  artistTrackIds(artistId: string): string[] {
    const cached = this.artistTrackCache.get(artistId);
    if (cached !== undefined) return cached;
    const set = this.artistTracks.get(artistId);
    if (set === undefined) {
      const empty: string[] = [];
      this.artistTrackCache.set(artistId, empty);
      return empty;
    }
    const ids = [...set].sort((a, b) => {
      const ta = this.tracks.get(a);
      const tb = this.tracks.get(b);
      if (ta === undefined || tb === undefined) return compareStrings(a, b);
      const title = compareStrings(ta.sortTitle, tb.sortTitle);
      return title !== 0 ? title : compareStrings(a, b);
    });
    this.artistTrackCache.set(artistId, ids);
    return ids;
  }

  getArtistTracks(artistId: string): Track[] {
    return this.getTracks(this.artistTrackIds(artistId));
  }

  playlistItemIds(playlistId: string): string[] {
    const cached = this.playlistItemCache.get(playlistId);
    if (cached !== undefined) return cached;
    const set = this.playlistItemsByPlaylist.get(playlistId);
    if (set === undefined) {
      const empty: string[] = [];
      this.playlistItemCache.set(playlistId, empty);
      return empty;
    }
    const ids = [...set].sort((a, b) => {
      const ia = this.playlistItems.get(a);
      const ib = this.playlistItems.get(b);
      if (ia === undefined || ib === undefined) return compareStrings(a, b);
      const pos = compareStrings(ia.position, ib.position);
      if (pos !== 0) return pos;
      if (ia.addedAt !== ib.addedAt) return ia.addedAt - ib.addedAt;
      return compareStrings(a, b);
    });
    this.playlistItemCache.set(playlistId, ids);
    return ids;
  }

  getPlaylistItems(playlistId: string): PlaylistItem[] {
    const cached = this.playlistItemsArrayCache.get(playlistId);
    if (cached !== undefined) return cached;
    const result: PlaylistItem[] = [];
    for (const id of this.playlistItemIds(playlistId)) {
      const item = this.playlistItems.get(id);
      if (item !== undefined) result.push(item);
    }
    this.playlistItemsArrayCache.set(playlistId, result);
    return result;
  }

  playlistSummary(id: string): PlaylistSummary {
    const cached = this.playlistSummaryCache.get(id);
    if (cached !== undefined) return cached;
    let durationMs = 0;
    const artworkIds = new Set<string>();
    const items = this.getPlaylistItems(id);
    for (const item of items) {
      const track = this.tracks.get(item.trackId);
      if (track === undefined) continue;
      durationMs += track.durationMs;
      if (artworkIds.size < SUMMARY_COVERS && track.artworkId) artworkIds.add(track.artworkId);
    }
    const summary: PlaylistSummary = {
      count: items.length,
      durationMs,
      artworkIds: [...artworkIds],
    };
    this.playlistSummaryCache.set(id, summary);
    return summary;
  }

  artistCounts(id: string): ArtistCounts {
    const cached = this.artistCountsCache.get(id);
    if (cached !== undefined) return cached;
    const counts: ArtistCounts = {
      tracks: this.artistTracks.get(id)?.size ?? 0,
      albums: this.artistAlbums.get(id)?.size ?? 0,
    };
    this.artistCountsCache.set(id, counts);
    return counts;
  }

  getAlbums(sort: AlbumSort = "title"): Album[] {
    const cached = this.albumSortCache.get(sort);
    if (cached !== undefined) return cached;
    const list = [...this.albums.values()];
    switch (sort) {
      case "title":
        list.sort((a, b) => compareStrings(a.sortTitle, b.sortTitle) || compareStrings(a.id, b.id));
        break;
      case "artist":
        list.sort((a, b) => {
          const aa = this.artists.get(a.artistId)?.sortName ?? "";
          const ab = this.artists.get(b.artistId)?.sortName ?? "";
          return (
            compareStrings(aa, ab) ||
            compareStrings(a.sortTitle, b.sortTitle) ||
            compareStrings(a.id, b.id)
          );
        });
        break;
      case "year":
        list.sort(
          (a, b) =>
            (b.year ?? 0) - (a.year ?? 0) ||
            compareStrings(a.sortTitle, b.sortTitle) ||
            compareStrings(a.id, b.id),
        );
        break;
      case "added":
        list.sort((a, b) => b.createdAt - a.createdAt || compareStrings(a.id, b.id));
        break;
    }
    this.albumSortCache.set(sort, list);
    return list;
  }

  getArtists(sort: ArtistSort = "name"): Artist[] {
    const cached = this.artistSortCache.get(sort);
    if (cached !== undefined) return cached;
    const list = [...this.artists.values()];
    if (sort === "name") {
      list.sort((a, b) => compareStrings(a.sortName, b.sortName) || compareStrings(a.id, b.id));
    } else {
      list.sort((a, b) => {
        const ca = this.artistTracks.get(a.id)?.size ?? 0;
        const cb = this.artistTracks.get(b.id)?.size ?? 0;
        return cb - ca || compareStrings(a.sortName, b.sortName) || compareStrings(a.id, b.id);
      });
    }
    this.artistSortCache.set(sort, list);
    return list;
  }

  getSortedTracks(sort: TrackSort = "title", dir: SortDir = "asc"): Track[] {
    const key = `${sort}:${dir}`;
    const cached = this.sortedTrackCache.get(key);
    if (cached !== undefined) return cached;
    const list = sortTracks(
      [...this.tracks.values()],
      sort,
      dir,
      (artistId) => this.artists.get(artistId)?.name ?? "",
      (albumId) => this.albums.get(albumId)?.title ?? "",
    );
    this.sortedTrackCache.set(key, list);
    return list;
  }

  getPlaylists(): Playlist[] {
    if (this.playlistsCache !== null) return this.playlistsCache;
    const list = [...this.playlists.values()].sort(
      (a, b) => compareStrings(a.name, b.name) || compareStrings(a.id, b.id),
    );
    this.playlistsCache = list;
    return list;
  }

  hasLike(key: string): boolean {
    return this.likes.has(key);
  }

  isLiked(kind: LikeKind, itemId: string): boolean {
    return this.likedByKind[kind].has(itemId);
  }

  likedIds(kind: LikeKind): string[] {
    const cached = this.likedCache[kind];
    if (cached !== undefined) return cached;
    const ids = [...this.likedByKind[kind]].sort((a, b) => {
      const la = this.likes.get(likeKey(kind, a));
      const lb = this.likes.get(likeKey(kind, b));
      return (lb?.createdAt ?? 0) - (la?.createdAt ?? 0) || compareStrings(a, b);
    });
    this.likedCache[kind] = ids;
    return ids;
  }

  getLikes(kind: LikeKind): Like[] {
    const result: Like[] = [];
    for (const id of this.likedIds(kind)) {
      const like = this.likes.get(likeKey(kind, id));
      if (like !== undefined) result.push(like);
    }
    return result;
  }

  counts(): LibraryCounts {
    return {
      artists: this.artists.size,
      albums: this.albums.size,
      tracks: this.tracks.size,
      playlists: this.playlists.size,
    };
  }
}

export const store = new LibraryStore();

function shallowEqual<T>(a: T, b: T): boolean {
  if (Object.is(a, b)) return true;
  if (!Array.isArray(a) || !Array.isArray(b)) return false;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    if (!Object.is(a[i], b[i])) return false;
  }
  return true;
}

type Kinds = readonly AffectedKind[];

const subscribers = new Map<string, (listener: () => void) => () => void>();

function subscriberFor(kinds: Kinds) {
  const key = kinds.join(",");
  let subscribe = subscribers.get(key);
  if (subscribe === undefined) {
    subscribe = (listener) => store.subscribeKinds(kinds, listener);
    subscribers.set(key, subscribe);
  }
  return subscribe;
}

function useStoreValue<A, T>(
  kinds: Kinds,
  select: (current: LibraryStore, arg: A) => T,
  arg: A,
  equals: (a: T, b: T) => boolean = Object.is,
): T {
  const cache = useRef<{ version: number; arg: A; value: T } | null>(null);
  const getSnapshot = () => {
    const version = store.entityVersion(...kinds);
    const last = cache.current;
    if (last !== null && last.version === version && Object.is(last.arg, arg)) return last.value;
    const next = select(store, arg);
    const value = last !== null && equals(last.value, next) ? last.value : next;
    cache.current = { version, arg, value };
    return value;
  };
  return useSyncExternalStore(subscriberFor(kinds), getSnapshot, getSnapshot);
}

const TRACKS: Kinds = ["tracks"];
const ALBUMS: Kinds = ["albums"];
const ARTISTS: Kinds = ["artists"];
const PLAYLISTS: Kinds = ["playlists"];
const PLAYLIST_ITEMS: Kinds = ["playlistItems"];
const LIKES: Kinds = ["likes"];
const ALBUM_LIST: Kinds = ["albums", "artists"];
const ARTIST_LIST: Kinds = ["artists", "tracks"];
const SORTED_TRACKS: Kinds = ["artists", "albums", "tracks"];
const SUMMARY: Kinds = ["playlistItems", "tracks"];
const ARTIST_COUNTS: Kinds = ["albums", "tracks"];
const COUNTS: Kinds = ["artists", "albums", "tracks", "playlists"];

export function useEntityVersion(...kinds: AffectedKind[]): number {
  return useSyncExternalStore(subscriberFor(kinds), () => store.entityVersion(...kinds));
}

export function useTrack(id: string): Track | undefined {
  return useStoreValue(TRACKS, (s, key) => s.getTrack(key), id);
}

export function useAlbum(id: string): Album | undefined {
  return useStoreValue(ALBUMS, (s, key) => s.getAlbum(key), id);
}

export function useAlbumTracks(albumId: string): Track[] {
  return useStoreValue(TRACKS, (s, key) => s.getAlbumTracks(key), albumId, shallowEqual);
}

export function useAlbums(sort: AlbumSort = "title"): Album[] {
  return useStoreValue(ALBUM_LIST, (s, key) => s.getAlbums(key), sort);
}

export function useArtist(id: string): Artist | undefined {
  return useStoreValue(ARTISTS, (s, key) => s.getArtist(key), id);
}

export function useArtists(sort: ArtistSort = "name"): Artist[] {
  return useStoreValue(ARTIST_LIST, (s, key) => s.getArtists(key), sort);
}

export function useArtistAlbums(artistId: string): Album[] {
  return useStoreValue(ALBUMS, (s, key) => s.getArtistAlbums(key), artistId, shallowEqual);
}

export function useArtistTracks(artistId: string): Track[] {
  return useStoreValue(TRACKS, (s, key) => s.getArtistTracks(key), artistId, shallowEqual);
}

export function useSortedTracks(sort: TrackSort, dir: SortDir): Track[] {
  const key = useMemo(() => ({ sort, dir }), [sort, dir]);
  return useStoreValue(SORTED_TRACKS, (s, order) => s.getSortedTracks(order.sort, order.dir), key);
}

export function usePlaylists(): Playlist[] {
  return useStoreValue(PLAYLISTS, (s) => s.getPlaylists(), null);
}

export function usePlaylist(id: string): Playlist | undefined {
  return useStoreValue(PLAYLISTS, (s, key) => s.getPlaylist(key), id);
}

export function usePlaylistItems(playlistId: string): PlaylistItem[] {
  return useStoreValue(PLAYLIST_ITEMS, (s, key) => s.getPlaylistItems(key), playlistId);
}

export function usePlaylistSummary(id: string): PlaylistSummary {
  return useStoreValue(SUMMARY, (s, key) => s.playlistSummary(key), id);
}

export function useArtistCounts(id: string): ArtistCounts {
  return useStoreValue(ARTIST_COUNTS, (s, key) => s.artistCounts(key), id);
}

export function useIsLiked(kind: LikeKind, id: string): boolean {
  return useStoreValue(LIKES, (s, key) => s.hasLike(key), likeKey(kind, id));
}

export function useLiked(kind: LikeKind): string[] {
  return useStoreValue(LIKES, (s, key) => s.likedIds(key), kind);
}

export function useLibraryCounts(): LibraryCounts {
  return useStoreValue(
    COUNTS,
    (s) => s.counts(),
    null,
    (a, b) =>
      a.artists === b.artists &&
      a.albums === b.albums &&
      a.tracks === b.tracks &&
      a.playlists === b.playlists,
  );
}
