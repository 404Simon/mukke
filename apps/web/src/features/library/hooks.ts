import { useCallback, useSyncExternalStore } from "react";
import { player } from "../../audio";
import { useArtist, useArtistAlbums } from "../../data/store";

export { useArtistCounts, useEntityVersion, useSortedTracks } from "../../data/store";

export type TrackPlayback = "none" | "paused" | "playing";

const subscribePlayer = (onChange: () => void) => player.subscribe(() => onChange());

export function useTrackPlayback(trackId: string): TrackPlayback {
  const read = useCallback((): TrackPlayback => {
    const state = player.getState();
    if (state.trackId !== trackId) return "none";
    return state.playing ? "playing" : "paused";
  }, [trackId]);
  return useSyncExternalStore(subscribePlayer, read, read);
}

export function useArtistArtwork(artistId: string): string | null {
  const artist = useArtist(artistId);
  const albums = useArtistAlbums(artistId);
  return (
    artist?.artworkId ??
    albums.find((album) => album.artworkId)?.artworkId ??
    null
  );
}
