import { Disc3, Heart, User as UserIcon } from "lucide-react";
import { useArtist, useAlbum, useAlbumTracks, useArtistTracks, useLiked, useTrack } from "../../data/store";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { EmptyState } from "../../ui/empty-state";
import { Tabs, TabsList, TabsPanel, TabsTab } from "../../ui/tabs";
import { AddToPlaylistMenuItems } from "./AddToPlaylistMenuItems";
import { ArtistNames } from "./Artists";
import { Cover } from "./Cover";
import { formatCount, formatDuration } from "./format";
import { LikeButton } from "./LikeButton";
import { setLike } from "./mutations";
import { GuestEmpty, useIsGuest } from "./PageBits";
import { playTracks } from "./playback";
import { VirtualList } from "./VirtualList";

const ROW_HEIGHT = 56;

function LikedTrackRow({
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
    <ContextMenu>
      <ContextMenuTrigger
        data-testid="liked-track"
        data-item-id={id}
        onDoubleClick={() => playTracks(allIds, index, "Liked tracks")}
        className="flex h-14 items-center gap-3 border-b border-border/60 px-3 hover:bg-accent/40 sm:px-4"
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
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem onClick={() => playTracks(allIds, index, "Liked tracks")}>
          Play
        </ContextMenuItem>
        <AddToPlaylistMenuItems trackIds={[id]} />
        <ContextMenuSeparator />
        <ContextMenuItem onClick={() => void setLike("track", id, false)}>Unlike</ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}

function LikedTracks() {
  const ids = useLiked("track");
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
    <VirtualList
      items={ids}
      estimateSize={() => ROW_HEIGHT}
      getKey={(id) => id}
      testId="liked-tracks"
      renderItem={(id, index) => <LikedTrackRow id={id} index={index} allIds={ids} />}
    />
  );
}

function LikedAlbumRow({ id }: { id: string }) {
  const album = useAlbum(id);
  const artist = useArtist(album?.artistId ?? "");
  const tracks = useAlbumTracks(id);
  const trackIds = tracks.map((track) => track.id);
  const title = album?.title ?? "Unknown album";
  return (
    <ContextMenu>
      <ContextMenuTrigger
        data-testid="liked-album"
        data-item-id={id}
        onDoubleClick={() => playTracks(trackIds, 0, title)}
        className="flex h-14 items-center gap-3 border-b border-border/60 px-3 hover:bg-accent/40 sm:px-4"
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
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem onClick={() => playTracks(trackIds, 0, title)}>Play</ContextMenuItem>
        <AddToPlaylistMenuItems trackIds={trackIds} />
        <ContextMenuSeparator />
        <ContextMenuItem onClick={() => void setLike("album", id, false)}>Unlike</ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}

function LikedAlbums() {
  const ids = useLiked("album");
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
  return (
    <VirtualList
      items={ids}
      estimateSize={() => ROW_HEIGHT}
      getKey={(id) => id}
      testId="liked-albums"
      renderItem={(id) => <LikedAlbumRow id={id} />}
    />
  );
}

function LikedArtistRow({ id }: { id: string }) {
  const artist = useArtist(id);
  const tracks = useArtistTracks(id);
  const trackIds = tracks.map((track) => track.id);
  const title = artist?.name ?? "Unknown artist";
  return (
    <ContextMenu>
      <ContextMenuTrigger
        data-testid="liked-artist"
        data-item-id={id}
        onDoubleClick={() => playTracks(trackIds, 0, title)}
        className="flex h-14 items-center gap-3 border-b border-border/60 px-3 hover:bg-accent/40 sm:px-4"
      >
        <Cover artworkId={artist?.artworkId} alt={title} className="size-9" sizes="36px" />
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-medium">{title}</p>
          <p className="truncate text-xs text-muted-foreground">
            {formatCount(tracks.length, "track")}
          </p>
        </div>
        <LikeButton kind="artist" itemId={id} label={title} />
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem onClick={() => playTracks(trackIds, 0, title)}>Play</ContextMenuItem>
        <AddToPlaylistMenuItems trackIds={trackIds} />
        <ContextMenuSeparator />
        <ContextMenuItem onClick={() => void setLike("artist", id, false)}>Unlike</ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}

function LikedArtists() {
  const ids = useLiked("artist");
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
  return (
    <VirtualList
      items={ids}
      estimateSize={() => ROW_HEIGHT}
      getKey={(id) => id}
      testId="liked-artists"
      renderItem={(id) => <LikedArtistRow id={id} />}
    />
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
