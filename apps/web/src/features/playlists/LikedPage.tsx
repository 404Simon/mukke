import { Disc3, Ellipsis, Heart, User as UserIcon } from "lucide-react";
import { memo, useState, type MouseEvent } from "react";
import { store, useArtist, useAlbum, useAlbumTracks, useArtistTracks, useLiked, useTrack } from "../../data/store";
import { cssPx } from "../../shell/media";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { EmptyState } from "../../ui/empty-state";
import { Tabs, TabsList, TabsPanel, TabsTab } from "../../ui/tabs";
import { showContextMenuAt } from "../library/context-menu";
import { AddToPlaylistMenuItems } from "./AddToPlaylistMenuItems";
import { ArtistNames } from "./Artists";
import { Cover } from "./Cover";
import { formatCount, formatDuration } from "./format";
import { LikeButton } from "./LikeButton";
import { setLike } from "./mutations";
import { GuestEmpty, useIsGuest } from "./PageBits";
import { playTracks } from "./playback";
import { VirtualList } from "../../ui/virtual-list";

const ROW_HEIGHT = cssPx("--row-h", 48);

function ActionsButton({ title }: { title: string }) {
  return (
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
  );
}

function rowPlayClick(event: MouseEvent<HTMLElement>, play: () => void): void {
  if ((event.target as HTMLElement).closest("button, a") !== null) return;
  play();
}

const rowClass =
  "flex h-(--row-h) touch-manipulation items-center gap-3 border-b border-border/60 px-3 select-none hover:bg-accent/40 active:bg-accent/70 sm:px-4";

const LikedTrackRow = memo(function LikedTrackRow({
  id,
  index,
  allIds,
}: {
  id: string;
  index: number;
  allIds: string[];
}) {
  const track = useTrack(id);
  const title = track?.title ?? "Unknown track";
  return (
    <div
      data-testid="liked-track"
      data-item-id={id}
      data-index={index}
      onClick={(event) => rowPlayClick(event, () => playTracks(allIds, index, "Liked tracks"))}
      className={rowClass}
    >
      <Cover artworkId={track?.artworkId} alt={title} className="size-9" sizes="36px" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">
          <ArtistNames ids={track?.artistIds ?? []} />
        </p>
      </div>
      <span className="hidden w-12 text-right text-xs text-muted-foreground tabular sm:block">
        {track === undefined ? "" : formatDuration(track.durationMs)}
      </span>
      <LikeButton kind="track" itemId={id} label={title} />
      <ActionsButton title={title} />
    </div>
  );
});

