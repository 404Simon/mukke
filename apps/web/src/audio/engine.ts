import { store } from "../data/store";
import { HttpAudioApi, type AudioApi } from "./api";
import { AutoDj, type Playing } from "./dj/auto-dj";
import { Booth } from "./dj/booth";
import { Deck } from "./dj/deck";
import { loadMixPlanner } from "./dj/planner";
import { DJ_OFF, type DjControls } from "./dj/types";
import { createPlanner, type EternalPlanner } from "./eternal/planner";
import { EndlessScheduler } from "./eternal/scheduler";
import { MediaSessionController } from "./media-session";
import { replayGainFactor } from "./replaygain";
import { nextTrackStart, startBufferSource } from "./schedule";
import type {
  AlbumDetail,
  EternalBeat,
  EternalOptions,
  EternalState,
  Id,
  PlannedBeat,
  PlayerController,
  PlayerState,
  PreparedTrack,
  Queue,
  QueueItem,
  ReplayGainMode,
  RepeatMode,
  Track,
} from "./types";

export const PLAYBACK_BLOCKED = "The browser blocked playback";
const LONG_TRACK_MS = 15 * 60 * 1000;
const COARSE_LONG_TRACK_MS = 10 * 60 * 1000;
const BUFFER_BUDGET_BYTES = 192 * 1024 * 1024;
const PREFETCH_WINDOW_MS = 30_000;
const FAST_START_CROSSFADE_SECONDS = 0.03;
const TICK_INTERVAL_MS = 50;

export interface EngineOptions {
  api?: AudioApi;
  context?: AudioContext;
  crossfadeSeconds?: number;
  eternalOptions?: EternalOptions;
  reportPlays?: boolean;
  active?: boolean;
}

interface TrackChain {
  track: Track;
  trackGain: GainNode;
  crossfadeGain: GainNode;
  mode: "element" | "decoded" | "eternal" | "dj";
  element?: HTMLAudioElement;
  elementSource?: MediaElementAudioSourceNode;
  elementFade?: GainNode;
  buffer?: AudioBuffer;
  source?: AudioBufferSourceNode;
  decodedGain?: GainNode;
  deck?: Deck;
  itemId?: Id;
  scheduler?: EndlessScheduler;
  planner?: EternalPlanner;
  beats?: EternalBeat[];
  startContextTime: number;
  offsetSeconds: number;
  endContextTime: number;
  pendingPositionMs?: number;
  startedAtMs: number;
  listenedMs: number;
  listenStartedAt?: number;
  reported: boolean;
  ended: boolean;
  albumDetail?: AlbumDetail;
}

interface ScheduledNext {
  chain: TrackChain;
  index: number;
  trackId: Id;
  startContextTime: number;
  endContextTime: number;
}

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(value, max));
}

function boundMap<K, V>(map: Map<K, V>, limit = 500): void {
  while (map.size > limit) {
    const oldest = map.keys().next().value as K | undefined;
    if (oldest === undefined) break;
    map.delete(oldest);
  }
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function newId(): Id {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) {
    return crypto.randomUUID();
  }
  idCounter += 1;
  return `local-${Date.now()}-${idCounter}`;
}

let idCounter = 0;

export function findBeatIndex(beats: EternalBeat[], seconds: number): number {
  const first = beats[0];
  if (first === undefined || seconds <= first.start) return 0;
  for (let index = 0; index < beats.length; index++) {
    const beat = beats[index];
    if (beat !== undefined && seconds < beat.start + beat.duration) return index;
  }
  return Math.max(0, beats.length - 1);
}

export class Engine implements PlayerController {
  readonly dj: DjControls;
  private readonly autoDj: AutoDj;
  private booth: Booth | undefined;
  private readonly api: AudioApi;
  private readonly listeners = new Set<(state: PlayerState) => void>();
  private readonly mediaSession: MediaSessionController;
  private eternalOptions: EternalOptions;
  private readonly reportPlaysEnabled: boolean;
  private active: boolean;
  private replayGainMode: ReplayGainMode = "auto";
  private readonly coarsePointer =
    typeof window !== "undefined" && typeof window.matchMedia === "function"
      ? window.matchMedia("(pointer: coarse)").matches
      : false;
  private crossfadeSeconds: number;
  private state: PlayerState;

  private context: AudioContext | undefined;
  private volumeNode: GainNode | undefined;
  private tickTimer: number | undefined;
  private attachedContext: AudioContext | undefined;
  private interrupted = false;
  private frozenChain: TrackChain | undefined;
  private frozenPositionMs: number | undefined;
  private readonly handleContextState = (): void => this.onContextState();
  private readonly handleVisibilityChange = (): void => this.maybeResumeContext();
  private current: TrackChain | undefined;
  private nextScheduled: ScheduledNext | undefined;
  private pendingElementNext:
    | { chain: TrackChain; track: Track; buffer: AudioBuffer; nextIndex: number }
    | undefined;
  private retiring = new Set<TrackChain>();
  private generation = 0;
  private eternalToken = 0;
  private eternalAbort: AbortController | undefined;
  private decodeAbort: AbortController | undefined;
  private albumMode: boolean | undefined;
  private plannedNextIndex: number | null | undefined;
  private prefetchingItemId: Id | undefined;
  private failedItems = new Set<Id>();
  private retryCounts = new Map<Id, number>();
  private shuffleHistory: number[] = [];
  private tracks = new Map<Id, Promise<Track>>();
  private trackCache = new Map<Id, Track>();
  private albumDetails = new Map<Id, Promise<AlbumDetail | null>>();
  private buffers = new Map<Id, AudioBuffer>();
  private decoding = new Map<Id, Promise<AudioBuffer>>();
  private rolePromise: Promise<"admin" | "user" | "guest" | null> | undefined;

  constructor(options: EngineOptions = {}) {
    this.api = options.api ?? new HttpAudioApi();
    this.eternalOptions = options.eternalOptions ?? {};
    this.reportPlaysEnabled = options.reportPlays ?? true;
    this.active = options.active ?? true;
    this.crossfadeSeconds = clamp(options.crossfadeSeconds ?? 0, 0, 12);
    this.state = {
      queue: { items: [], index: 0, contextLabel: null },
      trackId: null,
      playing: false,
      buffering: false,
      volume: 1,
      shuffle: false,
      repeat: "off",
      eternal: { enabled: false, status: "off" },
      dj: DJ_OFF,
      error: null,
    };
    this.autoDj = this.createAutoDj();
    this.dj = this.createDjControls();
    this.mediaSession = new MediaSessionController(
      {
        play: () => this.play(),
        pause: () => this.pause(),
        seek: (positionMs) => this.seek(positionMs),
        seekBy: (deltaMs) => this.seek(this.position().positionMs + deltaMs),
        next: () => this.next(),
        previous: () => this.previous(),
        position: () => this.position(),
      },
      (id, size) => this.api.artworkUrl(id, size),
    );
    if (options.context !== undefined) {
      this.context = options.context;
      this.attachContext(options.context);
    }
  }

  getState(): PlayerState {
    return this.state;
  }

