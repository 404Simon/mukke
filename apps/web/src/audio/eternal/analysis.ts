import type { AudioApi } from "../api";
import type { EternalOptions, PreparedTrack } from "../types";
import { readCachedAnalysis, writeCachedAnalysis } from "./cache";
import { coreVersion } from "./wasm";

export const DEFAULT_ISLAND_THRESHOLD_SECONDS = 45;

interface WorkerResponse {
  progress?: number;
  prepared?: PreparedTrack;
  error?: string;
}

export function analysisKey(version: string, options: EternalOptions = {}): string {
  const threshold = options.threshold ?? "auto";
  const island = options.islandThresholdSeconds ?? DEFAULT_ISLAND_THRESHOLD_SECONDS;
  return `eternal-core@${version};t=${threshold};i=${island}`;
}

function analyseInWorker(
  buffer: AudioBuffer,
  options: EternalOptions,
  onProgress: (progress: number) => void,
  signal?: AbortSignal,
): Promise<PreparedTrack> {
  const channels: Array<Float32Array<ArrayBuffer>> = [];
  for (let index = 0; index < buffer.numberOfChannels; index++) {
    channels.push(buffer.getChannelData(index).slice());
  }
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
      const prepared = data.prepared;
      if (prepared === undefined) {
        finish(() => reject(new Error("The analyser returned no result")));
        return;
      }
      finish(() => resolve(prepared));
    };
    worker.onerror = (event) => finish(() => reject(new Error(event.message)));
    worker.postMessage(
      {
        channels,
        sampleRate: buffer.sampleRate,
        threshold: options.threshold ?? null,
        islandThresholdSeconds: options.islandThresholdSeconds ?? null,
      },
      channels.map((channel) => channel.buffer),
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
