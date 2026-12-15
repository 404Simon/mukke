import { Pause, Play, SkipBack, SkipForward } from "lucide-react";
import { player } from "../../audio";
import { Button } from "../../ui/button";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";

export function Transport({
  size = "md",
  showPrevious = true,
  showNext = true,
}: {
  size?: "md" | "lg";
  showPrevious?: boolean;
  showNext?: boolean;
}) {
  const playing = usePlayerSelector((state) => state.playing);
  const trackId = usePlayerSelector((state) => state.trackId);
  const queueLength = usePlayerSelector((state) => state.queue.items.length);
  const disabled = trackId === null || queueLength === 0;
  const large = size === "lg";
  return (
    <div className="flex items-center gap-1">
      {showPrevious && (
        <Button
          variant="ghost"
          size="icon"
          data-testid="player-previous"
          aria-label="Previous track"
          title="Previous"
          disabled={disabled}
          className={cn(large && "size-12")}
          onClick={() => player.previous()}
        >
          <SkipBack className={cn(large ? "size-6" : "size-4")} />
        </Button>
      )}
      <Button
        variant="ghost"
        size="icon"
        data-testid="player-toggle"
        aria-label={playing ? "Pause" : "Play"}
        title={playing ? "Pause" : "Play"}
        disabled={disabled}
        className={cn(large && "size-16")}
        onClick={() => player.toggle()}
      >
        {playing ? (
          <Pause className={cn(large ? "size-8" : "size-4")} />
        ) : (
          <Play className={cn(large ? "size-8" : "size-4")} />
        )}
      </Button>
      {showNext && (
        <Button
          variant="ghost"
          size="icon"
          data-testid="player-next"
          aria-label="Next track"
          title="Next"
          disabled={disabled}
          className={cn(large && "size-12")}
          onClick={() => player.next()}
        >
          <SkipForward className={cn(large ? "size-6" : "size-4")} />
        </Button>
      )}
    </div>
  );
}
