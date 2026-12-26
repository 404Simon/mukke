import { expect, test } from "vitest";
import type { Transition } from "../../audio";
import { lanePath, songPosition } from "./timeline";

const TRANSITION: Transition = {
  look: { style: "blend", entrance: "airy", exit: "echo" },
  available: ["blend"],
  reasons: [],
  harmony: "same",
  beatMatched: true,
  start: 100,
  length: 16,
  handover: 8,
  tail: 4,
  beat: 0.5,
  entry: 0,
  entersAfter: 0,
  rate: 1,
  glide: 16,
  fromJumps: [],
  toJumps: [],
  brakeAfter: null,
  stretch: null,
  moves: [
    { deck: "from", control: "level", points: [[8, 1], [16, 0]] },
    { deck: "to", control: "level", points: [[0, 0], [8, 1]] },
  ],
};

const LOUD = { peaks: new Uint8Array(200).fill(255), durationSeconds: 200 };

function heights(path: string): number[] {
  return path.split("L").slice(1, -1).map((point) => Math.abs(1 - Number(point.split(" ")[1])));
}

test("the old song shrinks while the new one grows", () => {
  const from = heights(lanePath(TRANSITION, "from", LOUD));
  const to = heights(lanePath(TRANSITION, "to", LOUD));
  expect([from[0], from.at(-1)]).toEqual([1, 0]);
  expect([to[0], to.at(-1)]).toEqual([0, 1]);
});

test("a loop returns to the same place in the song", () => {
  const jumps = Array.from({ length: 3 }, () => ({ at: 100, to: 96 }));
  expect([-2, 1, 5, 13].map((elapsed) => songPosition(100, jumps, elapsed))).toEqual([98, 97, 97, 101]);
});
