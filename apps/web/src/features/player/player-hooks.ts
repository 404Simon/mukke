import { useEffect, useRef, useSyncExternalStore } from "react";
import { player, type PlayerState } from "../../audio";
import { useArtist, useTrack } from "../../data/store";

export function usePlayerSelector<T>(select: (state: PlayerState) => T): T {
  const cachedRef = useRef<{ value: T } | null>(null);
  const getSnapshot = () => {
    const next = select(player.getState());
    if (cachedRef.current !== null && Object.is(cachedRef.current.value, next)) {
      return cachedRef.current.value;
    }
    cachedRef.current = { value: next };
    return next;
  };
  return useSyncExternalStore(player.subscribe, getSnapshot, getSnapshot);
}

export function useDocumentTitle(): void {
  const trackId = usePlayerSelector((state) => state.trackId);
  const track = useTrack(trackId ?? "");
  const artist = useArtist(track?.artistIds[0] ?? "");
  const title = track?.title;
  const artistName = artist?.name;
  useEffect(() => {
    if (title === undefined) {
      document.title = "mukke";
      return;
    }
    document.title = `${title} — ${artistName ?? "Unknown artist"} · mukke`;
  }, [title, artistName]);
}
