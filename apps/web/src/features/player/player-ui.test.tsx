import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const fake = vi.hoisted(() => {
  type Listener = (state: unknown) => void;
  const listeners = new Set<Listener>();
  const state = {
    queue: { items: [{ id: "q1", trackId: "t1" }], index: 0, contextLabel: null },
    trackId: "t1" as string | null,
    playing: false,
    buffering: false,
    volume: 0.5,
    shuffle: false,
    repeat: "off" as const,
    eternal: { enabled: false, status: "off" as const },
    dj: { enabled: false, status: "off" as const, held: false },
    error: null,
  };
  const calls = { next: 0, previous: 0, toggle: 0, seek: [] as number[], push: [] as string[] };
  const player = {
    getState: () => state,
    subscribe: (listener: Listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    position: () => ({ positionMs: 30_000, durationMs: 180_000 }),
    next: () => {
      calls.next += 1;
    },
    previous: () => {
      calls.previous += 1;
    },
    toggle: () => {
      calls.toggle += 1;
    },
    seek: (ms: number) => {
      calls.seek.push(ms);
    },
    playQueue: () => undefined,
    enqueue: () => undefined,
    removeFromQueue: () => undefined,
    moveQueueItem: () => undefined,
    jump: () => undefined,
    play: () => undefined,
    pause: () => undefined,
    setVolume: () => undefined,
    setShuffle: () => undefined,
    setRepeat: () => undefined,
    setEternal: () => undefined,
    setReplayGain: () => undefined,
    setCrossfade: () => undefined,
    setEternalOptions: () => undefined,
  };
  const notify = () => {
    for (const listener of listeners) listener(state);
  };
  return { state, player, calls, notify };
});

vi.mock("../../audio", () => ({ player: fake.player }));

vi.mock("../../api/client", () => ({
  api: {
    GET: () =>
      Promise.resolve({
        response: { status: 200, ok: true },
        data: {
          synced: true,
          source: "lrclib",
          lines: [
            { timeMs: 0, text: "one" },
            { timeMs: 5000, text: "two" },
            { timeMs: 9000, text: "three" },
          ],
        },
      }),
  },
}));

vi.mock("../../data/store", () => ({
  useTrack: () => ({
    id: "t1",
    title: "Night",
    artistIds: [] as string[],
    artworkId: null,
    durationMs: 180_000,
    albumId: "a1",
  }),
  useArtist: () => ({ name: "Artist" }),
  useAlbum: () => undefined,
  useIsLiked: () => false,
}));

vi.mock("../../data/session", () => ({
  useSession: (
    select: (state: { user: { id: string; role: string } }) => unknown,
  ) => select({ user: { id: "u1", role: "user" } }),
}));

vi.mock("../playlists", () => ({
  setLike: () => Promise.resolve(),
  AddToPlaylistMenuItems: () => null,
}));

vi.mock("../connect/DevicePicker", () => ({ default: () => null }));

vi.mock("../library/similar", () => ({
  useSimilarityStatus: () => undefined,
  useSimilarityAvailable: () => false,
}));

vi.mock("./waveform", () => ({ useWaveform: () => null, waveformMask: () => "none" }));

vi.mock("../../shell/registry", () => ({
  activateScope: () => () => undefined,
}));

vi.mock("@tanstack/react-router", () => ({
  Link: () => null,
  useRouter: () => ({
    state: { location: { pathname: "/" } },
    navigate: ({ mask }: { mask: { to: string } }) => {
      fake.calls.push.push(mask.to);
      return Promise.resolve();
    },
    history: {
      canGoBack: () => true,
      back: () => undefined,
      forward: () => undefined,
    },
  }),
  useRouterState: (options: {
    select: (state: { location: { pathname: string; state: object } }) => unknown;
  }) => options.select({ location: { pathname: "/", state: {} } }),
}));

const rafQueue = new Map<number, FrameRequestCallback>();
let rafNextId = 1;
const rafSpy = vi.fn((callback: FrameRequestCallback) => {
  const id = rafNextId;
  rafNextId += 1;
  rafQueue.set(id, callback);
  return id;
});

class FakeResizeObserver {
  static instances: FakeResizeObserver[] = [];

  constructor(private readonly callback: ResizeObserverCallback) {
    FakeResizeObserver.instances.push(this);
  }

  observe(): void {
    return undefined;
  }

  unobserve(): void {
    return undefined;
  }

  disconnect(): void {
    return undefined;
  }

  trigger(width: number): void {
    this.callback(
      [{ contentRect: { width } }] as unknown as ResizeObserverEntry[],
      this as unknown as ResizeObserver,
    );
  }
}

let container: HTMLDivElement | null = null;
let root: Root | null = null;

function render(element: React.ReactNode): HTMLDivElement {
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  act(() => {
    root?.render(element);
  });
  return container;
}

function flushFrames(): void {
  act(() => {
    const callbacks = [...rafQueue.values()];
    rafQueue.clear();
    for (const callback of callbacks) callback(0);
  });
}

function setPlaying(playing: boolean): void {
  act(() => {
    fake.state.playing = playing;
    fake.notify();
  });
}

function dispatchPointer(
  element: Element,
  type: "pointerdown" | "pointermove" | "pointerup",
  clientX: number,
  clientY: number,
): void {
  const event = new MouseEvent(type, { bubbles: true, cancelable: true, clientX, clientY });
  Object.defineProperty(event, "pointerId", { value: 1 });
  act(() => {
    element.dispatchEvent(event);
  });
}

function dispatchClick(element: Element): void {
  act(() => {
    element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  });
}

beforeEach(() => {
  vi.stubGlobal("requestAnimationFrame", rafSpy);
  vi.stubGlobal("cancelAnimationFrame", (id: number) => {
    rafQueue.delete(id);
  });
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  Element.prototype.setPointerCapture = () => undefined;
  Element.prototype.hasPointerCapture = () => false;
  Element.prototype.releasePointerCapture = () => undefined;
  rafSpy.mockClear();
  rafQueue.clear();
  FakeResizeObserver.instances = [];
  fake.state.playing = false;
  fake.state.buffering = false;
  fake.state.trackId = "t1";
  fake.calls.next = 0;
  fake.calls.previous = 0;
  fake.calls.toggle = 0;
  fake.calls.seek = [];
  fake.calls.push = [];
});

afterEach(() => {
  act(() => {
    root?.unmount();
  });
  container?.remove();
  root = null;
  container = null;
  vi.unstubAllGlobals();
});

describe("paused rAF loops", () => {
  test("SeekBar paints once and schedules no rAF while paused, loops while playing", async () => {
    const { SeekBar } = await import("./SeekBar");
    const view = render(<SeekBar variant="inline" track={undefined} />);
    expect(view.querySelector('[data-testid="player-seek"]')).not.toBeNull();
    flushFrames();
    expect(rafSpy).not.toHaveBeenCalled();
    setPlaying(true);
    expect(rafSpy).toHaveBeenCalled();
    const callsWhilePlaying = rafSpy.mock.calls.length;
    flushFrames();
    expect(rafSpy.mock.calls.length).toBeGreaterThan(callsWhilePlaying);
    rafQueue.clear();
    setPlaying(false);
    const callsWhenPaused = rafSpy.mock.calls.length;
    flushFrames();
    expect(rafSpy.mock.calls.length).toBe(callsWhenPaused);
  });

  test("LyricsPanel schedules no rAF while paused", async () => {
    const { LyricsPanel } = await import("./LyricsPanel");
    const view = render(<LyricsPanel />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    flushFrames();
    expect(view.querySelector('[data-testid="lyrics-panel"]')).not.toBeNull();
    expect(view.querySelectorAll('[data-testid="lyric-line"]').length).toBe(3);
    expect(rafSpy).not.toHaveBeenCalled();
    setPlaying(true);
    expect(rafSpy).toHaveBeenCalled();
  });

  test("ProgressLine schedules no rAF while paused", async () => {
    const { ProgressLine } = await import("./ProgressLine");
    const view = render(<ProgressLine fallbackDurationMs={180_000} />);
    expect(view.querySelector('[data-testid="player-progress-line"]')).not.toBeNull();
    flushFrames();
    expect(rafSpy).not.toHaveBeenCalled();
    setPlaying(true);
    expect(rafSpy).toHaveBeenCalled();
  });
});

describe("compact player bar", () => {
  test("tap opens now playing, swipe left plays next, swipe up opens, button tap toggles only", async () => {
    const { default: PlayerBar } = await import("./PlayerBar");
    const { default: PlayerHost } = await import("./PlayerHost");
    const view = render(
      <>
        <PlayerHost />
        <PlayerBar />
      </>,
    );
    act(() => {
      for (const observer of FakeResizeObserver.instances) observer.trigger(400);
    });
    flushFrames();
    const bar = view.querySelector<HTMLElement>('[data-testid="player-bar-component"]');
    expect(bar?.dataset.compact).toBe("true");
    expect(view.querySelector('[data-testid="player-progress-line"]')).not.toBeNull();
    if (bar === null || bar === undefined) return;
    const content = bar.children[0] as HTMLElement;
    content.animate = vi.fn(() => ({ finished: Promise.resolve() }) as unknown as Animation);

    dispatchPointer(bar, "pointerdown", 200, 30);
    dispatchPointer(bar, "pointermove", 120, 30);
    expect(content.style.transform).toContain("translateX(-80px)");
    dispatchPointer(bar, "pointerup", 120, 30);
    await vi.waitFor(() => expect(fake.calls.next).toBe(1));
    expect(content.style.transform).toBe("");
    dispatchClick(bar);
    expect(fake.calls.push).toEqual([]);

    dispatchPointer(bar, "pointerdown", 200, 60);
    dispatchPointer(bar, "pointerup", 200, 60);
    dispatchClick(bar);
    expect(fake.calls.push).toEqual(["/now-playing"]);

    dispatchPointer(bar, "pointerdown", 200, 60);
    dispatchPointer(bar, "pointermove", 200, 0);
    dispatchPointer(bar, "pointerup", 200, 0);
    dispatchClick(bar);
    expect(fake.calls.push).toEqual(["/now-playing", "/now-playing"]);

    const toggle = view.querySelector<HTMLElement>('[data-testid="player-toggle"]');
    if (toggle === null) return;
    dispatchPointer(toggle, "pointerdown", 300, 30);
    dispatchPointer(toggle, "pointerup", 300, 30);
    dispatchClick(toggle);
    expect(fake.calls.toggle).toBe(1);
    expect(fake.calls.push).toEqual(["/now-playing", "/now-playing"]);
  });
});
