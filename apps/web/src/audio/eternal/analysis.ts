import type { AudioApi } from "../api";
import type { EternalOptions, PreparedTrack } from "../types";
import { readCachedAnalysis, writeCachedAnalysis } from "./cache";
import { coreVersion } from "./wasm";

export const DEFAULT_ISLAND_THRESHOLD_SECONDS = 45;

interface WorkerResponse {
  progress?: number;
  prepared?: string;
  error?: string;
}

export function analysisKey(version: string, options: EternalOptions = {}): string {
  const threshold = options.threshold ?? "auto";
  const island = options.islandThresholdSeconds ?? DEFAULT_ISLAND_THRESHOLD_SECONDS;
  return `eternal-core@${version};t=${threshold};i=${island}`;
}

export function interleave(buffer: AudioBuffer): Float32Array {
  const channels = buffer.numberOfChannels;
  const output = new Float32Array(buffer.length * channels);
  for (let channel = 0; channel < channels; channel++) {
    const input = buffer.getChannelData(channel);
    for (let frame = 0; frame < buffer.length; frame++) {
      output[frame * channels + channel] = input[frame] ?? 0;
    }
  }
  return output;
}

function analyseInWorker(
  buffer: AudioBuffer,
  options: EternalOptions,
  onProgress: (progress: number) => void,
  signal?: AbortSignal,
): Promise<PreparedTrack> {
  const samples = interleave(buffer);
  onProgress(0.4);
  return new Promise<PreparedTrack>((resolve, reject) => {
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    let settled = false;
    const finish = (action: () => void) => {
      if (settled) return;
      settled = true;
      signal?.removeEventListener("abort", abort);
      worker.terminate();
      action();
    };
    const abort = () => finish(() => reject(new DOMException("Aborted", "AbortError")));
    signal?.addEventListener("abort", abort, { once: true });
    if (signal?.aborted) {
      abort();
      return;
    }
    worker.onmessage = (event: MessageEvent<WorkerResponse>) => {
      const data = event.data;
      if (typeof data.progress === "number") {
        onProgress(0.4 + data.progress * 0.4);
        return;
      }
      if (data.error !== undefined) {
        finish(() => reject(new Error(data.error)));
        return;
      }
      if (data.prepared === undefined) {
        finish(() => reject(new Error("The analyser returned no result")));
        return;
      }
      try {
        const prepared = JSON.parse(data.prepared) as PreparedTrack;
        finish(() => resolve(prepared));
      } catch (error) {
        finish(() => reject(error instanceof Error ? error : new Error(String(error))));
      }
    };
    worker.onerror = (event) => finish(() => reject(new Error(event.message)));
    worker.postMessage(
      {
        samples,
        sampleRate: buffer.sampleRate,
        channels: buffer.numberOfChannels,
        threshold: options.threshold ?? null,
        islandThresholdSeconds: options.islandThresholdSeconds ?? null,
      },
      [samples.buffer],
    );
  });
}

export async function prepareEternal(
  contentHash: string,
  buffer: AudioBuffer,
  options: EternalOptions,
  api: AudioApi,
  onProgress: (progress: number) => void,
  signal?: AbortSignal,
): Promise<PreparedTrack> {
  onProgress(0);
  const key = analysisKey(await coreVersion(), options);
  const cacheKey = `${contentHash}:${key}`;
  const cached = await readCachedAnalysis(cacheKey);
  if (cached !== undefined) {
    onProgress(1);
    return cached;
  }
  onProgress(0.1);
  let remote: PreparedTrack | null = null;
  try {
    remote = await api.fetchEternal(contentHash, key);
  } catch {
    remote = null;
  }
  if (remote !== null) {
    await writeCachedAnalysis(cacheKey, remote);
    onProgress(1);
    return remote;
  }
  onProgress(0.25);
  const prepared = await analyseInWorker(buffer, options, onProgress, signal);
  onProgress(0.9);
  await writeCachedAnalysis(cacheKey, prepared);
  try {
    await api.putEternal(contentHash, key, prepared);
  } catch {
    return prepared;
  }
  onProgress(1);
  return prepared;
}
