import { useRouter } from "@tanstack/react-router";
import {
  ArrowDown,
  ArrowUp,
  Check,
  Ellipsis,
  GripVertical,
  ListMusic,
  Play,
  Shuffle,
  Trash2,
  X,
} from "lucide-react";
import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type MouseEvent,
} from "react";
import type { PlaylistItem } from "../../api/types";
import { usePlaylist, usePlaylistItems, useTrack, useTracks } from "../../data/store";
import { cssPx } from "../../shell/media";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "../../ui/dialog";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import { showContextMenuAt } from "../library/context-menu";
import { AddToPlaylistMenuItems } from "./AddToPlaylistMenuItems";
import { ArtistNames } from "./Artists";
import { Cover } from "./Cover";
import {
  hasTrackDrag,
  readTrackDrag,
  readPlaylistItemDrag,
  writePlaylistItemDrag,
} from "./dnd";
import { formatCount, formatDuration, formatLongDuration } from "./format";
import { InlineField } from "./InlineField";
import { LikeButton } from "./LikeButton";
import {
  addTracksToPlaylist,
  deletePlaylist,
  movePlaylistItems,
  removePlaylistItems,
  updatePlaylist,
} from "./mutations";
import { GuestEmpty, useIsGuest } from "./PageBits";
import { playTracks, shuffleTracks } from "./playback";
import { VirtualList } from "./VirtualList";

const ROW_HEIGHT = cssPx("--row-h", 48);

interface RowProps {
  item: PlaylistItem;
  index: number;
  playlistId: string;
  playlistName: string;
  trackIds: string[];
  selected: boolean;
  dropEdge: "before" | "after" | null;
  dragging: boolean;
  onSelect: (event: MouseEvent, itemId: string) => void;
  onToggle: (itemId: string) => void;
  onDragStart: (event: DragEvent<HTMLElement>, item: PlaylistItem) => void;
  onDragEnd: () => void;
  onDragOverRow: (event: DragEvent<HTMLDivElement>, item: PlaylistItem) => void;
  onDragLeaveRow: () => void;
  onDropRow: (event: DragEvent<HTMLDivElement>, item: PlaylistItem) => void;
}

const PlaylistItemRow = memo(function PlaylistItemRow({
  item,
  index,
  playlistId,
  playlistName,
  trackIds,
  selected,
  dropEdge,
  dragging,
  onSelect,
  onToggle,
  onDragStart,
  onDragEnd,
  onDragOverRow,
  onDragLeaveRow,
  onDropRow,
}: RowProps) {
  const track = useTrack(item.trackId);
  const title = track?.title ?? "Unknown track";

  return (
    <div
      data-testid="playlist-item"
      data-item-id={item.id}
      data-track-id={item.trackId}
      data-selected={selected ? "" : undefined}
      onClick={(event) => onSelect(event, item.id)}
      onDragOver={(event) => onDragOverRow(event, item)}
      onDragLeave={onDragLeaveRow}
      onDrop={(event) => onDropRow(event, item)}
      className={cn(
        "relative flex h-(--row-h) cursor-default touch-manipulation items-center gap-2 border-b border-border/60 px-2 select-none hover:bg-accent/40 sm:px-4",
        selected && "bg-accent/60",
        dragging && "opacity-50",
      )}
    >
      {dropEdge === "before" && (
        <span aria-hidden="true" className="pointer-events-none absolute inset-x-0 top-0 h-0.5 bg-primary" />
      )}
      {dropEdge === "after" && (
        <span
          aria-hidden="true"
          className="pointer-events-none absolute inset-x-0 bottom-0 h-0.5 bg-primary"
        />
      )}
      <button
        type="button"
        draggable
        aria-label={`Drag ${title}`}
        title="Drag to reorder"
        data-testid="playlist-drag-handle"
        onDragStart={(event) => onDragStart(event, item)}
        onDragEnd={onDragEnd}
        onClick={(event) => event.stopPropagation()}
        className="inline-flex size-(--control-h) shrink-0 cursor-grab items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground [@media(pointer:coarse)]:hidden"
      >
        <GripVertical className="size-4" />
      </button>
      <button
        type="button"
        aria-label={selected ? `Deselect ${title}` : `Select ${title}`}
        aria-pressed={selected}
        data-testid="playlist-select"
        onClick={(event) => {
          event.stopPropagation();
          onToggle(item.id);
        }}
        className="inline-flex size-(--control-h) shrink-0 items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground"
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
      <span className="w-5 shrink-0 text-right text-xs text-muted-foreground tabular">
        {index + 1}
      </span>
      <Cover artworkId={track?.artworkId} alt={title} className="size-9" sizes="36px" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">
          <ArtistNames ids={track?.artistIds ?? []} />
        </p>
      </div>
      <span className="hidden w-12 shrink-0 text-right text-xs text-muted-foreground tabular sm:block">
        {track === undefined ? "" : formatDuration(track.durationMs)}
      </span>
      <Button
        variant="ghost"
        size="icon"
        className="text-muted-foreground"
        aria-label={`Play ${title}`}
        onClick={(event) => {
          event.stopPropagation();
          if (trackIds.length > 0) playTracks(trackIds, index, playlistName);
        }}
      >
        <Play className="size-4" />
      </Button>
      <LikeButton kind="track" itemId={item.trackId} label={title} />
      <Button
        variant="ghost"
        size="icon"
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
      <Button
        variant="ghost"
        size="icon"
        className="text-muted-foreground hover:text-red-500"
        aria-label={`Remove ${title} from playlist`}
        onClick={(event) => {
          event.stopPropagation();
          void removePlaylistItems(playlistId, [item.id]);
        }}
      >
        <X className="size-4" />
      </Button>
    </div>
  );
});

