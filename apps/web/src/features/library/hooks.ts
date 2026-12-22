import { useSyncExternalStore } from "react";
import { player } from "../../audio";

export { useArtistCounts, useEntityVersion, useSortedTracks } from "../../data/store";

const subscribePlayer = (onChange: () => void) => player.subscribe(() => onChange());
const getTrackId = () => player.getState().trackId;
const getPlaying = () => player.getState().playing;

export function useCurrentTrackId(): string | null {
  return useSyncExternalStore(subscribePlayer, getTrackId, getTrackId);
}

export function useIsPlaying(): boolean {
  return useSyncExternalStore(subscribePlayer, getPlaying, getPlaying);
}

