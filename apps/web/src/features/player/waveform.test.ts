import { expect, test } from "vitest";
import { barLevels, waveformMask } from "./waveform";

test("bars keep the loudest slice they cover", () => {
  expect(barLevels(new Uint8Array([0, 255, 0, 0]), 2)).toEqual([1, 0.08]);
});

test("a missing waveform draws even, quiet bars", () => {
  expect(new Set(barLevels(null, 5)).size).toBe(1);
  expect(waveformMask(null, 10, 20, 2, 2)).toContain("svg");
});
