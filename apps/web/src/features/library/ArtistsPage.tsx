import { SearchX, Users } from "lucide-react";
import { memo, useDeferredValue, useMemo, useState } from "react";
import type { Artist } from "../../api/types";
import { foldText } from "../../data/text";
import { store, useArtistCounts, useArtists, type ArtistSort } from "../../data/store";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { VirtualGrid } from "../../ui/virtual-grid";
import { Cover } from "../playlists/Cover";
import { formatCount } from "../playlists/format";
import { CollectionRow, MediaCard } from "./AlbumCard";
import { FilterInput } from "./FilterInput";
import { useArtistArtwork } from "./hooks";
import { SortSelect } from "./SortSelect";

const SORTS: readonly { value: ArtistSort; label: string }[] = [
  { value: "name", label: "Name" },
  { value: "tracks", label: "Track count" },
];

export const ArtistCard = memo(function ArtistCard({
  artist,
  sizes = "(min-width: 672px) 180px, 30vw",
}: {
  artist: Artist;
  sizes?: string;
}) {
  const counts = useArtistCounts(artist.id);
  const artworkId = useArtistArtwork(artist.id);
  return (
    <MediaCard
      to="/artists/$id"
      id={artist.id}
      testId="artist-row"
      title={artist.name}
      subtitle={formatCount(counts.tracks, "track")}
      cover={
        <Cover
          artworkId={artworkId}
          alt={artist.name}
          sizes={sizes}
          className="aspect-square w-full rounded-full"
        />
      }
      trackIds={() => store.getArtistTracks(artist.id).map((track) => track.id)}
      round
    />
  );
});

export const ArtistRow = memo(function ArtistRow({ artist }: { artist: Artist }) {
  const counts = useArtistCounts(artist.id);
  return (
    <CollectionRow
      to="/artists/$id"
      id={artist.id}
      testId="artist-hit"
      title={artist.name}
      subtitle={formatCount(counts.tracks, "track")}
      artworkId={useArtistArtwork(artist.id)}
      trackIds={() => store.getArtistTracks(artist.id).map((track) => track.id)}
      round
    />
  );
});

export function ArtistsPage() {
  const [sort, setSort] = useState<ArtistSort>("name");
  const [filter, setFilter] = useState("");
  const query = useDeferredValue(filter);
  const artists = useArtists(sort);
  const filtered = useMemo(() => {
    const needle = foldText(query.trim());
    return needle === "" ? artists : artists.filter((artist) => foldText(artist.name).includes(needle));
  }, [artists, query]);

  return (
    <Page id="artists-list" title="Artists">
      <PageHeader title="Artists" meta={formatCount(filtered.length, "artist")}>
        <FilterInput value={filter} onChange={setFilter} label="Filter artists" />
        <SortSelect
          value={sort}
          options={SORTS}
          onChange={setSort}
          label="Sort artists"
          testId="artists-sort"
        />
      </PageHeader>
      {artists.length === 0 ? (
        <EmptyState
          icon={<Users />}
          title="No artists yet"
          description="Artists appear here once music has been scanned or downloaded."
        />
      ) : filtered.length === 0 ? (
        <EmptyState icon={<SearchX />} title="No artists match" description={`Nothing matches “${query}”.`} />
      ) : (
        <VirtualGrid
          items={filtered}
          getKey={(artist) => artist.id}
          captionRem={3.75}
          compactColumns={3}
          minColumnRem={9.5}
          renderItem={(artist, width) => <ArtistCard artist={artist} sizes={`${width}px`} />}
        />
      )}
    </Page>
  );
}
