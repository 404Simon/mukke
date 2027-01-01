import { parseJson } from "../../api/json";

const TRACK_DRAG_MIME = "application/x-mukke-tracks";

function parseDrag(raw: string): unknown {
  try {
    return parseJson<unknown>(raw);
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
  const parsed = parseDrag(raw);
  if (Array.isArray(parsed)) return stringArray(parsed);
  if (typeof parsed === "object" && parsed !== null && "trackIds" in parsed) {
    return stringArray(parsed.trackIds);
  }
  return [];
}

export function hasTrackDrag(dataTransfer: DataTransfer): boolean {
  const types = Array.from(dataTransfer.types);
  return types.includes(TRACK_DRAG_MIME) || types.includes("text/plain");
}
