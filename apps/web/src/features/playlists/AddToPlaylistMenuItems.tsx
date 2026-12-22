import { ContextMenu as BaseContextMenu } from "@base-ui/react/context-menu";
import { ChevronRight, ListPlus } from "lucide-react";
import { useSession } from "../../data/session";
import { usePlaylists } from "../../data/store";
import { addTracksToPlaylist } from "./mutations";
import { usePlaylistDialogs } from "./playlist-dialogs";

const itemClass =
  "relative flex h-(--control-h) cursor-pointer select-none items-center gap-3 rounded-md px-2.5 text-sm outline-none data-[highlighted]:bg-accent data-[highlighted]:text-accent-foreground data-[disabled]:pointer-events-none data-[disabled]:opacity-64";

export function AddToPlaylistMenuItems({
  trackIds,
  onAdded,
}: {
  trackIds: string[];
  onAdded?: () => void;
}) {
  const role = useSession((state) => state.user?.role);
  const playlists = usePlaylists();
  const openNew = usePlaylistDialogs((state) => state.openNewPlaylist);
  if (role === "guest" || role === undefined || trackIds.length === 0) return null;

  return (
    <BaseContextMenu.SubmenuRoot>
      <BaseContextMenu.SubmenuTrigger className={itemClass}>
        <ListPlus className="size-(--icon)" />
        <span className="flex-1">Add to playlist</span>
        <ChevronRight className="size-(--icon) text-muted-foreground" />
      </BaseContextMenu.SubmenuTrigger>
      <BaseContextMenu.Portal>
        <BaseContextMenu.Positioner sideOffset={4} className="z-50">
          <BaseContextMenu.Popup
            data-slot="context-menu-content"
            className="glass max-h-80 min-w-52 overflow-auto rounded-lg p-1.5 text-foreground shadow-xl ring-1 ring-foreground/10 outline-none"
          >
            {playlists.map((playlist) => (
              <BaseContextMenu.Item
                key={playlist.id}
                data-slot="context-menu-item"
                className={itemClass}
                onClick={() => {
                  void addTracksToPlaylist(trackIds, playlist.id).then((items) => {
                    if (items !== null) onAdded?.();
                  });
                }}
              >
                <span className="truncate">{playlist.name}</span>
              </BaseContextMenu.Item>
            ))}
            {playlists.length > 0 && (
              <BaseContextMenu.Separator className="mx-1 my-1.5 h-px bg-foreground/10" />
            )}
            <BaseContextMenu.Item
              data-slot="context-menu-item"
              className={itemClass}
              onClick={() =>
                openNew({
                  trackIds,
                  onCreated: () => onAdded?.(),
                })
              }
            >
              <ListPlus className="size-(--icon)" />
              New playlist
            </BaseContextMenu.Item>
          </BaseContextMenu.Popup>
        </BaseContextMenu.Positioner>
      </BaseContextMenu.Portal>
    </BaseContextMenu.SubmenuRoot>
  );
}
