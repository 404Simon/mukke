import { useVirtualizer } from "@tanstack/react-virtual";
import { GripVertical, ListMusic, X } from "lucide-react";
import { useMemo, useRef, useState, type DragEvent, type KeyboardEvent } from "react";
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
const QUEUE_MIME = "text/x-mukke-queue-item";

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
  onDragStart: (event: DragEvent<HTMLButtonElement>, item: QueueItem) => void;
  onDragEnd: () => void;
  onDragOver: (event: DragEvent<HTMLDivElement>, row: Extract<QueueRow, { type: "item" }>) => void;
  onDrop: (event: DragEvent<HTMLDivElement>, row: Extract<QueueRow, { type: "item" }>) => void;
  onRemove: (item: QueueItem) => void;
  onMove: (item: QueueItem, direction: -1 | 1) => void;
}

function QueueItemRow({
  row,
  dragging,
  dropEdge,
  onDragStart,
  onDragEnd,
  onDragOver,
  onDrop,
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
        onDoubleClick={(event) => {
          if ((event.target as HTMLElement).closest("button") !== null) return;
          player.jump(queueIndex);
        }}
        onDragOver={(event) => onDragOver(event, row)}
        onDrop={(event) => onDrop(event, row)}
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
          draggable
          aria-label={`Drag ${title}`}
          title="Drag to reorder"
          data-testid="queue-drag-handle"
          onDragStart={(event) => onDragStart(event, item)}
          onDragEnd={onDragEnd}
          onClick={(event) => event.stopPropagation()}
          className="inline-flex size-6 shrink-0 cursor-grab touch-none items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground"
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
  const [dragItemId, setDragItemId] = useState<string | null>(null);
  const [dropTarget, setDropTarget] = useState<{ itemId: string; edge: DropEdge } | null>(null);
  const rows = useMemo(() => buildQueueRows(queue.items, queue.index), [queue]);
  const currentItem = queue.items[queue.index];
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: (index) => (rows[index]?.type === "header" ? HEADER_HEIGHT : ITEM_HEIGHT),
    overscan: 8,
  });

  const onDragStart = (event: DragEvent<HTMLButtonElement>, item: QueueItem) => {
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData(QUEUE_MIME, item.id);
    setDragItemId(item.id);
  };

  const onDragEnd = () => {
    setDragItemId(null);
    setDropTarget(null);
  };

  const onDragOver = (
    event: DragEvent<HTMLDivElement>,
    row: Extract<QueueRow, { type: "item" }>,
  ) => {
    if (
      dragItemId === null &&
      !Array.from(event.dataTransfer.types).includes(QUEUE_MIME)
    ) {
      return;
    }
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    const rect = event.currentTarget.getBoundingClientRect();
    const edge: DropEdge = event.clientY < rect.top + rect.height / 2 ? "before" : "after";
    setDropTarget((previous) =>
      previous !== null && previous.itemId === row.item.id && previous.edge === edge
        ? previous
        : { itemId: row.item.id, edge },
    );
  };

  const onDrop = (
    event: DragEvent<HTMLDivElement>,
    row: Extract<QueueRow, { type: "item" }>,
  ) => {
    event.preventDefault();
    const sourceId = dragItemId ?? event.dataTransfer.getData(QUEUE_MIME);
    setDragItemId(null);
    setDropTarget(null);
    if (sourceId === null || sourceId.length === 0 || sourceId === row.item.id) return;
    const sourceIndex = queue.items.findIndex((item) => item.id === sourceId);
    if (sourceIndex < 0) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const edge: DropEdge = event.clientY < rect.top + rect.height / 2 ? "before" : "after";
    const targetIndex = moveTargetIndex(sourceIndex, row.queueIndex, edge);
    player.moveQueueItem(sourceId, targetIndex);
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
                            dropTarget?.itemId === row.item.id ? dropTarget.edge : null
                          }
                          onDragStart={onDragStart}
                          onDragEnd={onDragEnd}
                          onDragOver={onDragOver}
                          onDrop={onDrop}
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
