import type { QueueItem } from "../../audio";

export function formatTime(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export interface TimedLine {
  timeMs?: number | null;
  text: string;
}

export function findActiveLine(lines: readonly TimedLine[], positionMs: number): number {
  let active = -1;
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    if (line === undefined || line.timeMs === undefined || line.timeMs === null) continue;
    if (line.timeMs <= positionMs) active = index;
    else break;
  }
  return active;
}

export type DropEdge = "before" | "after";

export function moveTargetIndex(
  sourceIndex: number,
  targetIndex: number,
  edge: DropEdge,
): number {
  if (edge === "before") {
    return sourceIndex < targetIndex ? targetIndex - 1 : targetIndex;
  }
  return sourceIndex <= targetIndex ? targetIndex : targetIndex + 1;
}

export type QueueRow =
  | { type: "header"; key: string; label: string }
  | { type: "item"; key: string; item: QueueItem; queueIndex: number };

export function buildQueueRows(items: readonly QueueItem[], currentIndex: number): QueueRow[] {
  const rows: QueueRow[] = [];
  if (items.length === 0) return rows;
  const hasCurrent = currentIndex >= 0 && currentIndex < items.length;
  const upcoming: QueueRow[] = [];
  for (let index = hasCurrent ? currentIndex + 1 : 0; index < items.length; index += 1) {
    const item = items[index];
    if (item === undefined) continue;
    upcoming.push({ type: "item", key: `item:${item.id}`, item, queueIndex: index });
  }
  if (upcoming.length > 0) {
    rows.push({ type: "header", key: "header:next", label: "Next up" });
    rows.push(...upcoming);
  }
  if (hasCurrent) {
    const earlier: QueueRow[] = [];
    for (let index = 0; index < currentIndex; index += 1) {
      const item = items[index];
      if (item === undefined) continue;
      earlier.push({ type: "item", key: `item:${item.id}`, item, queueIndex: index });
    }
    if (earlier.length > 0) {
      rows.push({ type: "header", key: "header:rest", label: "Rest" });
      rows.push(...earlier);
    }
  }
  return rows;
}
