import { Link, useRouter } from "@tanstack/react-router";
import { Play, Search, UserRound } from "lucide-react";
import { useMemo, useState } from "react";
import type { Album, Artist, Track } from "../../api/types";
import { search, type SearchHit } from "../../data/search";
import { store, useAlbum, useAlbumTracks, useArtist, useArtistTracks, useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Input } from "../../ui/input";
import { ArtistNames } from "../playlists/Artists";
import { Cover } from "../playlists/Cover";
import { formatDuration } from "../playlists/format";
import { AlbumCard } from "./AlbumCard";
import { playTrackIds } from "./actions";
import { useStoreVersion } from "./hooks";
import { splitSearchHits } from "./logic";
import { TRACK_ROW_HEIGHT, TrackList } from "./TrackList";
import { useRegisterCommands } from "./use-register-commands";

function TopTrack({
  track,
  trackIds,
  index,
  contextLabel,
}: {
  track: Track;
  trackIds: readonly string[];
  index: number;
  contextLabel: string;
}) {
  const album = useAlbum(track.albumId);
  return (
    <div
      data-testid="search-top-result"
      className="flex items-center gap-3 rounded-[var(--radius-lg)] border border-border bg-card p-3"
    >
      <Cover
        artworkId={track.artworkId ?? album?.artworkId}
        alt={track.title}
        className="size-16 rounded-[var(--radius-md)]"
        sizes="64px"
      />
      <div className="min-w-0 flex-1">
        <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">Track</p>
        <Link
          to="/albums/$id"
          params={{ id: track.albumId }}
          className="block truncate text-base font-semibold hover:underline"
        >
          {track.title}
        </Link>
        <p className="truncate text-sm text-muted-foreground">
          <ArtistNames ids={track.artistIds} />
          {album !== undefined ? ` · ${album.title}` : ""}
        </p>
      </div>
      <span className="hidden text-xs text-muted-foreground tabular sm:block">
        {formatDuration(track.durationMs)}
      </span>
      <Button
        aria-label={`Play ${track.title}`}
        onClick={() => playTrackIds(trackIds, index, contextLabel)}
      >
        <Play className="size-4" />
        Play
      </Button>
    </div>
  );
}

function TopAlbum({ album }: { album: Album }) {
  const artist = useArtist(album.artistId);
  const tracks = useAlbumTracks(album.id);
  return (
    <div
      data-testid="search-top-result"
      className="flex items-center gap-3 rounded-[var(--radius-lg)] border border-border bg-card p-3"
    >
      <Cover
        artworkId={album.artworkId}
        alt={album.title}
        className="size-16 rounded-[var(--radius-md)]"
        sizes="64px"
      />
      <div className="min-w-0 flex-1">
        <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">Album</p>
        <Link
          to="/albums/$id"
          params={{ id: album.id }}
          className="block truncate text-base font-semibold hover:underline"
        >
          {album.title}
        </Link>
        <p className="truncate text-sm text-muted-foreground">
          {artist?.name ?? "Unknown artist"}
          {album.year !== undefined && album.year !== null ? ` · ${album.year}` : ""}
        </p>
      </div>
      <Button
        aria-label={`Play ${album.title}`}
        disabled={tracks.length === 0}
        onClick={() =>
          playTrackIds(
            tracks.map((track) => track.id),
            0,
            album.title,
          )
        }
      >
        <Play className="size-4" />
        Play
      </Button>
    </div>
  );
}

function TopArtist({ artist }: { artist: Artist }) {
  const tracks = useArtistTracks(artist.id);
  return (
    <div
      data-testid="search-top-result"
      className="flex items-center gap-3 rounded-[var(--radius-lg)] border border-border bg-card p-3"
    >
      <Cover
        artworkId={artist.artworkId}
        alt={artist.name}
        className="size-16 rounded-full"
        sizes="64px"
      />
      <div className="min-w-0 flex-1">
        <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">Artist</p>
        <Link
          to="/artists/$id"
          params={{ id: artist.id }}
          className="block truncate text-base font-semibold hover:underline"
        >
          {artist.name}
        </Link>
        <p className="truncate text-sm text-muted-foreground">{tracks.length} tracks</p>
      </div>
      <Button
        aria-label={`Play ${artist.name}`}
        disabled={tracks.length === 0}
        onClick={() =>
          playTrackIds(
            tracks.map((track) => track.id),
            0,
            artist.name,
          )
        }
      >
        <Play className="size-4" />
        Play
      </Button>
    </div>
  );
}

function TopResult({
  hit,
  allTrackIds,
  contextLabel,
}: {
  hit: SearchHit;
  allTrackIds: readonly string[];
  contextLabel: string;
}) {
  const track = useTrack(hit.kind === "track" ? hit.id : "");
  const album = useAlbum(hit.kind === "album" ? hit.id : "");
  const artist = useArtist(hit.kind === "artist" ? hit.id : "");
  if (hit.kind === "track") {
    if (track === undefined) return null;
    const index = allTrackIds.indexOf(track.id);
    return (
      <TopTrack
        track={track}
        trackIds={allTrackIds}
        index={index < 0 ? 0 : index}
        contextLabel={contextLabel}
      />
    );
  }
  if (hit.kind === "album") {
    return album === undefined ? null : <TopAlbum album={album} />;
  }
  return artist === undefined ? null : <TopArtist artist={artist} />;
}

