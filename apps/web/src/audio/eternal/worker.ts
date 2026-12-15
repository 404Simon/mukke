import type { PreparedTrack } from "../types";
import init, { prepare_track } from "./pkg/eternal_wasm.js";

interface WorkerRequest {
  channels: Float32Array[];
  sampleRate: number;
  threshold: number | null;
  islandThresholdSeconds: number | null;
}

interface WorkerScope {
  onmessage: ((event: MessageEvent<WorkerRequest>) => void) | null;
  postMessage(message: unknown, transfer?: Transferable[]): void;
}

const scope = globalThis as unknown as WorkerScope;

function interleave(channels: Float32Array[]): Float32Array {
  const frames = channels[0]?.length ?? 0;
  const output = new Float32Array(frames * channels.length);
  for (let channel = 0; channel < channels.length; channel++) {
    const input = channels[channel];
    if (input === undefined) continue;
    for (let frame = 0; frame < frames; frame++) {
      output[frame * channels.length + channel] = input[frame] ?? 0;
    }
  }
  return output;
}

scope.onmessage = async (event) => {
  const { channels, sampleRate, threshold, islandThresholdSeconds } = event.data;
  try {
    await init();
    scope.postMessage({ progress: 0.5 });
    const prepared = prepare_track(
      interleave(channels),
      sampleRate,
      channels.length,
      threshold ?? undefined,
      islandThresholdSeconds ?? undefined,
    );
    scope.postMessage({ prepared: JSON.parse(prepared) as PreparedTrack });
  } catch (error) {
    scope.postMessage({ error: error instanceof Error ? error.message : String(error) });
  }
};
