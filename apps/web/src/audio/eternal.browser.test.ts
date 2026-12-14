import { expect, test } from "vitest";
import type { AudioApi } from "./api";
import { analysisKey, prepareEternal } from "./eternal/analysis";
import { createPlanner } from "./eternal/planner";
import { coreVersion } from "./eternal/wasm";
import type { PreparedTrack } from "./types";

function beatAudio(seconds: number): AudioBuffer {
  const rate = 44_100;
  const frames = seconds * rate;
  const buffer = new AudioBuffer({ length: frames, sampleRate: rate, numberOfChannels: 2 });
  const left = buffer.getChannelData(0);
  const right = buffer.getChannelData(1);
  for (let frame = 0; frame < frames; frame++) {
    const phase = (frame / rate) % 0.5;
    const envelope = Math.exp(-phase * 18);
    const sample = Math.sin(2 * Math.PI * 440 * phase) * envelope * 0.25;
    left[frame] = sample;
    right[frame] = sample;
  }
  return buffer;
}

function fakeApi(onPut: (prepared: PreparedTrack) => void, onGet?: () => void): AudioApi {
  return {
    fetchTrack: () => Promise.reject(new Error("unused")),
    fetchAlbum: () => Promise.reject(new Error("unused")),
    fetchAudio: () => Promise.reject(new Error("unused")),
    audioUrl: () => "",
    artworkUrl: () => "",
    fetchEternal: () => {
      onGet?.();
      return Promise.resolve(null);
    },
    putEternal: (_hash, _key, prepared) => {
      onPut(prepared);
      return Promise.resolve();
    },
    reportPlay: () => Promise.resolve(),
    fetchMe: () => Promise.resolve(null),
  };
}

test("analysis key names the core version and options", async () => {
  expect(await coreVersion()).toBe("1.1.0");
  expect(analysisKey("1.1.0")).toBe("eternal-core@1.1.0;t=auto;i=45");
  expect(analysisKey("1.1.0", { threshold: 0.4, islandThresholdSeconds: 30 })).toBe(
    "eternal-core@1.1.0;t=0.4;i=30",
  );
});

test("prepareEternal runs the wasm analyser in a worker and caches the result", async () => {
  const hash = `test-${crypto.randomUUID()}`;
  const buffer = beatAudio(4);
  let gets = 0;
  let puts = 0;
  let saved: PreparedTrack | undefined;
  const api = fakeApi(
    (prepared) => {
      puts += 1;
      saved = prepared;
    },
    () => {
      gets += 1;
    },
  );
  const progress: number[] = [];
  const first = await prepareEternal(hash, buffer, {}, api, (value) => progress.push(value));
  expect(first.analysis.beats.length).toBeGreaterThan(4);
  expect(saved?.analysis.beats.length).toBe(first.analysis.beats.length);
  expect(gets).toBe(1);
  expect(puts).toBe(1);
  expect(progress.at(-1)).toBe(1);

  const planner = await createPlanner(first.graph);
  expect(planner.continueFrom(0)).toBe(true);
  const step = planner.next();
  expect(step?.beat).toBeGreaterThanOrEqual(0);
  planner.free();

  const second = await prepareEternal(hash, buffer, {}, api, () => undefined);
  expect(second.analysis.beats.length).toBe(first.analysis.beats.length);
  expect(gets).toBe(1);
  expect(puts).toBe(1);
});
