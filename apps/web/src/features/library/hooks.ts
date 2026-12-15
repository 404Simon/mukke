import { useCallback, useSyncExternalStore } from "react";
import { player } from "../../audio";
import type { Track } from "../../api/types";
import type { SortDir, TrackSort } from "../../data/sort";
import { store, type AffectedKind } from "../../data/store";

export { useArtistCounts } from "../../data/store";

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

export function useSortedTracks(sort: TrackSort = "title", dir: SortDir = "asc"): Track[] {
  const subscribe = useCallback(
    (onChange: () => void) => store.subscribeKinds(["artists", "albums", "tracks"], onChange),
    [],
  );
  const getTracks = useCallback(() => store.getSortedTracks(sort, dir), [sort, dir]);
  return useSyncExternalStore(subscribe, getTracks, getTracks);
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
