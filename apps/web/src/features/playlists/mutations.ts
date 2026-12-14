import { api, unwrap } from "../../api/client";
import type { LikeKind, Playlist, PlaylistItem } from "../../api/types";
import { likeKey, store, type EntityPatch } from "../../data/store";
import { uuidv7 } from "../../data/ws";
import { toast } from "../../ui/toast";
import { fractionalBetween, positionsAfter } from "./positions";

function reportError(title: string, error: unknown): void {
  toast({
    title,
    description: error instanceof Error ? error.message : "Please try again.",
  });
}

export async function createPlaylist(
  name: string,
  description = "",
): Promise<Playlist | null> {
  const id = uuidv7();
  const now = Date.now();
  const playlist: Playlist = { id, name, description, createdAt: now, updatedAt: now };
  const rollback = store.applyOptimistic({
    changes: [{ entity: "playlist", op: "upsert", id, data: playlist }],
  });
  try {
    const saved = await unwrap(
      api.POST("/api/v1/playlists", { body: { id, name, description } }),
    );
    store.applyChanges([{ entity: "playlist", op: "upsert", id: saved.id, data: saved }]);
    return saved;
  } catch (error) {
    rollback();
    reportError("Couldn't create playlist", error);
    return null;
  }
}

export async function updatePlaylist(
  id: string,
  patch: { name?: string; description?: string },
): Promise<boolean> {
  const current = store.getPlaylist(id);
  if (current === undefined) return false;
  const next: Playlist = { ...current, ...patch, updatedAt: Date.now() };
  const rollback = store.applyOptimistic({
    changes: [{ entity: "playlist", op: "upsert", id, data: next }],
  });
  try {
    const body: { name?: string | null; description?: string | null } = {};
    if (patch.name !== undefined) body.name = patch.name;
    if (patch.description !== undefined) body.description = patch.description;
    const saved = await unwrap(
      api.PATCH("/api/v1/playlists/{id}", { params: { path: { id } }, body }),
    );
    store.applyChanges([{ entity: "playlist", op: "upsert", id: saved.id, data: saved }]);
    return true;
  } catch (error) {
    rollback();
    reportError("Couldn't save playlist", error);
    return false;
  }
}

export async function deletePlaylist(id: string): Promise<boolean> {
  const items = store.getPlaylistItems(id);
  const changes: EntityPatch[] = items.map((item) => ({
    entity: "playlistItem",
    op: "delete",
    id: item.id,
  }));
  changes.push({ entity: "playlist", op: "delete", id });
  const rollback = store.applyOptimistic({ changes });
  try {
    await unwrap(api.DELETE("/api/v1/playlists/{id}", { params: { path: { id } } }));
    store.applyChanges(changes);
    return true;
  } catch (error) {
    rollback();
    reportError("Couldn't delete playlist", error);
    return false;
  }
}

export interface AddItemsOptions {
  afterItemId?: string | null;
  itemIds?: string[];
}

export async function addPlaylistItems(
  playlistId: string,
  trackIds: string[],
  options?: AddItemsOptions,
): Promise<PlaylistItem[] | null> {
  if (trackIds.length === 0) return [];
  const existing = store.getPlaylistItems(playlistId);
  const itemIds = options?.itemIds ?? trackIds.map(() => uuidv7());
  if (itemIds.length !== trackIds.length) {
    reportError("Couldn't add tracks", new Error("Item ids do not match tracks"));
    return null;
  }
  const positions = positionsAfter(existing, options?.afterItemId, trackIds.length);
  const addedAt = Date.now();
  const items: PlaylistItem[] = trackIds.map((trackId, index) => ({
    id: itemIds[index] ?? uuidv7(),
    playlistId,
    trackId,
    position: positions[index] ?? fractionalBetween(existing.at(-1)?.position ?? null, null),
    addedAt,
  }));
  const changes: EntityPatch[] = items.map((item) => ({
    entity: "playlistItem",
    op: "upsert",
    id: item.id,
    data: item,
  }));
  const rollback = store.applyOptimistic({ changes });
  const body: {
    trackIds: string[];
    itemIds: string[];
    afterItemId?: string | null;
  } = { trackIds, itemIds: items.map((item) => item.id) };
  if (options?.afterItemId !== undefined) body.afterItemId = options.afterItemId;
  try {
    const saved = await unwrap(
      api.POST("/api/v1/playlists/{id}/items", {
        params: { path: { id: playlistId } },
        body,
      }),
    );
    store.applyChanges(
      saved.map((item) => ({ entity: "playlistItem", op: "upsert", id: item.id, data: item })),
    );
    return saved;
  } catch (error) {
    rollback();
    reportError("Couldn't add tracks", error);
    return null;
  }
}

