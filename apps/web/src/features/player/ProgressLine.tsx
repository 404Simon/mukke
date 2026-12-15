import { useRef } from "react";
import { player } from "../../audio";
import { usePlayerSelector } from "./player-hooks";
import { usePositionPaint } from "./SeekBar";

export function ProgressLine({ fallbackDurationMs }: { fallbackDurationMs: number }) {
  const trackId = usePlayerSelector((state) => state.trackId);
  const playing = usePlayerSelector((state) => state.playing);
  const fillRef = useRef<HTMLDivElement | null>(null);
  const lastRatioRef = useRef(-1);
  const seenTrackRef = useRef<string | null>(null);
  const fallbackRef = useRef(fallbackDurationMs);
  fallbackRef.current = fallbackDurationMs;

  usePositionPaint(
    playing,
    () => {
      if (seenTrackRef.current !== trackId) {
        seenTrackRef.current = trackId;
        lastRatioRef.current = -1;
      }
      const measured = player.position();
      const durationMs = measured.durationMs > 0 ? measured.durationMs : fallbackRef.current;
      const ratio =
        durationMs > 0 ? Math.max(0, Math.min(1, measured.positionMs / durationMs)) : 0;
      if (ratio !== lastRatioRef.current) {
        lastRatioRef.current = ratio;
        if (fillRef.current !== null) {
          fillRef.current.style.transform = `scaleX(${ratio})`;
        }
      }
    },
    [trackId],
  );

  return (
    <div
      data-testid="player-progress-line"
      aria-hidden="true"
      className="pointer-events-none absolute inset-x-0 top-0 h-[2px] bg-foreground/15"
    >
      <div
        ref={fillRef}
        className="h-full origin-left bg-foreground/70"
        style={{ transform: "scaleX(0)" }}
      />
    </div>
  );
}
