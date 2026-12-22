import { Link } from "@tanstack/react-router";
import { Disc3, Play, RefreshCw, Sparkles } from "lucide-react";
import { memo, useEffect, useMemo, useState, type ReactNode } from "react";
import { api, unwrap } from "../../api/client";
import type { Album } from "../../api/types";
import { useSession } from "../../data/session";
import {
  store,
  useAlbum,
  useAlbums,
  useArtist,
  useLibraryCounts,
  useLiked,
  useTrack,
} from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Skeleton } from "../../ui/skeleton";
import { Cover } from "../playlists/Cover";
import { formatCount } from "../playlists/format";
import { playTrackIds } from "./actions";
import { AlbumRow } from "./AlbumCard";
import { useEntityVersion } from "./hooks";
import { sampleAlbums, uniqueIds } from "./logic";
import { useRegisterCommands } from "./use-register-commands";

const RecentTrackCard = memo(function RecentTrackCard({
  trackId,
  index,
  ids,
}: {
  trackId: string;
  index: number;
  ids: readonly string[];
}) {
  const track = useTrack(trackId);
  const album = useAlbum(track?.albumId ?? "");
  const artist = useArtist(track?.artistIds[0] ?? "");
  const title = track?.title ?? "Unknown track";
  if (track === undefined) return null;
  return (
    <div
      data-testid="recent-track-card"
      data-track-id={trackId}
      className="group relative flex w-36 shrink-0 flex-col gap-2 rounded-[var(--radius-md)] p-1.5 hover:bg-accent/40 active:bg-accent/70 focus-within:bg-accent/40 sm:w-40"
    >
      <div className="relative">
        <Link
          to="/albums/$id"
          params={{ id: track.albumId }}
          aria-label={`Open album ${album?.title ?? title}`}
          className="block rounded-[var(--radius-md)]"
        >
          <Cover
            artworkId={track.artworkId ?? album?.artworkId}
            alt={title}
            className="aspect-square w-full rounded-[var(--radius-md)]"
            sizes="(min-width: 640px) 168px, 148px"
          />
        </Link>
        <Button
          size="icon"
          aria-label={`Play ${title}`}
          className="absolute right-2 bottom-2 opacity-0 shadow-lg group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 [@media(pointer:coarse)]:opacity-100"
          onClick={() => playTrackIds(ids, index, "Recently played")}
        >
          <Play className="size-4" />
        </Button>
      </div>
      <div className="min-w-0 px-0.5">
        <Link
          to="/albums/$id"
          params={{ id: track.albumId }}
          className="block truncate text-sm font-medium hover:underline"
        >
          {title}
        </Link>
        <p className="truncate text-xs text-muted-foreground">
          {artist?.name ?? "Unknown artist"}
        </p>
      </div>
    </div>
  );
});

function RecentTracks({ ids }: { ids: readonly string[] }) {
  return (
    <div data-testid="home-recently-played" className="flex gap-2 overflow-x-auto pb-2 [scrollbar-width:thin]">
      {ids.map((id, index) => (
        <RecentTrackCard key={id} trackId={id} index={index} ids={ids} />
      ))}
    </div>
  );
}

function HomeSection({
  title,
  action,
  children,
}: {
  title: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-3">
        <h2 className="text-base font-semibold tracking-tight">{title}</h2>
        {action}
      </div>
      {children}
    </section>
  );
}

