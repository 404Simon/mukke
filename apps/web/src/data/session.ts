import { create } from "zustand";
import { api, onUnauthorized, unwrap } from "../api/client";
import type { Device, MeResponse, User } from "../api/types";
import * as persist from "./persist";
import { initSearch } from "./search";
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

let hydrateGeneration = 0;

async function hydrateUser(userId: string): Promise<void> {
  const generation = ++hydrateGeneration;
  useSession.setState({ dataReady: false });
  let snapshot: Awaited<ReturnType<typeof persist.loadSnapshot>> | null = null;
  try {
    snapshot = await persist.loadSnapshot();
  } catch {
    snapshot = null;
  }
  if (generation !== hydrateGeneration || useSession.getState().status !== "authenticated") {
    return;
  }
  let since = 0;
  try {
    if (snapshot !== null && snapshot.userId === userId) {
      store.loadAll(snapshot.data);
      since = snapshot.since;
    } else {
      if (snapshot !== null && snapshot.userId === null) {
        await persist.bindUser(userId);
      } else {
        await persist.resetForUser(userId);
      }
      if (generation !== hydrateGeneration || useSession.getState().status !== "authenticated") {
        return;
      }
      store.clear();
    }
  } catch {
    store.clear();
  }
  initSearch();
  if (generation !== hydrateGeneration || useSession.getState().status !== "authenticated") {
    return;
  }
  useSession.setState({ dataReady: true });
  void startSync(since, since === 0 && store.trackCount() === 0);
}

export async function bootSession(): Promise<void> {
  let me: MeResponse | null = null;
  try {
    const result = await api.GET("/api/v1/auth/me");
    if (result.response.ok && result.data !== undefined) me = result.data;
  } catch {
    me = null;
  }
  if (me === null) {
    useSession.setState({ status: "anonymous", user: null, device: null, dataReady: false });
    return;
  }
  useSession.setState({
    status: "authenticated",
    user: me.user,
    device: me.device,
    dataReady: false,
  });
  startConnection();
  void hydrateUser(me.user.id);
}

export async function login(username: string, password: string): Promise<MeResponse> {
  const result = await unwrap(
    api.POST("/api/v1/auth/login", {
      body: {
        username,
        password,
        deviceName: getDeviceName(),
        client: "web",
      },
    }),
  );
  const me: MeResponse = { user: result.user, device: result.device };
  useSession.setState({ status: "authenticated", user: result.user, device: result.device, dataReady: false });
  startConnection();
  void hydrateUser(result.user.id);
  return me;
}

export async function guestLogin(pin: string): Promise<MeResponse> {
  const result = await unwrap(
    api.POST("/api/v1/auth/guest", {
      body: {
        pin,
        deviceName: getDeviceName(),
        client: "web",
      },
    }),
  );
  const me: MeResponse = { user: result.user, device: result.device };
  useSession.setState({ status: "authenticated", user: result.user, device: result.device, dataReady: false });
  startConnection();
  void hydrateUser(result.user.id);
  return me;
}

function clearSession() {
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
