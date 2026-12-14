export const TRACK_DRAG_MIME = "application/x-mukke-tracks";
export const PLAYLIST_ITEM_DRAG_MIME = "application/x-mukke-playlist-items";

function parseJson(raw: string): unknown {
  try {
    return JSON.parse(raw) as unknown;
  } catch {
    return null;
  }
}

function stringArray(value: unknown): string[] {
  if (!Array.isArray(value)) return [];
  return value.filter((item): item is string => typeof item === "string" && item.length > 0);
}

export function writeTrackDrag(dataTransfer: DataTransfer, trackIds: readonly string[]): void {
  dataTransfer.setData(TRACK_DRAG_MIME, JSON.stringify(trackIds));
  dataTransfer.effectAllowed = "copy";
}

export function readTrackDrag(dataTransfer: DataTransfer): string[] {
  const types = Array.from(dataTransfer.types);
  if (!types.includes(TRACK_DRAG_MIME) && !types.includes("text/plain")) return [];
  const raw = dataTransfer.getData(TRACK_DRAG_MIME) || dataTransfer.getData("text/plain");
  if (raw.length === 0) return [];
  const parsed = parseJson(raw);
  if (Array.isArray(parsed)) return stringArray(parsed);
  if (typeof parsed === "object" && parsed !== null && "trackIds" in parsed) {
    return stringArray((parsed as { trackIds: unknown }).trackIds);
  }
  return [];
}

export function hasTrackDrag(dataTransfer: DataTransfer): boolean {
  const types = Array.from(dataTransfer.types);
  return types.includes(TRACK_DRAG_MIME) || types.includes("text/plain");
}

export interface PlaylistItemDragPayload {
  playlistId: string;
  itemIds: string[];
}

export function writePlaylistItemDrag(
  dataTransfer: DataTransfer,
  payload: PlaylistItemDragPayload,
): void {
  dataTransfer.setData(PLAYLIST_ITEM_DRAG_MIME, JSON.stringify(payload));
  dataTransfer.effectAllowed = "move";
}

export function readPlaylistItemDrag(dataTransfer: DataTransfer): PlaylistItemDragPayload | null {
  const raw = dataTransfer.getData(PLAYLIST_ITEM_DRAG_MIME);
  if (raw.length === 0) return null;
  const parsed = parseJson(raw);
  if (typeof parsed !== "object" || parsed === null) return null;
  const value = parsed as { playlistId?: unknown; itemIds?: unknown };
  if (typeof value.playlistId !== "string") return null;
  return { playlistId: value.playlistId, itemIds: stringArray(value.itemIds) };
}
