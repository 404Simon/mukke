import { create } from "zustand";
import type { ClientMessage, ServerMessage } from "../api/types";

export type {
  EternalMode,
  OnlineDevice,
  Queue,
  QueueItem,
  QueueOp,
  RepeatMode,
  Session,
  TransportCommand,
} from "../api/types";

export type ClientFrame = ClientMessage;
export type ServerFrame = ServerMessage;

type ServerFrameType = ServerFrame["t"];

const DEVICE_ID_KEY = "mukke-device-id";
const DEVICE_NAME_KEY = "mukke-device-name";

export function uuidv7(): string {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  const time = Date.now();
  for (let i = 0; i < 6; i += 1) {
    bytes[i] = Math.floor(time / 2 ** (8 * (5 - i))) & 0xff;
  }
  bytes[6] = ((bytes[6] ?? 0) & 0x0f) | 0x70;
  bytes[8] = ((bytes[8] ?? 0) & 0x3f) | 0x80;
  const hex = [...bytes].map((byte) => byte.toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

export function getDeviceId(): string {
  const existing = localStorage.getItem(DEVICE_ID_KEY);
  if (existing !== null && existing.length > 0) return existing;
  const id = uuidv7();
  localStorage.setItem(DEVICE_ID_KEY, id);
  return id;
}

export function detectDeviceName(): string {
  const nav = typeof navigator === "undefined" ? null : navigator;
  const ua = nav?.userAgent ?? "";
  let browser = "Browser";
  if (/Edg\//.test(ua)) browser = "Edge";
  else if (/Firefox\//.test(ua)) browser = "Firefox";
  else if (/Chrome\//.test(ua)) browser = "Chrome";
  else if (/Safari\//.test(ua)) browser = "Safari";
  let os = "Unknown OS";
  if (/Windows/.test(ua)) os = "Windows";
  else if (/Android/.test(ua)) os = "Android";
  else if (/iPhone|iPad|iPod/.test(ua)) os = "iOS";
  else if (/Mac OS X|Macintosh/.test(ua)) os = "macOS";
  else if (/Linux/.test(ua)) os = "Linux";
  return `${browser} on ${os}`;
}

export function getDeviceName(): string {
  const stored = localStorage.getItem(DEVICE_NAME_KEY);
  if (stored !== null && stored.trim().length > 0) return stored.trim();
  return detectDeviceName();
}

export function setDeviceName(name: string): void {
  const trimmed = name.trim();
  if (trimmed.length === 0) localStorage.removeItem(DEVICE_NAME_KEY);
  else localStorage.setItem(DEVICE_NAME_KEY, trimmed);
}

export const useDeviceLock = create<{ blocked: boolean }>(() => ({ blocked: false }));

const handlers = new Map<string, Set<(frame: ServerFrame) => void>>();

export function on<T extends ServerFrameType>(
  type: T,
  handler: (frame: Extract<ServerFrame, { t: T }>) => void,
): () => void {
  let set = handlers.get(type);
  if (set === undefined) {
    set = new Set();
    handlers.set(type, set);
  }
  const wrapped = (frame: ServerFrame) => {
    if (frame.t === type) handler(frame as Extract<ServerFrame, { t: T }>);
  };
  set.add(wrapped);
  return () => {
    set?.delete(wrapped);
  };
}

let socket: WebSocket | null = null;
let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
let pingTimer: ReturnType<typeof setInterval> | null = null;
let pongDeadlineTimer: ReturnType<typeof setTimeout> | null = null;
let pongDeadlineId: number | null = null;
let reconnectDelay = 500;
let explicitClose = false;
let pingSequence = 0;
let clockOffset = 0;
const pingSentAt = new Map<number, number>();

export function getClockOffset(): number {
  return clockOffset;
}

export function sendFrame(frame: ClientFrame): boolean {
  if (socket === null || socket.readyState !== WebSocket.OPEN) return false;
  socket.send(JSON.stringify(frame));
  return true;
}

function webSocketUrl(): string {
  const protocol = location.protocol === "https:" ? "wss:" : "ws:";
  return `${protocol}//${location.host}/api/v1/ws`;
}

function canPlay(): boolean {
  if (typeof window === "undefined") return false;
  return "AudioContext" in window || "webkitAudioContext" in window || "HTMLAudioElement" in window;
}

function clearPongDeadline() {
  if (pongDeadlineTimer !== null) {
    clearTimeout(pongDeadlineTimer);
    pongDeadlineTimer = null;
  }
  pongDeadlineId = null;
}

function schedulePongDeadline(id: number) {
  clearPongDeadline();
  pongDeadlineId = id;
  pongDeadlineTimer = setTimeout(() => {
    pongDeadlineTimer = null;
    const timedOut = pongDeadlineId;
    pongDeadlineId = null;
    if (timedOut === null || !pingSentAt.has(timedOut)) return;
    pingSentAt.delete(timedOut);
    socket?.close();
  }, 10_000);
}

function sendPing() {
  pingSequence += 1;
  const id = pingSequence;
  if (sendFrame({ t: "ping", id })) {
    pingSentAt.set(id, Date.now());
    if (pingSentAt.size > 20) {
      const oldest = pingSentAt.keys().next().value;
      if (oldest !== undefined) pingSentAt.delete(oldest);
    }
    schedulePongDeadline(id);
  }
}

function startPing() {
  if (pingTimer !== null) clearInterval(pingTimer);
  pingTimer = setInterval(sendPing, 20_000);
}

export function wakeConnection(): void {
  if (!connectionStarted || explicitClose) return;
  if (useDeviceLock.getState().blocked) return;
  if (socket !== null && socket.readyState === WebSocket.CONNECTING) return;
  if (socket === null || socket.readyState !== WebSocket.OPEN) {
    if (reconnectTimer !== null) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    connectSocket();
    return;
  }
  const oldest = pingSentAt.values().next().value;
  if (oldest !== undefined && Date.now() - oldest > 10_000) {
    socket.close();
    return;
  }
  sendPing();
}

function handleVisibilityChange() {
  if (typeof document !== "undefined" && !document.hidden) wakeConnection();
}

function handleOnline() {
  wakeConnection();
}

function dispatch(frame: ServerFrame) {
  if (frame.t === "pong") {
    const sentAt = pingSentAt.get(frame.id);
    pingSentAt.delete(frame.id);
    if (frame.id === pongDeadlineId) clearPongDeadline();
    if (sentAt !== undefined) {
      const receivedAt = Date.now();
      const roundTrip = receivedAt - sentAt;
      clockOffset = frame.serverTime + Math.round(roundTrip / 2) - receivedAt;
    }
  }
  const set = handlers.get(frame.t);
  if (set === undefined) return;
  for (const handler of Array.from(set)) handler(frame);
}

function connectSocket() {
  if (typeof WebSocket === "undefined") return;
  if (socket !== null && (socket.readyState === WebSocket.OPEN || socket.readyState === WebSocket.CONNECTING)) {
    return;
  }
  explicitClose = false;
  const current = new WebSocket(webSocketUrl());
  socket = current;
  current.onopen = () => {
    if (socket !== current) return;
    reconnectDelay = 500;
    sendFrame({
      t: "hello",
      deviceId: getDeviceId(),
      client: "web",
      canPlay: canPlay(),
    });
    startPing();
  };
  current.onmessage = (event: MessageEvent) => {
    if (socket !== current) return;
    if (typeof event.data !== "string") return;
    try {
      const parsed: unknown = JSON.parse(event.data);
      if (typeof parsed !== "object" || parsed === null || !("t" in parsed)) return;
      const type = (parsed as { t: unknown }).t;
      if (typeof type !== "string") return;
      dispatch(parsed as ServerFrame);
    } catch {
      return;
    }
  };
  current.onclose = () => {
    if (socket !== current) return;
    socket = null;
    if (pingTimer !== null) {
      clearInterval(pingTimer);
      pingTimer = null;
    }
    clearPongDeadline();
    pingSentAt.clear();
    if (explicitClose) return;
    if (
      typeof document !== "undefined" &&
      document.hidden &&
      typeof navigator !== "undefined" &&
      !navigator.onLine
    ) {
      return;
    }
    if (reconnectTimer !== null) clearTimeout(reconnectTimer);
    const delay = reconnectDelay * (0.5 + Math.random());
    reconnectTimer = setTimeout(() => {
      reconnectTimer = null;
      connectSocket();
    }, delay);
    reconnectDelay = Math.min(reconnectDelay * 2, 15_000);
  };
  current.onerror = () => {
    current.close();
  };
}

function disconnectSocket() {
  explicitClose = true;
  if (reconnectTimer !== null) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
  if (pingTimer !== null) {
    clearInterval(pingTimer);
    pingTimer = null;
  }
  clearPongDeadline();
  pingSentAt.clear();
  if (socket !== null) {
    const current = socket;
    socket = null;
    current.close();
  }
  reconnectDelay = 500;
}

let connectionStarted = false;
let lockStop = false;
let lockBusy = false;
let lockRelease: (() => void) | null = null;
let releasedForTakeover = false;
let channel: BroadcastChannel | null = null;
let takeoverTimer: ReturnType<typeof setTimeout> | null = null;

function setBlocked(blocked: boolean) {
  useDeviceLock.setState({ blocked });
}

async function acquireLock() {
  if (lockStop || lockBusy) return;
  lockBusy = true;
  try {
    const locks = typeof navigator === "undefined" ? undefined : navigator.locks;
    if (locks === undefined) {
      setBlocked(false);
      connectSocket();
      lockBusy = false;
      return;
    }
    let acquired = false;
    await locks.request("mukke-device", { ifAvailable: true }, async (lock) => {
      if (lock === null) {
        setBlocked(true);
        return;
      }
      acquired = true;
      setBlocked(false);
      connectSocket();
      await new Promise<void>((resolve) => {
        lockRelease = resolve;
      });
      lockRelease = null;
      disconnectSocket();
    });
    lockBusy = false;
    if (acquired) {
      if (releasedForTakeover) {
        releasedForTakeover = false;
        channel?.postMessage({ type: "released" });
      }
    }
  } catch {
    lockBusy = false;
    setBlocked(true);
  }
}

export function startConnection() {
  if (connectionStarted) return;
  connectionStarted = true;
  lockStop = false;
  if (typeof document !== "undefined") {
    document.addEventListener("visibilitychange", handleVisibilityChange);
  }
  if (typeof window !== "undefined") {
    window.addEventListener("online", handleOnline);
  }
  if (typeof BroadcastChannel !== "undefined") {
    channel = new BroadcastChannel("mukke-device");
    channel.onmessage = (event: MessageEvent) => {
      const data: unknown = event.data;
      if (typeof data !== "object" || data === null || !("type" in data)) return;
      const type = (data as { type: unknown }).type;
      if (type === "takeover") {
        if (lockRelease !== null) {
          releasedForTakeover = true;
          const release = lockRelease;
          lockRelease = null;
          release();
        }
      } else if (type === "released") {
        if (useDeviceLock.getState().blocked) void acquireLock();
      }
    };
  }
  void acquireLock();
}

export function stopConnection() {
  connectionStarted = false;
  lockStop = true;
  if (typeof document !== "undefined") {
    document.removeEventListener("visibilitychange", handleVisibilityChange);
  }
  if (typeof window !== "undefined") {
    window.removeEventListener("online", handleOnline);
  }
  if (takeoverTimer !== null) {
    clearTimeout(takeoverTimer);
    takeoverTimer = null;
  }
  if (lockRelease !== null) {
    const release = lockRelease;
    lockRelease = null;
    release();
  }
  disconnectSocket();
  channel?.close();
  channel = null;
  setBlocked(false);
}

export function takeOverDevice() {
  channel?.postMessage({ type: "takeover" });
  if (takeoverTimer !== null) clearTimeout(takeoverTimer);
  let attempts = 0;
  const retry = () => {
    takeoverTimer = null;
    if (!connectionStarted || !useDeviceLock.getState().blocked) return;
    if (attempts >= 20) return;
    attempts += 1;
    void acquireLock();
    takeoverTimer = setTimeout(retry, 50);
  };
  takeoverTimer = setTimeout(retry, 50);
}
