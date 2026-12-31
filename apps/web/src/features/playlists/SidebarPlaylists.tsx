import { Plus } from "lucide-react";
import { memo, useState, type DragEvent } from "react";
import type { Playlist } from "../../api/types";
import { usePlaylists } from "../../data/store";
import { useNavLink } from "../../shell/use-nav";
import { Button } from "../../ui/button";
import { cn } from "../../ui/utils";
import { hasTrackDrag, readTrackDrag } from "./dnd";
import { addTracksToPlaylist } from "./mutations";
import { useIsGuest } from "./PageBits";
import { useNewPlaylist } from "./playlist-dialogs";
import { PlaylistCover } from "./PlaylistCover";

const SidebarPlaylist = memo(function SidebarPlaylist({ playlist }: { playlist: Playlist }) {
  const [over, setOver] = useState(false);

  function onDragOver(event: DragEvent) {
    if (!hasTrackDrag(event.dataTransfer)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
    setOver(true);
  }

  function onDrop(event: DragEvent) {
    event.preventDefault();
    setOver(false);
    const trackIds = readTrackDrag(event.dataTransfer);
    if (trackIds.length > 0) void addTracksToPlaylist(trackIds, playlist.id);
  }

  return (
    <a
      {...useNavLink(`/playlists/${playlist.id}`)}
      data-testid="sidebar-playlist"
      aria-label={playlist.name}
      draggable={false}
      onDragOver={onDragOver}
      onDragLeave={() => setOver(false)}
      onDrop={onDrop}
      className={cn(
        "flex h-12 items-center gap-3 rounded-md px-3 text-sm font-medium text-muted-foreground *:pointer-events-none hover:bg-foreground/7 hover:text-foreground aria-[current=page]:bg-foreground/10 aria-[current=page]:text-foreground",
        over && "bg-primary text-primary-foreground hover:bg-primary hover:text-primary-foreground",
      )}
    >
      <PlaylistCover playlistId={playlist.id} name={playlist.name} sizes="36px" className="size-9" />
      <span className="min-w-0 flex-1 truncate">{playlist.name}</span>
    </a>
  );
});

export function PlaylistsSidebar() {
  const playlists = usePlaylists();
  const newPlaylist = useNewPlaylist();
  if (useIsGuest()) return null;
  return (
    <section aria-label="Your playlists" className="flex flex-col">
      <div className="flex items-center justify-between pr-1 pl-3">
        <h2 className="text-sm font-semibold text-foreground">Playlists</h2>
        <Button
          variant="ghost"
          size="icon"
          aria-label="New playlist"
          title="New playlist"
          className="text-muted-foreground"
          onClick={newPlaylist}
        >
          <Plus />
        </Button>
      </div>
      {playlists.map((playlist) => (
        <SidebarPlaylist key={playlist.id} playlist={playlist} />
      ))}
    </section>
  );
}
