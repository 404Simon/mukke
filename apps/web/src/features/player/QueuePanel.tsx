import { useVirtualizer } from "@tanstack/react-virtual";
import { GripVertical, ListMusic, X } from "lucide-react";
import { useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { player, type QueueItem } from "../../audio";
import { useTrack } from "../../data/store";
import { AddToPlaylistMenuItems } from "../playlists";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { EmptyState } from "../../ui/empty-state";
import { cn } from "../../ui/utils";
import { PlayerCover } from "./Cover";
import { ArtistNames } from "./TrackInfo";
import { usePlayerSelector } from "./player-hooks";
import {
  buildQueueRows,
  formatTime,
  moveTargetIndex,
  type DropEdge,
  type QueueRow,
} from "./player-utils";

const HEADER_HEIGHT = 28;
const ITEM_HEIGHT = 56;
const AUTOSCROLL_EDGE_PX = 56;
const AUTOSCROLL_STEP_PX = 12;

function CurrentItem({
  item,
  contextLabel,
}: {
  item: QueueItem;
  contextLabel: string | null;
}) {
  const track = useTrack(item.trackId);
  const title = track?.title ?? "Unknown track";
  return (
    <div data-testid="queue-current" className="border-b border-border px-3 py-2.5">
      <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
        Now playing{contextLabel === null ? "" : ` · ${contextLabel}`}
      </p>
      <div className="flex items-center gap-2.5">
        <PlayerCover artworkId={track?.artworkId} alt={title} className="size-10" sizes="40px" />
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-medium">{title}</p>
          <p className="truncate text-xs text-muted-foreground">
            <ArtistNames ids={track?.artistIds ?? []} />
          </p>
        </div>
        <Button
          variant="ghost"
          size="icon"
          className="shrink-0 text-muted-foreground"
          aria-label={`Remove ${title} from queue`}
          onClick={() => player.removeFromQueue([item.id])}
        >
          <X className="size-4" />
        </Button>
      </div>
    </div>
  );
}

interface ItemRowProps {
  row: Extract<QueueRow, { type: "item" }>;
  dragging: boolean;
  dropEdge: DropEdge | null;
  onGripPointerDown: (event: PointerEvent<HTMLButtonElement>, item: QueueItem, queueIndex: number) => void;
  onGripPointerMove: (event: PointerEvent<HTMLButtonElement>) => void;
  onGripPointerUp: (event: PointerEvent<HTMLButtonElement>) => void;
  onGripPointerCancel: (event: PointerEvent<HTMLButtonElement>) => void;
  onRemove: (item: QueueItem) => void;
  onMove: (item: QueueItem, direction: -1 | 1) => void;
}

function QueueItemRow({
  row,
  dragging,
  dropEdge,
  onGripPointerDown,
  onGripPointerMove,
  onGripPointerUp,
  onGripPointerCancel,
  onRemove,
  onMove,
}: ItemRowProps) {
  const { item, queueIndex } = row;
  const track = useTrack(item.trackId);
  const title = track?.title ?? "Unknown track";
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget) return;
    if (event.key === "Enter") {
      event.preventDefault();
      player.jump(queueIndex);
    } else if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      onRemove(item);
    } else if (event.altKey && event.key === "ArrowUp") {
      event.preventDefault();
      onMove(item, -1);
    } else if (event.altKey && event.key === "ArrowDown") {
      event.preventDefault();
      onMove(item, 1);
    }
  };
  return (
    <ContextMenu>
      <ContextMenuTrigger
        data-testid="queue-item"
        data-item-id={item.id}
        data-track-id={item.trackId}
        data-queue-index={queueIndex}
        tabIndex={0}
        onKeyDown={onKeyDown}
        onClick={(event) => {
          if ((event.target as HTMLElement).closest("button") !== null) return;
          player.jump(queueIndex);
        }}
        className={cn(
          "relative flex h-14 items-center gap-2 border-b border-border/60 px-2 outline-none hover:bg-accent/40 focus-visible:bg-accent/60",
          dragging && "opacity-50",
        )}
      >
        {dropEdge !== null && (
          <span
            aria-hidden="true"
            className={cn(
              "pointer-events-none absolute inset-x-0 h-0.5 bg-primary",
              dropEdge === "before" ? "top-0" : "bottom-0",
            )}
          />
        )}
        <button
          type="button"
          aria-label={`Drag ${title}`}
          title="Drag to reorder"
          data-testid="queue-drag-handle"
          onPointerDown={(event) => onGripPointerDown(event, item, queueIndex)}
          onPointerMove={onGripPointerMove}
          onPointerUp={onGripPointerUp}
          onPointerCancel={onGripPointerCancel}
          onClick={(event) => event.stopPropagation()}
          className="inline-flex size-(--hit) shrink-0 cursor-grab touch-none items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground"
        >
          <GripVertical className="size-4" />
        </button>
        <PlayerCover artworkId={track?.artworkId} alt={title} className="size-9" sizes="36px" />
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-medium">{title}</p>
          <p className="truncate text-xs text-muted-foreground">
            <ArtistNames ids={track?.artistIds ?? []} />
          </p>
        </div>
        <span className="hidden w-10 shrink-0 text-right text-xs text-muted-foreground tabular sm:block">
          {track === undefined ? "" : formatTime(track.durationMs)}
        </span>
        <Button
          variant="ghost"
          size="icon"
          className="shrink-0 text-muted-foreground"
          aria-label={`Remove ${title} from queue`}
          onClick={(event) => {
            event.stopPropagation();
            onRemove(item);
          }}
        >
          <X className="size-4" />
        </Button>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem onClick={() => player.jump(queueIndex)}>Play</ContextMenuItem>
        <AddToPlaylistMenuItems trackIds={[item.trackId]} />
        <ContextMenuSeparator />
        <ContextMenuItem onClick={() => onRemove(item)}>Remove from queue</ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}

