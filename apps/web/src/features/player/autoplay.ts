import { useEffect } from "react";
import { player, readAudioPreferences, type PlayerState } from "../../audio";
import { useConnectUi } from "../connect/state";
import { fetchRadio, useSimilarityAvailable } from "../library/similar";
import { orderForMixing } from "../dj/queue";
import { usePlayerSelector } from "./player-hooks";

const SEEDS = 5;
const BATCH = 15;

export function lastTrackOf({ queue, playing, repeat, eternal, trackId }: PlayerState): string | null {
  const last = queue.items.length > 0 && queue.index === queue.items.length - 1;
  return last && playing && repeat === "off" && !eternal.enabled ? trackId : null;
}

export function useAutoplay(): void {
  const available = useSimilarityAvailable();
  const elsewhere = useConnectUi(
    (state) => state.activeDeviceId !== null && state.activeDeviceId !== state.selfDeviceId,
  );
  const lastTrack = usePlayerSelector(lastTrackOf);
  const mixing = usePlayerSelector((state) => state.dj.enabled);
  useEffect(() => {
    if (!available || elsewhere || lastTrack === null) return;
    if (!mixing && !readAudioPreferences().autoplay) return;
    const queued = player.getState().queue.items.map((item) => item.trackId);
    fetchRadio(queued.slice(-SEEDS), queued, BATCH)
      .then((ids) => (mixing && ids.length > 0 ? orderForMixing(lastTrack, ids) : ids))
      .then((ids) => {
        if (ids.length > 0 && lastTrackOf(player.getState()) === lastTrack) player.enqueue(ids, "last");
      })
      .catch(() => undefined);
  }, [available, elsewhere, lastTrack, mixing]);
}
