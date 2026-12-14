import { useRouter, Link } from "@tanstack/react-router";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  AudioLines,
  Check,
  Disc3,
  Ellipsis,
  Heart,
  ListEnd,
  ListPlus,
  Play,
  UserRound,
} from "lucide-react";
import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";
import { useSession } from "../../data/session";
import { store, useAlbum, useIsLiked, useTrack } from "../../data/store";
import { activateScope } from "../../shell/registry";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { cn } from "../../ui/utils";
import { AddToPlaylistMenuItems, writeTrackDrag } from "../playlists";
import { ArtistNames } from "../playlists/Artists";
import { Cover } from "../playlists/Cover";
import { formatDuration } from "../playlists/format";
import { LikeButton } from "../playlists/LikeButton";
import { playNextIds, playTrackIds, queueIds, toggleLikeIds } from "./actions";
import { showContextMenuAt } from "./context-menu";
import { useCurrentTrackId, useIsPlaying, useStoreVersion } from "./hooks";
import { setActiveList, type ListCommand, type ListController } from "./list-control";
import type { SelectionMods, SortDir, TrackSort } from "./logic";

export const TRACK_ROW_HEIGHT = 48;
export const TRACK_HEADER_HEIGHT = 32;

type DisplayRow =
  | { type: "disc"; discNo: number }
  | { type: "track"; id: string; trackIndex: number };

export interface TrackListProps {
  trackIds: readonly string[];
  contextLabel: string;
  variant?: "compact" | "table";
  discHeaders?: boolean;
  selectedIds?: ReadonlySet<string>;
  onSelectTrack?: (trackId: string, mods: SelectionMods) => void;
  sort?: TrackSort;
  sortDir?: SortDir;
  onSortChange?: (sort: TrackSort) => void;
  className?: string;
  testId?: string;
}

