import Dexie, { type Table } from "dexie";
import type {
  Album,
  Artist,
  Change,
  Like,
  Playlist,
  PlaylistItem,
  Track,
} from "../api/types";
import type { EntityPatch, StoreData } from "./store";
import { likeKey } from "./store";

interface MetaRow {
  key: string;
  value: string | number;
}

interface LikeRow extends Like {
  key: string;
}

interface Snapshot {
  userId: string | null;
  since: number;
  data: StoreData;
}

class MukkeDb extends Dexie {
  artists!: Table<Artist, string>;
  albums!: Table<Album, string>;
  tracks!: Table<Track, string>;
  playlists!: Table<Playlist, string>;
  playlistItems!: Table<PlaylistItem, string>;
  likes!: Table<LikeRow, string>;
  meta!: Table<MetaRow, string>;

  constructor() {
    super("mukke");
    this.version(1).stores({
      artists: "id",
      albums: "id, artistId",
      tracks: "id, albumId",
      playlists: "id",
      playlistItems: "id, playlistId",
      likes: "key",
      meta: "key",
    });
  }
}

let db: MukkeDb | null = null;

function database(): MukkeDb {
  if (db === null) db = new MukkeDb();
  return db;
}

function entityTables(d: MukkeDb) {
  return [
    d.artists,
    d.albums,
    d.tracks,
    d.playlists,
    d.playlistItems,
    d.likes,
    d.meta,
  ] as const;
}

function applyPersistOperations(d: MukkeDb, operations: EntityPatch[]): Promise<unknown> {
  const tasks: Promise<unknown>[] = [];
  for (const change of operations) {
    if (change.op === "delete") {
      switch (change.entity) {
        case "artist":
          tasks.push(d.artists.delete(change.id));
          break;
        case "album":
          tasks.push(d.albums.delete(change.id));
          break;
        case "track":
          tasks.push(d.tracks.delete(change.id));
          break;
        case "playlist":
          tasks.push(d.playlists.delete(change.id));
          tasks.push(d.playlistItems.where("playlistId").equals(change.id).delete());
          break;
        case "playlistItem":
          tasks.push(d.playlistItems.delete(change.id));
          break;
        case "like":
          tasks.push(d.likes.delete(change.id));
          break;
      }
      continue;
    }
    const data = change.data;
    if (data === undefined || data === null) continue;
    switch (change.entity) {
      case "artist":
        tasks.push(d.artists.put(data as Artist));
        break;
      case "album":
        tasks.push(d.albums.put(data as Album));
        break;
      case "track":
        tasks.push(d.tracks.put(data as Track));
        break;
      case "playlist":
        tasks.push(d.playlists.put(data as Playlist));
        break;
      case "playlistItem":
        tasks.push(d.playlistItems.put(data as PlaylistItem));
        break;
      case "like": {
        const like = data as Like;
        tasks.push(d.likes.put({ ...like, key: likeKey(like.kind, like.itemId) }));
        break;
      }
    }
  }
  return Promise.all(tasks);
}

async function readMeta(d: MukkeDb): Promise<{ userId: string | null; since: number }> {
  const rows = await d.meta.toArray();
  let userId: string | null = null;
  let since = 0;
  for (const row of rows) {
    if (row.key === "userId" && typeof row.value === "string") userId = row.value;
    if (row.key === "since" && typeof row.value === "number") since = row.value;
  }
  return { userId, since };
}

async function readAll(d: MukkeDb): Promise<StoreData> {
  const [artists, albums, tracks, playlists, playlistItems, likeRows] = await Promise.all([
    d.artists.toArray(),
    d.albums.toArray(),
    d.tracks.toArray(),
    d.playlists.toArray(),
    d.playlistItems.toArray(),
    d.likes.toArray(),
  ]);
  return {
    artists,
    albums,
    tracks,
    playlists,
    playlistItems,
    likes: likeRows.map(({ key: _key, ...like }) => like),
  };
}

export async function loadSnapshot(): Promise<Snapshot> {
  const d = database();
  return d.transaction("r", entityTables(d), async () => {
    const meta = await readMeta(d);
    const data = await readAll(d);
    return { userId: meta.userId, since: meta.since, data };
  });
}

export async function bindUser(userId: string): Promise<void> {
  const d = database();
  await d.transaction("rw", entityTables(d), async () => {
    await d.meta.put({ key: "userId", value: userId });
    await d.meta.put({ key: "since", value: 0 });
  });
}

export async function resetForUser(userId: string): Promise<void> {
  const d = database();
  await d.transaction("rw", entityTables(d), async () => {
    await Promise.all([
      d.artists.clear(),
      d.albums.clear(),
      d.tracks.clear(),
      d.playlists.clear(),
      d.playlistItems.clear(),
      d.likes.clear(),
    ]);
    await d.meta.put({ key: "userId", value: userId });
    await d.meta.put({ key: "since", value: 0 });
  });
}

export async function applyChanges(changes: Change[], nextSince: number): Promise<void> {
  const d = database();
  const operations: EntityPatch[] = changes.map((change) => ({
    entity: change.entity,
    op: change.op,
    id: change.id,
    data: change.data ?? null,
  }));
  await d.transaction("rw", entityTables(d), async () => {
    await applyPersistOperations(d, operations);
    await d.meta.put({ key: "since", value: nextSince });
  });
}

export async function clear(): Promise<void> {
  const d = database();
  await d.transaction("rw", entityTables(d), async () => {
    await Promise.all([
      d.artists.clear(),
      d.albums.clear(),
      d.tracks.clear(),
      d.playlists.clear(),
      d.playlistItems.clear(),
      d.likes.clear(),
    ]);
    await d.meta.put({ key: "since", value: 0 });
  });
}
