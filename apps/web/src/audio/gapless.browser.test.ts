import { expect, test } from "vitest";
import { nextTrackStart, startBufferSource } from "./schedule";

const SAMPLE_RATE = 48_000;
const SWEEP_SECONDS = 1;
const BOUNDARY = SAMPLE_RATE / 2;

function expectedSample(frame: number): number {
  const t = frame / SAMPLE_RATE;
  const phase = 2 * Math.PI * (200 * t + 0.5 * 600 * t * t) + 0.7;
  return Math.sin(phase) * 0.6;
}

async function decodeFixture(context: OfflineAudioContext, name: string): Promise<AudioBuffer> {
  const url = new URL(`./fixtures/${name}`, import.meta.url).href;
  const response = await fetch(url);
  expect(response.ok).toBe(true);
  return context.decodeAudioData(await response.arrayBuffer());
}

test("two fixture tracks cut from one sine sweep have no discontinuity at the boundary", async () => {
  const decoder = new OfflineAudioContext(1, 1, SAMPLE_RATE);
  const [first, second] = await Promise.all([
    decodeFixture(decoder, "gapless-a.wav"),
    decodeFixture(decoder, "gapless-b.wav"),
  ]);
  expect(first?.length).toBe(BOUNDARY);
  expect(second?.length).toBe(BOUNDARY);
  if (first === undefined || second === undefined) return;

  const context = new OfflineAudioContext(1, first.length + second.length, SAMPLE_RATE);
  const gain = context.createGain();
  gain.connect(context.destination);
  startBufferSource(context, gain, first, 0);
  startBufferSource(context, gain, second, nextTrackStart(0, first.duration, 0));
  const rendered = await context.startRendering();
  const data = rendered.getChannelData(0);
  expect(data.length).toBe(SWEEP_SECONDS * SAMPLE_RATE);

  const boundaryStep = Math.abs((data[BOUNDARY] ?? 0) - (data[BOUNDARY - 1] ?? 0));
  expect(Math.abs(data[BOUNDARY] ?? 0)).toBeGreaterThan(0.01);
  expect(boundaryStep).toBeLessThan(0.2);
  for (let frame = BOUNDARY - 64; frame <= BOUNDARY + 64; frame++) {
    expect(data[frame]).toBeCloseTo(expectedSample(frame), 2);
  }
});