function formatAdded(ms: number): string {
  return new Date(ms).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

function SortHeader({
  label,
  column,
  sort,
  sortDir,
  onSortChange,
  align = "left",
}: {
  label: string;
  column: TrackSort;
  sort: TrackSort;
  sortDir: SortDir;
  onSortChange: (sort: TrackSort) => void;
  align?: "left" | "right";
}) {
  const active = sort === column;
  const Icon = active ? (sortDir === "asc" ? ArrowUp : ArrowDown) : ArrowUpDown;
  return (
    <div
      role="columnheader"
      aria-sort={active ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
      className="min-w-0"
    >
      <button
        type="button"
        onClick={() => onSortChange(column)}
        aria-label={`Sort by ${label.toLowerCase()}`}
        className={cn(
          "flex h-7 w-full cursor-pointer items-center gap-1 rounded-[var(--radius-sm)] px-1 text-xs font-medium text-muted-foreground hover:bg-accent hover:text-foreground",
          align === "right" && "justify-end",
        )}
      >
        <span className="truncate">{label}</span>
        <Icon className={cn("size-3.5 shrink-0", active && "text-foreground")} />
      </button>
    </div>
  );
}

interface TrackRowProps {
  trackId: string;
  trackIndex: number;
  trackIds: readonly string[];
  variant: "compact" | "table";
  gridColumns: string;
  selectedIds?: ReadonlySet<string>;
  selected: boolean;
  selectable: boolean;
  focused: boolean;
  guest: boolean;
  onSelectTrack?: (trackId: string, mods: SelectionMods) => void;
  onFocusRow: (index: number) => void;
  onPlayFrom: (index: number) => void;
  onGoAlbum: (albumId: string) => void;
  onGoArtist: (artistId: string) => void;
}

const TrackRow = memo(function TrackRow({
  trackId,
  trackIndex,
  trackIds,
  variant,
  gridColumns,
  selectedIds,
  selected,
  selectable,
  focused,
  guest,
  onSelectTrack,
  onFocusRow,
  onPlayFrom,
  onGoAlbum,
  onGoArtist,
}: TrackRowProps) {
  const track = useTrack(trackId);
  const album = useAlbum(track?.albumId ?? "");
  const currentTrackId = useCurrentTrackId();
  const playing = useIsPlaying();
  const rowLiked = useIsLiked("track", trackId);
  const title = track?.title ?? "Unknown track";
  const isCurrent = currentTrackId === trackId;
  const contextIds =
    selectedIds !== undefined && selectedIds.size > 0 && selectedIds.has(trackId)
      ? trackIds.filter((id) => selectedIds.has(id))
      : [trackId];

  if (track === undefined) {
    return <div className="h-12 border-b border-border/60" />;
  }

  const firstArtist = track.artistIds[0];
  const allLiked = contextIds.every((id) => (id === trackId ? rowLiked : store.isLiked("track", id)));

  function onDragStart(event: DragEvent<HTMLDivElement>) {
    writeTrackDrag(event.dataTransfer, contextIds);
  }

  function onRowClick(event: ReactMouseEvent<HTMLDivElement>) {
    if ((event.target as HTMLElement).closest("button, a") !== null) return;
    onSelectTrack?.(trackId, {
      shiftKey: event.shiftKey,
      ctrlKey: event.ctrlKey,
      metaKey: event.metaKey,
    });
    event.currentTarget.focus({ preventScroll: true });
  }

  function onRowDoubleClick(event: ReactMouseEvent<HTMLDivElement>) {
    if ((event.target as HTMLElement).closest("button, a") !== null) return;
    onPlayFrom(trackIndex);
  }

  return (
    <ContextMenu>
      <ContextMenuTrigger
        data-testid="track-row"
        data-track-id={trackId}
        data-track-index={trackIndex}
        data-current={isCurrent ? "" : undefined}
        data-selected={selected ? "" : undefined}
        tabIndex={focused ? 0 : -1}
        draggable
        onDragStart={onDragStart}
        onClick={onRowClick}
        onDoubleClick={onRowDoubleClick}
        onFocus={() => onFocusRow(trackIndex)}
        className={cn(
          "grid h-12 w-full cursor-default items-center gap-2 border-b border-border/60 px-3 text-sm outline-none transition-colors hover:bg-accent/40 data-[selected]:bg-accent/60 data-[current]:bg-accent/40 sm:px-4",
        )}
        style={{ gridTemplateColumns: gridColumns }}
      >
        {selectable && (
          <button
            type="button"
            data-testid="track-select"
            aria-label={selected ? `Deselect ${title}` : `Select ${title}`}
            aria-pressed={selected}
            onClick={(event) => {
              event.stopPropagation();
              onSelectTrack?.(trackId, {
                shiftKey: event.shiftKey,
                ctrlKey: event.ctrlKey,
                metaKey: event.metaKey,
              });
            }}
            className="inline-flex size-7 items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground"
          >
            <span
              aria-hidden="true"
              className={cn(
                "grid size-4 place-items-center rounded-[3px] border border-border",
                selected && "border-primary bg-primary text-primary-foreground",
              )}
            >
              {selected && <Check className="size-3" />}
            </span>
          </button>
        )}
        <button
          type="button"
          onClick={(event) => {
            event.stopPropagation();
            onPlayFrom(trackIndex);
          }}
          aria-label={`Play ${title}`}
          title="Play"
          className="group/play inline-flex h-8 w-7 items-center justify-center rounded-[var(--radius-sm)] text-xs text-muted-foreground tabular hover:bg-accent hover:text-foreground"
        >
          {isCurrent ? (
            <AudioLines
              className={cn("size-4 text-primary", playing && "animate-pulse")}
              aria-label={playing ? "Now playing" : "Current track"}
            />
          ) : (
            <>
              <span className="group-hover/play:hidden">{trackIndex + 1}</span>
              <Play className="hidden size-3.5 group-hover/play:block" />
            </>
          )}
        </button>
        <Cover artworkId={track.artworkId} alt={title} className="size-8" sizes="32px" />
        {variant === "table" ? (
          <>
            <span className="min-w-0 truncate text-sm font-medium" title={title}>
              {title}
            </span>
            <span className="min-w-0 truncate text-xs text-muted-foreground sm:text-sm">
              <ArtistNames ids={track.artistIds} />
            </span>
            <Link
              to="/albums/$id"
              params={{ id: track.albumId }}
              onClick={(event) => event.stopPropagation()}
              className="block min-w-0 truncate text-xs text-muted-foreground hover:text-foreground hover:underline sm:text-sm"
            >
              {album?.title ?? "Unknown album"}
            </Link>
          </>
        ) : (
          <div className="min-w-0">
            <p className="truncate text-sm font-medium" title={title}>
              {title}
            </p>
            <p className="truncate text-xs text-muted-foreground">
              <ArtistNames ids={track.artistIds} />
            </p>
          </div>
        )}
        <span className="text-right text-xs text-muted-foreground tabular">
          {formatDuration(track.durationMs)}
        </span>
        {variant === "table" && (
          <span className="truncate text-xs text-muted-foreground tabular">
            {formatAdded(track.addedAt)}
          </span>
        )}
        {!guest && <LikeButton kind="track" itemId={trackId} label={title} />}
        <Button
          variant="ghost"
          size="icon"
          data-testid="track-actions"
          aria-label={`Actions for ${title}`}
          title="Actions"
          className="text-muted-foreground"
          onClick={(event) => {
            event.stopPropagation();
            showContextMenuAt(event.currentTarget);
          }}
        >
          <Ellipsis className="size-4" />
        </Button>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem onClick={() => onPlayFrom(trackIndex)}>
          <Play className="size-4" />
          Play
        </ContextMenuItem>
        <ContextMenuItem onClick={() => playNextIds(contextIds)}>
          <ListPlus className="size-4" />
          Play next
        </ContextMenuItem>
        <ContextMenuItem onClick={() => queueIds(contextIds)}>
          <ListEnd className="size-4" />
          Add to queue
        </ContextMenuItem>
        {!guest && <AddToPlaylistMenuItems trackIds={contextIds} />}
        <ContextMenuSeparator />
        {!guest && (
          <ContextMenuItem onClick={() => toggleLikeIds("track", contextIds)}>
            <Heart className="size-4" />
            {allLiked ? "Unlike" : "Like"}
          </ContextMenuItem>
        )}
        <ContextMenuItem onClick={() => onGoAlbum(track.albumId)}>
          <Disc3 className="size-4" />
          Go to album
        </ContextMenuItem>
        {firstArtist !== undefined && (
          <ContextMenuItem onClick={() => onGoArtist(firstArtist)}>
            <UserRound className="size-4" />
            Go to artist
          </ContextMenuItem>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
});

export function TrackList({
  trackIds,
  contextLabel,
  variant = "compact",
  discHeaders = false,
  selectedIds,
  onSelectTrack,
  sort,
  sortDir = "asc",
  onSortChange,
  className,
  testId,
}: TrackListProps) {
  const router = useRouter();
  const role = useSession((state) => state.user?.role);
  const guest = role === "guest";
  const storeVersion = useStoreVersion();
  const parentRef = useRef<HTMLDivElement | null>(null);
  const [focusedIndex, setFocusedIndex] = useState(0);
  const focusedIndexRef = useRef(0);

  const rows = useMemo<DisplayRow[]>(() => {
    void storeVersion;
    if (!discHeaders) {
      return trackIds.map((id, index) => ({ type: "track", id, trackIndex: index }));
    }
    const discs = new Set<number>();
    for (const id of trackIds) {
      const track = store.getTrack(id);
      if (track !== undefined) discs.add(track.discNo);
    }
    if (discs.size <= 1) {
      return trackIds.map((id, index) => ({ type: "track", id, trackIndex: index }));
    }
    const result: DisplayRow[] = [];
    let lastDisc: number | null = null;
    trackIds.forEach((id, index) => {
      const track = store.getTrack(id);
      const discNo = track?.discNo ?? 1;
      if (discNo !== lastDisc) {
        result.push({ type: "disc", discNo });
        lastDisc = discNo;
      }
      result.push({ type: "track", id, trackIndex: index });
    });
    return result;
  }, [trackIds, discHeaders, storeVersion]);

  const displayIndexByTrack = useMemo(() => {
    const map = new Map<number, number>();
    rows.forEach((row, index) => {
      if (row.type === "track") map.set(row.trackIndex, index);
    });
    return map;
  }, [rows]);
  const displayIndexRef = useRef(displayIndexByTrack);
  displayIndexRef.current = displayIndexByTrack;

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: (index) => (rows[index]?.type === "disc" ? TRACK_HEADER_HEIGHT : TRACK_ROW_HEIGHT),
    getItemKey: (index) => {
      const row = rows[index];
      if (row === undefined) return index;
      return row.type === "disc" ? `disc-${row.discNo}` : row.id;
    },
    overscan: 8,
  });
  const virtualizerRef = useRef(virtualizer);
  virtualizerRef.current = virtualizer;

  useEffect(() => activateScope("list"), []);

  useEffect(() => {
    virtualizer.measure();
  }, [rows, virtualizer]);

  useEffect(() => {
    const max = Math.max(0, trackIds.length - 1);
    const clamped = Math.min(Math.max(focusedIndexRef.current, 0), max);
    focusedIndexRef.current = clamped;
    setFocusedIndex(clamped);
  }, [trackIds]);

  const markFocused = useCallback((index: number) => {
    focusedIndexRef.current = index;
    setFocusedIndex(index);
  }, []);

  const focusTrack = useCallback(
    (index: number) => {
      markFocused(index);
      const displayIndex = displayIndexRef.current.get(index);
      if (displayIndex !== undefined) {
        virtualizerRef.current.scrollToIndex(displayIndex, { align: "auto" });
      }
      requestAnimationFrame(() => {
        const element = parentRef.current?.querySelector<HTMLElement>(
          `[data-track-index="${index}"]`,
        );
        element?.focus({ preventScroll: true });
      });
    },
    [markFocused],
  );

  const latestRef = useRef({
    trackIds,
    selectedIds,
    contextLabel,
    guest,
    router,
    focusTrack,
  });
  latestRef.current = { trackIds, selectedIds, contextLabel, guest, router, focusTrack };

  const playFrom = useCallback((index: number) => {
    const current = latestRef.current;
    playTrackIds(current.trackIds, index, current.contextLabel);
  }, []);

  const goAlbum = useCallback((albumId: string) => {
    latestRef.current.router.history.push(`/albums/${albumId}`);
  }, []);

  const goArtist = useCallback((artistId: string) => {
    latestRef.current.router.history.push(`/artists/${artistId}`);
  }, []);

  useEffect(() => {
    const controller: ListController = {
      move: (delta) => {
        const current = latestRef.current;
        if (current.trackIds.length === 0) return;
        const next = Math.min(
          current.trackIds.length - 1,
          Math.max(0, focusedIndexRef.current + delta),
        );
        current.focusTrack(next);
      },
      run: (command: ListCommand) => {
        const current = latestRef.current;
        const ids = current.trackIds;
        const selected = current.selectedIds;
        const index = Math.min(Math.max(focusedIndexRef.current, 0), Math.max(0, ids.length - 1));
        const focusedId = ids[index];
        const targetIds =
          selected !== undefined && selected.size > 0
            ? ids.filter((id) => selected.has(id))
            : focusedId === undefined
              ? []
              : [focusedId];
        const focusedTrack = focusedId === undefined ? undefined : store.getTrack(focusedId);
        switch (command) {
          case "play":
            if (ids.length === 0) return;
            if (selected !== undefined && selected.size > 0) {
              playTrackIds(targetIds, 0, current.contextLabel);
            } else {
              playTrackIds(ids, index, current.contextLabel);
            }
            return;
          case "play-next":
            playNextIds(targetIds);
            return;
          case "add-queue":
            queueIds(targetIds);
            return;
          case "like":
            if (!current.guest) toggleLikeIds("track", targetIds);
            return;
          case "go-album":
            if (focusedTrack !== undefined) {
              current.router.history.push(`/albums/${focusedTrack.albumId}`);
            }
            return;
          case "go-artist": {
            const artistId = focusedTrack?.artistIds[0];
            if (artistId !== undefined) current.router.history.push(`/artists/${artistId}`);
            return;
          }
        }
      },
      openMenu: () => {
        const container = parentRef.current;
        const row = container?.querySelector<HTMLElement>(
          `[data-track-index="${focusedIndexRef.current}"]`,
        );
        const target =
          row?.querySelector<HTMLElement>('[data-testid="track-actions"]') ?? row;
        if (target !== undefined && target !== null) showContextMenuAt(target);
      },
    };
    return setActiveList(controller);
  }, []);

  const selectable = selectedIds !== undefined && onSelectTrack !== undefined;
  const table = variant === "table";
  const gridColumns = [
    selectable ? "32px" : null,
    "28px",
    "36px",
    table ? "minmax(0,1.5fr)" : "minmax(0,1fr)",
    table ? "minmax(0,1fr)" : null,
    table ? "minmax(0,1fr)" : null,
    "52px",
    table ? "96px" : null,
    !guest ? "32px" : null,
    "32px",
  ]
    .filter((value): value is string => value !== null)
    .join(" ");
  const sortable = table && onSortChange !== undefined && sort !== undefined;

  return (
    <div className={cn("flex min-h-0 flex-col", className)}>
      {sortable && (
        <div
          data-testid="track-table-header"
          role="row"
          className="grid h-8 shrink-0 items-center gap-2 border-b border-border bg-background px-3 text-xs font-medium text-muted-foreground sm:px-4"
          style={{ gridTemplateColumns: gridColumns }}
        >
          {selectable && <span aria-hidden="true" />}
          <span aria-hidden="true" />
          <span aria-hidden="true" />
          <SortHeader
            label="Title"
            column="title"
            sort={sort}
            sortDir={sortDir}
            onSortChange={onSortChange}
          />
          <SortHeader
            label="Artist"
            column="artist"
            sort={sort}
            sortDir={sortDir}
            onSortChange={onSortChange}
          />
          <SortHeader
            label="Album"
            column="album"
            sort={sort}
            sortDir={sortDir}
            onSortChange={onSortChange}
          />
          <SortHeader
            label="Duration"
            column="duration"
            sort={sort}
            sortDir={sortDir}
            onSortChange={onSortChange}
            align="right"
          />
          <SortHeader
            label="Added"
            column="added"
            sort={sort}
            sortDir={sortDir}
            onSortChange={onSortChange}
          />
          {!guest && <span aria-hidden="true" />}
          <span aria-hidden="true" />
        </div>
      )}
      <div
        ref={parentRef}
        data-testid={testId ?? "track-list"}
        role="rowgroup"
        className="min-h-0 flex-1 overflow-auto"
      >
        {rows.length === 0 ? (
          <div className="p-6 text-sm text-muted-foreground">No tracks.</div>
        ) : (
          <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
            {virtualizer.getVirtualItems().map((virtualRow) => {
              const row = rows[virtualRow.index];
              if (row === undefined) return null;
              return (
                <div
                  key={virtualRow.key}
                  className="absolute top-0 left-0 w-full"
                  style={{
                    height: virtualRow.size,
                    transform: `translateY(${virtualRow.start}px)`,
                  }}
                >
                  {row.type === "disc" ? (
                    <div
                      data-testid="disc-header"
                      className="flex h-8 items-center border-b border-border bg-muted/40 px-3 text-xs font-medium tracking-wide text-muted-foreground uppercase sm:px-4"
                    >
                      Disc {row.discNo}
                    </div>
                  ) : (
                    <TrackRow
                      trackId={row.id}
                      trackIndex={row.trackIndex}
                      trackIds={trackIds}
                      variant={variant}
                      gridColumns={gridColumns}
                      selectedIds={selectedIds}
                      selected={selectedIds?.has(row.id) ?? false}
                      selectable={selectable}
                      focused={focusedIndex === row.trackIndex}
                      guest={guest}
                      onSelectTrack={onSelectTrack}
                      onFocusRow={markFocused}
                      onPlayFrom={playFrom}
                      onGoAlbum={goAlbum}
                      onGoArtist={goArtist}
                    />
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
