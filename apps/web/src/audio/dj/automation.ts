import { valueAt } from "./curve";
import type { Point } from "./types";

export interface Target {
  param: AudioParam;
  scale: (value: number) => number;
  exponential?: boolean;
}

export class Automation {
  private points: Point[];

  constructor(
    rest: number,
    private readonly targets: readonly Target[],
  ) {
    this.points = [[0, rest]];
    for (const { param, scale } of targets) param.value = scale(rest);
  }

  value(time: number): number {
    return valueAt(this.points, time);
  }

  run(now: number, points: readonly Point[]): void {
    const [first] = points;
    const from = first !== undefined && first[0] <= now ? valueAt(points, now) : this.value(now);
    const ahead = points.filter(([time]) => time > now);
    this.points = [[now, from], ...ahead];
    for (const { param, scale, exponential } of this.targets) {
      param.cancelScheduledValues(now);
      param.setValueAtTime(scale(from), now);
      for (const [time, value] of ahead) {
        if (exponential) param.exponentialRampToValueAtTime(scale(value), time);
        else param.linearRampToValueAtTime(scale(value), time);
      }
    }
  }

  hold(now: number): void {
    this.run(now, []);
  }
}
