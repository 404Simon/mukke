import { player } from "../../audio";

export function playTracks(trackIds: string[], index = 0, contextLabel?: string): void {
  if (trackIds.length === 0) return;
  player.setShuffle(false);
  player.playQueue(trackIds, index, contextLabel);
}

export function shuffleTracks(trackIds: string[], contextLabel?: string): void {
  if (trackIds.length === 0) return;
  player.setShuffle(true);
  player.playQueue(trackIds, 0, contextLabel);
}

export function enqueueTracks(trackIds: string[], mode: "next" | "last" = "last"): void {
  if (trackIds.length === 0) return;
  player.enqueue(trackIds, mode);
}
