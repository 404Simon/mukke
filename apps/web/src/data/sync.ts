import { create } from "zustand";
import { api, unwrap } from "../api/client";
import type { SyncResponse } from "../api/types";
import { clear, saveSnapshot } from "./persist";
import { KIND_OF, store, type AffectedKind, type EntityData, type EntityPatch, type StoreData } from "./store";
import { on } from "./ws";

export interface SyncStatus {
  syncing: boolean;
  firstSync: boolean;
  progress: number | null;
  error: string | null;
}

export const useSyncStatus = create<SyncStatus>(() => ({
  syncing: false,
  firstSync: false,
  progress: null,
  error: null,
}));

export interface SyncApi {
  page(since: number, limit: number): Promise<SyncResponse>;
}

export interface SyncPersistence {
  clear(): Promise<void>;
  saveSnapshot(since: number, parts: Partial<StoreData>): Promise<void>;
}

interface SyncStore {
  applyChanges(changes: EntityPatch[]): void;
  committed(kind: AffectedKind): EntityData[];
  clear(): void;
}

export interface SyncDeps {
  api: SyncApi;
  persist: SyncPersistence;
  store: SyncStore;
}

const PAGE_LIMIT = 5000;

const DEBOUNCE_MS = 300;

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : "Sync failed";
}

export class SyncController {
  since = 0;
  firstSync = false;
  private running: Promise<void> | null = null;
  private pending = false;
  private debounceTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(private readonly deps: SyncDeps) {}

  begin(since: number, firstSync: boolean) {
    this.since = since;
    this.firstSync = firstSync;
  }

  schedule() {
    if (this.debounceTimer !== null) clearTimeout(this.debounceTimer);
    this.debounceTimer = setTimeout(() => {
      this.debounceTimer = null;
      void this.now();
    }, DEBOUNCE_MS);
  }

  now(): Promise<void> {
    if (this.running !== null) {
      this.pending = true;
      return this.running;
    }
    this.running = this.run().finally(() => {
      this.running = null;
      if (this.pending) {
        this.pending = false;
        void this.now();
      }
    });
    return this.running;
  }

  cancel() {
    if (this.debounceTimer !== null) {
      clearTimeout(this.debounceTimer);
      this.debounceTimer = null;
    }
    this.pending = false;
  }

  private persist(changes: readonly EntityPatch[]): Promise<void> {
    const parts: Partial<StoreData> = {};
    for (const kind of new Set(changes.map((change) => KIND_OF[change.entity]))) {
      Object.assign(parts, { [kind]: this.deps.store.committed(kind) });
    }
    return this.deps.persist.saveSnapshot(this.since, parts);
  }

  private async run(): Promise<void> {
    useSyncStatus.setState({
      syncing: true,
      firstSync: this.firstSync,
      error: null,
      progress: this.firstSync ? 0 : null,
    });
    try {
      let resetDone = false;
      for (;;) {
        const response = await this.deps.api.page(this.since, PAGE_LIMIT);
        if (response.reset) {
          if (resetDone) break;
          resetDone = true;
          await this.deps.persist.clear();
          this.deps.store.clear();
          this.since = 0;
          useSyncStatus.setState({ progress: 0 });
          continue;
        }
        this.deps.store.applyChanges(response.changes);
        this.since = response.nextSince;
        await this.persist(response.changes);
        if (this.firstSync) {
          const progress =
            response.serverSeq > 0
              ? Math.min(100, Math.round((response.nextSince / response.serverSeq) * 100))
              : 100;
          useSyncStatus.setState({ progress });
        }
        if (!response.hasMore) break;
        await new Promise((resolve) => setTimeout(resolve, 0));
      }
      this.firstSync = false;
      useSyncStatus.setState({ syncing: false, firstSync: false, progress: null });
    } catch (error) {
      this.firstSync = false;
      useSyncStatus.setState({
        syncing: false,
        firstSync: false,
        progress: null,
        error: errorMessage(error),
      });
    }
  }
}

export const syncController = new SyncController({
  api: {
    page(since, limit) {
      return unwrap(api.GET("/api/v1/sync", { params: { query: { since, limit } } }));
    },
  },
  persist: { clear, saveSnapshot },
  store,
});

let eventsBound = false;

function bindSyncEvents() {
  if (eventsBound) return;
  eventsBound = true;
  on("changed", () => {
    syncController.schedule();
  });
  on("welcome", (frame) => {
    if (frame.serverSeq > syncController.since) syncController.schedule();
  });
}

export function startSync(since: number, firstSync: boolean) {
  syncController.cancel();
  syncController.begin(since, firstSync);
  bindSyncEvents();
  return syncController.now();
}
