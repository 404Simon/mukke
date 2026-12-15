import { beforeEach, describe, expect, test, vi } from "vitest";
import type { MeResponse } from "../api/types";
import type { StoreData } from "./store";

const mocks = vi.hoisted(() => ({
  get: vi.fn(),
  post: vi.fn(),
  loadSnapshotMeta: vi.fn(),
  bindUser: vi.fn(),
  resetForUser: vi.fn(),
  loadSnapshotChunks: vi.fn(),
  startConnection: vi.fn(),
  stopConnection: vi.fn(),
  startSync: vi.fn(),
  cancel: vi.fn(),
}));

vi.mock("../api/client", () => ({
  api: { GET: mocks.get, POST: mocks.post },
  onUnauthorized: vi.fn(),
  unwrap: vi.fn(),
}));

vi.mock("./persist", () => ({
  loadSnapshotMeta: mocks.loadSnapshotMeta,
  bindUser: mocks.bindUser,
  resetForUser: mocks.resetForUser,
  loadSnapshotChunks: mocks.loadSnapshotChunks,
}));

vi.mock("./ws", () => ({
  getDeviceName: () => "Test",
  on: vi.fn(() => () => undefined),
  startConnection: mocks.startConnection,
  stopConnection: mocks.stopConnection,
}));

vi.mock("./sync", () => ({
  startSync: mocks.startSync,
  syncController: { cancel: mocks.cancel, since: 0 },
}));

import { bootSession, logout, useSession } from "./session";

const me: MeResponse = {
  user: { id: "u1", role: "user", username: "simon" },
  device: {
    client: "web",
    createdAt: 1,
    current: true,
    id: "d1",
    lastSeenAt: 1,
    name: "Test",
  },
};

function okResponse(data: MeResponse) {
  return { response: { ok: true, status: 200 }, data };
}

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  useSession.setState({ status: "loading", user: null, device: null, dataReady: false });
  mocks.loadSnapshotMeta.mockResolvedValue({ userId: null, since: 0 });
  mocks.bindUser.mockResolvedValue(undefined);
  mocks.resetForUser.mockResolvedValue(undefined);
  mocks.loadSnapshotChunks.mockImplementation(async (onBatch: (batch: Partial<StoreData>) => void) => {
    onBatch({});
  });
  mocks.startSync.mockResolvedValue(undefined);
});

describe("cached session boot", () => {
  test("resolves without awaiting fetch and sets authenticated from the cache", async () => {
    localStorage.setItem("mukke-me", JSON.stringify(me));
    mocks.get.mockImplementation(() => new Promise(() => undefined));
    await bootSession();
    expect(useSession.getState().status).toBe("authenticated");
    expect(useSession.getState().user?.id).toBe("u1");
    expect(mocks.get).toHaveBeenCalled();
  });

  test("a background 401 clears the cache and sets anonymous", async () => {
    localStorage.setItem("mukke-me", JSON.stringify(me));
    mocks.get.mockResolvedValue({ response: { ok: false, status: 401 }, data: undefined });
    await bootSession();
    await vi.waitFor(() => {
      expect(useSession.getState().status).toBe("anonymous");
    });
    expect(localStorage.getItem("mukke-me")).toBeNull();
  });

  test("a background network error keeps the cached session", async () => {
    localStorage.setItem("mukke-me", JSON.stringify(me));
    mocks.get.mockRejectedValue(new Error("offline"));
    await bootSession();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(useSession.getState().status).toBe("authenticated");
    expect(localStorage.getItem("mukke-me")).not.toBeNull();
  });

  test("without a cache it fetches and stores the response", async () => {
    mocks.get.mockResolvedValue(okResponse(me));
    await bootSession();
    expect(useSession.getState().status).toBe("authenticated");
    expect(JSON.parse(localStorage.getItem("mukke-me") ?? "null")).toEqual(me);
    const init = mocks.get.mock.calls[0]?.[1] as { signal?: AbortSignal } | undefined;
    expect(init?.signal).toBeDefined();
  });

  test("logout clears the cache", async () => {
    localStorage.setItem("mukke-me", JSON.stringify(me));
    mocks.post.mockResolvedValue({ response: { ok: true, status: 204 }, data: undefined });
    useSession.setState({ status: "authenticated", user: me.user, device: me.device, dataReady: true });
    await logout();
    expect(localStorage.getItem("mukke-me")).toBeNull();
    expect(useSession.getState().status).toBe("anonymous");
  });
});
