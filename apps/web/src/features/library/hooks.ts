import { useCallback, useSyncExternalStore } from "react";
import { player } from "../../audio";
import { store, type AffectedKind } from "../../data/store";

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

export function useEntityVersion(...kinds: AffectedKind[]): number {
  const key = kinds.join(",");
  const list = (key === "" ? [] : key.split(",")) as AffectedKind[];
  const subscribe = useCallback(
    (onChange: () => void) => store.subscribeKinds(list, onChange),
    [key],
  );
  const getVersion = useCallback(() => store.entityVersion(...list), [key]);
  return useSyncExternalStore(subscribe, getVersion, getVersion);
}
