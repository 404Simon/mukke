import { useRouter } from "@tanstack/react-router";
import { ArrowDown, ArrowUp, Check, CircleCheck } from "lucide-react";
import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";
import { Link } from "@tanstack/react-router";
import { useSession } from "../../data/session";
import type { SortDir, TrackSort } from "../../data/sort";
import { store, useAlbum, useTrack } from "../../data/store";
import { useRowHeight } from "../../shell/media";
import { activateScope } from "../../shell/registry";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { usePageVirtualizer, useRemeasure } from "../../ui/page";
import { cn } from "../../ui/utils";
import { writeTrackDrag } from "../playlists";
import { playNextIds, playTrackIds, queueIds, toggleLikeIds } from "./actions";
import { showContextMenuAt } from "./context-menu";
import { useEntityVersion } from "./hooks";
import { setActiveList, type ListCommand, type ListController } from "./list-control";
import type { SelectionMods } from "./logic";
import { isRowControl, TrackLine } from "./TrackLine";
import { TrackMenuItems } from "./TrackMenuItems";

// HTML5 drag is mouse-only, and the pointer type is fixed for the session.
const FINE_POINTER =
  typeof window !== "undefined" && window.matchMedia("(pointer: fine)").matches;

const DISC_HEADER_HEIGHT = 52;
const TOGGLE: SelectionMods = { shiftKey: false, ctrlKey: true, metaKey: false };

type DisplayRow =
  | { type: "disc"; discNo: number }
  | { type: "track"; id: string; trackIndex: number };

export interface TrackListProps {
  trackIds: readonly string[];
  contextLabel: string;
  variant?: "tracks" | "album";
  selectedIds?: ReadonlySet<string>;
  onSelectTrack?: (trackId: string, mods: SelectionMods) => void;
  sort?: TrackSort;
  sortDir?: SortDir;
  onSortChange?: (sort: TrackSort) => void;
  testId?: string;
  rowTestId?: string;
}

