import { Disc3, SearchX } from "lucide-react";
import { useDeferredValue, useMemo, useState } from "react";
import { store, useAlbums, type AlbumSort } from "../../data/store";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { VirtualGrid } from "../../ui/virtual-grid";
import { formatCount } from "../playlists/format";
import { AlbumCard } from "./AlbumCard";
import { FilterInput } from "./FilterInput";
import { filterAlbums } from "./logic";
import { SortSelect } from "./SortSelect";

const SORTS: readonly { value: AlbumSort; label: string }[] = [
  { value: "title", label: "Title" },
  { value: "artist", label: "Artist" },
  { value: "year", label: "Year" },
  { value: "added", label: "Date added" },
];

export function AlbumsPage() {
  const [sort, setSort] = useState<AlbumSort>("title");
  const [filter, setFilter] = useState("");
  const query = useDeferredValue(filter);
  const albums = useAlbums(sort);
  const filtered = useMemo(
    () => filterAlbums(albums, query, (artistId) => store.getArtist(artistId)?.name ?? ""),
    [albums, query],
  );

  return (
    <Page id="album-grid" title="Albums">
      <PageHeader title="Albums" meta={formatCount(filtered.length, "album")}>
        <FilterInput value={filter} onChange={setFilter} label="Filter albums" testId="albums-filter" />
        <SortSelect
          value={sort}
          options={SORTS}
          onChange={setSort}
          label="Sort albums"
          testId="albums-sort"
        />
      </PageHeader>
      {albums.length === 0 ? (
        <EmptyState
          icon={<Disc3 />}
          title="No albums yet"
          description="Albums appear here once music has been scanned or downloaded."
        />
      ) : filtered.length === 0 ? (
        <EmptyState icon={<SearchX />} title="No albums match" description={`Nothing matches “${query}”.`} />
      ) : (
        <VirtualGrid
          items={filtered}
          getKey={(album) => album.id}
          captionRem={3.75}
          renderItem={(album, width) => <AlbumCard album={album} sizes={`${width}px`} />}
        />
      )}
    </Page>
  );
}
