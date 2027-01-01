import { Link } from "@tanstack/react-router";
import { Disc3, RefreshCw, Shuffle } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, unwrap } from "../../api/client";
import type { Album } from "../../api/types";
import { useSession } from "../../data/session";
import {
  store,
  useAlbum,
  useAlbums,
  useArtist,
  useLiked,
  useLibraryCounts,
} from "../../data/store";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { EmptyState } from "../../ui/empty-state";
import { useHeroSource } from "../../shell/motion";
import { Page, PageHeader } from "../../ui/page";
import { useArtworkTone } from "../../ui/tone";
import { Cover } from "../playlists/Cover";
import { playTrackIds, shuffleTrackIds } from "./actions";
import { AlbumShelf } from "./AlbumCard";
import { useEntityVersion } from "./hooks";
import { sampleAlbums, uniqueIds } from "./logic";
import { SectionTitle } from "./Shelf";
import { isRowControl, TrackLine } from "./TrackLine";
import { TrackMenuItems } from "./TrackMenuItems";
import { useRegisterCommands } from "./use-register-commands";
import { closestElement } from "../../ui/utils";

const SHELF_SIZE = 16;
const TILE_COUNT = 8;
const RECENT_TRACKS = 9;

function AlbumTile({ albumId }: { albumId: string }) {
  const album = useAlbum(albumId);
  const artist = useArtist(album?.artistId ?? "");
  const tone = useArtworkTone(album?.artworkId, album?.title);
  const hero = useHeroSource(`tile:${albumId}`);
  if (album === undefined) return null;
  return (
    <Link
      to="/albums/$id"
      params={{ id: album.id }}
      style={tone}
      onClick={hero.prepare}
      className="toned hover-wash flex h-16 items-center gap-3 overflow-hidden rounded-lg bg-poster pr-3 transition-transform duration-(--quick) ease-(--ease-out) active:scale-[0.98] @2xl:h-24 @2xl:gap-4"
    >
      <div ref={hero.ref} className="aspect-square h-full">
        <Cover artworkId={album.artworkId} alt={album.title} sizes="96px" className="size-full rounded-none" />
      </div>
      <span className="min-w-0">
        <span className="poster line-clamp-2 text-xl @2xl:text-3xl">{album.title}</span>
        <span className="mt-0.5 hidden truncate text-sm text-foreground/80 @2xl:block">
          {artist?.name}
        </span>
      </span>
    </Link>
  );
}

function RecentTracks({ ids }: { ids: readonly string[] }) {
  const [menuId, setMenuId] = useState<string | null>(null);
  const play = (id: string) => playTrackIds(ids, ids.indexOf(id), "Recently played");
  return (
    <section className="flex flex-col gap-2">
      <SectionTitle title="Recently played" />
      <ContextMenu>
        <ContextMenuTrigger
          onContextMenu={(event) => {
            const row = closestElement(event.target, "[data-track-id]");
            setMenuId(row?.dataset.trackId ?? null);
          }}
        >
          <div
            data-testid="home-recently-played"
            className="grid gap-x-2 px-2 @2xl:grid-cols-2 @2xl:px-4 @5xl:grid-cols-3"
          >
            {ids.map((id) => (
              <div key={id} className="@container min-w-0">
                <TrackLine
                  trackId={id}
                  onPlay={() => play(id)}
                  onClick={(event) => {
                    if (!isRowControl(event.target)) play(id);
                  }}
                  className="mx-0 @2xl:mx-0"
                />
              </div>
            ))}
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent>
          {menuId !== null && <TrackMenuItems trackIds={[menuId]} onPlay={() => play(menuId)} />}
        </ContextMenuContent>
      </ContextMenu>
    </section>
  );
}

function useRecentTrackIds(enabled: boolean): string[] {
  const [ids, setIds] = useState<string[]>([]);
  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    unwrap(api.GET("/api/v1/history", { params: { query: { limit: 100 } } }))
      .then((page) => {
        if (!cancelled) setIds(uniqueIds(page.items.map((item) => item.trackId)));
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [enabled]);
  return ids;
}

export function HomePage() {
  const account = useSession((state) => state.user?.role !== "guest");
  const added = useAlbums("added");
  const empty = useLibraryCounts().tracks === 0;
  const likedIds = useLiked("album");
  const libraryVersion = useEntityVersion("albums", "tracks");
  const [seed, setSeed] = useState(0);
  const recentIds = useRecentTrackIds(account);

  const recentTracks = useMemo(() => {
    void libraryVersion;
    return recentIds.filter((id) => store.getTrack(id) !== undefined);
  }, [recentIds, libraryVersion]);
  const tileIds = useMemo(
    () => uniqueIds(recentTracks.map((id) => store.getTrack(id)?.albumId ?? "")).slice(0, TILE_COUNT),
    [recentTracks],
  );
  const likedAlbums = useMemo(() => {
    void libraryVersion;
    return likedIds.map((id) => store.getAlbum(id)).filter((album): album is Album => album !== undefined);
  }, [likedIds, libraryVersion]);
  const picks = useMemo(() => sampleAlbums(added, SHELF_SIZE, seed), [added, seed]);

  const pageCommands = useMemo(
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
  useRegisterCommands(pageCommands);

  return (
    <Page id="home-page" title="Home" className="flex flex-col gap-9">
      <div>
        <PageHeader title="Home">
          {!empty && (
            <Button
              onClick={() =>
                shuffleTrackIds(
                  store.getSortedTracks().map((track) => track.id),
                  "All tracks",
                )
              }
            >
              <Shuffle />
              Shuffle everything
            </Button>
          )}
        </PageHeader>
        {tileIds.length > 0 && (
          <div className="grid grid-cols-2 gap-2 px-4 @2xl:gap-3 @2xl:px-7 @5xl:grid-cols-4">
            {tileIds.map((id) => (
              <AlbumTile key={id} albumId={id} />
            ))}
          </div>
        )}
      </div>
      {empty ? (
        <EmptyState
          icon={<Disc3 />}
          title="Your library is empty"
          description="Music that is scanned, uploaded or downloaded appears here."
        />
      ) : (
        <>
          <AlbumShelf
            title="Recently added"
            albums={added.slice(0, SHELF_SIZE)}
            testId="home-recently-added"
          />
          {recentTracks.length > 0 && <RecentTracks ids={recentTracks.slice(0, RECENT_TRACKS)} />}
          <AlbumShelf title="Liked albums" albums={likedAlbums} testId="home-liked-albums" />
          <AlbumShelf
            title="Pulled from the shelf"
            albums={picks}
            testId="home-random-albums"
            action={
              <Button
                variant="ghost"
                size="icon"
                aria-label="Refresh random albums"
                data-testid="refresh-random-albums"
                onClick={() => setSeed((value) => value + 1)}
              >
                <RefreshCw />
              </Button>
            }
          />
        </>
      )}
    </Page>
  );
}
