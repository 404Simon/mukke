import { useVirtualizer } from "@tanstack/react-virtual";
import { Disc3, Search } from "lucide-react";
import { useDeferredValue, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { store, useAlbums, type AlbumSort } from "../../data/store";
import { EmptyState } from "../../ui/empty-state";
import { Input } from "../../ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../../ui/select";
import { formatCount } from "../playlists/format";
import { AlbumCard } from "./AlbumCard";
import { filterAlbums } from "./logic";
import { useScrollRestore } from "./use-scroll-restore";

const COLUMN_GAP = 12;
const CARD_MIN = 160;
const SIDE_PADDING = 16;

const SORT_OPTIONS: { value: AlbumSort; label: string }[] = [
  { value: "title", label: "Title" },
  { value: "artist", label: "Artist" },
  { value: "year", label: "Year" },
  { value: "added", label: "Date added" },
];

function isAlbumSort(value: string): value is AlbumSort {
  return SORT_OPTIONS.some((option) => option.value === value);
}

function columnsForWidth(width: number): number {
  const contentWidth = Math.max(width - SIDE_PADDING * 2, CARD_MIN);
  return Math.max(2, Math.floor((contentWidth + COLUMN_GAP) / (CARD_MIN + COLUMN_GAP)));
}

export function AlbumsPage() {
  const [sort, setSort] = useState<AlbumSort>("title");
  const [filter, setFilter] = useState("");
  const deferredFilter = useDeferredValue(filter);
  const albums = useAlbums(sort);
  const parentRef = useRef<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(0);
  const columnsRef = useRef(2);
  const rowHeightRef = useRef(216);
  const anchorIndexRef = useRef<number | null>(null);
  const firstResetRef = useRef(true);

  const filtered = useMemo(
    () => filterAlbums(albums, deferredFilter, (artistId) => store.getArtist(artistId)?.name ?? ""),
    [albums, deferredFilter],
  );
  const hasGrid = albums.length > 0 && filtered.length > 0;

  useLayoutEffect(() => {
    const element = parentRef.current;
    if (element !== null) setWidth(element.clientWidth);
  }, []);

  useEffect(() => {
    const element = parentRef.current;
    if (element === null || typeof ResizeObserver === "undefined") return;
    setWidth(element.clientWidth);
    let raf = 0;
    const observer = new ResizeObserver(() => {
      if (raf !== 0) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        const nextWidth = element.clientWidth;
        const nextColumns = columnsForWidth(nextWidth);
        if (nextColumns !== columnsRef.current) {
          anchorIndexRef.current =
            Math.floor(element.scrollTop / rowHeightRef.current) * columnsRef.current;
        }
        setWidth((previous) => (previous === nextWidth ? previous : nextWidth));
      });
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      if (raf !== 0) cancelAnimationFrame(raf);
    };
  }, [hasGrid]);

  const contentWidth = Math.max(width - SIDE_PADDING * 2, CARD_MIN);
  const columns = columnsForWidth(width);
  const cardWidth = (contentWidth - COLUMN_GAP * (columns - 1)) / columns;
  const rowHeight = cardWidth + 56;
  const rowCount = filtered.length === 0 ? 0 : Math.ceil(filtered.length / columns);
  columnsRef.current = columns;
  rowHeightRef.current = rowHeight;

  const virtualizer = useVirtualizer({
    count: rowCount,
    getScrollElement: () => parentRef.current,
    estimateSize: () => rowHeight,
    overscan: 6,
  });
  useScrollRestore("album-grid", parentRef, virtualizer);

  useEffect(() => {
    virtualizer.measure();
    if (anchorIndexRef.current !== null) {
      const index = Math.floor(anchorIndexRef.current / columns);
      anchorIndexRef.current = null;
      virtualizer.scrollToIndex(index);
    }
  }, [rowHeight, columns, virtualizer]);

  useEffect(() => {
    if (firstResetRef.current) {
      firstResetRef.current = false;
      return;
    }
    if (parentRef.current !== null) parentRef.current.scrollTop = 0;
  }, [sort, deferredFilter]);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 flex-col gap-3 border-b border-border p-4 sm:flex-row sm:items-end sm:justify-between sm:p-6">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">Albums</h1>
          <p className="mt-0.5 text-sm text-muted-foreground">
            {deferredFilter.trim().length > 0
              ? `${formatCount(filtered.length, "album")} of ${formatCount(albums.length, "album")}`
              : formatCount(albums.length, "album")}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative w-full max-w-64 sm:w-56">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              aria-label="Filter albums"
              data-testid="albums-filter"
              placeholder="Filter by title or artist"
              value={filter}
              onChange={(event) => setFilter(event.target.value)}
              className="pl-8"
            />
          </div>
          <Select
            value={sort}
            onValueChange={(value) => {
              if (typeof value === "string" && isAlbumSort(value)) setSort(value);
            }}
          >
            <SelectTrigger
              aria-label="Sort albums"
              data-testid="albums-sort"
              className="w-40"
            >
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
        </div>
      </header>
      {albums.length === 0 ? (
        <div className="p-6">
          <EmptyState
            icon={<Disc3 className="size-5" />}
            title="No albums yet"
            description="Albums appear here once music has been scanned or downloaded."
          />
        </div>
      ) : filtered.length === 0 ? (
        <div className="p-6">
          <EmptyState
            icon={<Search className="size-5" />}
            title="No albums match"
            description={`Nothing matches “${deferredFilter}”.`}
          />
        </div>
      ) : (
        <div
          ref={parentRef}
          data-testid="album-grid"
          className="min-h-0 flex-1 overflow-auto overscroll-contain"
        >
          <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
            {virtualizer.getVirtualItems().map((virtualRow) => {
              const start = virtualRow.index * columns;
              const rowAlbums = filtered.slice(start, start + columns);
              return (
                <div
                  key={virtualRow.key}
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: virtualRow.size,
                    transform: `translateY(${virtualRow.start}px)`,
                    paddingLeft: SIDE_PADDING,
                    paddingRight: SIDE_PADDING,
                  }}
                >
                  <div
                    className="grid gap-3"
                    style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}
                  >
                    {rowAlbums.map((album) => (
                      <AlbumCard
                        key={album.id}
                        album={album}
                        sizes={`${Math.ceil(cardWidth)}px`}
                      />
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