function formatAdded(ms: number): string {
  return new Date(ms).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

export function SelectBox({
  selected,
  title,
  visible,
  testId,
  onClick,
}: {
  selected: boolean;
  title: string;
  visible: boolean;
  testId: string;
  onClick: (event: ReactMouseEvent) => void;
}) {
  return (
    <button
      type="button"
      data-testid={testId}
      aria-label={selected ? `Deselect ${title}` : `Select ${title}`}
      aria-pressed={selected}
      onClick={(event) => {
        event.stopPropagation();
        onClick(event);
      }}
      className={cn(
        "relative -mx-1 grid size-6 shrink-0 cursor-pointer place-items-center after:absolute after:-inset-2",
        !visible &&
          "opacity-0 group-hover/row:opacity-100 focus-visible:opacity-100 [@media(pointer:coarse)]:hidden",
      )}
    >
      <span
        aria-hidden="true"
        className={cn(
          "grid size-5 place-items-center rounded-full border-2 border-muted-foreground",
          selected && "border-primary bg-primary text-primary-foreground",
        )}
      >
        {selected && <Check className="size-3.5" strokeWidth={3} />}
      </span>
    </button>
  );
}

function SortHeader({
  label,
  column,
  sort,
  sortDir,
  onSortChange,
}: {
  label: string;
  column: TrackSort;
  sort: TrackSort;
  sortDir: SortDir;
  onSortChange: (sort: TrackSort) => void;
}) {
  const active = sort === column;
  const Icon = sortDir === "asc" ? ArrowUp : ArrowDown;
  return (
    <span
      role="columnheader"
      aria-sort={active ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
    >
      <button
        type="button"
        onClick={() => onSortChange(column)}
        aria-label={`Sort by ${label.toLowerCase()}`}
        className={cn(
          "flex h-8 cursor-pointer items-center gap-1 hover:text-foreground",
          active && "text-foreground",
        )}
      >
        {label}
        {active && <Icon className="size-3.5" />}
      </button>
    </span>
  );
}

function AlbumColumns({ trackId }: { trackId: string }) {
  const track = useTrack(trackId);
  const album = useAlbum(track?.albumId ?? "");
  if (track === undefined) return null;
  return (
    <>
      <span className="hidden min-w-0 flex-[2] truncate text-sm text-muted-foreground @3xl:block">
        <Link
          to="/albums/$id"
          params={{ id: track.albumId }}
          className="hover:text-foreground hover:underline"
        >
          {album?.title ?? "Unknown album"}
        </Link>
      </span>
      <span className="hidden w-28 shrink-0 text-sm text-muted-foreground tabular @5xl:block">
        {formatAdded(track.addedAt)}
      </span>
    </>
  );
}

interface TrackRowProps {
  trackId: string;
  trackIndex: number;
  number?: number;
  selected: boolean;
  selecting: boolean;
  selectable: boolean;
  focused: boolean;
  testId: string;
  onSelectTrack?: (trackId: string, mods: SelectionMods) => void;
  onFocusRow: (index: number) => void;
  onPlayFrom: (index: number) => void;
  onDragRow: (trackId: string, transfer: DataTransfer) => void;
}

const TrackRow = memo(function TrackRow({
  trackId,
  trackIndex,
  number,
  selected,
  selecting,
  selectable,
  focused,
  testId,
  onSelectTrack,
  onFocusRow,
  onPlayFrom,
  onDragRow,
}: TrackRowProps) {
  const title = useTrack(trackId)?.title ?? "Unknown track";

  function onClick(event: ReactMouseEvent<HTMLDivElement>) {
    if (isRowControl(event.target)) return;
    if (event.ctrlKey || event.metaKey || event.shiftKey) onSelectTrack?.(trackId, event);
    else if (selecting && !FINE_POINTER) onSelectTrack?.(trackId, TOGGLE);
    else onPlayFrom(trackIndex);
    event.currentTarget.focus({ preventScroll: true });
  }

  function onKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    if (event.key !== " " || event.target !== event.currentTarget || !selectable) return;
    event.preventDefault();
    onSelectTrack?.(trackId, TOGGLE);
  }

  return (
    <TrackLine
      trackId={trackId}
      number={number}
      data-testid={testId}
      data-track-index={trackIndex}
      data-selected={selected ? "" : undefined}
      tabIndex={focused ? 0 : -1}
      draggable={FINE_POINTER}
      onDragStart={(event: DragEvent) => onDragRow(trackId, event.dataTransfer)}
      onClick={onClick}
      onKeyDown={onKeyDown}
      onFocus={() => onFocusRow(trackIndex)}
      onPlay={() => onPlayFrom(trackIndex)}
      columns={number === undefined ? <AlbumColumns trackId={trackId} /> : undefined}
      tools={
        selectable && (
          <SelectBox
            testId="track-select"
            title={title}
            selected={selected}
            visible={selecting}
            onClick={(event) =>
              onSelectTrack?.(trackId, event.shiftKey ? event : TOGGLE)
            }
          />
        )
      }
    />
  );
});

function contextIdsFor(
  { trackIds, selectedIds }: { trackIds: readonly string[]; selectedIds?: ReadonlySet<string> },
  trackId: string,
): string[] {
  if (selectedIds === undefined || !selectedIds.has(trackId)) return [trackId];
  return trackIds.filter((id) => selectedIds.has(id));
}

function displayRows(trackIds: readonly string[], discHeaders: boolean): DisplayRow[] {
  const discOf = (id: string) => store.getTrack(id)?.discNo ?? 1;
  const showDiscs = discHeaders && new Set(trackIds.map(discOf)).size > 1;
  return trackIds.flatMap((id, trackIndex): DisplayRow[] => {
    const row = { type: "track", id, trackIndex } as const;
    const previous = trackIds[trackIndex - 1];
    const discNo = discOf(id);
    const startsDisc = showDiscs && (previous === undefined || discOf(previous) !== discNo);
    return startsDisc ? [{ type: "disc", discNo }, row] : [row];
  });
}

export function TrackList({
  trackIds,
  contextLabel,
  variant = "tracks",
  selectedIds,
  onSelectTrack,
  sort,
  sortDir = "asc",
  onSortChange,
  testId = "track-list",
  rowTestId = "track-row",
}: TrackListProps) {
  const router = useRouter();
  const guest = useSession((state) => state.user?.role === "guest");
  const album = variant === "album";
  const discVersion = useEntityVersion("tracks");
  const rowHeight = useRowHeight();
  const [focusedIndex, setFocusedIndex] = useState(0);
  const focusedIndexRef = useRef(0);
  const [menu, setMenu] = useState<{ trackId: string; index: number } | null>(null);

  const rows = useMemo(() => {
    void discVersion;
    return displayRows(trackIds, album);
  }, [trackIds, album, discVersion]);
  const rowsRef = useRef(rows);
  rowsRef.current = rows;

  const { containerRef, virtualizer, scrollMargin } = usePageVirtualizer({
    count: rows.length,
    estimateSize: (index) => (rows[index]?.type === "disc" ? DISC_HEADER_HEIGHT : rowHeight),
    getItemKey: (index) => {
      const row = rows[index];
      if (row === undefined) return index;
      return row.type === "disc" ? `disc-${row.discNo}` : row.id;
    },
  });
  useRemeasure(virtualizer, rows, rowHeight);

  useEffect(() => activateScope("list"), []);

  useEffect(() => {
    const clamped = Math.min(focusedIndexRef.current, Math.max(0, trackIds.length - 1));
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
      const displayIndex = rowsRef.current.findIndex(
        (row) => row.type === "track" && row.trackIndex === index,
      );
      if (displayIndex >= 0) virtualizer.scrollToIndex(displayIndex, { align: "auto" });
      requestAnimationFrame(() => {
        containerRef.current
          ?.querySelector<HTMLElement>(`[data-track-index="${index}"]`)
          ?.focus({ preventScroll: true });
      });
    },
    [markFocused, virtualizer, containerRef],
  );

  const latestRef = useRef({ trackIds, selectedIds, contextLabel, guest, router, focusTrack });
  latestRef.current = { trackIds, selectedIds, contextLabel, guest, router, focusTrack };

  const dragRow = useCallback((trackId: string, transfer: DataTransfer) => {
    writeTrackDrag(transfer, contextIdsFor(latestRef.current, trackId));
  }, []);

  const playFrom = useCallback((index: number) => {
    const current = latestRef.current;
    playTrackIds(current.trackIds, index, current.contextLabel);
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
        const row = containerRef.current?.querySelector<HTMLElement>(
          `[data-track-index="${focusedIndexRef.current}"]`,
        );
        const target =
          row?.querySelector<HTMLElement>('[data-testid="track-actions"]') ?? row;
        if (target !== undefined && target !== null) showContextMenuAt(target);
      },
    };
    return setActiveList(controller);
  }, [containerRef]);

  const selectable = selectedIds !== undefined && onSelectTrack !== undefined;
  const selecting = selectable && selectedIds.size > 0;
  const menuIds = menu === null ? [] : contextIdsFor({ trackIds, selectedIds }, menu.trackId);

  function onContextMenu(event: ReactMouseEvent) {
    const row = (event.target as HTMLElement).closest<HTMLElement>("[data-track-id]");
    const trackId = row?.dataset.trackId;
    if (trackId === undefined) {
      event.preventDefault();
      return;
    }
    setMenu({ trackId, index: Number(row?.dataset.trackIndex) });
  }

  return (
    <ContextMenu>
      <ContextMenuTrigger className="block" onContextMenu={onContextMenu}>
        {sort !== undefined && onSortChange !== undefined && (
          <div
            data-testid="track-table-header"
            role="row"
            className="mx-2 hidden items-center gap-3 px-2 pb-1 text-sm font-medium text-muted-foreground @2xl:mx-4 @2xl:flex @2xl:px-3"
          >
            <span className="w-[calc(var(--row-h)-0.875rem)] shrink-0" />
            <span className="flex min-w-0 flex-[3] gap-4">
              {(["title", "artist"] as const).map((column) => (
                <SortHeader
                  key={column}
                  label={column === "title" ? "Title" : "Artist"}
                  {...{ column, sort, sortDir, onSortChange }}
                />
              ))}
            </span>
            <span className="hidden min-w-0 flex-[2] @3xl:block">
              <SortHeader label="Album" column="album" {...{ sort, sortDir, onSortChange }} />
            </span>
            <span className="hidden w-28 shrink-0 @5xl:block">
              <SortHeader label="Added" column="added" {...{ sort, sortDir, onSortChange }} />
            </span>
            {selectable && <span className="w-4 shrink-0" />}
            {!guest && <span className="w-(--control-h) shrink-0" />}
            <span className="flex w-11 shrink-0 justify-end">
              <SortHeader label="Duration" column="duration" {...{ sort, sortDir, onSortChange }} />
            </span>
            <span className="-mr-1.5 w-(--control-h) shrink-0" />
          </div>
        )}
        <div
          ref={containerRef}
          data-testid={testId}
          className="relative"
          style={{ height: virtualizer.getTotalSize() }}
        >
          {virtualizer.getVirtualItems().map((virtualRow) => {
            const row = rows[virtualRow.index];
            if (row === undefined) return null;
            return (
              <div
                key={virtualRow.key}
                className="absolute inset-x-0 top-0"
                style={{
                  height: virtualRow.size,
                  transform: `translateY(${virtualRow.start - scrollMargin}px)`,
                }}
              >
                {row.type === "disc" ? (
                  <h2
                    data-testid="disc-header"
                    className="poster flex h-full items-end px-5 pb-2 text-2xl text-tint @2xl:px-8"
                  >
                    Disc {row.discNo}
                  </h2>
                ) : (
                  <TrackRow
                    trackId={row.id}
                    trackIndex={row.trackIndex}
                    number={album ? (store.getTrack(row.id)?.trackNo ?? row.trackIndex + 1) : undefined}
                    selected={selectedIds?.has(row.id) ?? false}
                    selecting={selecting}
                    selectable={selectable}
                    focused={focusedIndex === row.trackIndex}
                    testId={rowTestId}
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
      </ContextMenuTrigger>
      <ContextMenuContent>
        {menu !== null && (
          <TrackMenuItems trackIds={menuIds} onPlay={() => playFrom(menu.index)}>
            {selectable && (
              <>
                <ContextMenuSeparator />
                <ContextMenuItem onClick={() => onSelectTrack(menu.trackId, TOGGLE)}>
                  <CircleCheck className="size-(--icon)" />
                  {selectedIds.has(menu.trackId) ? "Deselect" : "Select"}
                </ContextMenuItem>
              </>
            )}
          </TrackMenuItems>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
}
