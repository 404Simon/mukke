import { Link, useRouter } from "@tanstack/react-router";
import { Disc3, Heart, ListEnd, Play, Shuffle, Ellipsis } from "lucide-react";
import { useMemo, useRef } from "react";
import { useSession } from "../../data/session";
import { useAlbum, useAlbumTracks, useArtist, useIsLiked } from "../../data/store";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { EmptyState } from "../../ui/empty-state";
import { AddToPlaylistMenuItems } from "../playlists";
import { Cover } from "../playlists/Cover";
import { formatCount, formatLongDuration } from "../playlists/format";
import { LikeButton } from "../playlists/LikeButton";
import { playTrackIds, queueIds, shuffleTrackIds, toggleLikeIds } from "./actions";
import { showContextMenuAt } from "./context-menu";
import { TrackList } from "./TrackList";
import { useRegisterCommands } from "./use-register-commands";

export function AlbumPage({ albumId }: { albumId: string }) {
  const router = useRouter();
  const album = useAlbum(albumId);
  const artist = useArtist(album?.artistId ?? "");
  const tracks = useAlbumTracks(albumId);
  const trackIds = useMemo(() => tracks.map((track) => track.id), [tracks]);
  const totalMs = useMemo(
    () => tracks.reduce((sum, track) => sum + track.durationMs, 0),
    [tracks],
  );
  const role = useSession((state) => state.user?.role);
  const guest = role === "guest";
  const liked = useIsLiked("album", albumId);
  const moreRef = useRef<HTMLButtonElement | null>(null);
  const title = album?.title ?? "Unknown album";

  useRegisterCommands(
    () => {
      if (album === undefined) return [];
      const commands = [
        {
          id: "library.album-play",
          title: "Play album",
          section: "Playback",
          keywords: ["play", "album", album.title],
          icon: Play,
          run: () => playTrackIds(trackIds, 0, album.title),
        },
        {
          id: "library.album-shuffle",
          title: "Shuffle album",
          section: "Playback",
          keywords: ["shuffle", "album", album.title],
          icon: Shuffle,
          run: () => shuffleTrackIds(trackIds, album.title),
        },
        {
          id: "library.album-queue",
          title: "Add album to queue",
          section: "Playback",
          keywords: ["queue", "album", "enqueue", album.title],
          icon: ListEnd,
          run: () => queueIds(trackIds),
        },
      ];
      if (!guest) {
        commands.push(
          {
            id: "library.album-like",
            title: liked ? "Unlike album" : "Like album",
            section: "Library",
            keywords: ["heart", "favorite", "album", album.title],
            icon: Heart,
            run: () => toggleLikeIds("album", [albumId]),
          },
          {
            id: "library.album-add-playlist",
            title: "Add album to playlist",
            section: "Library",
            keywords: ["playlist", "album", "add", album.title],
            icon: ListEnd,
            run: () => {
              if (moreRef.current !== null) showContextMenuAt(moreRef.current);
            },
          },
        );
      }
      return commands;
    },
    [album, trackIds, guest, liked, albumId],
  );

  if (album === undefined) {
    return (
      <div className="p-6">
        <EmptyState
          icon={<Disc3 className="size-5" />}
          title="Album not found"
          description="It may have been removed from the library."
          action={
            <Button variant="outline" onClick={() => router.history.push("/albums")}>
              Back to albums
            </Button>
          }
        />
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <ContextMenu>
        <ContextMenuTrigger
          data-testid="album-header"
          className="flex shrink-0 items-center gap-4 border-b border-border p-4 sm:gap-6 sm:p-6"
        >
          <Cover
            artworkId={album.artworkId}
            alt={album.title}
            eager
            className="size-24 shrink-0 rounded-[var(--radius-lg)] shadow-md sm:size-52"
            sizes="(min-width: 640px) 208px, 96px"
          />
          <div className="flex min-w-0 flex-1 flex-col gap-3">
            <div className="min-w-0">
              <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">
                Album
              </p>
              <h1
                data-testid="album-title"
                className="mt-1 truncate text-2xl font-semibold tracking-tight sm:text-3xl"
              >
                {album.title}
              </h1>
              <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-muted-foreground">
                <Link
                  to="/artists/$id"
                  params={{ id: album.artistId }}
                  className="font-medium text-foreground hover:underline"
                >
                  {artist?.name ?? "Unknown artist"}
                </Link>
                {album.year !== undefined && album.year !== null && (
                  <>
                    <span aria-hidden="true">·</span>
                    <span className="tabular">{album.year}</span>
                  </>
                )}
                <span aria-hidden="true">·</span>
                <span className="tabular">{formatCount(tracks.length, "track")}</span>
                <span aria-hidden="true">·</span>
                <span className="tabular">{formatLongDuration(totalMs)}</span>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <Button
                data-testid="album-play"
                disabled={trackIds.length === 0}
                onClick={() => playTrackIds(trackIds, 0, album.title)}
              >
                <Play className="size-4" />
                Play
              </Button>
              <Button
                variant="outline"
                data-testid="album-shuffle"
                disabled={trackIds.length === 0}
                onClick={() => shuffleTrackIds(trackIds, album.title)}
              >
                <Shuffle className="size-4" />
                Shuffle
              </Button>
              <Button
                variant="outline"
                disabled={trackIds.length === 0}
                onClick={() => queueIds(trackIds)}
              >
                <ListEnd className="size-4" />
                Add to queue
              </Button>
              {!guest && <LikeButton kind="album" itemId={albumId} label={album.title} />}
              <span ref={moreRef} className="inline-flex">
                <Button
                  variant="ghost"
                  size="icon"
                  data-testid="album-actions"
                  aria-label="Album actions"
                  title="Album actions"
                  className="text-muted-foreground"
                  onClick={(event) => {
                    event.stopPropagation();
                    showContextMenuAt(event.currentTarget);
                  }}
                >
                  <Ellipsis className="size-4" />
                </Button>
              </span>
            </div>
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent>
          <ContextMenuItem onClick={() => playTrackIds(trackIds, 0, album.title)}>
            <Play className="size-4" />
            Play
          </ContextMenuItem>
          <ContextMenuItem onClick={() => shuffleTrackIds(trackIds, album.title)}>
            <Shuffle className="size-4" />
            Shuffle
          </ContextMenuItem>
          <ContextMenuItem onClick={() => queueIds(trackIds)}>
            <ListEnd className="size-4" />
            Add to queue
          </ContextMenuItem>
          {!guest && <AddToPlaylistMenuItems trackIds={trackIds} />}
          {!guest && (
            <>
              <ContextMenuSeparator />
              <ContextMenuItem onClick={() => toggleLikeIds("album", [albumId])}>
                <Heart className="size-4" />
                {liked ? "Unlike" : "Like"}
              </ContextMenuItem>
            </>
          )}
        </ContextMenuContent>
      </ContextMenu>
      <TrackList
        trackIds={trackIds}
        contextLabel={title}
        discHeaders
        className="min-h-0 flex-1"
        testId="album-tracks"
      />
    </div>
  );
}
