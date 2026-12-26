import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { HttpAudioApi, type AudioApi } from "./api";
import { DJ_OFF } from "./dj/types";
import { stillDj } from "./fixtures/dj";
import { store } from "../data/store";
import { Engine, type EngineOptions, PLAYBACK_BLOCKED } from "./engine";
import type { ClientFrame, ServerFrame } from "../data/ws";
import { SessionController, type SessionTransport } from "../features/connect/session-controller";
import { emptySession } from "../features/connect/session-model";
import type { AlbumDetail, PlayerState, Track } from "./types";

class FakeGain {
  gain = {
    value: 1,
    setValueAtTime: () => undefined,
    linearRampToValueAtTime: () => undefined,
    setTargetAtTime: () => undefined,
    cancelScheduledValues: () => undefined,
  };

  connect(node?: unknown): unknown {
    return node ?? this;
  }

  disconnect(): void {}
}

class FakeBufferSource {
  buffer: unknown = null;
  onended: (() => void) | null = null;
  start = vi.fn((_when?: number, _offset?: number) => undefined);
  connect(node?: unknown): unknown {
    return node ?? this;
  }
  disconnect(): void {}
  stop(): void {}
}

class FakeAudioContext {
  state: AudioContextState = "running";
  currentTime = 0;
  destination = {};
  sources: FakeBufferSource[] = [];
  onstatechange: (() => void) | null = null;
  resume = vi.fn(async () => undefined);
  suspend = vi.fn(async () => {
    this.setState("suspended");
  });
  close = vi.fn(async () => {
    this.state = "closed";
  });

  createGain(): FakeGain {
    return new FakeGain();
  }

  createMediaElementSource(): FakeGain {
    return new FakeGain();
  }

  createBufferSource(): FakeBufferSource {
    const source = new FakeBufferSource();
    this.sources.push(source);
    return source;
  }

  async decodeAudioData(): Promise<unknown> {
    return { duration: 3, length: 132_300, numberOfChannels: 1 };
  }

  setState(state: AudioContextState): void {
    this.state = state;
    this.onstatechange?.();
  }
}

interface FakeChain {
  mode: string;
  element?: HTMLAudioElement;
  track: Track;
  ended: boolean;
  pendingPositionMs?: number;
}

interface EngineInternals {
  current?: FakeChain;
  state: import("./types").PlayerState;
  tickTimer?: number;
  pendingElementNext?: { track: { id: string } };
  tick(): void;
  startTrack(index: number, positionMs?: number): Promise<void>;
}

function internals(engine: Engine): EngineInternals {
  return engine as unknown as EngineInternals;
}

function makeTrack(id: string, durationMs = 60_000): Track {
  return {
    id,
    albumId: "album-1",
    artistIds: ["artist-1"],
    title: `Track ${id}`,
    sortTitle: `Track ${id}`,
    discNo: 1,
    trackNo: 1,
    durationMs,
    format: "wav",
    sampleRate: 44_100,
    channels: 1,
    contentHash: `hash-${id}`,
    artworkId: null,
    hasLyrics: false,
    replayGain: {},
    addedAt: 1,
    updatedAt: 1,
  };
}

function makeApi(tracks: Map<string, Track>): AudioApi {
  const album: AlbumDetail = {
    album: {
      id: "album-1",
      title: "Album",
      sortTitle: "Album",
      artistId: "artist-1",
      artworkId: null,
      createdAt: 1,
      updatedAt: 1,
    },
    artist: { id: "artist-1", name: "Artist", sortName: "Artist", createdAt: 1, updatedAt: 1 },
    tracks: [...tracks.values()],
  };
  return {
    fetchTrack: (id) => {
      const track = tracks.get(id);
      return track === undefined ? Promise.reject(new Error("missing track")) : Promise.resolve(track);
    },
    fetchAlbum: () => Promise.resolve(album),
    fetchAudio: () => Promise.resolve(new ArrayBuffer(8)),
    audioUrl: () => "blob:fake",
    artworkUrl: () => "",
    fetchEternal: () => Promise.reject(new Error("no analysis")),
    fetchMix: () => Promise.reject(new Error("no analysis")),
    fetchLyrics: () => Promise.reject(new Error("no lyrics")),
    reportPlay: () => Promise.resolve(),
    fetchMe: () => Promise.resolve(null),
  };
}

