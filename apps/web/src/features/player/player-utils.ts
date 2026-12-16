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

export type DropEdge = "before" | "after";

export interface DropTarget {
  queueIndex: number;
  edge: DropEdge;
}

export interface QueueDropEntry {
  start: number;
  height: number;
  queueIndex: number | null;
  isItem: boolean;
}

export interface QueueDropLayout {
  entries: QueueDropEntry[];
  total: number;
  firstQueueIndex: number | null;
  lastQueueIndex: number | null;
}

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

export function buildQueueDropLayout(
  rows: readonly QueueRow[],
  headerHeight: number,
  itemHeight: number,
): QueueDropLayout {
  const nextQueueIndexes: (number | null)[] = Array.from({ length: rows.length }, () => null);
  let nextItem: number | null = null;
  for (let index = rows.length - 1; index >= 0; index -= 1) {
    const row = rows[index];
    if (row === undefined) continue;
    if (row.type === "item") nextItem = row.queueIndex;
    nextQueueIndexes[index] = nextItem;
  }
  const entries: QueueDropEntry[] = [];
  let offset = 0;
  let lastQueueIndex: number | null = null;
  for (let index = 0; index < rows.length; index += 1) {
    const row = rows[index];
    if (row === undefined) continue;
    const height = row.type === "header" ? headerHeight : itemHeight;
    if (row.type === "item") {
      lastQueueIndex = row.queueIndex;
      entries.push({ start: offset, height, queueIndex: row.queueIndex, isItem: true });
    } else {
      entries.push({
        start: offset,
        height,
        queueIndex: nextQueueIndexes[index] ?? null,
        isItem: false,
      });
    }
    offset += height;
  }
  return {
    entries,
    total: offset,
    firstQueueIndex: entries[0]?.queueIndex ?? null,
    lastQueueIndex,
  };
}

export function findDropTarget(
  layout: QueueDropLayout,
  y: number,
  out: DropTarget,
): DropTarget | null {
  const { entries, total, firstQueueIndex, lastQueueIndex } = layout;
  if (y < 0) {
    if (firstQueueIndex === null) return null;
    out.queueIndex = firstQueueIndex;
    out.edge = "before";
    return out;
  }
  if (y < total && entries.length > 0) {
    let low = 0;
    let high = entries.length - 1;
    while (low < high) {
      const middle = (low + high + 1) >> 1;
      const entry = entries[middle];
      if (entry !== undefined && entry.start <= y) low = middle;
      else high = middle - 1;
    }
    const entry = entries[low];
    if (entry !== undefined && y >= entry.start && y < entry.start + entry.height) {
      if (entry.queueIndex !== null) {
        out.queueIndex = entry.queueIndex;
        out.edge = entry.isItem && y - entry.start >= entry.height / 2 ? "after" : "before";
        return out;
      }
    }
  }
  if (lastQueueIndex === null) return null;
  out.queueIndex = lastQueueIndex;
  out.edge = "after";
  return out;
}

export function findFullscreenDropTarget(
  itemCount: number,
  y: number,
  itemHeight: number,
  out: DropTarget,
): DropTarget | null {
  if (itemCount <= 0) return null;
  if (y < 0) {
    out.queueIndex = 0;
    out.edge = "before";
    return out;
  }
  if (y < itemCount * itemHeight) {
    const queueIndex = Math.floor(y / itemHeight);
    out.queueIndex = queueIndex;
    out.edge = y - queueIndex * itemHeight < itemHeight / 2 ? "before" : "after";
    return out;
  }
  out.queueIndex = itemCount - 1;
  out.edge = "after";
  return out;
}
