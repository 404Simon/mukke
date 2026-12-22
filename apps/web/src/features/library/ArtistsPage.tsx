import { Link } from "@tanstack/react-router";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Users } from "lucide-react";
import { memo, useRef, useState } from "react";
import type { Artist } from "../../api/types";
import { useArtistCounts, useArtists, type ArtistSort } from "../../data/store";
import { EmptyState } from "../../ui/empty-state";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../../ui/select";
import { Cover } from "../playlists/Cover";
import { formatCount } from "../playlists/format";

const ROW_HEIGHT = 64;

const SORT_OPTIONS: { value: ArtistSort; label: string }[] = [
  { value: "name", label: "Name" },
  { value: "tracks", label: "Track count" },
];

function isArtistSort(value: string): value is ArtistSort {
  return SORT_OPTIONS.some((option) => option.value === value);
}

const ArtistRow = memo(function ArtistRow({ artist }: { artist: Artist }) {
  const counts = useArtistCounts(artist.id);
  return (
    <Link
      to="/artists/$id"
      params={{ id: artist.id }}
      data-testid="artist-row"
      data-artist-id={artist.id}
      className="flex h-16 items-center gap-3 border-b border-border/60 px-3 hover:bg-accent/40 active:bg-accent/70 sm:px-4"
    >
      <Cover
        artworkId={artist.artworkId}
        alt={artist.name}
        className="size-11 rounded-full"
        sizes="44px"
      />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{artist.name}</p>
        <p className="truncate text-xs text-muted-foreground tabular">
          {formatCount(counts.tracks, "track")} · {formatCount(counts.albums, "album")}
        </p>
      </div>
    </Link>
  );
});

export function ArtistsPage() {
  const [sort, setSort] = useState<ArtistSort>("name");
  const artists = useArtists(sort);
  const parentRef = useRef<HTMLDivElement | null>(null);
  const virtualizer = useVirtualizer({
    count: artists.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW_HEIGHT,
    getItemKey: (index) => artists[index]?.id ?? index,
    overscan: 12,
    useFlushSync: false,
  });

  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 flex-col gap-3 border-b border-border p-4 sm:flex-row sm:items-end sm:justify-between sm:p-6">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">Artists</h1>
          <p className="mt-0.5 text-sm text-muted-foreground">
            {formatCount(artists.length, "artist")}
          </p>
        </div>
        <Select
          value={sort}
          onValueChange={(value) => {
            if (typeof value === "string" && isArtistSort(value)) setSort(value);
          }}
        >
          <SelectTrigger aria-label="Sort artists" data-testid="artists-sort" className="w-44">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {SORT_OPTIONS.map((option) => (
              <SelectItem key={option.value} value={option.value}>
                {option.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </header>
      {artists.length === 0 ? (
        <div className="p-6">
          <EmptyState
            icon={<Users className="size-5" />}
            title="No artists yet"
            description="Artists appear here once music has been scanned or downloaded."
          />
        </div>
      ) : (
        <div
          ref={parentRef}
          data-testid="artists-list"
          data-scroll-restoration-id="artists-list"
          className="min-h-0 flex-1 overflow-auto overscroll-contain">
          <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
            {virtualizer.getVirtualItems().map((virtualRow) => {
              const artist = artists[virtualRow.index];
              if (artist === undefined) return null;
              return (
                <div
                  key={virtualRow.key}
                  className="absolute top-0 left-0 w-full"
                  style={{
                    height: virtualRow.size,
                    transform: `translateY(${virtualRow.start}px)`,
                  }}
                >
                  <ArtistRow artist={artist} />
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