const engines: Engine[] = [];
const controllers: SessionController[] = [];
let originalVisibility = "visible";

function setVisibility(value: string): void {
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => value });
}

beforeEach(() => {
  HTMLMediaElement.prototype.play = () => Promise.resolve();
  HTMLMediaElement.prototype.pause = () => undefined;
  HTMLMediaElement.prototype.load = () => undefined;
  originalVisibility = document.visibilityState;
});

afterEach(() => {
  for (const controller of controllers.splice(0)) controller.dispose();
  for (const engine of engines.splice(0)) engine.destroy();
  setVisibility(originalVisibility);
  vi.restoreAllMocks();
});

function makeEngine(
  api: AudioApi,
  context = new FakeAudioContext(),
  options: EngineOptions = {},
): { engine: Engine; context: FakeAudioContext } {
  const engine = new Engine({ api, context: context as unknown as AudioContext, ...options });
  engines.push(engine);
  return { engine, context };
}

describe("context interruptions", () => {
  test("buffers while suspended, resumes on visible and freezes position", async () => {
    const tracks = new Map([["t1", makeTrack("t1")]]);
    const { engine, context } = makeEngine(makeApi(tracks));
    const element = {
      currentTime: 12.5,
      duration: 60,
      pause: () => undefined,
      load: () => undefined,
      removeAttribute: () => undefined,
    } as unknown as HTMLAudioElement;
    const inner = internals(engine);
    inner.current = { mode: "element", element, track: makeTrack("t1"), ended: false };
    inner.state = { ...engine.getState(), playing: true };

    setVisibility("hidden");
    context.setState("suspended");
    expect(engine.getState().playing).toBe(true);
    expect(engine.getState().buffering).toBe(true);
    expect(context.resume).not.toHaveBeenCalled();

    element.currentTime = 20;
    expect(engine.position().positionMs).toBe(12_500);

    setVisibility("visible");
    document.dispatchEvent(new Event("visibilitychange"));
    expect(context.resume).toHaveBeenCalledTimes(1);
    expect(engine.getState().buffering).toBe(true);

    context.setState("running");
    expect(engine.getState().buffering).toBe(false);
    expect(engine.position().positionMs).toBe(20_000);
  });
});

describe("tick interval", () => {
  test("runs while playing and stops while paused", async () => {
    const tracks = new Map([["t1", makeTrack("t1")]]);
    const { engine } = makeEngine(makeApi(tracks));
    expect(internals(engine).tickTimer).toBeUndefined();

    engine.playQueue(["t1"], 0);
    expect(engine.getState().playing).toBe(true);
    expect(internals(engine).tickTimer).toBeDefined();

    engine.pause();
    expect(internals(engine).tickTimer).toBeUndefined();

    engine.play();
    expect(internals(engine).tickTimer).toBeDefined();
  });
});

describe("decode only when needed", () => {
  test("does not decode the current track when crossfade is 0 and eternal is off", async () => {
    const tracks = new Map([["t1", makeTrack("t1")]]);
    const fetchAudio = vi.fn(() => Promise.resolve(new ArrayBuffer(8)));
    const api: AudioApi = { ...makeApi(tracks), fetchAudio };
    const { engine } = makeEngine(api);
    engine.playQueue(["t1"], 0);
    await vi.waitFor(() => expect(internals(engine).current?.mode).toBe("element"));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(fetchAudio).not.toHaveBeenCalled();
  });

  test("decodes the current track when crossfade is above 0", async () => {
    const tracks = new Map([["t1", makeTrack("t1", 3_000)]]);
    const fetchAudio = vi.fn(() => Promise.resolve(new ArrayBuffer(8)));
    const api: AudioApi = { ...makeApi(tracks), fetchAudio };
    const { engine } = makeEngine(api, new FakeAudioContext(), { crossfadeSeconds: 3 });
    engine.playQueue(["t1"], 0);
    await vi.waitFor(() => expect(internals(engine).current?.mode).toBe("decoded"));
    expect(fetchAudio).toHaveBeenCalledTimes(1);
  });
});

