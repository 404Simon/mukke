import { afterEach, describe, expect, test } from "vitest";
import type {
  QueueOp,
  ServerMessage,
  Session,
} from "../../api/types";
import type { ClientFrame, ServerFrame } from "../../data/ws";
import {
  SessionController,
  type SessionTransport,
} from "./session-controller";
import { applyQueueOp, emptySession, extrapolatePosition } from "./session-model";

type ServerFrameType = ServerFrame["t"];

class FakeTransport implements SessionTransport {
  sent: ClientFrame[] = [];
  offset = 0;
  deviceId = "self-device";
  open = true;
  wakes = 0;
  private handlers = new Map<string, Set<(frame: ServerFrame) => void>>();

  send(frame: ClientFrame): boolean {
    if (!this.open) return false;
    this.sent.push(frame);
    return true;
  }

  on<T extends ServerFrameType>(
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

  emit(frame: ServerMessage): void {
    const set = this.handlers.get(frame.t);
    if (set === undefined) return;
    for (const handler of Array.from(set)) handler(frame);
  }

  getClockOffset(): number {
    return this.offset;
  }

  getDeviceId(): string {
    return this.deviceId;
  }

  wake(): void {
    this.wakes += 1;
  }
}

function session(overrides: Partial<Session> = {}): Session {
  return {
    ...emptySession(10_000),
    version: 4,
    queue: {
      items: [
        { id: "item-a", trackId: "track-a" },
        { id: "item-b", trackId: "track-b" },
      ],
      index: 0,
      contextLabel: "Album",
    },
    ...overrides,
  };
}

const controllers: SessionController[] = [];

function makeController(transport: FakeTransport): SessionController {
  const controller = new SessionController({ transport });
  controllers.push(controller);
  return controller;
}

afterEach(() => {
  for (const controller of controllers.splice(0)) controller.dispose();
});

describe("position extrapolation", () => {
  test("returns the stored position while paused", () => {
    const paused = session({ playing: false, positionMs: 12_000, positionAt: 5_000 });
    expect(extrapolatePosition(paused, 99_000, 2_000)).toBe(12_000);
  });

  test("adds elapsed server time with the clock offset while playing", () => {
    const playing = session({ playing: true, positionMs: 1_000, positionAt: 10_000 });
    expect(extrapolatePosition(playing, 12_500, 500)).toBe(4_000);
    expect(extrapolatePosition(playing, 12_500, -1_500)).toBe(2_000);
  });

  test("never extrapolates into the past", () => {
    const playing = session({ playing: true, positionMs: 3_000, positionAt: 20_000 });
    expect(extrapolatePosition(playing, 15_000, 0)).toBe(3_000);
  });

  test("controller position uses the session, the clock and the offset", () => {
    const transport = new FakeTransport();
    transport.offset = 500;
    const controller = makeController(transport);
    transport.emit({
      t: "welcome",
      serverTime: Date.now(),
      session: session({ playing: true, positionMs: 2_000, positionAt: 10_000 }),
      devices: [],
      serverSeq: 0,
    });
    const now = Date.now();
    const expected = 2_000 + Math.max(0, now + 500 - 10_000);
    const measured = controller.position().positionMs;
    expect(Math.abs(measured - expected)).toBeLessThan(50);
  });
});

describe("conflicts", () => {
  test("a rejected queue edit is sent again on top of the server session", () => {
    const transport = new FakeTransport();
    const controller = makeController(transport);
    transport.emit({
      t: "welcome",
      serverTime: Date.now(),
      session: session({ activeDeviceId: null }),
      devices: [],
      serverSeq: 0,
    });
    controller.enqueue(["track-c"], "last");
    transport.emit({ t: "conflict", session: session({ version: 12, activeDeviceId: null }) });
    expect(transport.sent.at(-1)).toEqual({
      t: "queue",
      baseVersion: 12,
      op: { op: "enqueue", trackIds: ["track-c"], mode: "last" },
    });
    expect(controller.getState().queue.items).toHaveLength(3);
  });

  test("a queue edit rejected twice rolls back to the server session", () => {
    const transport = new FakeTransport();
    const controller = makeController(transport);
    const serverSession = session({ playing: false, activeDeviceId: null });
    transport.emit({
      t: "welcome",
      serverTime: Date.now(),
      session: serverSession,
      devices: [],
      serverSeq: 0,
    });
    expect(controller.getState().queue.items.map((item) => item.trackId)).toEqual([
      "track-a",
      "track-b",
    ]);

    controller.playQueue(["track-c", "track-d"], 1, "Playlist");
    const frame = transport.sent.find((item) => item.t === "queue");
    expect(frame).toMatchObject({
      t: "queue",
      baseVersion: 4,
      op: {
        op: "playQueue",
        trackIds: ["track-c", "track-d"],
        index: 1,
        contextLabel: "Playlist",
      },
    });
    expect(transport.sent.some((item) => item.t === "command")).toBe(true);
    expect(controller.getState().queue.items.map((item) => item.trackId)).toEqual([
      "track-c",
      "track-d",
    ]);
    expect(controller.getState().trackId).toBe("track-d");

    transport.emit({ t: "conflict", session: serverSession });
    transport.emit({ t: "conflict", session: serverSession });
    const state = controller.getState();
    expect(state.queue.items.map((item) => item.trackId)).toEqual(["track-a", "track-b"]);
    expect(state.trackId).toBe("track-a");
    expect(state.playing).toBe(false);
  });

  test("queue operations match the server semantics for index and context", () => {
    const base = session().queue;
    const op: QueueOp = { op: "moveQueueItem", itemId: "item-a", toIndex: 1 };
    const moved = applyQueueOp(base, op);
    expect(moved.items.map((item) => item.id)).toEqual(["item-b", "item-a"]);
    expect(moved.items[moved.index]?.id).toBe("item-a");
    const enqueued = applyQueueOp(moved, {
      op: "enqueue",
      trackIds: ["track-c"],
      mode: "next",
    });
    expect(enqueued.items.map((item) => item.trackId)).toEqual([
      "track-b",
      "track-a",
      "track-c",
    ]);
    const removed = applyQueueOp(enqueued, {
      op: "removeFromQueue",
      itemIds: [enqueued.items[enqueued.index]?.id ?? ""],
    });
    expect(removed.items.map((item) => item.trackId)).toEqual(["track-b", "track-c"]);
  });
});

describe("mode changes", () => {
  test("an echo of an older setMode with a higher version does not undo a newer click", () => {
    const transport = new FakeTransport();
    const controller = makeController(transport);
    transport.emit({
      t: "welcome",
      serverTime: Date.now(),
      session: session({ repeat: "off", activeDeviceId: null }),
      devices: [],
      serverSeq: 0,
    });
    controller.setRepeat("all");
    controller.setRepeat("one");
    transport.emit({ t: "session", session: session({ version: 9, repeat: "all", activeDeviceId: null }) });
    expect(controller.getState().repeat).toBe("one");
    transport.emit({ t: "session", session: session({ version: 10, repeat: "one", activeDeviceId: null }) });
    transport.emit({ t: "session", session: session({ version: 11, repeat: "off", activeDeviceId: null }) });
    expect(controller.getState().repeat).toBe("off");
  });

  test("a click before the socket opens is kept and sent on welcome", () => {
    const transport = new FakeTransport();
    transport.open = false;
    const controller = makeController(transport);
    controller.setRepeat("all");
    controller.setRepeat("one");
    expect(controller.getState().repeat).toBe("one");
    transport.open = true;
    transport.emit({
      t: "welcome",
      serverTime: Date.now(),
      session: session({ repeat: "off", activeDeviceId: null }),
      devices: [],
      serverSeq: 0,
    });
    expect(controller.getState().repeat).toBe("one");
    expect(transport.sent).toContainEqual({ t: "setMode", repeat: "one" });
  });
});

describe("eternal jumps", () => {
  test("a jump on another device reaches the player state", () => {
    const transport = new FakeTransport();
    const controller = makeController(transport);
    const jump = { from: 40, to: 8 };
    transport.emit({
      t: "welcome",
      serverTime: Date.now(),
      session: session({ activeDeviceId: "phone", playing: true, eternal: { enabled: true } }),
      devices: [],
      serverSeq: 0,
    });
    expect(controller.getState().eternal.lastJump).toBeUndefined();
    transport.emit({
      t: "session",
      session: session({ version: 5, activeDeviceId: "phone", playing: true, eternal: { enabled: true, jump } }),
    });
    expect(controller.getState().eternal.lastJump).toEqual(jump);
  });
});

describe("auto DJ on another device", () => {
  function remote(): { transport: FakeTransport; controller: SessionController } {
    const transport = new FakeTransport();
    const controller = makeController(transport);
    transport.emit({
      t: "welcome",
      serverTime: Date.now(),
      session: session({ activeDeviceId: "phone", playing: true, eternal: { enabled: true } }),
      devices: [],
      serverSeq: 0,
    });
    return { transport, controller };
  }

  test("switching it on turns eternal mode off right away", () => {
    const { transport, controller } = remote();
    controller.dj.setEnabled(true);
    expect(transport.sent).toContainEqual({ t: "setMode", autoDj: true, eternal: { enabled: false } });
    expect(controller.getState().dj.enabled).toBe(true);
    expect(controller.getState().eternal.enabled).toBe(false);
    controller.setEternal(true);
    expect(controller.getState().dj.enabled).toBe(false);
  });

  test("mixing now is sent to the device that plays", () => {
    const { transport, controller } = remote();
    controller.dj.mixNow();
    expect(transport.sent).toContainEqual({ t: "command", cmd: { c: "mixNow" } });
  });
});

describe("closed socket", () => {
  test("a queue action wakes the socket and replays on welcome with the new base", () => {
    const transport = new FakeTransport();
    transport.open = false;
    const controller = makeController(transport);
    controller.enqueue(["track-c"], "last");
    expect(transport.wakes).toBe(1);
    expect(transport.sent).toEqual([]);
    transport.open = true;
    transport.emit({
      t: "welcome",
      serverTime: Date.now(),
      session: session({ version: 7, activeDeviceId: null }),
      devices: [],
      serverSeq: 0,
    });
    expect(transport.sent).toContainEqual({
      t: "queue",
      baseVersion: 7,
      op: { op: "enqueue", trackIds: ["track-c"], mode: "last" },
    });
    expect(controller.getState().queue.items.map((item) => item.trackId)).toEqual([
      "track-a",
      "track-b",
      "track-c",
    ]);
  });
});