export function HomePage() {
  const role = useSession((state) => state.user?.role);
  const guest = role === "guest";
  const canHistory = role === "admin" || role === "user";
  const counts = useLibraryCounts();
  const added = useAlbums("added");
  const recentAdded = useMemo(() => added.slice(0, 12), [added]);
  const likedIds = useLiked("album");
  const storeVersion = useEntityVersion("albums", "likes");
  const allAlbums = useAlbums("title");
  const [seed, setSeed] = useState(0);
  const [recentIds, setRecentIds] = useState<string[] | null>(null);
  const [recentError, setRecentError] = useState(false);

  useEffect(() => {
    if (!canHistory) {
      setRecentIds(null);
      setRecentError(false);
      return;
    }
    let cancelled = false;
    setRecentError(false);
    unwrap(api.GET("/api/v1/history", { params: { query: { limit: 50 } } }))
      .then((page) => {
        if (cancelled) return;
        setRecentIds(uniqueIds(page.items.map((item) => item.trackId)).slice(0, 12));
      })
      .catch(() => {
        if (cancelled) return;
        setRecentError(true);
        setRecentIds([]);
      });
    return () => {
      cancelled = true;
    };
  }, [canHistory]);

  const randomAlbums = useMemo(
    () => sampleAlbums(allAlbums, 12, seed),
    [allAlbums, seed],
  );
  const likedAlbums = useMemo(() => {
    void storeVersion;
    return likedIds
      .map((id) => store.getAlbum(id))
      .filter((album): album is Album => album !== undefined);
  }, [likedIds, storeVersion]);

  useRegisterCommands(
    () => [
      {
        id: "library.refresh-random",
        title: "Refresh random albums",
        section: "Library",
        keywords: ["home", "random", "shuffle", "discover"],
        icon: RefreshCw,
        run: () => setSeed((value) => value + 1),
      },
    ],
    [],
  );

  const emptyLibrary = counts.albums === 0 && counts.tracks === 0;

  return (
    <div className="flex flex-col">
      <header className="shrink-0 px-4 pt-4 sm:px-6 sm:pt-6">
        <h1 className="text-xl font-semibold tracking-tight">Home</h1>
        <p className="mt-0.5 text-sm text-muted-foreground">
          {formatCount(counts.tracks, "track")} · {formatCount(counts.albums, "album")}
        </p>
      </header>
      <div className="flex flex-col gap-6 p-4 sm:p-6">
        {emptyLibrary ? (
          <EmptyState
            icon={<Disc3 className="size-5" />}
            title="Your library is empty"
            description="Music that is scanned, uploaded or downloaded appears here."
          />
        ) : (
          <>
            <HomeSection title="Recently added">
              <AlbumRow albums={recentAdded} testId="home-recently-added" />
            </HomeSection>
            {canHistory && (
              <HomeSection title="Recently played">
                {recentIds === null ? (
                  <div className="flex gap-2">
                    {[0, 1, 2, 3, 4].map((index) => (
                      <Skeleton key={index} className="aspect-square w-36 shrink-0 sm:w-40" />
                    ))}
                  </div>
                ) : recentError ? (
                  <p className="text-sm text-muted-foreground">Couldn't load recently played.</p>
                ) : recentIds.length === 0 ? (
                  <p className="text-sm text-muted-foreground">Nothing played yet.</p>
                ) : (
                  <RecentTracks ids={recentIds} />
                )}
              </HomeSection>
            )}
            {!guest && (
              <HomeSection title="Liked albums">
                {likedAlbums.length === 0 ? (
                  <p className="text-sm text-muted-foreground">Albums you like appear here.</p>
                ) : (
                  <AlbumRow albums={likedAlbums} testId="home-liked-albums" />
                )}
              </HomeSection>
            )}
            <HomeSection
              title="Random albums"
              action={
                <Button
                  variant="outline"
                  size="sm"
                  aria-label="Refresh random albums"
                  data-testid="refresh-random-albums"
                  onClick={() => setSeed((value) => value + 1)}
                >
                  <RefreshCw className="size-3.5" />
                  Refresh
                </Button>
              }
            >
              {randomAlbums.length === 0 ? (
                <p className="flex items-center gap-2 text-sm text-muted-foreground">
                  <Sparkles className="size-4" />
                  No albums to discover yet.
                </p>
              ) : (
                <AlbumRow albums={randomAlbums} testId="home-random-albums" />
              )}
            </HomeSection>
          </>
        )}
      </div>
    </div>
  );
}