describe("element gapless scheduling", () => {
  test("schedules the prefetched next source at the element end and promotes once on ended", async () => {
    const tracks = new Map([
      ["t1", makeTrack("t1")],
      ["t2", makeTrack("t2")],
    ]);
    const { engine, context } = makeEngine(makeApi(tracks), new FakeAudioContext(), {
      crossfadeSeconds: 0,
    });
    const inner = internals(engine);
    engine.playQueue(["t1", "t2"], 0);
    await vi.waitFor(() => expect(inner.current?.mode).toBe("element"));
    const element = inner.current?.element;
    if (element === undefined) throw new Error("expected element chain");
    let elementTime = 35;
    Object.defineProperty(element, "duration", { configurable: true, get: () => 60 });
    Object.defineProperty(element, "currentTime", {
      configurable: true,
      get: () => elementTime,
      set: (value: number) => {
        elementTime = value;
      },
    });
    context.currentTime = 10;
    await vi.waitFor(() => expect(inner.pendingElementNext?.track.id).toBe("t2"));

    elementTime = 58.5;
    inner.tick();
    expect(context.sources).toHaveLength(1);
    const start = context.sources[0]?.start;
    expect(start).toHaveBeenCalledTimes(1);
    const when = start?.mock.calls[0]?.[0];
    expect(when).toBeDefined();
    expect(Math.abs((when ?? Number.NaN) - (context.currentTime + 1.5))).toBeLessThan(0.001);

    const startTrack = vi.spyOn(inner, "startTrack");
    element.dispatchEvent(new Event("ended"));
    expect(startTrack).not.toHaveBeenCalled();
    expect(context.sources).toHaveLength(1);
    expect(start).toHaveBeenCalledTimes(1);
    expect(inner.current?.track.id).toBe("t2");
    expect(inner.current?.mode).toBe("decoded");
  });
});

describe("buffer byte budget", () => {
  interface FakeBufferLike {
    length: number;
    numberOfChannels: number;
  }
  interface BudgetInternals {
    buffers: Map<string, FakeBufferLike>;
    current?: { track: { id: string }; buffer?: FakeBufferLike };
    nextScheduled?: { trackId: string; chain: { track: { id: string }; buffer?: FakeBufferLike } };
    retiring: Set<{ track: { id: string }; buffer?: FakeBufferLike }>;
    plannedNextIndex?: number | null;
    state: import("./types").PlayerState;
    pruneBuffers(): void;
  }

  function budgetInternals(engine: Engine): BudgetInternals {
    return engine as unknown as BudgetInternals;
  }

  function bufferOf(mib: number): FakeBufferLike {
    return { length: (mib * 1024 * 1024) / 4, numberOfChannels: 1 };
  }

  function setup(sizes: { cur: number; next: number; old: number; planned?: number }): BudgetInternals {
    const { engine } = makeEngine(makeApi(new Map()));
    const inner = budgetInternals(engine);
    const entries: Array<[string, FakeBufferLike]> = [
      ["cur", bufferOf(sizes.cur)],
      ["next", bufferOf(sizes.next)],
      ["old", bufferOf(sizes.old)],
    ];
    if (sizes.planned !== undefined) entries.push(["planned", bufferOf(sizes.planned)]);
    inner.buffers = new Map(entries);
    inner.current = { track: { id: "cur" }, buffer: entries[0]?.[1] };
    inner.nextScheduled = { trackId: "next", chain: { track: { id: "next" }, buffer: entries[1]?.[1] } };
    inner.retiring = new Set([{ track: { id: "old" }, buffer: entries[2]?.[1] }]);
    inner.plannedNextIndex = sizes.planned === undefined ? null : 0;
    inner.state = {
      ...engine.getState(),
      queue: { items: [{ id: "i1", trackId: "planned" }], index: 0, contextLabel: null },
    };
    return inner;
  }

  test("evicts planned and retiring buffers before the scheduled next, keeping current", () => {
    const inner = setup({ cur: 80, next: 80, old: 80, planned: 80 });
    inner.pruneBuffers();
    expect([...inner.buffers.keys()].sort()).toEqual(["cur", "next"]);
  });

  test("evicts the scheduled next only when current alone exceeds the budget with it", () => {
    const inner = setup({ cur: 100, next: 100, old: 100, planned: 100 });
    inner.pruneBuffers();
    expect([...inner.buffers.keys()]).toEqual(["cur"]);
  });
});

