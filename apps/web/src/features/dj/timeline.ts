import { valueAt, type Jump, type Side, type Transition } from "../../audio";

const MARGIN_SECONDS = 12;
const STEPS = 120;
const QUIETEST = 0.06;

export interface Lane {
  peaks: Uint8Array | null;
  durationSeconds: number;
}

export function shownRange({ length }: Transition): { start: number; end: number } {
  return { start: -MARGIN_SECONDS, end: length + MARGIN_SECONDS };
}

export function songPosition(start: number, jumps: readonly Jump[], elapsed: number): number {
  let position = start;
  let left = elapsed;
  for (const { at, to } of jumps) {
    if (left < at - position) break;
    left -= at - position;
    position = to;
  }
  return position + left;
}

function peakAt({ peaks, durationSeconds }: Lane, position: number): number {
  if (peaks === null || durationSeconds <= 0 || position < 0 || position > durationSeconds) return 0;
  const place = (position / durationSeconds) * (peaks.length - 1);
  const before = peaks[Math.floor(place)] ?? 0;
  const after = peaks[Math.ceil(place)] ?? before;
  return (before + (after - before) * (place % 1)) / 255;
}

function levelAt(transition: Transition, side: Side, time: number): number {
  const move = transition.moves.find(({ deck, control }) => deck === side && control === "level");
  return move === undefined ? 1 : valueAt(move.points, time);
}

function heightAt(transition: Transition, side: Side, lane: Lane, time: number): number {
  const level = levelAt(transition, side, time);
  if (side === "from") {
    return level * peakAt(lane, songPosition(transition.start, transition.fromJumps, time));
  }
  const played = time - transition.entersAfter;
  if (played < 0) return 0;
  return level * peakAt(lane, songPosition(transition.entry, transition.toJumps, played * transition.rate));
}

export function lanePath(transition: Transition, side: Side, lane: Lane): string {
  const { start, end } = shownRange(transition);
  const upward = side === "from";
  const points = Array.from({ length: STEPS + 1 }, (_, step) => {
    const height = heightAt(transition, side, lane, start + ((end - start) * step) / STEPS);
    const size = height === 0 ? 0 : Math.max(QUIETEST, height ** 1.4);
    return `${((step / STEPS) * 100).toFixed(2)} ${(upward ? 1 - size : 1 + size).toFixed(3)}`;
  });
  return `M0 1L${points.join("L")}L100 1Z`;
}
