import { create } from "zustand";
import type { Id, OnlineDevice } from "../../api/types";

export interface ConnectUiState {
  devices: OnlineDevice[];
  activeDeviceId: Id | null;
  selfDeviceId: Id | null;
  playing: boolean;
  eternalEnabled: boolean;
}

export const useConnectUi = create<ConnectUiState>(() => ({
  devices: [],
  activeDeviceId: null,
  selfDeviceId: null,
  playing: false,
  eternalEnabled: false,
}));

export function resetConnectUi(): void {
  useConnectUi.setState({
    devices: [],
    activeDeviceId: null,
    selfDeviceId: null,
    playing: false,
    eternalEnabled: false,
  });
}