describe("abort superseded decodes", () => {
  test("rapid next aborts the previous fetch signal", async () => {
    const tracks = new Map([
      ["a", makeTrack("a")],
      ["b", makeTrack("b")],
    ]);
    const signals: Array<AbortSignal | undefined> = [];
    const fetchAudio = vi.fn(
      (_track: Track, signal?: AbortSignal) =>
        new Promise<ArrayBuffer>((_resolve, reject) => {
          signals.push(signal);
          signal?.addEventListener(
            "abort",
            () => reject(new DOMException("Aborted", "AbortError")),
            { once: true },
          );
        }),
    );
    const api: AudioApi = { ...makeApi(tracks), fetchAudio };
    const { engine } = makeEngine(api, new FakeAudioContext(), { crossfadeSeconds: 3 });
    engine.playQueue(["a", "b"], 0);
    await vi.waitFor(() => expect(fetchAudio).toHaveBeenCalledTimes(1));

    engine.next();
    await vi.waitFor(() => expect(fetchAudio).toHaveBeenCalledTimes(2));
    expect(signals[0]?.aborted).toBe(true);
    expect(signals[1]?.aborted).toBe(false);
  });
});

describe("local track metadata", () => {
  afterEach(() => {
    store.clear();
  });

  test("fetchTrack returns the store track without a network request", async () => {
    const seeded = makeTrack("stored");
    store.loadAll({
      artists: [],
      albums: [],
      tracks: [seeded],
      playlists: [],
      playlistItems: [],
      likes: [],
    });
    const fetchImpl = vi.fn(() => Promise.reject(new Error("network must not be used")));
    const api = new HttpAudioApi("/api/v1", fetchImpl as unknown as typeof fetch);
    await expect(api.fetchTrack("stored")).resolves.toEqual(seeded);
    expect(fetchImpl).not.toHaveBeenCalled();
  });

  test("fetchTrack falls back to GET /tracks/{id} when the store has no track", async () => {
    const remote = makeTrack("remote");
    const fetchImpl = vi.fn((_input: unknown) =>
      Promise.resolve({ ok: true, status: 200, json: () => Promise.resolve(remote) }),
    );
    const api = new HttpAudioApi("/api/v1", fetchImpl as unknown as typeof fetch);
    await expect(api.fetchTrack("remote")).resolves.toEqual(remote);
    expect(fetchImpl).toHaveBeenCalledTimes(1);
    expect(String(fetchImpl.mock.calls[0]?.[0])).toContain("/tracks/remote");
  });

  test("track promise cache stays bounded at 500 entries", async () => {
    const api = makeApi(new Map());
    api.fetchTrack = (id) => Promise.resolve(makeTrack(id));
    const { engine } = makeEngine(api);
    interface ResolveInternals {
      tracks: Map<string, Promise<Track>>;
      resolveTrack(id: string): Promise<Track>;
    }
    const inner = engine as unknown as ResolveInternals;
    for (let index = 0; index < 505; index++) {
      await inner.resolveTrack(`t${index}`);
    }
    expect(inner.tracks.size).toBe(500);
    expect(inner.tracks.has("t0")).toBe(false);
    expect(inner.tracks.has("t504")).toBe(true);
  });
});

