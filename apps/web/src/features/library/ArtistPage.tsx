import { useRouter } from "@tanstack/react-router";
import { Heart, Play, Shuffle, UserRound } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { api, unwrap } from "../../api/client";
import type { Album } from "../../api/types";
import { useSession } from "../../data/session";
import {
  useArtist,
  useArtistAlbums,
  useArtistTracks,
  useIsLiked,
} from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Cover } from "../playlists/Cover";
import { formatCount } from "../playlists/format";
import { LikeButton } from "../playlists/LikeButton";
import { playTrackIds, shuffleTrackIds, toggleLikeIds } from "./actions";
import { AlbumRow } from "./AlbumCard";
import { groupArtistAlbums } from "./logic";
import { TrackList } from "./TrackList";
import { useRegisterCommands } from "./use-register-commands";

function AlbumSection({ title, albums }: { title: string; albums: readonly Album[] }) {
  if (albums.length === 0) return null;
  return (
    <section className="flex flex-col gap-1">
      <h2 className="text-sm font-semibold tracking-tight">{title}</h2>
      <AlbumRow albums={albums} />
    </section>
  );
}

export function ArtistPage({ artistId }: { artistId: string }) {
  const router = useRouter();
  const pageRef = useRef<HTMLDivElement | null>(null);
  const artist = useArtist(artistId);
  const albums = useArtistAlbums(artistId);
  const tracks = useArtistTracks(artistId);
  const trackIds = useMemo(() => tracks.map((track) => track.id), [tracks]);
  const groups = useMemo(() => groupArtistAlbums(albums), [albums]);
  const [appearsOn, setAppearsOn] = useState<Album[]>([]);
  const role = useSession((state) => state.user?.role);
  const guest = role === "guest";
  const liked = useIsLiked("artist", artistId);
  const name = artist?.name ?? "Unknown artist";

  useEffect(() => {
    let cancelled = false;
    setAppearsOn([]);
    unwrap(api.GET("/api/v1/artists/{id}", { params: { path: { id: artistId } } }))
      .then((detail) => {
        if (!cancelled) setAppearsOn(detail.appearsOn);
      })
      .catch(() => {
        if (!cancelled) setAppearsOn([]);
      });
    return () => {
      cancelled = true;
    };
  }, [artistId]);

  useRegisterCommands(
    () => {
      if (artist === undefined) return [];
      const commands = [
        {
          id: "library.artist-play",
          title: "Play artist",
          section: "Playback",
          keywords: ["play", "artist", artist.name],
          icon: Play,
          run: () => playTrackIds(trackIds, 0, artist.name),
        },
        {
          id: "library.artist-shuffle",
          title: "Shuffle artist",
          section: "Playback",
          keywords: ["shuffle", "artist", artist.name],
          icon: Shuffle,
          run: () => shuffleTrackIds(trackIds, artist.name),
        },
      ];
      if (!guest) {
        commands.push({
          id: "library.artist-like",
          title: liked ? "Unlike artist" : "Like artist",
          section: "Library",
          keywords: ["heart", "favorite", "artist", artist.name],
          icon: Heart,
          run: () => toggleLikeIds("artist", [artistId]),
        });
      }
      return commands;
    },
    [artist, trackIds, guest, liked, artistId],
  );

  if (artist === undefined) {
    return (
      <div className="p-6">
        <EmptyState
          icon={<UserRound className="size-5" />}
          title="Artist not found"
          description="They may have been removed from the library."
          action={
            <Button variant="outline" onClick={() => router.history.push("/artists")}>
              Back to artists
            </Button>
          }
        />
      </div>
    );
  }

  return (
    <div
      ref={pageRef}
      data-scroll-restoration-id="artist-page"
      className="h-full min-h-0 overflow-auto overscroll-contain"
    >
      <header className="flex items-center gap-4 border-b border-border p-4 sm:gap-6 sm:p-6">
        <Cover
          artworkId={artist.artworkId}
          alt={artist.name}
          eager
          className="size-20 shrink-0 rounded-full shadow-md sm:size-40"
          sizes="(min-width: 640px) 160px, 80px"
        />
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          <div className="min-w-0">
            <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">
              Artist
            </p>
            <h1
              data-testid="artist-title"
              className="mt-1 truncate text-2xl font-semibold tracking-tight sm:text-3xl"
            >
              {artist.name}
            </h1>
            <p className="mt-1.5 text-sm text-muted-foreground tabular">
              {formatCount(albums.length, "album")} · {formatCount(tracks.length, "track")}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button
              data-testid="artist-play"
              disabled={trackIds.length === 0}
              onClick={() => playTrackIds(trackIds, 0, artist.name)}
            >
              <Play className="size-4" />
              Play
            </Button>
            <Button
              variant="outline"
              data-testid="artist-shuffle"
              disabled={trackIds.length === 0}
              onClick={() => shuffleTrackIds(trackIds, artist.name)}
            >
              <Shuffle className="size-4" />
              Shuffle
            </Button>
            {!guest && <LikeButton kind="artist" itemId={artistId} label={artist.name} />}
          </div>
        </div>
      </header>
      <div className="flex flex-col gap-4 p-4 sm:p-6">
        {(groups.albums.length > 0 ||
          groups.singlesAndEps.length > 0 ||
          appearsOn.length > 0) && (
          <div className="flex flex-col gap-4">
            <AlbumSection title="Albums" albums={groups.albums} />
            <AlbumSection title="Singles and EPs" albums={groups.singlesAndEps} />
            <AlbumSection title="Appears on" albums={appearsOn} />
          </div>
        )}
        <section className="flex flex-col gap-2">
          <div className="flex items-baseline justify-between gap-2">
            <h2 className="text-base font-semibold tracking-tight">Tracks</h2>
            <span className="text-xs text-muted-foreground tabular">
              {formatCount(tracks.length, "track")}
            </span>
          </div>
          {tracks.length === 0 ? (
            <p className="text-sm text-muted-foreground">No tracks for this artist.</p>
          ) : (
            <TrackList
              trackIds={trackIds}
              contextLabel={name}
              scrollElement={pageRef}
              testId="artist-tracks"
            />
          )}
        </section>
      </div>
    </div>
  );
}
