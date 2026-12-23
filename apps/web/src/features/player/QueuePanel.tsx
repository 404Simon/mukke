import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowLeft, ListMusic, Trash2, X } from "lucide-react";
import {
  memo,
  useCallback,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent,
} from "react";
import { player, type QueueItem } from "../../audio";
import { useTrack } from "../../data/store";
import { useRowHeight } from "../../shell/media";
import { showContextMenuAt } from "../library/context-menu";
import { TrackMenuItems } from "../library/TrackMenuItems";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { EmptyState } from "../../ui/empty-state";
import { withPinned } from "../../ui/page";
import { useSortable } from "../../ui/sortable";
import { cn } from "../../ui/utils";
import { ArtistNames } from "../playlists/Artists";
import { Cover } from "../playlists/Cover";
import { usePlayerSelector } from "./player-hooks";
import { buildQueueRows, formatTime, queueIndexAt, type QueueRow } from "./player-utils";

const HEADER_HEIGHT = 44;
const SWIPE_START_PX = 8;
const SWIPE_DELETE_PX = 88;
const SWIPE_MAX_PX = 140;

interface QueueMenuTarget {
  itemId: string;
  trackId: string;
  queueIndex: number;
}

function preventBaseUI(event: unknown): void {
  (event as { preventBaseUIHandler?: () => void }).preventBaseUIHandler?.();
}

function menuTargetFromEvent(target: EventTarget | null): QueueMenuTarget | null {
  const element = target instanceof Element ? target : null;
  const row = element?.closest<HTMLElement>("[data-item-id]") ?? null;
  if (row === null) return null;
  const itemId = row.dataset.itemId;
  const trackId = row.dataset.trackId;
  const queueIndex = Number(row.dataset.queueIndex);
  if (itemId === undefined || trackId === undefined || !Number.isFinite(queueIndex)) return null;
  return { itemId, trackId, queueIndex };
}

function pointerMenuTarget(target: EventTarget | null): QueueMenuTarget | null {
  if (!(target instanceof Element) || target.closest("button") !== null) return null;
  return menuTargetFromEvent(target);
}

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
    <div data-testid="queue-current" className="mx-2 mb-1 rounded-lg bg-foreground/8 p-3">
      <p className="mb-2 truncate text-sm font-semibold text-muted-foreground">
        {contextLabel === null ? "Now playing" : `Playing from ${contextLabel}`}
      </p>
      <div className="flex items-center gap-2.5">
        <Cover artworkId={track?.artworkId} alt={title} className="size-12" />
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{title}</p>
          <p className="truncate text-sm text-muted-foreground">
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
  lifted: boolean;
  isCurrent: boolean;
  onRemove: (item: QueueItem) => void;
  onMove: (item: QueueItem, direction: -1 | 1) => void;
}

