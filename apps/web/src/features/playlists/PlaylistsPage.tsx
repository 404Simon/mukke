import { useRouter } from "@tanstack/react-router";
import { ListMusic, Plus } from "lucide-react";
import { useMemo } from "react";
import type { Playlist } from "../../api/types";
import { usePlaylistItems, usePlaylists, useTracks } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Cover } from "./Cover";
import { formatCount, formatLongDuration } from "./format";
import { usePlaylistDialogs } from "./playlist-dialogs";
import { GuestEmpty, useIsGuest } from "./PageBits";

function PlaylistCard({ playlist }: { playlist: Playlist }) {
  const router = useRouter();
  const items = usePlaylistItems(playlist.id);
  const tracks = useTracks(items.map((item) => item.trackId));
  const totalMs = useMemo(
    () => tracks.reduce((sum, track) => sum + track.durationMs, 0),
    [tracks],
  );
  const coverTrack = items[0] === undefined ? undefined : tracks[0];

  return (
    <button
      type="button"
      data-testid="playlist-card"
      data-playlist-id={playlist.id}
      onClick={() => router.history.push(`/playlists/${playlist.id}`)}
      className="flex flex-col gap-3 rounded-[var(--radius-lg)] border border-border bg-card p-3 text-left text-card-foreground shadow-xs transition-colors hover:bg-accent/40"
    >
      <Cover
        artworkId={coverTrack?.artworkId}
        alt={playlist.name}
        className="aspect-square w-full rounded-[var(--radius-md)]"
        sizes="(min-width: 1024px) 260px, (min-width: 640px) 45vw, 90vw"
      />
      <div className="min-w-0">
        <p className="truncate text-sm font-semibold">{playlist.name}</p>
        {playlist.description.length > 0 && (
          <p className="mt-0.5 line-clamp-2 text-xs text-muted-foreground">
            {playlist.description}
          </p>
        )}
        <p className="mt-1 text-xs text-muted-foreground tabular">
          {formatCount(items.length, "track")} · {formatLongDuration(totalMs)}
        </p>
      </div>
    </button>
  );
}

export function PlaylistsPage() {
  const guest = useIsGuest();
  const playlists = usePlaylists();
  const openNew = usePlaylistDialogs((state) => state.openNewPlaylist);
  const router = useRouter();
  if (guest) return <GuestEmpty />;

  return (
    <div className="flex h-full min-h-0 flex-col overflow-auto">
      <header className="flex shrink-0 items-center justify-between gap-3 border-b border-border p-4 sm:p-6">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">Playlists</h1>
          <p className="mt-0.5 text-sm text-muted-foreground">
            {formatCount(playlists.length, "playlist")}
          </p>
        </div>
        <Button
          onClick={() =>
            openNew({
              onCreated: (playlist) => router.history.push(`/playlists/${playlist.id}`),
            })
          }
        >
          <Plus className="size-4" />
          New playlist
        </Button>
      </header>
      {playlists.length === 0 ? (
        <div className="p-6">
          <EmptyState
            icon={<ListMusic className="size-5" />}
            title="No playlists yet"
            description="Create a playlist and start adding tracks."
            action={
              <Button
                onClick={() =>
                  openNew({
                    onCreated: (playlist) => router.history.push(`/playlists/${playlist.id}`),
                  })
                }
              >
                <Plus className="size-4" />
                New playlist
              </Button>
            }
          />
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-3 p-4 sm:grid-cols-3 sm:p-6 lg:grid-cols-4 xl:grid-cols-5">
          {playlists.map((playlist) => (
            <PlaylistCard key={playlist.id} playlist={playlist} />
          ))}
        </div>
      )}
    </div>
  );
}
