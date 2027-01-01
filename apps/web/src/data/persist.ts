import { parseJson } from "../api/json";
import type { StoreData } from "./store";

type SnapshotKind = keyof StoreData;

export interface Snapshot {
  userId: string | null;
  since: number;
  data: StoreData;
}

const DB_NAME = "mukke";
const DB_VERSION = 2;
const STORE = "snapshot";
const USER = "userId";
const SINCE = "since";
const KINDS: readonly SnapshotKind[] = [
  "artists",
  "albums",
  "tracks",
  "playlists",
  "playlistItems",
  "likes",
];

let opening: Promise<IDBDatabase> | null = null;

function request(req: IDBRequest<unknown>): Promise<unknown> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

function completion(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });
}

function database(): Promise<IDBDatabase> {
  opening ??= new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      for (const name of Array.from(db.objectStoreNames)) db.deleteObjectStore(name);
      db.createObjectStore(STORE);
    };
    req.onsuccess = () => {
      const db = req.result;
      db.onversionchange = () => {
        db.close();
        opening = null;
      };
      resolve(db);
    };
    req.onerror = () => {
      opening = null;
      reject(req.error);
    };
  });
  return opening;
}

function emptyData(): StoreData {
  return { artists: [], albums: [], tracks: [], playlists: [], playlistItems: [], likes: [] };
}

export async function loadSnapshot(): Promise<Snapshot> {
  const db = await database();
  const tx = db.transaction(STORE, "readonly");
  const objects = tx.objectStore(STORE);
  const [userId, since, ...blobs] = await Promise.all([
    request(objects.get(USER)),
    request(objects.get(SINCE)),
    ...KINDS.map((kind) => request(objects.get(kind))),
  ]);
  const data = emptyData();
  KINDS.forEach((kind, index) => {
    const blob = blobs[index];
    if (typeof blob === "string") Object.assign(data, { [kind]: parseJson<unknown>(blob) });
  });
  return {
    userId: typeof userId === "string" ? userId : null,
    since: typeof since === "number" ? since : 0,
    data,
  };
}

export async function saveSnapshot(
  since: number,
  parts: Partial<StoreData>,
): Promise<void> {
  const db = await database();
  const tx = db.transaction(STORE, "readwrite");
  const objects = tx.objectStore(STORE);
  objects.put(since, SINCE);
  for (const kind of KINDS) {
    const values = parts[kind];
    if (values !== undefined) objects.put(JSON.stringify(values), kind);
  }
  await completion(tx);
}

export async function resetForUser(userId: string): Promise<void> {
  const db = await database();
  const tx = db.transaction(STORE, "readwrite");
  const objects = tx.objectStore(STORE);
  objects.clear();
  objects.put(userId, USER);
  await completion(tx);
}

export async function clear(): Promise<void> {
  const db = await database();
  const tx = db.transaction(STORE, "readwrite");
  const objects = tx.objectStore(STORE);
  for (const kind of KINDS) objects.delete(kind);
  objects.delete(SINCE);
  await completion(tx);
}
