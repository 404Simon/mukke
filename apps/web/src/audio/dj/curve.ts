import type { Point } from "./types";

export function valueAt(points: readonly Point[], time: number): number {
  let previous: Point | undefined;
  for (const point of points) {
    if (point[0] > time) {
      if (previous === undefined) return point[1];
      const [start, from] = previous;
      return from + ((point[1] - from) * (time - start)) / (point[0] - start);
    }
    previous = point;
  }
  return previous?.[1] ?? 0;
}

export function areaBetween(points: readonly Point[], from: number, to: number): number {
  if (to < from) return -areaBetween(points, to, from);
  const times = [from, ...points.map(([time]) => time).filter((time) => time > from && time < to), to];
  let area = 0;
  let start = from;
  let value = valueAt(points, from);
  for (const end of times) {
    const next = valueAt(points, end);
    area += ((value + next) / 2) * (end - start);
    start = end;
    value = next;
  }
  return area;
}

export function timeToCover(points: readonly Point[], from: number, area: number): number {
  let start = from;
  let value = valueAt(points, from);
  let left = area;
  for (const [end, next] of points) {
    if (end <= start) {
      if (end === start) value = next;
      continue;
    }
    const covered = ((value + next) / 2) * (end - start);
    if (covered >= left && covered > 0) {
      const slope = (next - value) / (end - start);
      return start + (2 * left) / (value + Math.sqrt(Math.max(0, value * value + 2 * slope * left)));
    }
    left -= covered;
    start = end;
    value = next;
  }
  if (left <= 0) return start;
  return value > 0 ? start + left / value : Number.POSITIVE_INFINITY;
}

export function shifted(points: readonly Point[], start: number, pace: number): Point[] {
  return points.map(([time, value]) => [start + time / pace, value]);
}