describe("connect session controller", () => {
  class FakePlayerEngine {
    dj = stillDj;
    state: PlayerState = {
      queue: { items: [{ id: "item-a", trackId: "track-a" }], index: 0, contextLabel: null },
      trackId: "track-a",
      playing: false,
      buffering: false,
      volume: 1,
      shuffle: false,
      repeat: "off",
      eternal: { enabled: false, status: "off" },
      dj: DJ_OFF,
      error: null,
    };
    durationMs = 0;
    private readonly listeners = new Set<(state: PlayerState) => void>();
    setActive = vi.fn(() => undefined);
    pause = vi.fn(() => undefined);
    play = vi.fn(() => undefined);
    seek = vi.fn(() => undefined);
    setQueue = vi.fn(() => undefined);
    load = vi.fn((queue: PlayerState["queue"], _positionMs: number, playing: boolean) => {
      this.state = { ...this.state, queue, playing, buffering: playing };
    });
    setEternal = vi.fn(() => undefined);
    setVolume = vi.fn(() => undefined);
    setShuffle = vi.fn(() => undefined);
    setRepeat = vi.fn(() => undefined);
    destroy = vi.fn(() => undefined);

    subscribe(listener: (state: PlayerState) => void): () => void {
      this.listeners.add(listener);
      return () => {
        this.listeners.delete(listener);
      };
    }

    getState(): PlayerState {
      return this.state;
    }

    position(): { positionMs: number; durationMs: number } {
      return { positionMs: 0, durationMs: this.durationMs };
    }

    notify(): void {
      for (const listener of this.listeners) listener(this.state);
    }
  }

  class FakeTransport implements SessionTransport {
    sent: ClientFrame[] = [];
    private readonly handlers = new Map<string, Set<(frame: ServerFrame) => void>>();

    send(frame: ClientFrame): boolean {
      this.sent.push(frame);
      return true;
    }

    on<T extends ServerFrame["t"]>(
      type: T,
      handler: (frame: Extract<ServerFrame, { t: T }>) => void,
    ): () => void {
      let set = this.handlers.get(type);
      if (set === undefined) {
        set = new Set();
        this.handlers.set(type, set);
      }
      const wrapped = (frame: ServerFrame) => {
        if (frame.t === type) handler(frame as Extract<ServerFrame, { t: T }>);
      };
      set.add(wrapped);
      return () => {
        set?.delete(wrapped);
      };
    }

    emit(frame: ServerFrame): void {
      const set = this.handlers.get(frame.t);
      if (set === undefined) return;
      for (const handler of Array.from(set)) handler(frame);
    }

    getClockOffset(): number {
      return 0;
    }

    getDeviceId(): string {
      return "self-device";
    }

    wake(): void {}
  }

  function makeController(): { fake: FakePlayerEngine; transport: FakeTransport; controller: SessionController } {
    const fake = new FakePlayerEngine();
    const transport = new FakeTransport();
    const controller = new SessionController({
      engine: fake as unknown as Engine,
      transport,
    });
    controllers.push(controller);
    return { fake, transport, controller };
  }

  test("unchanged engine signature does not fan out to listeners", () => {
    const { fake, controller } = makeController();
    const seen: PlayerState[] = [];
    controller.subscribe((state) => seen.push(state));

    fake.notify();
    expect(seen.length).toBe(1);

    fake.state = { ...fake.state, eternal: { ...fake.state.eternal, beat: 7 } };
    fake.notify();
    expect(seen.length).toBe(1);

    fake.state = { ...fake.state, volume: 0.5 };
    fake.notify();
    expect(seen.length).toBe(2);
  });

  const remoteSession = {
    ...emptySession(Date.now()),
    version: 1,
    activeDeviceId: "other-device",
    playing: true,
    queue: { items: [{ id: "item-a", trackId: "track-a" }], index: 0, contextLabel: null },
  };

  function welcome(session: typeof remoteSession | (Omit<typeof remoteSession, "activeDeviceId"> & { activeDeviceId: null })): ServerFrame {
    return { t: "welcome", serverTime: Date.now(), session, devices: [], serverSeq: 0 } as ServerFrame;
  }

  test("a transfer is confirmed once the audio plays", () => {
    const { fake, transport } = makeController();
    transport.emit(welcome(remoteSession));
    transport.emit({ t: "activate", positionMs: 42_000, play: true });
    expect(fake.load).toHaveBeenCalledWith(remoteSession.queue, 42_000, true);
    fake.notify();
    expect(transport.sent).toEqual([]);

    fake.state = { ...fake.state, buffering: false };
    fake.notify();
    expect(transport.sent.map((frame) => frame.t)).toEqual(["state"]);
  });

  test("a transfer the browser blocks is reported instead of confirmed", () => {
    const { fake, transport } = makeController();
    transport.emit(welcome(remoteSession));
    transport.emit({ t: "activate", positionMs: 42_000, play: true });
    fake.state = { ...fake.state, playing: false, buffering: false, error: PLAYBACK_BLOCKED };
    fake.notify();
    expect(transport.sent).toEqual([{ t: "blocked" }]);
  });

  test("a dropped connection does not interrupt the music", () => {
    const { fake, transport } = makeController();
    transport.emit(welcome({ ...remoteSession, activeDeviceId: "self-device" }));
    fake.state = { ...fake.state, buffering: false };
    fake.notify();
    transport.sent = [];

    transport.emit(welcome({ ...remoteSession, version: 2, playing: false, activeDeviceId: null }));
    expect(transport.sent).toEqual([{ t: "command", cmd: { c: "play" } }]);
    transport.emit({ t: "activate", positionMs: 0, play: true });
    expect(fake.load).toHaveBeenCalledTimes(1);
    expect(fake.pause).not.toHaveBeenCalled();
    expect(transport.sent.at(-1)?.t).toBe("state");
  });
});
