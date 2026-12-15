import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { startConnection, stopConnection } from "./ws";

class FakeWebSocket {
  static CONNECTING = 0;
  static OPEN = 1;
  static CLOSING = 2;
  static CLOSED = 3;
  static instances: FakeWebSocket[] = [];

  readyState = FakeWebSocket.CONNECTING;
  sent: string[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;

  constructor(readonly url: string) {
    FakeWebSocket.instances.push(this);
  }

  send(data: string) {
    this.sent.push(data);
  }

  close() {
    if (this.readyState === FakeWebSocket.CLOSED) return;
    this.readyState = FakeWebSocket.CLOSED;
    this.onclose?.();
  }

  open() {
    this.readyState = FakeWebSocket.OPEN;
    this.onopen?.();
  }

  frames(): { t: string }[] {
    return this.sent.map((data) => JSON.parse(data) as { t: string });
  }
}

function setHiddenAndOnline(hidden: boolean, onLine: boolean) {
  Object.defineProperty(document, "hidden", { value: hidden, configurable: true });
  Object.defineProperty(navigator, "onLine", { value: onLine, configurable: true });
}

beforeEach(() => {
  vi.useFakeTimers();
  FakeWebSocket.instances = [];
  vi.stubGlobal("WebSocket", FakeWebSocket);
  localStorage.clear();
});

afterEach(() => {
  stopConnection();
  setHiddenAndOnline(false, true);
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("websocket lifecycle", () => {
  test("reconnects after a missed pong", () => {
    startConnection();
    expect(FakeWebSocket.instances).toHaveLength(1);
    const first = FakeWebSocket.instances[0];
    first?.open();
    vi.advanceTimersByTime(20_000);
    expect(first?.frames().filter((frame) => frame.t === "ping")).toHaveLength(1);
    vi.advanceTimersByTime(10_000);
    expect(first?.readyState).toBe(FakeWebSocket.CLOSED);
    vi.advanceTimersByTime(15_000);
    expect(FakeWebSocket.instances.length).toBeGreaterThanOrEqual(2);
  });

  test("does not reconnect while hidden and offline, then reconnects on online", () => {
    startConnection();
    const first = FakeWebSocket.instances[0];
    first?.open();
    setHiddenAndOnline(true, false);
    first?.close();
    vi.advanceTimersByTime(60_000);
    expect(FakeWebSocket.instances).toHaveLength(1);
    setHiddenAndOnline(false, true);
    window.dispatchEvent(new Event("online"));
    expect(FakeWebSocket.instances).toHaveLength(2);
  });

  test("pings at once when the tab becomes visible", () => {
    startConnection();
    const first = FakeWebSocket.instances[0];
    first?.open();
    document.dispatchEvent(new Event("visibilitychange"));
    expect(first?.frames().filter((frame) => frame.t === "ping")).toHaveLength(1);
  });
});
