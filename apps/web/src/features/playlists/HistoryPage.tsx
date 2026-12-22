import { ChartBar, Clock, Ellipsis, History as HistoryIcon, Play } from "lucide-react";
import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, unwrap } from "../../api/client";
import { useArtist, useAlbum, useTrack } from "../../data/store";
import { cssPx } from "../../shell/media";
import { Button } from "../../ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "../../ui/context-menu";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { Tabs, TabsList, TabsPanel, TabsTab } from "../../ui/tabs";
import { showContextMenuAt } from "../library/context-menu";
import { AddToPlaylistMenuItems } from "./AddToPlaylistMenuItems";
import type { HistoryItem, StatsRange, TopKind, TopStat } from "./api-types";
import { ArtistNames } from "./Artists";
import { Cover } from "./Cover";
import { formatDuration } from "./format";
import { groupHistory, type HistoryRow } from "./history-utils";
import { LikeButton } from "./LikeButton";
import { GuestEmpty, useIsGuest } from "./PageBits";
import { playTracks } from "./playback";
import { VirtualList } from "../../ui/virtual-list";

const HISTORY_PAGE_SIZE = 100;
const ROW_HEIGHT = cssPx("--row-h", 48);
const DAY_HEADER_HEIGHT = 32;

const HistoryTrackRow = memo(function HistoryTrackRow({ item }: { item: HistoryItem }) {
  const track = useTrack(item.trackId);
  const title = track?.title ?? "Unknown track";
  return (
    <div
      data-testid="history-item"
      data-item-id={item.id}
      data-track-id={item.trackId}
      onClick={(event) => {
        if ((event.target as HTMLElement).closest("button, a") !== null) return;
        playTracks([item.trackId], 0, "History");
      }}
      className="flex h-(--row-h) touch-manipulation items-center gap-3 border-b border-border/60 px-3 select-none hover:bg-accent/40 active:bg-accent/70 sm:px-4"
    >
      <Cover artworkId={track?.artworkId} alt={title} className="size-9" sizes="36px" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">
          <ArtistNames ids={track?.artistIds ?? []} />
        </p>
      </div>
      <div className="hidden shrink-0 flex-col items-end text-right text-xs text-muted-foreground tabular sm:flex">
        <span>
          {new Date(item.startedAt).toLocaleTimeString([], {
            hour: "2-digit",
            minute: "2-digit",
          })}
        </span>
        <span>
          {item.completed ? "Played" : "Skipped"} {formatDuration(item.playedMs)}
        </span>
      </div>
      <Button
        variant="ghost"
        size="icon"
        className="text-muted-foreground"
        aria-label={`Play ${title}`}
        onClick={(event) => {
          event.stopPropagation();
          playTracks([item.trackId], 0, "History");
        }}
      >
        <Play className="size-4" />
      </Button>
      <LikeButton kind="track" itemId={item.trackId} label={title} />
      <Button
        variant="ghost"
        size="icon"
        aria-label={`Actions for ${title}`}
        title="Actions"
        className="text-muted-foreground"
        onClick={(event) => {
          event.stopPropagation();
          showContextMenuAt(event.currentTarget);
        }}
      >
        <Ellipsis className="size-4" />
      </Button>
    </div>
  );
});

