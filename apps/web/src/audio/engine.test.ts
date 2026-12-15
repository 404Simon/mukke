import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { HttpAudioApi, type AudioApi } from "./api";
import { store } from "../data/store";
import { Engine, type EngineOptions } from "./engine";
import type { AlbumDetail, Track } from "./types";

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

class FakeAudioContext {
  state: AudioContextState = "running";
  currentTime = 0;
  destination = {};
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

  createBufferSource(): unknown {
    return {
      buffer: null,
      onended: null,
      connect: (node: unknown) => node,
      disconnect: () => undefined,
      start: () => undefined,
      stop: () => undefined,
    };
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
    fetchEternal: () => Promise.resolve(null),
    putEternal: () => Promise.resolve(),
    reportPlay: () => Promise.resolve(),
    fetchMe: () => Promise.resolve(null),
  };
}

const engines: Engine[] = [];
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
