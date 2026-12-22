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
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type RefObject,
} from "react";
import { useSession } from "../../data/session";
import { store, useAlbum, useLiked, useTrack } from "../../data/store";
import { activateScope } from "../../shell/registry";
import { cssPx } from "../../shell/media";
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
import { useCurrentTrackId, useEntityVersion, useIsPlaying } from "./hooks";
import { setActiveList, type ListCommand, type ListController } from "./list-control";
import type { SortDir, TrackSort } from "../../data/sort";
import type { SelectionMods } from "./logic";
import { useScrollRestore } from "./use-scroll-restore";

// Read once: the coarse token is fixed for the session, HTML5 drag is mouse-only.
const FINE_POINTER =
  typeof window !== "undefined" && window.matchMedia("(pointer: fine)").matches;

export const TRACK_ROW_HEIGHT = cssPx("--row-h", 48);
export const TRACK_HEADER_HEIGHT = 32;
const NARROW_WIDTH = 640;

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
  scrollElement?: RefObject<HTMLElement | null>;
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
          "flex h-(--control-h) w-full cursor-pointer items-center gap-1 rounded-[var(--radius-sm)] px-1 text-xs font-medium text-muted-foreground hover:bg-accent hover:text-foreground",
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
  variant: "compact" | "table";
  narrow: boolean;
  gridColumns: string;
  selected: boolean;
  selectable: boolean;
  focused: boolean;
  guest: boolean;
  isCurrent: boolean;
  playing: boolean;
  liked: boolean;
  onSelectTrack?: (trackId: string, mods: SelectionMods) => void;
  onFocusRow: (index: number) => void;
  onPlayFrom: (index: number) => void;
  onDragRow: (trackId: string, transfer: DataTransfer) => void;
}

