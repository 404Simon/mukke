import { useRouter } from "@tanstack/react-router";
import { Play, Search, SearchX, X } from "lucide-react";
import { useDeferredValue, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { search, type SearchHit } from "../../data/search";
import { store, useAlbums } from "../../data/store";
import { useLayoutMode } from "../../shell/media";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Input } from "../../ui/input";
import { Page, PageHeader } from "../../ui/page";
import { useArtworkTone } from "../../ui/tone";
import { cn } from "../../ui/utils";
import { Cover } from "../playlists/Cover";
import { playTrackIds } from "./actions";
import { AlbumRow, AlbumShelf } from "./AlbumCard";
import { ArtistCard, ArtistRow } from "./ArtistsPage";
import { useArtistArtwork, useEntityVersion } from "./hooks";
import { sampleAlbums, splitSearchHits } from "./logic";
import { SectionTitle, Shelf } from "./Shelf";
import { SwipeToQueue } from "./SwipeToQueue";
import { TrackList } from "./TrackList";
import { useRegisterCommands } from "./use-register-commands";

// Auto-focus would pop the mobile keyboard over the results.
const FINE_POINTER =
  typeof window !== "undefined" &&
  window.matchMedia("(hover: hover) and (pointer: fine)").matches;

const HIT_LIMIT = 80;

interface TopHit {
  title: string;
  subtitle: string;
  artworkId: string | null | undefined;
  path: string;
  trackIds: () => string[];
  play: () => void;
}

function artistNames(ids: readonly string[]): string {
  return ids.map((id) => store.getArtist(id)?.name ?? "Unknown artist").join(", ");
}

function describeHit(
  hit: SearchHit,
  trackIds: readonly string[],
  contextLabel: string,
  artistArtwork: string | null,
): TopHit | null {
  if (hit.kind === "track") {
    const track = store.getTrack(hit.id);
    if (track === undefined) return null;
    return {
      title: track.title,
      subtitle: `Track by ${artistNames(track.artistIds)}`,
      artworkId: track.artworkId,
      path: `/albums/${track.albumId}`,
      trackIds: () => [hit.id],
      play: () => playTrackIds(trackIds, trackIds.indexOf(hit.id), contextLabel),
    };
  }
  if (hit.kind === "album") {
    const album = store.getAlbum(hit.id);
    if (album === undefined) return null;
    const albumTrackIds = () => store.getAlbumTracks(hit.id).map((track) => track.id);
    return {
      title: album.title,
      subtitle: `Album by ${artistNames([album.artistId])}`,
      artworkId: album.artworkId,
      path: `/albums/${hit.id}`,
      trackIds: albumTrackIds,
      play: () => playTrackIds(albumTrackIds(), 0, album.title),
    };
  }
  const artist = store.getArtist(hit.id);
  if (artist === undefined) return null;
  const artistTrackIds = () => store.getArtistTracks(hit.id).map((track) => track.id);
  return {
    title: artist.name,
    subtitle: "Artist",
    artworkId: artistArtwork,
    path: `/artists/${hit.id}`,
    trackIds: artistTrackIds,
    play: () => playTrackIds(artistTrackIds(), 0, artist.name),
  };
}

function TopResult({ hit, round }: { hit: TopHit; round: boolean }) {
  const router = useRouter();
  const tone = useArtworkTone(hit.artworkId, hit.title);
  return (
    <SwipeToQueue trackIds={hit.trackIds} className="mx-4 @2xl:mx-7">
      <div
        data-testid="search-top-result"
        style={tone}
        className="toned inked hover-wash flex items-center gap-4 overflow-hidden rounded-xl bg-poster p-3 @2xl:gap-6 @2xl:p-5"
      >
        <Cover
          artworkId={hit.artworkId}
          alt={hit.title}
          eager
          sizes="160px"
          className={cn("size-24 @2xl:size-40", round ? "rounded-full" : "rounded-md")}
        />
        <div className="min-w-0 flex-1">
          <button
            type="button"
            onClick={() => router.history.push(hit.path)}
            className="block max-w-full cursor-pointer text-left after:absolute after:inset-0"
          >
            <span className="poster line-clamp-2 pt-1 text-4xl @2xl:text-6xl">{hit.title}</span>
          </button>
          <p className="mt-1 truncate text-foreground/80">{hit.subtitle}</p>
        </div>
        <button
          type="button"
          aria-label={`Play ${hit.title}`}
          onClick={hit.play}
          className="relative grid size-14 shrink-0 cursor-pointer place-items-center rounded-full bg-primary text-primary-foreground hover:bg-primary/85 active:scale-95"
        >
          <Play className="ml-0.5 size-6 fill-current" />
        </button>
      </div>
    </SwipeToQueue>
  );
}

