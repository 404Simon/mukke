import { useSyncExternalStore } from "react";
import { player } from "../../audio";
import { store } from "../../data/store";

const subscribePlayer = (onChange: () => void) => player.subscribe(() => onChange());
const getTrackId = () => player.getState().trackId;
const getPlaying = () => player.getState().playing;
const getStoreVersion = () => store.version;

export function useCurrentTrackId(): string | null {
  return useSyncExternalStore(subscribePlayer, getTrackId, getTrackId);
}

export function useIsPlaying(): boolean {
  return useSyncExternalStore(subscribePlayer, getPlaying, getPlaying);
}

export function useStoreVersion(): number {
  return useSyncExternalStore(store.subscribe, getStoreVersion, getStoreVersion);
}