export async function addTracksToPlaylist(
  trackIds: string[],
  playlistId: string,
  options?: { undoDeletePlaylist?: boolean },
): Promise<PlaylistItem[] | null> {
  const playlist = store.getPlaylist(playlistId);
  const items = await addPlaylistItems(playlistId, trackIds);
  if (items === null) return null;
  if (items.length > 0) {
    const label = playlist?.name ?? "playlist";
    const itemIds = items.map((item) => item.id);
    toast({
      title: `Added ${items.length === 1 ? "1 track" : `${items.length} tracks`} to ${label}`,
      timeout: 8000,
      action: {
        label: "Undo",
        onClick: () => {
          if (options?.undoDeletePlaylist === true) void deletePlaylist(playlistId);
          else void removePlaylistItems(playlistId, itemIds);
        },
      },
    });
  }
  return items;
}

export async function removePlaylistItems(
  playlistId: string,
  itemIds: string[],
): Promise<boolean> {
  if (itemIds.length === 0) return true;
  const changes: EntityPatch[] = itemIds.map((id) => ({
    entity: "playlistItem",
    op: "delete",
    id,
  }));
  const rollback = store.applyOptimistic({ changes });
  try {
    await unwrap(
      api.POST("/api/v1/playlists/{id}/items/remove", {
        params: { path: { id: playlistId } },
        body: { itemIds },
      }),
    );
    store.applyChanges(changes);
    return true;
  } catch (error) {
    rollback();
    reportError("Couldn't remove tracks", error);
    return false;
  }
}

export async function movePlaylistItems(
  playlistId: string,
  itemIds: string[],
  afterItemId: string | null,
): Promise<boolean> {
  if (itemIds.length === 0) return true;
  const all = store.getPlaylistItems(playlistId);
  const moving = new Set(itemIds);
  const remaining = all.filter((item) => !moving.has(item.id));
  let insertIndex = 0;
  if (afterItemId !== null) {
    const anchorIndex = remaining.findIndex((item) => item.id === afterItemId);
    insertIndex = anchorIndex < 0 ? remaining.length : anchorIndex + 1;
  }
  const previous = insertIndex > 0 ? remaining[insertIndex - 1]?.position ?? null : null;
  const next = insertIndex < remaining.length ? remaining[insertIndex]?.position ?? null : null;
  let cursor = previous;
  const updates: PlaylistItem[] = [];
  for (const id of itemIds) {
    const item = all.find((candidate) => candidate.id === id);
    if (item === undefined) continue;
    const position = fractionalBetween(cursor, next);
    cursor = position;
    updates.push({ ...item, position });
  }
  if (updates.length === 0) return false;
  const changes: EntityPatch[] = updates.map((item) => ({
    entity: "playlistItem",
    op: "upsert",
    id: item.id,
    data: item,
  }));
  const rollback = store.applyOptimistic({ changes });
  try {
    const saved = await unwrap(
      api.POST("/api/v1/playlists/{id}/items/move", {
        params: { path: { id: playlistId } },
        body: { itemIds, afterItemId },
      }),
    );
    store.applyChanges(
      saved.map((item) => ({ entity: "playlistItem", op: "upsert", id: item.id, data: item })),
    );
    return true;
  } catch (error) {
    rollback();
    reportError("Couldn't reorder playlist", error);
    return false;
  }
}

export async function setLike(kind: LikeKind, itemId: string, liked: boolean): Promise<boolean> {
  if (store.isLiked(kind, itemId) === liked) return true;
  const id = likeKey(kind, itemId);
  const change: EntityPatch = liked
    ? {
        entity: "like",
        op: "upsert",
        id,
        data: { kind, itemId, createdAt: Date.now() },
      }
    : { entity: "like", op: "delete", id };
  const rollback = store.applyOptimistic({ changes: [change] });
  try {
    if (liked) {
      const saved = await unwrap(
        api.PUT("/api/v1/likes/{kind}/{itemId}", {
          params: { path: { kind, itemId } },
        }),
      );
      store.applyChanges([{ entity: "like", op: "upsert", id, data: saved }]);
    } else {
      await unwrap(
        api.DELETE("/api/v1/likes/{kind}/{itemId}", {
          params: { path: { kind, itemId } },
        }),
      );
      store.applyChanges([change]);
    }
    return true;
  } catch (error) {
    rollback();
    reportError(liked ? "Couldn't like item" : "Couldn't remove like", error);
    return false;
  }
}

export async function toggleLike(kind: LikeKind, itemId: string): Promise<boolean> {
  return setLike(kind, itemId, !store.isLiked(kind, itemId));
}
