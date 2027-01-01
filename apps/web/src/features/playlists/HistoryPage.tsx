import { Link } from "@tanstack/react-router";
import { ChartBar, Clock, History as HistoryIcon } from "lucide-react";
import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentType,
  type ReactNode,
} from "react";
import { api, unwrap } from "../../api/client";
import { useAlbum, useArtist, useTrack } from "../../data/store";
import { useRowHeight } from "../../shell/media";
import { Button } from "../../ui/button";
import { ContextMenu, ContextMenuContent, ContextMenuTrigger } from "../../ui/context-menu";
import { EmptyState } from "../../ui/empty-state";
import { Page, PageHeader } from "../../ui/page";
import { Spinner } from "../../ui/spinner";
import { pillClass, pillGroupClass, Tabs, TabsList, TabsPanel, TabsTab } from "../../ui/tabs";
import { toast } from "../../ui/toast";
import { VirtualList } from "../../ui/virtual-list";
import { useArtistArtwork } from "../library/hooks";
import { isRowControl, TrackLine } from "../library/TrackLine";
import { TrackMenuItems } from "../library/TrackMenuItems";
import { ActivityTable } from "./ActivityTable";
import type { ActivityPeriod, HistoryItem, StatsRange, TopKind, TopStat } from "./api-types";
import { Cover } from "./Cover";
import { formatCount, formatDuration, formatLongDuration } from "./format";
import { groupHistory, type HistoryRow } from "./history-utils";
import { GuestEmpty, useIsGuest } from "./PageBits";
import { playTracks } from "./playback";
import { closestElement } from "../../ui/utils";

const HISTORY_PAGE_SIZE = 100;
const DAY_HEADER_HEIGHT = 60;

