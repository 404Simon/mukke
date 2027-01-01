import { useEffect } from "react";

const painters = new Set<() => void>();
let frame = 0;

function run() {
  for (const painter of painters) painter();
  frame = painters.size > 0 ? requestAnimationFrame(run) : 0;
}

function subscribe(painter: () => void): () => void {
  painters.add(painter);
  if (frame === 0) frame = requestAnimationFrame(run);
  return () => {
    painters.delete(painter);
    if (painters.size > 0) return;
    cancelAnimationFrame(frame);
    frame = 0;
  };
}

// Paused: paint once synchronously, no rAF loop.
export function usePositionPaint(
  playing: boolean,
  trackId: string | null,
  paint: () => void,
): void {
  useEffect(() => {
    if (!playing) {
      paint();
      return;
    }
    return subscribe(paint);
  }, [playing, trackId, paint]);
}
