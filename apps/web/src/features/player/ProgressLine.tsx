import { useCallback, useRef } from "react";
import { player } from "../../audio";
import { usePlayerSelector } from "./player-hooks";
import { usePositionPaint } from "./position-paint";

export function ProgressLine({ fallbackDurationMs }: { fallbackDurationMs: number }) {
  const trackId = usePlayerSelector((state) => state.trackId);
  const playing = usePlayerSelector((state) => state.playing);
  const fillRef = useRef<HTMLDivElement | null>(null);

  const paint = useCallback(() => {
    const { positionMs, durationMs } = player.position();
    const total = durationMs > 0 ? durationMs : fallbackDurationMs;
    const ratio = total > 0 ? Math.max(0, Math.min(1, positionMs / total)) : 0;
    if (fillRef.current !== null) fillRef.current.style.transform = `scaleX(${ratio})`;
  }, [fallbackDurationMs]);
  usePositionPaint(playing, trackId, paint);

  return (
    <div
      data-testid="player-progress-line"
      aria-hidden="true"
      className="pointer-events-none absolute inset-x-0 bottom-0 h-[3px] bg-foreground/20"
    >
      <div
        ref={fillRef}
        className="h-full origin-left bg-foreground"
        style={{ transform: "scaleX(0)" }}
      />
    </div>
  );
}
