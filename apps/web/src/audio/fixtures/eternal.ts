import type { PreparedTrack } from "../types";

export function loopingBeats(count: number): PreparedTrack {
  const last = count - 1;
  return {
    analysis: {
      duration: count / 2,
      tempo: 120,
      beats: Array.from({ length: count }, (_, index) => ({ start: index / 2, duration: 0.5 })),
    },
    graph: {
      branches: Array.from({ length: count }, (_, index) =>
        index === last - 1 ? [{ destination: 1, distance: 0.1 }] : [],
      ),
      threshold: 0.2,
      lastBranchPoint: last - 1,
    },
  };
}
