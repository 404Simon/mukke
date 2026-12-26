import { expect, test } from "vitest";
import { loudnessOf, matchedGain, type Recording } from "./loudness";

const RATE = 48_000;

function recording(channels: number, sample: (time: number) => number, seconds = 10): Recording {
  const samples = Float32Array.from({ length: seconds * RATE }, (_, frame) => sample(frame / RATE));
  return {
    sampleRate: RATE,
    length: samples.length,
    numberOfChannels: channels,
    getChannelData: () => samples,
  };
}

const sine = (frequency: number, decibels: number) => (time: number) =>
  10 ** (decibels / 20) * Math.sin(2 * Math.PI * frequency * time);

test("the reference tone of EBU R128 reads its own level", () => {
  expect(loudnessOf(recording(2, sine(997, -23)))).toBeCloseTo(-23, 1);
  expect(loudnessOf(recording(1, sine(997, -23)))).toBeCloseTo(-23, 1);
});

test("deep bass counts for less and silence not at all", () => {
  expect(loudnessOf(recording(2, sine(40, -23)))).toBeLessThan(-26);
  const half = sine(997, -23);
  expect(loudnessOf(recording(2, (time) => (time < 4.8 ? half(time) : 0)))).toBeCloseTo(-23, 0);
});

test("loud and quiet songs end up equally loud", () => {
  const levels = [-6, -14, -30].map((level) => {
    const gain = matchedGain(recording(2, sine(997, level)));
    return level + 20 * Math.log10(gain);
  });
  for (const level of levels) expect(level).toBeCloseTo(-18, 1);
  expect(matchedGain(recording(2, () => 0))).toBe(1);
});