function HistoryPanel() {
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [cursor, setCursor] = useState<string | null | undefined>(undefined);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const busyRef = useRef(false);

  const loadPage = useCallback(async (before: string | null) => {
    if (busyRef.current) return;
    busyRef.current = true;
    setLoading(true);
    setError(null);
    try {
      const page = await unwrap(
        api.GET("/api/v1/history", {
          params: {
            query: { limit: HISTORY_PAGE_SIZE, ...(before === null ? {} : { before }) },
          },
        }),
      );
      setItems((previous) => (before === null ? page.items : [...previous, ...page.items]));
      setCursor(page.nextCursor ?? null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Couldn't load history");
    } finally {
      busyRef.current = false;
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadPage(null);
  }, [loadPage]);

  const loadMore = useCallback(() => {
    if (cursor !== null && cursor !== undefined) void loadPage(cursor);
  }, [cursor, loadPage]);

  const rows = useMemo<HistoryRow[]>(() => groupHistory(items), [items]);
  const [menuTrackId, setMenuTrackId] = useState<string | null>(null);

  if (cursor === undefined && loading) {
    return (
      <div className="grid h-full place-items-center">
        <Spinner />
      </div>
    );
  }

  if (error !== null && items.length === 0) {
    return (
      <div className="p-6">
        <EmptyState
          icon={<HistoryIcon className="size-5" />}
          title="Couldn't load history"
          description={error}
          action={<Button variant="outline" onClick={() => void loadPage(null)}>Retry</Button>}
        />
      </div>
    );
  }

  if (cursor !== undefined && items.length === 0) {
    return (
      <div className="p-6">
        <EmptyState
          icon={<HistoryIcon className="size-5" />}
          title="No listening history yet"
          description="Tracks you play appear here, grouped by day."
        />
      </div>
    );
  }

  return (
    <ContextMenu>
      <ContextMenuTrigger className="flex h-full min-h-0 flex-col"
        onContextMenu={(event) => {
          const element = (event.target as HTMLElement).closest<HTMLElement>("[data-track-id]");
          if (element?.dataset.trackId === undefined) {
            event.preventDefault();
            return;
          }
          setMenuTrackId(element.dataset.trackId);
        }}
      >
        <div className="flex h-full min-h-0 flex-col">
    <VirtualList
      items={rows}
      rowHeight={(index) => (rows[index]?.type === "header" ? DAY_HEADER_HEIGHT : ROW_HEIGHT)}
      getKey={(row) => row.key}
      testId="history-list"
      onEndReached={loadMore}
      footer={
        loading && items.length > 0 ? (
          <div className="grid h-10 place-items-center">
            <Spinner />
          </div>
        ) : error !== null && items.length > 0 ? (
          <div className="flex h-10 items-center justify-center gap-2 text-sm text-muted-foreground">
            <span>Couldn't load more.</span>
            <Button size="sm" variant="outline" onClick={() => void loadPage(cursor ?? null)}>
              Retry
            </Button>
          </div>
        ) : null
      }
      renderItem={(row) =>
        row.type === "header" ? (
          <div
            data-testid="history-day"
            className="flex h-8 items-center border-b border-border bg-muted/40 px-3 text-xs font-medium uppercase tracking-wide text-muted-foreground sm:px-4"
          >
            {row.label}
          </div>
        ) : (
          <HistoryTrackRow item={row.item} />
        )
      }
    />
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        {menuTrackId !== null && (
          <>
            <ContextMenuItem onClick={() => playTracks([menuTrackId], 0, "History")}>
              Play
            </ContextMenuItem>
            <AddToPlaylistMenuItems trackIds={[menuTrackId]} />
          </>
        )}
      </ContextMenuContent>
    </ContextMenu>
  );
}

const RANGES: { value: StatsRange; label: string }[] = [
  { value: "7d", label: "7 days" },
  { value: "30d", label: "30 days" },
  { value: "365d", label: "Year" },
  { value: "all", label: "All time" },
];

const TrackStatRow = memo(function TrackStatRow({ stat, rank }: { stat: TopStat; rank: number }) {
  const track = useTrack(stat.id);
  const title = track?.title ?? "Unknown track";
  return (
    <div className="flex items-center gap-2 border-b border-border/60 py-2 last:border-b-0">
      <span className="w-5 text-right text-xs text-muted-foreground tabular">{rank}</span>
      <Cover artworkId={track?.artworkId} alt={title} className="size-8" sizes="32px" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">
          <ArtistNames ids={track?.artistIds ?? []} />
        </p>
      </div>
      <div className="shrink-0 text-right text-xs text-muted-foreground tabular">
        <p>{stat.plays} plays</p>
        <p>{formatDuration(stat.playedMs)}</p>
      </div>
    </div>
  );
});

const AlbumStatRow = memo(function AlbumStatRow({ stat, rank }: { stat: TopStat; rank: number }) {
  const album = useAlbum(stat.id);
  const artist = useArtist(album?.artistId ?? "");
  const title = album?.title ?? "Unknown album";
  return (
    <div className="flex items-center gap-2 border-b border-border/60 py-2 last:border-b-0">
      <span className="w-5 text-right text-xs text-muted-foreground tabular">{rank}</span>
      <Cover artworkId={album?.artworkId} alt={title} className="size-8" sizes="32px" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">{artist?.name ?? "Unknown artist"}</p>
      </div>
      <div className="shrink-0 text-right text-xs text-muted-foreground tabular">
        <p>{stat.plays} plays</p>
        <p>{formatDuration(stat.playedMs)}</p>
      </div>
    </div>
  );
});

const ArtistStatRow = memo(function ArtistStatRow({ stat, rank }: { stat: TopStat; rank: number }) {
  const artist = useArtist(stat.id);
  const title = artist?.name ?? "Unknown artist";
  return (
    <div className="flex items-center gap-2 border-b border-border/60 py-2 last:border-b-0">
      <span className="w-5 text-right text-xs text-muted-foreground tabular">{rank}</span>
      <Cover artworkId={artist?.artworkId} alt={title} className="size-8" sizes="32px" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">Artist</p>
      </div>
      <div className="shrink-0 text-right text-xs text-muted-foreground tabular">
        <p>{stat.plays} plays</p>
        <p>{formatDuration(stat.playedMs)}</p>
      </div>
    </div>
  );
});

function StatsSection({
  title,
  kind,
  stats,
}: {
  title: string;
  kind: TopKind;
  stats: TopStat[];
}) {
  return (
    <section className="rounded-[var(--radius-lg)] border border-border bg-card p-3">
      <h2 className="mb-1 text-sm font-semibold">{title}</h2>
      {stats.length === 0 ? (
        <p className="py-4 text-sm text-muted-foreground">No plays yet.</p>
      ) : (
        <div>
          {stats.map((stat, index) => {
            if (kind === "track") {
              return <TrackStatRow key={stat.id} stat={stat} rank={index + 1} />;
            }
            if (kind === "album") {
              return <AlbumStatRow key={stat.id} stat={stat} rank={index + 1} />;
            }
            return <ArtistStatRow key={stat.id} stat={stat} rank={index + 1} />;
          })}
        </div>
      )}
    </section>
  );
}

function StatsPanel() {
  const [range, setRange] = useState<StatsRange>("7d");
  const [data, setData] = useState<Record<TopKind, TopStat[]> | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    const kinds: TopKind[] = ["track", "album", "artist"];
    Promise.all(
      kinds.map((kind) =>
        unwrap(
          api.GET("/api/v1/stats/top", {
            params: { query: { kind, range, limit: 10 } },
          }),
        ).then((stats) => [kind, stats] as const),
      ),
    )
      .then((entries) => {
        if (cancelled) return;
        const next: Record<TopKind, TopStat[]> = { track: [], album: [], artist: [] };
        for (const [kind, stats] of entries) next[kind] = stats;
        setData(next);
        setLoading(false);
      })
      .catch((cause: unknown) => {
        if (cancelled) return;
        setError(cause instanceof Error ? cause.message : "Couldn't load stats");
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [range, reload]);

  return (
    <div className="flex flex-col gap-4 p-4 sm:p-6">
      <div className="flex flex-wrap items-center gap-1" role="group" aria-label="Stats range">
        {RANGES.map((option) => (
          <Button
            key={option.value}
            size="sm"
            variant={range === option.value ? "default" : "outline"}
            aria-pressed={range === option.value}
            data-testid={`stats-range-${option.value}`}
            onClick={() => setRange(option.value)}
          >
            {option.label}
          </Button>
        ))}
      </div>
      {loading ? (
        <div className="grid h-40 place-items-center">
          <Spinner />
        </div>
      ) : error !== null ? (
        <EmptyState
          icon={<ChartBar className="size-5" />}
          title="Couldn't load stats"
          description={error}
          action={
            <Button variant="outline" onClick={() => setReload((value) => value + 1)}>
              Retry
            </Button>
          }
        />
      ) : data === null ||
        (data.track.length === 0 && data.album.length === 0 && data.artist.length === 0) ? (
        <EmptyState
          icon={<Clock className="size-5" />}
          title="No plays yet"
          description="Listen to tracks to see your top tracks, albums and artists here."
        />
      ) : (
        <div className="grid gap-4 lg:grid-cols-3">
          <StatsSection title="Top tracks" kind="track" stats={data.track} />
          <StatsSection title="Top albums" kind="album" stats={data.album} />
          <StatsSection title="Top artists" kind="artist" stats={data.artist} />
        </div>
      )}
    </div>
  );
}

export function HistoryPage() {
  const guest = useIsGuest();
  if (guest) return <GuestEmpty />;
  return (
    <Tabs defaultValue="history" className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 flex-col gap-3 border-b border-border p-4 sm:p-6">
        <h1 className="text-xl font-semibold tracking-tight">History</h1>
        <TabsList className="w-fit">
          <TabsTab value="history">History</TabsTab>
          <TabsTab value="stats">Stats</TabsTab>
        </TabsList>
      </header>
      <TabsPanel value="history" className="min-h-0 flex-1 overflow-hidden">
        <HistoryPanel />
      </TabsPanel>
      <TabsPanel value="stats" className="min-h-0 flex-1 overflow-auto">
        <StatsPanel />
      </TabsPanel>
    </Tabs>
  );
}
