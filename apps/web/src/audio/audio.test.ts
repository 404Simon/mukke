import { expect, test } from "vitest";
import { MISSING_REPLAYGAIN_DB, replayGainFactor } from "./replaygain";
import { nextTrackStart } from "./schedule";

test("missing replay gain falls back to minus six decibels", () => {
  expect(replayGainFactor(undefined, false)).toBeCloseTo(10 ** (MISSING_REPLAYGAIN_DB / 20), 6);
  expect(replayGainFactor({}, true)).toBeCloseTo(10 ** (-6 / 20), 6);
});

test("track and album modes pick their own gain", () => {
  const rg = { trackGain: -3, trackPeak: 0.5, albumGain: -6, albumPeak: 0.5 };
  expect(replayGainFactor(rg, false)).toBeCloseTo(10 ** (-3 / 20), 6);
  expect(replayGainFactor(rg, true)).toBeCloseTo(10 ** (-6 / 20), 6);
});

test("album gain falls back to track gain and peak limits clipping", () => {
  const rg = { trackGain: 6, trackPeak: 0.8 };
  expect(replayGainFactor(rg, false)).toBeCloseTo(1 / 0.8, 6);
  expect(replayGainFactor(rg, true)).toBeCloseTo(1 / 0.8, 6);
  expect(replayGainFactor({ trackGain: -6, trackPeak: 0.9 }, false)).toBeCloseTo(10 ** (-6 / 20), 6);
});

test("explicit replay gain modes override album detection and can turn gain off", () => {
  const rg = { trackGain: -3, trackPeak: 0.5, albumGain: -6, albumPeak: 0.5 };
  expect(replayGainFactor(rg, false, "album")).toBeCloseTo(10 ** (-6 / 20), 6);
  expect(replayGainFactor(rg, true, "track")).toBeCloseTo(10 ** (-3 / 20), 6);
  expect(replayGainFactor(rg, true, "off")).toBe(1);
  expect(replayGainFactor(rg, true, "auto")).toBeCloseTo(10 ** (-6 / 20), 6);
});

test("next track starts at the exact end when crossfade is off", () => {
  expect(nextTrackStart(0, 10, 0)).toBe(10);
  expect(nextTrackStart(2, 10, 0)).toBe(12);
  expect(nextTrackStart(0, 10, 3)).toBe(7);
});
