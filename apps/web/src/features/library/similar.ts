import { useEffect, useState } from "react";
import { create } from "zustand";
import { api, unwrap } from "../../api/client";
import { player } from "../../audio";
import { useSession } from "../../data/session";
import { store } from "../../data/store";
import { toast } from "../../ui/toast";
import { playTrackIds } from "./actions";

const MAX_SEEDS = 50;
const RADIO_LENGTH = 40;

const useSimilarity = create<{ available: boolean }>(() => ({ available: false }));

export function useSimilarityAvailable(): boolean {
  return useSimilarity((state) => state.available);
}

export function useSimilarityStatus(): void {
  const userId = useSession((state) => state.user?.id);
  useEffect(() => {
    useSimilarity.setState({ available: false });
    if (userId === undefined) return;
    unwrap(api.GET("/api/v1/similarity"))
      .then(({ analysed }) => useSimilarity.setState({ available: analysed > 0 }))
      .catch(() => undefined);
  }, [userId]);
}

export async function fetchRadio(
  seeds: readonly string[],
  exclude: readonly string[],
  limit = RADIO_LENGTH,
): Promise<string[]> {
  const { trackIds } = await unwrap(
    api.POST("/api/v1/radio", {
      body: { seeds: seeds.slice(-MAX_SEEDS), exclude: [...exclude], limit },
    }),
  );
  return trackIds.filter((id) => store.getTrack(id) !== undefined);
}

export async function startRadio(seeds: readonly string[], title: string): Promise<void> {
  try {
    const found = await fetchRadio(seeds, []);
    if (found.length === 0) {
      toast({ title: "Nothing close enough", description: "No song in your library is similar to this." });
      return;
    }
    playTrackIds(seeds.length === 1 ? [...seeds, ...found] : found, 0, `${title} radio`);
  } catch {
    toast({ title: "Couldn't start the radio" });
  }
}

export function useSimilarTracks(trackId: string | null): string[] | null {
  const [found, setFound] = useState<{ trackId: string; ids: string[] } | null>(null);
  useEffect(() => {
    if (trackId === null) return;
    let cancelled = false;
    unwrap(api.GET("/api/v1/tracks/{id}/similar", { params: { path: { id: trackId } } }))
      .then(({ trackIds }) => {
        if (!cancelled) setFound({ trackId, ids: trackIds });
      })
      .catch(() => {
        if (!cancelled) setFound({ trackId, ids: [] });
      });
    return () => {
      cancelled = true;
    };
  }, [trackId]);
  return found !== null && found.trackId === trackId ? found.ids : null;
}

export function playSimilar(trackId: string, similar: readonly string[], index: number): void {
  const title = store.getTrack(trackId)?.title ?? "this song";
  player.setShuffle(false);
  player.playQueue([...similar], index, `Similar to ${title}`);
}