function ArtistResult({ artistId }: { artistId: string }) {
  const artist = useArtist(artistId);
  if (artist === undefined) return null;
  return (
    <Link
      to="/artists/$id"
      params={{ id: artistId }}
      data-testid="search-artist"
      className="flex items-center gap-3 rounded-[var(--radius-md)] border border-border p-2 hover:bg-accent/40"
    >
      <Cover
        artworkId={artist.artworkId}
        alt={artist.name}
        className="size-10 rounded-full"
        sizes="40px"
      />
      <span className="min-w-0 flex-1 truncate text-sm font-medium">{artist.name}</span>
      <UserRound className="size-4 shrink-0 text-muted-foreground" />
    </Link>
  );
}

export function SearchPage({ initialQuery = "" }: { initialQuery?: string }) {
  const router = useRouter();
  const version = useStoreVersion();
  const [query, setQuery] = useState(initialQuery);

  const hits = useMemo(() => {
    void version;
    return query.trim().length === 0 ? [] : search(query, 50);
  }, [query, version]);
  const split = useMemo(() => splitSearchHits(hits), [hits]);
  const allTrackIds = useMemo(
    () => hits.filter((hit) => hit.kind === "track").map((hit) => hit.id),
    [hits],
  );
  const contextLabel = query.trim().length > 0 ? `Search: ${query.trim()}` : "Search";

  function playTopResult() {
    const top = split.top;
    if (top === undefined) return;
    if (top.kind === "track") {
      const index = allTrackIds.indexOf(top.id);
      playTrackIds(allTrackIds, index < 0 ? 0 : index, contextLabel);
    } else if (top.kind === "album") {
      const tracks = store.getAlbumTracks(top.id);
      playTrackIds(
        tracks.map((track) => track.id),
        0,
        store.getAlbum(top.id)?.title ?? "Album",
      );
    } else {
      const tracks = store.getArtistTracks(top.id);
      playTrackIds(
        tracks.map((track) => track.id),
        0,
        store.getArtist(top.id)?.name ?? "Artist",
      );
    }
  }

  useRegisterCommands(
    () =>
      split.top === undefined
        ? []
        : [
            {
              id: "library.search-play-top",
              title: "Play top result",
              section: "Playback",
              keywords: ["search", "play", "result"],
              icon: Play,
              run: playTopResult,
            },
          ],
    [split.top, allTrackIds, contextLabel, version],
  );

  function onChange(value: string) {
    setQuery(value);
    router.history.replace(
      value.trim().length > 0 ? `/search?q=${encodeURIComponent(value)}` : "/search",
    );
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="shrink-0 border-b border-border p-4 sm:p-6">
        <h1 className="text-xl font-semibold tracking-tight">Search</h1>
        <div className="relative mt-3 max-w-xl">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            autoFocus
            aria-label="Search library"
            data-testid="search-input"
            placeholder="Search titles, artists and albums"
            value={query}
            onChange={(event) => onChange(event.target.value)}
            className="pl-8"
          />
        </div>
      </header>
      <div className="min-h-0 flex-1 overflow-auto p-4 sm:p-6">
        {query.trim().length === 0 ? (
          <EmptyState
            icon={<Search className="size-5" />}
            title="Search your library"
            description="Type to search titles, artists and albums locally. Results update as you type."
          />
        ) : hits.length === 0 ? (
          <EmptyState
            icon={<Search className="size-5" />}
            title="No results"
            description={`Nothing matches “${query.trim()}”.`}
          />
        ) : (
          <div className="flex flex-col gap-6">
            {split.top !== undefined && (
              <section className="flex flex-col gap-2">
                <h2 className="text-sm font-semibold tracking-tight">Top result</h2>
                <TopResult
                  hit={split.top}
                  allTrackIds={allTrackIds}
                  contextLabel={contextLabel}
                />
              </section>
            )}
            {split.artists.length > 0 && (
              <section className="flex flex-col gap-2">
                <h2 className="text-sm font-semibold tracking-tight">Artists</h2>
                <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                  {split.artists.map((hit) => (
                    <ArtistResult key={hit.id} artistId={hit.id} />
                  ))}
                </div>
              </section>
            )}
            {split.albums.length > 0 && (
              <section className="flex flex-col gap-2">
                <h2 className="text-sm font-semibold tracking-tight">Albums</h2>
                <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
                  {split.albums.map((hit) => {
                    const album = store.getAlbum(hit.id);
                    return album === undefined ? null : <AlbumCard key={hit.id} album={album} />;
                  })}
                </div>
              </section>
            )}
            {split.tracks.length > 0 && (
              <section className="flex flex-col gap-2">
                <h2 className="text-sm font-semibold tracking-tight">Tracks</h2>
                <div
                  className="min-h-0 shrink-0 overflow-hidden rounded-[var(--radius-md)] border border-border"
                  style={{
                    height: Math.min(
                      420,
                      Math.max(TRACK_ROW_HEIGHT, split.tracks.length * TRACK_ROW_HEIGHT),
                    ),
                  }}
                >
                  <TrackList
                    trackIds={split.tracks.map((hit) => hit.id)}
                    contextLabel={contextLabel}
                    className="h-full"
                    testId="search-tracks"
                  />
                </div>
              </section>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
