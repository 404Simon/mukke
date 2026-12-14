import { useRouter } from "@tanstack/react-router";
import { Pause, Play } from "lucide-react";
import { useRef, type PointerEvent } from "react";
import { player } from "../../audio";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { PlayerCover } from "./Cover";
import { transitionNavigate } from "./navigation";
import { usePlayerSelector } from "./player-hooks";
import { ArtistNames } from "./PlayerBar";

const SWIPE_THRESHOLD_PX = 48;

export default function MiniPlayer() {
  const router = useRouter();
  const trackId = usePlayerSelector((state) => state.trackId);
  const playing = usePlayerSelector((state) => state.playing);
  const queueLength = usePlayerSelector((state) => state.queue.items.length);
  const track = useTrack(trackId ?? "");
  const title = track?.title ?? "Nothing playing";
  const gestureRef = useRef<{ x: number; y: number; id: number } | null>(null);
  const suppressClickRef = useRef(false);

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    gestureRef.current = { x: event.clientX, y: event.clientY, id: event.pointerId };
  };

  const onPointerUp = (event: PointerEvent<HTMLDivElement>) => {
    const gesture = gestureRef.current;
    gestureRef.current = null;
    if (gesture === null || gesture.id !== event.pointerId) return;
    const dx = event.clientX - gesture.x;
    const dy = event.clientY - gesture.y;
    if (Math.abs(dx) < SWIPE_THRESHOLD_PX || Math.abs(dx) < Math.abs(dy) * 1.5) return;
    suppressClickRef.current = true;
    window.setTimeout(() => {
      suppressClickRef.current = false;
    }, 100);
    if (dx < 0) player.next();
    else player.previous();
  };

  const openFull = () => {
    if (suppressClickRef.current) return;
    transitionNavigate(() => router.history.push("/now-playing"));
  };

  return (
    <div
      data-testid="mini-player"
      className="flex h-full w-full touch-pan-y items-center gap-2 px-3 select-none"
      onPointerDown={onPointerDown}
      onPointerUp={onPointerUp}
      onPointerCancel={() => {
        gestureRef.current = null;
      }}
    >
      <button
        type="button"
        aria-label="Open now playing"
        onClick={openFull}
        className="shrink-0 cursor-pointer rounded-[var(--radius-sm)]"
      >
        <PlayerCover
          artworkId={track?.artworkId}
          alt={title}
          className="size-10"
          sizes="40px"
        />
      </button>
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium">{title}</p>
        <p className="truncate text-xs text-muted-foreground">
          {track === undefined ? "Nothing queued" : <ArtistNames ids={track.artistIds} />}
        </p>
      </div>
      <Button
        variant="ghost"
        size="icon"
        data-testid="mini-toggle"
        aria-label={playing ? "Pause" : "Play"}
        disabled={trackId === null || queueLength === 0}
        onClick={() => player.toggle()}
      >
        {playing ? <Pause className="size-5" /> : <Play className="size-5" />}
      </Button>
    </div>
  );
}