const TrackRow = memo(function TrackRow({
  trackId,
  trackIndex,
  variant,
  narrow,
  gridColumns,
  selected,
  selectable,
  focused,
  guest,
  isCurrent,
  playing,
  liked,
  onSelectTrack,
  onFocusRow,
  onPlayFrom,
  onDragRow,
}: TrackRowProps) {
  const track = useTrack(trackId);
  const album = useAlbum(track?.albumId ?? "");
  const title = track?.title ?? "Unknown track";

  if (track === undefined) {
    return <div className="h-(--row-h) border-b border-border/60" />;
  }

  function onDragStart(event: DragEvent<HTMLDivElement>) {
    onDragRow(trackId, event.dataTransfer);
  }

  function onRowClick(event: ReactMouseEvent<HTMLDivElement>) {
    if ((event.target as HTMLElement).closest("button, a") !== null) return;
    if (event.ctrlKey || event.metaKey || event.shiftKey) {
      onSelectTrack?.(trackId, {
        shiftKey: event.shiftKey,
        ctrlKey: event.ctrlKey,
        metaKey: event.metaKey,
      });
    } else {
      onPlayFrom(trackIndex);
    }
    event.currentTarget.focus({ preventScroll: true });
  }

  function onRowKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    if (event.key !== " " || event.target !== event.currentTarget) return;
    if (!selectable) return;
    event.preventDefault();
    onSelectTrack?.(trackId, { shiftKey: false, ctrlKey: true, metaKey: false });
  }

  return (
    <div
      data-testid="track-row"
      data-track-id={trackId}
      data-track-index={trackIndex}
      data-current={isCurrent ? "" : undefined}
      data-selected={selected ? "" : undefined}
      data-liked={liked ? "" : undefined}
      tabIndex={focused ? 0 : -1}
      draggable={FINE_POINTER}
      onDragStart={onDragStart}
      onClick={onRowClick}
      onKeyDown={onRowKeyDown}
      onFocus={() => onFocusRow(trackIndex)}
      className="group/row grid h-(--row-h) w-full cursor-default touch-manipulation items-center gap-2 border-b border-border/60 px-3 text-sm outline-none select-none hover:bg-accent/40 data-[selected]:bg-accent/60 data-[current]:bg-accent/40 sm:px-4"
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
          className="inline-flex size-(--control-h) items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground"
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
        className="inline-flex size-(--control-h) items-center justify-center rounded-[var(--radius-sm)] text-xs text-muted-foreground tabular hover:bg-accent hover:text-foreground"
      >
        {isCurrent ? (
          <AudioLines
            className={cn("size-4 text-primary", playing && "animate-pulse")}
            aria-label={playing ? "Now playing" : "Current track"}
          />
        ) : (
          <>
            <span className="group-hover/row:hidden">{trackIndex + 1}</span>
            <Play className="hidden size-3.5 group-hover/row:block" />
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
          {!narrow && (
            <Link
              to="/albums/$id"
              params={{ id: track.albumId }}
              onClick={(event) => event.stopPropagation()}
              className="block min-w-0 truncate text-xs text-muted-foreground hover:text-foreground hover:underline sm:text-sm"
            >
              {album?.title ?? "Unknown album"}
            </Link>
          )}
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
      {variant === "table" && !narrow && (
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
    </div>
  );
});

function contextIdsFor(
  { trackIds, selectedIds }: { trackIds: readonly string[]; selectedIds?: ReadonlySet<string> },
  trackId: string,
): string[] {
  if (selectedIds === undefined || !selectedIds.has(trackId)) return [trackId];
  return trackIds.filter((id) => selectedIds.has(id));
}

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
  scrollElement,
}: TrackListProps) {
  const router = useRouter();
  const role = useSession((state) => state.user?.role);
  const guest = role === "guest";
  const tracksVersion = useEntityVersion("tracks");
  const currentTrackId = useCurrentTrackId();
  const playing = useIsPlaying();
  const likedIds = useLiked("track");
  const likedSet = useMemo(() => new Set(likedIds), [likedIds]);
  const parentRef = useRef<HTMLDivElement | null>(null);
  const wrapperRef = useRef<HTMLDivElement | null>(null);
  const rowsRef = useRef<HTMLDivElement | null>(null);
  const [focusedIndex, setFocusedIndex] = useState(0);
  const focusedIndexRef = useRef(0);
  const [narrow, setNarrow] = useState(false);
  const [scrollMargin, setScrollMargin] = useState(0);
  const [menu, setMenu] = useState<{ trackId: string; index: number } | null>(null);

  const discVersion = discHeaders ? tracksVersion : 0;
  const rows = useMemo<DisplayRow[]>(() => {
    void discVersion;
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
  }, [trackIds, discHeaders, discVersion]);

  const displayIndexByTrack = useMemo(() => {
    const map = new Map<number, number>();
    rows.forEach((row, index) => {
      if (row.type === "track") map.set(row.trackIndex, index);
    });
    return map;
  }, [rows]);
  const displayIndexRef = useRef(displayIndexByTrack);
  displayIndexRef.current = displayIndexByTrack;

  const external = scrollElement !== undefined;
  const hasRows = rows.length > 0;
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollElement?.current ?? parentRef.current,
    estimateSize: (index) => (rows[index]?.type === "disc" ? TRACK_HEADER_HEIGHT : TRACK_ROW_HEIGHT),
    getItemKey: (index) => {
      const row = rows[index];
      if (row === undefined) return index;
      return row.type === "disc" ? `disc-${row.discNo}` : row.id;
    },
    overscan: 12,
    useFlushSync: false,
    scrollMargin: external ? scrollMargin : 0,
  });
  const virtualizerRef = useRef(virtualizer);
  virtualizerRef.current = virtualizer;
  useScrollRestore(testId ?? "track-list", scrollElement ?? parentRef, virtualizer);

  useLayoutEffect(() => {
    const element = wrapperRef.current;
    if (element === null) return;
    const update = () => setNarrow(element.clientWidth < NARROW_WIDTH);
    update();
    const observer = new ResizeObserver(update);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  useLayoutEffect(() => {
    const listElement = rowsRef.current;
    const scroller = scrollElement?.current;
    const content = scroller?.firstElementChild;
    if (listElement === null || scroller === null || scroller === undefined || !content) return;
    const update = () => {
      const margin =
        listElement.getBoundingClientRect().top -
        scroller.getBoundingClientRect().top +
        scroller.scrollTop;
      setScrollMargin((previous) => (Math.abs(previous - margin) > 0.5 ? margin : previous));
    };
    update();
    const observer = new ResizeObserver(update);
    observer.observe(content);
    return () => observer.disconnect();
  }, [scrollElement, hasRows]);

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
        const element = (rowsRef.current ?? parentRef.current)?.querySelector<HTMLElement>(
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

  const dragRow = useCallback((trackId: string, transfer: DataTransfer) => {
    writeTrackDrag(transfer, contextIdsFor(latestRef.current, trackId));
  }, []);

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
        const container = rowsRef.current ?? parentRef.current;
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
  const showAlbumColumn = table && !narrow;
  const showAddedColumn = table && !narrow;
  const gridColumns = [
    selectable ? "var(--control-h)" : null,
    "var(--control-h)",
    "36px",
    table ? "minmax(0,1.5fr)" : "minmax(0,1fr)",
    table ? "minmax(0,1fr)" : null,
    showAlbumColumn ? "minmax(0,1fr)" : null,
    "52px",
    showAddedColumn ? "96px" : null,
    !guest ? "var(--control-h)" : null,
    "var(--control-h)",
  ]
    .filter((value): value is string => value !== null)
    .join(" ");
  const sortable = table && onSortChange !== undefined && sort !== undefined;

  function onListContextMenu(event: ReactMouseEvent) {
    const rowElement = (event.target as HTMLElement).closest<HTMLElement>("[data-track-id]");
    const trackId = rowElement?.dataset.trackId;
    if (trackId === undefined) {
      event.preventDefault();
      return;
    }
    const indexAttr = Number(rowElement?.dataset.trackIndex);
    setMenu({
      trackId,
      index: Number.isFinite(indexAttr) ? indexAttr : trackIds.indexOf(trackId),
    });
  }

  const menuTrack = menu === null ? undefined : store.getTrack(menu.trackId);
  const menuContextIds = menu === null ? [] : contextIdsFor({ trackIds, selectedIds }, menu.trackId);
  const menuAllLiked =
    menuContextIds.length > 0 &&
    menuContextIds.every((id) => (id === menu?.trackId ? likedSet.has(id) : store.isLiked("track", id)));

  const rowsElement = (
    <div
      ref={rowsRef}
      style={{ height: virtualizer.getTotalSize(), position: "relative" }}
    >
      {virtualizer.getVirtualItems().map((virtualRow) => {
        const row = rows[virtualRow.index];
        if (row === undefined) return null;
        return (
          <div
            key={virtualRow.key}
            className="absolute top-0 left-0 w-full"
            style={{
              height: virtualRow.size,
              transform: `translateY(${virtualRow.start - (external ? scrollMargin : 0)}px)`,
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
                variant={variant}
                narrow={narrow}
                gridColumns={gridColumns}
                selected={selectedIds?.has(row.id) ?? false}
                selectable={selectable}
                focused={focusedIndex === row.trackIndex}
                guest={guest}
                isCurrent={currentTrackId === row.id}
                playing={playing && currentTrackId === row.id}
                liked={likedSet.has(row.id)}
                onSelectTrack={onSelectTrack}
                onFocusRow={markFocused}
                onPlayFrom={playFrom}
                onDragRow={dragRow}
              />
            )}
          </div>
        );
      })}
    </div>
  );

  return (
    <ContextMenu>
      <ContextMenuTrigger
        className={cn("flex min-h-0 flex-col", className)}
        onContextMenu={onListContextMenu}
      >
        <div
          ref={wrapperRef}
          data-testid={external ? (testId ?? "track-list") : undefined}
          className="flex min-h-0 flex-1 flex-col"
        >
          {sortable && (
            <div
              data-testid="track-table-header"
              role="row"
              className="grid h-(--control-h) shrink-0 items-center gap-2 border-b border-border bg-background px-3 text-xs font-medium text-muted-foreground sm:px-4"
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
              {showAlbumColumn && (
                <SortHeader
                  label="Album"
                  column="album"
                  sort={sort}
                  sortDir={sortDir}
                  onSortChange={onSortChange}
                />
              )}
              <SortHeader
                label="Duration"
                column="duration"
                sort={sort}
                sortDir={sortDir}
                onSortChange={onSortChange}
                align="right"
              />
              {showAddedColumn && (
                <SortHeader
                  label="Added"
                  column="added"
                  sort={sort}
                  sortDir={sortDir}
                  onSortChange={onSortChange}
                />
              )}
              {!guest && <span aria-hidden="true" />}
              <span aria-hidden="true" />
            </div>
          )}
          {external ? (
            rows.length === 0 ? (
              <div className="p-6 text-sm text-muted-foreground">No tracks.</div>
            ) : (
              rowsElement
            )
          ) : (
            <div
              ref={parentRef}
              data-testid={testId ?? "track-list"}
              role="rowgroup"
              className="min-h-0 flex-1 overflow-auto overscroll-contain"
            >
              {rows.length === 0 ? (
                <div className="p-6 text-sm text-muted-foreground">No tracks.</div>
              ) : (
                rowsElement
              )}
            </div>
          )}
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        {menu !== null && menuTrack !== undefined && (
          <>
            <ContextMenuItem onClick={() => playFrom(menu.index)}>
              <Play className="size-4" />
              Play
            </ContextMenuItem>
            <ContextMenuItem onClick={() => playNextIds(menuContextIds)}>
              <ListPlus className="size-4" />
              Play next
            </ContextMenuItem>
            <ContextMenuItem onClick={() => queueIds(menuContextIds)}>
              <ListEnd className="size-4" />
              Add to queue
            </ContextMenuItem>
            {!guest && <AddToPlaylistMenuItems trackIds={menuContextIds} />}
            <ContextMenuSeparator />
            {!guest && (
              <ContextMenuItem onClick={() => toggleLikeIds("track", menuContextIds)}>
                <Heart className="size-4" />
                {menuAllLiked ? "Unlike" : "Like"}
              </ContextMenuItem>
            )}
            <ContextMenuItem onClick={() => goAlbum(menuTrack.albumId)}>
              <Disc3 className="size-4" />
              Go to album
            </ContextMenuItem>
            {menuTrack.artistIds[0] !== undefined && (
              <ContextMenuItem onClick={() => goArtist(menuTrack.artistIds[0]!)}>
                <UserRound className="size-4" />
                Go to artist
              </ContextMenuItem>
            )}
          </>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
}
