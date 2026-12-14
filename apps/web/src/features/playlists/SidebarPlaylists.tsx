import { useRouter, useRouterState } from "@tanstack/react-router";
import { Heart, History, ListMusic, Plus } from "lucide-react";
import { useState, type DragEvent } from "react";
import type { Playlist } from "../../api/types";
import { useSession } from "../../data/session";
import { usePlaylistItems, usePlaylists } from "../../data/store";
import { useShellUi } from "../../shell/ui-state";
import { Button } from "../../ui/button";
import { cn } from "../../ui/utils";
import { hasTrackDrag, readTrackDrag } from "./dnd";
import { addTracksToPlaylist } from "./mutations";
import { usePlaylistDialogs } from "./playlist-dialogs";

function navigateTo(router: ReturnType<typeof useRouter>, to: string) {
  router.history.push(to);
  useShellUi.getState().setMobileDrawerOpen(false);
}

function sidebarLinkClass(active: boolean): string {
  return cn(
    "flex h-8 items-center gap-2.5 rounded-[var(--control-radius)] px-2.5 text-sm font-medium text-sidebar-foreground/80 transition-colors hover:bg-accent hover:text-accent-foreground pointer-coarse:h-9",
    active && "bg-accent text-accent-foreground",
  );
}

function SidebarPlaylistItem({ playlist }: { playlist: Playlist }) {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const items = usePlaylistItems(playlist.id);
  const [over, setOver] = useState(false);
  const active = pathname === `/playlists/${playlist.id}`;

  function onDragOver(event: DragEvent<HTMLAnchorElement>) {
    if (!hasTrackDrag(event.dataTransfer)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
    setOver(true);
  }

  function onDragLeave(event: DragEvent<HTMLAnchorElement>) {
    if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
    setOver(false);
  }

  function onDrop(event: DragEvent<HTMLAnchorElement>) {
    event.preventDefault();
    setOver(false);
    const trackIds = readTrackDrag(event.dataTransfer);
    if (trackIds.length > 0) void addTracksToPlaylist(trackIds, playlist.id);
  }

  return (
    <a
      href={`/playlists/${playlist.id}`}
      data-testid="sidebar-playlist"
      data-playlist-id={playlist.id}
      aria-label={playlist.name}
      title={playlist.name}
      aria-current={active ? "page" : undefined}
      draggable={false}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
      onClick={(event) => {
        if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) {
          return;
        }
        event.preventDefault();
        navigateTo(router, `/playlists/${playlist.id}`);
      }}
      className={cn(
        "flex h-8 items-center gap-2 rounded-[var(--control-radius)] px-2.5 text-sm text-sidebar-foreground/80 transition-colors hover:bg-accent hover:text-accent-foreground pointer-coarse:h-9",
        active && "bg-accent text-accent-foreground",
        over && "bg-accent ring-2 ring-primary/60",
      )}
    >
      <ListMusic className="size-4 shrink-0 text-muted-foreground" />
      <span className="min-w-0 flex-1 truncate">{playlist.name}</span>
      <span aria-hidden="true" className="hidden text-xs text-muted-foreground tabular sm:inline">
        {items.length}
      </span>
    </a>
  );
}

export function PlaylistsSidebar() {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const role = useSession((state) => state.user?.role);
  const playlists = usePlaylists();
  const openNew = usePlaylistDialogs((state) => state.openNewPlaylist);
  if (role === "guest" || role === undefined) return null;

  return (
    <section aria-label="Your playlists" className="flex min-h-0 flex-col gap-0.5">
      <div className="flex items-center justify-between px-2.5 py-1">
        <h2 className="text-xs font-medium uppercase tracking-wide text-muted-foreground">
          Your playlists
        </h2>
        <Button
          variant="ghost"
          size="icon"
          className="size-6 pointer-coarse:size-9"
          aria-label="New playlist"
          title="New playlist"
          onClick={() =>
            openNew({
              onCreated: (playlist) => navigateTo(router, `/playlists/${playlist.id}`),
            })
          }
        >
          <Plus className="size-4" />
        </Button>
      </div>
      <a
        href="/liked"
        aria-current={pathname === "/liked" ? "page" : undefined}
        className={sidebarLinkClass(pathname === "/liked")}
        onClick={(event) => {
          event.preventDefault();
          navigateTo(router, "/liked");
        }}
      >
        <Heart className="size-4 shrink-0" />
        <span className="truncate">Liked</span>
      </a>
      <a
        href="/history"
        aria-current={pathname === "/history" ? "page" : undefined}
        className={sidebarLinkClass(pathname === "/history")}
        onClick={(event) => {
          event.preventDefault();
          navigateTo(router, "/history");
        }}
      >
        <History className="size-4 shrink-0" />
        <span className="truncate">History</span>
      </a>
      <a
        href="/playlists"
        aria-current={pathname === "/playlists" ? "page" : undefined}
        className={sidebarLinkClass(pathname === "/playlists")}
        onClick={(event) => {
          event.preventDefault();
          navigateTo(router, "/playlists");
        }}
      >
        <ListMusic className="size-4 shrink-0" />
        <span className="truncate">All playlists</span>
      </a>
      <div className="mt-1 flex flex-col gap-0.5">
        {playlists.map((playlist) => (
          <SidebarPlaylistItem key={playlist.id} playlist={playlist} />
        ))}
        {playlists.length === 0 && (
          <p className="px-2.5 py-1 text-xs text-muted-foreground">No playlists yet</p>
        )}
      </div>
    </section>
  );
}
