import type {
  Id,
  Queue,
  QueueItem,
  QueueOp,
  RepeatMode,
  Session,
} from "../../api/types";

const MAX_QUEUE = 10_000;
let localIdCounter = 0;

function newItemId(): Id {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) {
    return crypto.randomUUID();
  }
  localIdCounter += 1;
  return `local-${Date.now()}-${localIdCounter}`;
}

function clampIndex(index: number, length: number): number {
  if (length === 0) return 0;
  if (!Number.isFinite(index)) return 0;
  return Math.max(0, Math.min(length - 1, Math.trunc(index)));
}

function copyItems(items: readonly QueueItem[]): QueueItem[] {
  return items.map((item) => ({ ...item }));
}

function currentItemId(queue: Queue): Id | null {
  const item = queue.items[queue.index];
  return item?.id ?? null;
}

function findItemIndex(items: readonly QueueItem[], id: Id): number {
  return items.findIndex((item) => item.id === id);
}

function newItems(trackIds: readonly Id[]): QueueItem[] {
  return trackIds.slice(0, MAX_QUEUE).map((trackId) => ({ id: newItemId(), trackId }));
}

export function applyQueueOp(queue: Queue, op: QueueOp): Queue {
  const items = copyItems(queue.items);
  let index = queue.index;
  let contextLabel = queue.contextLabel ?? null;
  switch (op.op) {
    case "playQueue": {
      const next = newItems(op.trackIds);
      items.splice(0, items.length, ...next);
      index = clampIndex(op.index, items.length);
      contextLabel = op.contextLabel ?? null;
      break;
    }
    case "enqueue": {
      const room = Math.max(0, MAX_QUEUE - items.length);
      const added = newItems(op.trackIds).slice(0, room);
      if (added.length === 0) break;
      if (op.mode === "next") {
        if (items.length === 0) {
          items.push(...added);
          index = 0;
        } else {
          const at = Math.min(clampIndex(index, items.length) + 1, items.length);
          items.splice(at, 0, ...added);
        }
      } else {
        const wasEmpty = items.length === 0;
        items.push(...added);
        if (wasEmpty) index = 0;
      }
      break;
    }
    case "removeFromQueue": {
      const removed = new Set(op.itemIds);
      const current = currentItemId({ items, index, contextLabel });
      for (let i = items.length - 1; i >= 0; i -= 1) {
        const item = items[i];
        if (item !== undefined && removed.has(item.id)) items.splice(i, 1);
      }
      const found = current === null ? -1 : findItemIndex(items, current);
      index = found >= 0 ? found : clampIndex(index, items.length);
      break;
    }
    case "moveQueueItem": {
      const from = findItemIndex(items, op.itemId);
      if (from < 0) break;
      const current = currentItemId({ items, index, contextLabel });
      const [moved] = items.splice(from, 1);
      if (moved === undefined) break;
      const target = Math.max(0, Math.min(items.length, Math.trunc(op.toIndex)));
      items.splice(target, 0, moved);
      const found = current === null ? -1 : findItemIndex(items, current);
      if (found >= 0) index = found;
      break;
    }
    case "jump": {
      index = clampIndex(op.index, items.length);
      break;
    }
    case "clear": {
      items.splice(0, items.length);
      index = 0;
      contextLabel = null;
      break;
    }
  }
  return { items, index, contextLabel };
}

export function queueEqual(a: Queue, b: Queue): boolean {
  if (a.index !== b.index) return false;
  if ((a.contextLabel ?? null) !== (b.contextLabel ?? null)) return false;
  if (a.items.length !== b.items.length) return false;
  for (let i = 0; i < a.items.length; i += 1) {
    const left = a.items[i];
    const right = b.items[i];
    if (left?.id !== right?.id || left?.trackId !== right?.trackId) return false;
  }
  return true;
}

export function sessionTrackId(session: Session): Id | null {
  const item = session.queue.items[session.queue.index];
  return item?.trackId ?? null;
}

export function extrapolatePosition(session: Session, nowMs: number, clockOffsetMs: number): number {
  const base = Math.max(0, session.positionMs);
  if (!session.playing) return base;
  const serverNow = nowMs + clockOffsetMs;
  const elapsed = Math.max(0, serverNow - session.positionAt);
  return base + elapsed;
}

export function emptySession(nowMs: number): Session {
  return {
    version: 0,
    activeDeviceId: null,
    queue: { items: [], index: 0, contextLabel: null },
    positionMs: 0,
    positionAt: nowMs,
    playing: false,
    shuffle: false,
    repeat: "off",
    eternal: { enabled: false },
    autoDj: false,
    volume: 1,
  };
}

export interface ModePatch {
  shuffle?: boolean;
  repeat?: RepeatMode;
  eternalEnabled?: boolean;
  autoDj?: boolean;
}

export function withModes(session: Session, patch: ModePatch): Session {
  return {
    ...session,
    shuffle: patch.shuffle ?? session.shuffle,
    repeat: patch.repeat ?? session.repeat,
    eternal: { ...session.eternal, enabled: patch.eternalEnabled ?? session.eternal.enabled },
    autoDj: patch.autoDj ?? session.autoDj,
  };
}
