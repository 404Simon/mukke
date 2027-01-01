import { Link, useRouter } from "@tanstack/react-router";
import { Disc3, Ellipsis, Heart, ListEnd, Play, Shuffle } from "lucide-react";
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
import { Page } from "../../ui/page";
import { useArtworkTone } from "../../ui/tone";
import { AddToPlaylistMenuItems } from "../playlists";
import { Cover } from "../playlists/Cover";
import { formatCount, formatLongDuration } from "../playlists/format";
import { LikeButton } from "../playlists/LikeButton";
import { playTrackIds, queueIds, shuffleTrackIds, toggleLikeIds } from "./actions";
import { CollectionHeader, Dot, HEADER_COVER_SIZES } from "./CollectionHeader";
import { showContextMenuAt } from "./context-menu";
import { RadioButton } from "./RadioButton";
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
  const moreRef = useRef<HTMLSpanElement | null>(null);
  const tone = useArtworkTone(album?.artworkId, album?.title);

  const pageCommands = useMemo(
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
  useRegisterCommands(pageCommands);

  if (album === undefined) {
    return (
      <Page id="album-page">
        <EmptyState
          className="min-h-dvh"
          icon={<Disc3 />}
          title="Album not found"
          description="It may have been removed from the library."
          action={<Button onClick={() => router.history.push("/albums")}>Back to albums</Button>}
        />
      </Page>
    );
  }

  return (
    <Page id="album-page" title={album.title} tone={tone} fade>
      <ContextMenu>
        <ContextMenuTrigger data-testid="album-header" className="block">
          <CollectionHeader
            title={album.title}
            titleTestId="album-title"
            cover={<Cover artworkId={album.artworkId} alt={album.title} eager sizes={HEADER_COVER_SIZES} />}
            meta={
              <>
                <Link
                  to="/artists/$id"
                  params={{ id: album.artistId }}
                  className="font-semibold text-foreground hover:underline"
                >
                  {artist?.name ?? "Unknown artist"}
                </Link>
                {album.year !== undefined && album.year !== null && (
                  <>
                    <Dot />
                    <span>{album.year}</span>
                  </>
                )}
                <Dot />
                <span>{formatCount(tracks.length, "track")}</span>
                <Dot />
                <span>{formatLongDuration(totalMs)}</span>
              </>
            }
            actions={
              <>
                <Button
                  size="lg"
                  data-testid="album-play"
                  disabled={trackIds.length === 0}
                  onClick={() => playTrackIds(trackIds, 0, album.title)}
                >
                  <Play className="fill-current" />
                  Play
                </Button>
                <Button
                  size="lg"
                  variant="outline"
                  data-testid="album-shuffle"
                  disabled={trackIds.length === 0}
                  onClick={() => shuffleTrackIds(trackIds, album.title)}
                >
                  <Shuffle />
                  Shuffle
                </Button>
                {!guest && (
                  <LikeButton kind="album" itemId={albumId} label={album.title} className="text-foreground" />
                )}
                <RadioButton trackIds={trackIds} title={album.title} />
                <span ref={moreRef} className="inline-flex">
                  <Button
                    variant="ghost"
                    size="icon"
                    data-testid="album-actions"
                    aria-label="Album actions"
                    title="Album actions"
                    onClick={(event) => {
                      event.stopPropagation();
                      showContextMenuAt(event.currentTarget);
                    }}
                  >
                    <Ellipsis />
                  </Button>
                </span>
              </>
            }
          />
        </ContextMenuTrigger>
        <ContextMenuContent>
          <ContextMenuItem onClick={() => playTrackIds(trackIds, 0, album.title)}>
            <Play className="size-(--icon)" />
            Play
          </ContextMenuItem>
          <ContextMenuItem onClick={() => shuffleTrackIds(trackIds, album.title)}>
            <Shuffle className="size-(--icon)" />
            Shuffle
          </ContextMenuItem>
          <ContextMenuItem onClick={() => queueIds(trackIds)}>
            <ListEnd className="size-(--icon)" />
            Add to queue
          </ContextMenuItem>
          {!guest && (
            <>
              <ContextMenuSeparator />
              <AddToPlaylistMenuItems trackIds={trackIds} />
              <ContextMenuItem onClick={() => toggleLikeIds("album", [albumId])}>
                <Heart className="size-(--icon)" />
                {liked ? "Unlike" : "Like"}
              </ContextMenuItem>
            </>
          )}
        </ContextMenuContent>
      </ContextMenu>
      <div className="relative">
        <TrackList
          trackIds={trackIds}
          contextLabel={album.title}
          variant="album"
          testId="album-tracks"
        />
      </div>
    </Page>
  );
}
