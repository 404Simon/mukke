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

const TABLE_KEYS = {
  artists: "id",
  albums: "id",
  tracks: "id",
  playlists: "id",
  playlistItems: "id",
  likes: "key",
} as const;

type SnapshotTable = keyof typeof TABLE_KEYS;

const TABLE_ORDER: SnapshotTable[] = [
  "artists",
  "albums",
  "tracks",
  "playlists",
  "playlistItems",
  "likes",
];

const FIRST_CHUNK = 120;
const CHUNK = 400;

interface TableCursor {
  table: SnapshotTable;
  after: IDBValidKey | undefined;
  done: boolean;
}

function readTableChunk<T>(
  idb: IDBDatabase,
  table: SnapshotTable,
  after: IDBValidKey | undefined,
  limit: number,
): Promise<T[]> {
  return new Promise((resolve, reject) => {
    const tx = idb.transaction(table, "readonly");
    const range = after === undefined ? undefined : IDBKeyRange.lowerBound(after, true);
    const request = tx.objectStore(table).getAll(range, limit);
    request.onsuccess = () => resolve(request.result as T[]);
    request.onerror = () => reject(request.error);
  });
}

async function fetchBatch(
  idb: IDBDatabase,
  cursors: TableCursor[],
  limit: number,
): Promise<Partial<StoreData>> {
  const lists = await Promise.all(
    cursors.map((cursor) => readTableChunk<unknown>(idb, cursor.table, cursor.after, limit)),
  );
  const batch: Partial<StoreData> = {};
  cursors.forEach((cursor, index) => {
    const rows = lists[index] ?? [];
    if (rows.length < limit) {
      cursor.done = true;
    } else {
      const last = rows[rows.length - 1];
      if (last !== undefined && typeof last === "object") {
        cursor.after = (last as Record<string, unknown>)[TABLE_KEYS[cursor.table]] as IDBValidKey;
      }
    }
    if (rows.length === 0) return;
    switch (cursor.table) {
      case "artists":
        batch.artists = rows as Artist[];
        break;
      case "albums":
        batch.albums = rows as Album[];
        break;
      case "tracks":
        batch.tracks = rows as Track[];
        break;
      case "playlists":
        batch.playlists = rows as Playlist[];
        break;
      case "playlistItems":
        batch.playlistItems = rows as PlaylistItem[];
        break;
      case "likes":
        batch.likes = (rows as LikeRow[]).map(({ key: _key, ...like }) => like);
        break;
    }
  });
  return batch;
}

export async function loadSnapshotMeta(): Promise<{ userId: string | null; since: number }> {
  const d = database();
  await d.open();
  const rows = await new Promise<MetaRow[]>((resolve, reject) => {
    const tx = d.backendDB().transaction("meta", "readonly");
    const request = tx.objectStore("meta").getAll();
    request.onsuccess = () => resolve(request.result as MetaRow[]);
    request.onerror = () => reject(request.error);
  });
  let userId: string | null = null;
  let since = 0;
  for (const row of rows) {
    if (row.key === "userId" && typeof row.value === "string") userId = row.value;
    if (row.key === "since" && typeof row.value === "number") since = row.value;
  }
  return { userId, since };
}

export async function loadSnapshotChunks(
  onBatch: (batch: Partial<StoreData>) => void,
  isCancelled: () => boolean = () => false,
): Promise<void> {
  const d = database();
  await d.open();
  const idb = d.backendDB();
  const cursors: TableCursor[] = TABLE_ORDER.map((table) => ({
    table,
    after: undefined,
    done: false,
  }));
  const first = await fetchBatch(idb, cursors, FIRST_CHUNK);
  if (isCancelled()) return;
  onBatch(first);
  for (;;) {
    const active = cursors.filter((cursor) => !cursor.done);
    if (active.length === 0) return;
    for (const cursor of active) {
      if (isCancelled()) return;
      await new Promise((resolve) => setTimeout(resolve, 0));
      if (isCancelled()) return;
      const batch = await fetchBatch(idb, [cursor], CHUNK);
      if (isCancelled()) return;
      onBatch(batch);
    }
  }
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
