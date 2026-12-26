import { loadWasm } from "../eternal/wasm";
import type { Jump, Profile, Transition, TransitionRequest } from "./types";

export interface MixPlanner {
  plan(request: TransitionRequest): Transition;
  stretch(profile: Profile, position: number, until: number, wanted: number): Jump | null;
}

export async function loadMixPlanner(): Promise<MixPlanner> {
  const wasm = await loadWasm();
  return {
    plan: (request) => JSON.parse(wasm.plan_transition(JSON.stringify(request))) as Transition,
    stretch: (profile, position, until, wanted) =>
      JSON.parse(wasm.find_stretch(JSON.stringify(profile), position, until, wanted)) as Jump | null,
  };
}