const HistoryTrackRow = memo(function HistoryTrackRow({ item }: { item: HistoryItem }) {
  const play = () => playTracks([item.trackId], 0, "History");
  return (
    <TrackLine
      trackId={item.trackId}
      data-testid="history-item"
      onPlay={play}
      onClick={(event) => {
        if (!isRowControl(event.target)) play();
      }}
      columns={
        <>
          <span className="hidden flex-1 text-sm text-muted-foreground tabular @3xl:block">
            {item.completed ? "Played" : `Skipped after ${formatDuration(item.playedMs)}`}
          </span>
          <span className="shrink-0 text-sm text-muted-foreground tabular">
            {new Date(item.startedAt).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
          </span>
        </>
      }
    />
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
  const rowHeight = useRowHeight();
  const sizeOf = useCallback(
    (index: number) => (rows[index]?.type === "header" ? DAY_HEADER_HEIGHT : rowHeight),
    [rows, rowHeight],
  );
  const [menuTrackId, setMenuTrackId] = useState<string | null>(null);

  if (items.length === 0) {
    if (error !== null) {
      return (
        <EmptyState
          icon={<HistoryIcon />}
          title="Couldn't load history"
          description={error}
          action={<Button onClick={() => void loadPage(null)}>Retry</Button>}
        />
      );
    }
    if (cursor === undefined) {
      return (
        <div className="grid h-60 place-items-center">
          <Spinner />
        </div>
      );
    }
    return (
      <EmptyState
        icon={<HistoryIcon />}
        title="No listening history yet"
        description="Tracks you play appear here, grouped by day."
      />
    );
  }

  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger
          className="block"
          onContextMenu={(event) => {
            const row = closestElement(event.target, "[data-track-id]");
            if (row?.dataset.trackId === undefined) event.preventDefault();
            else setMenuTrackId(row.dataset.trackId);
          }}
        >
          <VirtualList
            items={rows}
            rowHeight={sizeOf}
            getKey={(row) => row.key}
            onEndReached={loadMore}
            renderItem={(row) =>
              row.type === "header" ? (
                <h2
                  data-testid="history-day"
                  className="poster flex h-full items-end px-4 pb-1.5 text-3xl @2xl:px-7"
                >
                  {row.label}
                </h2>
              ) : (
                <HistoryTrackRow item={row.item} />
              )
            }
          />
        </ContextMenuTrigger>
        <ContextMenuContent>
          {menuTrackId !== null && (
            <TrackMenuItems
              trackIds={[menuTrackId]}
              onPlay={() => playTracks([menuTrackId], 0, "History")}
            />
          )}
        </ContextMenuContent>
      </ContextMenu>
      {loading && (
        <div className="grid h-14 place-items-center">
          <Spinner />
        </div>
      )}
      {error !== null && (
        <div className="flex h-14 items-center justify-center gap-3 text-sm text-muted-foreground">
          Couldn't load more.
          <Button size="sm" variant="outline" onClick={() => void loadPage(cursor ?? null)}>
            Retry
          </Button>
        </div>
      )}
    </>
  );
}

const RANGES: { value: StatsRange; label: string }[] = [
  { value: "7d", label: "7 days" },
  { value: "30d", label: "30 days" },
  { value: "365d", label: "Year" },
  { value: "all", label: "All time" },
];

function StatLink({
  to,
  id,
  title,
  subtitle,
  artworkId,
  stat,
  rank,
  share,
}: StatRowProps & {
  to: "/albums/$id" | "/artists/$id";
  id: string;
  title: string;
  subtitle: ReactNode;
  artworkId: string | null | undefined;
}) {
  return (
    <Link
      to={to}
      params={{ id }}
      className="relative flex h-16 items-center gap-3 overflow-hidden rounded-md px-3 hover:bg-hover"
    >
      <span
        aria-hidden="true"
        className="absolute inset-0 origin-left bg-foreground/8"
        style={{ transform: `scaleX(${share})` }}
      />
      <span className="poster relative w-8 text-center text-3xl text-tint">{rank}</span>
      <Cover artworkId={artworkId} alt={title} className="relative size-11" />
      <span className="relative min-w-0 flex-1">
        <span className="block truncate font-medium">{title}</span>
        <span className="block truncate text-sm text-foreground/80">{subtitle}</span>
      </span>
      <span className="relative shrink-0 text-sm font-medium tabular">
        {formatCount(stat.plays, "play")}
      </span>
    </Link>
  );
}

interface StatRowProps {
  stat: TopStat;
  rank: number;
  share: number;
}

function TrackStat(props: StatRowProps) {
  const track = useTrack(props.stat.id);
  const artist = useArtist(track?.artistIds[0] ?? "");
  if (track === undefined) return null;
  return (
    <StatLink
      {...props}
      to="/albums/$id"
      id={track.albumId}
      title={track.title}
      subtitle={artist?.name}
      artworkId={track.artworkId}
    />
  );
}

function AlbumStat(props: StatRowProps) {
  const album = useAlbum(props.stat.id);
  const artist = useArtist(album?.artistId ?? "");
  if (album === undefined) return null;
  return (
    <StatLink
      {...props}
      to="/albums/$id"
      id={album.id}
      title={album.title}
      subtitle={artist?.name}
      artworkId={album.artworkId}
    />
  );
}

function ArtistStat(props: StatRowProps) {
  const artist = useArtist(props.stat.id);
  const artworkId = useArtistArtwork(props.stat.id);
  if (artist === undefined) return null;
  return (
    <StatLink
      {...props}
      to="/artists/$id"
      id={artist.id}
      title={artist.name}
      subtitle={formatLongDuration(props.stat.playedMs)}
      artworkId={artworkId}
    />
  );
}

const STAT_ROWS: Record<TopKind, ComponentType<StatRowProps>> = {
  track: TrackStat,
  album: AlbumStat,
  artist: ArtistStat,
};

function StatsSection({ title, kind, stats }: { title: string; kind: TopKind; stats: TopStat[] }) {
  const Row = STAT_ROWS[kind];
  const most = stats[0]?.plays ?? 1;
  return (
    <section className="min-w-0">
      <h2 className="poster mb-3 px-3 text-3xl">{title}</h2>
      <div className="flex flex-col gap-1">
        {stats.map((stat, index) => (
          <Row key={stat.id} stat={stat} rank={index + 1} share={stat.plays / most} />
        ))}
      </div>
    </section>
  );
}

function ActivitySection() {
  const [activity, setActivity] = useState<ActivityPeriod[]>([]);

  useEffect(() => {
    unwrap(api.GET("/api/v1/stats/activity")).then(setActivity, (cause: unknown) => {
      toast({
        title: "Couldn't load your activity",
        description: cause instanceof Error ? cause.message : undefined,
      });
    });
  }, []);

  return (
    <section aria-labelledby="activity-heading" className="min-h-81 sm:min-h-62">
      <h2 id="activity-heading" className="poster mb-2 text-3xl">
        Your songs
      </h2>
      {activity.length > 0 && <ActivityTable label="Your songs" activity={activity} />}
    </section>
  );
}

function StatsPanel() {
  const [range, setRange] = useState<StatsRange>("7d");
  const [data, setData] = useState<Record<TopKind, TopStat[]> | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let cancelled = false;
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
      })
      .catch((cause: unknown) => {
        if (cancelled) return;
        setError(cause instanceof Error ? cause.message : "Couldn't load stats");
      });
    return () => {
      cancelled = true;
    };
  }, [range, reload]);

  return (
    <div className="flex flex-col gap-8 px-4 @2xl:px-7">
      <ActivitySection />
      <div className={pillGroupClass} role="group" aria-label="Stats range">
        {RANGES.map((option) => (
          <button
            key={option.value}
            type="button"
            className={pillClass}
            aria-pressed={range === option.value}
            data-testid={`stats-range-${option.value}`}
            onClick={() => setRange(option.value)}
          >
            {option.label}
          </button>
        ))}
      </div>
      {error !== null ? (
        <EmptyState
          icon={<ChartBar />}
          title="Couldn't load stats"
          description={error}
          action={<Button onClick={() => setReload((value) => value + 1)}>Retry</Button>}
        />
      ) : data === null ? (
        <div className="grid h-60 place-items-center">
          <Spinner />
        </div>
      ) : data.track.length === 0 ? (
        <EmptyState
          icon={<Clock />}
          title="No plays yet"
          description="Listen to tracks to see your top tracks, albums and artists here."
        />
      ) : (
        <div className="-mx-3 grid gap-x-4 gap-y-10 @5xl:grid-cols-3">
          <StatsSection title="Top tracks" kind="track" stats={data.track} />
          <StatsSection title="Top albums" kind="album" stats={data.album} />
          <StatsSection title="Top artists" kind="artist" stats={data.artist} />
        </div>
      )}
    </div>
  );
}

export function HistoryPage() {
  if (useIsGuest()) return <GuestEmpty />;
  return (
    <Page id="history-list" title="History">
      <Tabs defaultValue="history">
        <PageHeader title="History">
          <TabsList>
            <TabsTab value="history">Plays</TabsTab>
            <TabsTab value="stats">Stats</TabsTab>
          </TabsList>
        </PageHeader>
        <TabsPanel value="history">
          <HistoryPanel />
        </TabsPanel>
        <TabsPanel value="stats">
          <StatsPanel />
        </TabsPanel>
      </Tabs>
    </Page>
  );
}
