import init, { prepare_track } from "./pkg/eternal_wasm.js";

interface WorkerRequest {
  samples: Float32Array;
  sampleRate: number;
  channels: number;
  threshold: number | null;
  islandThresholdSeconds: number | null;
}

interface WorkerScope {
  onmessage: ((event: MessageEvent<WorkerRequest>) => void) | null;
  postMessage(message: unknown, transfer?: Transferable[]): void;
}

const scope = globalThis as unknown as WorkerScope;

scope.onmessage = async (event) => {
  const { samples, sampleRate, channels, threshold, islandThresholdSeconds } = event.data;
  try {
    await init();
    scope.postMessage({ progress: 0.5 });
    const prepared = prepare_track(
      samples,
      sampleRate,
      channels,
      threshold ?? undefined,
      islandThresholdSeconds ?? undefined,
    );
    scope.postMessage({ prepared });
  } catch (error) {
    scope.postMessage({ error: error instanceof Error ? error.message : String(error) });
  }
};
