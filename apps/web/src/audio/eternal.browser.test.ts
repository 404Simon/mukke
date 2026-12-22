import { expect, test } from "vitest";
import { createPlanner } from "./eternal/planner";

test("the planner follows the jumps of a server graph", async () => {
  const planner = await createPlanner({
    branches: [[], [], [{ destination: 0, distance: 0.1 }], []],
    threshold: 0.2,
    lastBranchPoint: 2,
  });
  expect(planner.continueFrom(0)).toBe(true);
  const steps = Array.from({ length: 50 }, () => planner.next());
  expect(steps.some((step) => step?.beat === 0 && step.jumpedFrom === 2)).toBe(true);
  planner.free();
});
