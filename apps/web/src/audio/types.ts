import type { components } from "../api/schema";
import type { DjControls, DjState } from "./dj/types";

export type Id = components["schemas"]["Id"];
export type Track = components["schemas"]["Track"];
export type Album = components["schemas"]["Album"];
export type Artist = components["schemas"]["Artist"];
export type AlbumDetail = components["schemas"]["AlbumDetail"];
export type Lyrics = components["schemas"]["Lyrics"];
export type ReplayGain = components["schemas"]["ReplayGain"];

export type ReplayGainMode = "track" | "album" | "auto" | "off";
export type MeResponse = components["schemas"]["MeResponse"];
export type PlayReport = components["schemas"]["PlayReport"];

export interface QueueItem {
  id: Id;
  trackId: Id;
}

export interface Queue {
  items: QueueItem[];
  index: number;
  contextLabel: string | null;
}

export type RepeatMode = "off" | "all" | "one";

export type EternalStatus = "off" | "loading" | "ready" | "unavailable";

export type EternalJump = components["schemas"]["EternalJump"];

export interface EternalState {
  enabled: boolean;
  status: EternalStatus;
  prepared?: PreparedTrack;
  beat?: number;
  lastJump?: EternalJump;
}

export interface PlayerState {
  queue: Queue;
  trackId: Id | null;
  playing: boolean;
  buffering: boolean;
  volume: number;
  shuffle: boolean;
  repeat: RepeatMode;
  eternal: EternalState;
  dj: DjState;
  error: string | null;
}

export interface PlayerController {
  readonly dj: DjControls;
  getState(): PlayerState;
  subscribe(listener: (state: PlayerState) => void): () => void;
  position(): { positionMs: number; durationMs: number };

  playQueue(trackIds: Id[], index: number, contextLabel?: string): void;
  enqueue(trackIds: Id[], mode: "next" | "last"): void;
  removeFromQueue(itemIds: Id[]): void;
  moveQueueItem(itemId: Id, toIndex: number): void;
  jump(index: number): void;
  play(): void;
  pause(): void;
  toggle(): void;
  next(): void;
  previous(): void;
  seek(positionMs: number): void;
  setVolume(volume: number): void;
  setShuffle(on: boolean): void;
  setRepeat(mode: "off" | "all" | "one"): void;
  setEternal(on: boolean): void;
  setReplayGain(mode: ReplayGainMode): void;
  setCrossfade(seconds: number): void;
  setEternalOptions(options: EternalOptions): void;
}

export interface EternalOptions {
  threshold?: number;
}

export interface EternalBeat {
  start: number;
  duration: number;
}

export interface EternalAnalysisData {
  duration: number;
  tempo: number;
  beats: EternalBeat[];
}

export interface EternalBranch {
  destination: number;
  distance: number;
}

export interface EternalGraph {
  branches: EternalBranch[][];
  threshold: number;
  lastBranchPoint: number;
}

export interface PreparedTrack {
  analysis: EternalAnalysisData;
  graph: EternalGraph;
}

export interface PlannedBeat {
  beat: number;
  jumpedFrom: number | null;
  probability: number;
}

export interface TransitionProbability {
  source: number;
  destination: number;
  probability: number;
  distance: number | null;
  is_sequential: boolean;
}