export default function QueuePanel() {
  const queue = usePlayerSelector((state) => state.queue);
  const parentRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<{
    itemId: string;
    queueIndex: number;
    startY: number;
    pointerId: number;
    rowEl: HTMLElement | null;
  } | null>(null);
  const [dragItemId, setDragItemId] = useState<string | null>(null);
  const [dropTarget, setDropTarget] = useState<{ queueIndex: number; edge: DropEdge } | null>(
    null,
  );
  const rows = useMemo(() => buildQueueRows(queue.items, queue.index), [queue]);
  const currentItem = queue.items[queue.index];
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: (index) => (rows[index]?.type === "header" ? HEADER_HEIGHT : ITEM_HEIGHT),
    overscan: 8,
  });

  const finishDrag = (commit: boolean) => {
    const drag = dragRef.current;
    if (drag === null) return;
    dragRef.current = null;
    if (drag.rowEl !== null) drag.rowEl.style.transform = "";
    setDragItemId(null);
    const target = dropTarget;
    setDropTarget(null);
    if (!commit || target === null) return;
    const targetIndex = moveTargetIndex(drag.queueIndex, target.queueIndex, target.edge);
    if (targetIndex !== drag.queueIndex) player.moveQueueItem(drag.itemId, targetIndex);
  };

  const onGripPointerDown = (
    event: PointerEvent<HTMLButtonElement>,
    item: QueueItem,
    queueIndex: number,
  ) => {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    event.preventDefault();
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      return;
    }
    dragRef.current = {
      itemId: item.id,
      queueIndex,
      startY: event.clientY,
      pointerId: event.pointerId,
      rowEl: event.currentTarget.closest<HTMLElement>("[data-item-id]"),
    };
    setDragItemId(item.id);
    setDropTarget(null);
  };

  const onGripPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    const drag = dragRef.current;
    if (drag === null || drag.pointerId !== event.pointerId) return;
    if (drag.rowEl !== null) {
      drag.rowEl.style.transform = `translateY(${event.clientY - drag.startY}px)`;
    }
    const scroller = parentRef.current;
    if (scroller === null) return;
    const rect = scroller.getBoundingClientRect();
    if (event.clientY < rect.top + AUTOSCROLL_EDGE_PX) {
      scroller.scrollTop -= AUTOSCROLL_STEP_PX;
    } else if (event.clientY > rect.bottom - AUTOSCROLL_EDGE_PX) {
      scroller.scrollTop += AUTOSCROLL_STEP_PX;
    }
    const listY = scroller.scrollTop + (event.clientY - rect.top);
    let offset = 0;
    let found: { queueIndex: number; edge: DropEdge } | null = null;
    for (let index = 0; index < rows.length; index += 1) {
      const candidate = rows[index];
      if (candidate === undefined) continue;
      const height = candidate.type === "header" ? HEADER_HEIGHT : ITEM_HEIGHT;
      if (listY < offset || listY >= offset + height) {
        offset += height;
        continue;
      }
      if (candidate.type === "item") {
        found = {
          queueIndex: candidate.queueIndex,
          edge: listY - offset < height / 2 ? "before" : "after",
        };
      } else {
        const next = rows.slice(index + 1).find((entry) => entry.type === "item");
        if (next !== undefined && next.type === "item") {
          found = { queueIndex: next.queueIndex, edge: "before" };
        }
      }
      break;
    }
    if (found === null && rows.length > 0) {
      const items = rows.filter((entry) => entry.type === "item");
      const last = items[items.length - 1];
      if (last !== undefined && last.type === "item") {
        found = { queueIndex: last.queueIndex, edge: "after" };
      }
    }
    if (found === null) return;
    setDropTarget((previous) =>
      previous !== null && previous.queueIndex === found.queueIndex && previous.edge === found.edge
        ? previous
        : found,
    );
  };

  const releaseGrip = (event: PointerEvent<HTMLButtonElement>) => {
    try {
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId);
      }
    } catch {
      // Capture may already be released.
    }
  };

  const onGripPointerUp = (event: PointerEvent<HTMLButtonElement>) => {
    if (dragRef.current === null || dragRef.current.pointerId !== event.pointerId) return;
    releaseGrip(event);
    finishDrag(true);
  };

  const onGripPointerCancel = (event: PointerEvent<HTMLButtonElement>) => {
    if (dragRef.current === null || dragRef.current.pointerId !== event.pointerId) return;
    releaseGrip(event);
    finishDrag(false);
  };

  const onRemove = (item: QueueItem) => {
    player.removeFromQueue([item.id]);
  };

  const onMove = (item: QueueItem, direction: -1 | 1) => {
    const index = queue.items.findIndex((candidate) => candidate.id === item.id);
    if (index < 0) return;
    const target = Math.max(0, Math.min(queue.items.length - 1, index + direction));
    if (target === index) return;
    player.moveQueueItem(item.id, target);
  };

  return (
    <div data-testid="queue-panel" className="flex h-full min-h-0 flex-col">
      <div className="flex shrink-0 items-center gap-2 border-b border-border px-3 py-2">
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-medium">{queue.contextLabel ?? "Queue"}</p>
          <p className="text-xs text-muted-foreground">
            {queue.items.length === 1 ? "1 track" : `${queue.items.length} tracks`}
          </p>
        </div>
        <Button
          variant="ghost"
          size="sm"
          data-testid="queue-clear"
          disabled={queue.items.length === 0}
          onClick={() => player.removeFromQueue(queue.items.map((item) => item.id))}
        >
          Clear
        </Button>
      </div>
      {queue.items.length === 0 ? (
        <div className="p-3">
          <EmptyState
            icon={<ListMusic className="size-5" />}
            title="Queue is empty"
            description="Play an album, playlist or track to fill the queue."
          />
        </div>
      ) : (
        <>
          {currentItem !== undefined && (
            <CurrentItem item={currentItem} contextLabel={queue.contextLabel} />
          )}
          <div ref={parentRef} className="min-h-0 flex-1 overflow-auto">
            {rows.length === 0 ? (
              <p className="px-3 py-4 text-center text-xs text-muted-foreground">
                Nothing up next
              </p>
            ) : (
              <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
                {virtualizer.getVirtualItems().map((virtualRow) => {
                  const row = rows[virtualRow.index];
                  if (row === undefined) return null;
                  return (
                    <div
                      key={row.key}
                      className="absolute left-0 top-0 w-full"
                      style={{
                        height: virtualRow.size,
                        transform: `translateY(${virtualRow.start}px)`,
                      }}
                    >
                      {row.type === "header" ? (
                        <div className="flex h-7 items-end px-3 pb-0.5 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
                          {row.label}
                        </div>
                      ) : (
                        <QueueItemRow
                          row={row}
                          dragging={dragItemId === row.item.id}
                          dropEdge={
                            dropTarget?.queueIndex === row.queueIndex ? dropTarget.edge : null
                          }
                          onGripPointerDown={onGripPointerDown}
                          onGripPointerMove={onGripPointerMove}
                          onGripPointerUp={onGripPointerUp}
                          onGripPointerCancel={onGripPointerCancel}
                          onRemove={onRemove}
                          onMove={onMove}
                        />
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
}
