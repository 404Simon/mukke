import { useRouter } from "@tanstack/react-router";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ListMusic, Plus } from "lucide-react";
import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Playlist } from "../../api/types";
import { usePlaylistSummary, usePlaylists } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Cover } from "./Cover";
import { formatCount, formatLongDuration } from "./format";
import { usePlaylistDialogs } from "./playlist-dialogs";
import { GuestEmpty, useIsGuest } from "./PageBits";

const COLUMN_GAP = 12;
const CARD_MIN = 160;

const PlaylistCard = memo(function PlaylistCard({ playlist }: { playlist: Playlist }) {
  const router = useRouter();
  const summary = usePlaylistSummary(playlist.id);

  return (
    <button
      type="button"
      data-testid="playlist-card"
      data-playlist-id={playlist.id}
      onClick={() => router.history.push(`/playlists/${playlist.id}`)}
      className="flex flex-col gap-3 rounded-[var(--radius-lg)] border border-border bg-card p-3 text-left text-card-foreground shadow-xs hover:bg-accent/40 active:bg-accent/70"
    >
      <Cover
        artworkId={summary.artworkId}
        alt={playlist.name}
        className="aspect-square w-full rounded-[var(--radius-md)]"
        sizes="(min-width: 1024px) 260px, (min-width: 640px) 45vw, 90vw"
      />
      <div className="min-w-0">
        <p className="truncate text-sm font-semibold">{playlist.name}</p>
        <p className="mt-0.5 line-clamp-2 min-h-8 text-xs text-muted-foreground">
          {playlist.description}
        </p>
        <p className="mt-1 text-xs text-muted-foreground tabular">
          {formatCount(summary.count, "track")} · {formatLongDuration(summary.durationMs)}
        </p>
      </div>
    </button>
  );
});

export function PlaylistsPage() {
  const guest = useIsGuest();
  const playlists = usePlaylists();
  const openNew = usePlaylistDialogs((state) => state.openNewPlaylist);
  const router = useRouter();
  const parentRef = useRef<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(0);

  useLayoutEffect(() => {
    const element = parentRef.current;
    if (element !== null) setWidth(element.clientWidth);
  }, []);

  useEffect(() => {
    const element = parentRef.current;
    if (element === null || typeof ResizeObserver === "undefined") return;
    setWidth(element.clientWidth);
    let raf = 0;
    const observer = new ResizeObserver(() => {
      if (raf !== 0) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        setWidth(element.clientWidth);
      });
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      if (raf !== 0) cancelAnimationFrame(raf);
    };
  }, [playlists.length > 0]);

  const sidePadding = width >= 640 ? 24 : 16;
  const contentWidth = Math.max(width - sidePadding * 2, CARD_MIN);
  const columns = Math.max(
    2,
    Math.floor((contentWidth + COLUMN_GAP) / (CARD_MIN + COLUMN_GAP)),
  );
  const cardWidth = (contentWidth - COLUMN_GAP * (columns - 1)) / columns;
  const rowHeight = cardWidth + 94;
  const rowCount = playlists.length === 0 ? 0 : Math.ceil(playlists.length / columns);

  const virtualizer = useVirtualizer({
    count: rowCount,
    getScrollElement: () => parentRef.current,
    estimateSize: () => rowHeight,
    overscan: 12,
    useFlushSync: false,
  });

  useEffect(() => {
    virtualizer.measure();
  }, [rowHeight, columns, virtualizer]);

  if (guest) return <GuestEmpty />;

  return (
    <div className="flex h-full min-h-0 flex-col">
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
        <div
          ref={parentRef}
          data-testid="playlists-grid"
          data-scroll-restoration-id="playlists-grid"
          className="min-h-0 flex-1 overflow-auto overscroll-contain"
        >
          <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
            {virtualizer.getVirtualItems().map((virtualRow) => {
              const start = virtualRow.index * columns;
              const rowPlaylists = playlists.slice(start, start + columns);
              return (
                <div
                  key={virtualRow.key}
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: virtualRow.size,
                    transform: `translateY(${virtualRow.start}px)`,
                    paddingLeft: sidePadding,
                    paddingRight: sidePadding,
                  }}
                >
                  <div
                    className="grid gap-3"
                    style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}
                  >
                    {rowPlaylists.map((playlist) => (
                      <PlaylistCard key={playlist.id} playlist={playlist} />
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
