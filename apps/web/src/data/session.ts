import { create } from "zustand";
import { api, onUnauthorized, unwrap } from "../api/client";
import type { Device, MeResponse, User } from "../api/types";
import * as persist from "./persist";
import { store } from "./store";
import { startSync, syncController } from "./sync";
import { getDeviceName, on, startConnection, stopConnection } from "./ws";

export type SessionStatus = "loading" | "authenticated" | "anonymous";

export interface SessionState {
  status: SessionStatus;
  user: User | null;
  device: Device | null;
  dataReady: boolean;
}

export const useSession = create<SessionState>(() => ({
  status: "loading",
  user: null,
  device: null,
  dataReady: false,
}));

const ME_CACHE_KEY = "mukke-me";

function readCachedMe(): MeResponse | null {
  try {
    const raw = localStorage.getItem(ME_CACHE_KEY);
    if (raw === null) return null;
    const parsed: unknown = JSON.parse(raw);
    if (
      typeof parsed === "object" &&
      parsed !== null &&
      "user" in parsed &&
      "device" in parsed
    ) {
      return parsed as MeResponse;
    }
    localStorage.removeItem(ME_CACHE_KEY);
    return null;
  } catch {
    return null;
  }
}

function cacheMe(me: MeResponse) {
  try {
    localStorage.setItem(ME_CACHE_KEY, JSON.stringify(me));
  } catch {
    // Cache is best-effort.
  }
}

function clearCachedMe() {
  try {
    localStorage.removeItem(ME_CACHE_KEY);
  } catch {
    // Cache is best-effort.
  }
}

let hydrateGeneration = 0;

async function hydrateUser(userId: string): Promise<void> {
  const generation = ++hydrateGeneration;
  useSession.setState({ dataReady: false });
  const cancelled = () =>
    generation !== hydrateGeneration || useSession.getState().status !== "authenticated";
  let meta: Awaited<ReturnType<typeof persist.loadSnapshotMeta>> | null = null;
  try {
    meta = await persist.loadSnapshotMeta();
  } catch {
    meta = null;
  }
  if (cancelled()) return;
  let since = 0;
  try {
    if (meta !== null && meta.userId === userId) {
      since = meta.since;
      store.clear();
      await persist.loadSnapshotChunks((batch) => store.loadChunk(batch), cancelled);
    } else {
      if (meta !== null && meta.userId === null) {
        await persist.bindUser(userId);
      } else {
        await persist.resetForUser(userId);
      }
      if (cancelled()) return;
      store.clear();
    }
  } catch {
    store.clear();
    since = 0;
  }
  if (cancelled()) return;
  void import("./search").then(({ initSearch }) => {
    if (!cancelled()) initSearch();
  });
  useSession.setState({ dataReady: true });
  void startSync(since, since === 0 && store.trackCount() === 0);
}

function applyAuthenticated(me: MeResponse) {
  useSession.setState({
    status: "authenticated",
    user: me.user,
    device: me.device,
    dataReady: false,
  });
  startConnection();
  void hydrateUser(me.user.id);
}

async function revalidateCachedSession(): Promise<void> {
  try {
    const result = await api.GET("/api/v1/auth/me");
    if (result.response.ok && result.data !== undefined) {
      cacheMe(result.data);
      const state = useSession.getState();
      if (state.status !== "authenticated") return;
      if (state.user?.id === result.data.user.id) {
        useSession.setState({ user: result.data.user, device: result.data.device });
      } else {
        applyAuthenticated(result.data);
      }
      return;
    }
    if (result.response.status === 401) {
      clearCachedMe();
      if (useSession.getState().status === "authenticated") clearSession();
    }
  } catch {
    // Network error: keep the cached session.
  }
}

export async function bootSession(): Promise<void> {
  const cached = readCachedMe();
  if (cached !== null) {
    applyAuthenticated(cached);
    void revalidateCachedSession();
    return;
  }
  let me: MeResponse | null = null;
  try {
    const result = await api.GET("/api/v1/auth/me", { signal: AbortSignal.timeout(5000) });
    if (result.response.ok && result.data !== undefined) me = result.data;
  } catch {
    me = null;
  }
  if (me === null) {
    useSession.setState({ status: "anonymous", user: null, device: null, dataReady: false });
    return;
  }
  cacheMe(me);
  applyAuthenticated(me);
}

export async function login(username: string, password: string): Promise<MeResponse> {
  let result: Awaited<ReturnType<typeof unwrap<MeResponse>>>;
  try {
    result = await unwrap(
      api.POST("/api/v1/auth/login", {
        body: {
          username,
          password,
          deviceName: getDeviceName(),
          client: "web",
        },
      }),
    );
  } catch (error) {
    clearCachedMe();
    throw error;
  }
  const me: MeResponse = { user: result.user, device: result.device };
  cacheMe(me);
  applyAuthenticated(me);
  return me;
}

export async function guestLogin(pin: string): Promise<MeResponse> {
  let result: Awaited<ReturnType<typeof unwrap<MeResponse>>>;
  try {
    result = await unwrap(
      api.POST("/api/v1/auth/guest", {
        body: {
          pin,
          deviceName: getDeviceName(),
          client: "web",
        },
      }),
    );
  } catch (error) {
    clearCachedMe();
    throw error;
  }
  const me: MeResponse = { user: result.user, device: result.device };
  cacheMe(me);
  applyAuthenticated(me);
  return me;
}

function clearSession() {
  clearCachedMe();
  hydrateGeneration += 1;
  stopConnection();
  syncController.cancel();
  store.clear();
  useSession.setState({ status: "anonymous", user: null, device: null, dataReady: false });
}

export async function logout(): Promise<void> {
  try {
    await api.POST("/api/v1/auth/logout");
  } catch {
    // The device may already be gone.
  }
  clearSession();
}

function handleUnauthorized() {
  if (useSession.getState().status === "anonymous") return;
  clearSession();
}

onUnauthorized(handleUnauthorized);
on("logout", () => {
  handleUnauthorized();
});