function Hits({ title, children }: { title: string; children: readonly ReactNode[] }) {
  if (children.length === 0) return null;
  return (
    <section className="flex flex-col gap-2">
      <SectionTitle title={title} />
      <div>{children}</div>
    </section>
  );
}

export function SearchPage({ initialQuery = "" }: { initialQuery?: string }) {
  const router = useRouter();
  const phone = useLayoutMode() === "phone";
  const version = useEntityVersion("artists", "albums", "tracks");
  const albums = useAlbums("added");
  const [query, setQuery] = useState(initialQuery);
  const deferredQuery = useDeferredValue(query).trim();
  const replaceTimerRef = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(replaceTimerRef.current), []);

  const hits = useMemo(() => {
    void version;
    return deferredQuery.length === 0 ? [] : search(deferredQuery, HIT_LIMIT);
  }, [deferredQuery, version]);
  const split = useMemo(() => splitSearchHits(hits), [hits]);
  const allTrackIds = useMemo(
    () => hits.filter((hit) => hit.kind === "track").map((hit) => hit.id),
    [hits],
  );
  const suggestions = useMemo(() => sampleAlbums(albums, 16, albums.length), [albums]);
  const contextLabel = `Search: ${deferredQuery}`;
  const artistArtwork = useArtistArtwork(split.top?.kind === "artist" ? split.top.id : "");
  const top = useMemo(() => {
    void version;
    return split.top === undefined
      ? null
      : describeHit(split.top, allTrackIds, contextLabel, artistArtwork);
  }, [split.top, allTrackIds, contextLabel, artistArtwork, version]);
  const trackHitIds = useMemo(() => split.tracks.map((hit) => hit.id), [split]);
  const albumHits = split.albums.flatMap((hit) => store.getAlbum(hit.id) ?? []);
  const artistHits = split.artists.flatMap((hit) => store.getArtist(hit.id) ?? []);

  const pageCommands = useMemo(
    () =>
      top === null
        ? []
        : [
            {
              id: "library.search-play-top",
              title: "Play top result",
              section: "Playback",
              keywords: ["search", "play", "result"],
              icon: Play,
              run: top.play,
            },
          ],
    [top],
  );
  useRegisterCommands(pageCommands);

  function onChange(value: string) {
    setQuery(value);
    window.clearTimeout(replaceTimerRef.current);
    replaceTimerRef.current = window.setTimeout(() => {
      if (router.history.location.state.nowPlaying === true) return;
      router.history.replace(
        value.trim().length > 0 ? `/search?q=${encodeURIComponent(value)}` : "/search",
      );
    }, 300);
  }

  return (
    <Page id="search-page" title="Search">
      <PageHeader title="Search" />
      <div className="relative mx-4 mb-7 max-w-2xl @2xl:mx-7">
        <Search className="pointer-events-none absolute top-1/2 left-4 size-5 -translate-y-1/2 text-muted-foreground" />
        <Input
          type="search"
          enterKeyHint="search"
          autoFocus={FINE_POINTER}
          aria-label="Search library"
          data-testid="search-input"
          placeholder="Tracks, albums, artists"
          value={query}
          onChange={(event) => onChange(event.target.value)}
          className="h-13 pr-13 pl-12 text-lg [&::-webkit-search-cancel-button]:hidden"
        />
        {query.length > 0 && (
          <Button
            variant="ghost"
            size="icon"
            aria-label="Clear search"
            className="absolute! top-1/2 right-1.5 -translate-y-1/2"
            onClick={() => onChange("")}
          >
            <X />
          </Button>
        )}
      </div>
      {deferredQuery.length === 0 ? (
        <AlbumShelf title="Not sure? Try one of these" albums={suggestions} />
      ) : top === null ? (
        <EmptyState
          icon={<SearchX />}
          title="No results"
          description={`Nothing in the library matches “${deferredQuery}”.`}
        />
      ) : (
        <div className="flex flex-col gap-9">
          <TopResult hit={top} round={split.top?.kind === "artist"} />
          {split.tracks.length > 0 && (
            <section className="flex flex-col gap-2">
              <SectionTitle title="Tracks" />
              <TrackList
                trackIds={trackHitIds}
                contextLabel={contextLabel}
                testId="search-tracks"
                rowTestId="search-track"
              />
            </section>
          )}
          {phone ? (
            <>
              <Hits title="Albums">{albumHits.map((album) => <AlbumRow key={album.id} album={album} />)}</Hits>
              <Hits title="Artists">{artistHits.map((artist) => <ArtistRow key={artist.id} artist={artist} />)}</Hits>
            </>
          ) : (
            <>
              <AlbumShelf title="Albums" albums={albumHits} />
              {artistHits.length > 0 && (
                <Shelf title="Artists">
                  {artistHits.map((artist) => (
                    <ArtistCard key={artist.id} artist={artist} />
                  ))}
                </Shelf>
              )}
            </>
          )}
        </div>
      )}
    </Page>
  );
}
