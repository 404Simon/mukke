import { useId, useMemo, useRef } from "react";
import { player, type Transition } from "../../audio";
import { useTrack } from "../../data/store";
import { usePlayerSelector } from "../player/player-hooks";
import { usePositionPaint } from "../player/position-paint";
import { useWaveform } from "../player/waveform";
import { lanePath, shownRange } from "./timeline";

function useLane(trackId: string) {
  const track = useTrack(trackId);
  const peaks = useWaveform(track);
  const durationSeconds = (track?.durationMs ?? 0) / 1000;
  return useMemo(() => ({ peaks, durationSeconds }), [peaks, durationSeconds]);
}

export function MixTimeline({ transition, from, to }: { transition: Transition; from: string; to: string }) {
  const playing = usePlayerSelector((state) => state.playing);
  const clip = useId();
  const playedRef = useRef<SVGRectElement | null>(null);
  const lineRef = useRef<HTMLDivElement | null>(null);
  const leaving = useLane(from);
  const entering = useLane(to);
  const paths = useMemo(
    () => [lanePath(transition, "from", leaving), lanePath(transition, "to", entering)] as const,
    [transition, leaving, entering],
  );
  const { start, end } = shownRange(transition);
  const percent = (time: number): number => ((time - start) / (end - start)) * 100;
  usePositionPaint(
    playing,
    () => {
      const { elapsed } = player.dj.read();
      const place = Math.min(100, Math.max(0, percent(elapsed ?? start)));
      playedRef.current?.setAttribute("width", String(place));
      if (lineRef.current !== null) {
        lineRef.current.style.left = `${place}%`;
        lineRef.current.style.opacity = place > 0 && place < 100 ? "1" : "0";
      }
    },
    [transition],
  );
  return (
    <div data-testid="dj-timeline" aria-hidden="true" className="relative h-28">
      <div
        className="absolute inset-y-0 rounded-md bg-foreground/8"
        style={{ left: `${percent(0)}%`, right: `${100 - percent(transition.length)}%` }}
      />
      <svg viewBox="0 0 100 2" preserveAspectRatio="none" className="absolute inset-0 size-full">
        <clipPath id={clip}>
          <rect ref={playedRef} x="0" y="0" width="0" height="2" />
        </clipPath>
        <path d={paths[0]} className="fill-foreground/35" />
        <path d={paths[1]} className="fill-tint/55" />
        <g clipPath={`url(#${clip})`}>
          <path d={paths[0]} className="fill-foreground" />
          <path d={paths[1]} className="fill-tint" />
        </g>
      </svg>
      <div ref={lineRef} className="absolute inset-y-0 w-0.5 -translate-x-1/2 rounded-full bg-foreground opacity-0" />
    </div>
  );
}