function LikedTracks() {
  const ids = useLiked("track");
  const [menu, setMenu] = useState<{ id: string; index: number } | null>(null);
  if (ids.length === 0) {
    return (
      <div className="p-6">
        <EmptyState
          icon={<Heart className="size-5" />}
          title="No liked tracks"
          description="Tracks you like appear here."
        />
      </div>
    );
  }
  return (
    <ContextMenu>
      <ContextMenuTrigger className="flex h-full min-h-0 flex-col"
        onContextMenu={(event) => {
          const element = (event.target as HTMLElement).closest<HTMLElement>("[data-item-id]");
          if (element?.dataset.itemId === undefined) {
            event.preventDefault();
            return;
          }
          setMenu({
            id: element.dataset.itemId,
            index: Number(element.dataset.index ?? 0),
          });
        }}
      >
        <div className="flex h-full min-h-0 flex-col">
          <VirtualList
            items={ids}
            rowHeight={ROW_HEIGHT}
            getKey={(id) => id}
            testId="liked-tracks"
            renderItem={(id, index) => <LikedTrackRow id={id} index={index} allIds={ids} />}
          />
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        {menu !== null && (
          <>
            <ContextMenuItem onClick={() => playTracks(ids, menu.index, "Liked tracks")}>
              Play
            </ContextMenuItem>
            <AddToPlaylistMenuItems trackIds={[menu.id]} />
            <ContextMenuSeparator />
            <ContextMenuItem onClick={() => void setLike("track", menu.id, false)}>
              Unlike
            </ContextMenuItem>
          </>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
}

const LikedAlbumRow = memo(function LikedAlbumRow({ id }: { id: string }) {
  const album = useAlbum(id);
  const artist = useArtist(album?.artistId ?? "");
  const tracks = useAlbumTracks(id);
  const trackIds = tracks.map((track) => track.id);
  const title = album?.title ?? "Unknown album";
  return (
    <div
      data-testid="liked-album"
      data-item-id={id}
      onClick={(event) => rowPlayClick(event, () => playTracks(trackIds, 0, title))}
      className={rowClass}
    >
      <Cover artworkId={album?.artworkId} alt={title} className="size-9" sizes="36px" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">{artist?.name ?? "Unknown artist"}</p>
      </div>
      <span className="hidden text-xs text-muted-foreground tabular sm:block">
        {formatCount(tracks.length, "track")}
      </span>
      <LikeButton kind="album" itemId={id} label={title} />
      <ActionsButton title={title} />
    </div>
  );
});

function LikedAlbums() {
  const ids = useLiked("album");
  const [menuId, setMenuId] = useState<string | null>(null);
  if (ids.length === 0) {
    return (
      <div className="p-6">
        <EmptyState
          icon={<Disc3 className="size-5" />}
          title="No liked albums"
          description="Albums you like appear here."
        />
      </div>
    );
  }
  const menuTrackIds = menuId === null ? [] : store.getAlbumTracks(menuId).map((track) => track.id);
  const menuTitle = menuId === null ? "" : (store.getAlbum(menuId)?.title ?? "Unknown album");
  return (
    <ContextMenu>
      <ContextMenuTrigger className="flex h-full min-h-0 flex-col"
        onContextMenu={(event) => {
          const element = (event.target as HTMLElement).closest<HTMLElement>("[data-item-id]");
          if (element?.dataset.itemId === undefined) {
            event.preventDefault();
            return;
          }
          setMenuId(element.dataset.itemId);
        }}
      >
        <div className="flex h-full min-h-0 flex-col">
          <VirtualList
            items={ids}
            rowHeight={ROW_HEIGHT}
            getKey={(id) => id}
            testId="liked-albums"
            renderItem={(id) => <LikedAlbumRow id={id} />}
          />
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        {menuId !== null && (
          <>
            <ContextMenuItem onClick={() => playTracks(menuTrackIds, 0, menuTitle)}>
              Play
            </ContextMenuItem>
            <AddToPlaylistMenuItems trackIds={menuTrackIds} />
            <ContextMenuSeparator />
            <ContextMenuItem onClick={() => void setLike("album", menuId, false)}>
              Unlike
            </ContextMenuItem>
          </>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
}

const LikedArtistRow = memo(function LikedArtistRow({ id }: { id: string }) {
  const artist = useArtist(id);
  const tracks = useArtistTracks(id);
  const trackIds = tracks.map((track) => track.id);
  const title = artist?.name ?? "Unknown artist";
  return (
    <div
      data-testid="liked-artist"
      data-item-id={id}
      onClick={(event) => rowPlayClick(event, () => playTracks(trackIds, 0, title))}
      className={rowClass}
    >
      <Cover artworkId={artist?.artworkId} alt={title} className="size-9" sizes="36px" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">
          {formatCount(tracks.length, "track")}
        </p>
      </div>
      <LikeButton kind="artist" itemId={id} label={title} />
      <ActionsButton title={title} />
    </div>
  );
});

function LikedArtists() {
  const ids = useLiked("artist");
  const [menuId, setMenuId] = useState<string | null>(null);
  if (ids.length === 0) {
    return (
      <div className="p-6">
        <EmptyState
          icon={<UserIcon className="size-5" />}
          title="No liked artists"
          description="Artists you like appear here."
        />
      </div>
    );
  }
  const menuTrackIds = menuId === null ? [] : store.getArtistTracks(menuId).map((track) => track.id);
  const menuTitle = menuId === null ? "" : (store.getArtist(menuId)?.name ?? "Unknown artist");
  return (
    <ContextMenu>
      <ContextMenuTrigger className="flex h-full min-h-0 flex-col"
        onContextMenu={(event) => {
          const element = (event.target as HTMLElement).closest<HTMLElement>("[data-item-id]");
          if (element?.dataset.itemId === undefined) {
            event.preventDefault();
            return;
          }
          setMenuId(element.dataset.itemId);
        }}
      >
        <div className="flex h-full min-h-0 flex-col">
          <VirtualList
            items={ids}
            rowHeight={ROW_HEIGHT}
            getKey={(id) => id}
            testId="liked-artists"
            renderItem={(id) => <LikedArtistRow id={id} />}
          />
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        {menuId !== null && (
          <>
            <ContextMenuItem onClick={() => playTracks(menuTrackIds, 0, menuTitle)}>
              Play
            </ContextMenuItem>
            <AddToPlaylistMenuItems trackIds={menuTrackIds} />
            <ContextMenuSeparator />
            <ContextMenuItem onClick={() => void setLike("artist", menuId, false)}>
              Unlike
            </ContextMenuItem>
          </>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
}

export function LikedPage() {
  const guest = useIsGuest();
  if (guest) return <GuestEmpty />;
  return (
    <Tabs defaultValue="tracks" className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 flex-col gap-3 border-b border-border p-4 sm:p-6">
        <h1 className="text-xl font-semibold tracking-tight">Liked</h1>
        <TabsList className="w-fit">
          <TabsTab value="tracks">Tracks</TabsTab>
          <TabsTab value="albums">Albums</TabsTab>
          <TabsTab value="artists">Artists</TabsTab>
        </TabsList>
      </header>
      <TabsPanel value="tracks" className="min-h-0 flex-1 overflow-hidden">
        <LikedTracks />
      </TabsPanel>
      <TabsPanel value="albums" className="min-h-0 flex-1 overflow-hidden">
        <LikedAlbums />
      </TabsPanel>
      <TabsPanel value="artists" className="min-h-0 flex-1 overflow-hidden">
        <LikedArtists />
      </TabsPanel>
    </Tabs>
  );
}
