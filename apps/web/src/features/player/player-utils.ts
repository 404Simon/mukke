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

export function findActiveLine(
  lines: readonly TimedLine[],
  positionMs: number,
  fromIndex = -1,
): number {
  let index = Math.max(-1, Math.min(fromIndex, lines.length - 1));
  while (index >= 0 && (lines[index]?.timeMs === undefined || lines[index]?.timeMs === null)) {
    index -= 1;
  }
  if (index >= 0) {
    const start = lines[index]?.timeMs;
    if (start !== undefined && start !== null && start <= positionMs) {
      let active = index;
      for (let next = index + 1; next < lines.length; next += 1) {
        const line = lines[next];
        if (line === undefined || line.timeMs === undefined || line.timeMs === null) continue;
        if (line.timeMs <= positionMs) active = next;
        else break;
      }
      return active;
    }
    for (let previous = index - 1; previous >= 0; previous -= 1) {
      const line = lines[previous];
      if (line === undefined || line.timeMs === undefined || line.timeMs === null) continue;
      if (line.timeMs <= positionMs) return previous;
    }
    return -1;
  }
  let active = -1;
  for (let scan = 0; scan < lines.length; scan += 1) {
    const line = lines[scan];
    if (line === undefined || line.timeMs === undefined || line.timeMs === null) continue;
    if (line.timeMs <= positionMs) active = scan;
    else break;
  }
  return active;
}

export type QueueRow =
  | { type: "header"; key: string; label: string }
  | { type: "item"; key: string; item: QueueItem; queueIndex: number };

export function queueIndexAt(rows: readonly QueueRow[], from: number, to: number): number {
  const moved = rows[from];
  if (moved?.type !== "item") return 0;
  const rest = rows.filter((row) => row !== moved);
  const before = rest[to - 1];
  const after = rest[to];
  if (before?.type === "item") return before.queueIndex + (before.queueIndex < moved.queueIndex ? 1 : 0);
  if (after?.type === "item") return after.queueIndex - (after.queueIndex > moved.queueIndex ? 1 : 0);
  return moved.queueIndex;
}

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
