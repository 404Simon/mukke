import { useRouter, useRouterState } from "@tanstack/react-router";
import {
  Heart,
  Infinity as InfinityIcon,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume2,
} from "lucide-react";
import { Fragment, useEffect } from "react";
import { player } from "../../audio";
import { useArtist, useIsLiked, useTrack } from "../../data/store";
import { useSession } from "../../data/session";
import { setLike } from "../playlists";
import { activateScope } from "../../shell/registry";
import { Button } from "../../ui/button";
import { Slider } from "../../ui/slider";
import { cn } from "../../ui/utils";
import { PlayerCover } from "./Cover";
import { setOpenNowPlaying, transitionNavigate } from "./navigation";
import { useDocumentTitle, usePlayerSelector } from "./player-hooks";
import { SeekBar } from "./SeekBar";

function ArtistName({ id }: { id: string }) {
  const artist = useArtist(id);
  return <span>{artist?.name ?? "Unknown artist"}</span>;
}

export function ArtistNames({ ids }: { ids: readonly string[] }) {
  if (ids.length === 0) return <>Unknown artist</>;
  return (
    <>
      {ids.map((id, index) => (
        <Fragment key={id}>
          {index > 0 ? ", " : null}
          <ArtistName id={id} />
        </Fragment>
      ))}
    </>
  );
}

function TrackLikeButton({ trackId, title }: { trackId: string; title: string }) {
  const liked = useIsLiked("track", trackId);
  const role = useSession((state) => state.user?.role);
  if (role === "guest" || role === undefined) return null;
  return (
    <Button
      variant="ghost"
      size="icon"
      data-testid="player-like"
      aria-label={liked ? `Unlike ${title}` : `Like ${title}`}
      aria-pressed={liked}
      className="shrink-0 text-muted-foreground"
      onClick={() => {
        void setLike("track", trackId, !liked);
      }}
    >
      <Heart className={cn("size-4", liked && "fill-current text-red-500")} />
    </Button>
  );
}

const NEXT_REPEAT = { off: "all", all: "one", one: "off" } as const;

export default function PlayerBar() {
  const router = useRouter();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  useDocumentTitle();
  const trackId = usePlayerSelector((state) => state.trackId);
  const playing = usePlayerSelector((state) => state.playing);
  const volume = usePlayerSelector((state) => state.volume);
  const shuffle = usePlayerSelector((state) => state.shuffle);
  const repeat = usePlayerSelector((state) => state.repeat);
  const eternalEnabled = usePlayerSelector((state) => state.eternal.enabled);
  const eternalStatus = usePlayerSelector((state) => state.eternal.status);
  const queueLength = usePlayerSelector((state) => state.queue.items.length);
  const track = useTrack(trackId ?? "");
  const title = track?.title ?? "Nothing playing";

  useEffect(() => {
    const releaseScope = activateScope("player");
    const releaseNavigation = setOpenNowPlaying(() => {
      transitionNavigate(() => router.history.push("/now-playing"));
    });
    return () => {
      releaseNavigation();
      releaseScope();
    };
  }, [router]);

  const openNowPlaying = () => {
    transitionNavigate(() => router.history.push("/now-playing"));
  };
  const empty = trackId === null || queueLength === 0;
  const eternalBusy = eternalStatus === "loading" || eternalStatus === "analysing";

  return (
    <div
      data-testid="player-bar-component"
      className="order-first grid h-full min-w-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(0,2fr)_auto] items-center gap-2 px-3"
    >
      <div className="flex min-w-0 items-center gap-2">
        <button
          type="button"
          aria-label="Open now playing"
          data-testid="player-cover"
          onClick={openNowPlaying}
          className="shrink-0 cursor-pointer rounded-[var(--radius-sm)]"
        >
          <PlayerCover
            artworkId={track?.artworkId}
            alt={title}
            className="size-11"
            sizes="44px"
            eager
            transitionName={pathname === "/now-playing" ? undefined : "player-cover"}
          />
        </button>
        <div className="min-w-0">
          <button
            type="button"
            data-testid="player-title"
            onClick={openNowPlaying}
            className="block max-w-full cursor-pointer truncate text-left text-sm font-medium hover:underline"
          >
            {title}
          </button>
          <p className="truncate text-xs text-muted-foreground">
            {track === undefined ? (
              "Nothing queued"
            ) : (
              <ArtistNames ids={track.artistIds} />
            )}
          </p>
        </div>
        {trackId !== null && <TrackLikeButton trackId={trackId} title={title} />}
      </div>

      <div className="flex min-w-0 flex-col items-center justify-center">
        <SeekBar
          className="w-full max-w-2xl"
          fallbackDurationMs={track?.durationMs ?? 0}
          disabled={trackId === null}
        />
        <div className="-mt-3 flex items-center gap-1">
          <Button
            variant="ghost"
            size="icon"
            data-testid="player-previous"
            aria-label="Previous track"
            title="Previous"
            disabled={empty}
            onClick={() => player.previous()}
          >
            <SkipBack className="size-4" />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            data-testid="player-toggle"
            aria-label={playing ? "Pause" : "Play"}
            title={playing ? "Pause" : "Play"}
            disabled={empty}
            onClick={() => player.toggle()}
          >
            {playing ? <Pause className="size-4" /> : <Play className="size-4" />}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            data-testid="player-next"
            aria-label="Next track"
            title="Next"
            disabled={empty}
            onClick={() => player.next()}
          >
            <SkipForward className="size-4" />
          </Button>
        </div>
      </div>

      <div className="flex min-w-0 items-center justify-end gap-0.5">
        <Button
          variant="ghost"
          size="icon"
          data-testid="player-shuffle"
          aria-label="Shuffle"
          title="Shuffle"
          aria-pressed={shuffle}
          className={cn("text-muted-foreground", shuffle && "text-primary")}
          onClick={() => player.setShuffle(!shuffle)}
        >
          <Shuffle className="size-4" />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          data-testid="player-repeat"
          aria-label={`Repeat: ${repeat}`}
          title={`Repeat: ${repeat}`}
          aria-pressed={repeat !== "off"}
          className={cn("text-muted-foreground", repeat !== "off" && "text-primary")}
          onClick={() => player.setRepeat(NEXT_REPEAT[repeat])}
        >
          {repeat === "one" ? <Repeat1 className="size-4" /> : <Repeat className="size-4" />}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          data-testid="player-eternal"
          aria-label="Eternal mode"
          title={eternalEnabled ? `Eternal mode (${eternalStatus})` : "Eternal mode"}
          aria-pressed={eternalEnabled}
          disabled={trackId === null}
          className={cn("text-muted-foreground", eternalEnabled && "text-primary")}
          onClick={() => player.setEternal(!eternalEnabled)}
        >
          {eternalBusy ? (
            <span className="size-4 animate-spin rounded-full border-2 border-current border-t-transparent" />
          ) : (
            <InfinityIcon className="size-4" />
          )}
        </Button>
        <div className="ml-1 hidden items-center gap-1.5 lg:flex">
          <Volume2 className="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
          <Slider
            className="w-20"
            min={0}
            max={1}
            step={0.01}
            value={volume}
            onValueChange={(next) => player.setVolume(next)}
            aria-label="Volume"
          />
        </div>
      </div>
    </div>
  );
}
