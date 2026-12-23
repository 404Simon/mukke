import { Pause, Play, SkipBack, SkipForward } from "lucide-react";
import { player } from "../../audio";
import { Button } from "../../ui/button";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";

export function Transport({
  size = "md",
  showPrevious = true,
}: {
  size?: "md" | "lg";
  showPrevious?: boolean;
}) {
  const playing = usePlayerSelector((state) => state.playing);
  const buffering = usePlayerSelector((state) => state.buffering);
  const disabled = usePlayerSelector(
    (state) => state.trackId === null || state.queue.items.length === 0,
  );
  const large = size === "lg";
  const skipClass = cn("[&_svg]:fill-current", large && "size-14 [&_svg]:size-7!");
  const glyph = large ? "size-8" : "size-5";
  return (
    <div className={cn("flex shrink-0 items-center", large ? "gap-3" : "gap-1")}>
      {showPrevious && (
        <Button
          variant="ghost"
          size="icon"
          data-testid="player-previous"
          aria-label="Previous track"
          title="Previous"
          disabled={disabled}
          className={skipClass}
          onClick={() => player.previous()}
        >
          <SkipBack />
        </Button>
      )}
      <Button
        size="icon"
        data-testid="player-toggle"
        aria-label={playing ? "Pause" : "Play"}
        title={playing ? "Pause" : "Play"}
        disabled={disabled}
        className={cn("[&_svg]:fill-current", large ? "size-18" : "size-11")}
        onClick={() => player.toggle()}
      >
        {buffering ? (
          <Spinner className={glyph} />
        ) : playing ? (
          <Pause key="pause" className={cn(glyph, "appear")} strokeWidth={0} />
        ) : (
          <Play key="play" className={cn(glyph, "appear ml-[8%]")} />
        )}
      </Button>
      <Button
        variant="ghost"
        size="icon"
        data-testid="player-next"
        aria-label="Next track"
        title="Next"
        disabled={disabled}
        className={skipClass}
        onClick={() => player.next()}
      >
        <SkipForward />
      </Button>
    </div>
  );
}
