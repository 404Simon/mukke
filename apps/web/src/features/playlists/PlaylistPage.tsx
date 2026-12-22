import { useRouter } from "@tanstack/react-router";
import {
  ArrowDown,
  ArrowUp,
  CircleCheck,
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
import { usePlaylist, usePlaylistItems, usePlaylistSummary, useTrack } from "../../data/store";
import { useRowHeight } from "../../shell/media";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "../../ui/dialog";
import { EmptyState } from "../../ui/empty-state";
import { Page } from "../../ui/page";
import { Spinner } from "../../ui/spinner";
import { useArtworkTone } from "../../ui/tone";
import { cn } from "../../ui/utils";
import { VirtualList } from "../../ui/virtual-list";
import { CollectionHeader, Dot, titleSize } from "../library/CollectionHeader";
import { SelectionBar } from "../library/SelectionBar";
import { SelectBox } from "../library/TrackList";
import { isRowControl, TrackLine } from "../library/TrackLine";
import { TrackMenuItems } from "../library/TrackMenuItems";
import {
  hasTrackDrag,
  readTrackDrag,
  readPlaylistItemDrag,
  writePlaylistItemDrag,
} from "./dnd";
import { formatCount, formatLongDuration } from "./format";
import { InlineField } from "./InlineField";
import {
  addTracksToPlaylist,
  deletePlaylist,
  movePlaylistItems,
  removePlaylistItems,
  updatePlaylist,
} from "./mutations";
import { GuestEmpty, useIsGuest } from "./PageBits";
import { playTracks, shuffleTracks } from "./playback";
import { PlaylistCover } from "./PlaylistCover";

const COARSE_POINTER =
  typeof window !== "undefined" && window.matchMedia("(pointer: coarse)").matches;

interface RowProps {
  item: PlaylistItem;
  index: number;
  playlistName: string;
  trackIds: string[];
  selected: boolean;
  selecting: boolean;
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
  playlistName,
  trackIds,
  selected,
  selecting,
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
  const title = useTrack(item.trackId)?.title ?? "Unknown track";

  return (
    <TrackLine
      trackId={item.trackId}
      data-testid="playlist-item"
      data-item-id={item.id}
      data-selected={selected ? "" : undefined}
      onPlay={() => playTracks(trackIds, index, playlistName)}
      onClick={(event) => onSelect(event, item.id)}
      onDragOver={(event) => onDragOverRow(event, item)}
      onDragLeave={onDragLeaveRow}
      onDrop={(event) => onDropRow(event, item)}
      className={cn(
        "before:pointer-events-none before:absolute before:inset-x-0 before:h-0.5 before:rounded-full before:bg-primary",
        dropEdge === "before" && "before:top-0",
        dropEdge === "after" && "before:bottom-0",
        dropEdge === null && "before:hidden",
        dragging && "opacity-50",
      )}
      tools={
        <>
          <button
            type="button"
            draggable
            aria-label={`Drag ${title}`}
            title="Drag to reorder"
            data-testid="playlist-drag-handle"
            onDragStart={(event) => onDragStart(event, item)}
            onDragEnd={onDragEnd}
            onClick={(event) => event.stopPropagation()}
            className="grid h-8 w-6 shrink-0 cursor-grab place-items-center text-muted-foreground opacity-0 group-hover/row:opacity-100 focus-visible:opacity-100 [@media(pointer:coarse)]:hidden"
          >
            <GripVertical className="size-4" />
          </button>
          <SelectBox
            testId="playlist-select"
            title={title}
            selected={selected}
            visible={selecting}
            onClick={() => onToggle(item.id)}
          />
        </>
      }
    />
  );
});

