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

const BULK_CHUNK = 500;

async function applyTable<T>(table: Table<T, string>, puts: readonly T[], deletes: readonly string[]) {
  for (let i = 0; i < puts.length; i += BULK_CHUNK) await table.bulkPut(puts.slice(i, i + BULK_CHUNK));
  for (let i = 0; i < deletes.length; i += BULK_CHUNK) await table.bulkDelete(deletes.slice(i, i + BULK_CHUNK));
}

export async function applyPersistOperations(d: MukkeDb, operations: EntityPatch[]): Promise<void> {
  const puts = {
    artists: [] as Artist[],
    albums: [] as Album[],
    tracks: [] as Track[],
    playlists: [] as Playlist[],
    playlistItems: [] as PlaylistItem[],
    likes: [] as LikeRow[],
  };
  const deletes = {
    artists: [] as string[],
    albums: [] as string[],
    tracks: [] as string[],
    playlists: [] as string[],
    playlistItems: [] as string[],
    likes: [] as string[],
  };
  const orphanedPlaylists: string[] = [];
  for (const change of operations) {
    if (change.op === "delete") {
      switch (change.entity) {
        case "artist":
          deletes.artists.push(change.id);
          break;
        case "album":
          deletes.albums.push(change.id);
          break;
        case "track":
          deletes.tracks.push(change.id);
          break;
        case "playlist":
          deletes.playlists.push(change.id);
          orphanedPlaylists.push(change.id);
          break;
        case "playlistItem":
          deletes.playlistItems.push(change.id);
          break;
        case "like":
          deletes.likes.push(change.id);
          break;
      }
      continue;
    }
    const data = change.data;
    if (data === undefined || data === null) continue;
    switch (change.entity) {
      case "artist":
        puts.artists.push(data as Artist);
        break;
      case "album":
        puts.albums.push(data as Album);
        break;
      case "track":
        puts.tracks.push(data as Track);
        break;
      case "playlist":
        puts.playlists.push(data as Playlist);
        break;
      case "playlistItem":
        puts.playlistItems.push(data as PlaylistItem);
        break;
      case "like": {
        const like = data as Like;
        puts.likes.push({ ...like, key: likeKey(like.kind, like.itemId) });
        break;
      }
    }
  }
  await applyTable(d.artists, puts.artists, deletes.artists);
  await applyTable(d.albums, puts.albums, deletes.albums);
  await applyTable(d.tracks, puts.tracks, deletes.tracks);
  await applyTable(d.playlists, puts.playlists, deletes.playlists);
  await applyTable(d.playlistItems, puts.playlistItems, deletes.playlistItems);
  await applyTable(d.likes, puts.likes, deletes.likes);
  for (const playlistId of orphanedPlaylists) {
    await d.playlistItems.where("playlistId").equals(playlistId).delete();
  }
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

function appendBatch(target: Partial<StoreData>, batch: Partial<StoreData>) {
  if (batch.artists !== undefined) (target.artists ??= []).push(...batch.artists);
  if (batch.albums !== undefined) (target.albums ??= []).push(...batch.albums);
  if (batch.tracks !== undefined) (target.tracks ??= []).push(...batch.tracks);
  if (batch.playlists !== undefined) (target.playlists ??= []).push(...batch.playlists);
  if (batch.playlistItems !== undefined) (target.playlistItems ??= []).push(...batch.playlistItems);
  if (batch.likes !== undefined) (target.likes ??= []).push(...batch.likes);
}

export function mergeStoreBatches(batches: readonly Partial<StoreData>[]): Partial<StoreData> {
  const merged: Partial<StoreData> = {};
  for (const batch of batches) appendBatch(merged, batch);
  return merged;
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
  const merged: Partial<StoreData> = {};
  const first = await fetchBatch(idb, cursors, FIRST_CHUNK);
  if (isCancelled()) return;
  appendBatch(merged, first);
  for (;;) {
    const active = cursors.filter((cursor) => !cursor.done);
    if (active.length === 0) break;
    for (const cursor of active) {
      if (isCancelled()) return;
      await new Promise((resolve) => setTimeout(resolve, 0));
      if (isCancelled()) return;
      const batch = await fetchBatch(idb, [cursor], CHUNK);
      if (isCancelled()) return;
      appendBatch(merged, batch);
    }
  }
  if (!isCancelled()) onBatch(merged);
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