  subscribe(listener: (state: PlayerState) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  setActive(active: boolean): void {
    this.active = active;
  }

  private get decodeLimitMs(): number {
    return this.coarsePointer ? COARSE_LONG_TRACK_MS : LONG_TRACK_MS;
  }

  decodedBytes(): number {
    const seen = new Set<AudioBuffer>();
    let bytes = 0;
    for (const buffer of this.buffers.values()) {
      if (seen.has(buffer)) continue;
      seen.add(buffer);
      bytes += buffer.length * buffer.numberOfChannels * 4;
    }
    return bytes;
  }

  setCrossfade(seconds: number): void {
    this.crossfadeSeconds = clamp(Number.isFinite(seconds) ? seconds : 0, 0, 12);
    this.invalidateNextPlan();
    if (this.current && this.state.playing) this.updatePrefetch();
  }

  setReplayGain(mode: ReplayGainMode): void {
    if (this.replayGainMode === mode) return;
    this.replayGainMode = mode;
    this.applyAlbumMode(this.albumMode ?? false);
  }

  setEternalOptions(options: EternalOptions): void {
    if (options.threshold === this.eternalOptions.threshold) return;
    this.eternalOptions = { ...options };
    if (this.state.eternal.enabled && this.current !== undefined) {
      this.setEternal(false);
      this.setEternal(true);
    }
  }

  setQueue(items: QueueItem[], index: number, contextLabel: string | null, start = false): void {
    const copy = items.map((item) => ({ ...item }));
    const clamped = copy.length === 0 ? 0 : clamp(index, 0, copy.length - 1);
    this.invalidateNextPlan();
    this.set({ queue: { items: copy, index: clamped, contextLabel } });
    if (copy.length === 0) {
      this.leaveCurrent();
      this.cancelEternalTask();
      this.set({ trackId: null, playing: false, buffering: false });
      this.mediaSession.clear();
      return;
    }
    if (start) {
      this.set({ playing: true, error: null });
      void this.startTrack(clamped, 0);
      return;
    }
    const item = copy[clamped];
    if (this.current !== undefined && item !== undefined && this.current.track.id !== item.trackId) {
      void this.startTrack(clamped, 0);
      return;
    }
    this.refreshAlbumMode();
  }

  load(queue: Queue, positionMs: number, play: boolean): void {
    this.failedItems.clear();
    this.retryCounts.clear();
    this.shuffleHistory = [];
    this.albumMode = undefined;
    this.invalidateNextPlan();
    this.set({ queue, playing: play && queue.items.length > 0, error: null });
    void this.startTrack(queue.index, positionMs);
  }

  playQueue(trackIds: Id[], index: number, contextLabel?: string): void {
    this.failedItems.clear();
    this.retryCounts.clear();
    this.shuffleHistory = [];
    this.albumMode = undefined;
    this.invalidateNextPlan();
    const items = trackIds.map((trackId) => ({ id: newId(), trackId }));
    const clamped = items.length === 0 ? 0 : clamp(index, 0, items.length - 1);
    if (items.length === 0) {
      this.leaveCurrent();
      this.cancelEternalTask();
      this.set({
        queue: { items: [], index: 0, contextLabel: contextLabel ?? null },
        trackId: null,
        playing: false,
        buffering: false,
        error: null,
      });
      this.mediaSession.clear();
      return;
    }
    this.set({
      queue: { items, index: clamped, contextLabel: contextLabel ?? null },
      playing: true,
      error: null,
    });
    void this.startTrack(clamped, 0);
  }

  enqueue(trackIds: Id[], mode: "next" | "last"): void {
    if (trackIds.length === 0) return;
    const additions = trackIds.map((trackId) => ({ id: newId(), trackId }));
    const items = [...this.state.queue.items];
    const insertAt =
      mode === "next" && items.length > 0 ? this.state.queue.index + 1 : items.length;
    items.splice(insertAt, 0, ...additions);
    this.invalidateNextPlan();
    this.set({ queue: { ...this.state.queue, items } });
    if (this.current) {
      this.refreshAlbumMode();
      this.updatePrefetch();
    }
  }

  removeFromQueue(itemIds: Id[]): void {
    const remove = new Set(itemIds);
    if (remove.size === 0) return;
    const items = this.state.queue.items;
    const currentItem = items[this.state.queue.index];
    const currentRemoved = currentItem !== undefined && remove.has(currentItem.id);
    const removedBefore = items
      .slice(0, this.state.queue.index)
      .filter((item) => remove.has(item.id)).length;
    const remaining = items.filter((item) => !remove.has(item.id));
    this.invalidateNextPlan();
    if (remaining.length === 0) {
      this.leaveCurrent();
      this.cancelEternalTask();
      this.set({
        queue: { ...this.state.queue, items: [], index: 0 },
        trackId: null,
        playing: false,
        buffering: false,
      });
      this.mediaSession.clear();
      return;
    }
    const nextIndex = currentRemoved
      ? Math.min(this.state.queue.index, remaining.length - 1)
      : Math.max(0, this.state.queue.index - removedBefore);
    this.set({ queue: { ...this.state.queue, items: remaining, index: nextIndex } });
    if (currentRemoved) {
      void this.startTrack(nextIndex, 0);
      return;
    }
    this.refreshAlbumMode();
    this.updatePrefetch();
  }

  moveQueueItem(itemId: Id, toIndex: number): void {
    const items = [...this.state.queue.items];
    const from = items.findIndex((item) => item.id === itemId);
    if (from < 0) return;
    const currentId = items[this.state.queue.index]?.id;
    const [moved] = items.splice(from, 1);
    if (moved === undefined) return;
    const target = clamp(toIndex, 0, items.length);
    items.splice(target, 0, moved);
    const nextIndex = currentId === undefined ? 0 : Math.max(0, items.findIndex((item) => item.id === currentId));
    this.invalidateNextPlan();
    this.set({ queue: { ...this.state.queue, items, index: nextIndex } });
    this.refreshAlbumMode();
    this.updatePrefetch();
  }

  jump(index: number): void {
    const items = this.state.queue.items;
    if (items.length === 0) return;
    const target = clamp(index, 0, items.length - 1);
    const item = items[target];
    if (item === undefined) return;
    this.failedItems.delete(item.id);
    this.retryCounts.delete(item.id);
    this.set({ playing: true, error: null });
    void this.startTrack(target, 0);
  }

  next(): void {
    const nextIndex = this.findNextPlayableIndex(this.state.queue.index, true);
    if (nextIndex === null) return;
    if (this.state.shuffle) this.shuffleHistory.push(this.state.queue.index);
    void this.startTrack(nextIndex, 0);
  }

  previous(): void {
    const items = this.state.queue.items;
    if (items.length === 0) return;
    if (this.current && this.position().positionMs > 3000) {
      this.seek(0);
      return;
    }
    let previousIndex: number | null = null;
    if (this.state.shuffle) {
      while (this.shuffleHistory.length > 0 && previousIndex === null) {
        const candidate = this.shuffleHistory.pop();
        if (candidate !== undefined && items[candidate] !== undefined) {
          if (!this.failedItems.has(items[candidate].id)) previousIndex = candidate;
        }
      }
    } else {
      const index = this.state.queue.index;
      let candidate = index > 0 ? index - 1 : this.state.repeat === "all" ? items.length - 1 : null;
      let seen = 0;
      while (candidate !== null && seen < items.length) {
        const item = items[candidate];
        if (item === undefined) break;
        if (!this.failedItems.has(item.id)) {
          previousIndex = candidate;
          break;
        }
        const next = candidate > 0 ? candidate - 1 : this.state.repeat === "all" ? items.length - 1 : null;
        candidate = next === index ? null : next;
        seen += 1;
      }
    }
    if (previousIndex === null) {
      this.seek(0);
      return;
    }
    void this.startTrack(previousIndex, 0);
  }

  play(): void {
    if (this.state.playing) {
      this.ensureContext();
      void this.context?.resume().catch(() => undefined);
      return;
    }
    if (this.current === undefined || this.current.ended) {
      if (this.state.queue.items.length === 0) return;
      this.set({ playing: true });
      void this.startTrack(this.state.queue.index, 0);
      return;
    }
    this.set({ playing: true, error: null });
    const context = this.ensureContext();
    void context.resume().catch(() => undefined);
    const chain = this.current;
    if (chain.mode === "element") {
      void chain.element?.play().catch((error: unknown) => this.stopIfBlocked(chain, error));
    }
    this.current.scheduler?.startTimer();
    this.current.listenStartedAt = Date.now();
    this.setMediaSessionPlayback();
  }

  pause(): void {
    if (!this.state.playing) return;
    this.set({ playing: false, buffering: false });
    if (this.current) {
      this.settleListen(this.current);
      if (this.current.mode === "element") this.current.element?.pause();
      this.current.scheduler?.stopTimer();
    }
    void this.context?.suspend().catch(() => undefined);
    this.setMediaSessionPlayback();
  }

  toggle(): void {
    if (this.state.playing) this.pause();
    else this.play();
  }

  seek(positionMs: number): void {
    const chain = this.current;
    if (chain === undefined) return;
    const { durationMs } = this.position();
    const target = clamp(Number.isFinite(positionMs) ? positionMs : 0, 0, durationMs);
    if (
      chain.mode === "eternal" &&
      chain.scheduler !== undefined &&
      chain.planner !== undefined &&
      chain.beats !== undefined &&
      chain.buffer !== undefined &&
      this.context !== undefined
    ) {
      const seconds = target / 1000;
      const beatIndex = findBeatIndex(chain.beats, seconds);
      const beat = chain.beats[beatIndex];
      if (beat === undefined) return;
      const offset = clamp(seconds - beat.start, 0, beat.duration);
      if (!chain.planner.continueFrom(beatIndex)) return;
      chain.scheduler.stop();
      const scheduler = new EndlessScheduler({
        context: this.context,
        buffer: chain.buffer,
        beats: chain.beats,
        planner: chain.planner,
        initialBeat: beatIndex,
        initialOffset: offset,
        destination: chain.trackGain,
        onBeat: (step) => this.handleEternalBeat(chain, step),
      });
      chain.scheduler = scheduler;
      scheduler.start();
      if (!this.state.playing) scheduler.stopTimer();
      this.patchEternal({ beat: beatIndex });
      this.setMediaSessionPlayback();
      if (this.frozenChain === chain) this.frozenPositionMs = target;
      return;
    }
    if (chain.deck !== undefined && this.context !== undefined) {
      this.autoDj.seeked(() => chain.deck?.play(this.now, target / 1000, [[this.now, 1]]));
      this.setMediaSessionPlayback();
      if (this.frozenChain === chain) this.frozenPositionMs = target;
      return;
    }
    if (chain.mode === "element" && chain.element !== undefined) {
      this.cancelNextScheduled();
      chain.ended = false;
      chain.pendingPositionMs = target;
      if (chain.element.readyState >= 1) {
        try {
          chain.element.currentTime = target / 1000;
          chain.pendingPositionMs = undefined;
        } catch {
          chain.pendingPositionMs = target;
        }
      }
      if (this.state.playing) {
        void chain.element.play().catch((error: unknown) => this.stopIfBlocked(chain, error));
        void this.context?.resume().catch(() => undefined);
      }
      this.setMediaSessionPlayback();
      if (this.frozenChain === chain) this.frozenPositionMs = target;
      return;
    }
    if (chain.buffer !== undefined && this.context !== undefined) {
      this.cancelNextScheduled();
      if (durationMs - target > PREFETCH_WINDOW_MS) {
        this.plannedNextIndex = undefined;
        this.pruneBuffers();
      }
      if (chain.source !== undefined) {
        const old = chain.source;
        old.onended = null;
        old.buffer = null;
        try {
          old.stop();
        } catch {
          // already stopped
        }
        try {
          old.disconnect();
        } catch {
          // already disconnected
        }
        chain.source = undefined;
      }
      if (chain.decodedGain !== undefined) {
        try {
          chain.decodedGain.disconnect();
        } catch {
          // already disconnected
        }
        chain.decodedGain = undefined;
      }
      this.startDecoded(chain, chain.buffer, target, false);
      this.setMediaSessionPlayback();
      if (this.frozenChain === chain) this.frozenPositionMs = target;
    }
  }

  setVolume(volume: number): void {
    const value = clamp(Number.isFinite(volume) ? volume : 0, 0, 1);
    this.set({ volume: value });
    if (this.volumeNode !== undefined && this.context !== undefined) {
      this.volumeNode.gain.setTargetAtTime(value, this.context.currentTime, 0.01);
    }
  }

  setShuffle(on: boolean): void {
    if (this.state.shuffle === on) return;
    this.shuffleHistory = [];
    this.invalidateNextPlan();
    this.set({ shuffle: on });
    if (this.current && this.state.playing) this.updatePrefetch();
  }

  setRepeat(mode: RepeatMode): void {
    if (this.state.repeat === mode) return;
    this.invalidateNextPlan();
    this.set({ repeat: mode });
    if (this.current && this.state.playing) this.updatePrefetch();
  }

  setEternal(on: boolean): void {
    if (this.state.eternal.enabled === on) return;
    if (!on) {
      this.cancelEternalTask();
      const chain = this.current;
      const wasEternal = chain?.mode === "eternal" && chain.scheduler !== undefined;
      const positionMs = wasEternal && chain?.scheduler !== undefined ? chain.scheduler.positionMs() : 0;
      const buffer = chain?.buffer;
      if (chain?.scheduler !== undefined) {
        chain.scheduler.stop();
        chain.scheduler = undefined;
      }
      if (chain?.planner !== undefined) {
        chain.planner.free();
        chain.planner = undefined;
      }
      this.patchEternal({
        enabled: false,
        status: "off",
        prepared: undefined,
        beat: undefined,
        lastJump: undefined,
      });
      if (wasEternal && chain !== undefined && buffer !== undefined && this.context !== undefined) {
        chain.beats = undefined;
        chain.ended = false;
        this.startDecoded(chain, buffer, positionMs, false);
        this.setMediaSessionPlayback();
      }
      if (this.state.playing) this.updatePrefetch();
      return;
    }
    this.setAutoDj(false);
    this.patchEternal({
      enabled: true,
      status: "loading",
      prepared: undefined,
      beat: undefined,
      lastJump: undefined,
    });
    this.plannedNextIndex = undefined;
    this.cancelNextScheduled();
    this.releaseRetiring();
    this.pruneBuffers();
    const chain = this.current;
    if (chain === undefined) return;
    if (chain.track.durationMs > this.decodeLimitMs) {
      this.patchEternal({ status: "unavailable", prepared: undefined });
      return;
    }
    this.startEternalPreparation(this.generation, chain.track);
    if (chain.mode === "element" && chain.buffer === undefined) {
      void this.decodeCurrent(this.generation, chain, chain.track, this.position().positionMs);
    }
  }

  position(): { positionMs: number; durationMs: number } {
    const raw = this.rawPosition();
    if (
      this.frozenPositionMs !== undefined &&
      this.frozenChain === this.current &&
      this.context !== undefined &&
      this.context.state !== "running"
    ) {
      return {
        positionMs: clamp(this.frozenPositionMs, 0, raw.durationMs),
        durationMs: raw.durationMs,
      };
    }
    return raw;
  }

  private rawPosition(): { positionMs: number; durationMs: number } {
    const chain = this.current;
    if (chain === undefined) return { positionMs: 0, durationMs: 0 };
    let durationMs = chain.track.durationMs > 0 ? chain.track.durationMs : 0;
    if (chain.buffer !== undefined && chain.mode !== "element") {
      durationMs = chain.buffer.duration * 1000;
    }
    if (chain.mode === "element" && chain.element !== undefined) {
      const mediaDuration = chain.element.duration;
      if (Number.isFinite(mediaDuration) && mediaDuration > 0) {
        durationMs = mediaDuration * 1000;
      }
      let positionMs = chain.element.currentTime * 1000;
      if (positionMs === 0 && chain.pendingPositionMs !== undefined) {
        positionMs = chain.pendingPositionMs;
      }
      return { positionMs: clamp(positionMs, 0, durationMs), durationMs };
    }
    if (chain.ended) return { positionMs: durationMs, durationMs };
    if (chain.mode === "decoded" && chain.source !== undefined && this.context !== undefined) {
      const elapsed = Math.max(0, this.context.currentTime - chain.startContextTime);
      return {
        positionMs: clamp((chain.offsetSeconds + elapsed) * 1000, 0, durationMs),
        durationMs,
      };
    }
    if (chain.deck !== undefined) {
      return { positionMs: clamp(chain.deck.positionAt(this.now) * 1000, 0, durationMs), durationMs };
    }
    if (chain.mode === "eternal" && chain.scheduler !== undefined) {
      return {
        positionMs: clamp(chain.scheduler.positionMs(), 0, durationMs),
        durationMs,
      };
    }
    return {
      positionMs: clamp(chain.pendingPositionMs ?? 0, 0, durationMs),
      durationMs,
    };
  }

  destroy(): void {
    this.cancelEternalTask();
    this.leaveCurrent();
    if (this.tickTimer !== undefined && typeof window !== "undefined") window.clearInterval(this.tickTimer);
    this.tickTimer = undefined;
    if (typeof document !== "undefined") {
      document.removeEventListener("visibilitychange", this.handleVisibilityChange);
    }
    if (this.attachedContext?.onstatechange === this.handleContextState) {
      this.attachedContext.onstatechange = null;
    }
    this.attachedContext = undefined;
    this.mediaSession.clear();
    this.listeners.clear();
    if (this.context !== undefined && this.context.state !== "closed") {
      void this.context.close().catch(() => undefined);
    }
  }

  private attachContext(context: AudioContext): void {
    if (this.volumeNode === undefined) {
      this.volumeNode = context.createGain();
      this.volumeNode.gain.value = this.state.volume;
      this.volumeNode.connect(context.destination);
    }
    this.syncTick();
    if (this.attachedContext !== context) {
      if (this.attachedContext?.onstatechange === this.handleContextState) {
        this.attachedContext.onstatechange = null;
      }
      this.attachedContext = context;
      context.onstatechange = this.handleContextState;
      if (typeof document !== "undefined") {
        document.addEventListener("visibilitychange", this.handleVisibilityChange);
      }
    }
  }

  private syncTick(): void {
    const shouldRun =
      this.state.playing || this.nextScheduled !== undefined || this.pendingElementNext !== undefined;
    if (shouldRun && this.tickTimer === undefined && typeof window !== "undefined") {
      this.tickTimer = window.setInterval(() => this.tick(), TICK_INTERVAL_MS);
    } else if (!shouldRun && this.tickTimer !== undefined && typeof window !== "undefined") {
      window.clearInterval(this.tickTimer);
      this.tickTimer = undefined;
    }
  }

  private onContextState(): void {
    const context = this.context;
    if (context === undefined) return;
    if (context.state === "running") {
      if (this.interrupted) {
        this.interrupted = false;
        this.frozenChain = undefined;
        this.frozenPositionMs = undefined;
        if (this.state.playing) this.set({ buffering: false });
      }
      return;
    }
    if ((context.state === "suspended" || context.state === "interrupted") && this.state.playing) {
      if (!this.interrupted) {
        this.interrupted = true;
        this.frozenChain = this.current;
        this.frozenPositionMs = this.current === undefined ? undefined : this.rawPosition().positionMs;
      }
      this.set({ buffering: true });
      this.maybeResumeContext();
    }
  }

  private maybeResumeContext(): void {
    const context = this.context;
    if (context === undefined || !this.state.playing) return;
    if (context.state !== "suspended" && context.state !== "interrupted") return;
    if (typeof document !== "undefined" && document.visibilityState === "hidden") return;
    void context.resume().catch(() => undefined);
  }

  private ensureContext(): AudioContext {
    if (this.context === undefined) {
      if (typeof AudioContext === "undefined") throw new Error("Web Audio is unavailable");
      this.context = new AudioContext({ latencyHint: "playback" });
    }
    this.attachContext(this.context);
    return this.context;
  }

  private set(patch: Partial<PlayerState>): void {
    this.state = { ...this.state, ...patch };
    this.syncTick();
    for (const listener of this.listeners) listener(this.state);
  }

  private patchEternal(patch: Partial<EternalState>): void {
    this.set({ eternal: { ...this.state.eternal, ...patch } });
  }

  private async resolveTrack(id: Id): Promise<Track> {
    const existing = this.tracks.get(id);
    if (existing !== undefined) {
      this.tracks.delete(id);
      this.tracks.set(id, existing);
      return existing;
    }
    const pending = this.api.fetchTrack(id);
    this.tracks.set(id, pending);
    boundMap(this.tracks);
    void pending.then(
      (track) => {
        this.trackCache.set(id, track);
        boundMap(this.trackCache);
      },
      () => {
        if (this.tracks.get(id) === pending) this.tracks.delete(id);
      },
    );
    return pending;
  }

  private resolveAlbum(id: Id): Promise<AlbumDetail | null> {
    const existing = this.albumDetails.get(id);
    if (existing !== undefined) {
      this.albumDetails.delete(id);
      this.albumDetails.set(id, existing);
      return existing;
    }
    const pending = this.api.fetchAlbum(id).catch(() => null);
    this.albumDetails.set(id, pending);
    boundMap(this.albumDetails);
    return pending;
  }

  private decodeSignal(): AbortSignal {
    if (this.decodeAbort === undefined || this.decodeAbort.signal.aborted) {
      this.decodeAbort = new AbortController();
    }
    return this.decodeAbort.signal;
  }

  private abortDecode(): void {
    this.decodeAbort?.abort();
    this.decodeAbort = undefined;
    this.decoding.clear();
  }

  private decodeTrack(track: Track, signal?: AbortSignal): Promise<AudioBuffer> {
    const existing = this.decoding.get(track.id);
    if (existing !== undefined) return existing;
    const effectiveSignal = signal ?? this.decodeSignal();
    const promise = (async () => {
      const context = this.ensureContext();
      const data = await this.api.fetchAudio(track, effectiveSignal);
      if (effectiveSignal.aborted) throw new DOMException("Aborted", "AbortError");
      return context.decodeAudioData(data);
    })();
    this.decoding.set(track.id, promise);
    void promise.then(
      () => {
        if (this.decoding.get(track.id) === promise) this.decoding.delete(track.id);
      },
      () => {
        if (this.decoding.get(track.id) === promise) this.decoding.delete(track.id);
      },
    );
    return promise;
  }

  private retainBuffer(id: Id, buffer: AudioBuffer): void {
    this.buffers.set(id, buffer);
    this.pruneBuffers();
  }

  private getCachedBuffer(id: Id): AudioBuffer | undefined {
    return this.buffers.get(id);
  }

  private pruneBuffers(): void {
    const priority: Array<{ id: Id; buffer: AudioBuffer }> = [];
    const seen = new Set<Id>();
    const addChain = (chain: TrackChain | undefined): void => {
      const buffer = chain?.buffer;
      if (chain !== undefined && buffer !== undefined && !seen.has(chain.track.id)) {
        seen.add(chain.track.id);
        priority.push({ id: chain.track.id, buffer });
      }
    };
    addChain(this.current);
    addChain(this.nextScheduled?.chain);
    for (const chain of this.retiring) addChain(chain);
    if (
      !this.state.eternal.enabled &&
      this.plannedNextIndex !== undefined &&
      this.plannedNextIndex !== null
    ) {
      const item = this.state.queue.items[this.plannedNextIndex];
      const buffer = item === undefined ? undefined : this.buffers.get(item.trackId);
      if (item !== undefined && buffer !== undefined && !seen.has(item.trackId)) {
        seen.add(item.trackId);
        priority.push({ id: item.trackId, buffer });
      }
    }
    for (const id of this.buffers.keys()) {
      if (!seen.has(id)) this.buffers.delete(id);
    }
    for (const entry of priority) this.buffers.set(entry.id, entry.buffer);
    for (let index = priority.length - 1; index >= 1; index--) {
      if (this.decodedBytes() < BUFFER_BUDGET_BYTES) break;
      const entry = priority[index];
      if (entry !== undefined) this.buffers.delete(entry.id);
    }
  }

  private get now(): number {
    return this.ensureContext().currentTime;
  }

  private createChain(track: Track, albumMode: boolean): TrackChain {
    const context = this.ensureContext();
    const trackGain = context.createGain();
    trackGain.gain.value = replayGainFactor(track.replayGain, albumMode, this.replayGainMode);
    const crossfadeGain = context.createGain();
    crossfadeGain.gain.value = 1;
    trackGain.connect(crossfadeGain).connect(this.volumeNode ?? context.destination);
    return {
      track,
      trackGain,
      crossfadeGain,
      mode: "element",
      startContextTime: 0,
      offsetSeconds: 0,
      endContextTime: 0,
      startedAtMs: Date.now(),
      listenedMs: 0,
      reported: false,
      ended: false,
    };
  }

  private disposeChain(chain: TrackChain): void {
    if (chain.source !== undefined) {
      const source = chain.source;
      source.onended = null;
      source.buffer = null;
      try {
        source.stop();
      } catch {
        // already stopped
      }
      try {
        source.disconnect();
      } catch {
        // already disconnected
      }
      chain.source = undefined;
    }
    if (chain.decodedGain !== undefined) {
      try {
        chain.decodedGain.disconnect();
      } catch {
        // already disconnected
      }
      chain.decodedGain = undefined;
    }
    this.releaseElement(chain);
    chain.deck?.dispose();
    chain.deck = undefined;
    if (chain.scheduler !== undefined) {
      chain.scheduler.stop();
      chain.scheduler = undefined;
    }
    if (chain.planner !== undefined) {
      chain.planner.free();
      chain.planner = undefined;
    }
    try {
      chain.trackGain.disconnect();
    } catch {
      // already disconnected
    }
    try {
      chain.crossfadeGain.disconnect();
    } catch {
      // already disconnected
    }
    chain.buffer = undefined;
    chain.beats = undefined;
    chain.ended = true;
    this.retiring.delete(chain);
    this.pruneBuffers();
  }

  private releaseRetiring(): void {
    for (const chain of this.retiring) this.disposeChain(chain);
    this.pruneBuffers();
  }

  private releaseElement(chain: TrackChain): void {
    const audio = chain.element;
    const source = chain.elementSource;
    const fade = chain.elementFade;
    chain.element = undefined;
    chain.elementSource = undefined;
    chain.elementFade = undefined;
    if (audio !== undefined) {
      audio.onloadedmetadata = null;
      audio.onplaying = null;
      audio.onwaiting = null;
      audio.onerror = null;
      audio.onended = null;
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
    }
    if (source !== undefined) {
      try {
        source.disconnect();
      } catch {
        // already disconnected
      }
    }
    if (fade !== undefined) {
      try {
        fade.disconnect();
      } catch {
        // already disconnected
      }
    }
  }

  private cancelNextScheduled(): void {
    const scheduled = this.nextScheduled;
    this.nextScheduled = undefined;
    this.pendingElementNext = undefined;
    if (scheduled !== undefined) this.disposeChain(scheduled.chain);
    this.pruneBuffers();
    this.syncTick();
  }

  private invalidateNextPlan(): void {
    this.plannedNextIndex = undefined;
    if (this.autoDj.mixing) return;
    this.cancelNextScheduled();
    this.pruneBuffers();
  }

  private leaveCurrent(): void {
    const chain = this.current;
    this.current = undefined;
    this.autoDj.reset();
    this.interrupted = false;
    this.frozenChain = undefined;
    this.frozenPositionMs = undefined;
    this.abortDecode();
    this.plannedNextIndex = undefined;
    this.cancelNextScheduled();
    this.releaseRetiring();
    if (chain !== undefined) {
      this.settleListen(chain);
      this.reportPlay(chain, false);
      this.disposeChain(chain);
    }
    this.pruneBuffers();
  }

  private cancelEternalTask(): void {
    this.eternalToken += 1;
    this.eternalAbort?.abort();
    this.eternalAbort = undefined;
  }

  private async startTrack(index: number, startPositionMs = 0): Promise<void> {
    this.leaveCurrent();
    this.cancelEternalTask();
    this.plannedNextIndex = undefined;
    if (this.state.eternal.enabled) {
      this.patchEternal({ status: "loading", prepared: undefined, beat: undefined, lastJump: undefined });
    } else {
      this.patchEternal({ status: "off", prepared: undefined, beat: undefined, lastJump: undefined });
    }
    const items = this.state.queue.items;
    const item = items[index];
    if (item === undefined) {
      this.set({
        queue: { ...this.state.queue, index: 0 },
        trackId: null,
        playing: false,
        buffering: false,
      });
      this.mediaSession.clear();
      return;
    }
    const gen = ++this.generation;
    this.abortDecode();
    this.decodeAbort = new AbortController();
    const context = this.ensureContext();
    if (this.state.playing) void context.resume().catch(() => undefined);
    this.set({ queue: { ...this.state.queue, index }, trackId: item.trackId, buffering: true });
    let track: Track;
    try {
      track = await this.resolveTrack(item.trackId);
    } catch (error) {
      if (gen !== this.generation) return;
      this.handleTrackFailure(gen, undefined, error, startPositionMs);
      return;
    }
    if (gen !== this.generation) return;
    const chain = this.createChain(track, this.albumMode ?? false);
    chain.startedAtMs = Date.now();
    chain.listenStartedAt = this.state.playing ? Date.now() : undefined;
    chain.itemId = item.id;
    this.current = chain;
    void this.loadAlbumDetail(chain, track);
    this.setMediaSessionMetadata(track);
    this.refreshAlbumMode();
    if (this.state.eternal.enabled) this.startEternalPreparation(gen, track);
    const cached = this.getCachedBuffer(track.id);
    if (cached !== undefined) {
      this.startDecoded(chain, cached, startPositionMs, false);
      this.setMediaSessionPlayback();
      this.updatePrefetch();
      return;
    }
    if (track.durationMs > this.decodeLimitMs) {
      this.startElement(chain, track, startPositionMs, gen);
      this.setMediaSessionPlayback();
      return;
    }
    this.startElement(chain, track, startPositionMs, gen);
    this.setMediaSessionPlayback();
    if (this.crossfadeSeconds > 0 || this.state.eternal.enabled || this.autoDj.enabled) {
      void this.decodeCurrent(gen, chain, track, startPositionMs);
    }
  }

  private async decodeCurrent(
    gen: number,
    chain: TrackChain,
    track: Track,
    startPositionMs: number,
  ): Promise<void> {
    try {
      const buffer = await this.decodeTrack(track);
      if (gen !== this.generation || this.current !== chain) return;
      let positionMs = startPositionMs;
      if (chain.element !== undefined) {
        const elementTime = chain.element.currentTime * 1000;
        positionMs =
          elementTime > 0
            ? elementTime
            : (chain.pendingPositionMs ?? startPositionMs);
      }
      this.startDecoded(chain, buffer, positionMs, true);
    } catch (error) {
      if (gen !== this.generation || this.current !== chain) return;
      const positionMs =
        chain.element !== undefined
          ? chain.element.currentTime * 1000 || chain.pendingPositionMs || startPositionMs
          : startPositionMs;
      this.handleTrackFailure(gen, chain, error, positionMs);
    }
  }

  private startElement(
    chain: TrackChain,
    track: Track,
    startPositionMs: number,
    gen: number,
  ): void {
    const context = this.ensureContext();
    const audio = new Audio();
    audio.preload = "auto";
    audio.src = this.api.audioUrl(track);
    const sourceNode = context.createMediaElementSource(audio);
    const fade = context.createGain();
    fade.gain.value = 1;
    sourceNode.connect(fade).connect(chain.trackGain);
    chain.element = audio;
    chain.elementSource = sourceNode;
    chain.elementFade = fade;
    chain.mode = "element";
    chain.pendingPositionMs = startPositionMs;
    chain.ended = false;
    const applyPosition = () => {
      if (chain.element !== audio) return;
      const target = chain.pendingPositionMs ?? 0;
      if (target > 0) {
        try {
          audio.currentTime = target / 1000;
        } catch {
          return;
        }
      }
      chain.pendingPositionMs = undefined;
    };
    audio.onloadedmetadata = applyPosition;
    if (startPositionMs > 0) applyPosition();
    audio.onplaying = () => {
      if (this.current === chain && gen === this.generation) {
        this.set({ buffering: false });
        this.setMediaSessionPlayback();
      }
    };
    audio.onwaiting = () => {
      if (this.current === chain && gen === this.generation) this.set({ buffering: true });
    };
    audio.onerror = () => {
      if (this.current !== chain || gen !== this.generation) return;
      this.handleTrackFailure(gen, chain, new Error(`Track ${track.id} failed to load`), startPositionMs);
    };
    audio.onended = () => {
      if (this.current !== chain) {
        if (this.retiring.has(chain)) this.disposeChain(chain);
        return;
      }
      if (this.nextScheduled !== undefined) this.promoteNext(true);
      else this.handleTrackEnded(chain);
    };
    if (this.state.playing) {
      audio.play().catch((error: unknown) => {
        if (this.current !== chain || gen !== this.generation || !this.state.playing) return;
        if (error instanceof DOMException && error.name === "AbortError") return;
        if (this.stopIfBlocked(chain, error)) return;
        this.handleTrackFailure(gen, chain, error, startPositionMs);
      });
    }
  }

  private stopIfBlocked(chain: TrackChain, error: unknown): boolean {
    if (!(error instanceof DOMException) || error.name !== "NotAllowedError") return false;
    if (this.current === chain && this.state.playing) {
      this.set({ error: PLAYBACK_BLOCKED, playing: false, buffering: false });
    }
    return true;
  }

  private startDecoded(
    chain: TrackChain,
    buffer: AudioBuffer,
    positionMs: number,
    fadeFromElement: boolean,
  ): void {
    if (this.autoDj.enabled) {
      this.startDeck(chain, buffer, positionMs);
      return;
    }
    const context = this.ensureContext();
    const maxOffset = Math.max(0, buffer.duration - 0.001);
    const offsetSeconds = clamp(positionMs / 1000, 0, maxOffset);
    const when = context.currentTime;
    const gain = context.createGain();
    gain.connect(chain.trackGain);
    const source = startBufferSource(context, gain, buffer, when, offsetSeconds);
    chain.source = source;
    chain.decodedGain = gain;
    chain.buffer = buffer;
    this.retainBuffer(chain.track.id, buffer);
    if (this.pendingElementNext?.chain === chain) this.pendingElementNext = undefined;
    chain.mode = "decoded";
    chain.ended = false;
    chain.pendingPositionMs = undefined;
    chain.startContextTime = when;
    chain.offsetSeconds = offsetSeconds;
    chain.endContextTime = when + Math.max(0, buffer.duration - offsetSeconds);
    source.onended = () => this.handleSourceEnded(chain, source);
    if (fadeFromElement && chain.element !== undefined && this.state.playing) {
      gain.gain.setValueAtTime(0, when);
      gain.gain.linearRampToValueAtTime(1, when + FAST_START_CROSSFADE_SECONDS);
      this.fadeOutElement(chain, when);
    } else {
      gain.gain.value = 1;
      this.releaseElement(chain);
    }
    this.set({ buffering: false });
    this.setMediaSessionPlayback();
    this.updatePrefetch();
  }

  private fadeOutElement(chain: TrackChain, when: number): void {
    const { element, elementFade } = chain;
    if (elementFade !== undefined) {
      elementFade.gain.cancelScheduledValues(when);
      elementFade.gain.setValueAtTime(1, when);
      elementFade.gain.linearRampToValueAtTime(0, when + FAST_START_CROSSFADE_SECONDS);
    }
    window.setTimeout(() => {
      if (chain.element === element) this.releaseElement(chain);
    }, FAST_START_CROSSFADE_SECONDS * 1000);
  }

  private startDeck(chain: TrackChain, buffer: AudioBuffer, positionMs: number): void {
    const deck = new Deck(this.openBooth(), buffer);
    deck.play(this.now, clamp(positionMs / 1000, 0, buffer.duration));
    if (chain.element !== undefined && this.state.playing) this.fadeOutElement(chain, this.now);
    else this.detachLinear(chain);
    this.attachDeck(chain, deck);
    this.retainBuffer(chain.track.id, buffer);
    this.set({ buffering: false });
    this.setMediaSessionPlayback();
  }

  private attachDeck(chain: TrackChain, deck: Deck): void {
    chain.deck = deck;
    chain.buffer = deck.buffer;
    chain.mode = "dj";
    chain.ended = false;
    chain.pendingPositionMs = undefined;
    deck.onEnded = () => {
      if (!this.autoDj.deckEnded(deck)) this.handleTrackEnded(chain);
    };
  }

  private openBooth(): Booth {
    const context = this.ensureContext();
    this.booth ??= new Booth(context, this.volumeNode ?? context.destination);
    return this.booth;
  }

  private createAutoDj(): AutoDj {
    const playing = (chain: TrackChain | undefined): Playing | null =>
      chain?.deck === undefined || chain.itemId === undefined
        ? null
        : { itemId: chain.itemId, track: chain.track, deck: chain.deck };
    return new AutoDj({
      booth: () => this.openBooth(),
      loadPlanner: loadMixPlanner,
      playing: () => playing(this.current),
      current: () => this.current?.track ?? null,
      next: () => {
        if (this.plannedNextIndex === undefined) {
          this.plannedNextIndex = this.findNextPlayableIndex(this.state.queue.index, false);
        }
        return this.plannedNextIndex === null
          ? null
          : (this.state.queue.items[this.plannedNextIndex] ?? null);
      },
      skip: () => this.next(),
      isMixable: (track) => track.durationMs <= this.decodeLimitMs,
      isQueued: (itemId) => this.state.queue.items.some((item) => item.id === itemId),
      loadTrack: (id) => this.resolveTrack(id),
      loadProfile: (id) => this.api.fetchMix(id),
      loadSungLines: async (track) => {
        if (!track.hasLyrics) return [];
        const lyrics = await this.api.fetchLyrics(track.id).catch(() => null);
        if (!lyrics?.synced) return [];
        return lyrics.lines.flatMap(({ timeMs, text }) =>
          timeMs === null || timeMs === undefined || text.trim() === "" ? [] : [timeMs / 1000],
        );
      },
      loadBuffer: async (track) => {
        const buffer = this.getCachedBuffer(track.id) ?? (await this.decodeTrack(track));
        this.retainBuffer(track.id, buffer);
        return buffer;
      },
      fail: (item, error) => {
        if (error instanceof DOMException && error.name === "AbortError") return;
        this.failedItems.add(item.id);
        this.plannedNextIndex = undefined;
        this.set({ error: messageOf(error) });
      },
      bringIn: ({ itemId, track, deck }) => {
        const chain = this.createChain(track, false);
        chain.itemId = itemId;
        this.attachDeck(chain, deck);
        this.nextScheduled = {
          chain,
          index: this.plannedNextIndex ?? this.state.queue.index,
          trackId: track.id,
          startContextTime: Number.POSITIVE_INFINITY,
          endContextTime: Number.POSITIVE_INFINITY,
        };
      },
      handOver: () => this.promoteNext(false),
      sendAway: () => this.cancelNextScheduled(),
      retire: () => this.releaseRetiring(),
      changed: (dj) => this.set({ dj }),
    });
  }

  private createDjControls(): DjControls {
    const dj = this.autoDj;
    return {
      setEnabled: (on) => this.setAutoDj(on),
      mixNow: () => dj.mixNow(),
      keepGoing: () => dj.keepGoing(),
      choose: (choice) => dj.choose(choice),
      turn: (side, knob, value) => dj.turn(side, knob, value),
      crossfade: (position) => dj.crossfade(position),
      release: () => dj.release(),
      read: () => dj.read(),
    };
  }

  private setAutoDj(on: boolean): void {
    if (this.autoDj.enabled === on) return;
    if (on) this.setEternal(false);
    const { positionMs } = this.position();
    this.autoDj.setEnabled(on);
    this.invalidateNextPlan();
    this.releaseRetiring();
    const chain = this.current;
    if (chain === undefined || chain.ended) return;
    if (chain.buffer !== undefined && chain.mode !== "element") {
      this.detachLinear(chain);
      this.startDecoded(chain, chain.buffer, positionMs, false);
    } else if (on && chain.track.durationMs <= this.decodeLimitMs) {
      void this.decodeCurrent(this.generation, chain, chain.track, positionMs);
    }
  }

  private handleTrackFailure(
    gen: number,
    chain: TrackChain | undefined,
    error: unknown,
    positionMs: number,
  ): void {
    if (gen !== this.generation) return;
    this.set({ error: messageOf(error), buffering: false });
    this.cancelEternalTask();
    this.plannedNextIndex = undefined;
    if (chain !== undefined) {
      chain.reported = true;
      if (this.current === chain) this.current = undefined;
      this.cancelNextScheduled();
      this.disposeChain(chain);
    } else {
      this.cancelNextScheduled();
    }
    this.releaseRetiring();
    this.pruneBuffers();
    const item = this.state.queue.items[this.state.queue.index];
    if (item === undefined) {
      this.set({ playing: false, trackId: null });
      return;
    }
    const attempts = this.retryCounts.get(item.id) ?? 0;
    if (attempts < 1) {
      this.retryCounts.set(item.id, attempts + 1);
      void this.startTrack(this.state.queue.index, positionMs);
      return;
    }
    this.retryCounts.delete(item.id);
    this.failedItems.add(item.id);
    this.plannedNextIndex = undefined;
    const next = this.findNextPlayableIndex(this.state.queue.index, false);
    if (next !== null) {
      void this.startTrack(next, 0);
      return;
    }
    this.set({ playing: false, buffering: false, trackId: null });
    this.mediaSession.clear();
  }

  private handleSourceEnded(chain: TrackChain, source: AudioBufferSourceNode): void {
    if (chain !== this.current) {
      this.disposeChain(chain);
      return;
    }
    if (chain.source !== source) return;
    source.buffer = null;
    if (this.nextScheduled !== undefined) {
      this.promoteNext(true);
      return;
    }
    this.handleTrackEnded(chain);
  }

  private handleTrackEnded(chain: TrackChain): void {
    if (chain !== this.current) return;
    this.pendingElementNext = undefined;
    chain.ended = true;
    this.settleListen(chain);
    this.reportPlay(chain, true);
    const nextIndex = this.nextForNatural();
    if (nextIndex !== null) {
      if (this.state.shuffle) this.shuffleHistory.push(this.state.queue.index);
      void this.startTrack(nextIndex, 0);
      return;
    }
    chain.buffer = undefined;
    this.releaseRetiring();
    this.pruneBuffers();
    if (this.context?.state === "running") {
      void this.context.suspend().catch(() => undefined);
    }
    this.set({ playing: false, buffering: false });
    this.setMediaSessionPlayback();
  }

  private promoteNext(expectedEnded: boolean): void {
    const scheduled = this.nextScheduled;
    if (scheduled === undefined) return;
    this.nextScheduled = undefined;
    const old = this.current;
    const chain = scheduled.chain;
    this.current = chain;
    this.plannedNextIndex = undefined;
    this.pendingElementNext = undefined;
    const queued = this.state.queue.items.findIndex((item) => item.id === chain.itemId);
    const index = queued < 0 ? scheduled.index : queued;
    if (old !== undefined) {
      this.settleListen(old);
      this.reportPlay(old, true);
      old.ended = true;
      if (this.state.shuffle && this.state.queue.index !== index) {
        this.shuffleHistory.push(this.state.queue.index);
      }
      if (expectedEnded) this.disposeChain(old);
      else this.retiring.add(old);
    }
    chain.startedAtMs = Date.now();
    chain.listenStartedAt = this.state.playing ? Date.now() : undefined;
    this.pruneBuffers();
    this.set({
      queue: { ...this.state.queue, index },
      trackId: chain.track.id,
      buffering: false,
    });
    void this.loadAlbumDetail(chain, chain.track);
    this.setMediaSessionMetadata(chain.track);
    this.setMediaSessionPlayback();
    if (this.state.eternal.enabled) {
      this.cancelEternalTask();
      this.startEternalPreparation(this.generation, chain.track);
    }
    this.updatePrefetch();
  }

  private tick(): void {
    const context = this.context;
    if (context !== undefined && this.nextScheduled !== undefined) {
      if (context.currentTime >= this.nextScheduled.startContextTime) {
        this.promoteNext(false);
      }
    }
    const pending = this.pendingElementNext;
    if (
      context !== undefined &&
      pending !== undefined &&
      pending.chain === this.current &&
      this.nextScheduled === undefined &&
      !pending.chain.ended
    ) {
      const audio = pending.chain.element;
      if (audio !== undefined && Number.isFinite(audio.duration)) {
        const remaining = (audio.duration - audio.currentTime) / audio.playbackRate;
        if (remaining <= 2) {
          pending.chain.endContextTime = context.currentTime + remaining;
          this.scheduleNextSource(pending.chain, pending.track, pending.buffer, pending.nextIndex);
          this.pendingElementNext = undefined;
          this.syncTick();
        }
      }
    }
    const chain = this.current;
    if (chain === undefined || chain.ended || !this.state.playing) return;
    if (chain.mode === "eternal") return;
    if (this.autoDj.enabled) {
      this.autoDj.tick();
      return;
    }
    this.updatePrefetch();
    const { prepared, beat } = this.state.eternal;
    if (prepared === undefined) return;
    const current = this.linearBeat(prepared);
    if (current !== beat) this.patchEternal({ beat: current });
  }

  private updatePrefetch(): void {
    const chain = this.current;
    if (chain === undefined || chain.mode === "eternal" || chain.ended) return;
    if (
      this.state.eternal.enabled ||
      this.autoDj.enabled ||
      this.retiring.size > 0 ||
      this.nextScheduled !== undefined ||
      this.prefetchingItemId !== undefined
    ) {
      return;
    }
    const { positionMs, durationMs } = this.position();
    if (durationMs - positionMs > PREFETCH_WINDOW_MS) return;
    const index = this.state.queue.index;
    if (this.plannedNextIndex === undefined) {
      this.plannedNextIndex = this.findNextPlayableIndex(index, false);
    }
    const nextIndex = this.plannedNextIndex;
    if (nextIndex === null || nextIndex === undefined) return;
    const item = this.state.queue.items[nextIndex];
    if (item === undefined) return;
    this.prefetchingItemId = item.id;
    void this.prefetchNext(chain, item, nextIndex).finally(() => {
      if (this.prefetchingItemId === item.id) this.prefetchingItemId = undefined;
    });
  }

  private async prefetchNext(chain: TrackChain, item: QueueItem, nextIndex: number): Promise<void> {
    const gen = this.generation;
    let lastError: unknown;
    for (let attempt = 0; attempt < 2; attempt++) {
      try {
        const track =
          item.trackId === chain.track.id
            ? chain.track
            : await this.resolveTrack(item.trackId);
        if (
          gen !== this.generation ||
          this.current !== chain ||
          this.plannedNextIndex !== nextIndex
        ) {
          return;
        }
        if (track.durationMs > this.decodeLimitMs) return;
        const cached = this.getCachedBuffer(track.id);
        const buffer = cached ?? (await this.decodeTrack(track));
        if (
          gen !== this.generation ||
          this.current !== chain ||
          this.plannedNextIndex !== nextIndex ||
          this.state.eternal.enabled ||
          this.retiring.size > 0 ||
          this.nextScheduled !== undefined
        ) {
          return;
        }
        const position = this.position();
        if (position.durationMs - position.positionMs > PREFETCH_WINDOW_MS) return;
        if (chain.mode === "decoded") {
          this.scheduleNextSource(chain, track, buffer, nextIndex);
        } else {
          this.retainBuffer(track.id, buffer);
          this.pendingElementNext = { chain, track, buffer, nextIndex };
        }
        return;
      } catch (error) {
        if (error instanceof DOMException && error.name === "AbortError") return;
        lastError = error;
      }
    }
    if (
      gen !== this.generation ||
      this.current !== chain ||
      this.plannedNextIndex !== nextIndex
    ) {
      return;
    }
    this.set({ error: messageOf(lastError) });
    this.failedItems.add(item.id);
    this.plannedNextIndex = undefined;
    this.pendingElementNext = undefined;
  }

  private scheduleNextSource(
    chain: TrackChain,
    track: Track,
    buffer: AudioBuffer,
    nextIndex: number,
  ): void {
    const context = this.ensureContext();
    const now = context.currentTime;
    const endTime = chain.endContextTime;
    if (!(endTime > now + 0.005)) return;
    const crossfade = this.crossfadeSeconds;
    let startTime = nextTrackStart(chain.startContextTime, endTime - chain.startContextTime, crossfade);
    if (startTime < now + 0.01) startTime = crossfade > 0 ? now + 0.01 : endTime;
    if (startTime > endTime) startTime = endTime;
    const fade = Math.max(0, Math.min(crossfade, endTime - startTime));
    const nextChain = this.createChain(track, this.albumMode ?? false);
    nextChain.startedAtMs = Date.now();
    const sourceFade = context.createGain();
    sourceFade.gain.value = fade > 0 ? 0 : 1;
    sourceFade.connect(nextChain.trackGain);
    const source = startBufferSource(context, sourceFade, buffer, startTime, 0);
    nextChain.source = source;
    nextChain.decodedGain = sourceFade;
    nextChain.buffer = buffer;
    nextChain.mode = "decoded";
    nextChain.startContextTime = startTime;
    nextChain.offsetSeconds = 0;
    nextChain.endContextTime = startTime + buffer.duration;
    source.onended = () => this.handleSourceEnded(nextChain, source);
    if (fade > 0) {
      sourceFade.gain.setValueAtTime(0, startTime);
      sourceFade.gain.linearRampToValueAtTime(1, startTime + fade);
      const oldGain = chain.crossfadeGain.gain;
      oldGain.cancelScheduledValues(startTime);
      oldGain.setValueAtTime(1, startTime);
      oldGain.linearRampToValueAtTime(0, startTime + fade);
    }
    this.nextScheduled = {
      chain: nextChain,
      index: nextIndex,
      trackId: track.id,
      startContextTime: startTime,
      endContextTime: nextChain.endContextTime,
    };
    this.retainBuffer(track.id, buffer);
    this.syncTick();
  }

  private computeNextIndex(
    fromIndex: number,
    manual: boolean,
    visited = new Set<number>(),
  ): number | null {
    const length = this.state.queue.items.length;
    if (length === 0) return null;
    if (!manual && this.state.repeat === "one") return fromIndex;
    if (this.state.shuffle) {
      if (length <= 1) {
        return !manual && this.state.repeat === "all" ? fromIndex : null;
      }
      if (visited.size >= length - 1) return null;
      for (let tries = 0; tries < 64; tries++) {
        const candidate = Math.floor(Math.random() * length);
        if (candidate === fromIndex || visited.has(candidate)) continue;
        return candidate;
      }
      for (let offset = 1; offset < length; offset++) {
        const candidate = (fromIndex + offset) % length;
        if (!visited.has(candidate)) return candidate;
      }
      return null;
    }
    const next = fromIndex + 1;
    if (next < length) return next;
    return this.state.repeat === "all" ? 0 : null;
  }

  private findNextPlayableIndex(fromIndex: number, manual: boolean): number | null {
    const visited = new Set<number>();
    let from = fromIndex;
    let nextManual = manual;
    while (true) {
      const candidate = this.computeNextIndex(from, nextManual, visited);
      if (candidate === null || visited.has(candidate)) return null;
      visited.add(candidate);
      const item = this.state.queue.items[candidate];
      if (item === undefined) return null;
      if (!this.failedItems.has(item.id)) return candidate;
      from = candidate;
      nextManual = true;
    }
  }

  private nextForNatural(): number | null {
    const index = this.state.queue.index;
    if (this.plannedNextIndex !== undefined && this.plannedNextIndex !== null) {
      const item = this.state.queue.items[this.plannedNextIndex];
      if (item !== undefined && !this.failedItems.has(item.id)) return this.plannedNextIndex;
    }
    return this.findNextPlayableIndex(index, false);
  }

  private settleListen(chain: TrackChain): number {
    if (chain.listenStartedAt !== undefined) {
      chain.listenedMs += Math.max(0, Date.now() - chain.listenStartedAt);
      chain.listenStartedAt = undefined;
    }
    return chain.listenedMs;
  }

  private reportPlay(chain: TrackChain, completed: boolean): void {
    if (chain.reported) return;
    chain.reported = true;
    if (!this.active || !this.reportPlaysEnabled) return;
    const listenedMs = this.settleListen(chain);
    const durationMs = chain.track.durationMs;
    const threshold = Math.min(30_000, durationMs / 2);
    if (!completed && listenedMs < threshold) return;
    const playedMs = Math.min(Math.round(listenedMs), durationMs > 0 ? Math.round(durationMs) : Math.round(listenedMs));
    const report = {
      trackId: chain.track.id,
      startedAt: Math.round(chain.startedAtMs),
      playedMs: Math.max(0, playedMs),
      completed,
    };
    void this.ensureRole().then((role) => {
      if (role === "user" || role === "admin") {
        void this.api.reportPlay(report).catch(() => undefined);
      }
    });
  }

  private ensureRole(): Promise<"admin" | "user" | "guest" | null> {
    this.rolePromise ??= this.api
      .fetchMe()
      .then((me) => me?.user.role ?? null)
      .catch(() => null);
    return this.rolePromise;
  }

  private refreshAlbumMode(): void {
    const chain = this.current;
    if (chain === undefined) return;
    const items = this.state.queue.items;
    const track = chain.track;
    if (items.length <= 1) {
      this.albumMode = false;
      this.applyAlbumMode(false);
      return;
    }
    const albumMode = items.every((item) => {
      if (item.trackId === track.id) return true;
      const other = this.trackCache.get(item.trackId) ?? store.getTrack(item.trackId);
      return other?.albumId === track.albumId;
    });
    this.albumMode = albumMode;
    this.applyAlbumMode(albumMode);
  }

  private applyAlbumMode(albumMode: boolean): void {
    this.albumMode = albumMode;
    const chains: TrackChain[] = [];
    if (this.current !== undefined) chains.push(this.current);
    if (this.nextScheduled !== undefined) chains.push(this.nextScheduled.chain);
    for (const chain of chains) {
      const factor = replayGainFactor(chain.track.replayGain, albumMode, this.replayGainMode);
      if (this.context !== undefined) {
        chain.trackGain.gain.setTargetAtTime(factor, this.context.currentTime, 0.02);
      } else {
        chain.trackGain.gain.value = factor;
      }
    }
  }

  private async loadAlbumDetail(chain: TrackChain, track: Track): Promise<void> {
    const detail = await this.resolveAlbum(track.albumId);
    if (detail === null) return;
    chain.albumDetail = detail;
    if (this.current === chain) this.setMediaSessionMetadata(track);
  }

  private setMediaSessionMetadata(track: Track): void {
    this.mediaSession.setMetadata(track, this.current?.albumDetail);
  }

  private setMediaSessionPlayback(): void {
    const chain = this.current;
    if (chain === undefined) {
      this.mediaSession.setPlayback(false, 0, 0);
      return;
    }
    const { positionMs, durationMs } = this.position();
    this.mediaSession.setPlayback(this.state.playing, positionMs, durationMs);
  }

  private startEternalPreparation(gen: number, track: Track): void {
    this.cancelEternalTask();
    if (!this.state.eternal.enabled) return;
    this.plannedNextIndex = undefined;
    this.cancelNextScheduled();
    this.releaseRetiring();
    this.pruneBuffers();
    if (track.durationMs > this.decodeLimitMs) {
      this.patchEternal({
        status: "unavailable",
        prepared: undefined,
        beat: undefined,
        lastJump: undefined,
      });
      return;
    }
    const token = this.eternalToken;
    const abort = new AbortController();
    this.eternalAbort = abort;
    this.patchEternal({ status: "loading", prepared: undefined, beat: undefined, lastJump: undefined });
    void this.runEternalPreparation(token, gen, track, abort.signal);
  }

  private isEternalCurrent(token: number, gen: number, track: Track): boolean {
    return (
      token === this.eternalToken &&
      gen === this.generation &&
      this.state.eternal.enabled &&
      this.current?.track.id === track.id
    );
  }

  private async runEternalPreparation(
    token: number,
    gen: number,
    track: Track,
    signal: AbortSignal,
  ): Promise<void> {
    try {
      const [buffer, prepared] = await Promise.all([
        this.current?.buffer ?? this.getCachedBuffer(track.id) ?? this.decodeTrack(track),
        this.api.fetchEternal(track.id, this.eternalOptions.threshold, signal).then((prepared) => {
          if (this.isEternalCurrent(token, gen, track) && prepared.analysis.beats.length > 0) {
            this.patchEternal({ status: "ready", prepared, beat: this.linearBeat(prepared) });
          }
          return prepared;
        }),
      ]);
      if (!this.isEternalCurrent(token, gen, track) || signal.aborted) return;
      this.retainBuffer(track.id, buffer);
      if (prepared.analysis.beats.length === 0) {
        this.patchEternal({ status: "unavailable", prepared: undefined });
        return;
      }
      const planner = await createPlanner(prepared.graph);
      if (!this.isEternalCurrent(token, gen, track) || signal.aborted) {
        planner.free();
        return;
      }
      const current = this.current;
      if (current === undefined || current.track.id !== track.id) {
        planner.free();
        return;
      }
      const seconds = this.position().positionMs / 1000;
      const beats = prepared.analysis.beats;
      const beatIndex = findBeatIndex(beats, seconds);
      const beat = beats[beatIndex];
      if (beat === undefined) {
        planner.free();
        this.patchEternal({ status: "unavailable", prepared: undefined });
        return;
      }
      const offset = clamp(seconds - beat.start, 0, beat.duration);
      if (!planner.continueFrom(beatIndex)) {
        planner.free();
        this.patchEternal({ status: "unavailable", prepared: undefined });
        return;
      }
      this.detachLinear(current);
      this.cancelNextScheduled();
      this.plannedNextIndex = undefined;
      current.buffer = buffer;
      current.beats = beats;
      current.planner = planner;
      const context = this.ensureContext();
      const scheduler = new EndlessScheduler({
        context,
        buffer,
        beats,
        planner,
        initialBeat: beatIndex,
        initialOffset: offset,
        destination: current.trackGain,
        onBeat: (step) => this.handleEternalBeat(current, step),
      });
      current.scheduler = scheduler;
      current.mode = "eternal";
      current.ended = false;
      scheduler.start();
      if (!this.state.playing) scheduler.stopTimer();
      this.patchEternal({ beat: beatIndex });
      this.set({ buffering: false });
      this.setMediaSessionPlayback();
    } catch (error) {
      if (signal.aborted || !this.isEternalCurrent(token, gen, track)) return;
      if (error instanceof DOMException && error.name === "AbortError") return;
      this.patchEternal({ status: "unavailable", prepared: undefined });
    }
  }

  private linearBeat(prepared: PreparedTrack): number {
    return findBeatIndex(prepared.analysis.beats, this.position().positionMs / 1000);
  }

  private detachLinear(chain: TrackChain): void {
    if (chain.source !== undefined) {
      const source = chain.source;
      source.onended = null;
      source.buffer = null;
      try {
        source.stop();
      } catch {
        // already stopped
      }
      try {
        source.disconnect();
      } catch {
        // already disconnected
      }
      chain.source = undefined;
    }
    if (chain.decodedGain !== undefined) {
      try {
        chain.decodedGain.disconnect();
      } catch {
        // already disconnected
      }
      chain.decodedGain = undefined;
    }
    chain.deck?.dispose();
    chain.deck = undefined;
    if (chain.element !== undefined) this.releaseElement(chain);
  }

  private handleEternalBeat(chain: TrackChain, step: PlannedBeat): void {
    if (this.current !== chain || !this.state.eternal.enabled) return;
    if (step.jumpedFrom !== null) {
      this.patchEternal({
        beat: step.beat,
        lastJump: { from: step.jumpedFrom, to: step.beat },
      });
    } else {
      this.patchEternal({ beat: step.beat });
    }
  }
}
