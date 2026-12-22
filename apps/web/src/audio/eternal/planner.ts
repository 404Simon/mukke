import type { EternalGraph, PlannedBeat, TransitionProbability } from "../types";
import { loadWasm } from "./wasm";

export interface EternalPlanner {
  next(): PlannedBeat | null;
  continueFrom(beat: number): boolean;
  probabilities(): TransitionProbability[];
  free(): void;
}

export async function createPlanner(graph: EternalGraph, seed?: bigint): Promise<EternalPlanner> {
  const wasm = await loadWasm();
  const inner = new wasm.WebPlanner(
    JSON.stringify({ ...graph, last_branch_point: graph.lastBranchPoint }),
    seed,
  );
  return {
    next() {
      try {
        const [beat, jumpedFrom, probability] = JSON.parse(inner.plan_next()) as [
          number,
          number | null,
          number,
        ];
        return { beat, jumpedFrom, probability };
      } catch {
        return null;
      }
    },
    continueFrom(beat) {
      return inner.continue_from(beat);
    },
    probabilities() {
      return JSON.parse(inner.probabilities()) as TransitionProbability[];
    },
    free() {
      try {
        inner.free();
      } catch {
        return;
      }
    },
  };
}
