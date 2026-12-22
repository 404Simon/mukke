import { useEffect, useRef } from "react";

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
  paint: () => void,
  deps: readonly unknown[] = [],
): void {
  const paintRef = useRef(paint);
  paintRef.current = paint;
  useEffect(() => {
    if (!playing) {
      paintRef.current();
      return;
    }
    return subscribe(() => paintRef.current());
  }, [playing, ...deps]);
}