const QueueItemRow = memo(function QueueItemRow({
  row,
  lifted,
  isCurrent,
  onRemove,
  onMove,
}: ItemRowProps) {
  const { item, queueIndex } = row;
  const track = useTrack(item.trackId);
  const title = track?.title ?? "Unknown track";
  const contentRef = useRef<HTMLDivElement | null>(null);
  const swipeRef = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    active: boolean;
  } | null>(null);
  const suppressClickRef = useRef(false);

  const resetSwipe = () => {
    swipeRef.current = null;
    if (contentRef.current !== null) {
      delete contentRef.current.parentElement?.dataset.swiping;
      contentRef.current.style.transform = "";
      contentRef.current.style.transition = "";
    }
  };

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
    } else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
      event.preventDefault();
      showContextMenuAt(event.currentTarget);
    }
  };

  const onSwipePointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (!event.isPrimary) return;
    if (event.pointerType === "mouse") return;
    if ((event.target as HTMLElement).closest("button") !== null) return;
    swipeRef.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      active: false,
    };
  };

  const onSwipePointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const swipe = swipeRef.current;
    if (swipe === null || swipe.pointerId !== event.pointerId) return;
    const dx = event.clientX - swipe.startX;
    const dy = event.clientY - swipe.startY;
    if (!swipe.active) {
      if (Math.abs(dy) > Math.abs(dx) && Math.abs(dy) > SWIPE_START_PX) {
        swipeRef.current = null;
        return;
      }
      if (Math.abs(dx) <= SWIPE_START_PX || Math.abs(dx) <= Math.abs(dy)) return;
      if (dx > 0) {
        swipeRef.current = null;
        return;
      }
      try {
        event.currentTarget.setPointerCapture(event.pointerId);
      } catch {
        return;
      }
      swipe.active = true;
      event.currentTarget.dataset.swiping = "";
      if (contentRef.current !== null) contentRef.current.style.transition = "none";
    }
    const offset = Math.min(0, Math.max(-SWIPE_MAX_PX, dx));
    if (contentRef.current !== null) {
      contentRef.current.style.transform = `translateX(${offset}px)`;
    }
  };

  const onSwipePointerEnd = (event: PointerEvent<HTMLDivElement>, cancelled: boolean) => {
    const swipe = swipeRef.current;
    if (swipe === null || swipe.pointerId !== event.pointerId) return;
    if (!swipe.active) {
      swipeRef.current = null;
      return;
    }
    try {
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId);
      }
    } catch {
      // Capture may already be released.
    }
    const dx = event.clientX - swipe.startX;
    if (!cancelled && dx <= -SWIPE_DELETE_PX) {
      suppressClickRef.current = true;
      onRemove(item);
      return;
    }
    suppressClickRef.current = true;
    window.setTimeout(() => {
      suppressClickRef.current = false;
    }, 100);
    resetSwipe();
  };

  return (
    <div
      data-testid="queue-item"
      data-item-id={item.id}
      data-track-id={item.trackId}
      data-queue-index={queueIndex}
      data-current={isCurrent ? "true" : undefined}
      role="group"
      aria-label={title}
      tabIndex={0}
      onKeyDown={onKeyDown}
      onPointerDown={onSwipePointerDown}
      onPointerMove={onSwipePointerMove}
      onPointerUp={(event) => onSwipePointerEnd(event, false)}
      onPointerCancel={(event) => onSwipePointerEnd(event, true)}
      onClick={(event) => {
        if (suppressClickRef.current) {
          suppressClickRef.current = false;
          return;
        }
        if ((event.target as HTMLElement).closest("button") !== null) return;
        player.jump(queueIndex);
      }}
      className={cn(
        "group relative mx-2 h-(--row-h) touch-pan-y overflow-hidden rounded-md -outline-offset-2 transition-[background-color,box-shadow] duration-(--quick) select-none",
        lifted && "bg-popover shadow-xl",
      )}
    >
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-y-0 right-0 flex w-28 items-center justify-end pr-5 text-danger opacity-0 group-data-[swiping]:opacity-100"
      >
        <Trash2 className="size-5" />
      </div>
      <div
        ref={contentRef}
        className={cn(
          "relative flex h-full items-center gap-3 rounded-md px-2 transition-transform duration-(--quick) ease-(--ease-out) group-hover:bg-foreground/7 group-focus-visible:bg-foreground/10",
          isCurrent && "bg-foreground/10 text-tint",
        )}
      >
        <Cover artworkId={track?.artworkId} alt={title} className="size-10" />
        <div data-testid={isCurrent ? "queue-current" : undefined} className="min-w-0 flex-1">
          <p className="truncate font-medium">{title}</p>
          <p className="truncate text-sm text-muted-foreground">
            <ArtistNames ids={track?.artistIds ?? []} />
          </p>
        </div>
        <span className="hidden w-10 shrink-0 text-right text-sm text-muted-foreground tabular sm:block">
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
      </div>
    </div>
  );
});

