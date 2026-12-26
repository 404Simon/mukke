import { expect, test } from "vitest";
import { areaBetween, timeToCover, valueAt } from "./curve";
import type { Point } from "./types";

const GLIDE: Point[] = [
  [10, 0.95],
  [20, 0.95],
  [30, 1],
];

test("values hold before, between and after the points", () => {
  expect([0, 15, 25, 99].map((time) => valueAt(GLIDE, time))).toEqual([0.95, 0.95, 0.975, 1]);
});

test("a step takes its new value at once", () => {
  const step: Point[] = [
    [0, 1],
    [5, 1],
    [5, 0],
  ];
  expect(valueAt(step, 4.9)).toBe(1);
  expect(valueAt(step, 5)).toBe(0);
});

test("the area follows the ramp", () => {
  expect(areaBetween(GLIDE, 10, 40)).toBeCloseTo(9.5 + 9.75 + 10);
  expect(areaBetween(GLIDE, 40, 10)).toBeCloseTo(-29.25);
});

test("covering an area and measuring it are inverse", () => {
  for (const time of [3, 12, 21.5, 29, 44]) {
    expect(timeToCover(GLIDE, 2, areaBetween(GLIDE, 2, time))).toBeCloseTo(time, 9);
  }
});

test("a stopped record never gets further", () => {
  const brake: Point[] = [
    [0, 1],
    [2, 1],
    [4, 0],
  ];
  expect(timeToCover(brake, 0, 2.75)).toBeCloseTo(3);
  expect(timeToCover(brake, 0, 5)).toBe(Number.POSITIVE_INFINITY);
});