export function PlaylistPage({ playlistId }: { playlistId: string }) {
  const router = useRouter();
  const guest = useIsGuest();
  const playlist = usePlaylist(playlistId);
  const items = usePlaylistItems(playlistId);
  const trackIds = useMemo(() => items.map((item) => item.trackId), [items]);
  const { durationMs, artworkIds } = usePlaylistSummary(playlistId);
  const tone = useArtworkTone(artworkIds[0], playlist?.name);
  const rowHeight = useRowHeight();
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [dragIds, setDragIds] = useState<string[] | null>(null);
  const [dropTarget, setDropTarget] = useState<{ itemId: string; edge: "before" | "after" } | null>(
    null,
  );
  const selecting = selected.size > 0;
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
      if (isRowControl(event.target)) return;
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
      if (event.metaKey || event.ctrlKey || (COARSE_POINTER && selecting)) {
        toggleSelect(itemId);
        return;
      }
      anchorRef.current = itemId;
      const index = ids.indexOf(itemId);
      if (index >= 0 && trackIds.length > 0) {
        playTracks(trackIds, index, playlist?.name ?? "Playlist");
      }
    },
    [items, trackIds, playlist?.name, toggleSelect, selecting],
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
      <Page id="playlist-items">
        <EmptyState
          className="min-h-dvh"
          icon={<ListMusic />}
          title="Playlist not found"
          description="It may have been deleted."
          action={<Button onClick={() => router.history.push("/playlists")}>Back to playlists</Button>}
        />
      </Page>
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
    <Page id="playlist-items" title={playlist.name} tone={tone} fade>
      <div
        className="min-h-[calc(100dvh-10rem)]"
        onDragOver={(event) => {
          if (hasTrackDrag(event.dataTransfer)) {
            event.preventDefault();
            event.dataTransfer.dropEffect = "copy";
          }
        }}
        onDrop={dropTracksOnPlaylist}
      >
        <CollectionHeader
          title={playlist.name}
          cover={<PlaylistCover playlistId={playlistId} name={playlist.name} sizes="320px" />}
          heading={
            <>
              <InlineField
                value={playlist.name}
                label="Playlist name"
                testId="playlist-name"
                placeholder="Playlist name"
                onSave={(name) => void updatePlaylist(playlistId, { name })}
                className={cn("poster pt-1", titleSize(playlist.name))}
              />
              <InlineField
                value={playlist.description}
                label="Playlist description"
                testId="playlist-description"
                placeholder="Add a description"
                allowEmpty
                onSave={(description) => void updatePlaylist(playlistId, { description })}
                className="mt-1 text-foreground/80 placeholder:text-foreground/70"
              />
            </>
          }
          meta={
            <>
              <span>{formatCount(items.length, "track")}</span>
              <Dot />
              <span>{formatLongDuration(durationMs)}</span>
            </>
          }
          actions={
            <>
              <Button
                size="lg"
                aria-label="Play playlist"
                disabled={trackIds.length === 0}
                data-testid="playlist-play"
                onClick={() => playTracks(trackIds, 0, playlist.name)}
              >
                <Play className="fill-current" />
                Play
              </Button>
              <Button
                size="lg"
                variant="outline"
                aria-label="Shuffle playlist"
                disabled={trackIds.length === 0}
                data-testid="playlist-shuffle"
                onClick={() => shuffleTracks(trackIds, playlist.name)}
              >
                <Shuffle />
                Shuffle
              </Button>
              <Button
                variant="ghost"
                size="icon"
                aria-label="Delete playlist"
                title="Delete playlist"
                onClick={() => setConfirmOpen(true)}
              >
                <Trash2 />
              </Button>
            </>
          }
        />
        {items.length === 0 ? (
          <EmptyState
            className="relative"
            icon={<ListMusic />}
            title="No tracks yet"
            description="Use Add to playlist in any track's menu, or drag tracks onto the playlist."
          />
        ) : (
          <ContextMenu>
            <ContextMenuTrigger
              className="relative block"
              onContextMenu={(event) => {
                const row = (event.target as HTMLElement).closest<HTMLElement>("[data-item-id]");
                if (row?.dataset.itemId === undefined) event.preventDefault();
                else setMenuItemId(row.dataset.itemId);
              }}
            >
              <VirtualList
                items={items}
                rowHeight={rowHeight}
                getKey={(item) => item.id}
                renderItem={(item, index) => (
                  <PlaylistItemRow
                    item={item}
                    index={index}
                    playlistName={playlist.name}
                    trackIds={trackIds}
                    selected={selected.has(item.id)}
                    selecting={selecting}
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
            </ContextMenuTrigger>
            <ContextMenuContent>
              {menuItem !== undefined && (
                <TrackMenuItems
                  trackIds={[menuItem.trackId]}
                  onPlay={() => playTracks(trackIds, menuIndex, playlist.name)}
                >
                  <ContextMenuSeparator />
                  <ContextMenuItem onClick={() => toggleSelect(menuItem.id)}>
                    <CircleCheck className="size-(--icon)" />
                    {selected.has(menuItem.id) ? "Deselect" : "Select"}
                  </ContextMenuItem>
                  <ContextMenuItem onClick={() => moveItems([menuItem.id], -1)}>
                    <ArrowUp className="size-(--icon)" />
                    Move up
                  </ContextMenuItem>
                  <ContextMenuItem onClick={() => moveItems([menuItem.id], 1)}>
                    <ArrowDown className="size-(--icon)" />
                    Move down
                  </ContextMenuItem>
                  <ContextMenuItem
                    className="text-danger"
                    onClick={() => void removePlaylistItems(playlistId, [menuItem.id])}
                  >
                    <X className="size-(--icon)" />
                    Remove from playlist
                  </ContextMenuItem>
                </TrackMenuItems>
              )}
            </ContextMenuContent>
          </ContextMenu>
        )}
      </div>
      {selecting && (
        <SelectionBar count={selectedOrdered.length} onClear={() => setSelected(new Set())}>
          <Button
            variant="ghost"
            size="icon"
            aria-label="Move up"
            title="Move up"
            onClick={() => moveItems(selectedOrdered, -1)}
          >
            <ArrowUp />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            aria-label="Move down"
            title="Move down"
            onClick={() => moveItems(selectedOrdered, 1)}
          >
            <ArrowDown />
          </Button>
          <Button
            variant="ghost"
            size="sm"
            className="text-danger"
            onClick={() => {
              setSelected(new Set());
              void removePlaylistItems(playlistId, selectedOrdered);
            }}
          >
            <Trash2 />
            Remove
          </Button>
        </SelectionBar>
      )}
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
    </Page>
  );
}