export default function QueuePanel({
  fullscreen = false,
  onClose,
}: {
  fullscreen?: boolean;
  onClose?: () => void;
} = {}) {
  const queue = usePlayerSelector((state) => state.queue);
  const rowHeight = useRowHeight();
  const parentRef = useRef<HTMLDivElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);
  const menuTargetRef = useRef<QueueMenuTarget | null>(null);
  const [menu, setMenu] = useState<QueueMenuTarget | null>(null);
  const fullscreenRows = useMemo<QueueRow[] | null>(
    () =>
      fullscreen
        ? queue.items.map((item, queueIndex) => ({
            type: "item" as const,
            key: `item:${item.id}`,
            item,
            queueIndex,
          }))
        : null,
    [fullscreen, queue.items],
  );
  const rows = useMemo<QueueRow[]>(
    () => fullscreenRows ?? buildQueueRows(queue.items, queue.index),
    [fullscreenRows, queue.items, queue.index],
  );
  const currentItem = queue.items[queue.index];
  const estimateSize = useCallback(
    (index: number) => (rows[index]?.type === "header" ? HEADER_HEIGHT : rowHeight),
    [rows, rowHeight],
  );
  const getScrollElement = useCallback(() => parentRef.current, []);
  const dragged = useRef<number | null>(null);
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement,
    estimateSize,
    overscan: 12,
    useFlushSync: false,
    rangeExtractor: (range) => withPinned(range, dragged.current),
  });
  const { drag, listProps, rowStyle } = useSortable(listRef, {
    count: rows.length,
    first: fullscreen ? 0 : 1,
    slot: (index) => virtualizer.measurementsCache[index] ?? { start: 0, size: rowHeight },
    onDrop: (from, to) => {
      const row = rows[from];
      if (row?.type !== "item") return;
      const target = queueIndexAt(rows, from, to);
      if (target !== row.queueIndex) player.moveQueueItem(row.item.id, target);
    },
    onHold: (row) => showContextMenuAt(row.querySelector<HTMLElement>("[data-item-id]") ?? row),
  });
  dragged.current = drag?.from ?? null;

  const onRemove = useCallback((item: QueueItem) => {
    player.removeFromQueue([item.id]);
  }, []);

  const onMove = useCallback(
    (item: QueueItem, direction: -1 | 1) => {
      const index = queue.items.findIndex((candidate) => candidate.id === item.id);
      if (index < 0) return;
      const target = Math.max(0, Math.min(queue.items.length - 1, index + direction));
      if (target === index) return;
      player.moveQueueItem(item.id, target);
    },
    [queue.items],
  );

  const onContextMenu = (event: ReactMouseEvent<HTMLDivElement>) => {
    const target = menuTargetFromEvent(event.target);
    if (target === null) {
      event.preventDefault();
      preventBaseUI(event);
      menuTargetRef.current = null;
      return;
    }
    menuTargetRef.current = target;
    setMenu(target);
  };

  const countLabel = queue.items.length === 1 ? "1 track" : `${queue.items.length} tracks`;
  return (
    <ContextMenu
      open={menu !== null}
      onOpenChange={(open) => {
        if (!open) {
          setMenu(null);
          return;
        }
        const target = menuTargetRef.current;
        if (target !== null) setMenu(target);
      }}
    >
      <ContextMenuTrigger
        className="flex h-full min-h-0 flex-col"
        onContextMenu={onContextMenu}
        onPointerDownCapture={(event) => {
          menuTargetRef.current = pointerMenuTarget(event.target);
        }}
      >
        <div data-testid="queue-panel" className="flex h-full min-h-0 flex-col">
          <div className="flex shrink-0 items-center gap-2 px-4 pt-1 pb-3">
            {onClose !== undefined && (
              <Button
                variant="ghost"
                size="icon"
                data-testid="queue-back"
                aria-label="Back to player"
                className="shrink-0"
                onClick={onClose}
              >
                <ArrowLeft className="size-5" />
              </Button>
            )}
            <div className="min-w-0 flex-1">
              <p className="poster truncate pt-1 text-3xl">Queue</p>
              <p className="truncate text-sm text-muted-foreground">
                {fullscreen && queue.contextLabel !== null
                  ? `${queue.contextLabel} · ${countLabel}`
                  : countLabel}
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              data-testid="queue-clear"
              disabled={queue.items.length === 0}
              onClick={() => player.removeFromQueue(queue.items.map((item) => item.id))}
            >
              Clear
            </Button>
          </div>
          {queue.items.length === 0 ? (
            <div className="grid flex-1 place-items-center">
              <EmptyState
                icon={<ListMusic />}
                title="Queue is empty"
                description="Play an album, playlist or track to fill the queue."
              />
            </div>
          ) : (
            <>
              {!fullscreen && currentItem !== undefined && (
                <CurrentItem item={currentItem} contextLabel={queue.contextLabel} />
              )}
              <div ref={parentRef} className="min-h-0 flex-1 overflow-auto overscroll-contain pb-4">
                {rows.length === 0 ? (
                  <p className="px-3 py-4 text-center text-sm text-muted-foreground">
                    Nothing up next
                  </p>
                ) : (
                  <div ref={listRef} {...listProps} style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
                    {virtualizer.getVirtualItems().map((virtualRow) => {
                      const row = rows[virtualRow.index];
                      if (row === undefined) return null;
                      return (
                        <div
                          key={row.key}
                          className="absolute left-0 top-0 w-full"
                          data-sort-index={row.type === "item" ? virtualRow.index : undefined}
                          style={{ height: virtualRow.size, ...rowStyle(virtualRow.index, virtualRow.start) }}
                        >
                          {row.type === "header" ? (
                            <div className="flex h-full items-end px-4 pb-1.5 text-sm font-semibold text-muted-foreground">
                              {row.label}
                            </div>
                          ) : (
                            <QueueItemRow
                              row={row}
                              lifted={drag?.from === virtualRow.index && !drag.settling}
                              isCurrent={fullscreen && row.queueIndex === queue.index}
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
      </ContextMenuTrigger>
      <ContextMenuContent>
        {menu !== null && (
          <>
            <TrackMenuItems trackIds={[menu.trackId]} onPlay={() => player.jump(menu.queueIndex)} />
            <ContextMenuSeparator />
            <ContextMenuItem onClick={() => player.removeFromQueue([menu.itemId])}>
              <X className="size-(--icon)" />
              Remove from queue
            </ContextMenuItem>
          </>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
}