export function PlaylistPage({ playlistId }: { playlistId: string }) {
  const router = useRouter();
  const guest = useIsGuest();
  const playlist = usePlaylist(playlistId);
  const items = usePlaylistItems(playlistId);
  const tracks = useTracks(items.map((item) => item.trackId));
  const trackIds = useMemo(() => items.map((item) => item.trackId), [items]);
  const totalMs = useMemo(
    () => tracks.reduce((sum, track) => sum + track.durationMs, 0),
    [tracks],
  );
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [dragIds, setDragIds] = useState<string[] | null>(null);
  const [dropTarget, setDropTarget] = useState<{ itemId: string; edge: "before" | "after" } | null>(
    null,
  );
  const anchorRef = useRef<string | null>(null);

  useEffect(() => {
    setSelected(new Set());
    anchorRef.current = null;
  }, [playlistId]);

  useEffect(() => {
    setSelected((previous) => {
      if (previous.size === 0) return previous;
      const valid = new Set(items.map((item) => item.id));
      let changed = false;
      const next = new Set<string>();
      for (const id of previous) {
        if (valid.has(id)) next.add(id);
        else changed = true;
      }
      return changed ? next : previous;
    });
  }, [items]);

  const selectedOrdered = useMemo(
    () => items.filter((item) => selected.has(item.id)).map((item) => item.id),
    [items, selected],
  );
  const [menuItemId, setMenuItemId] = useState<string | null>(null);

  const toggleSelect = useCallback((itemId: string) => {
    setSelected((previous) => {
      const next = new Set(previous);
      if (next.has(itemId)) next.delete(itemId);
      else next.add(itemId);
      return next;
    });
    anchorRef.current = itemId;
  }, []);

  const selectRow = useCallback(
    (event: MouseEvent, itemId: string) => {
      if ((event.target as HTMLElement).closest("button") !== null) return;
      const ids = items.map((item) => item.id);
      if (event.shiftKey && anchorRef.current !== null) {
        const from = ids.indexOf(anchorRef.current);
        const to = ids.indexOf(itemId);
        if (from >= 0 && to >= 0) {
          const [start, end] = from < to ? [from, to] : [to, from];
          setSelected((previous) => {
            const next = new Set(previous);
            for (let i = start; i <= end; i += 1) {
              const id = ids[i];
              if (id !== undefined) next.add(id);
            }
            return next;
          });
          return;
        }
      }
      if (event.metaKey || event.ctrlKey) {
        toggleSelect(itemId);
        return;
      }
      anchorRef.current = itemId;
      const index = ids.indexOf(itemId);
      if (index >= 0 && trackIds.length > 0) {
        playTracks(trackIds, index, playlist?.name ?? "Playlist");
      }
    },
    [items, trackIds, playlist?.name, toggleSelect],
  );

  const startItemDrag = useCallback(
    (event: DragEvent<HTMLElement>, item: PlaylistItem) => {
      const ids = selected.has(item.id) ? selectedOrdered : [item.id];
      setDragIds(ids);
      writePlaylistItemDrag(event.dataTransfer, { playlistId, itemIds: ids });
    },
    [selected, selectedOrdered, playlistId],
  );

  const overRow = useCallback(
    (event: DragEvent<HTMLDivElement>, item: PlaylistItem) => {
      if (dragIds === null || dragIds.includes(item.id)) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
      const rect = event.currentTarget.getBoundingClientRect();
      const edge = event.clientY < rect.top + rect.height / 2 ? "before" : "after";
      setDropTarget({ itemId: item.id, edge });
    },
    [dragIds],
  );

  const dropRow = useCallback(
    (event: DragEvent<HTMLDivElement>, item: PlaylistItem) => {
      event.preventDefault();
      const payload = readPlaylistItemDrag(event.dataTransfer);
      const movingIds = dragIds ?? (payload?.playlistId === playlistId ? payload.itemIds : null);
      setDragIds(null);
      setDropTarget(null);
      if (movingIds === null || movingIds.length === 0 || movingIds.includes(item.id)) return;
      const moving = new Set(movingIds);
      const remaining = items.filter((candidate) => !moving.has(candidate.id));
      const targetIndex = remaining.findIndex((candidate) => candidate.id === item.id);
      if (targetIndex < 0) return;
      const rect = event.currentTarget.getBoundingClientRect();
      const before = event.clientY < rect.top + rect.height / 2;
      const anchor = before
        ? targetIndex > 0
          ? remaining[targetIndex - 1]?.id ?? null
          : null
        : item.id;
      void movePlaylistItems(playlistId, movingIds, anchor);
    },
    [dragIds, items, playlistId],
  );

  const endDrag = useCallback(() => {
    setDragIds(null);
    setDropTarget(null);
  }, []);

  const leaveRow = useCallback(() => setDropTarget(null), []);

  if (guest) return <GuestEmpty />;
  if (playlist === undefined) {
    return (
      <div className="p-6">
        <EmptyState
          icon={<ListMusic className="size-5" />}
          title="Playlist not found"
          description="It may have been deleted."
          action={
            <Button variant="outline" onClick={() => router.history.push("/playlists")}>
              Back to playlists
            </Button>
          }
        />
      </div>
    );
  }

  function moveItems(ids: string[], direction: -1 | 1) {
    if (ids.length === 0) return;
    const allIds = items.map((item) => item.id);
    const moving = new Set(ids);
    const firstSelected = allIds.findIndex((id) => moving.has(id));
    const lastSelected = allIds.length - 1 - [...allIds].reverse().findIndex((id) => moving.has(id));
    const remaining = items.filter((item) => !moving.has(item.id));
    const insertIndex =
      direction < 0
        ? Math.max(0, firstSelected - 1)
        : Math.min(remaining.length, lastSelected + 1 - ids.length + 1);
    if (direction < 0 && firstSelected === 0) return;
    if (direction > 0 && insertIndex >= remaining.length && lastSelected === allIds.length - 1) {
      return;
    }
    const anchor = insertIndex > 0 ? remaining[insertIndex - 1]?.id ?? null : null;
    void movePlaylistItems(playlistId, ids, anchor);
  }

  function moveSelection(direction: -1 | 1) {
    moveItems(selectedOrdered, direction);
  }

  async function confirmDelete() {
    if (deleting) return;
    setDeleting(true);
    const ok = await deletePlaylist(playlistId);
    setDeleting(false);
    if (ok) {
      setConfirmOpen(false);
      router.history.push("/playlists");
    }
  }

  const menuItem =
    menuItemId === null ? undefined : items.find((candidate) => candidate.id === menuItemId);
  const menuIndex = menuItem === undefined ? -1 : items.indexOf(menuItem);

  function dropTracksOnPlaylist(event: DragEvent<HTMLDivElement>) {
    if (!hasTrackDrag(event.dataTransfer)) return;
    const ids = readTrackDrag(event.dataTransfer);
    if (ids.length === 0) return;
    event.preventDefault();
    void addTracksToPlaylist(ids, playlistId);
  }

  return (
    <div
      className="flex h-full min-h-0 flex-col"
      onDragOver={(event) => {
        if (hasTrackDrag(event.dataTransfer)) {
          event.preventDefault();
          event.dataTransfer.dropEffect = "copy";
        }
      }}
      onDrop={dropTracksOnPlaylist}
    >
      <header className="flex shrink-0 flex-col gap-3 border-b border-border p-4 sm:p-6">
        <div className="flex items-start gap-3">
          <div className="flex min-w-0 flex-1 flex-col">
            <InlineField
              value={playlist.name}
              label="Playlist name"
              testId="playlist-name"
              placeholder="Playlist name"
              onSave={(name) => void updatePlaylist(playlistId, { name })}
              className="text-2xl font-semibold tracking-tight"
            />
            <InlineField
              value={playlist.description}
              label="Playlist description"
              testId="playlist-description"
              placeholder="Add a description"
              allowEmpty
              onSave={(description) => void updatePlaylist(playlistId, { description })}
              className="text-sm text-muted-foreground"
            />
          </div>
          <Button
            variant="ghost"
            size="icon"
            aria-label="Delete playlist"
            title="Delete playlist"
            className="text-muted-foreground hover:text-red-500"
            onClick={() => setConfirmOpen(true)}
          >
            <Trash2 className="size-4" />
          </Button>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            aria-label="Play playlist"
            disabled={trackIds.length === 0}
            data-testid="playlist-play"
            onClick={() => playTracks(trackIds, 0, playlist.name)}
          >
            <Play className="size-4" />
            Play
          </Button>
          <Button
            variant="outline"
            aria-label="Shuffle playlist"
            disabled={trackIds.length === 0}
            data-testid="playlist-shuffle"
            onClick={() => shuffleTracks(trackIds, playlist.name)}
          >
            <Shuffle className="size-4" />
            Shuffle
          </Button>
          <span className="ml-auto text-sm text-muted-foreground tabular">
            {formatCount(items.length, "track")} · {formatLongDuration(totalMs)}
          </span>
        </div>
      </header>
      {selectedOrdered.length > 0 && (
        <div className="flex shrink-0 flex-wrap items-center gap-1 border-b border-border bg-muted/40 px-3 py-1.5 text-sm">
          <span className="mr-1 tabular">{selectedOrdered.length} selected</span>
          <Button variant="ghost" size="sm" onClick={() => moveSelection(-1)}>
            <ArrowUp className="size-4" />
            Move up
          </Button>
          <Button variant="ghost" size="sm" onClick={() => moveSelection(1)}>
            <ArrowDown className="size-4" />
            Move down
          </Button>
          <Button
            variant="ghost"
            size="sm"
            className="text-red-600 hover:text-red-600 dark:text-red-400"
            onClick={() => {
              const ids = selectedOrdered;
              setSelected(new Set());
              void removePlaylistItems(playlistId, ids);
            }}
          >
            <Trash2 className="size-4" />
            Remove
          </Button>
          <Button
            variant="ghost"
            size="sm"
            className="ml-auto"
            onClick={() => setSelected(new Set())}
          >
            Clear
          </Button>
        </div>
      )}
      <ContextMenu>
        <ContextMenuTrigger
          className="flex min-h-0 flex-1 flex-col"
          onContextMenu={(event) => {
            const element = (event.target as HTMLElement).closest<HTMLElement>("[data-item-id]");
            if (element?.dataset.itemId === undefined) {
              event.preventDefault();
              return;
            }
            setMenuItemId(element.dataset.itemId);
          }}
        >
          <div className="flex min-h-0 flex-1 flex-col">
        {items.length === 0 ? (
          <div className="p-6">
            <EmptyState
              icon={<ListMusic className="size-5" />}
              title="No tracks yet"
              description="Drop tracks onto this playlist in the sidebar or the page, or use Add to playlist."
            />
          </div>
        ) : (
          <VirtualList
            items={items}
            estimateSize={() => ROW_HEIGHT}
            getKey={(item) => item.id}
            testId="playlist-items"
            renderItem={(item, index) => (
              <PlaylistItemRow
                item={item}
                index={index}
                playlistId={playlistId}
                playlistName={playlist.name}
                trackIds={trackIds}
                selected={selected.has(item.id)}
                dropEdge={dropTarget?.itemId === item.id ? dropTarget.edge : null}
                dragging={dragIds?.includes(item.id) === true}
                onSelect={selectRow}
                onToggle={toggleSelect}
                onDragStart={startItemDrag}
                onDragEnd={endDrag}
                onDragOverRow={overRow}
                onDragLeaveRow={leaveRow}
                onDropRow={dropRow}
              />
            )}
          />
        )}
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent>
          {menuItem !== undefined && (
            <>
              <ContextMenuItem
                onClick={() => {
                  if (menuIndex >= 0) playTracks(trackIds, menuIndex, playlist.name);
                }}
              >
                <Play className="size-4" />
                Play
              </ContextMenuItem>
              <ContextMenuItem onClick={() => moveItems([menuItem.id], -1)}>
                <ArrowUp className="size-4" />
                Move up
              </ContextMenuItem>
              <ContextMenuItem onClick={() => moveItems([menuItem.id], 1)}>
                <ArrowDown className="size-4" />
                Move down
              </ContextMenuItem>
              <AddToPlaylistMenuItems trackIds={[menuItem.trackId]} />
              <ContextMenuItem
                className="text-red-600 dark:text-red-400"
                onClick={() => void removePlaylistItems(playlistId, [menuItem.id])}
              >
                <X className="size-4" />
                Remove from playlist
              </ContextMenuItem>
            </>
          )}
        </ContextMenuContent>
      </ContextMenu>
      <Dialog
        open={confirmOpen}
        onOpenChange={(next) => {
          if (!deleting) setConfirmOpen(next);
        }}
      >
        <DialogContent>
          <DialogTitle>Delete playlist?</DialogTitle>
          <DialogDescription>
            “{playlist.name}” and its {formatCount(items.length, "track")} will be deleted. This
            cannot be undone.
          </DialogDescription>
          <div className="mt-5 flex justify-end gap-2">
            <Button variant="outline" disabled={deleting} onClick={() => setConfirmOpen(false)}>
              Cancel
            </Button>
            <Button variant="destructive" disabled={deleting} onClick={() => void confirmDelete()}>
              {deleting && <Spinner />}
              Delete
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
