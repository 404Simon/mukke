import { useRouter } from "@tanstack/react-router";
import { Heart, Play, Shuffle, UserRound } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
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
import { Page } from "../../ui/page";
import { useArtworkTone } from "../../ui/tone";
import { Cover } from "../playlists/Cover";
import { formatCount } from "../playlists/format";
import { LikeButton } from "../playlists/LikeButton";
import { playTrackIds, shuffleTrackIds, toggleLikeIds } from "./actions";
import { AlbumShelf } from "./AlbumCard";
import { CollectionHeader, Dot, HEADER_COVER_SIZES } from "./CollectionHeader";
import { useArtistArtwork } from "./hooks";
import { groupArtistAlbums } from "./logic";
import { RadioButton } from "./RadioButton";
import { SectionTitle } from "./Shelf";
import { TrackList } from "./TrackList";
import { useRegisterCommands } from "./use-register-commands";

export function ArtistPage({ artistId }: { artistId: string }) {
  const router = useRouter();
  const artist = useArtist(artistId);
  const albums = useArtistAlbums(artistId);
  const tracks = useArtistTracks(artistId);
  const trackIds = useMemo(() => tracks.map((track) => track.id), [tracks]);
  const groups = useMemo(() => groupArtistAlbums(albums), [albums]);
  const [appearsOn, setAppearsOn] = useState<Album[]>([]);
  const role = useSession((state) => state.user?.role);
  const guest = role === "guest";
  const liked = useIsLiked("artist", artistId);
  const artworkId = useArtistArtwork(artistId);
  const tone = useArtworkTone(artworkId, artist?.name);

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

  const pageCommands = useMemo(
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
  useRegisterCommands(pageCommands);

  if (artist === undefined) {
    return (
      <Page id="artist-page">
        <EmptyState
          className="min-h-dvh"
          icon={<UserRound />}
          title="Artist not found"
          description="They may have been removed from the library."
          action={<Button onClick={() => router.history.push("/artists")}>Back to artists</Button>}
        />
      </Page>
    );
  }

  return (
    <Page id="artist-page" title={artist.name} tone={tone} fade className="flex flex-col gap-8">
      <div>
        <CollectionHeader
          title={artist.name}
          titleTestId="artist-title"
          cover={<Cover artworkId={artworkId} alt={artist.name} eager sizes={HEADER_COVER_SIZES} />}
          round
          meta={
            <>
              {albums.length > 0 && (
                <>
                  <span>{formatCount(albums.length, "album")}</span>
                  <Dot />
                </>
              )}
              <span>{formatCount(tracks.length, "track")}</span>
            </>
          }
          actions={
            <>
              <Button
                size="lg"
                data-testid="artist-play"
                disabled={trackIds.length === 0}
                onClick={() => playTrackIds(trackIds, 0, artist.name)}
              >
                <Play className="fill-current" />
                Play
              </Button>
              <Button
                size="lg"
                variant="outline"
                data-testid="artist-shuffle"
                disabled={trackIds.length === 0}
                onClick={() => shuffleTrackIds(trackIds, artist.name)}
              >
                <Shuffle />
                Shuffle
              </Button>
              {!guest && (
                <LikeButton kind="artist" itemId={artistId} label={artist.name} className="text-foreground" />
              )}
              <RadioButton trackIds={trackIds} title={artist.name} />
            </>
          }
        />
      </div>
      <AlbumShelf title="Albums" albums={groups.albums} />
      <AlbumShelf title="Singles and EPs" albums={groups.singlesAndEps} />
      <AlbumShelf title="Appears on" albums={appearsOn} />
      {trackIds.length > 0 && (
        <section className="relative flex flex-col gap-2">
          <SectionTitle title="Tracks" />
          <TrackList trackIds={trackIds} contextLabel={artist.name} testId="artist-tracks" />
        </section>
      )}
    </Page>
  );
}
