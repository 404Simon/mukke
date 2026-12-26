import type { OnlineDevice } from "../../api/types";
import { useConnectUi, type ConnectUiState } from "../connect/state";

function playingElsewhere(state: ConnectUiState): OnlineDevice | undefined {
  if (state.activeDeviceId === state.selfDeviceId) return undefined;
  return state.devices.find(({ id }) => id === state.activeDeviceId);
}

export function useDjDevice(): OnlineDevice | undefined {
  return useConnectUi(playingElsewhere);
}

export function useDjAvailable(): boolean {
  return useConnectUi((state) => (playingElsewhere(state)?.client ?? "web") === "web");
}
